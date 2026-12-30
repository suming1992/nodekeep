//! Synchronous, isolated fixtures for local dashboard tests.
mod cdp;
pub use cdp::*;
mod launch;
mod server;
mod websocket;
pub use server::*;
pub mod mock;
#[path = "../../../../app-rust/b/src/wire.rs"]
pub mod wire;
use std::{
    io::{self, Error, ErrorKind},
    time::{Duration, Instant},
    thread,
};
pub use serde_json::{Value, json};
pub use prost::Message;
pub type Result<T> = io::Result<T>;
fn bad(s: &str) -> Error {
    Error::new(ErrorKind::InvalidData, s)
}
pub fn wait_for(
    timeout: Duration,
    interval: Duration,
    mut probe: impl FnMut() -> Result<bool>,
) -> Result<Duration> {
    let start = Instant::now();
    while start.elapsed() < timeout {
        if probe()? {
            return Ok(start.elapsed());
        }
        thread::sleep(interval.min(timeout.saturating_sub(start.elapsed())));
    }
    Err(Error::new(ErrorKind::TimedOut, format!("wait elapsed {:?}, limit {timeout:?}", start.elapsed())))
}
pub fn check_window() -> Result<()> {
    let base = std::path::Path::new("/Users/apple/nodekeep-verify/86");
    if !base.symlink_metadata()?.is_dir() {
        return Err(bad("missing measurement guard directory"));
    }
    for name in ["MEASURING.lock", "BUILD-WINDOW"] {
        match base.join(name).symlink_metadata() {
            Err(e) if e.kind() == ErrorKind::NotFound => {}
            _ => return Err(Error::other("measurement or build window reserved")),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod scenarios;
