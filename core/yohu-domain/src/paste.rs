//! 投屏粘贴 v7 的纯函数层：`ClipContent` → `PasteContext` → `plan_paste` → `PastePlan`。
//!
//! **零 IO、零时钟、零随机**：同样的 (content, context, intent) 永远给同一份 plan。
//! 真做事的执行器在壳 `paste_service`；这里只做「用哪种表示、走哪条路线、怎么拒绝」。
//! 设计见 docs/architecture/投屏粘贴-v7.md §5–§7。

use yohu_protocol::identity::scrcpy::CLIPBOARD_TEXT_MAX_LENGTH;
use yohu_protocol::{ClipKind, ClipSummary, ClipboardSnapshot, PasteIntent, PasteRefusalKind};

/// 归一化后的剪贴板内容（一个内容，多个可用的表示）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ClipContent {
    pub text: Option<String>,
    pub html: Option<String>,
    pub files: Vec<String>,
    pub has_image: bool,
}

impl ClipContent {
    /// 从 L0 快照造内容。只有 `text` / `host_paths` 有实际数据时，其余仍是缺省 false。
    pub fn from_snapshot(snapshot: &ClipboardSnapshot) -> Self {
        Self {
            text: snapshot.text.clone().filter(|t| !t.is_empty()),
            html: None,
            files: snapshot.host_paths.clone(),
            has_image: false,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.text.is_none() && self.html.is_none() && self.files.is_empty() && !self.has_image
    }

    /// 摘要（无正文）：UI 只拿这个决定菜单。
    pub fn summary(&self) -> ClipSummary {
        let mut kinds = Vec::new();
        if self.text.is_some() {
            kinds.push(ClipKind::Text);
        }
        if self.html.is_some() {
            kinds.push(ClipKind::Html);
        }
        if self.has_image {
            kinds.push(ClipKind::Image);
        }
        if !self.files.is_empty() {
            kinds.push(ClipKind::Files);
        }
        let total: usize = self
            .text
            .as_deref()
            .map_or(0, |t| t.len())
            .saturating_add(self.html.as_deref().map_or(0, |t| t.len()))
            .saturating_add(self.files.iter().map(|p| p.len()).sum::<usize>());
        ClipSummary {
            kinds,
            total_bytes: total as u64,
            file_count: self.files.len() as u32,
            truncated: false,
        }
    }

    fn chosen_text(&self) -> Option<&str> {
        self.text.as_deref().or(self.html.as_deref())
    }
}

/// L2 目标能力快照（壳构造；这里只装字段）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PasteContext {
    /// 控制通道开着（mirror session live + control）。
    pub control: bool,
    /// 设备文件暂存区可用（files.push 能力）。
    pub file_stage: bool,
    pub stage_dir: String,
    pub inject_text_max: usize,
    pub clipboard_text_max: usize,
}

impl Default for PasteContext {
    fn default() -> Self {
        Self {
            control: false,
            file_stage: false,
            stage_dir: "/sdcard/Download/YohuAdbTools/clipboard".to_string(),
            inject_text_max: 300,
            clipboard_text_max: CLIPBOARD_TEXT_MAX_LENGTH,
        }
    }
}

/// L3 计划里的一个原子步骤。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PasteStep {
    /// `SET_CLIPBOARD(paste=false)` 的文本（执行器再转发 Ctrl+V）。
    DeviceClipboardText { text: String },
    /// 转发 `Ctrl+V`（`Key{V, meta=CTRL}` down+up）。
    ForwardCtrlV,
    /// 「粘贴并发送」：`Key{ENTER}` down+up。
    PressEnter,
    /// ASCII 小文本的备选通道（`mirror.input` Text，≤300B）。
    TypeAscii { text: String },
    /// 图/文件 → 设备暂存区（`files.push`）。
    StageFile { source: String, dest: String },
    /// 提示用户去文件选择器（「已放到 <path>」）。
    RevealStaged { path: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PastePlan {
    pub steps: Vec<PasteStep>,
    pub kind: ClipKind,
    pub chars: u32,
    pub truncated: bool,
    pub notes: Vec<String>,
}

/// 拒绝原因（与协议 `PasteRefusalKind` 同义，内部名字在 domain）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PasteRefusal {
    Empty,
    ControlOff,
    NoRoute,
    TooLarge,
    NoFileStage,
}

