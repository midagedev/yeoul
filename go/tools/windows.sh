#!/bin/bash
# windows.sh SHOTS PROGRAMS: the two examples in real windows on an X server without a screen: types into a shell, and drags a window of a
# Bubble Tea program with the mouse.
set -euo pipefail
shots=$1 programs=$2
mkdir -p "$shots"
cd "$(dirname "$0")/.."
for kind in fyne gio; do
    (cd "$kind" && go build -o "/tmp/yeoul-$kind" ./example)
    rm -f /tmp/typed
    PS1='$ ' "/tmp/yeoul-$kind" /bin/sh &
    sleep 4
    xdotool mousemove 300 200 click 1
    xdotool type --delay 40 'echo it works > /tmp/typed; printf "\033[1;32m%s\033[0m\n" "Hello, World"'
    xdotool key Return
    sleep 1
    import -window root "$shots/$kind-shell.png"
    [ "$(cat /tmp/typed)" = "it works" ]
    xdotool type --delay 40 'exit'
    xdotool key Return
    sleep 1
    if kill -0 $! 2>/dev/null; then echo "$kind: the window is still there" >&2 && exit 1; fi
    "/tmp/yeoul-$kind" "$programs/clickable" &
    sleep 4
    xdotool mousemove 300 200 click 1
    sleep 1
    xdotool mousemove 300 200 mousedown 1 mousemove 340 240 mousemove 500 300 mouseup 1
    sleep 1
    import -window root "$shots/$kind-mouse.png"
    xdotool key q
    sleep 1
    if kill -0 $! 2>/dev/null; then echo "$kind: q didn't end the program" >&2 && exit 1; fi
done
