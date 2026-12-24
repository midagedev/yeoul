#!/bin/bash
# programs.sh FOLDER: the examples of Bubble Tea, of the version that go.mod has, as programs. For YEOUL_PROGRAMS and the film.
set -euo pipefail
out=$(mkdir -p "$1" && cd "$1" && pwd)
cd "$(dirname "$0")"
version=$(go list -m -f '{{.Version}}' charm.land/bubbletea/v2)
work=$(mktemp -d)
trap 'chmod -R u+w "$work" && rm -r "$work"' EXIT
git clone -q --depth 1 -b "$version" https://github.com/charmbracelet/bubbletea "$work/tea"
cd "$work/tea/examples" && go build -o "$out/" ./...
