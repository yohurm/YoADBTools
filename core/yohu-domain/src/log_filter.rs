//! 日志过滤匹配（ADR-v6-006）：wire [`LogFilter`] 的领域语义。
//!
//! protocol 只持有结构；导出与 UI `matchesWireFilter` 共用本层 + testdata/log_filter.json。回补读环不过滤。
//! Tag：`tag_contains` 按逗号 / 分号 / `|` 拆多针，任一 OrdinalIgnoreCase **精确**命中；空或仅分隔符 = 不限。

use yohu_protocol::{LogFilter, LogLine, LogScope};

/// 级别字母表（V→F）。与 testdata/log_levels.json、UI `LEVELS` 同一份；禁止再写第三份。
///
/// 这是 wire `LogLine.level` 合法集合的**唯一来源**（另加解析失败/未知优先级的 `'?'`）。
/// AS 的 Assert 优先级在解析层归一为 `'F'`，不进本表：否则过滤层不认它，
/// 会出现「core 写入一个领域层不认的级别」。
pub const LOG_LEVEL_LETTERS: [char; 6] = ['V', 'D', 'I', 'W', 'E', 'F'];

/// 单字符级别字母（大小写不敏感）是否属于 [`LOG_LEVEL_LETTERS`]。
/// 给解析层用：避免为了查表把单个 `char` 包成 `String`。
pub fn is_log_level_char(c: char) -> bool {
    LOG_LEVEL_LETTERS.contains(&c.to_ascii_uppercase())
}

/// 单字符级别 token（大小写不敏感）是否属于 [`LOG_LEVEL_LETTERS`]。
pub fn is_log_level_letter(token: &str) -> bool {
    let mut chars = token.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) => is_log_level_char(c),
        _ => false,
    }
}

/// ASCII 忽略大小写的子串匹配（ADR-v6-006：关键字 = OrdinalIgnoreCase 包含）。
/// 用字节级 `eq_ignore_ascii_case`，避免 Unicode `to_lowercase()` 对非 ASCII 的语义偏差。
pub(crate) fn contains_ascii_ignore_case(haystack: &str, needle: &str) -> bool {
    let h = haystack.as_bytes();
    let n = needle.as_bytes();
    if n.is_empty() {
        return true;
    }
    if n.len() > h.len() {
        return false;
    }
    h.windows(n.len())
        .any(|w| w.iter().zip(n).all(|(a, b)| a.eq_ignore_ascii_case(b)))
}

fn level_in_set(levels: &[char], line: char) -> bool {
    if levels.is_empty() {
        return true;
    }
    let needle = line.to_ascii_uppercase();
    levels
        .iter()
        .any(|item| item.to_ascii_uppercase() == needle)
}

fn is_tag_needle_sep(c: char) -> bool {
    matches!(c, ',' | '，' | '、' | ';' | '；' | '|')
}

/// 拆 `tag_contains`；空段丢掉。空结果 = 不限 Tag。空白留在针内。
pub fn parse_tag_needles(spec: &str) -> Vec<&str> {
    spec.split(is_tag_needle_sep)
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .collect()
}

/// 有有效针才写进 wire `tag_contains`。
pub fn tag_filter_active(spec: &str) -> bool {
    !parse_tag_needles(spec).is_empty()
}

/// 只保留 [`LOG_LEVEL_LETTERS`]，去重并按 V→F。空 = 不限级别。
pub fn normalize_log_levels<S, I>(input: I) -> Vec<char>
where
    S: AsRef<str>,
    I: IntoIterator<Item = S>,
{
    let mut seen = [false; LOG_LEVEL_LETTERS.len()];
    for raw in input {
        if !is_log_level_letter(raw.as_ref()) {
            continue;
        }
        let letter = raw
            .as_ref()
            .chars()
            .next()
            .expect("is_log_level_letter")
            .to_ascii_uppercase();
        if let Some(i) = LOG_LEVEL_LETTERS.iter().position(|&item| item == letter) {
            seen[i] = true;
        }
    }
    LOG_LEVEL_LETTERS
        .iter()
        .enumerate()
        .filter(|(i, _)| seen[*i])
        .map(|(_, c)| *c)
        .collect()
}

pub(crate) fn equals_ascii_ignore_case(a: &str, b: &str) -> bool {
    a.len() == b.len()
        && a.as_bytes()
            .iter()
            .zip(b.as_bytes())
            .all(|(x, y)| x.eq_ignore_ascii_case(y))
}

