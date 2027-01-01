#[cfg(any(test, target_arch = "wasm32"))]
mod terminal;
#[cfg(any(test, target_arch = "wasm32"))]
mod legacy;
#[cfg(any(test, target_arch = "wasm32"))]
mod network;
#[cfg(any(test, target_arch = "wasm32"))]
mod redaction;

#[cfg(target_arch = "wasm32")]
mod browser;
#[cfg(target_arch="wasm32")]
mod checks;
#[cfg(any(test, target_arch = "wasm32"))]
mod envelope;

#[cfg(target_arch = "wasm32")]
mod logs;
#[cfg(any(test, target_arch = "wasm32"))]
mod sorting;
#[cfg(any(test, target_arch = "wasm32"))]
mod log_limit;
#[cfg(any(test, target_arch = "wasm32"))]
mod notice_rule;
#[cfg(any(test, target_arch = "wasm32"))]
mod tip_rule;
#[cfg(any(test, target_arch = "wasm32"))]
mod overview_rule;
#[cfg(any(test, target_arch = "wasm32"))]
mod save_notice;
#[cfg(any(test, target_arch = "wasm32"))]
mod log_settings;
#[cfg(target_arch = "wasm32")]
mod log_page;
#[cfg(target_arch = "wasm32")]
mod controls;
#[cfg(any(test, target_arch = "wasm32"))]
#[cfg_attr(test, allow(dead_code))]
mod icons;
#[cfg(any(test, target_arch = "wasm32"))]
mod markup;
#[cfg(target_arch = "wasm32")]
mod session;
#[cfg(target_arch = "wasm32")]
mod settings;
#[cfg(target_arch = "wasm32")]
mod transport;
#[cfg(target_arch = "wasm32")]
mod view;
#[cfg(any(test, target_arch = "wasm32"))]
mod wire;
#[cfg(test)]
mod wire_tests;
#[cfg(any(test, target_arch = "wasm32"))]
mod metrics;
#[cfg(any(test, target_arch = "wasm32"))]
mod history;
#[cfg(any(test, target_arch="wasm32"))]
mod suffix;
#[cfg(any(test, target_arch = "wasm32"))]
mod connections;
#[cfg(target_arch = "wasm32")]
mod connection_fields;
#[cfg(any(test, target_arch = "wasm32"))]
mod traffic_order;
#[cfg(target_arch = "wasm32")]
mod connection_page;
#[cfg(target_arch = "wasm32")]
mod connection_detail;
#[cfg(any(test, target_arch = "wasm32"))]
mod proxies;
#[cfg(target_arch="wasm32")]
mod proxy_page;
#[cfg(target_arch="wasm32")]
mod color_icon;
#[cfg(target_arch="wasm32")]
mod ui;
#[cfg(test)]
mod settings_fixtures;
#[cfg(any(test,target_arch="wasm32"))]
mod migration_core;
#[cfg(any(test,target_arch="wasm32"))]
mod transfer_core;
#[cfg(target_arch="wasm32")]
mod migration;
#[cfg(target_arch="wasm32")]
mod transfer;

#[cfg(target_arch="wasm32")]
mod geo;
#[cfg(any(test,target_arch="wasm32"))]
mod display_math;
#[cfg(target_arch="wasm32")]
mod charts;

#[cfg(any(test, target_arch="wasm32"))]
mod earth_status;

#[cfg(target_arch="wasm32")]
mod idb;
#[cfg(target_arch="wasm32")]
mod offline;
#[cfg(target_arch="wasm32")]
mod pictures;
#[cfg(target_arch="wasm32")]
mod geo_store;
#[cfg(any(test,target_arch="wasm32"))]
mod geo_rules;
#[cfg(target_arch="wasm32")]
mod assets;
