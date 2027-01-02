# Local Rust browser tests

Use Rust 1.101.0, cached locked dependencies, synthetic data and test passwords.
Only the pinned launcher in `src/launch.rs` may start the dedicated Chrome.
Never run retired browser scripts or external
wrappers. Skip comparisons that cannot use this launcher. Never launch from an
earlier revision or run Chrome with `--no-sandbox` outside the required
`sandbox-exec` policy. Use loopback ports 48100–48199 only.

The launcher also denies Mach lookups for these service families (prefix
matches except where marked exact): `com.apple.AuthenticationServicesCore.`,
`com.apple.AuthenticationServices.`, `com.apple.locationd.`,
`com.apple.CoreLocation.agent` (exact), `com.apple.ctkd.`,
`com.apple.SafariLaunchAgent`, `com.apple.spotlight.`,
`com.apple.coreservices.lsuseractivity`, `com.apple.pasteboard.`,
`com.apple.pbs.`, `com.apple.synapse.`, and `com.apple.usernoted.`.
After those, it also denies the exact names
`com.apple.coreservices.quarantine-resolver` and
`com.apple.coreservices.code-evaluation`; these additions do not block the
whole `com.apple.coreservices.` prefix, because Chrome startup uses other
services under it. Icon services (`com.apple.iconservices` and
`com.apple.iconservices.*`) are intentionally not denied: denying them makes
Apple icon services fail and causes the system to save an extra simulated
crash report and start the crash reporter. The
per-process XPC service `com.apple.SetStoreUpdateService` is denied with an
`xpc-service-name` filter because it is not a global Mach name. These are
additions only; existing restrictions are unchanged. GitHub checks only
verify the rule text and cannot prove the rules take effect on this Mac; only
the system logs after a launch on this Mac can. Because the system pasteboard
is denied, the panel's copy action cannot write to the system pasteboard
during tests; future copy tests cannot use the system pasteboard as proof of
success.

## Before and after each run

1. Obtain approval and register the Beijing time window on the main ticket.
   Warn the owner that a system dialog may appear. Before every launch, read
   `/usr/bin/log show --style compact --last 90m --predicate 'process == "launchd" AND eventMessage CONTAINS "spawned GoogleUpdater"'`
   again and do not reuse an earlier reading. You should see the latest launchd
   line that spawned GoogleUpdater and its timestamp. Start only when the
   current time is 5 to 50 minutes after that trigger and the remaining window
   is enough to finish the whole run; otherwise wait for the next hourly
   trigger. If the output is unreadable or empty, or the Mac just slept or
   restarted, wait for it to trigger once. If it is still unreadable after one
   hour, stop and report; never stop, modify or unload the scheduled task.
   Check the time before each launch. Stop if a build or measurement window is
   reserved, a guard is missing, or the reviewed hashes, Chrome version or
   isolation prerequisites cannot be verified.
2. Record a baseline and compare it after each run. Include Chrome crash reports
   in `~/Library/Logs/DiagnosticReports`, test processes and helpers, other browser
   processes and start times, `/private/tmp/nodekeep-test-*`, listeners on
   48100–48199, and `com.google.Chrome.*` directories in the system temporary
   directory. Record the GoogleUpdater log's last line. Compare modification
   times only for `Google/Chrome` and `Microsoft Edge` under
   `~/Library/Application Support`, and `com.google.Chrome.plist` and
   `com.microsoft.edgemac.plist` under `~/Library/Preferences`. For crash
   reports, record the exact file-name list before each launch and keep that
   baseline list in the launch record. Compare the name list after each run,
   not only the total count, because the system may clean old records and
   change the count. You should see: no new crash
   report file name (including any name beginning `ExcUserFault_Google Chrome`),
   no leftover test processes or directories, no listeners on 48100–48199, and
   unchanged modification times for those four
   paths (the sole exception is the running daily Edge profile directory,
   covered in item 5). Never read or list any browser profile directory
   contents; inspect only those path modification times. Also record the
   process IDs and start times of `AuthenticationServicesAgent` and
   `keychainsharingmessagingd`; do not end or stop these processes. Run
   `/bin/ps -axo pid,lstart,comm | /usr/bin/grep -E 'AuthenticationServicesAgent|keychainsharingmessagingd'`
   and record the output; you should see their process IDs and start times
   (record explicitly if either is absent).
3. Use `/usr/bin/log show --info --debug` with the run's start and end times;
   the end time must be at least 5 seconds after the test finishes; for the
   settings export/import group, take it at least 20 seconds after the test
   finishes, because icon-service cache cleanup can appear about 13 seconds
   after the icon service starts.
   In zsh, bare `log` can invoke a different command. Before starting, read
   UserNotificationCenter's latest AutomaticTermination record. If present,
   it should show `_kLSApplicationWouldBeTerminatedByTALKey=1`; if it shows
   another value, stop. If no recent record exists, record that there is no
   recent such record and instead inspect the run window for any
   UserNotificationCenter record that opens a window (`makeKeyWindow` or that
   value changing to 0); stop if one appears. During the run check for new
   SecurityAgent activity, UserNotificationCenter `makeKeyWindow` or a change
   to 0, CoreServicesUIAgent requests for the test, ReportCrash and
   ReportCrashService events, GoogleUpdater launches, and sandboxd and kernel
   denials. You should see no SecurityAgent activity, no window-opening
   UserNotificationCenter or test CoreServicesUIAgent records, no crash
   service Reports, no test-triggered updater launch, and only explicit
   sandbox/kernel denials, counted by target. Distinguish the existing hourly
   updater job from one started by the test. A single launch that runs for more
   than about 20 seconds may produce sandbox denials for a GoogleUpdater launch
   attempted by the test Chrome, including a denied write of an update marker
   under `~/Library/Google/`; record these blocked attempts as known. An
   update process that actually starts or another anomaly still requires
   stopping under item 5.
4. **Check crash report file names after every launch**, including internal
   restarts, then again after shutdown and a short delay for reports to reach
   disk. Monitor multi-launch tests independently. If per-launch checks cannot
   be made, skip them. Check cleanup even on failure or a zero exit status.
   Compare the file-name list with the baseline list; any new file name
   (including any `ExcUserFault_Google Chrome` name) requires stopping even if
   the total count stayed the same or went down. You should see no new crash
   report file name both times and no leftover test files, processes or
   listeners.
