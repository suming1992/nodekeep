**NodeKeep v4.0.4** supports only the native sing-box 1.14+ gRPC-Web API. If you use Mihomo, the Clash API, or DAE, stay on [v3.32.5](https://github.com/suming1992/nodekeep/releases/tag/v3.32.5).

## Changes

The offline script now runs its caching logic in Rust. You use the dashboard the same way as before. This change affects HTTPS, localhost and installed apps. Plain HTTP on a LAN does not enable offline caching and is unaffected.

The browser downloads the script in the background. With gzip, it grew from about 6 KB in v4.0.3 to about 39 KB in v4.0.4. The browser checks for a new script when you open the dashboard. If your server does not support cache validation, it may download the script again each time.

We have not tested v4.0.4 on a real iPhone, on Windows or Android, in Safari or Firefox, as an installed app, or over a real LAN or HTTPS connection.

## Upgrading

After upgrading from any version, including v4.0.0, v4.0.1, v4.0.2 and v4.0.3, you may need to refresh the dashboard once or twice. If the offline script cannot start, the dashboard may not open offline. It still opens from your server while you are online. Reconnect and refresh once.
