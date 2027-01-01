// Parse actual workflows independently of the dashboard build and tools lock.
use yaml_rust2::{
    parser::{Event, MarkedEventReceiver, Parser},
    scanner::Marker,
    Yaml, YamlLoader,
};

const RELEASE: &str = include_str!("../../../.github/workflows/release.yml");
const VERIFY: &str = include_str!("../../../.github/workflows/verify.yml");
const DASHBOARD: &str = include_str!("../../../.github/workflows/dashboard-local.yml");
const INPUTS: [&str; 9] = [
    "verify_run_id", "verify_run_attempt", "expected_dist_sha256",
    "expected_sha256_file_sha256", "expected_build_info_sha256", "confirm_repository",
    "confirm_tag", "confirm_sha", "approval_record",
];
const OUTPUTS: [&str; 29] = [
    "target_repository", "main_sha", "tag", "package_name", "version", "release_title",
    "verify_workflow_id", "verify_workflow_path", "verify_workflow_blob_sha",
    "verify_workflow_sha256", "verify_run_id", "verify_run_attempt", "verify_run_url",
    "verify_artifact_id", "verify_artifact_name", "verify_artifact_outer_digest",
    "verify_artifact_size", "expected_dist_sha256", "expected_sha256_file_sha256",
    "expected_build_info_sha256", "notes_path", "notes_blob_sha", "notes_sha256",
    "license_sha256", "third_party_notices_sha256", "dist_file_count",
    "dist_manifest_sha256", "approval_record", "target_commitish",
];

#[derive(Default)]
struct Syntax { invalid: bool }

impl MarkedEventReceiver for Syntax {
    fn on_event(&mut self, event: Event, _: Marker) {
        self.invalid |= match event {
            Event::Alias(_) => true,
            Event::Scalar(value, _, anchor, tag) => value == "<<" || anchor != 0 || tag.is_some(),
            Event::SequenceStart(anchor, tag) | Event::MappingStart(anchor, tag) =>
                anchor != 0 || tag.is_some(),
            _ => false,
        };
    }
}

fn safe_values(y: &Yaml) -> bool {
    match y {
        Yaml::Hash(map) => map.iter().all(|(k,v)| {
            k.as_str().is_some_and(|s| !matches!(s, "environment" | "secrets"))
                && safe_values(v)
        }),
        Yaml::Array(items) => items.iter().all(safe_values),
        Yaml::String(s) => !s.to_lowercase().contains("secrets.") && s != "write",
        _ => true,
    }
}

fn parse(text: &str) -> Option<Yaml> {
    let mut syntax = Syntax::default();
    Parser::new_from_str(text).load(&mut syntax, true).ok()?;
    if syntax.invalid { return None; }
    let mut docs = YamlLoader::load_from_str(text).ok()?;
    if docs.len() != 1 { return None; }
    docs.pop().filter(safe_values)
}

fn keys(y: &Yaml) -> Option<Vec<&str>> {
    y.as_hash()?.keys().map(Yaml::as_str).collect()
}

fn lock(text: &str) -> Option<()> {
    let y = parse(text)?;
    let pre = &y["jobs"]["preflight"];
    let inputs = &y["on"]["workflow_dispatch"]["inputs"];
    let steps = pre["steps"].as_vec()?;
    let mut locks = steps.iter().filter(|s| s["id"].as_str() == Some("lock"));
    let env = &locks.next()?["env"];
    if locks.next().is_some() || keys(&y["on"])? != ["workflow_dispatch"]
        || keys(inputs)? != INPUTS || keys(&pre["outputs"])? != OUTPUTS
        || keys(&y["jobs"])? != ["preflight","publish"]
        || !y["permissions"].as_hash()?.is_empty()
        || pre["permissions"] != parse("contents: read\nactions: read")?
        || y["jobs"]["publish"]["if"].as_bool()? || y["jobs"]["publish"]["needs"].as_str()? != "preflight"
        || env.as_hash()?.len() != 10 || env["GH_TOKEN"].as_str()? != "${{ github.token }}" {
        return None;
    }
    for name in INPUTS {
        if !inputs[name]["required"].as_bool()? || inputs[name]["type"].as_str()? != "string"
            || keys(&inputs[name])? != ["description","required","type"]
            || env[name.to_uppercase().as_str()].as_str()? != format!("${{{{ inputs.{name} }}}}") {
            return None;
        }
    }
    for name in OUTPUTS {
        if pre["outputs"][name].as_str()? != format!("${{{{ steps.lock.outputs.{name} }}}}") {
            return None;
        }
    }
    Some(())
}

#[test]
fn r234_release_lock() {
    assert_eq!(lock(RELEASE), Some(()));
    for name in OUTPUTS {
        let from = format!("steps.lock.outputs.{name} }}");
        let bad = RELEASE.replacen(&from, "steps.lock.outputs.wrong }", 1);
        assert_ne!(bad, RELEASE);
        assert!(lock(&bad).is_none(), "{name}");
    }
    for name in INPUTS {
        let bad = RELEASE.replacen(&format!("inputs.{name} }}"), "inputs.wrong }", 1);
        assert_ne!(bad, RELEASE);
        assert!(lock(&bad).is_none(), "{name}");
    }
}

