**NodeKeep v4.0.6** supports only the native sing-box 1.14+ gRPC-Web API. If you use Mihomo, the Clash API, or DAE, stay on [v3.32.5](https://github.com/suming1992/nodekeep/releases/tag/v3.32.5).

## Changes

Clicking or tapping the question mark next to **Auto-import from URL** in **Dashboard settings** no longer flips the switch. The question mark next to **Secondary path (optional)** in the backend form no longer moves focus to the field. In both places the explanation now stays open. We tested this with simulated touch and mouse only.

If you clicked or tapped the question mark next to **Auto-import from URL** in v4.0.0 to v4.0.5, the switch may have been turned on. Upgrading does not turn it off. While it is on, the dashboard tries to load a settings file from the URL shown above the switch each time it opens. If you do not need it, turn it off in **Dashboard settings**.

We have not tested v4.0.6 on a real iPhone, on real tablets (including wide-screen touch), on Windows or Android, in Safari or Firefox, as an installed app, or over a real LAN or HTTPS connection.

## Upgrading

After upgrading from any version, including v4.0.0, v4.0.1, v4.0.2, v4.0.3, v4.0.4 and v4.0.5, you may need to refresh the dashboard once or twice. If the offline script cannot start, the dashboard may not open offline. It still opens from your server while you are online. Reconnect and refresh once.
