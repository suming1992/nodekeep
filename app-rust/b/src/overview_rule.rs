//! Pure rules for showing the stored overview setting after a save attempt.

pub fn style_option(stored: Option<&str>) -> &'static str {
    if stored == Some("space") { "space" } else { "flat" }
}

pub fn period_option(stored: Option<&str>) -> &'static str {
    match stored {
        Some("never") => "never",
        Some("week") => "week",
        Some("quarter") => "quarter",
        _ => "month",
    }
}

pub fn period_days(stored: Option<&str>) -> u32 {
    match period_option(stored) {
        "never" => 0,
        "week" => 7,
        "quarter" => 90,
        _ => 30,
    }
}

pub fn group_index(stored: Option<&str>, types: &[&str]) -> usize {
    stored.and_then(|value| types.iter().position(|item| *item == value)).unwrap_or(0)
}

pub fn api_index(stored: Option<&str>, api: &[&str], n: usize) -> usize {
    stored.and_then(|value| api.iter().position(|item| *item == value)).unwrap_or(usize::from(n == 1))
}

// A failed write leaves the stored switch value in place, so redraw that.
pub fn switch_after_save(failed: bool, wanted: bool, stored: bool) -> bool {
    if failed { stored } else { wanted }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stored_select_values_match_the_card_builders() {
        assert_eq!(style_option(None), "flat");
        assert_eq!(style_option(Some("flat")), "flat");
        assert_eq!(style_option(Some("space")), "space");
        assert_eq!(style_option(Some("other")), "flat");

        assert_eq!(period_option(None), "month");
        assert_eq!(period_option(Some("never")), "never");
        assert_eq!(period_option(Some("week")), "week");
        assert_eq!(period_option(Some("month")), "month");
        assert_eq!(period_option(Some("quarter")), "quarter");
        assert_eq!(period_option(Some("other")), "month");
        assert_eq!(period_days(None), 30);
        assert_eq!(period_days(Some("never")), 0);
        assert_eq!(period_days(Some("week")), 7);
        assert_eq!(period_days(Some("quarter")), 90);
        assert_eq!(period_days(Some("month")), 30);
        assert_eq!(period_days(Some("other")), 30);

        let types = ["sourceIP", "destination", "process", "outbound", "proxyGroup"];
        assert_eq!(group_index(None, &types), 0);
        assert_eq!(group_index(Some("sourceIP"), &types), 0);
        assert_eq!(group_index(Some("destination"), &types), 1);
        assert_eq!(group_index(Some("proxyGroup"), &types), 4);
        assert_eq!(group_index(Some("other"), &types), 0);

        let api = ["ipip.net", "ip.sb", "ipwho.is", "ipapi.is"];
        assert_eq!(api_index(None, &api, 0), 0);
        assert_eq!(api_index(None, &api, 1), 1);
        assert_eq!(api_index(None, &api, 2), 0);
        assert_eq!(api_index(Some("ip.sb"), &api, 0), 1);
        assert_eq!(api_index(Some("ipapi.is"), &api, 2), 3);
        assert_eq!(api_index(Some("other"), &api, 1), 1);
    }

    #[test]
    fn failed_switch_save_shows_stored_value() {
        assert!(switch_after_save(true, false, true));
        assert!(!switch_after_save(true, true, false));
        assert!(!switch_after_save(false, false, true));
        assert!(switch_after_save(false, true, false));
    }

    #[test]
    fn overview_restores_every_saved_control_after_failure() {
        let source = include_str!("overview.rs");
        let select = source
            .split("pub(super) fn ov_select(")
            .nth(1)
            .and_then(|s| s.split("pub(super) fn install_overview").next())
            .unwrap();
        for key in [
            "earth-visual-mode",
            "cache/connection-history-aggregation-type",
            "connection-history-auto-cleanup-interval",
            "ip-check-primary-api",
            "ip-check-secondary-api",
            "earth-ip-info-api",
        ] {
            assert!(select.contains(key), "ov_select must save {key}");
        }
        assert!(select.contains("self.save_ov_result("));
        assert!(select.contains("if failed"));
        assert!(select.contains("self.restore_ov_select(id)?"));
        assert!(select.contains("else if let Some(n)=lookup"));
        assert!(select.contains("checks::lookup(checks::source(n),true)"));

        let action = source
            .split("pub(super) fn ov_action(")
            .nth(1)
            .and_then(|s| s.split("pub(super) fn ov_select(").next())
            .unwrap();
        assert!(action.contains("\"ov-filter\"=>"));
        assert!(action.contains("self.save_ov_result(key,&wanted.to_string())"));
        assert!(action.contains("switch_after_save(failed,wanted,stored)"));
        assert!(action.contains("self.restore_ov_filter("));

        let restore = source
            .split("fn restore_ov_select(")
            .nth(1)
            .and_then(|s| s.split("fn refresh_network(").next())
            .unwrap();
        assert!(restore.contains("ov_display_value(id)"));
        assert!(restore.contains("sel.set_value(&value)"));
        assert!(restore.contains("crate::controls::sync(&sel)"));
        assert!(restore.contains("fn restore_ov_filter("));
        assert!(restore.contains("input.set_checked(checked)"));

        let statistics = include_str!("statistics.rs");
        assert!(statistics.contains("crate::overview_rule::group_index("));
        assert!(statistics.contains("crate::overview_rule::period_days("));
        assert!(statistics.contains("pub(super) fn selected_by()"));
        assert!(statistics.contains("pub(super) fn selected_period()"));
        let earth = include_str!("earth.rs");
        assert!(earth.contains("crate::overview_rule::style_option("));
        let checks = include_str!("checks.rs");
        assert!(checks.contains("crate::overview_rule::api_index("));
    }
}
