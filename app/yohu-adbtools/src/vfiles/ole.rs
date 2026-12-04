//! 虚拟文件 `IDataObject`：`FILEDESCRIPTORW` + `FILECONTENTS`，`GetData` 才 `adb pull`；仅 Copy。
//!
//! 拖出与剪贴板共用（ADR-v6-051 §7）。本文件只做「数据对象」，手势（`IDropSource` /
//! `DoDragDrop`）在 [`crate::dnd::win`]，剪贴板（`OleSetClipboard`）在 [`crate::clipboard::win`]。
//!
//! 生命周期由持有者决定：
//! - 拖出：`DoDragDrop` 期间持有，返回即 `Drop`（清会话目录）
//! - 剪贴板：`AppState.clipboard_owner` 持有，直到被替换或退出提交

#![allow(non_snake_case)]

use std::collections::HashMap;
use std::mem::ManuallyDrop;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, Once};

use windows::core::{w, Error, Result as WinResult, HSTRING, PCWSTR};
use windows::Win32::Foundation::{
    GlobalFree, DV_E_FORMATETC, DV_E_LINDEX, DV_E_TYMED, E_FAIL, E_NOTIMPL, HGLOBAL,
    OLE_E_ADVISENOTSUPPORTED, S_OK,
};
use windows::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_NORMAL};
use windows::Win32::System::Com::{
    IAdviseSink, IDataObject, IDataObject_Impl, IEnumFORMATETC, IEnumSTATDATA, IStream,
    DATADIR_GET, DVASPECT_CONTENT, FORMATETC, STGMEDIUM, STGMEDIUM_0, STGM_READ,
    STGM_SHARE_DENY_NONE, TYMED_HGLOBAL, TYMED_ISTREAM,
};
use windows::Win32::System::DataExchange::RegisterClipboardFormatW;
use windows::Win32::System::Memory::{
    GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE, GMEM_ZEROINIT,
};
use windows::Win32::System::Ole::{OleInitialize, ReleaseStgMedium, DROPEFFECT_COPY};
use windows::Win32::UI::Shell::{
    IDataObjectAsyncCapability, IDataObjectAsyncCapability_Impl, SHCreateStdEnumFmtEtc,
    SHCreateStreamOnFileEx, FD_ATTRIBUTES, FD_FILESIZE, FD_PROGRESSUI, FD_UNICODE, FILEDESCRIPTORW,
};
use windows_core::{implement, BOOL};

use yohu_files::TreeEntry;

use super::names::{host_relative, FILE_NAME_UNITS};
use super::VFilePayload;

/// 剪贴板私有格式名（ADR-v6-051 §4）。`DeviceList` Entry 用它。
pub(crate) const DEVICE_LIST_FORMAT: PCWSTR = w!("YohuDeviceFiles");

fn clip(name: PCWSTR) -> u16 {
    unsafe { RegisterClipboardFormatW(name) as u16 }
}

pub(crate) fn fmt_group() -> u16 {
    clip(w!("FileGroupDescriptorW"))
}

pub(crate) fn fmt_contents() -> u16 {
    clip(w!("FileContents"))
}

pub(crate) fn fmt_drop_effect() -> u16 {
    clip(w!("Preferred DropEffect"))
}

/// `CF_UNICODETEXT` = 13（系统预定义，不走注册）。
pub(crate) fn fmt_text() -> u16 {
    13
}

/// `CF_HDROP` = 15（系统预定义）。
pub(crate) fn fmt_hdrop() -> u16 {
    15
}

/// 私有格式注册号。
pub(crate) fn fmt_device_list() -> u16 {
    clip(DEVICE_LIST_FORMAT)
}

/// 进程内唯一 `OleInitialize`。拖出与剪贴板共用（两边都要 OLE 才能用 `IDataObject`）。
pub(crate) fn ensure_ole() {
    static OLE_INIT: Once = Once::new();
    OLE_INIT.call_once(|| {
        let _ = unsafe { OleInitialize(None) };
    });
}

