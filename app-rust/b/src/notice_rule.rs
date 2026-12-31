// Existing notice behaviour when the same data-key is already shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoticeAction {
    UpdateText,
    Keep,
    Replace,
}

// The caller only reaches this after checking switch.is_none(), non-empty
// text and the same notice class. v4.0.4 updated info text in place; other
// notices are removed and recreated so their countdown starts again. The only
// addition here keeps an identical failure notice without replaying it.
pub fn action(kind: &str, text: &str, existing_text: Option<&str>) -> NoticeAction {
    if kind == "info" { return NoticeAction::UpdateText; }
    if kind == "failure" && existing_text == Some(text) { return NoticeAction::Keep; }
    NoticeAction::Replace
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identical_failure_keeps_existing_notice_without_replaying() {
        assert_eq!(action("failure", "Settings could not be saved", Some("Settings could not be saved")), NoticeAction::Keep);
        assert_eq!(action("failure", "设置保存失败", Some("设置保存失败")), NoticeAction::Keep);
    }

    #[test]
    fn different_failure_recreates_and_restarts_countdown() {
        assert_eq!(action("failure", "new failure", Some("old failure")), NoticeAction::Replace);
        assert_eq!(action("failure", "new failure", None), NoticeAction::Replace);
    }

    #[test]
    fn other_notice_kinds_match_v4_0_4() {
        assert_eq!(action("info", "new", Some("old")), NoticeAction::UpdateText);
        assert_eq!(action("info", "new", None), NoticeAction::UpdateText);
        assert_eq!(action("ok", "same", Some("same")), NoticeAction::Replace);
        assert_eq!(action("warn", "same", Some("same")), NoticeAction::Replace);
    }
}
