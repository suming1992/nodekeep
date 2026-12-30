# Upgrading and rolling back NodeKeep at the same URL

[简体中文](offline-switch.zh-CN.md)

## Server requirements

Use HTTPS for offline startup. Serve JavaScript, CSS and WebAssembly (application/wasm) with the correct content types.

Keep the current directory and a verified copy of the previous package. Preserve the HTML root's `data-release`, both identical scripts (`sw.js` and `nodekeep-beta-sw.js`) and the complete `assets` directory. Serve the entry page directly at the directory URL, such as `/panel/`. Allow browsers to revalidate the entry page and both scripts. Keep versioned assets at their original paths.

## Upgrade and rollback

Prepare and check the new directory separately, then switch the whole directory in one operation. Keep the protocol, host, port and path unchanged. If you must upgrade in stages, upload assets first, then both scripts and the entry page. Keep old assets while windows still use them. Always roll back by switching the entire directory to the previous package at once.

Return 404 for missing scripts. If you serve HTML instead, v4.0.0-beta.14 may cache it as code and fail to start later. Keep site data so the previous version retains its settings and passwords. Changes made in the new version do not sync back. Download the new globe's city database manually if needed. The previous database stays in place.

After either change, open the original URL online. **Wait a few seconds before each refresh. One or two refreshes usually suffice.** Disable proxy or CDN rewriting and script injection. Altered content fails verification and the browser keeps the previous version.

Between new versions, the browser checks all required assets before switching caches. During rollback it can show the old page as soon as the entry page and main script are available. If the entry check takes over two seconds or the network is down, the installed copy keeps running. Other windows do not reload automatically. If successive updates fill the cache, close old tabs and standalone app windows and reopen. Refresh in the installed app's settings checks for updates online and only reloads offline. It keeps the service worker registered.

## Known limitations

1. The first visit may still show the installed version. Wait for the download to finish and pause a few seconds between attempts. There is no guaranteed refresh count.
2. After upgrading from v3.32.5 and rolling back to beta.14, you may see beta.14 online and the newer version offline. Beta.14 does not take over the other script name.
3. Going offline after just one visit following rollback to beta.14 may still open the newer version. Refresh again online and confirm the old version has taken over first.
4. After rollback, an open window running the newer version may fail to load optional files such as the globe for the first time. Refresh that window.
5. If only the old entry page and main script are ready, parts of the page may be missing. Switch the complete directory at once.
6. Avoid passwords in URLs. The old page may send them in the referrer when requesting same-origin resources.
7. A service worker in a parent directory can intercept requests below it. Coordinate the parent deployment too. Leave other apps' registrations alone.
8. Plain HTTP on a LAN does not support this offline startup. Refresh after replacing the files.