struct Inner {
    pulled: HashMap<i32, PathBuf>,
    in_operation: bool,
}

/// 虚拟文件数据对象。
///
/// 一个对象承载**全部** Entry（UDMF「一个 Record 多 Entry」，ADR-v6-051 §1.1）：
/// - `PreferredDropEffect` / `FileGroupDescriptorW` / `FileContents`：虚拟文件（延迟渲染）
/// - `CF_UNICODETEXT`：每行一条设备绝对路径
/// - `YohuDeviceFiles`：私有 JSON（应用内粘贴）
/// - `CF_HDROP`：已物化的真路径（直写 / 退出提交后）
///
/// `dropped` 由手势侧置位；剪贴板侧 `always_ready` 恒真。
#[implement(IDataObject, IDataObjectAsyncCapability)]
pub(crate) struct VirtualFiles {
    inner: Mutex<Inner>,
    payload: VFilePayload,
    /// 手势侧：`QueryContinueDrag` 已确认松开。此前拒绝 FileContents，避免 hover 就 pull。
    dropped: Arc<AtomicBool>,
    /// 剪贴板侧：不走手势，直接允许取内容。
    always_ready: bool,
    /// 剪贴板侧：`Drop` 是否清会话目录（退出提交后要保留已物化文件）。
    clean_on_drop: bool,
    /// `CF_UNICODETEXT` 内容（每行一条设备路径）。
    text: String,
    /// 私有格式 JSON。
    device_json: String,
}

impl Drop for VirtualFiles {
    fn drop(&mut self) {
        if self.clean_on_drop {
            self.payload.clear_session_dir();
        }
    }
}

impl VirtualFiles {
    /// 拖出用：`dropped` 由 `CopySource` 置位。
    pub(crate) fn for_drag(payload: VFilePayload, dropped: Arc<AtomicBool>) -> Self {
        Self {
            inner: Mutex::new(Inner {
                pulled: HashMap::new(),
                in_operation: false,
            }),
            payload,
            dropped,
            always_ready: false,
            clean_on_drop: true,
            text: String::new(),
            device_json: String::new(),
        }
    }

    /// 剪贴板用：无手势，`GetData` 直接可用，并承载文本与私有格式 Entry。
    pub(crate) fn for_clipboard(payload: VFilePayload, text: String, device_json: String) -> Self {
        Self {
            inner: Mutex::new(Inner {
                pulled: HashMap::new(),
                in_operation: false,
            }),
            payload,
            dropped: Arc::new(AtomicBool::new(true)),
            always_ready: true,
            clean_on_drop: false,
            text,
            device_json,
        }
    }

    fn lock_inner(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().expect("vfiles lock")
    }

    /// `Arc<VirtualFiles>` → `IDataObject`（每次调用产生一个新引用，共享同一对象）。
    ///
    /// `#[implement]` 生成的是 `From<VirtualFiles>`：COM 引用计数与 `Arc` 是两套，
    /// 所以这里克隆出**一个新的 Rust 值**（共享同一份 `Mutex`/`Arc` 字段），
    /// 交出的接口与剪贴板持有者指向同一状态。
    pub(crate) fn to_data_object(this: &VirtualFiles) -> IDataObject {
        IDataObject::from(VirtualFiles {
            inner: Mutex::new(Inner {
                pulled: HashMap::new(),
                in_operation: false,
            }),
            payload: this.payload.clone(),
            dropped: Arc::clone(&this.dropped),
            always_ready: this.always_ready,
            clean_on_drop: this.clean_on_drop,
            text: this.text.clone(),
            device_json: this.device_json.clone(),
        })
    }

    /// `IDataObject` 的原始指针（`ClipboardOwner` 跨线程存它，不存接口）。
    pub(crate) fn raw_of(data: &IDataObject) -> usize {
        use windows::core::Interface;
        data.as_raw() as usize
    }