5. **Stop and report any anomaly. Do not retry.** Stop on a new dialog or crash,
   a keychain prompt, a test-triggered updater, successful personal-profile access,
   changed settings or directories, an unblocked external request, an affected
   unrelated process, leftovers or inconclusive checks. Record explicit denials
   by target and count. A blocked Crashpad metadata read with no successful
   access or change is expected. Never relax the policy. Ask the owner to
   dismiss an unexpected-quit dialog with **Ignore** or **OK**. Never click
   **Reopen** because it can start Chrome outside the sandbox. Do not interact
   with authorization dialogs.
   The only exception for a changed directory is the daily Edge profile
   directory `~/Library/Application Support/Microsoft Edge` changing
   modification time while the daily Edge is running. Stop and check it, and
   continue only if all five conditions hold, recording the evidence in that
   launch record: (1) the daily Edge main process ID and start time are
   unchanged and no new Edge main process exists (helper process changes do
   not count); if Edge is not running, stop. (2) The system log is complete
   from before launch to the check, shows the other denials from this test
   browser, and contains no line mentioning the Edge path. (3) This launch
   used the pinned launcher and the `launch.rs` digest matches the fixed
   checker value. (4) All other checks passed, including unchanged
   `com.microsoft.edgemac.plist` modification time. (5) Record the change
   time and whether it fell during or after the test browser ran; two
   consecutive changes during the run require stopping and reporting. A
   changed Chrome directory or either preferences file still requires
   stopping immediately.

### Post-launch checks for blocked services

Run these checks after every launch and record the output. In these checks,
"test Chrome" means the main Chrome process and all of its child processes,
including `chrome_crashpad_handler`; where a check says "main process ID",
use only the main Chrome process. The example start and end times below are
from an earlier run; replace them with this launch's actual start and end
times. Take the start time about 1 second before launch and the end time at
least 5 seconds after the test finishes (at least 20 seconds after the test
finishes for the settings export/import group, to capture icon-service cache
cleanup); the `/private/tmp` denial appears
about 3-4 seconds after launch, and the power-log connection appears when
Chrome exits. A test that finishes in less than 4 seconds may end before that
denial appears, so its absence is normal for such a short launch; in that case
verify the other old restrictions in the same launch (see check 7). Do not use
shell variables, loops or conditional tests in these commands.

1. List launchd spawns and denied Mach lookups in this launch's time window:

   ```sh
   /usr/bin/log show --style compact --info --debug --start '2027-01-02 13:30:25' --end '2027-01-02 13:30:34' --predicate 'process == "launchd" AND (eventMessage CONTAINS "Successfully spawned" OR eventMessage CONTAINS "denied lookup")'
   ```

   You should see: denied-lookup lines for the test Chrome main process ID (or
   a child process ID) for the blocked services that Chrome asks for. The
   `denied lookup` lines can under-record attempts (for example, the smart
   card made 7 attempts while launchd wrote 4 denied-lookup lines); do not
   judge blocking from launchd counts alone. For each blocked item, at least
   one failed attempt and no connection is normal; do not require a fixed
   count. If a blocked item is never asked for, record that explicitly and
   treat it as normal. A blocked item that connects, or an attempt with no
   failure record, requires stopping. The `SetStoreUpdateService` denials
   appear here as `denied lookup: name = com.apple.SetStoreUpdateService,
   requestor = Google Chrome[...], error = 159: Sandbox restriction`, in the
   kernel line `Sandbox: Google Chrome(...) deny(1) mach-lookup
   com.apple.SetStoreUpdateService (xpc)` (note the `(xpc)` suffix), and in
   Chrome's own `error 159` / invalidated connection lines. No launchd line
   should spawn `AuthenticationServicesAgent`,
   `keychainsharingmessagingd`, `SafariLaunchAgent` or another blocked
   service. The spawn line itself only says `because ipc (mach)` and does not
   name the requester; compare every `Successfully spawned` line with the
   Chrome connections and service-side records from the next checks to
   identify who caused it. If a new system process cannot be explained, stop
   and report.

2. Check service-side connections for all blocked service processes:

   ```sh
   /usr/bin/log show --style compact --info --debug --start '2027-01-02 13:30:25' --end '2027-01-02 13:30:34' --predicate 'process == "AuthenticationServicesAgent" OR process == "SafariLaunchAgent" OR process == "locationd" OR process == "CoreLocationAgent" OR process == "ctkd" OR process == "corespotlightd" OR process == "useractivityd" OR process == "pbs" OR process == "contentlinkingd" OR process == "usernoted" OR process == "pboard" OR process == "CoreServicesUIAgent" OR process == "iconservicesagent" OR process == "iconservicesd"'
   ```

   You should see no line naming the test Chrome main process ID or any child
   process ID, or recording a connection or registration from
   `com.google.Chrome` for any blocked service. `CoreServicesUIAgent` must have
   no line naming test Chrome or its connection or request in every run.
   `iconservicesagent` and `iconservicesd` are the intentional icon-service
   exception: only during settings export may they show test Chrome
   connections, and at exit each icon service logs one disconnect line
   carrying the test Chrome process ID; that disconnect record is normal and
   does not require stopping. Judge the export connection by the
   system-log order: the new connection must immediately follow the first
   `deny(1) file-write-create` line for the Downloads temporary file, less than
   1 second later. The known expected conditions below apply; at any other
   time a test Chrome PID or connection line (other than the normal exit
   disconnect) requires stopping. An unrelated process's activity can be
   recorded. Any connection or registration from test Chrome (main process or
   child process) for a blocked service requires stopping.

3. List the service names contacted by this launch's test Chrome:

   ```sh
   /usr/bin/log show --style compact --info --debug --start '2027-01-02 13:30:25' --end '2027-01-02 13:30:34' --predicate '(process == "Google Chrome" OR process BEGINSWITH "Google Chrome Helper" OR process == "chrome_crashpad_handler") AND eventMessage CONTAINS "activating connection"'
   ```

   You should see only names from the fixed known lists below. Ignore
   `(anonymous)` entries and `com.apple.xpc.anonymous.*` peer names; the
   `MenuBarAgent` connection is anonymous and remains allowed. Any other new
   service name requires stopping and reporting. The known allowed names are:
   `com.apple.analyticsd`, `com.apple.backupd.sandbox.xpc`,
   `com.apple.cfprefsd.agent`, `com.apple.cfprefsd.daemon`,
   `com.apple.coreservices.appleevents`,
   `com.apple.coreservices.launchservicesd`,
   `com.apple.CoreServices.coreservicesd`,
   `com.apple.distributed_notifications@Uv3`,
   `com.apple.dock.fullscreen`, `com.apple.fonts`,
   `com.apple.hiservices-xpcservice`, `com.apple.linkd.autoShortcut`,
   `com.apple.lsd.mapdb`, `com.apple.lsd.modifydb`,
   `com.apple.metadata.mds`, `com.apple.powerlog.plxpclogger.xpc`,
   `com.apple.runningboard`, `com.apple.system.opendirectoryd.api`,
   `com.apple.SystemConfiguration.DNSConfiguration`, `com.apple.tccd`,
   `com.apple.tccd.system`, `com.apple.window_proxies`, and
   `com.apple.windowserver.active`. `com.apple.powerlog.plxpclogger.xpc` is
   normal only when the main Chrome process activates it during exit; if it
   appears at any other time or from a child process, stop and report. During
   settings export only, `com.apple.iconservices` and
   `com.apple.iconservices.store` are also allowed as known expected
   icon-service connections; either name requires stopping if seen outside an
   export, and any other `com.apple.iconservices.*` name requires stopping.
   The blocked names are the prefixes and exact names in the rule list at the
   top of this file, plus the existing keychain denials
   (`com.apple.CoreAuthentication.agent`,
   `com.apple.CoreAuthentication.agent.libxpc`, `com.apple.SecurityServer`,
   `com.apple.securityd.xpc`, `com.apple.trustd.agent`,
   `com.apple.keychainsharingmessagingd`, `com.apple.security.kcsharing`),
   together with the exact names
   `com.apple.coreservices.quarantine-resolver` and
   `com.apple.coreservices.code-evaluation`; blocked names may appear in
   connection attempts and denial records but must never be connected.
   Cross-check with checks 1 and 2.

