// R numbers follow the legacy release self-test. The synthetic checkout is independent
// of the current release, credentials, and any optional replay corpus.
use super::*;
use common::{archive, item};
use sha1::{Digest, Sha1};
const SHA: &str = "0123456789abcdef0123456789abcdef01234567";
const OTHER: &str = "fedcba9876543210fedcba9876543210fedcba98";
const LICENSE: &str = "Copyright 2024 Zephyruso\nPermission is hereby granted, free of charge\nTHE SOFTWARE IS PROVIDED";
const NOTICES: &str = "[NodeKeep v4.0.1](https://github.com/suming1992/nodekeep)";
const SIGNED: &str = "https://example.blob.core.windows.net/private?sig=canary";
const BAD: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

// Fixed computeDistManifest results from nk-archive-verify.mjs. Change the
// enclosing hashes with the payload so each rejection reaches its own check.
fn package(case: &str) -> (Vec<u8>, [String;3]){
    let mut entries = vec![
        item("dist/LICENSE", LICENSE.as_bytes()), item("dist/THIRD_PARTY_NOTICES.md", NOTICES.as_bytes()),
        item("dist/index.html", br#"data-release="01234567890123456789""#),
        item("dist/sw.js", b"worker"), item("dist/nodekeep-beta-sw.js", if case == "R096"{b"changed"}else{b"worker"})];
    for (id, name, body) in [("R097","boot.js","boot"),
        ("R098","dashboard.js","dashboard"),
        ("R099","dashboard_bg.wasm","wasm")]{
        if case != id{entries.push(item(&format!("dist/assets/01234567890123456789/{name}"), body.as_bytes()));}
    }
    let manifest = match case{
        "R096" => "30c47fab0e9a9f8e7d21d14bc0a4cec4fa6fc0625529f249d2b424385fa40879",
        "R097" => "24916cdf85333b5881af5c5dc2c41f9395cc91c6f288f03899390e8ea486b29c",
        "R098" => "63366274800fb68ef2a4ba4edffa00a89dd0399466260e85fc02ba216a79f008",
        "R099" => "bbd3740e404001eee42c658d5547468240d09a103426673a9eb82ad13ac0aa55",
        "manifest" => BAD,
        _ => "01dac04f98e732576b055d5636fa0bc853d6557d979d0d830108ee64b96efc86"};
    let zip = archive(&entries);
    let digest = sha256(&zip);
    let mut side = format!("{digest}  nodekeep-dist.zip\n");
    if case == "R150"{side.push_str(&format!("{BAD}  other.zip\n"));}
    let mut info = format!("package_name=nodekeep\ncheckout_head={SHA}\nshort_sha=0123456\nevent_sha={SHA}\n\
        pr_head=\nref=refs/heads/main\nevent_name=workflow_dispatch\nrepository=suming1992/nodekeep\n\
        distribution_channel=stable\ndist_zip_name=nodekeep-dist.zip\nversion=4.0.1\n\
        dist_file_count={}\nlicense_sha256={}\nthird_party_notices_sha256={}\n\
        dist_manifest_sha256={manifest}\ndist_zip_sha256={digest}\ndistributable=true\n\
        distribution_note=Stable main build. Publication requires independent review and approval.\n",
        entries.len(), sha256(LICENSE.as_bytes()), sha256(NOTICES.as_bytes()));
    for (id, old, new) in [("R108","suming1992/nodekeep","other/repo"),
        ("R109","stable","prerelease"),
        ("R110","nodekeep-dist.zip","dist.zip"),
        ("R111","4.0.1","0.0.0-local"),
        ("R112",
            "workflow_dispatch","push"),
        ("R113","Stable main build.","Changed."),
        ("R149","true","false")]{
        if case == id{info = info.replace(old, new);}
    }
    if case == "R148"{info.push_str("unexpected=x\n");}
    let mut files = vec![item("nodekeep-dist.zip", &zip), item("nodekeep-dist.zip.sha256", side.as_bytes()), item("dist-build-info.txt", info.as_bytes())];
    if case == "R107"{files[0].name = "dist.zip".into();files[1].name = "dist.zip.sha256".into();}
    if case == "R147"{files.push(item("extra.txt", b"x"));}
    let bytes = if case == "R151"{b"not a zip".to_vec()}else{archive(&files)};
    (bytes, [digest, sha256(side.as_bytes()), sha256(info.as_bytes())])
}

struct Checkout(std::path::PathBuf);
impl Drop for Checkout {
    fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); }
}
struct Fixture{
    root: Checkout, inputs: Env, steps: Vec<(String, Value)>, bytes: Vec<u8>
}
fn fixture(case: &str) -> Fixture{
    let path = env::temp_dir().join(format!("nk-lock-{}-{case}", std::process::id()));
    fs::create_dir(&path).unwrap();
    let root = Checkout(path);
    static GOOD: std::sync::OnceLock<(Vec<u8>, [String;3])> = std::sync::OnceLock::new();
    let (bytes, [zip, side, info]) = match case {
        "R096"|"R097"|"R098"|"R099"|"R107"|"R108"|"R109"|"R110"|"R111"|"R112"|"R113"|
        "R147"|"R148"|"R149"|"R150"|"R151"|"manifest" => package(case),
        _ => GOOD.get_or_init(||package("good")).clone(),
    };
    let inputs = serde_json::from_value(json!({
                "GH_TOKEN": "offline-credential",
                "GITHUB_REPOSITORY": "suming1992/nodekeep",
                "GITHUB_EVENT_NAME": "workflow_dispatch",
                "GITHUB_REF": "refs/heads/main",
                "GITHUB_SHA": SHA,
                "VERIFY_RUN_ID": "42",
                "VERIFY_RUN_ATTEMPT": "1",
                "CONFIRM_SHA": SHA,
                "CONFIRM_REPOSITORY": "suming1992/nodekeep",
                "CONFIRM_TAG": "v4.0.1",
                "EXPECTED_DIST_SHA256": zip,
                "EXPECTED_SHA256_FILE_SHA256": side,
                "EXPECTED_BUILD_INFO_SHA256": info,
                "APPROVAL_RECORD": "test-only"})).unwrap();
    let mut tree = vec![];
    let mut blobs = vec![];
    for (name, mut data) in [
        ("app-rust/b/version","4.0.1"),
        ("app-rust/b/repository","suming1992/nodekeep"),
        ("docs/release-notes.md","**NodeKeep v4.0.1**"),
        ("LICENSE", LICENSE),
        ("THIRD_PARTY_NOTICES.md", NOTICES),
        (".github/workflows/dashboard-local.yml","name: Build stable Rust dashboard\n"),
        ("README.md","Latest release (**v4.0.1**): <https://github.com/suming1992/nodekeep/releases/tag/v4.0.1>")
    ]{
        data = match (case, name){
            ("R100","README.md")|("R101", NOTICE)|("R102","app-rust/b/version") => "0.0.0",
            ("R232", NOTES) => "**NodeKeep v4.0.1**\t",
            ("R233", NOTES) => "**NodeKeep v0.0.0**",
            ("license","LICENSE") => "Copyright 2024 Zephyruso\nTHE SOFTWARE IS PROVIDED",
            _ => data};
        let file = root.0.join(name);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, match (case, name){("R102","app-rust/b/version") => "4.0.1", ("local", NOTES) => "different", _ => data}).unwrap();
        let id = format!("{:x}", Sha1::digest(format!("blob {}\0{data}", data.len())));
        let mode = match (case, name){("R144", NOTES)|("R146", WORKFLOW) => "120000", _ => "100644"};
        if !(case == "R145"&&name == NOTES){tree.push(json!({"path": name,"mode": mode,"type": "blob","sha": id}));}
        let content = if case == "blob"&&name == "LICENSE"{"eA==".to_string()}else{encode(data.as_bytes())};
        blobs.push((format!("git/blobs/{id}"), json!({"encoding": "base64","content": content})));
    }
    let mut steps = vec![
        ("git/ref/heads/main".into(), json!({"object": {"sha": if case == "R124"{OTHER}else{SHA}}})),
        (format!("git/trees/{SHA}?recursive=1"), json!({"tree": tree,"truncated": case == "tree"}))];
    steps.extend(blobs);
    let run = json!({"id": 42,
            "workflow_id": 5,"run_attempt": 1,"name": "Build stable Rust dashboard","path": ".github/workflows/dashboard-local.yml","event": "workflow_dispatch",
            "head_branch": "main",
            "head_sha": SHA,
            "status": "completed","conclusion": "success","repository": {"full_name": REPO},
            "head_repository": {"full_name": REPO}});
    let job = json!({"run_id": 42,"run_attempt": 1,"name": "package",
            "status": "completed","conclusion": "success",
            "head_sha": SHA,
            "started_at": "2026-12-30T00:00:00Z","completed_at": "2026-12-30T00:01:00Z"});
    let created = match case{"early" => "2026-12-29T23:59:59.999Z","late" => "2026-12-30T00:06:00.001Z","R139" => "2026-12-30T01:00:00Z", _ => "2026-12-30T00:06:00.000Z"};
    let artifact = json!({"id": 7,"name": format!("rust-dashboard-{SHA}-1"),"size_in_bytes": bytes.len(),
            "expired": false,"digest": format!("sha256:{}", sha256(&bytes)),"created_at": created,
            "workflow_run": {"id": 42,
                "head_sha": SHA,
                "head_branch": "main"}});
    steps.extend([
            ("actions/runs/42".into(), run.clone()),
            ("actions/workflows/5".into(), json!({"id": 5,"name": NAME,"path": WORKFLOW,"state": "active"})),
            ("actions/runs/42/attempts/1".into(), run),
            ("actions/runs/42/attempts/1/jobs?per_page=100&page=1".into(), json!({"jobs": [job]})),
            ("actions/runs/42/artifacts?per_page=100&page=1".into(), json!({"artifacts": [artifact]})),
            ("actions/artifacts/7".into(), artifact),
            ("actions/artifacts/7/zip".into(), Value::Null)]);
    steps.push((SIGNED.into(), Value::Null));
    steps.push(("git/ref/heads/main".into(), json!({"object":{"sha":if case=="reread"{OTHER}else{SHA}}})));
    steps.push(("git/ref/tags/v4.0.1".into(), Value::Null));
    steps.push(("releases?per_page=100&page=1".into(), json!([])));
    if case == "page2"{
        steps[19].1 = json!(vec![json!({"tag_name": "other"});100]);
        steps.push(("releases?per_page=100&page=2".into(), json!([{"tag_name": "v4.0.1","draft": true}])));
    }
    Fixture{root, inputs, steps, bytes}
}
fn encode(b: &[u8]) -> String{
    let alphabet = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut text = String::new();
    for chunk in b.chunks(3) {
        let mut triple = [0;4];
        triple[1..=chunk.len()].copy_from_slice(chunk);
        let v = u32::from_be_bytes(triple);
        for j in 0..4 {
            text.push(if j>chunk.len() { '=' } else { alphabet[((v>>(18-6*j))&63) as usize] as char });
        }
    }
    text
}

