**NodeKeep v4.0.5** supports only the native sing-box 1.14+ gRPC-Web API. If you use Mihomo, the Clash API, or DAE, stay on [v3.32.5](https://github.com/suming1992/nodekeep/releases/tag/v3.32.5).

## Changes

The **Log retention limit** now takes effect when you press Enter, leave the field, or close the settings dialog. Typing no longer drops logs already in memory, and blank or out-of-range values are not saved. When the limit is 0, no logs are shown and the Logs page explains why. If an earlier version saved a blank value as 0, set the limit again in **Log settings**.

If saving settings on the Connections, Proxies or Overview page fails, the dashboard now shows **Settings could not be saved**.

On wide screens, tapping the **Hide connection**/**Show connection**, **Collapse all groups**/**Expand all groups** or **Hide log**/**Show log** button could do nothing because its tooltip covered the button. The tooltip no longer blocks these taps. We tested this with simulated touch only.

The compressed first download is about 28 KB smaller than in v4.0.4, mainly because the dashboard no longer includes a UI framework.

We have not tested v4.0.5 on a real iPhone, on real tablets (including wide-screen touch), on Windows or Android, in Safari or Firefox, as an installed app, or over a real LAN or HTTPS connection.

## Upgrading

After upgrading from any version, including v4.0.0, v4.0.1, v4.0.2, v4.0.3 and v4.0.4, you may need to refresh the dashboard once or twice. If the offline script cannot start, the dashboard may not open offline. It still opens from your server while you are online. Reconnect and refresh once.