4. Check Chrome-side failure records for blocked service attempts:

   ```sh
   /usr/bin/log show --style compact --info --debug --start '2027-01-02 13:30:25' --end '2027-01-02 13:30:34' --predicate '(process == "Google Chrome" OR process BEGINSWITH "Google Chrome Helper" OR process == "chrome_crashpad_handler") AND eventMessage CONTAINS "failed to do a bootstrap look-up"'
   ```

   You should see a `failed to do a bootstrap look-up: xpc_error=[159` line
   for each blocked attempt: pair every `activating connection` line for a
   blocked name with its following failure line. `CoreLocation.agent` does
   not write an activating line; its attempt appears in the launchd denied
   lookup from check 1. The newer blocked names
   (`com.apple.coreservices.quarantine-resolver` and
   `com.apple.coreservices.code-evaluation`) follow the same rule: every
   attempt must have a failure record, and a name that is never asked for is
   recorded as normal. If any blocked attempt has no failure record, stop.
   The launchd denied-lookup count alone does not prove blocking.

5. Verify the five existing service denials are still present under the test
   Chrome main process ID:

   ```sh
   /usr/bin/log show --style compact --info --debug --start '2027-01-02 13:30:25' --end '2027-01-02 13:30:34' --predicate 'process == "launchd" AND eventMessage CONTAINS "denied lookup"'
   ```

   You should see `com.apple.CoreAuthentication.agent`,
   `com.apple.CoreAuthentication.agent.libxpc`, `com.apple.SecurityServer`,
   `com.apple.securityd.xpc` and `com.apple.trustd.agent` each denied with
   `requestor = Google Chrome` at the test Chrome main process ID. If any of
   these five categories is missing or has a different requestor, stop.

6. Verify `/usr/bin/profiles` is still not executable by the test Chrome main
   process:

   ```sh
   /usr/bin/log show --style compact --info --debug --start '2027-01-02 13:30:25' --end '2027-01-02 13:30:34' --predicate 'eventMessage CONTAINS "deny" AND eventMessage CONTAINS "/usr/bin/profiles"'
   ```

   You should see `Sandbox: Google Chrome(<test Chrome main PID>) deny(1)
   process-exec* /usr/bin/profiles`. If it is missing, stop.

7. Verify `/private/tmp` is still not readable by the test Chrome main
   process:

   ```sh
   /usr/bin/log show --style compact --info --debug --start '2027-01-02 13:30:25' --end '2027-01-02 13:30:34' --predicate 'eventMessage CONTAINS "deny" AND eventMessage CONTAINS "file-read-data" AND eventMessage CONTAINS "/private/tmp"'
   ```

   You should see at least one `Sandbox: Google Chrome(<test Chrome main
   PID>) deny(1) file-read-data /private/tmp`. If it is missing, check the
   measured `finished in` time. When the test finished in less than 4 seconds
   (for example the restore-defaults group), no `/private/tmp` denial is
   normal because Chrome reads that path about 3-4 seconds after launch. In
   that case check the other old restrictions in the same launch instead: the
   five service denials in check 5, the `/usr/bin/profiles` denial in check 6,
   and a `code_sign_clone` write denial (`Sandbox: Google Chrome(<test Chrome
   main PID>) deny(1) file-write-create .../code_sign_clone...`). If the test
   ran for at least 4 seconds and the `/private/tmp` denial is missing, or any
   of those other old restrictions is missing, stop.

8. For settings export or download runs, verify the denied temporary write in
   the owner's Downloads folder:

   ```sh
   /usr/bin/log show --style compact --info --debug --start '2027-01-02 13:30:25' --end '2027-01-02 13:30:34' --predicate 'eventMessage CONTAINS "deny(1) file-write-create" AND eventMessage CONTAINS "/Downloads/"'
   ```

   You should see one `Sandbox: Google Chrome(<test Chrome main PID>)
   deny(1) file-write-create ~/Downloads/.com.google.Chrome.*` line per
   export. Chrome first tries to create its temporary download file in the
   owner's Downloads folder, and the launcher denies it, so nothing is written
   and no content can be read. This write restriction must remain. Do not
   inspect the owner's Downloads folder. Each export must have exactly one
   denial line: stop if the count is higher or lower than the number of
   exports, or if any read or other action on that path appears. The system
   log records only denied actions, so one missing line (or zero) may mean the
   write succeeded; treat fewer lines as a possible write and stop.

Known expected query: test Chrome (main process and child processes) may query
camera and microphone authorization status (about two queries each near launch
or exit). This is only a status query: no request, no prompt, and no device
opened. The system may record the query under the program that started the
test, such as Orca. If a request, prompt, or opened device appears, stop.

Known expected Dock activity during settings export: for each export, Chrome
redraws its own Dock icon twice and then the Dock creates one bookmark. This is
known; a prompt or a settings change requires stopping. For each export, the
file must appear inside the test-created `settings-export-local` directory as
exactly one parseable `zashboard-settings.json`; stop if it is missing,
deleted, accompanied by extra files, or only a partial file. If one blocked
name is requested more than 50 times, or the test takes more than 20 seconds,
report before continuing. A test that runs longer than about 20 seconds may
also log a denied write of an update marker under `~/Library/Google/`; record
that blocked attempt as known.

