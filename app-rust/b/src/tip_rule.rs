//! Pure rule for tooltip placement.

// Pick above only when it fits or is roomier. Always evaluate against the
// final top/bottom bounds; a squeezed ancestor can make both gaps negative.
pub fn tip_above(anchor_top: f64, anchor_bottom: f64, top: f64, bottom: f64, height: f64) -> bool {
    let below = bottom - anchor_bottom - 4.;
    let above = anchor_top - top - 4.;
    above >= height + 4. || above > below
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