pub(crate) fn starts_with_ascii_ignore_case(haystack: &str, prefix: &str) -> bool {
    prefix.len() <= haystack.len()
        && haystack.as_bytes()[..prefix.len()]
            .iter()
            .zip(prefix.as_bytes())
            .all(|(x, y)| x.eq_ignore_ascii_case(y))
}

fn has_trailing_tag_sep(spec: &str) -> bool {
    spec.trim_end()
        .chars()
        .last()
        .is_some_and(is_tag_needle_sep)
}

/// 拆解为已提交针（精确匹配）与输入草稿针（前缀匹配）。
pub fn parse_tag_filter_needles(spec: &str) -> (Vec<&str>, Option<&str>) {
    let needles = parse_tag_needles(spec);
    if needles.is_empty() {
        return (Vec::new(), None);
    }
    if has_trailing_tag_sep(spec) {
        (needles, None)
    } else {
        let draft = needles.last().copied();
        let committed = needles[..needles.len() - 1].to_vec();
        (committed, draft)
    }
}

/// 每次查询预处理一次过滤条件。扫描未命中的行时无需创建 wire 字符串。
pub struct LogMatcher<'a> {
    filter: &'a LogFilter,
    tags: Vec<&'a str>,
    prefix: Option<&'a str>,
}

impl<'a> LogMatcher<'a> {
    pub fn new(filter: &'a LogFilter) -> Self {
        let (tags, prefix) = parse_tag_filter_needles(filter.tag_contains.as_deref().unwrap_or(""));
        Self {
            filter,
            tags,
            prefix,
        }
    }

    pub fn matches(&self, pid: u32, level: char, tag: &str, msg: &str) -> bool {
        if !level_in_set(&self.filter.levels, level) {
            return false;
        }
        match &self.filter.scope {
            LogScope::Pid { pid: wanted } if pid != *wanted => return false,
            LogScope::Package { pids } if !pids.contains(&pid) => return false,
            _ => {}
        }
        let tag_matches = (self.tags.is_empty() && self.prefix.is_none())
            || self
                .tags
                .iter()
                .any(|needle| equals_ascii_ignore_case(tag, needle))
            || self
                .prefix
                .is_some_and(|prefix| starts_with_ascii_ignore_case(tag, prefix));
        tag_matches
            && self
                .filter
                .message_contains
                .as_deref()
                .is_none_or(|needle| contains_ascii_ignore_case(msg, needle))
    }
}

/// 单行匹配和分页查询使用相同的匹配规则。
pub fn log_filter_matches(filter: &LogFilter, line: &LogLine) -> bool {
    LogMatcher::new(filter).matches(line.pid, line.level, &line.tag, &line.msg)
}

#[cfg(test)]
mod tests {
    use super::*;
    use yohu_protocol::LogLine;

    #[test]
    fn matches_shared_fixture() {
        #[derive(serde::Deserialize)]
        struct Case {
            line: LogLine,
            filter: LogFilter,
            expect: bool,
        }
        let cases: Vec<Case> =
            serde_json::from_str(include_str!("../testdata/log_filter.json")).expect("fixture");
        for (i, case) in cases.iter().enumerate() {
            assert_eq!(
                log_filter_matches(&case.filter, &case.line),
                case.expect,
                "case {i}"
            );
        }
    }

    #[test]
    fn known_levels_shared_fixture() {
        let letters: Vec<char> =
            serde_json::from_str(include_str!("../testdata/log_levels.json")).expect("fixture");
        assert_eq!(letters.as_slice(), LOG_LEVEL_LETTERS.as_slice());
        for letter in &letters {
            assert!(is_log_level_letter(&letter.to_string()));
            assert!(is_log_level_letter(
                &letter.to_ascii_lowercase().to_string()
            ));
            assert!(is_log_level_char(*letter));
            assert!(is_log_level_char(letter.to_ascii_lowercase()));
        }
        assert!(!is_log_level_letter(""));
        assert!(!is_log_level_letter("VV"));
        assert!(!is_log_level_letter("?"));
    }

    /// Assert（`A`）不属于级别词汇表：解析层必须把它归一为 `F`，
    /// 用户输入里的 `A` 也不得被当成合法级别（`normalize_log_levels` 丢弃它）。
    #[test]
    fn assert_letter_is_outside_the_vocabulary() {
        assert!(!LOG_LEVEL_LETTERS.contains(&'A'));
        assert!(!is_log_level_char('A'));
        assert!(!is_log_level_char('a'));
        assert_eq!(normalize_log_levels(["A"]), Vec::<char>::new());
        assert_eq!(normalize_log_levels(["A", "F"]), vec!['F']);
        assert_eq!(normalize_log_levels(["v", "E"]), vec!['V', 'E']);
    }
}