Known expected icon service activity during settings export: test Chrome may
connect to `com.apple.iconservices` and `com.apple.iconservices.store` only
during an export. The system log has no explicit export-start line, so judge by
order: the connection must immediately follow the first
`deny(1) file-write-create` line for the Downloads temporary file, less than
1 second later. It must not contact icon services before that denial or when
no export is running, and must not contact any other
`com.apple.iconservices.*` name. The icon service may already be running, or
the system may start one process immediately after Chrome requests it; do not
end that process. On the service side, `iconservicesagent` and
`iconservicesd` normally each have one connection line carrying the test
Chrome process ID; at exit each logs one disconnect line carrying that
process ID. The disconnect record is normal and does not require stopping.
You should see: connections only during export, only to those two
names, and immediately after the first Downloads denial; at most one icon
service process started in response to the Chrome request; `resulted in Full
match` in Chrome's icon lookup (an existing icon was used); no `Dispatching
generation request` line (zero requests to generate a new icon); and either no
`Garbage collection complete: removed` line or one that removed zero entries
(this cleanup line can appear about 13 seconds after the icon service starts,
and may be absent when the icon service was already running); no window or
prompt; no new crash report file name (including any name beginning
`ExcUserFault_Google Chrome`); no `Failed to get the icon cache path`; and no
ReportCrash or ReportCrashService event. Stop if Chrome contacts icon services
before the first Downloads denial or without an export, contacts any new name,
starts more than one process, shows a prompt or window, logs
`Dispatching generation request`, cleanup removes anything other than zero
entries (`Garbage collection complete: removed` with a non-zero count),
`Failed to get the icon cache path` appears, any other line names the test
Chrome process ID on the icon-service side, any new crash report file name
appears, or ReportCrash/ReportCrashService starts. `CoreServicesUIAgent`
remains forbidden for test Chrome connections.

Before adding a new kind of action (downloads, uploads, printing, notifications
and similar), probe it once in a separate approved launch, list every system
service it brings up, and decide which names to deny before writing the full
test.

Count failure records per blocked name. A count above 50 for one name
indicates repeated retries; stop and inspect (page-heavy runs can have dozens
of Spotlight and SetStoreUpdateService attempts; keep below 50). Use the group
time thresholds below; if the measured `finished in` time exceeds the
threshold, report before continuing:

| Group | Earlier time | Report if above |
|---|---|---|
| `connections_detail_settings_layout` | 4.22 seconds | 10 seconds |
| `connections_list_and_filters` | 5.3-6.9 seconds | 10 seconds |
| `connections_disconnect` | 6.2-7.9 seconds | 12 seconds |
| `proxy_layout_search_mobile_and_options` | 3.9-8.1 seconds | 12 seconds |
| `proxy_speed_tests` | 10.2-10.4 seconds | 15 seconds |
| `proxy_switch_and_disconnect` | 15.4-16.0 seconds | 20 seconds |
| `settings_backends` | 13.28-13.69 seconds | 20 seconds |
| `settings_export_import` | 4.08-4.73 seconds | 12 seconds |
| `settings_reset_defaults` | 2.61-2.88 seconds | 10 seconds |

For the two possibly already-running system processes, record their process
IDs and start times before launch, do not end or stop them, and compare after
launch:

| Situation | Action |
|---|---|
| Both unchanged and no connection from test Chrome | Normal |
| A process disappeared | Normal; record it |
| New process and a connection from test Chrome | Stop |
| New process, no test Chrome connection, cause can be identified | Record and continue |
| New process, cause cannot be identified | Stop |

## Choose a command from the repository root

Run only the eight pure data tests, without a port or measurement guard.
Check the summary for **8 passed, 0 failed, 0 ignored**. An unmatched filter
can exit successfully. When adding a data test, update the exact list and
count together here, in verify.yml and in the workflow contract. Update
the reviewed workflow pins as well.

```sh
cargo +1.101.0 test --offline --locked --manifest-path tools/tests/browser/Cargo.toml --lib -- --exact cdp::synthetic_dom_responses cdp::input_and_timeout_data cdp::page_event_cleanup launch::offline_policy mock::clear_live_history mock::golden_frames tests::standards websocket::rfc_sample
```

Never run all ignored tests together. Some include internal restarts and
some refer to an obsolete server. For the 73 captured rows on real loopback
transports, use only the guarded Rust mock with the exact test
`tests::protocol` and `--ignored --exact`. It does not launch Chrome.

Prefer one named test per run. Choose **one** line, then complete the checks
above. Each of these tests starts Chrome twice. Neither fits a single-launch
approval.

```sh
cargo +1.101.0 test --offline --locked --manifest-path tools/tests/browser/Cargo.toml --lib -- --ignored --exact cdp::exercise --nocapture
cargo +1.101.0 test --offline --locked --manifest-path tools/tests/browser/Cargo.toml --lib -- --ignored --exact launch::abnormal_exit --nocapture
```

## One launch with a click assertion

Use this crate as a path dependency in a local Rust project. For a blank-only
check, keep only launch, read `browser.version`, and close without creating a page.

```rust
use nodekeep_browser::{Browser, Response, Result, Server};

fn main() -> Result<()> {
    let site = Server::serve(None, |_| {
        Response::new(200, "text/html", "<input id=ok type=checkbox>")
    })?;
    let mut browser = Browser::launch()?;
    let page = browser.page()?;
    browser.goto(&page, &site.url())?;
    browser.wait(&page, "#ok")?;
    browser.click_selector(&page, "#ok")?;
    assert_ne!(browser.node(&page, "#ok:checked")?, 0);
    browser.close_page(page)?;
    browser.close()?;
    drop(site);
    Ok(())
}
```

Use `Site::load` for a static snapshot and `site.file(&request.path, false)`
for a file or 404. Replace the snapshot to change releases. Compare `release`,
`assets` and `matches_assets`. Check URLs, status and SHA-256 via
`cache_snapshot`, then verify offline startup in a fresh page.

Use `viewport` for size, touch and CPU throttling. A restart reuses only the
test profile. Inspect page `events` and verify zero `dropped_events`. Return
Allow, Block or Fulfill promptly in interception callbacks. Never wait on the
browser from its reader thread.

`mock::Mock::start(mock::State::default(), None)` supplies two example
connections on documentation networks. Release `state.lock()` before waiting.
See `src/tests.rs` for `broadcast`, `events` and `push`. Clearing state.requests removes
the visible history only. It does not cancel subscribers. Capture page
events before close_page, which discards that session's events and rule.
Check dropped_events before restarting and again before closing.

## Known limits

- Interception and offline mode apply only to the current page. Service workers
  and popups are outside their scope. Use `bypass_worker` when appropriate.
  The outer sandbox still blocks external traffic.
- The launcher supports only this Mac and depends on the deprecated macOS
  `sandbox-exec` tool.
- Killing the test parent can leave Chrome, directories and ports behind.
  Manually verify ownership and clean up only this run's resources. A PID
  alone does not prove ownership. Leave historical reports and profiles alone.
- Clicks target the element center without checking for an overlay.
- The version response has a one-second read timeout. A busy machine can cause
  a false failure. Verify cleanup and report it before any newly approved run.
- A single launch that runs longer than about 20 seconds may log sandbox denials
  for a GoogleUpdater launch attempted by the test Chrome, including a denied
  write of an update marker under `~/Library/Google/`. Record these blocked
  attempts as known; stop and report if an updater process actually starts or
  any other anomaly appears.

Estimated writing, incremental build and debugging time for a simple assertion
is 15–30 minutes in Rust and 10–20 in JavaScript. For offline or multi-page
tests, allow 45–90 and 30–60 minutes respectively. These are estimates,
excluding initial builds and queue time.

## Local mock example

In a separate Rust project add a path dependency named nodekeep-browser,
then run `cargo +1.101.0 generate-lockfile --offline` and
`cargo +1.101.0 check --offline --locked`. These steps only compile.
Running the example counts as one launch and needs the checks above.
Pass the extracted dist directory as the first argument.

The server chooses mock.server.port. Set state.token to the raw synthetic
secret for Bearer authentication. This example waits for the save button to become enabled
before submitting. Use clear for empty input, fill to replace a field and
chord for modifiers (Alt 1, Ctrl 2, Meta 4, Shift 8). Avoid secrets in
selectors because timeouts include the selector and elapsed time.

```rust
use nodekeep_browser::{Browser, Message, Result, Server, Site, mock, wire};
use std::{path::Path, time::Duration};

