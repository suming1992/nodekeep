# 用 Rust 做一次本机浏览器检查

**Browser launch policy.** Only the pinned Rust launcher in `src/launch.rs` may
start the isolated test Chrome. Until batch 6 is complete, do not run legacy
scripts, including `browser-fixture.mjs`, `chrome.mjs` or external wrappers.
Skip comparisons that cannot use the same launcher. Browser runs require
explicit clearance and a scheduled window.

此库独立于打包器。需要 Rust 1.101.0、锁定缓存和本机已审查的测试 Chrome。先确认没有独占测量或构建窗口。只用合成数据和测试密码。固定启动器只适用于这台 Mac，缺保护目录、浏览器或系统沙箱就停止。不要传入日常浏览器目录。

在仓库根目录运行。第一条只跑离线单测，第二条会启动浏览器和回环服务，须获准后再运行。第 6 批完成前禁止运行旧脚本。

```sh
cargo +1.101.0 test --offline --locked --manifest-path tools/tests/browser/Cargo.toml
cargo +1.101.0 test --offline --locked --manifest-path tools/tests/browser/Cargo.toml -- --include-ignored --skip compare_legacy --test-threads=1
```

在临时 Rust 项目用路径依赖指向此目录，或把下面代码暂存到本目录的 examples/check.rs。后者用同一清单执行 cargo run --offline --locked --example check，结束后移除临时例子。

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

- 真包先用 `Site::load` 读取普通目录快照，`site.file(&request.path, false)` 返回文件或 404。修改部署时切换快照。用 `release`、`assets` 和 `matches_assets` 核对版本与在线资源。离线用 `cache_snapshot` 对比 URL、状态、SHA-256，再用新页验证能启动。
- `page` 默认保留服务工作线程，按需用 `bypass_worker`。用 `viewport` 切换尺寸、触屏和 CPU 限速，`offline` 切换单页网络，`restart` 仅复用本次临时目录。用 `events` 按页看记录，检查 `dropped_events` 为零。拦截回调在读线程上运行，应快速返回 Allow、Block 或 Fulfill。不可在回调中等待浏览器。
- `mock::Mock::start(mock::State::default(), None)` 启用两条文档网段连接。用 `state.lock()` 修改状态并调用 `broadcast`、`events` 或 `push`，等待前释放锁。代码示例见 src/tests.rs。Drop 处理正常返回、错误和展开式 panic。强杀测试主进程后仍需核对本次 PID、端口和目录。
- 只允许回环 48100–48199。Chrome 的内层沙箱不能嵌套，启动器在 macOS sandbox-exec 的网络与文件限制下使用 --no-sandbox。只跑可信本地样本，严禁脱离外层保护运行。启动文件与两份清单锁的摘要由 policy 固定，更改须独立审查。
- 估算普通断言 JS 10–20 分钟，Rust 15–30 分钟。断网或多页 JS 30–60 分钟，Rust 45–90 分钟。含编写、增量编译和调试，不含首次构建与排队。尚未做各五例交叉计时。