#[test]
fn r234_reject_ambiguous_yaml() {
    for bad in ["x: &id 1\ny: *id", "x: &id {}", "x: &id []", "x: &id 1", "x: !!str true",
        "<<: {x: 1}", "x: 1\n---\ny: 2", "x: 1\n\"\\x78\": 2", "x: [", "true: x",
        "contents: \"wr\\x69te\"", "environment: prod", "token: ${{ secrets.PAT }}"] {
        assert!(parse(bad).is_none(), "{bad}");
    }
}

#[test]
fn r234_verify_and_dashboard() {
    let verify = parse(VERIFY).unwrap();
    assert_eq!(keys(&verify["jobs"]).unwrap(), ["policy","tools","workflows","browser-data","panel","globe","panel-wasm"]);
    assert_eq!(keys(&verify["on"]).unwrap(), ["pull_request","push","workflow_dispatch","workflow_call"]);
    assert_eq!(verify["permissions"], parse("contents: read").unwrap());
    assert_eq!(dashboard_contract(DASHBOARD), Some(()));
}

const BUILD: &str = r#"set -euo pipefail
rustup toolchain install 1.101.0 --profile minimal
cargo +1.101.0 fetch --locked --manifest-path tools/Cargo.toml
cargo +1.101.0 build --offline --locked --manifest-path tools/Cargo.toml --bin nk-release
/usr/bin/curl -V
"#;

fn release_contract(text: &str) -> Option<()> {
    lock(text)?;
    let y = parse(text)?;
    let pre = &y["jobs"]["preflight"];
    let steps = pre["steps"].as_vec()?;
    // Whitelist complete decoded step shapes. An extra key such as env,
    // continue-on-error, shell or if must not change the execution boundary.
    if keys(&y)? != ["name","on","permissions","concurrency","jobs"]
        || keys(&y["on"]["workflow_dispatch"])? != ["inputs"]
        || y["concurrency"] != parse("group: nodekeep-release\ncancel-in-progress: false")?
        || keys(pre)? != ["if","runs-on","timeout-minutes","permissions","outputs","steps"]
        || pre["runs-on"].as_str()? != "ubuntu-latest"
        || pre["if"].as_str()? != "github.repository == 'suming1992/nodekeep' && github.ref == 'refs/heads/main'"
        || steps.len() != 3
        || steps[0] != parse("uses: actions/checkout@v6\nwith:\n  ref: ${{ github.sha }}\n  persist-credentials: false")?
        || keys(&steps[1])? != ["name","run"] || steps[1]["run"].as_str()? != BUILD
        || keys(&steps[2])? != ["name","id","env","run"]
        || steps[2]["run"].as_str()? != "tools/target/debug/nk-release preflight"
        || y["jobs"]["publish"] != parse(r#"needs: preflight
if: false
runs-on: ubuntu-latest
permissions: {}
steps:
  - run: |
      echo 'Automatic publication is disabled'
      exit 1
"#)? {
        return None;
    }
    Some(())
}

#[test]
fn r234_publish_has_no_capabilities() {
    assert!(release_contract(RELEASE).is_some());
    for (from,to) in [
        ("    if: false\n", ""),
        ("if: false", "if: true"),
        ("if: false", "if: 'false'"),
        ("    permissions: {}", "    permissions: {contents: read}"),
        ("    permissions: {}", "    permissions: {contents: write}"),
        ("    permissions: {}", "    permissions: {}\n    environment: production"),
        ("    permissions: {}", "    permissions: {}\n    env: {GH_TOKEN: dummy}"),
        ("      - run: |", "      - uses: actions/checkout@v6\n      - run: |"),
        ("exit 1", "exit 0"),
    ] {
        let bad = RELEASE.replacen(from,to,1);
        assert_ne!(bad, RELEASE);
        assert!(release_contract(&bad).is_none(), "{to}");
    }
}

#[test]
fn r234_preflight_has_one_read_only_execution() {
    for (from,to) in [
        ("actions: read", "actions: write"),
        ("persist-credentials: false", "persist-credentials: true"),
        ("      - name: Compile", "      - uses: actions/cache@v4\n      - name: Compile"),
        ("        run: |", "        env: {GH_TOKEN: dummy}\n        run: |"),
        ("        id: lock", "        continue-on-error: true\n        id: lock"),
        ("github.token", "secrets.PAT"),
        ("tools/target/debug/nk-release preflight", "cargo build"),
        ("tools/target/debug/nk-release preflight", "tools/target/debug/nk-release publish"),
        ("approval_record:", "release_notes_file:"),
    ] {
        let bad = RELEASE.replacen(from,to,1);
        assert_ne!(bad, RELEASE);
        assert!(release_contract(&bad).is_none(), "{to}");
    }
}

