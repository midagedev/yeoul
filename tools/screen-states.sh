#!/bin/bash
# screen-states.sh DIR COMMAND...: runs a build of examples/screen.rs on every file in DIR and prints what it says.
#
# The output of two builds has to be the same. Each file is read at one size and with resizes, as text and as the
# whole state. An exit code other than 0 is printed too.
set -u
dir=$1
shift
for file in "$dir"/*; do
  for sizes in "80x24" "15x6" "40x12 9x5 33x20 2x1 21x7"; do
    for state in "" --state; do
      echo "== ${file##*/} $sizes $state"
      # shellcheck disable=SC2086 # the words are arguments
      "$@" $state "$file" $sizes || echo "exit code $?"
    done
  done
done
