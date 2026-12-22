"""Prints the speed and the memory of yeoul, alacritty_terminal and libghostty-vt as Markdown tables.

    run.py ROUNDS INPUTS VERSUS GHOSTTY     the folder of inputs.py, and the programs that run.sh builds

Each run is a process of its own on one core. The three take turns, in another order each round.
"""

import os
import subprocess
import sys

SPEED = dict(plain="Plain ASCII", sgr="Colours", redraw="Full-screen redraws", cjk="Chinese and Japanese", korean="Korean",
             emoji="Emoji", scrolling="Scrolling", compiler="Compiler output", diff="A diff")
MEMORY = dict(typical="Typical text", filled="Filled rows", fullwidth="Filled with full-width characters")
NAMES = ["yeoul", "alacritty", "ghostty"]


def main(rounds, inputs, versus, ghostty):
    # The last core that this process may use: the first one often has the interrupts.
    core = str(max(os.sched_getaffinity(0)))

    def run(what, name, file):
        program = ghostty if name == "ghostty" else versus
        command = ["taskset", "-c", core, program, what, name, f"{inputs}/{file}"]
        return float(subprocess.run(command, check=True, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL).stdout)

    def row(label, runs, number):
        cells = []
        for some in runs:
            some.sort()
            cells.append(f"{some[len(some) // 2]:{number}} ({some[0]:{number}} to {some[-1]:{number}})")
        print(f"| {label} | " + " | ".join(cells) + " |", flush=True)

    print("MiB per second: the median, the lowest and the highest\n\n| Input | yeoul | alacritty | Ghostty |\n|---|--:|--:|--:|")
    for kind, label in SPEED.items():
        runs = [[], [], []]
        for number in range(rounds):
            for turn in range(3):
                which = (number + turn) % 3
                runs[which].append(run("speed", NAMES[which], "speed-" + kind))
        row(label, runs, ".0f")
    print("\nMiB for 10,000 rows of scrollback\n\n| Rows | yeoul | alacritty | Ghostty | Ghostty, compressed |\n|---|--:|--:|--:|--:|")
    for kind, label in MEMORY.items():
        sides = [("memory", name) for name in NAMES] + [("compressed", "ghostty")]
        row(label, [[run(what, name, "memory-" + kind) / 1024 for _ in range(3)] for what, name in sides], ".2f")


if __name__ == "__main__":
    main(int(sys.argv[1]), *sys.argv[2:])
