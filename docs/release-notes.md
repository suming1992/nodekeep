**NodeKeep v4.0.3** supports only the native sing-box 1.14+ gRPC-Web API. If you use Mihomo, the Clash API, or DAE, stay on [v3.32.5](https://github.com/suming1992/nodekeep/releases/tag/v3.32.5).

## Changes

- Upload now comes before download in the sidebar, connection table and cards, connection details, sort menu, optional columns, connection statistics and policy groups. Default layouts update automatically. Custom layouts keep their order.
- Recently closed connections stay in history when you refresh, close the tab or quit the browser normally. A crash or power loss can interrupt saving.
- The globe, storage, downloads and some startup code now run in Rust. You use them the same way as before.
- The compressed first download is about 44 KB larger than in v4.0.2. The dashboard may take a little longer to open on slow connections.

We have not tested v4.0.3 on a real iPhone, on Windows or Android, in Safari or Firefox, as an installed app, or over a real LAN or HTTPS connection.

## Upgrading

After upgrading from any version, including v4.0.0, v4.0.1 and v4.0.2, you may need to refresh the dashboard once or twice.
