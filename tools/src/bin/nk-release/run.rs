use super::*;

pub(super) struct Artifact {
    pub workflow: u64,
    pub id: u64,
    pub name: String,
    pub digest: String,
    pub size: u64,
}

fn number(v: &Value) -> Option<u64> {
    v.as_u64().filter(|n| (1..=9007199254740991).contains(n))
}

// GitHub Actions REST timestamps are UTC. Compare milliseconds, including
// across leap days and the five-minute allowance after the last job.
pub(super) fn time(v: &Value) -> Option<i64> {
    let s = v.as_str()?.strip_suffix('Z')?;
    let (s,ms) = match s.split_once('.') {
        Some((s,f)) if !f.is_empty() && f.bytes().all(|b|b.is_ascii_digit()) =>
            (s,format!("{f:0<3}")[..3].parse::<i64>().ok()?),
        Some(_) => return None,
        None => (s,0),
    };
    if !s.is_ascii() || s.len()!=19 || &s[4..5]!="-" || &s[7..8]!="-" || &s[10..11]!="T"
        || &s[13..14]!=":" || &s[16..17]!=":" { return None; }
    let part = |a,b| s.get(a..b).filter(|x|x.bytes().all(|c|c.is_ascii_digit()))?.parse::<i64>().ok();
    let (year,month,day,h,m,sec) = (part(0,4)?,part(5,7)?,part(8,10)?,part(11,13)?,part(14,16)?,part(17,19)?);
    let leap = year%4==0 && (year%100!=0 || year%400==0);
    let months = [31,if leap {29}else{28},31,30,31,30,31,31,30,31,30,31];
    let index = month.checked_sub(1)? as usize;
    if year == 0 || day < 1 || day > *months.get(index)? || h>23 || m>59 || sec>59 { return None; }
    let y = year-1;
    let days = 365*y+y/4-y/100+y/400+months[..index].iter().sum::<i64>()+day-1;
    Some((((days*24+h)*60+m)*60+sec)*1000+ms)
}

fn validate(v: &Value, i: &Input, workflow: u64, label: &str) -> Result<()> {
    ensure!(v.is_object(), "{label} payload is missing");
    ensure!(v["id"] == i.run, "{label}: run id mismatch");
    let attempt = number(&v["run_attempt"]).ok_or_else(||format!("{label}: run_attempt invalid"))?;
    ensure!(attempt == i.attempt, "{label}: run_attempt {attempt} differs from locked attempt {}",i.attempt);
    ensure!(number(&v["workflow_id"]).is_some(), "{label}: workflow_id missing");
    ensure!(v["workflow_id"] == workflow, "{label}: workflow_id mismatch");
    ensure!(v["name"] == NAME, "{label}: workflow name must be {NAME}");
    ensure!(v["path"] == WORKFLOW, "{label}: workflow path must be {WORKFLOW}");
    ensure!(v["event"] == "workflow_dispatch", "{label}: event must be workflow_dispatch");
    ensure!(v["head_branch"] == "main", "{label}: head_branch must be main");
    ensure!(v["head_sha"] == i.sha, "{label}: head_sha must equal locked main SHA");
    ensure!(v["repository"]["full_name"] == REPO, "{label}: run repository mismatch");
    ensure!(v["head_repository"]["full_name"] == REPO, "{label}: head repository mismatch");
    ensure!(v["status"] == "completed", "{label}: run must be completed");
    ensure!(v["conclusion"] == "success", "{label}: run conclusion must be success");
    Ok(())
}

