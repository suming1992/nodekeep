# Local Rust browser tests

Use Rust 1.101.0, cached locked dependencies, synthetic data and test passwords.
Only the pinned launcher in `src/launch.rs` may start the dedicated Chrome.
Never run old scripts, including `browser-fixture.mjs`, `chrome.mjs` or external
wrappers. Skip comparisons that cannot use this launcher. Never launch from an
earlier revision or run Chrome with `--no-sandbox` outside the required
`sandbox-exec` policy. Use loopback ports 48100–48199 only.

## Before and after each run

1. Obtain approval and register the Beijing time window on the main ticket.
   Warn the owner that a system dialog may appear. Avoid minutes 38 through 45
   of every hour. Check the time before each launch. Stop if a build or
   measurement window is reserved, a guard is missing, or the reviewed hashes,
   Chrome version or isolation prerequisites cannot be verified.
2. Record a baseline and compare it after each run. Include Chrome crash reports
   in `~/Library/Logs/DiagnosticReports`, test processes and helpers, other browser
   processes and start times, `/private/tmp/nodekeep-test-*`, listeners on
   48100–48199, and `com.google.Chrome.*` directories in the system temporary
   directory. Record the GoogleUpdater log's last line. Compare modification
   times only for `Google/Chrome` and `Microsoft Edge` under
   `~/Library/Application Support`, and `com.google.Chrome.plist` and
   `com.microsoft.edgemac.plist` under `~/Library/Preferences`.
3. Use `/usr/bin/log show --info --debug` with the run's start and end times.
   In zsh, bare `log` can invoke a different command. Before starting, verify
   that UserNotificationCenter's latest AutomaticTermination record has
   `_kLSApplicationWouldBeTerminatedByTALKey=1`. If uncertain, stop.
   Check for new SecurityAgent activity, UserNotificationCenter
   `makeKeyWindow` or a change to 0, CoreServicesUIAgent requests for the test,
   ReportCrash and ReportCrashService events, GoogleUpdater launches, and
   sandboxd and kernel denials. Distinguish the existing hourly updater job
   from one started by the test.
4. **Count crash reports after every launch**, including internal restarts,
   then again after shutdown and a short delay for reports to reach disk.
   Monitor multi-launch tests independently. If per-launch checks cannot be
   made, skip them. Check cleanup even on failure or a zero exit status.
5. **Stop and report any anomaly. Do not retry.** Stop on a new dialog or crash,
   a keychain prompt, a test-triggered updater, successful personal-profile access,
   changed settings or directories, an unblocked external request, an affected
   unrelated process, leftovers or inconclusive checks. Record explicit denials
   by target and count. A blocked Crashpad metadata read with no successful
   access or change is expected. Never relax the policy. Ask the owner to
   dismiss an unexpected-quit dialog with **Ignore** or **OK**. Never click
   **Reopen** because it can start Chrome outside the sandbox. Do not interact
   with authorization dialogs.

## Choose a command from the repository root

The first command runs data tests only.

```sh
cargo +1.101.0 test --offline --locked --manifest-path tools/tests/browser/Cargo.toml
```

**Warning: the second command starts Chrome four times in succession.**
Use it only with explicit approval for all four launches and independent
monitoring. Serial execution does not pause between launches.

```sh
cargo +1.101.0 test --offline --locked --manifest-path tools/tests/browser/Cargo.toml -- --include-ignored --skip compare_legacy --test-threads=1
```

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
See `src/tests.rs` for `broadcast`, `events` and `push`. Do not clear the mock
request history while subscribers are active. This can panic the mock.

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

Estimated writing, incremental build and debugging time for a simple assertion
is 15–30 minutes in Rust and 10–20 in JavaScript. For offline or multi-page
tests, allow 45–90 and 30–60 minutes respectively. These are estimates,
excluding initial builds and queue time.
