// Shared failure notice for connection, proxy and overview settings saves.
pub const ID: &str = "settings-save";

pub fn message(chinese: bool) -> &'static str {
    if chinese { "设置保存失败" } else { "Settings could not be saved" }
}

// The log page keeps its own inline notice. A successful settings save clears
// only the settings failure text, leaving copy/operation notices alone.
pub fn is_settings_save_failure(current: Option<&str>) -> bool {
    current.is_some_and(|text| text == message(true) || text == message(false))
}

// Overview card switches are drawn from stored order; redraw them after a
// failed write so the switches show the value that is actually stored.
pub fn redraw_card_switches(failed: bool) -> bool {
    failed
}

// Run a write and call the shared failure notice only when it returns Err.
pub fn save_or_notify(write: impl FnOnce() -> Result<(), ()>, notify: impl FnOnce()) -> bool {
    let failed = write().is_err();
    if failed { notify(); }
    failed
}

// Automatic disconnection keeps failed writes in memory for retry; return the
// pending value and notify on the same failure condition.
pub fn automatic_after_save(
    enabled: bool,
    write: impl FnOnce() -> Result<(), ()>,
    notify: impl FnOnce(),
) -> Option<bool> {
    let failed = write().is_err();
    if failed { notify(); }
    failed.then_some(enabled)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wording_matches_existing_save_notice() {
        assert_eq!(ID, "settings-save");
        assert_eq!(message(true), "设置保存失败");
        assert_eq!(message(false), "Settings could not be saved");
        let page = include_str!("log_page.rs");
        assert!(page.contains(message(true)) && page.contains(message(false)));
    }

    #[test]
    fn failed_save_reaches_notice_and_success_does_not() {
        let mut calls = 0;
        assert!(save_or_notify(|| Err(()), || calls += 1));
        assert_eq!(calls, 1);
        assert!(!save_or_notify(|| Ok(()), || calls += 1));
        assert_eq!(calls, 1);
    }

    #[test]
    fn automatic_save_failure_notifies_and_keeps_retry_value() {
        let mut calls = 0;
        assert_eq!(automatic_after_save(false, || Err(()), || calls += 1), Some(false));
        assert_eq!(calls, 1);
        assert_eq!(automatic_after_save(true, || Ok(()), || calls += 1), None);
        assert_eq!(calls, 1);
        assert_eq!(automatic_after_save(true, || Err(()), || calls += 1), Some(true));
        assert_eq!(calls, 2);
    }

    #[test]
    fn log_page_clears_only_settings_failure_after_success() {
        assert!(is_settings_save_failure(Some("设置保存失败")));
        assert!(is_settings_save_failure(Some("Settings could not be saved")));
        for other in [None, Some(""), Some("日志操作失败"), Some("Log operation failed"), Some("已复制"), Some("Copied")] {
            assert!(!is_settings_save_failure(other));
        }
        let page = include_str!("log_page.rs");
        assert!(page.contains("fn show_save_result"));
        assert!(page.contains("is_settings_save_failure"));
        assert!(page.matches("self.show_save_result(").count() >= 2);
    }

    #[test]
    fn overview_redraws_card_switches_only_after_failed_save() {
        assert!(redraw_card_switches(true));
        assert!(!redraw_card_switches(false));
        let source = include_str!("overview.rs");
        let reorder = source.split("fn reorder(").nth(1).and_then(|s| s.split("pub(super) fn ov_action").next()).unwrap();
        assert!(reorder.contains("redraw_card_switches(failed)"));
        assert!(reorder.contains("self.ov_rows()?"));
        let rows = source.split("fn ov_rows(").nth(1).and_then(|s| s.split("fn reorder(").next()).unwrap();
        assert!(rows.contains("if v{\"checked\"}else{\"\"}"));
        assert!(rows.contains("order()"));
    }

    #[test]
    fn settings_pages_use_the_shared_notice_path() {
        for source in [
            include_str!("connection_page.rs"),
            include_str!("proxy_page.rs"),
            include_str!("overview.rs"),
            include_str!("proxies.rs"),
        ] {
            assert!(source.contains("save_or_notify") || source.contains("automatic_after_save"));
            assert!(source.contains("save_failed"));
        }
    }
}
