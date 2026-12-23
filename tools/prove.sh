#!/bin/bash
# prove.sh [proofs | refusals] [PART]...: proves what the contracts in proof/ say of modules of src/. Each folder there is
#   a part, a crate that is proved by itself: lib.rt lists its modules. Every function in them is proved never to panic, with
#   overflow counted as a panic, and always to end.
#   Then, to show that the proofs aren't empty, it breaks the code in the ways that a part's file `broken` lists and expects
#   each to be refused. With `proofs` or `refusals` it does only the one or the other.
# ONLY=PREFIX prove.sh proofs PART, while a proof is written: reports the open goals of the functions whose names start
#   with it, and proves nothing.
#
# What the contracts of Rattle's standard library say is assumed. docs/proofs.md has what that means.
#
# It runs on a Mac with an unofficial port of Rattle, as Rattle's own repository can only prove inside its build system.
# RATTLE_HOME (default: /opt/rattle) has that port's compiler as bin/rattle. PROVE (default: target/prove) keeps what was
# checked and a sparse checkout of the compiler's repository, 0.5 GB, which has the logic: SOURCE at COMMIT, which has to be
# what the compiler was built from. THREADS is 4, JOBS, how many broken ones are tried at a time, is 2, and a step that takes
# more than LIMIT GB, 8, is killed. The first run reads the library's contracts, for a few minutes.
set -euo pipefail
here=$(cd "$(dirname "$0")/.." && pwd)
rattle=${RATTLE_HOME:-/opt/rattle}/bin/rattle
[ -x "$rattle" ] || { echo "prove.sh: there is no $rattle; set RATTLE_HOME" >&2; exit 1; }
at=${PROVE:-$here/target/prove}
limit=${LIMIT:-8}
repository=${SOURCE:-https://github.com/punnerud/rattle-macos}
commit=${COMMIT:-e55aea5994e86983059ef7f77f05e139abdb7888}
library='core global heap alloc os access std'
source=$at/source
mkdir -p "$at"

if [ ! -f "$source/.whole" ]; then
  rm -rf "$source"
  git init -q "$source"
  git -C "$source" remote add origin "$repository"
  git -C "$source" sparse-checkout set --no-cone /rattle/{antt,bazel,library,logic,third_party}/ /rattle/tools/prove/ \
    /rattle/compiler/backend/runtime/ /antt/{lib,port,third_party}/ /x86-model/
  git -C "$source" fetch -q --depth 1 --filter=blob:none origin "$commit"
  git -C "$source" checkout -q FETCH_HEAD
  touch "$source/.whole"
fi

# Stands for the compiler, but takes the library's own proofs for granted. The cache depends on what this file says, so a
# change of it has the library read anew.
cat > "$at/rattle-assuming.$$" << END
#!/bin/bash
# $(shasum -a 256 "$rattle" | cut -d ' ' -f 1)
main() {
case " $library " in *" \$3 "*) case \$1 in theorem | typing)
  while [ "\$1" != --output ]; do shift; done
  : > "\$2"; return ;;
esac ;; esac
[ "\$1.\$3" != theorem.yeoul ] || [ -z "\${ONLY-}" ] || set -- "\$@" --trial --only "\$ONLY"
# Now and then its front end crashes, a race between its threads. That proves and refuses nothing, so once more.
for _ in 1 2 3; do
  "$rattle" "\$@" && return
  code=\$?
  [ \$code = 139 ] || return \$code
done
return \$code
}
main "\$@"; exit \$?
END
chmod +x "$at/rattle-assuming.$$"
# Not written over: bash reads a script as it runs it, so another prove.sh that runs could miss the end, and with it a
# failure.
if cmp -s "$at/rattle-assuming.$$" "$at/rattle-assuming"; then
  rm "$at/rattle-assuming.$$"
else
  mv -f "$at/rattle-assuming.$$" "$at/rattle-assuming"
fi
run=$(mktemp -d "$at/run.XXXXXX")

# Kills a step that takes too much memory, which then counts as failed.
watch() {
  while sleep 2; do
    ps -axo rss=,pid=,args= | awk -v most=$((limit << 20)) -v of="$at/" \
      '$1 > most && $3 ~ /\/rattle$/ && index($0, of) { print $2 }' | while read -r pid; do
      echo "prove.sh: a step took more than $limit GB" >&2
      kill -9 "$pid"
    done
  done
}
watch & watcher=$!
trap 'kill $watcher 2> /dev/null; wait $watcher 2> /dev/null || true; rm -rf "$run"' EXIT

