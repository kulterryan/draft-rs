#!/bin/bash
# Release-builds Draft into an ad-hoc signed app bundle.
#
#   scripts/bundle.sh
#
# Optional build metadata, compiled into the app:
#   DRAFT_ENABLE_UPDATES  1 or true to check for updates; 0 or false not to
#   DRAFT_UPDATE_REPO     GitHub owner/repository to check
#   DRAFT_BUILD_SHA       commit being built
# The build runs on a copy of the sources in a temporary directory, so the working tree is
# never modified and several runs can go at once. For testing the script itself:
#   DRAFT_ENTRY (draft.main), DRAFT_BUNDLE_ID (from assets/Info.plist),
#   DRAFT_APP (target/blood/Draft.app; a relative path is relative to the caller's directory)
set -euo pipefail

caller=$PWD
cd "$(dirname "${BASH_SOURCE[0]}")/.."
root=$PWD

die() { echo "bundle.sh: $*" >&2; exit 1; }

entry=${DRAFT_ENTRY:-draft.main}
app=${DRAFT_APP:-target/blood/Draft.app}
if [[ $app != /* ]]; then
    if [[ -n ${DRAFT_APP:-} ]]; then app=$caller/$app; else app=$root/$app; fi
fi
[[ $app == *.app ]] || die "DRAFT_APP must end in .app"
[[ $(uname -s) == Darwin ]] || die "macOS is required"

blood=$(command -v blood || true)
[[ -n $blood ]] || blood="$HOME/.blood/bin/blood"
[[ -x $blood ]] || die "the blood compiler was not found"

# These values become Blood source, so only plain characters may pass.
enable=
case ${DRAFT_ENABLE_UPDATES:-} in
    '') ;;
    1 | true) enable=true ;;
    0 | false) enable=false ;;
    *) die "DRAFT_ENABLE_UPDATES must be 1, true, 0 or false" ;;
esac
repo=${DRAFT_UPDATE_REPO:-}
if [[ -n $repo ]]; then
    [[ $repo =~ ^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+$ ]] || die "DRAFT_UPDATE_REPO must look like owner/repository"
fi
sha=${DRAFT_BUILD_SHA:-}
if [[ -n $sha ]]; then
    [[ $sha =~ ^[0-9a-fA-F]{7,64}$ ]] || die "DRAFT_BUILD_SHA must be a hexadecimal commit id"
fi

work=$(mktemp -d "${TMPDIR:-/tmp}/draft-bundle.XXXXXX")
new=$app.new.$$
old=$app.old.$$
cleanup() {
    rm -rf "$work" "$new"
    if [[ -d $old && ! -e $app ]]; then mv "$old" "$app"; fi
    rm -rf "$old"
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM HUP

# The sources are copied so that the build constants can change without touching the tree.
src=$work/src
build_info=$src/packages/store/build_info.blood
mkdir "$src"
cp -R app packages assets workspace.blood "$src/"
[[ ! -f package.lock ]] || cp package.lock "$src/"

# set_const NAME TYPE VALUE
set_const() {
    local pattern="^pub const $1: $2 = .*\$"
    [[ $(grep -cE "$pattern" "$build_info") == 1 ]] || die "packages/store/build_info.blood has no single '$1: $2' constant"
    sed -E "s|$pattern|pub const $1: $2 = $3|" "$build_info" > "$work/next"
    mv "$work/next" "$build_info"
}

[[ -z $enable ]] || set_const UPDATES_ENABLED bool "$enable"
[[ -z $repo ]] || set_const UPDATE_REPO str "\"$repo\""
[[ -z $sha ]] || set_const BUILD_SHA str "\"$sha\""

plist="$work/Draft.app/Contents/Info.plist"
mkdir -p "$work/Draft.app/Contents/MacOS" "$work/Draft.app/Contents/Resources"
cp assets/Info.plist "$plist"
{
    echo '<?xml version="1.0" encoding="UTF-8"?><plist version="1.0"><dict>'
    cat assets/document-types.plist
    echo '</dict></plist>'
} > "$work/document-types.plist"
/usr/libexec/PlistBuddy -c "Merge $work/document-types.plist" "$plist" > /dev/null
if [[ -n ${DRAFT_BUNDLE_ID:-} ]]; then
    plutil -replace CFBundleIdentifier -string "$DRAFT_BUNDLE_ID" "$plist"
fi
plutil -lint -s "$plist"

version=$(plutil -extract CFBundleShortVersionString raw "$plist")
grep -qF "pub const VERSION: str = \"$version\"" "$build_info" \
    || die "assets/Info.plist says version $version but packages/store/build_info.blood does not"

# The package cache of the real tree is reused, so the build needs no network once it is filled.
(cd "$src" && "$blood" --db "$root/.blood" --store-branch "bundle-$$" build "$entry" --release -o "$work/Draft.app/Contents/MacOS/Draft")
cp assets/logo.icns "$work/Draft.app/Contents/Resources/logo.icns"
codesign --force --sign - "$work/Draft.app"
codesign --verify --strict "$work/Draft.app"

# Finish the copy beside the target, on its volume, then swap it in.
mkdir -p "$(dirname "$app")"
ditto "$work/Draft.app" "$new"
codesign --verify --strict "$new"
if [[ -e $app ]]; then mv "$app" "$old"; fi
mv "$new" "$app"
echo "Built $app"
