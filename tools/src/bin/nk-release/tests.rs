use super::*;
use serde_json::json;

fn reply(status:u16, location:Option<String>, body:Vec<u8>) -> Reply {
    Reply { status, location, body, json:true }
}

#[test]
fn publication_and_test_overrides_never_request() {
    for args in [vec!["publish"],vec!["publish","--offline-selftest"],vec!["preflight","--offline-api-base","http://127.0.0.1"]] {
        let args = args.into_iter().map(str::to_owned).collect::<Vec<_>>();
        let err = execute(&args,&Env::new(),&mut |_,_|panic!("unexpected request")).unwrap_err();
        if args[0]=="publish" { assert_eq!(err,"publication disabled"); }
    }
}

#[test]
fn redirects_are_anonymous_bounded_and_redacted() {
    for status in [302,403,0] {
        let mut calls = 0;
        let mut transport = |url: &str, token:Option<&str>| {
            calls+=1;
            if calls==1 {
                assert_eq!(token,Some("credential"));
                assert_eq!(url,format!("{API}/actions/artifacts/5/zip"));
            } else {
                assert!(token.is_none());
                if status==0 { return Err("private-path and credential".into()); }
            }
            Ok(reply(if calls==1 {302} else {status}, Some("https://example.blob.core.windows.net/private-path".into()),vec![]))
        };
        let err = Client { transport:&mut transport, token:"credential" }.download(5).unwrap_err();
        assert_eq!(calls,if status==302 {4} else {2});
        assert!(!err.contains("private-path") && !err.contains("credential"));
    }
}

#[test]
fn time_bounds() {
    let t = |s|run::time(&json!(s));
    assert_eq!(t("2026-02-29T00:00:00Z"),None);
    assert_eq!(t("2024-03-01T00:00:00Z").unwrap()-t("2024-02-29T23:59:59.999Z").unwrap(),1);
    assert_eq!(t("2026-12-31T24:00:00Z"),None);
    assert_eq!(t("2026-12-31T23:59:59-08:00"),None);
}

#[test]
fn all_locked_fields_affect_digest() {
    let mut lock = Lock { fields:std::array::from_fn(|i|("key",format!("value-{i}"))) };
    let original = lock.digest();
    for n in 0..29 {
        lock.fields[n].1.push('x');
        assert_ne!(original,lock.digest());
        lock.fields[n].1.pop();
    }
}

// Optional differential corpus captured from the legacy runner. Responses are
// content-addressed. No test URL or credential is read from the corpus.
#[test]
fn replay_legacy_preflight() {
    let Some(dir) = env::var_os("NK_PREFLIGHT_CORPUS") else { return };
    let dir = Path::new(&dir);
    let rows: Vec<Value> = serde_json::from_slice(&fs::read(dir.join("old.json")).unwrap()).unwrap();
    let mut mismatches = 0;
    // Legacy traces queried conflicts before the run. Supply the successful
    // run for early conflicts, and replay the original main for the re-read.
    let good = rows.iter().find(|r| r["name"]=="good").unwrap()["calls"].as_array().unwrap();
    for row in &rows {
        let name = row["name"].as_str().unwrap();
        let mut e: Env = serde_json::from_value(row["env"].clone()).unwrap();
        e.insert("GH_TOKEN".into(),"local-test-canary".into());
        let mut calls = Vec::new();
        let old = row["calls"].as_array().unwrap();
        let mut expected = old.clone();
        if old.len() >= 10 {
            expected.truncate(9);
            let conflict = matches!(name,"tag"|"draft"|"release");
            expected.extend_from_slice(if conflict { &good[11..] } else { &old[11..] });
            if conflict || row["result"]=="OK" {
                expected.push(old[0].clone());
                expected.push(old[9].clone());
                expected.push(if old.len()>10 {old[10].clone()} else {good[10].clone()});
            }
        }
        let mut transport = |url: &str, token: Option<&str>| {
            let step = &expected[calls.len()];
            let route = step["path"].as_str().unwrap();
            assert_eq!(step["method"],"GET");
            if route=="anonymous" {
                assert!(token.is_none());
                assert_eq!(url,if name=="tampered" {"https://blob.invalid/private-canary-x"} else {"https://blob.invalid/private-canary"});
            } else {
                assert_eq!(token,Some("local-test-canary"));
                assert_eq!(url,format!("https://api.github.com{route}"));
            }
            let hash = step["body"].as_str().unwrap();
            assert!(hex(hash,64));
            let body = fs::read(dir.join(hash)).unwrap();
            assert_eq!(sha256(&body),hash);
            let status = step["status"].as_u64().unwrap() as u16;
            calls.push(format!("GET {route} {status}"));
            if status==0 { return Err("private-canary".into()); }
            let location = step["location"].as_str().map(|kind| match kind {
                "http"=>"http://blob.invalid/private-canary",
                "tampered"=>"https://blob.invalid/private-canary-x",
                "signed"=>"https://blob.invalid/private-canary",
                _=>panic!("invalid mock redirect"),
            }.to_owned());
            Ok(reply(status,location,body))
        };
        let result = preflight(Path::new(".."),&e,&mut transport);
        let (reason,fields,digest) = match result {
            Ok(lock) => ("OK".to_owned(),json!(lock.fields.iter().map(|(k,v)|(k.to_string(),v.clone())).collect::<Env>()),json!(lock.digest())),
            Err(reason) => (reason,Value::Null,Value::Null),
        };
        let record = json!({"name":name,"calls":calls,"result":reason,"fields":fields,"digest":digest});
        let text = record.to_string();
        assert!(!["local-test-canary","private-canary","Authorization:","Bearer "].iter().any(|s|text.contains(s)));
        println!("REPLAY {text}");
        let same = calls.len()==expected.len() && row["fields"]==fields && row["digest"]==digest
            && row["result"]==reason;
        if !same {
            mismatches+=1;
            eprintln!("DIFF {name} {} vs {reason}, {} vs {}",row["result"],expected.len(),calls.len());
        }
    }
    assert_eq!(mismatches,0);
}

