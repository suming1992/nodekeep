**NodeKeep v4.0.1** supports only the native sing-box 1.14+ gRPC-Web API. If you use Mihomo, the Clash API, or DAE, stay on [v3.32.5](https://github.com/suming1992/nodekeep/releases/tag/v3.32.5).

## Fixes

- With search, quick exclusions, or a source IP filter active, a batch disconnect now closes only the connections shown in the list when you press the button. In v4.0.0 and earlier, it could also close new connections that should have been excluded.
- Reconnecting no longer clears a paused log list.
- A successful disconnect no longer clears an earlier failure message. If a disconnect fails after you switch pages, you still see the error.
- GeoIP database download errors no longer cover the connections table header.

## Upgrading from v4.0.0

Replace the entire `dist/` directory in one step. Open the dashboard online, wait a few seconds, then refresh once or twice. If sing-box manages the dashboard and follows the latest release, it will install this version automatically at the next update check.

The fixes were tested locally on an Apple Silicon Mac in Microsoft Edge, using official sing-box 1.14.12 and simulated backends. The broader checks done for v4.0.0 were not fully repeated. Not yet tested on a real iPhone, Windows, Android, Firefox, mobile landscape, phone home-screen installation, or remote proxy nodes.