// runPreflight output and lockDigest for this exact fixture.
const LOCK:&str=r#"target_repository=suming1992/nodekeep
main_sha=0123456789abcdef0123456789abcdef01234567
tag=v4.0.1
package_name=nodekeep
version=4.0.1
release_title=NodeKeep v4.0.1
verify_workflow_id=5
verify_workflow_path=.github/workflows/dashboard-local.yml
verify_workflow_blob_sha=17668f1d23a9af0c095778e427c70a47b38fdeb4
verify_workflow_sha256=b97540ea8ee0d90d989544b386b9e4da1e67424f6142c9fd1c2cdf48e4c8d09a
verify_run_id=42
verify_run_attempt=1
verify_run_url=https://github.com/suming1992/nodekeep/actions/runs/42
verify_artifact_id=7
verify_artifact_name=rust-dashboard-0123456789abcdef0123456789abcdef01234567-1
verify_artifact_outer_digest=sha256:9716fe715bbd423d84a47bf521ae6d893a8964475119b71f76ccd752788a3168
verify_artifact_size=1457
expected_dist_sha256=d31fef16d1808f2e849ec95fc0af070a7a28b7d904bb5a4c3ec81df6ba8501e1
expected_sha256_file_sha256=641ad5f06d97fa8d90ace6786924bf5a31357ed4345d810fc1b2afe37d66dd98
expected_build_info_sha256=77d9d04b848b4487267ce419ef5bc78654c8fb5db3bff37996ef9ba2173dc38f
notes_path=docs/release-notes.md
notes_blob_sha=eff6995ebecec7836217fcf74cf1e1e007e3f76b
notes_sha256=94edc779f0ff2c4e12eefdd706673fbc16949aed19cb690458c9982ef46be4e3
license_sha256=259308d215613e7ea4c5b5f16cfd4cc13aed6c38901a490a293d37fc3fb69de4
third_party_notices_sha256=cf7f5eb85d5bf394276a547aa1dcb4e542e32b8648e9e73e44603e90340fa3f5
dist_file_count=8
dist_manifest_sha256=01dac04f98e732576b055d5636fa0bc853d6557d979d0d830108ee64b96efc86
approval_record=test-only
target_commitish=0123456789abcdef0123456789abcdef01234567
"#;
const DIGEST:&str="d6c0d30f7401a7509cae91810e28b660bc0d1b486a91b55fe6f8ae18d9c8c159";