fn main() -> Result<()> {
    let site = Site::load(Path::new(&std::env::args().nth(1).expect("dist")))?;
    let host = Server::serve(None, move |r| site.file(&r.path, false))?;
    let mut state = mock::State::default();
    state.token = Some("synthetic-test".into());
    let mock = mock::Mock::start(state, None)?;
    let mut browser = Browser::launch()?;
    let page = browser.page()?;
    browser.goto(&page, &host.url())?;
    browser.fill(&page, "#token", "synthetic-test")?;
    browser.fill(&page, "#be-host", "127.0.0.1")?;
    browser.fill(&page, "#be-port", &mock.server.port.to_string())?;
    browser.wait(&page, "#be-save:not([disabled]):not([aria-disabled])")?;
    browser.click_selector(&page, "#be-save")?;
    browser.wait(&page, "#connection-status[data-phase=online]")?;
    browser.click_selector(&page, "a[href='#/connections']")?;
    let button = "[data-id='conn-1'] [data-op='close']";
    browser.wait(&page, button)?;
    browser.click_selector(&page, button)?;
    nodekeep_browser::wait_for(Duration::from_secs(5), Duration::from_millis(50), || {
        let state = mock.state.lock().unwrap();
        Ok(state.closed.iter().any(|c| c.id == "conn-1"))
    })?;
    {
        let state = mock.state.lock().unwrap();
        let r = state.requests.iter().find(|r| r.method == "CloseConnection").unwrap();
        assert!(r.authorized && r.status == Some(0));
        assert_eq!(wire::CloseConnectionRequest::decode(r.payload.as_slice())?.id, "conn-1");
    }
    assert_eq!(browser.dropped_events(), 0);
    browser.close()
}
```

Use state.closed for removed rows and state.requests for authorization,
payload and status. Never hold the lock while waiting for the next event.
Browser.timeout applies to commands and waits. Disconnect sets it to 700 ms
for the shutdown request. Explicit close reports process shutdown errors.
Drop attempts cleanup even on early return but cannot report success.

## Display comparison

Use two checked local package directories named `old/dist` and `base/dist` under `NODEKEEP_PACKAGES`. The latter holds the candidate. Keep both outside the checkout. Each case checks its own package against the worker template. Compile once without starting a browser.

1. `export NODEKEEP_PACKAGES=/absolute/path/to/packages`
2. `cargo +1.101.0 test --offline --locked --manifest-path tools/tests/browser/Cargo.toml --lib --no-run`

After approval, follow the isolation checklist above separately for each of the four launches. Run one command at a time. Use a fresh output directory for each display test. Stop on anomalies.

1. `cargo +1.101.0 test --offline --locked --manifest-path tools/tests/browser/Cargo.toml --lib -- --ignored --exact scenarios::a_login --nocapture`
2. `cargo +1.101.0 test --offline --locked --manifest-path tools/tests/browser/Cargo.toml --lib -- --ignored --exact scenarios::immediate_submit --nocapture`
3. `NODEKEEP_DISPLAY_OUT="$NODEKEEP_PACKAGES/recovery" cargo +1.101.0 test --offline --locked --manifest-path tools/tests/browser/Cargo.toml --lib -- --ignored --exact scenarios::display::restricted_and_recovery --nocapture`
4. `NODEKEEP_DISPLAY_OUT="$NODEKEEP_PACKAGES/live-pairs" cargo +1.101.0 test --offline --locked --manifest-path tools/tests/browser/Cargo.toml --lib -- --ignored --exact scenarios::display::comparison --nocapture`

For a separately approved visual follow-up after a completed timing run, use the following command alone with a new directory. It skips all timing samples and cannot pass or replace the opening-speed check.

`NODEKEEP_DISPLAY_OUT="$NODEKEEP_PACKAGES/visual-only" cargo +1.101.0 test --offline --locked --manifest-path tools/tests/browser/Cargo.toml --lib -- --ignored --exact scenarios::display::visual_only --nocapture`

The combined case reserves the timing origins until the browser closes. Each screenshot page requires empty local storage before importing its settings. A failed overview wait reports the actual theme and individual DOM conditions and attempts a diagnostic screenshot.

The recovery case returns a missing WASM file once and restores it before clicking Reload. On a separate target, a fixed test-only CDP preload removes Cache Storage, locks, service workers, subtle crypto and randomUUID before navigation. Check both document reports, including the retained random number generator. The fixture accepts no script input. This simulates missing APIs on loopback. Real LAN HTTP remains untested.

The combined comparison alternates five old and five new navigations in one process on distinct fresh origins. It prints each elapsed time from navigation to a visible running app and checks that the new median does not exceed the old one. Separately, it replays identical traffic samples and connection rows with reduced motion. Compare the paired PNGs in `pairs.html` for each theme. Check labels, curves, flow widths, highlights, tooltip placement and text, wallpaper, opacity and blur. Only the local clock varies in the normalized curve text. These still images cannot establish frame rate.

## Current dashboard cases

Set NODEKEEP_PACKAGES to a local directory containing 400/dist and 401/dist
from the locked 4.0.0 and 4.0.1 archives, base/dist from a clean local build
and 4.0.2/dist and 4.0.3/dist from **local-only** version fixtures. Record
archive hashes and fixture commits. Change only app-rust/b/version in
separate fixture copies. The numbers here do not denote published releases.
First run the exact ignored test scenarios::manifests without Chrome. It
checks each package against the worker template and both asset manifests.
Then select a single approved test using the same command form as above.

| Exact test | Launches | Scope |
|---|---:|---|
| scenarios::immediate_submit | 1 | Enter and click within 400 ms of editing the port on separate origins |
| scenarios::a_login | 1 | Mixed imports, bad host, repair, authenticated subpath, card storage |
| scenarios::b_faults | 1 | Five distinct origins under /panel/, first visit and recovery |
| scenarios::c_rollback | 2 | Upgrade, rollback and offline restart with generic WASM MIME |
| scenarios::d_capacity | 1 | Three releases retained, fourth waiting, last client closes, sibling unaffected |

Reserve ports 48130–48134, 48140 and 48150 inside the approved range.
Read [the assertion map](COVERAGE.md) for combined checks and omissions.

### Daily connection, proxy and settings page cases

Run the daily page tests after changing the connections, proxies or settings
page, shared controls, notices, settings or stream handling they use,
the browser-test mock, and before a release. They do not run in CI or in
`browser-data`; run them manually on this Mac with the approval and isolation
checks above.

Three ignored tests cover daily operations on the connections page. Each test
starts Chrome once, runs independent small scenarios on fresh pages and mock
backends, continues after an individual failure, and reports every failure at
the end. They use `NODEKEEP_PACKAGES/base/dist` and a restricted loopback HTTP
page whose missing secure-context APIs are verified per document. A fixed
preload script removes those listed APIs before each document; the tests add no
other page script. A background helper pushes `SubscribeStatus` every two
seconds. Each scenario checks all backend requests recorded after its last
request-history clear for no probe or reconnect request and that no request
left loopback; scenarios that reload clear the request history only after the
new document is confirmed, so the period before the reload is not covered by
that check.

```sh
cargo +1.101.0 test --offline --locked --manifest-path tools/tests/browser/Cargo.toml --lib -- --ignored --exact scenarios::pages::connections_list_and_filters --nocapture
cargo +1.101.0 test --offline --locked --manifest-path tools/tests/browser/Cargo.toml --lib -- --ignored --exact scenarios::pages::connections_disconnect --nocapture
cargo +1.101.0 test --offline --locked --manifest-path tools/tests/browser/Cargo.toml --lib -- --ignored --exact scenarios::pages::connections_detail_settings_layout --nocapture
```

| Exact test | Launches | Scope |
|---|---:|---|
| scenarios::pages::connections_list_and_filters | 1 | List, live updates, search, table sort, source filter, tabs, pause, table grouping |
| scenarios::pages::connections_disconnect | 1 | Single close success/failure, close all, filtered batch cases, navigation return, long-list scroll close |
| scenarios::pages::connections_detail_settings_layout | 1 | Detail tabs, column settings, quick hide, narrow card layout, card sort/direction, card disconnect and reload |

All three connection tests, all three proxy tests and all three settings
tests below are ignored by default and are not part of `browser-data`. The
exact eight-test data command still reports 8 passed; the nine daily-page
ignored tests bring its filtered-out count from 20 to 29. The default `--lib`
run without filters reports 8 passed, 0 failed and 29 ignored.

Covered daily operations: initial rows and pushed add/update/close; search
(case-insensitive, no match, clear); table header sort with stored sorts;
source filter with distinct and `Inner` sources; active/all/closed selection
including reload behavior (reload returns to active and only keeps the closed
choice); pause/resume proved by the live sidebar count; table grouping;
single close success and failure notice; unfiltered close-all; filtered batch
by partial search, search matching all, source matching all, `Inner` matching
all, and navigating away/back; an 80-row list scrolled before closing a visible
row; detail tabs with an internal destination; column remove/re-add persistence
and quick hide persistence; narrow card layout, stored card sort key and
direction persistence, and disconnecting a visible non-first card; card reload
keeps card layout and sort settings. The failure notice text is asserted in
fixed English.

Manual or not covered: search-scope toggle; card grouping, presets and card
field editing; real LAN address and `isSecureContext=false` (only the removed
secure-context APIs are simulated); real sing-box, GeoIP lookups, external
icons, clipboard copy, log export/download, file import, drag resizing or
reordering, press-during-update races, real phone touch and input methods,
visual/font/animation checks, multi-tab sync, close-all failure (the mock can
fail only single close), and long-running or very large list performance.

### Daily proxy page cases

Three ignored tests cover daily operations on the proxies page. Each test
starts Chrome once, so the three commands below use three Chrome launches for
a full proxy run. Each test runs independent small scenarios on fresh pages
and mock backends, continues after an individual failure, and reports every
failure at the end. They use `NODEKEEP_PACKAGES/base/dist` and the same restricted
loopback HTTP page, fixed preload script and two-second `SubscribeStatus`
helper as the connections page. Proxy scenarios enable reduced motion through
the existing test helper; notifications are still tested, while notification
animations and layout transitions are not tested. Each scenario checks all
backend requests recorded after its last
request-history clear for no probe or reconnect request and that no request
left loopback; scenarios that reload clear the request history only after the
new document is confirmed, so the period before the reload is not covered by
that check. A single launch longer than about 20 seconds may log a blocked
GoogleUpdater launch attempt from the test Chrome, including a denied write of
an update marker under `~/Library/Google/`; record it as known, and stop only if
an update process actually starts or another anomaly appears.

```sh
cargo +1.101.0 test --offline --locked --manifest-path tools/tests/browser/Cargo.toml --lib -- --ignored --exact scenarios::pages::proxy::proxy_switch_and_disconnect --nocapture
cargo +1.101.0 test --offline --locked --manifest-path tools/tests/browser/Cargo.toml --lib -- --ignored --exact scenarios::pages::proxy::proxy_speed_tests --nocapture
cargo +1.101.0 test --offline --locked --manifest-path tools/tests/browser/Cargo.toml --lib -- --ignored --exact scenarios::pages::proxy::proxy_layout_search_mobile_and_options --nocapture
```

| Exact test | Launches | Scope |
|---|---:|---|
| scenarios::pages::proxy::proxy_switch_and_disconnect | 1 | Switch success with in-flight state, switch failure/retry, unconfirmed switch timeout/retry, automatic disconnect of only matching connections, pushed group and node updates |
| scenarios::pages::proxy::proxy_speed_tests | 1 | Single node and group speed tests, all speed tests with disabled spinner state, success/failure notices and final delays |
| scenarios::pages::proxy::proxy_layout_search_mobile_and_options | 1 | Expand/collapse persistence across reload, group/node search and clear, mobile panel selection and Escape, latency sorting and reorder, hide-unavailable toggle, paused connection-page automatic disconnect, paused proxy group rates following live traffic |

Covered daily proxy operations: node switch request group/outbound and selected
state; switch failure and backend-unconfirmed notices, unchanged selection,
retry, and no disconnect before success; automatic disconnect only for
connections whose chain matches the group (including empty-chain fallback and
nested chains) with no close-all; browser request events matched against the
mock request list for switch/disconnect/mobile selection scenarios; single,
selector-group and native-group URLTest requests, all-test disabled spinner
state, failure notices and restored delays after failed all-tests; pushed
group selection and node delay updates; expand/collapse and stored map across
reload; case-insensitive group search, node search mode, empty state and clear;
390px mobile panel opening, node selection and Escape; latency sort selection
and reorder after pushed delays and speed tests; hide-unavailable toggle;
paused connection page: pushing two new connections (one matching, one not) and
closing a third while paused, then switching `Proxy` to `Node-B` disconnects
only the live matching connections (including the new matching one), does not
disconnect the new nonmatching connection or the already closed one, never
sends close-all, and returning to the connections page still shows `Resume` and
the frozen three-row snapshot. The same layout test also covers paused proxy
group rates: with the connections page paused, a traffic update and a new
connection arrive, the frozen list stays at one row while the sidebar live
count changes from one to two, opening the proxy page shows exact live upload
and download rates (`3.2 kB/s` and `9 kB/s`), and a further update while the
proxy page is open changes them to distinct exact rates (`6.1 kB/s` and
`17.6 kB/s`); returning to the connections page still shows `Resume` and the
frozen one-row list. The panel unit tests cover the new live-list, live-start
and live-speeds helper methods, including live-speed aggregation rules and
paused updates; they cannot catch the auto-disconnect call sites or the
`proxy_render` call site reverting to the frozen list. Only manually running
this proxy layout browser test catches those call-site regressions; the GitHub
automatic checks (unit tests and `browser-data`) do not run it and cannot catch
it. A break experiment with the pre-fix package cannot prove the further
update while the proxy page is already open, because that package stops at the
earlier wait for the first live upload rate. The Proxy tab inside connection
details shares the same node-switch and rate-display code and is fixed by the
same changes, including live group rates while paused, but has no separate
browser scenario here. The selector-text
assertions use fixed English, concurrent URLTest requests are checked as exact
multisets, and scenarios hold SelectOutbound/URLTest responses until the test
releases them (the mock hold is off by default).

Manual or not covered: folder management tabs, create/rename/delete, automatic
rules, manual selection and drag ordering; display preference changes (two
columns, truncation, preview type, card size, icon size/margins and latency
thresholds); animations and layout transitions (proxy tests force reduced
motion); real sing-box switching, real URLTest results and timeouts, real LAN
or phone devices, `isSecureContext=false`, HTTPS/offline/PWA; press-during-
reorder races; right-click or long-press; chain path dialogs; loadbalance or
fallback group kinds and `speedtest-mode=core`; concurrent switches across
groups; detail-page Proxy tab node switching while connections are paused (same
code path, fixed, not separately automated); hover tooltips; multi-tab sync;
localized failure text. Mutation checks are not part of this suite; A5 (server
push), B3 (speed-test failure notices) and C1 (expand/collapse reload) have no
mutation proof.

### Daily settings page cases

Three ignored tests cover daily backend management, settings export/import and
restore-default operations on the settings page. Each test starts Chrome once,
so the three commands below use three Chrome launches for a full settings run.
Each test runs independent small scenarios on fresh pages, origins and mock
backends, continues after an individual failure, and reports every failure at
the end. They use `NODEKEEP_PACKAGES/base/dist`, the same restricted loopback
HTTP page, fixed preload script and two-second `SubscribeStatus` helper as the
other daily tests, with reduced motion enabled. Some scenarios start a second
mock backend on another loopback port in the same 48100-48199 range. Each
scenario checks the complete request list on the mock side and the browser
side, including explicitly allowed requests that the test library blocks;
automatic preview requests that do not carry a password have variable counts,
while authenticated requests, subscriptions and save requests are counted
exactly.

Settings file tests create two owner-only subdirectories inside the launcher's
temporary profile (`/private/tmp/nodekeep-test-<pid>-<nonce>`): one for exports
and one for import fixtures. The helper finds exactly one profile for the
current process, checks that it is a real directory (not a link), owned by the
current user with owner-only permissions, and only reads or writes those two
test-created subdirectories; browser-written profile contents are never
inspected. Subdirectory names avoid `Downloads` because the APFS volume is
case-insensitive. The profile is removed by the launcher on close and the tests
verify no `nodekeep-test-<pid>-*` directory remains.

Export uses the panel's Blob and `<a download="zashboard-settings.json">`
action. The tests set `Browser.setDownloadBehavior` to the test-created export
subdirectory, verify the file appears there with the expected settings and no
backend address or password, then turn downloads off (deny behavior) and
remove the file. The launcher denies writes outside the temporary profile and sets
`HOME`/`TMPDIR` to it. During export Chrome first tries to create a temporary
file in the owner's Downloads folder
(`~/Downloads/.com.google.Chrome.*`); the launcher denies that write, nothing
is written, and the owner's Downloads folder must never be inspected. This
write restriction must remain: each export must have exactly one
corresponding `deny(1) file-write-create` record for that path. Stop if the
count is lower or higher than the number of exports, or if any read or other
action on that path appears. The system log records only denied actions, so
one missing line (or zero) may mean the write succeeded; treat fewer records
as a possible write and stop. Each export
also redraws Chrome's Dock icon twice and then creates one Dock bookmark;
that is known, and a prompt or a settings change requires stopping. The
launcher change denies only the two quarantine services and intentionally
leaves icon services allowed; if this launcher change is withdrawn, do not run
this settings export/import group again. A failed download requires stopping and diagnosing whether the test
library blocked the `blob:` request, the launcher denied a write, or Chrome did
not download; existing interception rules must not be changed without review.
The failure diagnosis also lists names in the test-created export subdirectory
only and prints any page download start/progress/complete/cancel events the
browser emits without failing when those events are absent.

Import never clicks `#st-file`. It uses the test-only CDP file-input helper on
`#settings-file` with a file name resolved inside the test-created fixtures
subdirectory; the helper accepts only a file name, requires a regular file (not
a symlink) whose real path stays inside that directory, and does not open a
system file chooser. The real button and system picker remain manual. There is
no copy button in these three blocks; if one is added later, the system
pasteboard cannot be read or used as proof and the panel's "Copied
successfully" notice alone is not proof of a successful copy. After restore
defaults the page language follows the system and the actual theme name is
applied, so assertions after that reset use storage keys, language-independent
selectors, attributes and storage rather than English text or a fixed theme
attribute. Deleting the last backend makes the panel probe the default
`127.0.0.1:9090` address once; the settings test requires exactly that one
request to that exact address, and accepts either a test-library block or the
panel's own dialog-close cancellation, both with no response received; other
external requests still fail. The add-backend scenarios fill the port first
and wait for automatic check results before saving; they tolerate zero or one
request to that same 9090 URL with either outcome, without making its count
fixed. Immediate submission after changing the address is covered by the
existing `scenarios::immediate_submit` test on the first-connect page, which
uses the same backend form code; the B1 settings scenario waits for the
automatic check result before saving.

