#!/bin/sh
# Internal verification only. Never tag, upload or publish.
set -eu
if [ "$#" -ne 2 ] || [ "$1" != 0.0.0-local ]; then
    echo 'usage: sh scripts/package-dashboard.sh 0.0.0-local NEW_OUTPUT_DIRECTORY' >&2
    exit 2
fi
export NODEKEEP_VERSION="$1"
: "${NODEKEEP_FONT_ARCHIVE:?Set the local beta.14 dist.zip path}"
root=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
case "$NODEKEEP_FONT_ARCHIVE" in
    /*) ;;
    *) NODEKEEP_FONT_ARCHIVE="$PWD/$NODEKEEP_FONT_ARCHIVE" ;;
esac
export NODEKEEP_FONT_ARCHIVE
head=$(git -C "$root" rev-parse HEAD)
short=$(git -C "$root" rev-parse --short=7 HEAD)
ref=$(git -C "$root" symbolic-ref -q HEAD || printf '%s' "${GITHUB_REF:-HEAD}")
mkdir "$2"
cd "$2"
sh "$root/app-rust/b/build.sh" "$PWD/dist"
cmp "$root/LICENSE" dist/LICENSE
cmp "$root/app-rust/b/web/THIRD_PARTY_NOTICES.md" dist/THIRD_PARTY_NOTICES.md
for name in MiSans-License.pdf sing-box-LICENSE.txt; do
    cmp "$root/app-rust/b/licenses/$name" "dist/licenses/$name"
done
sha() { node -e 'process.stdout.write(require("crypto").createHash("sha256").update(require("fs").readFileSync(process.argv[1])).digest("hex"))' "$1"; }
zip -Xqr dist.zip dist
digest=$(sha dist.zip)
printf '%s  dist.zip\n' "$digest" > dist.zip.sha256
manifest=$(node "$root/scripts/nk-archive-verify.mjs" verify-dist --zip dist.zip \
    --sha256-file dist.zip.sha256 --expected-dir dist --license "$root/LICENSE" \
    --notices "$root/app-rust/b/web/THIRD_PARTY_NOTICES.md" --print-manifest-sha)
cat >dist-build-info.txt <<INFO
package_name=nodekeep
checkout_head=$head
short_sha=$short
event_sha=$head
pr_head=
ref=$ref
event_name=${GITHUB_EVENT_NAME:-local}
version=$NODEKEEP_VERSION
dist_file_count=$(find dist -type f | wc -l | tr -d ' ')
license_sha256=$(sha dist/LICENSE)
third_party_notices_sha256=$(sha dist/THIRD_PARTY_NOTICES.md)
dist_manifest_sha256=$manifest
dist_zip_sha256=$digest
distributable=false
distribution_channel=local
distribution_note=Internal verification only
INFO
