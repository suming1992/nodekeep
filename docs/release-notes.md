**NodeKeep v4.0.6** supports only the native sing-box 1.14+ gRPC-Web API. If you use Mihomo, the Clash API, or DAE, stay on [v3.32.5](https://github.com/suming1992/nodekeep/releases/tag/v3.32.5).

## Changes

Clicking or tapping a question mark inside a label now only shows the explanation. It no longer activates the labeled control: focus does not move to the control, the switch next to **Auto-import from URL** is not toggled, and the explanation stays open. This applies to **Secondary path (optional)** in the backend form, to **IP info API**, **GeoIP country database URL**, **GeoIP ASN database URL** and **Disable pull to refresh** in Settings, and to **Auto-import from URL** in **Dashboard settings**.

If you clicked or tapped the question mark next to **Auto-import from URL** in v4.0.5 or earlier, the switch may have been turned on. We confirmed on v4.0.5 that clicking the question mark turns the switch on and saves it. Upgrading does not turn it off. Open **Dashboard settings** and turn it off if you do not need it. We did not test what the switch does while it is on.

We tested this with simulated touch and mouse only.

In **Log settings**, clicking the question mark with a mouse closes its explanation. This was already the case before this version.

If you upgrade directly from v3.32.5, search history, group expand states and group filters are not carried over. Importing an export from v4.0.0 to v4.0.2 changes the default column order to upload-first; the same happens if you arrange the columns back to the old default and then export and import. Both match v4.0.5.

We have not tested v4.0.6 on a real iPhone, on real tablets (including wide-screen touch), on Windows or Android, in Safari or Firefox, as an installed app, or over a real LAN or HTTPS connection.

## Upgrading

After upgrading from any version, including v4.0.0, v4.0.1, v4.0.2, v4.0.3, v4.0.4 and v4.0.5, you may need to refresh the dashboard once or twice. If the offline script cannot start, the dashboard may not open offline. It still opens from your server while you are online. Reconnect and refresh once.