crate() { # crate FOLDER PART [MODULE FROM TO]: the modules with their contracts, and maybe FROM in one replaced by TO
  local module file part=$here/proof/$2
  rm -rf "$1" "$1.work" "$1.cache"
  mkdir -p "$1/src"
  cp -R "$part/" "$1/"
  rm -rf "$1/contracts" "$1/broken" "$1/lib.rt"
  cp "$part/lib.rt" "$1/src/lib.rt"
  for module in $(sed -nE 's/^(pub )?mod ([a-z0-9_]+);.*/\2/p' "$part/lib.rt"); do
    file=$here/src/$module.rs
    [ -f "$file" ] || file=$here/src/term/$module.rs
    if [ "$module" = "${3-}" ]; then
      perl "$here/proof/weave.pl" "$file" "$part/contracts/$module" "$4" "$5"
    else
      perl "$here/proof/weave.pl" "$file" "$part/contracts/$module"
    fi > "$1/src/$module.rt"
  done
}
prover() { # prover FOLDER ARGUMENT...
  # rattle-prove locks its cache while it looks through the library, and others look again only every 10 seconds. So once the
  # library is read, each gets a folder of its own with links to it.
  local cache=$at/assuming whole
  whole=$cache/whole-$(shasum -a 256 "$at/rattle-assuming" | cut -c 1-16)-$commit
  if [ -f "$whole" ]; then
    cache=$1.cache
    mkdir -p "$cache/crates"
    ln -s "$at"/assuming/logic-* "$cache/"
    ln -s "$at"/assuming/crates/* "$cache/crates/"
  fi
  "$source/rattle/tools/prove/rattle-prove" --source "$source/rattle" --rattle "$at/rattle-assuming" --cache "$cache" \
    --key-cache "$at/assuming" --threads "${THREADS:-4}" --work "$1.work" --prove-only "yeoul=$1,std" "${@:2}" || return
  # Not only what the steps say of themselves: there has to be a theorem.
  [ -s "$1.work/yeoul.theorem" ] && [ -s "$1.work/yeoul.done" ] || { echo "prove.sh: no theorem was written" >&2; return 1; }
  touch "$whole"
}
refuse() { # refuse FOLDER PART MODULE FROM TO
  crate "$@"
  # Only the functions of that module, which is quicker. No theorem comes of it either way.
  export ONLY=$3-
  if prover "$1" > "$1.log" 2>&1; then
    echo "FAILED: $3 is still proved with '$5' for '$4'"
    return 1
  fi
  # The broken code has to compile and a goal of its module stay open, and not by a name that the proof no longer finds.
  if ! grep -qF 'the theorem step of yeoul failed (exit 1)' "$1.log" ||
    ! grep -qE "^error: (\`$3-.* has goals that|list|prove|\`.*\` was not used)" "$1.log" ||
    grep -qE 'has no field|not in scope|has no .* that can be named' "$1.log"; then
    cat "$1.log"
    echo "FAILED: $3 with '$5' for '$4' fails, but not by a goal"
    return 1
  fi
  echo "refused: $3 with '$5' for '$4'"
}

mode=all
case ${1-} in proofs | refusals) mode=$1; shift ;; esac
[ $# -gt 0 ] || set -- $(cd "$here/proof" && for it in */lib.rt; do dirname "$it"; done)

if [ $mode != refusals ]; then
  for part; do
    crate "$run/yeoul" "$part"
    prover "$run/yeoul" --verbose
    echo "proved, given the library's contracts: $part ($(cd "$run/yeoul/src" && ls | sed -n 's/\.rt$//p' | grep -v '^lib$' | paste -sd ' ' -))"
  done
fi

if [ $mode != proofs ]; then
  jobs=() count=0 failed=0
  finish() { for job in ${jobs[@]+"${jobs[@]}"}; do wait "$job" || failed=1; done; jobs=(); }
  for part; do
    while IFS= read -r line; do
      case $line in '' | '#'*) continue ;; esac
      module=${line%%@@*} rest=${line#*@@}
      count=$((count + 1))
      refuse "$run/broken$count" "$part" "$module" "${rest%%@@*}" "${rest#*@@}" & jobs+=($!)
      [ ${#jobs[@]} -lt "${JOBS:-2}" ] || finish
    done < "$here/proof/$part/broken"
  done
  finish
  [ $failed = 0 ] || exit 1
  echo "$count broken ones refused"
fi
