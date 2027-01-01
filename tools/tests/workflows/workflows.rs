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
    assert_eq!(keys(&verify["jobs"]).unwrap(), ["policy","tools","workflows","browser-data","panel","globe"]);
    assert_eq!(keys(&verify["on"]).unwrap(), ["pull_request","push","workflow_dispatch","workflow_call"]);
    assert_eq!(verify["permissions"], parse("contents: read").unwrap());
    let y = parse(DASHBOARD).unwrap();
    assert_eq!(y["name"].as_str(), Some("Build stable Rust dashboard"));
    assert_eq!(keys(&y["on"]).unwrap(), ["workflow_dispatch"]);
    assert_eq!(keys(&y["jobs"]).unwrap(), ["package"]);
    assert_eq!(y["permissions"], parse("contents: read").unwrap());
    let job = &y["jobs"]["package"];
    assert_eq!(job["if"].as_str(), Some("github.ref == 'refs/heads/main'"));
    let steps = job["steps"].as_vec().unwrap();
    assert_eq!(steps.len(), 6);
    assert_eq!(steps.iter().filter(|step| step["uses"].as_str().is_some_and(|s| s.starts_with("actions/upload-artifact@"))).count(), 1);
    assert_eq!(steps[0]["uses"].as_str(), Some("actions/checkout@v6"));
    assert_eq!(job["runs-on"].as_str(), Some("ubuntu-24.04"));
    assert!(job["permissions"].is_badvalue());
    assert_eq!(steps[4]["env"]["CARGO_NET_OFFLINE"].as_str(), Some("true"));
    for step in &steps[1..5] {
        assert!(!step["run"].as_str().unwrap().contains("tools/tests/workflows"));
    }
    for cmd in [" test --offline --locked --manifest-path tools/Cargo.toml", "--bin nk-dashboard -- package ", "--bin nk-dashboard -- official "] {
        assert!(steps[4]["run"].as_str().unwrap().contains(cmd));
    }
    assert_eq!(steps[0]["with"]["persist-credentials"].as_bool(), Some(false));
    let upload = &steps[5];
    assert_eq!(upload["uses"].as_str(), Some("actions/upload-artifact@v4"));
    let opts = &upload["with"];
    assert_eq!(opts["name"].as_str(), Some("rust-dashboard-${{ github.sha }}-${{ github.run_attempt }}"));
    assert_eq!(opts["if-no-files-found"].as_str(), Some("error"));
    let paths: Vec<_> = opts["path"].as_str().unwrap().lines().collect();
    assert_eq!(paths, ["${{ runner.temp }}/dashboard/nodekeep-dist.zip",
        "${{ runner.temp }}/dashboard/nodekeep-dist.zip.sha256",
        "${{ runner.temp }}/dashboard/dist-build-info.txt"]);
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
    let names = ["policy","tools","workflows","browser-data","panel","globe"];
    if keys(&v)? != ["name","on","permissions","jobs"] || keys(jobs)? != names {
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
        "cargo +1.101.0 test --offline --locked --manifest-path app-rust/b/Cargo.toml --lib",
        "cargo +1.101.0 test --offline --locked --manifest-path app-rust/b/Cargo.toml --example globe"] {
        let bad = VERIFY.replacen(from,"true",1);
        assert_ne!(bad,VERIFY);
        assert!(verify_contract(&bad).is_none(), "{from}");
    }
    for from in ["  policy:\n", "  globe:\n", "  panel:\n"] {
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

fn dashboard_contract(text: &str) -> Option<()> {
    let y = parse(text)?;
    let job = &y["jobs"]["package"];
    let steps = job["steps"].as_vec()?;
    if steps.len() != 6 || text.matches("github.token").count() != 1
        || text.matches("GH_TOKEN").count() != 1
        || steps[2]["env"] != parse("GH_TOKEN: ${{ github.token }}")?
        || keys(&steps[1])? != ["name", "run"]
        || keys(&steps[2])? != ["name", "env", "run"]
        || keys(&steps[3])? != ["name", "working-directory", "run"]
        || steps[3]["working-directory"].as_str()? != "app-rust/b" {
        return None;
    }
    for step in &steps[1..5] {
        if !step["run"].as_str()?.starts_with("set -euo pipefail\n") { return None; }
    }
    if steps[1]["run"].as_str()? != r#"set -euo pipefail
rustc --edition=2021 tools/src/bin/policy.rs -o "$RUNNER_TEMP/nodekeep-policy"
"$RUNNER_TEMP/nodekeep-policy" --target
"# || steps[2]["run"].as_str()? != r#"set -euo pipefail
gh release download v4.0.0-beta.14 --repo "$GITHUB_REPOSITORY" --pattern dist.zip --output "$NODEKEEP_FONT_ARCHIVE"
"# || !steps[3]["run"].as_str()?.contains(r#"
version=$(rustc -V)
"$RUNNER_TEMP/nodekeep-policy" --rustc "$version"
"#) { return None; }
    Some(())
}

#[test]
fn dashboard_rejections() {
    dashboard_contract(DASHBOARD).unwrap();
    for cmd in ["--target", "--rustc", "set -euo pipefail", "gh release download"] {
        let bad = DASHBOARD.replacen(cmd, "", 1);
        assert!(dashboard_contract(&bad).is_none(), "{cmd}");
    }
    let removed = DASHBOARD.replace("          \"$RUNNER_TEMP/nodekeep-policy\" --target\n", "");
    assert!(dashboard_contract(&removed).is_none());
    let token = "        env:\n          GH_TOKEN: ${{ github.token }}\n";
    let moved = DASHBOARD.replace(token, "").replacen("        run: |", &format!("{token}        run: |"), 1);
    assert_ne!(moved, DASHBOARD);
    assert!(dashboard_contract(&moved).is_none());
}
