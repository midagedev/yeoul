#!/bin/bash
# go/tools/release.sh VERSION LIBS [REPOSITORY]: tags the Go modules, such as go/v0.1.0. A tag's commit has the libraries, which main
# doesn't, so it is on no branch. LIBS is a folder with the libyeoul_*.a of a run of go.yml for HEAD (`gh run download RUN -D LIBS`).
# It pushes nothing but tags, to REPOSITORY, by default origin. First give it an empty repository, to try all this.
set -euo pipefail
version=v${1#v} libs=$(cd "$2" && pwd) to=${3:-origin}
cd "$(dirname "$0")/../.."
[ -z "$(git status --porcelain)" ] || { echo 'commit first'; exit 1; }
common=$(cd "$(git rev-parse --git-common-dir)" && pwd)
folder=$(mktemp -d) work=$folder/yeoul
git worktree add -q --detach "$work" HEAD
end() {
    cd "$folder"
    export GIT_DIR=$common
    git worktree remove --force "$work"
    [ "$to" = origin ] || git tag -d "go/$version" "go/fyne/$version" "go/gio/$version" "go/charm/$version" > /dev/null
    rm -rf "${folder:?}"
}
trap end EXIT
for name in darwin_amd64 darwin_arm64 linux_amd64 linux_arm64 windows_amd64; do
    found=$(find "$libs" -name "libyeoul_$name.a")
    [ "$(echo "$found" | wc -l)" -eq 1 ] && [ -s "$found" ] || { echo "no libyeoul_$name.a"; exit 1; }
    cp "$found" "$work/go/lib/"
done
module=github.com/midagedev/yeoul/go
cd "$work"
git add -f go/lib/*.a
git commit -qm "Go $version, with the libraries"
git tag "go/$version"
git push -q "$to" "go/$version"
# The others need the first one's checksum, and so its tag.
# A cache of its own: a try would leave its version in the user's, and the next one would take the checksum from there.
proxy="file://$(go env GOMODCACHE)/cache/download,$(go env GOPROXY)"
export GOPRIVATE=$module GOFLAGS='-mod=mod -modcacherw' GOWORK=off GOMODCACHE=$folder/cache GOPROXY=$proxy
[ "$to" = origin ] || export GIT_CONFIG_COUNT=1 GIT_CONFIG_KEY_0="url.$to.insteadOf" GIT_CONFIG_VALUE_0=https://github.com/midagedev/yeoul
for name in fyne gio charm; do
    (cd "go/$name" && go mod edit -dropreplace "$module" -require "$module@$version" && go mod tidy && go vet ./...)
done
git diff --stat
git commit -qam "Go $version: the modules that need it"
for name in fyne gio charm; do git tag "go/$name/$version" && git push -q "$to" "go/$name/$version"; done
