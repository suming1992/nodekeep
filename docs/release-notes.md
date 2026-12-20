# NodeKeep 4.0.0-beta.3

NodeKeep is the MIT-licensed continuation of this fork of zashboard by Zephyruso. **4.0.0-beta.3 is a GitHub Pre-release for trial use (`prerelease=true`, `make_latest=false`).** The stable, Latest release remains **NodeKeep v3.32.5**; `releases/latest` continues to point to `v3.32.5`.

## What's fixed

- Clear logs no longer lets old logs reappear.
- Pause logs stops live updates from continuing to refresh.

## Download and verification

1. Download `dist.zip`, `dist.zip.sha256`, and `dist-build-info.txt` from the `v4.0.0-beta.3` GitHub Pre-release.
2. Verify `dist.zip` against `dist.zip.sha256` and check `dist-build-info.txt` (`version=4.0.0-beta.3`, source commit, `distribution_channel=prerelease`).
3. Extract `dist.zip` and serve `dist/` over HTTP on an isolated path or origin. Do not overwrite the stable `v3.32.5` deployment or open via `file://`.

## Rollback

- Previous Pre-release rollback point: `ceffd2d76b1a9134f981eee12a80dc2ec0b1a482` (`v4.0.0-beta.2`).
- Stable Latest release remains **v3.32.5**.
- To roll back, stop serving the Beta path or replace it with your verified previous package without clearing shared-origin stable site data.
