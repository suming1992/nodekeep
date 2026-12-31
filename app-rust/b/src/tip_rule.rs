//! Pure rule for tooltip placement.

// Pick above only when it fits or is roomier. Always evaluate against the
// final top/bottom bounds; a squeezed ancestor can make both gaps negative.
pub fn tip_above(anchor_top: f64, anchor_bottom: f64, top: f64, bottom: f64, height: f64) -> bool {
    let below = bottom - anchor_bottom - 4.;
    let above = anchor_top - top - 4.;
    above >= height + 4. || above > below
}

// A tip inside a <label> must not forward the press or click to the labeled
// input/switch. Touch taps still need touchstart/touchend default handling so
// the browser emits mouseover (which opens the tip) before the compatibility
// mousedown/click that are cancelled here.
pub fn cancel_label_tip(kind: &str, inside_label: bool) -> bool {
    inside_label && matches!(kind, "mousedown" | "click")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tooltip_side_uses_final_bounds() {
        // Pressed toolbar leaves negative gaps (anchor shifted 0.5px down);
        // old placement chose above and then clamped to the viewport top.
        assert!(tip_above(8.5, 40.5, 16., 32., 34.));
        // After resetting to the viewport the same button puts the tip below.
        assert!(!tip_above(8.5, 40.5, 8., 792., 34.));
        assert!(!tip_above(8., 40., 8., 792., 34.));
        assert!(tip_above(760., 792., 8., 792., 34.));
    }

    #[test]
    fn label_tips_cancel_press_and_click_only_inside_labels() {
        assert!(cancel_label_tip("mousedown", true));
        assert!(cancel_label_tip("click", true));
        assert!(!cancel_label_tip("mousedown", false));
        assert!(!cancel_label_tip("click", false));
        for kind in ["mouseover", "mouseout", "focusin", "focusout", "keydown", "touchstart", "touchend", "pointerdown"] {
            assert!(!cancel_label_tip(kind, true), "{kind}");
        }
    }

    #[test]
    fn label_tip_sites_match_source_structure() {
        let controls = include_str!("controls.rs");
        assert!(controls.contains("tip_rule::cancel_label_tip"));
        assert!(controls.contains("target.closest(\"[data-tip]\")?.is_some_and(|tip| tip.closest(\"label\").ok().flatten().is_some())"));
        let backend = include_str!("backend.rs");
        assert!(backend.contains("let tip=if id==\"be-path\""));
        assert!(backend.contains("<label><span>{label}{tip}</span><input type={kind} id={id}"));
        let settings = include_str!("settings_page.rs");
        assert!(settings.contains("let help=if id==\"auto-import-settings\""));
        assert!(settings.contains("<label class=st-row><span>{label}{help}</span><input class=ui-switch type=checkbox role=switch id={id}></label>"));
        assert!(settings.contains("if !tip.is_empty(){label+=&format!(\" <button class=st-help data-tip='{tip}'"));
        assert!(settings.contains("<label for='{id}'>{label}</label>"));
        let log = include_str!("log_page.rs");
        assert!(log.contains(r#"<label for="log-enabled">{hide}</label><button type="button" id="log-help""#));
        let connections = include_str!("connection_settings.rs");
        assert!(connections.contains(r#"<label for="cn-hide">{}</label><button id="cn-help""#));
    }

    #[test]
    fn tooltip_never_takes_pointer_events() {
        let styles = include_str!("../../../tools/src/bin/nk-dashboard/styles.rs");
        let base: Vec<&str> = styles
            .split("\n.ui-tip {")
            .skip(1)
            .map(|block| block.split('}').next().unwrap())
            .collect();
        assert!(base.iter().any(|block| block.contains("pointer-events: none")));
        assert!(base.iter().all(|block| !block.contains("pointer-events: auto")));
        let scrollable = styles
            .split("\n.ui-tip[tabindex] {")
            .skip(1)
            .map(|block| block.split('}').next().unwrap())
            .collect::<Vec<_>>();
        assert_eq!(scrollable.len(), 1);
        assert!(!scrollable[0].contains("pointer-events"));
        assert!(scrollable[0].contains("overflow: auto"));
        let controls = include_str!("controls.rs");
        assert!(controls.contains("tip_rule::tip_above"));
        assert!(controls.contains("kind == \"mouseover\""));
    }
}