#[path = "../../../tests/common/mod.rs"]
mod common;

// Exercise the entire happy path in a normal offline cargo test, without a
// captured corpus, network, host credentials or checked-in binary fixtures.
#[test]
fn complete_read_only_lock() {
    use common::{archive,item};
    use sha1::{Sha1,Digest};
    let root = Path::new("..");
    let version = fs::read_to_string(root.join("app-rust/b/version")).unwrap();
    let sha = "0123456789abcdef0123456789abcdef01234567";
    let mut tree = Vec::new();
    let mut blobs = Env::new();
    for path in ["app-rust/b/version","app-rust/b/repository",NOTES,"LICENSE",NOTICE,WORKFLOW,"README.md"] {
        let b = regular(root,path).unwrap();
        let mut hash = Sha1::new();
        hash.update(format!("blob {}\0",b.len()));
        hash.update(&b);
        let id = format!("{:x}",hash.finalize());
        tree.push(json!({"path":path,"mode":"100644","type":"blob","sha":id}));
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
        blobs.insert(format!("git/blobs/{id}"),text);
    }
    let license = regular(root,"LICENSE").unwrap();
    let notices = regular(root,NOTICE).unwrap();
    let zip = archive(&[
        item("dist/LICENSE",&license), item("dist/THIRD_PARTY_NOTICES.md",&notices),
        item("dist/index.html",b"data-release=\"01234567890123456789\""),
        item("dist/assets/01234567890123456789/boot.js",b"boot"),
        item("dist/assets/01234567890123456789/dashboard.js",b"dashboard"),
        item("dist/assets/01234567890123456789/dashboard_bg.wasm",b"wasm"),
        item("dist/sw.js",b"worker"),item("dist/nodekeep-beta-sw.js",b"worker"),
    ]);
    let manifest = nodekeep_tools::dist(&zip,Default::default()).unwrap().manifest;
    let hash = sha256(&zip);
    let side = format!("{hash}  nodekeep-dist.zip\n");
    let info = format!("package_name=nodekeep\ncheckout_head={sha}\nshort_sha=0123456\nevent_sha={sha}\n\
        pr_head=\nref=refs/heads/main\nevent_name=workflow_dispatch\nrepository={REPO}\n\
        distribution_channel=stable\ndist_zip_name=nodekeep-dist.zip\nversion={version}\n\
        dist_file_count=8\nlicense_sha256={}\nthird_party_notices_sha256={}\n\
        dist_manifest_sha256={manifest}\ndist_zip_sha256={hash}\ndistributable=true\n\
        distribution_note=Stable main build. Publication requires independent review and approval.\n",
        sha256(&license),sha256(&notices));
    let outer = archive(&[item(FILES[0],&zip),item(FILES[1],side.as_bytes()),item(FILES[2],info.as_bytes())]);
    let input = json!({"GH_TOKEN":"offline-credential","GITHUB_REPOSITORY":REPO,"GITHUB_EVENT_NAME":"workflow_dispatch",
        "GITHUB_REF":"refs/heads/main","GITHUB_SHA":sha,"VERIFY_RUN_ID":"42","VERIFY_RUN_ATTEMPT":"1",
        "CONFIRM_SHA":sha,"CONFIRM_REPOSITORY":REPO,"CONFIRM_TAG":format!("v{version}"),
        "EXPECTED_DIST_SHA256":hash,"EXPECTED_SHA256_FILE_SHA256":sha256(side.as_bytes()),
        "EXPECTED_BUILD_INFO_SHA256":sha256(info.as_bytes()),"APPROVAL_RECORD":"test-only"});
    let e = serde_json::from_value(input).unwrap();
    let mut run = json!({"id":42,"workflow_id":5,"run_attempt":1,"name":NAME,"path":WORKFLOW,
        "event":"workflow_dispatch","head_branch":"main","head_sha":sha,"status":"completed",
        "conclusion":"success","repository":{"full_name":REPO},"head_repository":{"full_name":REPO}});
    let job = json!({"run_id":42,"run_attempt":1,"name":"package","status":"completed","conclusion":"success",
        "head_sha":sha,"started_at":"2026-12-30T00:00:00Z","completed_at":"2026-12-30T00:01:00Z"});
    let artifact = json!({"id":7,"name":format!("rust-dashboard-{sha}-1"),"size_in_bytes":outer.len(),
        "expired":false,"digest":format!("sha256:{}",sha256(&outer)),"created_at":"2026-12-30T00:00:30Z",
        "workflow_run":{"id":42,"head_sha":sha,"head_branch":"main"}});
    for (case,reason,steps) in [
        ("good","",20), ("tag","tag ",20), ("draft","a release/draft",20),
        ("failure","run: run conclusion",10), ("attempt","attempt: run_attempt",12),
        ("expired","artifact is expired",14), ("id","artifact-by-id digest mismatch",15),
        ("415","artifact download returned HTTP 415",16), ("tamper","downloaded artifact archive SHA-256",17),
    ] {
        run["conclusion"] = json!(if case=="failure" {"failure"} else {"success"});
        let mut calls = 0;
        let mut mock = |url:&str, token:Option<&str>| {
            calls+=1;
            if token.is_none() {
                assert_eq!(url,"https://example.blob.core.windows.net/test");
                return Ok(reply(200,None,if case=="tamper" {vec![]} else {outer.clone()}));
            }
            assert_eq!(token,Some("offline-credential"));
            let path = url.strip_prefix(API).unwrap().strip_prefix('/').unwrap();
            let v = match path {
                "git/ref/heads/main"=>json!({"object":{"sha":sha}}),
                p if p.starts_with("git/trees/")=>json!({"tree":tree,"truncated":false}),
                p if p.starts_with("git/blobs/")=>json!({"encoding":"base64","content":blobs[p]}),
                p if p.starts_with("git/ref/tags/")=>{
                    if case!="tag" { return Ok(reply(404,None,vec![])); }
                    json!({"ref":format!("refs/tags/v{version}")})
                }
                "releases?per_page=100&page=1"=>if case=="draft" {json!([{"draft":true,"tag_name":format!("v{version}")}])} else {json!([])},
                "actions/runs/42"=>run.clone(),
                "actions/workflows/5"=>json!({"id":5,"name":NAME,"path":WORKFLOW,"state":"active"}),
                "actions/runs/42/attempts/1"=>{
                    let mut v=run.clone();
                    if case=="attempt" { v["run_attempt"]=json!(2); }
                    v
                }
                "actions/runs/42/attempts/1/jobs?per_page=100&page=1"=>json!({"jobs":[job]}),
                "actions/runs/42/artifacts?per_page=100&page=1"=>{
                    let mut v=artifact.clone();
                    if case=="expired" { v["expired"]=json!(true); }
                    json!({"artifacts":[v]})
                }
                "actions/artifacts/7"=>{
                    let mut v=artifact.clone();
                    if case=="id" { v["digest"]=json!("changed"); }
                    v
                }
                "actions/artifacts/7/zip"=>return Ok(reply(if case=="415" {415} else {302},
                    Some("https://example.blob.core.windows.net/test".into()),vec![])),
                _=>panic!("unexpected route"),
            };
            Ok(reply(200,None,serde_json::to_vec(&v).unwrap()))
        };
        match preflight(root,&e,&mut mock) {
            Ok(lock)=>{
                assert_eq!(case,"good");
                assert_eq!(lock.lines().lines().count(),29);
                assert!(hex(&lock.digest(),64));
            }
            Err(err)=>assert!(!reason.is_empty() && err.starts_with(reason),"{case} {err}"),
        }
        assert_eq!(calls,steps);
    }
}

mod legacy;
