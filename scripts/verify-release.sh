#!/bin/bash
# Verifies that a release tag matches the packaged version and has changelog notes.
#
#   scripts/verify-release.sh v0.2.0
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."

die() { echo "verify-release.sh: $*" >&2; exit 1; }

tag=${1:-}
[[ -n $tag ]] || die "usage: verify-release.sh vX.Y.Z"
version=${tag#v}
[[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$ ]] \
    || die "tag '$tag' is not vMAJOR.MINOR.PATCH or a prerelease such as v1.2.3-rc.1"

short=$(plutil -extract CFBundleShortVersionString raw assets/Info.plist)
[[ $short == "$version" ]] || die "assets/Info.plist has version $short, but the tag is $tag"
bundle=$(plutil -extract CFBundleVersion raw assets/Info.plist)
[[ $bundle == "$version" ]] || die "assets/Info.plist has build version $bundle, but the tag is $tag"
grep -qF "pub const VERSION: str = \"$version\"" packages/store/build_info.blood \
    || die "packages/store/build_info.blood VERSION does not match $version"
scripts/release-notes.sh "$version" >/dev/null || die "CHANGELOG.md has no release notes for $version"
echo "Release $tag matches Draft $version"