fn check(case: &str, stop: usize, reason: &str){
    let Fixture{root, mut inputs, mut steps, bytes} = fixture(case);
    let mut set = |key: &str, value: &str|{ inputs.insert(key.into(), value.into()); };
    match case{
        "R114" => {set("GITHUB_REPOSITORY","suming1992/zashboard");set("CONFIRM_REPOSITORY","suming1992/zashboard");}
        "R115" => set("CONFIRM_REPOSITORY","suming1992/other"),
        "R116" => set("GITHUB_REF","refs/heads/dev"),
        "R117" => set("GITHUB_EVENT_NAME","pull_request"),
        "R118" => set("CONFIRM_SHA", OTHER),
        "R119" => set("CONFIRM_TAG","v9.9.9"),
        "R120" => {inputs.remove("APPROVAL_RECORD");}
        "R121" => set("APPROVAL_RECORD","owner\napproval"),
        "markup" => set("APPROVAL_RECORD","owner|approval"),
        "R122" => set("EXPECTED_DIST_SHA256","ABC"),
        "R123" => set("VERIFY_RUN_ID",""),
        "R125" => steps[18].1 = json!({"ref": "refs/tags/v4.0.1"}),
        "R126" => steps[19].1 = json!([{"tag_name": "v4.0.1","draft": false}]),
        "R103" => steps[9].1["path"] = json!(".github/workflows/verify.yml"),
        "R104" => steps[9].1["event"] = json!("push"),
        "R105" => steps[12].1["jobs"][0]["run_id"] = json!(43),
        "R106" => steps[13].1["artifacts"][0]["name"] = json!(format!("rust-dashboard-{SHA}-2")),
        "R127" => steps[9].1["path"] = json!(".github/workflows/other.yml"),
        "R128" => steps[10].1["id"] = json!(99999),
        "R129" => steps[9].1["name"] = json!("Verify Other"),
        "R130" => steps[9].1["event"] = json!("pull_request"),
        "R131" => steps[9].1["head_branch"] = json!("feature"),
        "R132" => steps[9].1["conclusion"] = json!("failure"),
        "R133" => steps[9].1["run_attempt"] = json!(2),
        "R134" => steps[12].1["jobs"][0]["conclusion"] = json!("failure"),
        "R135" => steps[13].1["artifacts"][0]["name"] = json!("other-dist"),
        "R136" => {let mut extra = steps[14].1.clone();extra["id"] = json!(8);steps[13].1["artifacts"].as_array_mut().unwrap().push(extra);}
        "R137" => steps[13].1["artifacts"][0]["expired"] = json!(true),
        "R138" => steps[14].1["digest"] = json!(format!("sha256:{BAD}")),
        "R141" => set("EXPECTED_DIST_SHA256", BAD),
        "R142" => set("EXPECTED_SHA256_FILE_SHA256", BAD),
        "R143" => set("EXPECTED_BUILD_INFO_SHA256", BAD),
        "source" => steps[9].1["head_repository"]["full_name"] = json!("other/repo"),
        "disabled" => steps[10].1["state"] = json!("disabled_manually"),
        "job_sha" => steps[12].1["jobs"][0]["head_sha"] = json!(OTHER),
        _ => {}
    }
    let mut calls = 0;
    let output = root.0.join("output");
    let summary = root.0.join("summary");
    inputs.insert("GITHUB_OUTPUT".into(),output.to_str().unwrap().into());
    inputs.insert("GITHUB_STEP_SUMMARY".into(),summary.to_str().unwrap().into());
    let result = execute_at(&root.0, &["preflight".into()], &inputs, &mut |url, token|{
            calls += 1;
            if calls == 17{
                assert_eq!(token, None,"{case}");
                assert_eq!(url, SIGNED);
                return match case{
                    "R094" => Ok(reply(403, None, vec![])),
                    "R095" => Err(SIGNED.into()),
                    "R140" => Ok(reply(200, None, vec![])),
                    _ => Ok(reply(200, None, bytes.clone()))};
            }
            let (path, value) = &steps[calls-1];
            assert_eq!(token, Some("offline-credential"));
            assert_eq!(url, format!("https://api.github.com/repos/suming1992/nodekeep/{path}"),"{case}");
            if path.ends_with("/zip"){
                let location = if case == "http"{SIGNED.replace("https:","http:")}else{SIGNED.into()};
                return Ok(reply(if case == "R057"{415}else{302}, Some(location), vec![]));
            }
            Ok(reply(if value.is_null(){404}else{200}, None, serde_json::to_vec(value).unwrap()))
        });
    match result {
        Ok(()) => {
            assert_eq!(case, "R059", "unexpected success");
            assert_eq!(fs::read_to_string(output).unwrap(), LOCK);
            let text = fs::read_to_string(summary).unwrap();
            assert!(text.contains(LOCK) && text.contains(DIGEST));
            assert!(!text.contains("offline-credential") && !text.contains("canary"));
        }
        Err(e) => {
            assert!(!reason.is_empty() && e.starts_with(reason), "{case}: {e}");
            assert!(!e.contains("private") && !e.contains("canary") && !e.contains("offline-credential"));
            assert!(!output.exists() && !summary.exists(), "{case}");
        }
    }
    assert_eq!(calls, stop,"{case}");
}

