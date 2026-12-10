#!/usr/bin/env bash
#
# Ensure that the version is consistent across backend, frontend and
# changelog. If a git tag is passed as argument (e.g. `v1.5.0`), ensure that
# it matches the version as well.
#
# Prints the version on success.
#
# Usage: scripts/check-version.sh [<tag>]
set -euo pipefail

cd "$(dirname "$0")/.."

# Version in the [package] section of Cargo.toml
version=$(awk '
    /^\[/ { in_package = ($0 == "[package]") }
    in_package && /^version *=/ { gsub(/.*= *"|".*/, ""); print; exit }
' Cargo.toml)

if [[ ! "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
    echo "Error: Invalid version in Cargo.toml: '$version'" >&2
    exit 1
fi

errors=0
check() {
    local source="$1" actual="$2"
    if [[ "$actual" != "$version" ]]; then
        echo "Error: Version in $source is '$actual', expected '$version' (from Cargo.toml)" >&2
        errors=1
    fi
}

check "Cargo.lock" "$(awk '
    $0 == "name = \"flugbuech-api\"" { getline; gsub(/.*= *"|".*/, ""); print; exit }
' Cargo.lock)"
check "frontend/package.json" "$(jq -r .version frontend/package.json)"
check "frontend/package-lock.json" "$(jq -r .version frontend/package-lock.json)"
check "frontend/package-lock.json (root package)" \
    "$(jq -r '.packages[""].version' frontend/package-lock.json)"

if ! grep -qE "^## \[${version//./\\.}\]" CHANGELOG.md; then
    echo "Error: CHANGELOG.md has no section for version $version" >&2
    errors=1
fi

if [[ $# -gt 0 && "$1" != "v$version" ]]; then
    echo "Error: Tag '$1' does not match version 'v$version'" >&2
    errors=1
fi

if [[ $errors -ne 0 ]]; then
    exit 1
fi

echo "$version"