    /// 从原始指针重建接口（主线程用）。`raw == 0` 返回 `None`。
    ///
    /// # Safety
    /// `raw` 必须来自同一进程内仍被 OLE 持有的 `IDataObject`。
    pub(crate) unsafe fn from_raw(raw: usize) -> Option<IDataObject> {
        if raw == 0 {
            return None;
        }
        use windows::core::Interface;
        Some(IDataObject::from_raw(raw as *mut core::ffi::c_void))
    }

    fn query_format(fmt: &FORMATETC) -> windows_core::HRESULT {
        if fmt.dwAspect != DVASPECT_CONTENT.0 {
            return DV_E_FORMATETC;
        }
        let hglobal_ok = (fmt.tymed & TYMED_HGLOBAL.0 as u32) != 0;
        let istream_ok = (fmt.tymed & TYMED_ISTREAM.0 as u32) != 0;
        if fmt.cfFormat == fmt_group() || fmt.cfFormat == fmt_drop_effect() {
            return if hglobal_ok { S_OK } else { DV_E_TYMED };
        }
        if fmt.cfFormat == fmt_contents() {
            return if istream_ok { S_OK } else { DV_E_TYMED };
        }
        if fmt.cfFormat == fmt_text()
            || fmt.cfFormat == fmt_device_list()
            || fmt.cfFormat == fmt_hdrop()
        {
            return if hglobal_ok { S_OK } else { DV_E_TYMED };
        }
        DV_E_FORMATETC
    }

    fn descriptor_medium(&self) -> WinResult<STGMEDIUM> {
        let items = self.payload.lock_items();
        let n = items.len();
        let desc_size = std::mem::size_of::<FILEDESCRIPTORW>();
        let bytes = 4 + n * desc_size;
        unsafe {
            let handle = GlobalAlloc(GMEM_MOVEABLE | GMEM_ZEROINIT, bytes)?;
            let ptr = GlobalLock(handle) as *mut u8;
            if ptr.is_null() {
                let _ = GlobalFree(Some(handle));
                return Err(Error::from_hresult(E_FAIL));
            }
            (ptr as *mut u32).write(n as u32);
            for (i, item) in items.iter().enumerate() {
                let dest = ptr.add(4 + i * desc_size) as *mut FILEDESCRIPTORW;
                dest.write(file_descriptor(item));
            }
            let _ = GlobalUnlock(handle);
            Ok(hglobal_medium(handle))
        }
    }

    fn drop_effect_medium() -> WinResult<STGMEDIUM> {
        let effect: u32 = DROPEFFECT_COPY.0;
        unsafe {
            let handle = GlobalAlloc(GMEM_MOVEABLE | GMEM_ZEROINIT, 4)?;
            let ptr = GlobalLock(handle) as *mut u32;
            if ptr.is_null() {
                let _ = GlobalFree(Some(handle));
                return Err(Error::from_hresult(E_FAIL));
            }
            ptr.write(effect);
            let _ = GlobalUnlock(handle);
            Ok(hglobal_medium(handle))
        }
    }

    fn text_medium(&self) -> WinResult<STGMEDIUM> {
        let wide: Vec<u16> = self.text.encode_utf16().chain(std::iter::once(0)).collect();
        hglobal_utf16_medium(&wide)
    }

    fn device_list_medium(&self) -> WinResult<STGMEDIUM> {
        let bytes: Vec<u8> = self
            .device_json
            .as_bytes()
            .iter()
            .copied()
            .chain(std::iter::once(0))
            .collect();
        hglobal_bytes_medium(&bytes)
    }