```sh
cargo +1.101.0 test --offline --locked --manifest-path tools/tests/browser/Cargo.toml --lib -- --ignored --exact scenarios::pages::settings::settings_backends --nocapture
cargo +1.101.0 test --offline --locked --manifest-path tools/tests/browser/Cargo.toml --lib -- --ignored --exact scenarios::pages::settings::settings_export_import --nocapture
cargo +1.101.0 test --offline --locked --manifest-path tools/tests/browser/Cargo.toml --lib -- --ignored --exact scenarios::pages::settings::settings_reset_defaults --nocapture
```

| Exact test | Launches | Scope |
|---|---:|---|
| scenarios::pages::settings::settings_backends | 1 | Add/validate/edit/switch/delete backends, wrong address/path/password notices, active-backend reconnect, refresh persistence, one localhost:9090 probe after deleting the last backend (blocked or panel-canceled, no response) |
| scenarios::pages::settings::settings_export_import | 1 | Export confirmation and content without secrets, export/import round trip and cancel, malformed and invalid-value files rejected unchanged, old-version keys migrated with skip notice and connections configuration updated |
| scenarios::pages::settings::settings_reset_defaults | 1 | Reset confirmation and cancel unchanged; confirmed reset clears settings slots, removes language/theme keys, keeps backends/active selection, connection and log history, cache keys and traffic-order marker |