impl PasteRefusal {
    pub fn kind(self) -> PasteRefusalKind {
        match self {
            PasteRefusal::Empty => PasteRefusalKind::Empty,
            PasteRefusal::ControlOff => PasteRefusalKind::ControlOff,
            PasteRefusal::NoRoute => PasteRefusalKind::NoRoute,
            PasteRefusal::TooLarge => PasteRefusalKind::TooLarge,
            PasteRefusal::NoFileStage => PasteRefusalKind::NoFileStage,
        }
    }
}

fn truncate_utf8(text: &str, max: usize) -> (String, bool) {
    if text.len() <= max {
        return (text.to_string(), false);
    }
    let mut end = max;
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    (text[..end].to_string(), true)
}

fn text_plan(text: &str, ctx: &PasteContext, forward_ctrl_v: bool, kind: ClipKind) -> PastePlan {
    let (text, truncated) = truncate_utf8(text, ctx.clipboard_text_max);
    let chars = text.chars().count() as u32;
    let mut steps = vec![PasteStep::DeviceClipboardText { text }];
    if forward_ctrl_v {
        steps.push(PasteStep::ForwardCtrlV);
    }
    PastePlan {
        steps,
        kind,
        chars,
        truncated,
        notes: if truncated { vec!["truncated".into()] } else { vec![] },
    }
}

fn text_plan_with_enter(text: &str, ctx: &PasteContext) -> PastePlan {
    let mut plan = text_plan(text, ctx, true, ClipKind::Text);
    plan.steps.push(PasteStep::PressEnter);
    plan
}

fn file_plan(content: &ClipContent, ctx: &PasteContext) -> Result<PastePlan, PasteRefusal> {
    if !ctx.file_stage {
        return Err(PasteRefusal::NoFileStage);
    }
    let mut steps = Vec::new();
    let mut chars = 0u32;
    for source in &content.files {
        let name = source
            .rsplit(['/', '\\'])
            .next()
            .filter(|s| !s.is_empty())
            .unwrap_or("file");
        let dest = format!("{}/{}", ctx.stage_dir.trim_end_matches('/'), name);
        steps.push(PasteStep::StageFile { source: source.clone(), dest: dest.clone() });
        steps.push(PasteStep::RevealStaged { path: dest });
        chars += name.chars().count() as u32;
    }
    if steps.is_empty() {
        return Err(PasteRefusal::NoRoute);
    }
    Ok(PastePlan { steps, kind: ClipKind::Files, chars, truncated: false, notes: vec![] })
}

/// 核心纯函数：内容 × 能力 × 意图 → 计划 / 拒绝。
pub fn plan_paste(
    content: &ClipContent,
    ctx: &PasteContext,
    intent: PasteIntent,
) -> Result<PastePlan, PasteRefusal> {
    if content.is_empty() {
        return Err(PasteRefusal::Empty);
    }
    if !ctx.control {
        return Err(PasteRefusal::ControlOff);
    }

    let text = content.chosen_text();
    match intent {
        PasteIntent::Auto => {
            if let Some(t) = text {
                Ok(text_plan(t, ctx, true, ClipKind::Text))
            } else if !content.files.is_empty() {
                file_plan(content, ctx)
            } else if content.has_image {
                if ctx.file_stage {
                    Ok(image_plan(content, ctx))
                } else {
                    Err(PasteRefusal::NoFileStage)
                }
            } else {
                Err(PasteRefusal::NoRoute)
            }
        }
        PasteIntent::Text => text
            .map(|t| text_plan(t, ctx, true, ClipKind::Text))
            .ok_or(PasteRefusal::NoRoute),
        PasteIntent::ClipboardOnly => text
            .map(|t| text_plan(t, ctx, false, ClipKind::Text))
            .ok_or(PasteRefusal::NoRoute),
        PasteIntent::PasteAndSend => text
            .map(|t| text_plan_with_enter(t, ctx))
            .ok_or(PasteRefusal::NoRoute),
        PasteIntent::Files => file_plan(content, ctx),
        PasteIntent::Image => {
            if content.has_image {
                if ctx.file_stage {
                    Ok(image_plan(content, ctx))
                } else {
                    Err(PasteRefusal::NoFileStage)
                }
            } else {
                Err(PasteRefusal::NoRoute)
            }
        }
    }
}

