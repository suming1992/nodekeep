use nodekeep_log_core::{append_tsv, summarize, Change, Command, LogCore, Record, DEFAULT_MAX_ROWS};

fn text(value: &str) -> Vec<u16> {
    value.encode_utf16().collect()
}

fn record(level: &str, message: &str) -> Record {
    Record {
        level: text(level),
        payload: text(message),
        time: text("12:00:00"),
        wire_level: None,
    }
}

fn start(core: &mut LogCore, generation: u64, level: &str) {
    assert!(core.apply(generation, Command::Start { level: text(level), paused: false }).cancel);
}

fn send(core: &mut LogCore, generation: u64, rows: &[(&str, &str)], reset: bool) -> Change {
    core.apply(generation, Command::Batch {
        rows: rows.iter().map(|(level, message)| record(level, message)).collect(),
        reset,
    })
}

fn flush(core: &mut LogCore, generation: u64, max_rows: f64) -> Change {
    core.apply(generation, Command::Flush { max_rows: Some(max_rows) })
}

fn sequences(core: &LogCore) -> Vec<u64> {
    core.rows().iter().map(|row| row.seq).collect()
}

#[test]
fn filters_before_numbering_and_formats_the_beta8_counterexample() {
    let mut core = LogCore::default();
    start(&mut core, 1, "info");
    let input = [("info", "A"), ("debug", "B"), ("info", "C")];
    assert_eq!(send(&mut core, 1, &input, false).admitted, [0, 2]);
    assert!(core.rows().is_empty());
    assert_eq!(flush(&mut core, 1, DEFAULT_MAX_ROWS).published, Some(2));
    assert_eq!(sequences(&core), [2, 1]);

    let (types, counts) = summarize(core.rows().iter().map(|row| {
        (row.record.level.as_slice(), row.record.payload.as_slice())
    }));
    assert_eq!(types.into_iter().map(String::from_utf16_lossy).collect::<Vec<_>>(), ["A", "C"]);
    assert_eq!(counts, [(text("info").as_slice(), 2)]);

    let mut output = Vec::new();
    for (index, row) in core.rows().iter().enumerate() {
        append_tsv(
            &mut output, index > 0, &text(&row.seq.to_string()), &row.record.time,
            &row.record.level, &row.record.payload,
        );
    }
    assert_eq!(
        String::from_utf16(&output).unwrap().into_bytes(),
        b"2    \t12:00:00\tinfo   \tC\n1    \t12:00:00\tinfo   \tA"
    );
}

#[test]
fn matches_all_thresholds_and_wire_order_including_silent_and_warn() {
    let levels = ["panic", "fatal", "error", "warning", "info", "debug", "trace"];
    let rows = levels.map(|level| (level, level));
    let mut core = LogCore::default();
    for (index, level) in levels.into_iter().chain(["SILENT", "WARN", "unknown"]).enumerate() {
        let expected = [1, 2, 3, 4, 5, 6, 7, 0, 4, 5][index];
        let generation = index as u64 + 1;
        start(&mut core, generation, level);
        assert_eq!(send(&mut core, generation, &rows, false).admitted.len(), expected);
        assert_eq!(core.max_sequence(), expected as u64);
    }

    start(&mut core, 20, "panic");
    let mut unknown_lower = record("info", "unknown enum below threshold");
    unknown_lower.wire_level = Some(-1);
    let mut unknown_higher = record("info", "unknown enum above threshold");
    unknown_higher.wire_level = Some(20);
    let delta = core.apply(20, Command::Batch {
        rows: vec![unknown_higher, unknown_lower, record("silent", "not a record level")],
        reset: false,
    });
    assert_eq!(delta.admitted, [1]);
}

#[test]
fn publishes_in_batches_with_default_and_changed_limits() {
    let mut core = LogCore::default();
    start(&mut core, 1, "debug");
    assert!(send(&mut core, 1, &vec![("debug", "x"); 999], false).schedule);
    assert_eq!(flush(&mut core, 1, DEFAULT_MAX_ROWS).published, Some(999));
    assert!(send(&mut core, 1, &vec![("debug", "y"); 12], false).schedule);
    assert_eq!(core.rows().len(), 999);
    assert_eq!(core.apply(1, Command::Flush { max_rows: None }).published, Some(1000));
    assert_eq!(core.rows().front().unwrap().seq, 1011);
    assert_eq!(core.rows().back().unwrap().seq, 12);
    assert_eq!(flush(&mut core, 1, 2.8).published, Some(2));
    assert_eq!(sequences(&core), [1011, 1010]);
    assert_eq!(flush(&mut core, 1, -1.0).published, Some(1));
    assert_eq!(flush(&mut core, 1, f64::NAN).published, Some(0));
}

#[test]
fn pause_clear_reconnect_and_backend_generation_keep_the_right_sequence() {
    let mut core = LogCore::default();
    start(&mut core, 1, "info");
    send(&mut core, 1, &[("info", "visible")], false);
    flush(&mut core, 1, DEFAULT_MAX_ROWS);
    send(&mut core, 1, &[("info", "pending")], false);
    core.apply(1, Command::Pause { paused: true, max_rows: None });
    assert!(send(&mut core, 1, &[("debug", "rejected"), ("info", "paused")], false).admitted.is_empty());
    assert_eq!(core.max_sequence(), 3);
    assert_eq!(flush(&mut core, 1, DEFAULT_MAX_ROWS).published, None);
    let resumed = core.apply(1, Command::Pause { paused: false, max_rows: None });
    assert!(resumed.cancel);
    assert_eq!(sequences(&core), [2, 1]);
    send(&mut core, 1, &[("info", "clear pending")], false);
    assert!(core.apply(1, Command::Clear).cancel);
    assert_eq!(flush(&mut core, 1, DEFAULT_MAX_ROWS).published, Some(0));

    send(&mut core, 1, &[("info", "old pending")], false);
    let reset = send(&mut core, 1, &[("info", "reconnect")], true);
    assert!(reset.cancel && reset.schedule && reset.dropped);
    flush(&mut core, 1, DEFAULT_MAX_ROWS);
    assert_eq!(sequences(&core), [6]);

    assert!(core.apply(1, Command::Stop).cancel);
    assert!(!send(&mut core, 1, &[("panic", "stopped")], true).schedule);
    start(&mut core, 2, "warning");
    assert!(!send(&mut core, 1, &[("panic", "stale")], true).schedule);
    send(&mut core, 2, &[("info", "rejected"), ("panic", "fresh")], false);
    flush(&mut core, 2, DEFAULT_MAX_ROWS);
    assert_eq!(sequences(&core), [1]);
}
