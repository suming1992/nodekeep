#!/bin/sh
# Internal verification only. Never tag, upload or publish.
set -eu
root=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
config="$root/scripts/dashboard-config.mjs"
repository=$(node "$config" repository)
version=$(node "$config" version)
case "$#" in
    1) set -- "$version" "$1" ;;
    2) test "$1" = "$version" || { echo "Version must match app-rust/b/version" >&2; exit 2; } ;;
    *) echo 'usage: sh scripts/package-dashboard.sh [VERSION] NEW_OUTPUT_DIRECTORY' >&2; exit 2 ;;
esac
: "${NODEKEEP_FONT_ARCHIVE:?Set the local beta.14 dist.zip path}"
case "$NODEKEEP_FONT_ARCHIVE" in
    /*) ;;
    *) NODEKEEP_FONT_ARCHIVE="$PWD/$NODEKEEP_FONT_ARCHIVE" ;;
esac
export NODEKEEP_FONT_ARCHIVE
changes=$(git -C "$root" status --porcelain=v1 --untracked-files=all --ignore-submodules=none)
if [ -n "$changes" ]; then
    echo 'Dashboard packaging requires a clean checkout, including untracked files.' >&2
    exit 1
fi
# Everything under web/ is shipped, so ignored files there count too.
extra=$(git -C "$root" ls-files --others -- app-rust/b/web app-rust/b/licenses)
if [ -n "$extra" ]; then
    printf 'Remove files that Git ignores but the package would include:\n%s\n' "$extra" >&2
    exit 1
fi
head=$(git -C "$root" rev-parse HEAD)
short=$(git -C "$root" rev-parse --short=7 HEAD)
ref=$(git -C "$root" symbolic-ref -q HEAD || printf '%s' "${GITHUB_REF:-HEAD}")
mkdir "$2"
cd "$2"
sh "$root/app-rust/b/build.sh" "$PWD/dist"
cmp "$root/LICENSE" dist/LICENSE
node "$config" notices > expected-notices.md
cmp expected-notices.md dist/THIRD_PARTY_NOTICES.md
for name in MiSans-License.pdf sing-box-LICENSE.txt; do
    cmp "$root/app-rust/b/licenses/$name" "dist/licenses/$name"
done
sha() { node -e 'process.stdout.write(require("crypto").createHash("sha256").update(require("fs").readFileSync(process.argv[1])).digest("hex"))' "$1"; }
python3 -B "$root/scripts/dashboard-zip.py"
digest=$(sha nodekeep-dist.zip)
printf '%s  nodekeep-dist.zip\n' "$digest" > nodekeep-dist.zip.sha256
manifest=$(cargo +1.101.0 run --offline --locked --manifest-path "$root/tools/Cargo.toml" --bin nk-archive-verify -- verify-dashboard --zip nodekeep-dist.zip \
    --sha256-file nodekeep-dist.zip.sha256 --expected-dir dist --license "$root/LICENSE" \
    --notices expected-notices.md --print-manifest-sha)
rm expected-notices.md
cat >dist-build-info.txt <<INFO
package_name=nodekeep
checkout_head=$head
short_sha=$short
event_sha=$head
pr_head=
ref=$ref
event_name=local
repository=$repository
version=$version
dist_file_count=$(find dist -type f | wc -l | tr -d ' ')
license_sha256=$(sha dist/LICENSE)
third_party_notices_sha256=$(sha dist/THIRD_PARTY_NOTICES.md)
dist_manifest_sha256=$manifest
dist_zip_name=nodekeep-dist.zip
dist_zip_sha256=$digest
distributable=false
distribution_channel=stable
distribution_note=Internal verification only
INFO
