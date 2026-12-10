#!/usr/bin/env bash
#
# Print the body of the CHANGELOG.md section for the specified version
# (without the heading). Used as description for the GitHub release.
#
# Usage: scripts/changelog-section.sh <version>
set -euo pipefail

if [[ $# -ne 1 ]]; then
    echo "Usage: $0 <version>" >&2
    exit 1
fi

cd "$(dirname "$0")/.."

# Print all lines after the "## [<version>]" heading, up to the next
# second-level heading. Leading and trailing blank lines are stripped.
section=$(awk -v version="$1" '
    /^## / {
        if (found) exit
        found = index($0, "## [" version "]") == 1
        next
    }
    found && (started || NF) { started = 1; print }
' CHANGELOG.md)

if [[ -z "$section" ]]; then
    echo "Error: No changelog entries found for version $1" >&2
    exit 1
fi

printf '%s\n' "$section"
