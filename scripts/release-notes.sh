#!/bin/bash
# Prints the CHANGELOG.md release notes for VERSION (with or without a leading v).
#
#   scripts/release-notes.sh 0.2.0 > release-notes.md
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."

die() { echo "release-notes.sh: $*" >&2; exit 1; }

version=${1:-}
[[ -n $version ]] || die "usage: release-notes.sh VERSION"
version=${version#v}
[[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$ ]] || die "'$version' is not a semantic version"

notes=$(awk -v want="$version" '
    function heading_version(s) {
        sub(/^##[ \t]+/, "", s)
        sub(/[ \t]+-.*$/, "", s)
        gsub(/^\[/, "", s)
        gsub(/\].*$/, "", s)
        return s
    }
    /^##[ \t]+/ {
        if (found) exit
        if (heading_version($0) == want) { found = 1; next }
    }
    found { lines[++n] = $0 }
    END {
        if (!found) exit 1
        start = 1
        while (start <= n && lines[start] ~ /^[ \t]*$/) start++
        end = n
        while (end >= start && lines[end] ~ /^[ \t]*$/) end--
        if (end < start) exit 1
        for (i = start; i <= end; i++) print lines[i]
    }
' CHANGELOG.md) || die "CHANGELOG.md has no release notes for $version"

printf '%s\n' "$notes"
