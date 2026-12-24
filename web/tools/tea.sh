#!/bin/bash
# tea.sh [CLONE]: examples of Bubble Tea, not changed, as WebAssembly in web/out/tea, for the site. CLONE has them already.
# The version is that of go/charm. With Go's own wasm_exec.js, and the licences of both.
set -euo pipefail
cd "$(dirname "$0")/../.."
out=$PWD/web/out/tea
mkdir -p "$out"
version=$(cd go/charm && go list -m -f '{{.Version}}' charm.land/bubbletea/v2)
if [ $# -gt 0 ]; then tea=$(cd "$1" && pwd); else
    work=$(mktemp -d)
    trap 'rm -rf "$work"' EXIT
    tea=$work/tea
    git clone -q --depth 1 -b "$version" https://github.com/charmbracelet/bubbletea "$tea"
fi
goroot=$(go env GOROOT)
cp "$goroot/lib/wasm/wasm_exec.js" "$out/"
# Homebrew has it one folder up.
licence=$goroot/LICENSE
[ -f "$licence" ] || licence=$goroot/../LICENSE
{ echo "Bubble Tea $version, https://github.com/charmbracelet/bubbletea"; cat "$tea/LICENSE"; echo; echo "Go, https://go.dev"; cat "$licence"; } > "$out/LICENSES.txt"
cd "$tea/examples"
# A library for the clipboard that two of them use has no part for browsers. This is one, that has nothing in it.
extra=$(mktemp -d)
go mod download github.com/atotto/clipboard
cp -R "$(go list -m -f '{{.Dir}}' github.com/atotto/clipboard)" "$extra/clipboard"
chmod -R u+w "$extra"
printf 'package clipboard\nimport "errors"\nfunc readAll() (string, error) { return "", errors.ErrUnsupported }\nfunc writeAll(string) error { return errors.ErrUnsupported }\n' > "$extra/clipboard/clipboard_js.go"
cp go.sum "$extra/go.sum"
sed "s#=> \.\./#=> $tea/#; s#=> \.\.\$#=> $tea#" go.mod > "$extra/go.mod"
go mod edit -replace "github.com/atotto/clipboard=$extra/clipboard" "$extra/go.mod"
names=(clickable chat list-fancy doom-fire splash)
printf '%s\n' "${names[@]}" | GOOS=js GOARCH=wasm xargs -P 3 -I{} go build -modfile="$extra/go.mod" -trimpath -ldflags='-s -w' -o "$out/{}.wasm" ./{}
rm -r "$extra"
ls -l "$out"
