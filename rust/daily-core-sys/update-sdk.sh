#!/usr/bin/env bash
#
# Updates daily-core-sys to a Daily Core SDK release: regenerates the bindings
# from this checkout's include/daily_core.h, and sets the crate version, the
# SDK version and the archive checksums in build.rs.
#
# Usage: rust/daily-core-sys/update-sdk.sh VERSION    (e.g. 0.28.0)
#
# Run it after the release is published, from a checkout of that release's
# headers. It needs bindgen-cli (`cargo install bindgen-cli`) and the GitHub
# CLI (`gh`).

set -euo pipefail

if [ $# -ne 1 ]; then
    echo "Usage: $0 VERSION" >&2
    exit 1
fi

version="$1"
crate_dir="$(cd "$(dirname "$0")" && pwd)"
repo_dir="$(cd "$crate_dir/../.." && pwd)"

version_part() {
    sed -n "s/^#define DAILY_CORE_VERSION_$1 \([0-9]*\)$/\1/p" "$repo_dir/include/daily_core_version.h"
}
header_version="$(version_part MAJOR).$(version_part MINOR).$(version_part PATCH)"
if [ "$header_version" != "$version" ]; then
    echo "include/daily_core_version.h is $header_version, not $version" >&2
    exit 1
fi

# Bindings.
"$crate_dir/generate-bindings.sh"

# Checksums of the release archives.
checksums=$(gh release view "v$version" --repo daily-co/daily-core-sdk --json assets \
    -q '.assets[] | select(.name | endswith(".zip")) | (.name | capture("-(?<p>[a-z]+-[a-z0-9_]+)\\.zip$").p) + " " + (.digest | ltrimstr("sha256:"))' |
    sort)

if [ "$(echo "$checksums" | wc -l)" -ne 5 ]; then
    echo "expected 5 platform archives in the v$version release, got:" >&2
    echo "$checksums" >&2
    exit 1
fi

entries=""
while read -r platform sum; do
    entries+="    (\n        \"$platform\",\n        \"$sum\",\n    ),\n"
done <<< "$checksums"

python3 - "$crate_dir/build.rs" "$version" "$entries" <<'PY'
import re, sys
path, version, entries = sys.argv[1], sys.argv[2], sys.argv[3].replace("\\n", "\n")
src = open(path).read()
src = re.sub(r'const SDK_VERSION: &str = "[^"]*";', f'const SDK_VERSION: &str = "{version}";', src)
src = re.sub(r'(const SDK_CHECKSUMS: &\[\(&str, &str\)\] = &\[\n).*?(\];)', lambda m: m.group(1) + entries + m.group(2), src, flags=re.S)
open(path, "w").write(src)
PY

sed -i.bak "0,/^version = \".*\"/s//version = \"$version\"/" "$crate_dir/Cargo.toml"
rm "$crate_dir/Cargo.toml.bak"

echo "daily-core-sys updated to $version. Also update the daily-core-sys version in daily-rs/Cargo.toml."