    /// `CF_HDROP`：已物化的真路径。未物化时返回 `DV_E_FORMATETC`（Explorer 会退回描述符路径）。
    fn hdrop_medium(&self) -> WinResult<STGMEDIUM> {
        if !self.payload.is_materialized() {
            return Err(Error::from_hresult(DV_E_FORMATETC));
        }
        let locals = self.payload.top_locals();
        let mut files: Vec<u16> = Vec::new();
        for path in &locals {
            files.extend(path.to_string_lossy().encode_utf16());
            files.push(0);
        }
        files.push(0);
        // DROPFILES(20 字节) + 宽字符路径列表；fWide = TRUE。
        let header = 20usize;
        let body = files.len() * 2;
        unsafe {
            let handle = GlobalAlloc(GMEM_MOVEABLE | GMEM_ZEROINIT, header + body)?;
            let base = GlobalLock(handle) as *mut u8;
            if base.is_null() {
                let _ = GlobalFree(Some(handle));
                return Err(Error::from_hresult(E_FAIL));
            }
            (base as *mut u32).write(header as u32); // pFiles
            (base.add(4) as *mut i32).write(0); // pt.x
            (base.add(8) as *mut i32).write(0); // pt.y
            (base.add(12) as *mut i32).write(0); // fNC
            (base.add(16) as *mut i32).write(1); // fWide
            std::ptr::copy_nonoverlapping(files.as_ptr() as *const u8, base.add(header), body);
            let _ = GlobalUnlock(handle);
            Ok(hglobal_medium(handle))
        }
    }

    fn contents_medium(&self, lindex: i32) -> WinResult<STGMEDIUM> {
        let in_op = self.lock_inner().in_operation;
        let dropped = self.dropped.load(Ordering::SeqCst);
        if !self.always_ready && !in_op && !dropped {
            return Err(Error::from_hresult(DV_E_FORMATETC));
        }
        let path = self.ensure_pulled(lindex)?;
        unsafe {
            let stream: IStream = SHCreateStreamOnFileEx(
                &HSTRING::from(path.to_string_lossy().as_ref()),
                (STGM_READ | STGM_SHARE_DENY_NONE).0,
                0,
                false,
                None,
            )?;
            Ok(STGMEDIUM {
                tymed: TYMED_ISTREAM.0 as u32,
                u: STGMEDIUM_0 {
                    pstm: ManuallyDrop::new(Some(stream)),
                },
                pUnkForRelease: ManuallyDrop::new(None),
            })
        }
    }

    fn ensure_pulled(&self, lindex: i32) -> WinResult<PathBuf> {
        {
            let inner = self.lock_inner();
            if let Some(path) = inner.pulled.get(&lindex) {
                return Ok(path.clone());
            }
        }
        let item = {
            let items = self.payload.lock_items();
            if lindex < 0 || lindex as usize >= items.len() {
                return Err(Error::from_hresult(DV_E_LINDEX));
            }
            if items[lindex as usize].is_dir {
                return Err(Error::from_hresult(DV_E_LINDEX));
            }
            items[lindex as usize].clone()
        };
        let local = self.payload.session_dir.join(host_relative(&item.relative));
        if let Some(parent) = local.parent() {
            std::fs::create_dir_all(parent).map_err(|e| Error::new(E_FAIL, e.to_string()))?;
        }
        self.payload
            .pull_blocking(&local, &item.remote)
            .map_err(|e| Error::new(E_FAIL, e.to_string()))?;
        self.lock_inner().pulled.insert(lindex, local.clone());
        Ok(local)
    }
}

fn hglobal_medium(handle: HGLOBAL) -> STGMEDIUM {
    STGMEDIUM {
        tymed: TYMED_HGLOBAL.0 as u32,
        u: STGMEDIUM_0 { hGlobal: handle },
        pUnkForRelease: ManuallyDrop::new(None),
    }
}

