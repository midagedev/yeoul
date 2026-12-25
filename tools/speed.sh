#!/bin/bash
# speed.sh DIR ROUNDS NAME=PROGRAM...: MiB/s for each file in DIR, for builds of examples/speed.rs that take turns.
#
# Prints the median, the lowest and the highest of the rounds. `bench inputs DIR` of differential/ writes such files.
#
# Build each of them with RUSTFLAGS="-C llvm-args=-align-all-functions=6". Without it a change to one function moves all that
# come after it, and where a loop starts has made up to 6 % of a difference for text that never gets to the changed code.
set -eu
dir=$1 rounds=$2
shift 2
for round in $(seq "$rounds"); do
  for it in "$@"; do
    "${it#*=}" "$dir"/* | sed "s|^$dir/|${it%%=*} |"
  done
done | sort -k2,2 -k1,1 -k3,3n | awk '
  function done_() { if (count) printf "%-10s %-12s %7.1f (%.1f to %.1f)\n", kind, name, runs[int((count + 1) / 2)], runs[1], runs[count] }
  $1 != name || $2 != kind { done_(); name = $1; kind = $2; count = 0 }
  { runs[++count] = $3 }
  END { done_() }'