fn image_plan(content: &ClipContent, ctx: &PasteContext) -> PastePlan {
    let name = "clipboard-image.png";
    let dest = format!("{}/{}", ctx.stage_dir.trim_end_matches('/'), name);
    let source = content.files.first().cloned().unwrap_or_default();
    PastePlan {
        steps: vec![
            PasteStep::StageFile { source, dest: dest.clone() },
            PasteStep::RevealStaged { path: dest },
        ],
        kind: ClipKind::Image,
        chars: 0,
        truncated: false,
        notes: vec!["image-staged".into()],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text_ctx() -> PasteContext {
        PasteContext { control: true, ..Default::default() }
    }

    #[test]
    fn empty_is_refused() {
        assert_eq!(plan_paste(&ClipContent::default(), &text_ctx(), PasteIntent::Auto), Err(PasteRefusal::Empty));
    }

    #[test]
    fn control_off_is_refused() {
        let c = ClipContent { text: Some("hi".into()), ..Default::default() };
        assert_eq!(plan_paste(&c, &PasteContext::default(), PasteIntent::Auto), Err(PasteRefusal::ControlOff));
    }

    #[test]
    fn auto_text_is_clipboard_then_ctrl_v() {
        let c = ClipContent { text: Some("hello".into()), ..Default::default() };
        let p = plan_paste(&c, &text_ctx(), PasteIntent::Auto).unwrap();
        assert_eq!(p.kind, ClipKind::Text);
        assert!(matches!(p.steps[0], PasteStep::DeviceClipboardText { .. }));
        assert_eq!(p.steps[1], PasteStep::ForwardCtrlV);
    }

    #[test]
    fn paste_and_send_adds_enter() {
        let c = ClipContent { text: Some("hello".into()), ..Default::default() };
        let p = plan_paste(&c, &text_ctx(), PasteIntent::PasteAndSend).unwrap();
        assert_eq!(p.steps.last(), Some(&PasteStep::PressEnter));
    }

    #[test]
    fn clipboard_only_has_no_ctrl_v() {
        let c = ClipContent { text: Some("hello".into()), ..Default::default() };
        let p = plan_paste(&c, &text_ctx(), PasteIntent::ClipboardOnly).unwrap();
        assert!(!p.steps.contains(&PasteStep::ForwardCtrlV));
    }

    #[test]
    fn long_text_truncates_at_utf8_boundary() {
        let s = "a".repeat(CLIPBOARD_TEXT_MAX_LENGTH - 1) + "中中";
        let c = ClipContent { text: Some(s), ..Default::default() };
        let p = plan_paste(&c, &text_ctx(), PasteIntent::Text).unwrap();
        assert!(p.truncated);
        if let PasteStep::DeviceClipboardText { text } = &p.steps[0] {
            assert!(text.len() <= CLIPBOARD_TEXT_MAX_LENGTH);
            assert!(text.is_char_boundary(text.len()));
        }
    }

    #[test]
    fn files_without_stage_refused_and_with_stage_plans() {
        let c = ClipContent { files: vec!["C:/tmp/a.txt".into()], ..Default::default() };
        assert_eq!(plan_paste(&c, &text_ctx(), PasteIntent::Files), Err(PasteRefusal::NoFileStage));
        let ctx = PasteContext { control: true, file_stage: true, ..Default::default() };
        let p = plan_paste(&c, &ctx, PasteIntent::Files).unwrap();
        assert_eq!(p.kind, ClipKind::Files);
        assert!(matches!(p.steps[0], PasteStep::StageFile { .. }));
    }

    #[test]
    fn summary_counts_kinds_without_body() {
        let c = ClipContent { text: Some("abc".into()), files: vec!["a".into()], ..Default::default() };
        let s = c.summary();
        assert_eq!(s.kinds, vec![ClipKind::Text, ClipKind::Files]);
        assert_eq!(s.file_count, 1);
    }
}