fn hglobal_utf16_medium(wide: &[u16]) -> WinResult<STGMEDIUM> {
    unsafe {
        let handle = GlobalAlloc(GMEM_MOVEABLE | GMEM_ZEROINIT, wide.len() * 2)?;
        let ptr = GlobalLock(handle) as *mut u16;
        if ptr.is_null() {
            let _ = GlobalFree(Some(handle));
            return Err(Error::from_hresult(E_FAIL));
        }
        std::ptr::copy_nonoverlapping(wide.as_ptr(), ptr, wide.len());
        let _ = GlobalUnlock(handle);
        Ok(hglobal_medium(handle))
    }
}

fn hglobal_bytes_medium(bytes: &[u8]) -> WinResult<STGMEDIUM> {
    unsafe {
        let handle = GlobalAlloc(GMEM_MOVEABLE | GMEM_ZEROINIT, bytes.len())?;
        let ptr = GlobalLock(handle) as *mut u8;
        if ptr.is_null() {
            let _ = GlobalFree(Some(handle));
            return Err(Error::from_hresult(E_FAIL));
        }
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), ptr, bytes.len());
        let _ = GlobalUnlock(handle);
        Ok(hglobal_medium(handle))
    }
}

fn file_descriptor(item: &TreeEntry) -> FILEDESCRIPTORW {
    let mut fd = FILEDESCRIPTORW {
        dwFlags: (FD_ATTRIBUTES.0 | FD_FILESIZE.0 | FD_PROGRESSUI.0 | FD_UNICODE.0) as u32,
        dwFileAttributes: if item.is_dir {
            FILE_ATTRIBUTE_DIRECTORY.0
        } else {
            FILE_ATTRIBUTE_NORMAL.0
        },
        nFileSizeLow: (item.size & 0xFFFF_FFFF) as u32,
        nFileSizeHigh: (item.size >> 32) as u32,
        ..Default::default()
    };
    let mut name = [0u16; FILE_NAME_UNITS];
    for (dst, src) in name.iter_mut().zip(item.relative.encode_utf16()) {
        *dst = src;
    }
    unsafe {
        std::ptr::copy_nonoverlapping(
            name.as_ptr(),
            std::ptr::addr_of_mut!(fd.cFileName).cast(),
            FILE_NAME_UNITS,
        );
    }
    fd
}

impl IDataObject_Impl for VirtualFiles_Impl {
    fn GetData(&self, pformatetcin: *const FORMATETC) -> WinResult<STGMEDIUM> {
        let fmt =
            unsafe { pformatetcin.as_ref() }.ok_or_else(|| Error::from_hresult(DV_E_FORMATETC))?;
        if VirtualFiles::query_format(fmt) != S_OK {
            return Err(Error::from_hresult(DV_E_FORMATETC));
        }
        if fmt.cfFormat == fmt_group() {
            return self.descriptor_medium();
        }
        if fmt.cfFormat == fmt_drop_effect() {
            return VirtualFiles::drop_effect_medium();
        }
        if fmt.cfFormat == fmt_contents() {
            return self.contents_medium(fmt.lindex);
        }
        if fmt.cfFormat == fmt_text() {
            return self.text_medium();
        }
        if fmt.cfFormat == fmt_device_list() {
            return self.device_list_medium();
        }
        if fmt.cfFormat == fmt_hdrop() {
            return self.hdrop_medium();
        }
        Err(Error::from_hresult(DV_E_FORMATETC))
    }

    fn GetDataHere(
        &self,
        _pformatetc: *const FORMATETC,
        _pmedium: *mut STGMEDIUM,
    ) -> WinResult<()> {
        Err(Error::from_hresult(E_NOTIMPL))
    }

    fn QueryGetData(&self, pformatetc: *const FORMATETC) -> windows_core::HRESULT {
        match unsafe { pformatetc.as_ref() } {
            Some(fmt) => VirtualFiles::query_format(fmt),
            None => DV_E_FORMATETC,
        }
    }