// One test per stop allows each guard to be independently mutation-tested.
macro_rules! cases{
    ($($name: ident, $id: literal, $stop: literal, $message: literal;)*) => {$(
            #[test] fn $name(){check($id, $stop, $message);}
        )*}
}
cases!{
    r057,"R057", 16,"artifact download returned HTTP 415";
    r059,"R059", 20,"";
    r094,"R094", 17,"artifact download failed with HTTP 403";
    r095,"R095", 17,"signed artifact request failed";
    r096,"R096", 17,"worker mismatch";
    r097,"R097", 17,"missing boot.js";
    r098,"R098", 17,"missing dashboard.js";
    r099,"R099", 17,"missing dashboard_bg.wasm";
    r100,"R100", 9,"README release link version mismatch";
    r101,"R101", 9,"notices version mismatch";
    r102,"R102", 3,"untracked app-rust/b/version";
    r103,"R103", 10,"run: workflow path must be .github/workflows/dashboard-local.yml";
    r104,"R104", 10,"run: event must be workflow_dispatch";
    r105,"R105", 13,"unique package job not found in attempt";
    r106,"R106", 14,"expected exactly one artifact named rust-dashboard-";
    r107,"R107", 17,"unexpected or missing artifact archive entry";
    r108,"R108", 17,"wrong build repository";
    r109,"R109", 17,"not stable";
    r110,"R110", 17,"wrong archive name";
    r111,"R111", 17,"build-info version must equal Rust version";
    r112,"R112", 17,"expected manual build";
    r113,"R113", 17,"wrong distribution note";
    r114,"R114", 0,"confirm_repository must equal suming1992/nodekeep";
    r115,"R115", 0,"confirm_repository must equal suming1992/nodekeep";
    r116,"R116", 0,"release workflow must run on refs/heads/main only";
    r117,"R117", 0,"release must be triggered by workflow_dispatch";
    r118,"R118", 0,"confirm_sha must equal GITHUB_SHA";
    r119,"R119", 0,"confirm_tag must equal v4.0.1";
    r120,"R120", 0,"missing required input/env APPROVAL_RECORD";
    r121,"R121", 0,"APPROVAL_RECORD contains control characters";
    r122,"R122", 0,"expected_dist_sha256 must be 64 lowercase hex characters";
    r123,"R123", 0,"missing required input/env VERIFY_RUN_ID";
    r124,"R124", 1,"main SHA is fedcba9876543210fedcba9876543210fedcba98";
    r125,"R125", 20,"tag v4.0.1 already exists; refusing preflight";
    r126,"R126", 20,"a release/draft for v4.0.1 already exists; refusing preflight";
    r127,"R127", 10,"run: workflow path must be .github/workflows/dashboard-local.yml";
    r128,"R128", 11,"workflow identity id mismatch";
    r129,"R129", 10,"run: workflow name must be Build stable Rust dashboard";
    r130,"R130", 10,"run: event must be workflow_dispatch";
    r131,"R131", 10,"run: head_branch must be main";
    r132,"R132", 10,"run: run conclusion must be success";
    r133,"R133", 10,"run: run_attempt 2 differs from locked attempt 1";
    r134,"R134", 13,"attempt job failed or incomplete: package";
    r135,"R135", 14,"expected exactly one artifact named rust-dashboard-";
    r136,"R136", 14,"expected exactly one artifact named rust-dashboard-";
    r137,"R137", 14,"artifact is expired";
    r138,"R138", 15,"artifact-by-id digest mismatch";
    r139,"R139", 14,"artifact created_at is outside locked attempt window";
    r140,"R140", 17,"downloaded artifact archive SHA-256 differs from locked artifact digest";
    r141,"R141", 17,"nodekeep-dist.zip SHA-256 differs from independent expected digest";
    r142,"R142", 17,"nodekeep-dist.zip.sha256 SHA-256 differs from independent expected digest";
    r143,"R143", 17,"dist-build-info.txt SHA-256 differs from independent expected digest";
    r144,"R144", 4,"fixed release notes must be a regular tracked file (mode 100644)";
    r145,"R145", 4,"tracked path missing or duplicated in git tree: fixed release notes";
    r146,"R146", 4,"verify workflow must be a regular tracked file (mode 100644)";
    r147,"R147", 17,"artifact archive must contain exactly the expected files";
    r148,"R148", 17,"dist-build-info.txt keys do not match the required set exactly";
    r149,"R149", 17,"build-info distributable must be true";
    r150,"R150", 17,"sha256 file must be exactly one line";
    r151,"R151", 17,"archive too small for zip EOCD";
    r232,"R232", 8,"release notes contain forbidden control characters";
    r233,"R233", 9,"release notes version mismatch";
    markup,"markup", 0,"unsafe approval record markup";
    moved_tree,"tree", 2,"git tree response truncated";
    blob,"blob", 8,"blob content does not match git blob sha";
    local,"local", 8,"local docs/release-notes.md differs from tracked blob";
    license,"license", 9,"LICENSE must retain full MIT text";
    reread,"reread", 18,"main changed during preflight";
    page_two,"page2", 21,"a release/draft for v4.0.1 already exists";
    source,"source", 10,"run: head repository mismatch";
    disabled,"disabled", 11,"workflow identity must be active";
    job_sha,"job_sha", 13,"attempt job head_sha mismatch";
    early,"early", 14,"artifact created_at is outside locked attempt window";
    late,"late", 14,"artifact created_at is outside locked attempt window";
    http,"http", 16,"artifact redirect must be HTTPS";
    manifest,"manifest", 17,"dist manifest SHA-256 differs from expected value";
}

