// Log retention limit editing and trimming rules.
// The input commits only on Enter or focusout; intermediate typing is a draft.
pub const DEFAULT: f64 = 1000.;
pub const MIN: f64 = 0.;
pub const MAX: f64 = 9999.;
pub const ZERO_EN: &str = "Log retention is 0, so no logs are shown. Change it in Log settings.";
pub const ZERO_ZH: &str = "日志保留条数为 0，不会显示日志。可在日志设置中修改。";

pub fn effective(limit: Option<f64>) -> f64 {
    limit.filter(|n| n.is_finite()).unwrap_or(DEFAULT)
}

pub fn display(limit: Option<f64>) -> String {
    effective(limit).to_string()
}

pub fn parse(raw: &str) -> Option<f64> {
    let text = raw.trim();
    if text.is_empty() { return None; }
    let value = text.parse::<f64>().ok()?;
    if !value.is_finite() || value < MIN || value > MAX { return None; }
    Some(if value == 0. { 0. } else { value })
}

// Positive values keep the newest n rows; 0 keeps none. Negative values are
// legacy Vue slice semantics: drop the oldest |n| rows.
pub fn keep_count(limit: Option<f64>, total: usize) -> usize {
    let n = effective(limit).trunc();
    if n < 0. { total.saturating_sub((-n) as usize) } else { n as usize }
}

pub fn is_zero(limit: Option<f64>) -> bool {
    effective(limit) == 0.
}

pub fn empty_message(limit: Option<f64>, chinese: bool) -> &'static str {
    if is_zero(limit) {
        if chinese { ZERO_ZH } else { ZERO_EN }
    } else if chinese { "暂无数据" } else { "No data" }
}

