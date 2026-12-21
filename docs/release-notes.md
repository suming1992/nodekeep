- The existing Vue log view now runs on a unified headless Rust log core (single shared WASM instance for card/table filtering, category counts, full export, and card rendering), keeping beta.8 data and export behavior with safe TypeScript fallback.

This pre-release is for testing only. Keep it separate from your stable installation.

NodeKeep is based on zashboard by Zephyruso (MIT License).