Manual or not covered: URL import and automatic URL import; the real system
file chooser and choosing files by hand; a real browser's default Downloads
folder, overwrite prompts and quarantine effects; restore-default removal of a
custom background picture and browser IndexedDB history; backend drag
reordering, timeout and other failure branches (HTTP 403 and similar); the rest
of the settings page (search, customization, appearance, advanced dialogs,
mobile layout, animations and visual checks); real sing-box and real network
authentication; and copy actions (none exist in these three blocks). The
existing 20 Manual entries remain manual.

### Known timing limits

The activation wait matches a worker under the scope without identifying
the new version. A delayed message from the old worker can end the wait
early and cause a false failure. The subsequent version and cache checks
still reject the wrong release. A version label in an old tab only detects
an unexpected refresh. It does not establish that every resource still loads.

The historical debounce failure is covered by `scenarios::immediate_submit`.
Both click and Enter should submit within the edit window. Check the elapsed
time and authenticated requests for each independent origin.

### Manual review before release or any offline worker change

Use the approval, isolation and shutdown checks above for every launch.
Use a fresh test profile per route, synthetic credentials and a loopback
server. Keep the same origin and profile across each transition. Record
release IDs, response hashes, worker state and cache keys before and after.
A cold offline check means stopping the site, confirming connection refusal
and reopening with the same profile. Keep the local mock running if needed.
Do not run archived scripts. If a fault needs unavailable instrumentation,
record it as untested. Evidence paths below are relative to the private
nodekeep-verify archive. R stands for 86/b/review-rollover-recovery.