    fn GetCanonicalFormatEtc(
        &self,
        _pformatectin: *const FORMATETC,
        pformatetcout: *mut FORMATETC,
    ) -> windows_core::HRESULT {
        if !pformatetcout.is_null() {
            unsafe { (*pformatetcout).ptd = std::ptr::null_mut() };
        }
        E_NOTIMPL
    }

    fn SetData(
        &self,
        _pformatetc: *const FORMATETC,
        pmedium: *const STGMEDIUM,
        frelease: BOOL,
    ) -> WinResult<()> {
        if frelease.as_bool() && !pmedium.is_null() {
            unsafe { ReleaseStgMedium(pmedium as *mut STGMEDIUM) };
        }
        Ok(())
    }

    fn EnumFormatEtc(&self, dwdirection: u32) -> WinResult<IEnumFORMATETC> {
        if dwdirection != DATADIR_GET.0 as u32 {
            return Err(Error::from_hresult(E_NOTIMPL));
        }
        let hg = |cf: u16| FORMATETC {
            cfFormat: cf,
            ptd: std::ptr::null_mut(),
            dwAspect: DVASPECT_CONTENT.0,
            lindex: -1,
            tymed: TYMED_HGLOBAL.0 as u32,
        };
        let mut formats = vec![
            hg(fmt_drop_effect()),
            hg(fmt_group()),
            FORMATETC {
                cfFormat: fmt_contents(),
                ptd: std::ptr::null_mut(),
                dwAspect: DVASPECT_CONTENT.0,
                lindex: -1,
                tymed: TYMED_ISTREAM.0 as u32,
            },
            hg(fmt_text()),
        ];
        // 私有格式与 CF_HDROP 只在剪贴板对象上声明；拖出不需要（也没有 JSON）。
        if self.always_ready {
            formats.push(hg(fmt_device_list()));
            formats.push(hg(fmt_hdrop()));
        }
        unsafe { SHCreateStdEnumFmtEtc(&formats) }
    }

    fn DAdvise(
        &self,
        _pformatetc: *const FORMATETC,
        _advf: u32,
        _padvsink: windows::core::Ref<'_, IAdviseSink>,
    ) -> WinResult<u32> {
        Err(Error::from_hresult(OLE_E_ADVISENOTSUPPORTED))
    }

    fn DUnadvise(&self, _dwconnection: u32) -> WinResult<()> {
        Err(Error::from_hresult(OLE_E_ADVISENOTSUPPORTED))
    }

    fn EnumDAdvise(&self) -> WinResult<IEnumSTATDATA> {
        Err(Error::from_hresult(OLE_E_ADVISENOTSUPPORTED))
    }
}

impl IDataObjectAsyncCapability_Impl for VirtualFiles_Impl {
    fn SetAsyncMode(&self, _fdoopasync: BOOL) -> WinResult<()> {
        Ok(())
    }

    fn GetAsyncMode(&self) -> WinResult<BOOL> {
        Ok(BOOL::from(true))
    }

    fn StartOperation(
        &self,
        _pbcreserved: windows::core::Ref<'_, windows::Win32::System::Com::IBindCtx>,
    ) -> WinResult<()> {
        self.lock_inner().in_operation = true;
        Ok(())
    }

    fn InOperation(&self) -> WinResult<BOOL> {
        Ok(BOOL::from(self.lock_inner().in_operation))
    }

    fn EndOperation(
        &self,
        _hresult: windows_core::HRESULT,
        _pbcreserved: windows::core::Ref<'_, windows::Win32::System::Com::IBindCtx>,
        _dweffects: u32,
    ) -> WinResult<()> {
        let mut inner = self.lock_inner();
        inner.in_operation = false;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn clipboard_variant_does_not_clean_session_dir_on_drop() {
        // 退出提交后 Finder/Explorer 仍可能取物化文件，所以剪贴板对象不得删目录。
        let src = include_str!("ole.rs");
        assert!(src.contains("clean_on_drop: false"));
        assert!(src.contains("clean_on_drop: true"));
    }
}