#[derive(Debug, PartialEq)]
pub enum Commit {
    Saved(f64),
    Unchanged,
    Invalid,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Finish {
    Enter,
    Focusout { focused: bool },
    Close,
}

// Window focus loss emits focusout too, but it must leave the draft alone.
pub fn finish(editor: &mut Editor, reason: Finish) -> Option<Commit> {
    match reason {
        Finish::Focusout { focused: false } => None,
        Finish::Enter | Finish::Focusout { focused: true } | Finish::Close => Some(editor.commit()),
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Editor {
    stored: Option<f64>,
    draft: String,
}

impl Editor {
    pub fn new(stored: Option<f64>) -> Self {
        Self { stored, draft: display(stored) }
    }

    pub fn edit(&mut self, raw: &str) {
        self.draft = raw.to_owned();
    }

    pub fn text(&self) -> &str {
        &self.draft
    }

    #[cfg(test)]
    pub fn stored(&self) -> Option<f64> {
        self.stored
    }

    pub fn sync(&mut self, stored: Option<f64>, keep_draft: bool) {
        self.stored = stored;
        if !keep_draft { self.draft = display(stored); }
    }

    pub fn commit(&mut self) -> Commit {
        match parse(&self.draft) {
            Some(value) => {
                self.draft = display(Some(value));
                if value != effective(self.stored) {
                    self.stored = Some(value);
                    Commit::Saved(value)
                } else {
                    Commit::Unchanged
                }
            }
            None => {
                self.draft = display(self.stored);
                Commit::Invalid
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partial_typing_does_not_apply_until_enter_or_focusout() {
        let mut editor = Editor::new(Some(1000.));
        for draft in ["2", "20", "200"] {
            editor.edit(draft);
            assert_eq!(editor.stored(), Some(1000.));
            assert_eq!(editor.text(), draft);
        }
        assert!(matches!(editor.commit(), Commit::Saved(200.)));
        assert_eq!(editor.stored(), Some(200.));
        assert_eq!(editor.text(), "200");

        // A focusout with an unchanged value is idempotent.
        assert!(matches!(editor.commit(), Commit::Unchanged));
        editor.edit("50");
        assert_eq!(editor.stored(), Some(200.));
        assert!(matches!(editor.commit(), Commit::Saved(50.)));
        assert_eq!(editor.stored(), Some(50.));
    }

    #[test]
    fn blank_and_invalid_inputs_do_not_save_and_restore_previous_value() {
        for raw in ["", "   ", "abc", "1e", "NaN", "inf", "-1", "-0.1", "10000", "9999.1", "1,000"] {
            let mut editor = Editor::new(Some(200.));
            editor.edit(raw);
            assert!(matches!(editor.commit(), Commit::Invalid), "{raw:?}");
            assert_eq!(editor.stored(), Some(200.));
            assert_eq!(editor.text(), "200");
        }
    }

    #[test]
    fn range_accepts_zero_to_9999() {
        let mut editor = Editor::new(Some(200.));
        for (raw, expected) in [("0", 0.), (" 9999 ", 9999.), ("200", 200.), ("1.5", 1.5)] {
            editor.edit(raw);
            match editor.commit() {
                Commit::Saved(value) => assert_eq!(value, expected),
                Commit::Unchanged => assert_eq!(effective(editor.stored()), expected),
                Commit::Invalid => panic!("rejected valid {raw:?}"),
            }
            assert_eq!(effective(editor.stored()), expected);
        }
        assert_eq!(parse("0"), Some(0.));
        assert_eq!(parse("9999"), Some(9999.));
        assert_eq!(parse("10000"), None);
        assert_eq!(parse("-1"), None);
    }

    #[test]
    fn old_zero_setting_stays_zero() {
        // 0 is a meaningful retention count in beta.14 and in the current
        // flush code, so cannot be mistaken for the old blank-input default.
        let mut editor = Editor::new(Some(0.));
        assert_eq!(editor.text(), "0");
        editor.edit("");
        assert!(matches!(editor.commit(), Commit::Invalid));
        assert_eq!(editor.stored(), Some(0.));
        assert_eq!(editor.text(), "0");
        assert_eq!(keep_count(Some(0.), 20), 0);
        assert_eq!(keep_count(None, 20), 1000);
    }

    #[test]
    fn keep_count_preserves_positive_zero_negative_and_default() {
        assert_eq!(keep_count(Some(200.), 500), 200);
        assert_eq!(keep_count(Some(9000.), 500), 9000);
        assert_eq!(keep_count(Some(0.), 500), 0);
        assert_eq!(keep_count(Some(-5.), 20), 15);
        assert_eq!(keep_count(Some(-50.), 20), 0);
        assert_eq!(keep_count(None, 1500), 1000);
        assert_eq!(keep_count(Some(1.9), 10), 1);
    }

    #[test]
    fn closing_settings_commits_valid_and_restores_invalid() {
        let mut editor = Editor::new(Some(1000.));
        editor.edit("2000");
        assert_eq!(finish(&mut editor, Finish::Close), Some(Commit::Saved(2000.)));
        assert_eq!(editor.stored(), Some(2000.));
        assert_eq!(editor.text(), "2000");
        editor.edit("bad");
        assert_eq!(finish(&mut editor, Finish::Close), Some(Commit::Invalid));
        assert_eq!(editor.stored(), Some(2000.));
        assert_eq!(editor.text(), "2000");
    }

    #[test]
    fn window_focus_loss_does_not_commit() {
        let mut editor = Editor::new(Some(1000.));
        editor.edit("2");
        assert_eq!(finish(&mut editor, Finish::Focusout { focused: false }), None);
        assert_eq!(editor.stored(), Some(1000.));
        assert_eq!(editor.text(), "2");
        assert_eq!(finish(&mut editor, Finish::Focusout { focused: true }), Some(Commit::Saved(2.)));
        assert_eq!(editor.stored(), Some(2.));
        editor.edit("50");
        assert_eq!(finish(&mut editor, Finish::Enter), Some(Commit::Saved(50.)));
        assert_eq!(editor.stored(), Some(50.));
    }

    #[test]
    fn zero_retention_message_only_for_zero() {
        assert_eq!(empty_message(Some(0.), true), "日志保留条数为 0，不会显示日志。可在日志设置中修改。");
        assert_eq!(empty_message(Some(0.), false), "Log retention is 0, so no logs are shown. Change it in Log settings.");
        assert_eq!(empty_message(None, true), "暂无数据");
        assert_eq!(empty_message(Some(1000.), false), "No data");
        assert_eq!(empty_message(Some(-5.), false), "No data");
        assert!(is_zero(Some(0.)));
        assert!(!is_zero(Some(1.)));
    }
}
