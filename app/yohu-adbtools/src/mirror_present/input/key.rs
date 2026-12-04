//! 键盘路由：DOM `code` → keycode，按住的键集合，`Text` 切包。
//!
//! **ASCII 判定不在这里**：产品策略（这段字符能否用 `Text` 送）在 UI 的
//! `input/classify.ts`。本文件只做两件协议侧的事：
//! 1. 把 `code` + `meta` 翻成 `Key` 消息（keycode 数值来自 `yohu-domain::mirror_key`）；
//! 2. 按 `INJECT_TEXT_MAX_LENGTH` 切包（线路约束，UTF-8 边界安全）。

use yohu_protocol::scrcpy::INJECT_TEXT_MAX_LENGTH;
use yohu_protocol::{MirrorControlMessage, MirrorKeyMeta};

/// 键盘路由：记住按下的键，失焦时能全部抬起。
#[derive(Debug, Default)]
pub(crate) struct KeyRoute {
    /// 按下的 keycode（用于 `release_all`）。
    down: Vec<u32>,
}

impl KeyRoute {
    pub(crate) fn any_down(&self) -> bool {
        !self.down.is_empty()
    }

    /// 一个按键事件 → 0..1 条 `Key` 消息。没有对应 keycode 的 `code` 返回空
    /// （调用方在 UI 侧已把它转成 `Text` 或剪贴板粘贴）。
    pub(crate) fn apply(
        &mut self,
        code: &str,
        down: bool,
        repeat: bool,
        meta: MirrorKeyMeta,
    ) -> Vec<MirrorControlMessage> {
        // 修饰键本身不发独立按键，只挂在 metaState 上。
        if yohu_domain::mirror_key::is_modifier_code(code) {
            return Vec::new();
        }
        let Some(keycode) = yohu_domain::mirror_key::keycode_of(code) else {
            return Vec::new();
        };
        if down {
            if !repeat && !self.down.contains(&keycode) {
                self.down.push(keycode);
            }
        } else {
            self.down.retain(|k| *k != keycode);
        }
        vec![MirrorControlMessage::Key {
            keycode,
            down,
            repeat: u32::from(repeat),
            meta_state: yohu_domain::mirror_key::meta_state(meta),
        }]
    }

    /// 抬全部按下的键（失焦 / 失控制 / 关捕获）。
    pub(crate) fn release_all(&mut self) -> Vec<MirrorControlMessage> {
        let keys = std::mem::take(&mut self.down);
        keys.into_iter()
            .map(|keycode| MirrorControlMessage::Key {
                keycode,
                down: false,
                repeat: 0,
                meta_state: 0,
            })
            .collect()
    }
}

/// 按 `INJECT_TEXT_MAX_LENGTH` 切包，切点落在 UTF-8 字符边界。
pub(crate) fn split_text(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut start = 0usize;
    while start < text.len() {
        let mut end = (start + INJECT_TEXT_MAX_LENGTH).min(text.len());
        while end > start && !text.is_char_boundary(end) {
            end -= 1;
        }
        if end == start {
            // 单字符就超过上限：不可能（UTF-8 最长 4 字节 < 300），保险起见前进一个字符。
            end = text[start..]
                .char_indices()
                .nth(1)
                .map(|(i, _)| start + i)
                .unwrap_or(text.len());
        }
        out.push(text[start..end].to_string());
        start = end;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use yohu_protocol::android_key;

    fn meta_none() -> MirrorKeyMeta {
        MirrorKeyMeta::default()
    }

    #[test]
    fn key_a_maps_to_keycode_with_down_and_up() {
        let mut r = KeyRoute::default();
        let down = r.apply("KeyA", true, false, meta_none());
        assert_eq!(
            down,
            vec![MirrorControlMessage::Key {
                keycode: android_key::A,
                down: true,
                repeat: 0,
                meta_state: 0
            }]
        );
        assert!(r.any_down());
        let up = r.apply("KeyA", false, false, meta_none());
        assert_eq!(up.len(), 1);
        assert!(!r.any_down());
    }

    #[test]
    fn shift_sets_meta_state() {
        let mut r = KeyRoute::default();
        let out = r.apply(
            "KeyA",
            true,
            false,
            MirrorKeyMeta {
                shift: true,
                ..Default::default()
            },
        );
        match &out[0] {
            MirrorControlMessage::Key { meta_state, .. } => {
                assert_eq!(*meta_state, yohu_protocol::android_meta::SHIFT);
            }
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn ctrl_sets_meta_state() {
        let mut r = KeyRoute::default();
        let out = r.apply(
            "KeyV",
            true,
            false,
            MirrorKeyMeta {
                ctrl: true,
                ..Default::default()
            },
        );
        match &out[0] {
            MirrorControlMessage::Key { meta_state, .. } => {
                assert_eq!(*meta_state, yohu_protocol::android_meta::CTRL);
            }
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn modifier_keys_are_not_sent_standalone() {
        let mut r = KeyRoute::default();
        assert!(r.apply("ShiftLeft", true, false, meta_none()).is_empty());
        assert!(r.apply("ControlLeft", true, false, meta_none()).is_empty());
        assert!(!r.any_down());
    }

    #[test]
    fn unknown_code_is_dropped() {
        let mut r = KeyRoute::default();
        assert!(r.apply("Unidentified", true, false, meta_none()).is_empty());
    }

    #[test]
    fn repeat_flag_becomes_repeat_field() {
        let mut r = KeyRoute::default();
        let first = r.apply("KeyA", true, false, meta_none());
        let again = r.apply("KeyA", true, true, meta_none());
        match (&first[0], &again[0]) {
            (
                MirrorControlMessage::Key { repeat: r1, .. },
                MirrorControlMessage::Key { repeat: r2, .. },
            ) => {
                assert_eq!(*r1, 0);
                assert_eq!(*r2, 1);
            }
            _ => panic!("unexpected"),
        }
        // repeat 不重复记入按下集合。
        assert_eq!(r.down.len(), 1);
    }

    #[test]
    fn release_all_lifts_every_held_key() {
        let mut r = KeyRoute::default();
        let _ = r.apply("KeyA", true, false, meta_none());
        let _ = r.apply("KeyB", true, false, meta_none());
        let out = r.release_all();
        assert_eq!(out.len(), 2);
        assert!(out
            .iter()
            .all(|m| matches!(m, MirrorControlMessage::Key { down: false, .. })));
        assert!(!r.any_down());
    }

    #[test]
    fn short_text_is_one_chunk() {
        assert_eq!(split_text("hello"), vec!["hello".to_string()]);
    }

    #[test]
    fn text_over_limit_is_split_into_300_byte_chunks() {
        let text = "a".repeat(350);
        let chunks = split_text(&text);
        assert_eq!(chunks.len(), 2);
        assert!(chunks.iter().all(|c| c.len() <= INJECT_TEXT_MAX_LENGTH));
        assert_eq!(chunks.concat(), text);
    }

    #[test]
    fn boundary_never_splits_a_multibyte_char() {
        // 每个字符 3 字节；299 个 'a' 后跟中文，切点会落在 300 附近。
        let text = format!("{}{}", "a".repeat(299), "中".repeat(10));
        let chunks = split_text(&text);
        assert!(chunks.iter().all(|c| c.len() <= INJECT_TEXT_MAX_LENGTH));
        assert_eq!(chunks.concat(), text);
        // 不出现替换字符。
        assert!(!chunks.iter().any(|c| c.contains('\u{FFFD}')));
    }

    #[test]
    fn empty_text_yields_no_chunks() {
        assert!(split_text("").is_empty());
    }
}
