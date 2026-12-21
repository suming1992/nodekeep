// Reproduce the beta.11 ordering in grayling bba84f97, core/src/lib.rs:
// number and store all rows, then apply the info gate to the view only.
#[test]
fn beta11_numbers_before_the_info_gate() {
    let input = [("info", "A"), ("debug", "B"), ("info", "C")];
    let history: Vec<_> = input
        .iter()
        .enumerate()
        .rev()
        .map(|(index, &(level, payload))| (index + 1, level, payload))
        .collect();
    let visible: Vec<_> = history
        .iter()
        .filter(|row| row.1 == "info")
        .map(|row| (row.0, row.2))
        .collect();
    let tsv = history
        .iter()
        .map(|(seq, level, payload)| format!("{seq:<5}\t12:00:00\t{level:<7}\t{payload}"))
        .collect::<Vec<_>>()
        .join("\n");
    assert_eq!(visible, [(3, "C"), (1, "A")]);
    assert_eq!(tsv, "3    \t12:00:00\tinfo   \tC\n2    \t12:00:00\tdebug  \tB\n1    \t12:00:00\tinfo   \tA");
}