fn verify_contract(text: &str) -> Option<()> {
    let v = parse(text)?;
    let jobs = &v["jobs"];
    let names = ["policy","tools","workflows","browser-data","panel","globe","panel-wasm"];
    let triggers = parse("pull_request:\npush:\n  branches: [main]\nworkflow_dispatch:\nworkflow_call:\n")?;
    if keys(&v)? != ["name","on","permissions","jobs"] || v["on"] != triggers || keys(jobs)? != names {
        return None;
    }
    for name in names {
        let job = &jobs[name];
        if keys(job)? != ["runs-on","timeout-minutes","steps"]
            || job["runs-on"].as_str()? != "ubuntu-latest"
            || job["timeout-minutes"].as_i64()? != 25 {
            return None;
        }
        let steps = job["steps"].as_vec()?;
        if steps.len() != 6
            || steps[0] != parse("uses: actions/checkout@v6\nwith:\n  fetch-depth: 0\n  persist-credentials: false")?
            || keys(&steps[1])? != ["run"] || steps[1]["run"].as_str()? != "rustc -V"
            || keys(&steps[2])? != ["name","run"]
            || steps[2]["name"].as_str()? != "Compile source policy with the runner Rust toolchain"
            || steps[2]["run"].as_str()? != r#"rustc --edition=2021 tools/src/bin/policy.rs -o "$RUNNER_TEMP/nodekeep-policy""#
            || keys(&steps[3])? != ["name","run"]
            || steps[3]["name"].as_str()? != "Check tracked sources and workflow pins"
            || steps[3]["run"].as_str()? != "\"$RUNNER_TEMP/nodekeep-policy\"" {
            return None;
        }
        for (i, step) in steps.iter().enumerate().skip(1) {
            if i != 1 && keys(step)? != ["name","run"] { return None; }
            let run = step["run"].as_str()?;
            // The checker must run before any test code. The only post-test use allowed
            // is browser-data's final --eight log check on that job's own log.
            if i >= 4 && run.contains("nodekeep-policy") {
                let browser_eight = name == "browser-data" && i == 5
                    && run.matches("nodekeep-policy").count() == 1
                    && run.lines().last() == Some("\"$RUNNER_TEMP/nodekeep-policy\" --eight \"$RUNNER_TEMP/browser-data.log\"");
                if !browser_eight { return None; }
            }
            if run.contains("cargo +1.101.0 test") && i != 5 { return None; }
            if run.contains("cargo +1.101.0 build") && i != 5 { return None; }
            if run.contains("rustup ") && i != 4 { return None; }
            if run.contains("cargo +1.101.0 fetch") && i != 4 { return None; }
            if run.contains("--test tools/src/bin/policy.rs") && i != 4 { return None; }
            if run.contains("--test tools/src/bin/policy.rs") && name != "policy" { return None; }
            if run.contains("cargo +1.101.0 test") && name == "policy" { return None; }
        }
    }
    let expected = [
        ("policy", 4, "Compile policy tests",
            r#"rustc --edition=2021 --test tools/src/bin/policy.rs -o "$RUNNER_TEMP/policy-tests""#),
        ("policy", 5, "Run policy rejection tests", r#""$RUNNER_TEMP/policy-tests""#),
        ("tools", 4, "Prepare pinned Rust and locked test dependencies",
            "set -euo pipefail\nrustup toolchain install 1.101.0 --profile minimal\ncargo +1.101.0 fetch --locked --manifest-path tools/Cargo.toml\n"),
        ("tools", 5, "Test all tools offline",
            "set -euo pipefail\ncargo +1.101.0 test --offline --locked --manifest-path tools/Cargo.toml\n"),
        ("workflows", 4, "Prepare pinned Rust and locked test dependencies",
            "set -euo pipefail\nrustup toolchain install 1.101.0 --profile minimal\ncargo +1.101.0 fetch --locked --manifest-path tools/tests/workflows/Cargo.toml\n"),
        ("workflows", 5, "Test workflow contracts offline",
            "set -euo pipefail\ncargo +1.101.0 test --offline --locked --manifest-path tools/tests/workflows/Cargo.toml\n"),
        ("browser-data", 4, "Prepare pinned Rust and locked test dependencies",
            "set -euo pipefail\nrustup toolchain install 1.101.0 --profile minimal\ncargo +1.101.0 fetch --locked --manifest-path tools/tests/browser/Cargo.toml\n"),
        ("browser-data", 5, "Test browser pure data offline",
            "set -euo pipefail\ncargo +1.101.0 test --offline --locked --manifest-path tools/tests/browser/Cargo.toml --lib -- --exact cdp::synthetic_dom_responses cdp::input_and_timeout_data cdp::page_event_cleanup launch::offline_policy mock::clear_live_history mock::golden_frames tests::standards websocket::rfc_sample | tee \"$RUNNER_TEMP/browser-data.log\"\n\"$RUNNER_TEMP/nodekeep-policy\" --eight \"$RUNNER_TEMP/browser-data.log\"\n"),
        ("panel", 4, "Prepare pinned Rust and locked test dependencies",
            "set -euo pipefail\nrustup toolchain install 1.101.0 --profile minimal\ncargo +1.101.0 fetch --locked --manifest-path app-rust/b/Cargo.toml\n"),
        ("panel", 5, "Test dashboard units offline",
            "set -euo pipefail\ncargo +1.101.0 test --offline --locked --manifest-path app-rust/b/Cargo.toml --lib\n"),
        ("globe", 4, "Prepare pinned Rust and locked test dependencies",
            "set -euo pipefail\nrustup toolchain install 1.101.0 --profile minimal\ncargo +1.101.0 fetch --locked --manifest-path app-rust/b/Cargo.toml\n"),
        ("globe", 5, "Test globe units offline",
            "set -euo pipefail\ncargo +1.101.0 test --offline --locked --manifest-path app-rust/b/Cargo.toml --example globe\n"),
        ("panel-wasm", 4, "Prepare pinned Rust and locked test dependencies",
            "set -euo pipefail\nrustup toolchain install 1.101.0 --profile minimal --target wasm32-unknown-unknown\ncargo +1.101.0 fetch --locked --manifest-path app-rust/b/Cargo.toml\n"),
        ("panel-wasm", 5, "Compile dashboard wasm targets offline",
            "set -euo pipefail\ncargo +1.101.0 build --offline --locked --release --target wasm32-unknown-unknown --manifest-path app-rust/b/Cargo.toml --lib --example globe --example offline\n"),
    ];
    for (name, index, title, run) in expected {
        let step = &jobs[name]["steps"][index];
        if step["name"].as_str()? != title || step["run"].as_str()? != run { return None; }
    }
    Some(())
}

#[test]
fn r234_verify_runs_both_suites() {
    assert!(verify_contract(VERIFY).is_some());
    for from in ["test --offline --locked --manifest-path tools/Cargo.toml",
        "test --offline --locked --manifest-path tools/tests/workflows/Cargo.toml",
        "set -euo pipefail", "nodekeep-policy\"", "fetch-depth: 0",
        "fetch --locked --manifest-path app-rust/b/Cargo.toml",
        "Compile policy tests", "Check tracked sources and workflow pins",
        "Prepare pinned Rust and locked test dependencies",
        "Test browser pure data offline", "Test dashboard units offline", "Test globe units offline",
        "Compile dashboard wasm targets offline",
        "cargo +1.101.0 test --offline --locked --manifest-path app-rust/b/Cargo.toml --lib",
        "cargo +1.101.0 test --offline --locked --manifest-path app-rust/b/Cargo.toml --example globe",
        "rustup toolchain install 1.101.0 --profile minimal --target wasm32-unknown-unknown",
        "cargo +1.101.0 build --offline --locked --release --target wasm32-unknown-unknown --manifest-path app-rust/b/Cargo.toml --lib --example globe --example offline"] {
        let bad = VERIFY.replacen(from,"true",1);
        assert_ne!(bad,VERIFY);
        assert!(verify_contract(&bad).is_none(), "{from}");
    }
    for from in ["  policy:\n", "  globe:\n", "  panel:\n", "  panel-wasm:\n"] {
        let bad = VERIFY.replacen(from, "  other:\n", 1);
        assert_ne!(bad, VERIFY);
        assert!(verify_contract(&bad).is_none(), "{from}");
    }
    let extra_check = "          \"$RUNNER_TEMP/nodekeep-policy\"\n";
    for (job, run) in [
        ("tools", "          set -euo pipefail\n          cargo +1.101.0 test --offline --locked --manifest-path tools/Cargo.toml\n"),
        ("workflows", "          set -euo pipefail\n          cargo +1.101.0 test --offline --locked --manifest-path tools/tests/workflows/Cargo.toml\n"),
        ("panel", "          set -euo pipefail\n          cargo +1.101.0 test --offline --locked --manifest-path app-rust/b/Cargo.toml --lib\n"),
        ("globe", "          set -euo pipefail\n          cargo +1.101.0 test --offline --locked --manifest-path app-rust/b/Cargo.toml --example globe\n"),
    ] {
        let bad = VERIFY.replacen(run, &format!("{run}{extra_check}"), 1);
        assert_ne!(bad, VERIFY, "{job}");
        assert!(verify_contract(&bad).is_none(), "checker after {job} test");
    }
    let eight = "          \"$RUNNER_TEMP/nodekeep-policy\" --eight \"$RUNNER_TEMP/browser-data.log\"\n";
    let browser_prepare = "          set -euo pipefail\n          rustup toolchain install 1.101.0 --profile minimal\n          cargo +1.101.0 fetch --locked --manifest-path tools/tests/browser/Cargo.toml\n";
    let bad = VERIFY.replacen(browser_prepare, &format!("{browser_prepare}{extra_check}"), 1);
    assert_ne!(bad, VERIFY);
    assert!(verify_contract(&bad).is_none(), "checker in browser-data prepare");
    let browser_test = "          set -euo pipefail\n          cargo +1.101.0 test --offline --locked --manifest-path tools/tests/browser/Cargo.toml --lib -- --exact cdp::synthetic_dom_responses cdp::input_and_timeout_data cdp::page_event_cleanup launch::offline_policy mock::clear_live_history mock::golden_frames tests::standards websocket::rfc_sample | tee \"$RUNNER_TEMP/browser-data.log\"\n";
    let bad = VERIFY.replacen(browser_test, &format!("{browser_test}{extra_check}{eight}"), 1);
    assert_ne!(bad, VERIFY);
    assert!(verify_contract(&bad).is_none(), "two browser-data --eight checks");
    let panel_test = "          set -euo pipefail\n          cargo +1.101.0 test --offline --locked --manifest-path app-rust/b/Cargo.toml --lib\n";
    let bad = VERIFY.replacen(panel_test, &format!("{panel_test}{eight}"), 1);
    assert_ne!(bad, VERIFY);
    assert!(verify_contract(&bad).is_none(), "panel --eight after test");
    let bad = VERIFY.replacen(eight, "          \"$RUNNER_TEMP/nodekeep-policy\" --eight\n", 1);
    assert_ne!(bad, VERIFY);
    assert!(verify_contract(&bad).is_none(), "browser --eight missing log path");
    let extra_step = "      - name: Extra checker\n        run: '\"$RUNNER_TEMP/nodekeep-policy\"'\n";
    let bad = VERIFY.replacen(panel_test, &format!("{panel_test}{extra_step}"), 1);
    assert_ne!(bad, VERIFY);
    assert!(verify_contract(&bad).is_none(), "extra checker step after panel test");
}

#[test]
fn verify_trigger_contract() {
    assert!(verify_contract(VERIFY).is_some());
    assert!(VERIFY.contains("  push:\n    branches: [main]\n"));
    let check = |label: &str, from: &str, to: &str| {
        let bad = VERIFY.replacen(from, to, 1);
        assert_ne!(bad, VERIFY, "{label}");
        assert!(verify_contract(&bad).is_none(), "{label}");
        println!("rejected: {label}");
    };
    check("rename push branch", "    branches: [main]\n", "    branches: [master]\n");
    check("add push paths-ignore all", "    branches: [main]\n", "    branches: [main]\n    paths-ignore: ['**']\n");
    check("add push paths all", "    branches: [main]\n", "    branches: [main]\n    paths: ['**']\n");
    check("add push branch", "    branches: [main]\n", "    branches: [main, dev]\n");
    check("add push branches-ignore all", "    branches: [main]\n", "    branches: [main]\n    branches-ignore: ['**']\n");
    check("remove push branches filter", "  push:\n    branches: [main]\n", "  push:\n");
    check("remove push event", "  push:\n    branches: [main]\n", "");
    check("push branches scalar", "    branches: [main]\n", "    branches: main\n");
    check("add pull_request paths-ignore", "  pull_request:\n", "  pull_request:\n    paths-ignore: ['**']\n");
    check("add pull_request types", "  pull_request:\n", "  pull_request:\n    types: [opened]\n");
    check("add schedule event", "  workflow_call:\n", "  workflow_call:\n  schedule:\n    - cron: '0 0 * * *'\n");
    check("remove workflow_call event", "  workflow_call:\n", "");
    check("add workflow_dispatch inputs", "  workflow_dispatch:\n", "  workflow_dispatch:\n    inputs:\n      x:\n        description: x\n");
}

#[test]
fn browser_data_contract() {
    for (label, old, new) in [
        ("remove fetch", "          cargo +1.101.0 fetch --locked --manifest-path tools/tests/browser/Cargo.toml\n", ""),
        ("remove test", "          cargo +1.101.0 test --offline --locked --manifest-path tools/tests/browser/Cargo.toml --lib -- --exact cdp::synthetic_dom_responses cdp::input_and_timeout_data cdp::page_event_cleanup launch::offline_policy mock::clear_live_history mock::golden_frames tests::standards websocket::rfc_sample | tee \"$RUNNER_TEMP/browser-data.log\"\n", ""),
        ("remove count", "          \"$RUNNER_TEMP/nodekeep-policy\" --eight \"$RUNNER_TEMP/browser-data.log\"\n", ""),
        ("missing --eight", "\"$RUNNER_TEMP/nodekeep-policy\" --eight \"$RUNNER_TEMP/browser-data.log\"", "\"$RUNNER_TEMP/nodekeep-policy\" \"$RUNNER_TEMP/browser-data.log\""),
        ("wrong count", "--eight", "--seven"),
        ("eight without log", "\"$RUNNER_TEMP/nodekeep-policy\" --eight \"$RUNNER_TEMP/browser-data.log\"", "\"$RUNNER_TEMP/nodekeep-policy\" --eight"),
        ("ignored", "--exact", "--ignored --exact"),
        ("missing name", " mock::golden_frames", ""),
    ] {
        let changed = VERIFY.replacen(old, new, 1);
        assert_ne!(changed, VERIFY, "{label}");
        assert!(verify_contract(&changed).is_none(), "{label}");
        println!("rejected: {label}");
    }
}

#[test]
fn panel_wasm_contract() {
    assert!(verify_contract(VERIFY).is_some());
    let start = VERIFY.find("  panel-wasm:\n").unwrap();
    let (head, job) = VERIFY.split_at(start);
    let check = |label: &str, bad: String| {
        assert_ne!(bad, VERIFY, "{label}");
        assert!(verify_contract(&bad).is_none(), "{label}");
        println!("rejected: {label}");
    };
    check("delete panel-wasm job", head.to_owned());
    let change = |from: &str, to: &str| {
        let edited = job.replacen(from, to, 1);
        assert_ne!(edited, job, "{from}");
        format!("{head}{edited}")
    };
    let build = "cargo +1.101.0 build --offline --locked --release --target wasm32-unknown-unknown --manifest-path app-rust/b/Cargo.toml --lib --example globe --example offline";
    assert!(job.contains(build));
    check("change command", change("cargo +1.101.0 build", "cargo +1.101.0 check"));
    check("remove --locked", change("build --offline --locked --release", "build --offline --release"));
    check("remove --offline", change("build --offline --locked --release", "build --locked --release"));
    check("remove lib", change(" --lib --example globe", " --example globe"));
    check("remove globe", change(" --example globe --example offline", " --example offline"));
    check("remove offline", change(" --example globe --example offline", " --example globe"));
    check("job if false", change("  panel-wasm:\n", "  panel-wasm:\n    if: false\n"));
    check("step if false", change("      - name: Compile dashboard wasm targets offline\n",
        "      - name: Compile dashboard wasm targets offline\n        if: false\n"));
    check("step continue-on-error", change("      - name: Compile dashboard wasm targets offline\n",
        "      - name: Compile dashboard wasm targets offline\n        continue-on-error: true\n"));
    check("job continue-on-error", change("    timeout-minutes: 25\n",
        "    timeout-minutes: 25\n    continue-on-error: true\n"));
    check("command or true", change(" --example offline\n", " --example offline || true\n"));
    let prepare = "          set -euo pipefail\n          rustup toolchain install 1.101.0 --profile minimal --target wasm32-unknown-unknown\n          cargo +1.101.0 fetch --locked --manifest-path app-rust/b/Cargo.toml\n";
    let build_line = "          cargo +1.101.0 build --offline --locked --release --target wasm32-unknown-unknown --manifest-path app-rust/b/Cargo.toml --lib --example globe --example offline\n";
    let moved = job.replacen(prepare, "          set -euo pipefail\n", 1);
    assert_ne!(moved, job, "move prepare out");
    let moved = moved.replacen(build_line, &format!("{build_line}          rustup toolchain install 1.101.0 --profile minimal --target wasm32-unknown-unknown\n          cargo +1.101.0 fetch --locked --manifest-path app-rust/b/Cargo.toml\n"), 1);
    assert_ne!(moved, job, "move downloads in");
    check("move downloads to last step", format!("{head}{moved}"));
    check("remove target download", change(
        "rustup toolchain install 1.101.0 --profile minimal --target wasm32-unknown-unknown",
        "rustup toolchain install 1.101.0 --profile minimal"));
    check("add cache step", change("      - name: Prepare pinned Rust and locked test dependencies\n",
        "      - uses: actions/cache@v4\n      - name: Prepare pinned Rust and locked test dependencies\n"));
    check("extra env", change("      - name: Compile dashboard wasm targets offline\n",
        "      - name: Compile dashboard wasm targets offline\n        env:\n          EXTRA: '1'\n"));
    check("extra step", change("      - name: Compile dashboard wasm targets offline\n",
        "      - run: true\n      - name: Compile dashboard wasm targets offline\n"));
}

const DASHBOARD_EXPECTED: &str = r#"name: Build stable Rust dashboard
on:
  workflow_dispatch:

permissions:
  contents: read

jobs:
  package:
    if: github.ref == 'refs/heads/main'
    runs-on: ubuntu-24.04
    timeout-minutes: 60
    env:
      NODEKEEP_FONT_ARCHIVE: ${{ github.workspace }}/../beta14-dist.zip
    steps:
      - uses: actions/checkout@v6
        with:
          persist-credentials: false
      - name: Compile policy and check the target
        run: |
          set -euo pipefail
          rustc --edition=2021 tools/src/bin/policy.rs -o "$RUNNER_TEMP/nodekeep-policy"
          "$RUNNER_TEMP/nodekeep-policy" --target
      - name: Obtain the pinned font archive
        env:
          GH_TOKEN: ${{ github.token }}
        run: |
          set -euo pipefail
          gh release download v4.0.0-beta.14 --repo "$GITHUB_REPOSITORY" --pattern dist.zip --output "$NODEKEEP_FONT_ARCHIVE"
      - name: Prepare pinned tools and locked dependencies
        working-directory: app-rust/b
        run: |
          set -euo pipefail
          rustup toolchain install 1.101.0 --profile minimal --target wasm32-unknown-unknown
          version=$(rustc -V)
          "$RUNNER_TEMP/nodekeep-policy" --rustc "$version"
          cargo install --locked --version '=0.2.130' wasm-bindgen-cli
          cargo fetch --locked
          cargo +1.101.0 fetch --locked --manifest-path ../../tools/Cargo.toml
      - name: Package and officialize offline
        env:
          CARGO_NET_OFFLINE: 'true'
          NK_RUNNER_ENVIRONMENT: ${{ runner.environment }}
        run: |
          set -euo pipefail
          cargo +1.101.0 run --offline --locked --manifest-path tools/Cargo.toml --bin nk-dashboard -- package "$RUNNER_TEMP/dashboard"
          cargo +1.101.0 run --offline --locked --manifest-path tools/Cargo.toml --bin nk-dashboard -- official "$RUNNER_TEMP/dashboard"
      - uses: actions/upload-artifact@v4
        with:
          name: rust-dashboard-${{ github.sha }}-${{ github.run_attempt }}
          if-no-files-found: error
          retention-days: 30
          path: |
            ${{ runner.temp }}/dashboard/nodekeep-dist.zip
            ${{ runner.temp }}/dashboard/nodekeep-dist.zip.sha256
            ${{ runner.temp }}/dashboard/dist-build-info.txt
      - name: Test offline after upload
        env:
          CARGO_NET_OFFLINE: 'true'
        run: |
          set -euo pipefail
          (cd app-rust/b && cargo test --offline --locked --lib)
          cargo +1.101.0 test --offline --locked --manifest-path tools/Cargo.toml
"#;

fn dashboard_contract(text: &str) -> Option<()> {
    let y = parse(text)?;
    if y != parse(DASHBOARD_EXPECTED)? { return None; }
    let job = &y["jobs"]["package"];
    let steps = job["steps"].as_vec()?;
    if steps.len() != 7
        || text.matches("github.token").count() != 1
        || text.matches("GH_TOKEN").count() != 1
        || steps.iter().filter(|step| step["uses"].as_str() == Some("actions/upload-artifact@v4")).count() != 1 {
        return None;
    }
    Some(())
}

#[test]
fn dashboard_rejections() {
    dashboard_contract(DASHBOARD).unwrap();
    let check = |label: &str, bad: String| {
        assert_ne!(bad, DASHBOARD, "{label}");
        assert!(dashboard_contract(&bad).is_none(), "{label}");
        println!("rejected: {label}");
    };

    for cmd in ["--target", "--rustc", "set -euo pipefail", "gh release download"] {
        check(cmd, DASHBOARD.replacen(cmd, "", 1));
    }

    const UPLOAD: &str = "      - uses: actions/upload-artifact@v4
        with:
          name: rust-dashboard-${{ github.sha }}-${{ github.run_attempt }}
          if-no-files-found: error
          retention-days: 30
          path: |
            ${{ runner.temp }}/dashboard/nodekeep-dist.zip
            ${{ runner.temp }}/dashboard/nodekeep-dist.zip.sha256
            ${{ runner.temp }}/dashboard/dist-build-info.txt
";
    const TEST: &str = "      - name: Test offline after upload
        env:
          CARGO_NET_OFFLINE: 'true'
        run: |
          set -euo pipefail
          (cd app-rust/b && cargo test --offline --locked --lib)
          cargo +1.101.0 test --offline --locked --manifest-path tools/Cargo.toml
";
    const PACKAGE: &str = "      - name: Package and officialize offline
        env:
          CARGO_NET_OFFLINE: 'true'
          NK_RUNNER_ENVIRONMENT: ${{ runner.environment }}
        run: |
          set -euo pipefail
          cargo +1.101.0 run --offline --locked --manifest-path tools/Cargo.toml --bin nk-dashboard -- package \"$RUNNER_TEMP/dashboard\"
          cargo +1.101.0 run --offline --locked --manifest-path tools/Cargo.toml --bin nk-dashboard -- official \"$RUNNER_TEMP/dashboard\"
";

    check("test command before package", DASHBOARD.replacen(
        "          set -euo pipefail\n          cargo +1.101.0 run",
        "          set -euo pipefail\n          (cd app-rust/b && cargo test --offline --locked --lib)\n          cargo +1.101.0 run", 1));
    check("test step inserted before package", DASHBOARD.replacen(PACKAGE, &format!("{TEST}{PACKAGE}"), 1));
    check("test moved between package and upload", DASHBOARD.replacen(&format!("{UPLOAD}{TEST}"), &format!("{TEST}{UPLOAD}"), 1));
    check("package after upload", DASHBOARD.replacen(TEST, &format!("{TEST}      - name: Package again\n        run: cargo +1.101.0 run --offline --locked --manifest-path tools/Cargo.toml --bin nk-dashboard -- package \"$RUNNER_TEMP/dashboard\"\n"), 1));
    check("official after upload", DASHBOARD.replacen(
        "          cargo +1.101.0 test --offline --locked --manifest-path tools/Cargo.toml\n",
        "          cargo +1.101.0 test --offline --locked --manifest-path tools/Cargo.toml\n          cargo +1.101.0 run --offline --locked --manifest-path tools/Cargo.toml --bin nk-dashboard -- official \"$RUNNER_TEMP/dashboard\"\n", 1));
    check("upload twice", DASHBOARD.replacen(TEST, &format!("{UPLOAD}{TEST}"), 1));
    check("remove panel test", DASHBOARD.replacen("          (cd app-rust/b && cargo test --offline --locked --lib)\n", "", 1));
    check("remove tools test", DASHBOARD.replacen("          cargo +1.101.0 test --offline --locked --manifest-path tools/Cargo.toml\n", "", 1));
    check("remove test step", DASHBOARD.replacen(TEST, "", 1));
    check("extra step after test", format!("{DASHBOARD}      - run: true\n"));

    let headers = [
        "      - uses: actions/checkout@v6\n",
        "      - name: Compile policy and check the target\n",
        "      - name: Obtain the pinned font archive\n",
        "      - name: Prepare pinned tools and locked dependencies\n",
        "      - name: Package and officialize offline\n",
        "      - uses: actions/upload-artifact@v4\n",
        "      - name: Test offline after upload\n",
    ];
    for header in headers {
        check(&format!("if on {header:?}"), DASHBOARD.replacen(header, &format!("{header}        if: false\n"), 1));
        check(&format!("continue-on-error on {header:?}"), DASHBOARD.replacen(header, &format!("{header}        continue-on-error: true\n"), 1));
    }
    check("extra env on compile policy", DASHBOARD.replacen(
        "      - name: Compile policy and check the target\n",
        "      - name: Compile policy and check the target\n        env:\n          EXTRA: '1'\n", 1));
    check("extra env on font", DASHBOARD.replacen(
        "          GH_TOKEN: ${{ github.token }}\n",
        "          GH_TOKEN: ${{ github.token }}\n          EXTRA: '1'\n", 1));
    check("extra env on prepare", DASHBOARD.replacen(
        "      - name: Prepare pinned tools and locked dependencies\n",
        "      - name: Prepare pinned tools and locked dependencies\n        env:\n          EXTRA: '1'\n", 1));
    check("extra env on package", DASHBOARD.replacen(
        "          NK_RUNNER_ENVIRONMENT: ${{ runner.environment }}\n",
        "          NK_RUNNER_ENVIRONMENT: ${{ runner.environment }}\n          EXTRA: '1'\n", 1));
    check("extra env on checkout", DASHBOARD.replacen(
        "      - uses: actions/checkout@v6\n",
        "      - uses: actions/checkout@v6\n        env:\n          EXTRA: '1'\n", 1));
    check("extra env on upload", DASHBOARD.replacen(
        "      - uses: actions/upload-artifact@v4\n",
        "      - uses: actions/upload-artifact@v4\n        env:\n          EXTRA: '1'\n", 1));
    check("extra env on test", DASHBOARD.replacen(
        "      - name: Test offline after upload\n        env:\n          CARGO_NET_OFFLINE: 'true'\n",
        "      - name: Test offline after upload\n        env:\n          CARGO_NET_OFFLINE: 'true'\n          EXTRA: '1'\n", 1));
    check("extra job env", DASHBOARD.replacen(
        "      NODEKEEP_FONT_ARCHIVE: ${{ github.workspace }}/../beta14-dist.zip\n",
        "      NODEKEEP_FONT_ARCHIVE: ${{ github.workspace }}/../beta14-dist.zip\n      EXTRA: '1'\n", 1));
    check("job continue-on-error", DASHBOARD.replacen(
        "    timeout-minutes: 60\n",
        "    timeout-minutes: 60\n    continue-on-error: true\n", 1));

    let token = "        env:\n          GH_TOKEN: ${{ github.token }}\n";
    check("token moved to prepare", DASHBOARD.replacen(token, "", 1).replacen(
        "      - name: Prepare pinned tools and locked dependencies\n",
        &format!("      - name: Prepare pinned tools and locked dependencies\n{token}"), 1));
    check("token moved to job", DASHBOARD.replacen(token, "", 1).replacen(
        "    env:\n      NODEKEEP_FONT_ARCHIVE:",
        "    env:\n      GH_TOKEN: ${{ github.token }}\n      NODEKEEP_FONT_ARCHIVE:", 1));

    check("cache step", DASHBOARD.replacen(
        "      - name: Prepare pinned tools and locked dependencies\n",
        "      - uses: actions/cache@v4\n        with:\n          path: ~/.cargo\n          key: cache\n      - name: Prepare pinned tools and locked dependencies\n", 1));
    check("second job", format!("{DASHBOARD}  second:\n    runs-on: ubuntu-latest\n    steps:\n      - run: true\n"));
    check("rename job", DASHBOARD.replacen("jobs:\n  package:\n", "jobs:\n  build:\n", 1));
    check("rename artifact", DASHBOARD.replacen(
        "name: rust-dashboard-${{ github.sha }}-${{ github.run_attempt }}",
        "name: rust-dashboard-${{ github.sha }}", 1));
    check("upload overwrite", DASHBOARD.replacen(
        "          if-no-files-found: error\n",
        "          if-no-files-found: error\n          overwrite: true\n", 1));
    check("upload option changed", DASHBOARD.replacen(
        "          if-no-files-found: error\n",
        "          if-no-files-found: warn\n", 1));
    check("upload retention changed", DASHBOARD.replacen("retention-days: 30", "retention-days: 31", 1));
    check("package command changed", DASHBOARD.replacen(" -- package ", " -- build ", 1));
    check("official command changed", DASHBOARD.replacen(" -- official ", " -- verify ", 1));
}
