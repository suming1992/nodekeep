mod rules;
#[cfg(target_arch="wasm32")]
#[allow(dead_code)]
#[path="../src/idb.rs"]
mod idb;
#[cfg(target_arch="wasm32")]
mod worker;
#[cfg(target_arch="wasm32")]
mod heap;