// Even the legacy opt-ins cannot enable simulation or publication.
fn reject_args(args: &str, offline: bool, reason: &str) {
    let mut e = Env::new();
    e.insert("NK_OFFLINE_SELFTEST".into(), if offline { "1" } else { "" }.into());
    e.insert("APPROVAL_RECORD".into(), "approved".into());
    let argv = args.split_whitespace().map(str::to_owned).collect::<Vec<_>>();
    assert_eq!(execute(&argv, &e, &mut |_, _| panic!("unexpected request")).unwrap_err(), reason, "{args}");
}

#[test]
fn r091() { reject_args("publish", true, "publication disabled"); }
#[test]
fn r092() {
    reject_args("preflight --offline-selftest --offline-api-base https://example.org", true, "usage: nk-release preflight");
}
#[test]
fn r093() {
    reject_args("publish --offline-selftest --offline-upload-origin https://example.org", true, "publication disabled");
}
#[test]
fn r152() { reject_args("publish --notes-file README.md", true, "publication disabled"); }
#[test]
fn r153() {
    reject_args("preflight --offline-api-base http://127.0.0.1:1 --offline-selftest", false, "usage: nk-release preflight");
}
#[test]
fn r154() {
    reject_args("preflight --offline-api-base http://127.0.0.1:1", true, "usage: nk-release preflight");
}

#[test]
fn r058() {
    let mut calls = 0;
    let mut get = |url: &str, token: Option<&str>| {
        calls += 1;
        if calls == 1 {
            assert_eq!(token, Some("credential"));
            assert_eq!(url, "https://api.github.com/repos/suming1992/nodekeep/actions/artifacts/7/zip");
            Ok(reply(302, Some(SIGNED.into()), vec![]))
        } else {
            assert_eq!(url, SIGNED);
            Ok(reply(if token.is_some() { 403 } else { 200 }, None, b"zip".to_vec()))
        }
    };
    let mut api = Client { transport: &mut get, token: "credential" };
    assert_eq!(api.download(7).unwrap(), b"zip");
    assert_eq!(calls, 2);
}
