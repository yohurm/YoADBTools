//! Windows 拖出手势：`IDropSource` + `DoDragDrop`。数据对象在 [`crate::vfiles::ole`]。

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use windows::Win32::Foundation::{
    DRAGDROP_S_CANCEL, DRAGDROP_S_DROP, DRAGDROP_S_USEDEFAULTCURSORS, S_OK,
};
use windows::Win32::System::Com::IDataObject;
use windows::Win32::System::Ole::{
    DoDragDrop, IDropSource, IDropSource_Impl, DROPEFFECT, DROPEFFECT_COPY,
};
use windows::Win32::System::SystemServices::{MK_LBUTTON, MODIFIERKEYS_FLAGS};
use windows::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture;
use windows_core::{implement, BOOL};

use crate::vfiles::ole::{ensure_ole, VirtualFiles};
use crate::vfiles::VFilePayload;

use super::DndError;

#[implement(IDropSource)]
struct CopySource {
    seen_press: Arc<AtomicBool>,
    dropped: Arc<AtomicBool>,
}

impl IDropSource_Impl for CopySource_Impl {
    fn QueryContinueDrag(
        &self,
        fescapepressed: BOOL,
        grfkeystate: MODIFIERKEYS_FLAGS,
    ) -> windows_core::HRESULT {
        if fescapepressed.as_bool() {
            return DRAGDROP_S_CANCEL;
        }
        if (grfkeystate & MK_LBUTTON).0 != 0 {
            self.seen_press.store(true, Ordering::SeqCst);
            return S_OK;
        }
        // DoDragDrop 若在 IPC/list_tree 之后才启动，此时键可能已松开：必须 CANCEL，不能对当前窗口 DROP。
        if !self.seen_press.load(Ordering::SeqCst) {
            return DRAGDROP_S_CANCEL;
        }
        self.dropped.store(true, Ordering::SeqCst);
        DRAGDROP_S_DROP
    }

    fn GiveFeedback(&self, _dweffect: DROPEFFECT) -> windows_core::HRESULT {
        DRAGDROP_S_USEDEFAULTCURSORS
    }
}

pub(super) fn do_drag_drop(payload: VFilePayload) -> Result<(), DndError> {
    ensure_ole();
    // WebView 可能仍握着鼠标捕获；不松开则 QueryContinueDrag 看不到 MK_LBUTTON。
    unsafe {
        let _ = ReleaseCapture();
    }
    let dropped = Arc::new(AtomicBool::new(false));
    let seen_press = Arc::new(AtomicBool::new(false));
    let data_obj = VirtualFiles::for_drag(payload, Arc::clone(&dropped));
    let data: IDataObject = data_obj.into();
    let source: IDropSource = CopySource {
        seen_press,
        dropped,
    }
    .into();
    let mut effect = DROPEFFECT::default();
    let hr = unsafe { DoDragDrop(&data, &source, DROPEFFECT_COPY, &mut effect) };
    if hr == DRAGDROP_S_DROP || hr == DRAGDROP_S_CANCEL || hr == S_OK {
        Ok(())
    } else {
        tracing::warn!(hr = ?hr, "DoDragDrop 失败");
        Err(DndError::OleFailed)
    }
}

/// `DoDragDrop` 的 HRESULT 分类（只用于诊断日志，不上抛）。
#[cfg_attr(not(test), allow(dead_code))]
pub(super) fn drag_result_text(hr: windows::core::HRESULT) -> &'static str {
    if hr == DRAGDROP_S_DROP {
        "dropped"
    } else if hr == DRAGDROP_S_CANCEL {
        "cancelled"
    } else {
        "unknown"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::core::Error;

    #[test]
    fn result_text_is_exhaustive_for_known_codes() {
        assert_eq!(drag_result_text(DRAGDROP_S_DROP), "dropped");
        assert_eq!(drag_result_text(DRAGDROP_S_CANCEL), "cancelled");
        assert_eq!(
            drag_result_text(Error::from_hresult(S_OK).code()),
            "unknown"
        );
    }
}