| Prerequisite | Action | Expected result | Earlier record |
|---|---|---|---|
| Three active generations and a disposable worker interruption fixture | Interrupt a fourth install after the rollover marker but before the index. Verify no pending install remains. Serve the next build. | The orphan disappears before the next waiting slot is used. All three old caches survive unchanged until clients close. The next release opens offline. | R/recovery-orphan.json |
| A committed fourth generation with a leftover marker | Interrupt after the index is written and activation completes, before marker cleanup. Verify the old active worker and no waiting worker, then install another version. | The committed cache retains its bytes, the next update activates and both versions remain usable offline. | R/recovery-active.json |
| A fourth generation already waiting with old tabs open | Offer a fifth version, stop the site, close all but one old tab, then close the last. | The fifth cannot displace the waiting worker. The fourth takes over only after the last client closes. | R/rolling.json |
| An installed release and a server able to pause a WASM response | Hold the next WASM during navigation, reload, release it and navigate back from outside the scope. | The old page opens while blocked and stays on its version until refreshed. A new navigation after activation opens the new release. Record history restoration separately. | R/rolling.json |
| A known cache snapshot and a disposable server with a conflicting response | Serve altered icon bytes under the same release ID and request an update. | Verification rejects the collision and the original snapshot is identical. | R/rolling.json |
| A working old install and an independent fresh origin | In turn serve index 404, incorrect release ID, wrong index bytes or bad WASM as octet-stream. Repeat under a nested mount. | The installed page still opens offline, the candidate leaves no cache and a fresh visit fails visibly. Repair the response and verify the upgrade. | R/update-eight-root.json, R/update-octet-wrong.json |
| Old and new releases with optional assets | Warm one optional asset, leave another cold, upgrade and disconnect the site. Inspect an old tab and a new page. | Required assets verify and both pages stay usable. Record which optional files remain available separately from required files. | 166/dev/cache-final.log and 166/dev/octet-final.log |
| Each of v3.32.5 and beta.14, separately at / and /panel/ | Save a backend, password, dark theme and language. Replace the site with v4.0.1, refresh and cold-open offline. | The panel shows v4.0.1, reconnects, preserves old keys and migrates settings into settings-v2. Both upgrades were tested with the current worker logic. | 134/test/RELEASE-4.0.1-REPORT.md §5b |
| A retained previous package and a working upgraded profile | Restore the previous package on the same path, refresh and cold-open offline, then upgrade again. | Each step shows the intended version without losing credentials or preferences. Record rollback to Vue separately from upgrades. | 134/test/RELEASE-4.0.1-REPORT.md §5a for 4.0.x, 118/test/STAGE7-RETRY120-61BFDC5F-REPORT.md §1.3 for an earlier candidate and Vue |
| Old stable card settings and a reversed beta order | Seed both with the storage API. Open card settings, toggle one, reload and compare the original raw keys. Repeat without beta keys. | Beta takes priority when present. Supported cards retain order and visibility. The toggle persists and original keys stay unchanged. Audit same-value writes by source review. | 7d1b3421 test/overview-card-order.mjs (historical specification) |
| One saved invalid endpoint per clean profile | Seed each of the ten historical strings, observe requests before editing, repair it and reload. | No connection to the invalid target, no extra record and the original ID survives repair. | 7d1b3421 app-rust/b/tests/review-address.mjs, 166/dev/original4.log (obsolete form failures) |

The interrupted-install records above use early workers. Repeat those
checks against the release candidate. If legacy deployments return, also
review the following retired cases.

| Prerequisite | Action | Expected result | Earlier record |
|---|---|---|---|
| Adjacent Vue and Rust scopes and a build with a configurable return link | Change only the link, deploy and open both scopes offline. | The release ID changes, the link points to the new path and Vue cache bytes and unrelated entries stay unchanged. | R/rolling.json |
| The old unbounded cache format and several open clients | Upgrade from the pre-limit build, keep tabs open, disconnect and then close them. | Old pages remain usable until the final close. The bounded worker then activates and cleans up. | R/migration.json |
| A pre-protection worker and a broken entry | Observe the online entry during the fault, stop the site and reopen. | Record the historical online exposure separately. Offline access must retain the old release. | 86/b/review-fixes/update-transition.json |