pub(super) fn resolve(api: &mut Client, i: &Input) -> Result<Artifact> {
    let path = format!("actions/runs/{}",i.run);
    let run = api.json(&path)?;
    let workflow = number(&run["workflow_id"]).ok_or("run workflow_id missing")?;
    validate(&run,i,workflow,"run")?;
    let wf = api.json(&format!("actions/workflows/{workflow}"))?;
    ensure!(wf["id"] == workflow, "workflow identity id mismatch");
    ensure!(wf["name"] == NAME, "workflow identity name must be {NAME}");
    ensure!(wf["path"] == WORKFLOW, "workflow identity path must be {WORKFLOW}");
    ensure!(wf["state"] == "active", "workflow identity must be active");
    let attempt = format!("{path}/attempts/{}",i.attempt);
    validate(&api.json(&attempt)?,i,workflow,"attempt")?;
    let mut jobs = Vec::new();
    for page in 1..=10 {
        let result = api.json(&format!("{attempt}/jobs?per_page=100&page={page}"))?;
        let list = result["jobs"].as_array().filter(|a|!a.is_empty()).ok_or("verify attempt jobs missing")?;
        jobs.extend_from_slice(list);
        if list.len()<100 { break; }
    }
    ensure!(jobs.len()==1 && jobs[0]["name"]=="package" && jobs[0]["run_id"]==i.run,
        "unique package job not found in attempt");
    let job = &jobs[0];
    ensure!(job["run_attempt"]==i.attempt, "job run_attempt mismatch");
    ensure!(job["status"]=="completed" && job["conclusion"]=="success", "attempt job failed or incomplete: package");
    ensure!(job["head_sha"]==i.sha, "attempt job head_sha mismatch");
    let bad_time = "attempt job timestamps invalid";
    let start = time(&job["started_at"]).ok_or(bad_time)?;
    let end = time(&job["completed_at"]).ok_or(bad_time)?;
    ensure!(end>=start, "{bad_time}");
    let mut artifacts = Vec::new();
    for page in 1..=10 {
        let result = api.json(&format!("{path}/artifacts?per_page=100&page={page}"))?;
        let list = result["artifacts"].as_array().ok_or("run artifacts payload missing artifacts array")?;
        artifacts.extend_from_slice(list);
        if list.len()<100 { break; }
        ensure!(page<10, "too many artifacts to inspect safely");
    }
    let name = format!("rust-dashboard-{}-{}",i.sha,i.attempt);
    ensure!(artifacts.len()==1 && artifacts[0]["name"]==name,
        "expected exactly one artifact named {name} for run {}",i.run);
    let a = &artifacts[0];
    let id = number(&a["id"]).ok_or("artifact id missing/invalid")?;
    let size = number(&a["size_in_bytes"]).ok_or("artifact size_in_bytes invalid")?;
    let digest = a["digest"].as_str().filter(|s|s.strip_prefix("sha256:").is_some_and(|v|hex(v,64)))
        .ok_or("artifact digest missing/invalid")?.to_owned();
    ensure!(a["expired"]==false, "artifact is expired");
    let binding = &a["workflow_run"];
    ensure!(binding["id"]==i.run, "artifact workflow_run.id mismatch");
    ensure!(binding["head_sha"]==i.sha, "artifact workflow_run.head_sha mismatch");
    ensure!(binding["head_branch"]=="main", "artifact workflow_run.head_branch mismatch");
    let created = time(&a["created_at"]).ok_or("artifact created_at invalid")?;
    ensure!((start..=end+300000).contains(&created), "artifact created_at is outside locked attempt window");
    let b = api.json(&format!("actions/artifacts/{id}"))?;
    ensure!(b["id"]==id, "artifact response id mismatch");
    ensure!(b["name"]==name, "artifact-by-id name mismatch");
    ensure!(b["size_in_bytes"]==size, "artifact-by-id size mismatch");
    ensure!(b["digest"]==digest, "artifact-by-id digest mismatch");
    ensure!(b["expired"]==false, "artifact-by-id expired");
    ensure!(b["workflow_run"]["id"]==i.run && b["workflow_run"]["head_sha"]==i.sha, "artifact-by-id binding mismatch");
    ensure!(b["workflow_run"]["head_branch"]=="main", "artifact-by-id branch mismatch");
    ensure!(b["created_at"]==a["created_at"], "artifact-by-id created_at mismatch");
    Ok(Artifact { workflow, id, name, digest, size })
}
