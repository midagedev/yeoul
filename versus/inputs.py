"""Writes the inputs that run.py times. The same bytes each time.

    inputs.py DIRECTORY
"""

import os
import random
import sys

MIB = 1 << 20
COLS, ROWS = 120, 40
WORDS = ("error warning note build cache target release debug module import return value option result string "
         "vector iterator closure lifetime borrow mutable static const trait where match async await buffer").split()
KOREAN = "빌드가 실패했습니다 경고를 확인하고 다시 실행하세요 모듈을 찾을 수 없습니다 캐시에서 복원된 결과를 사용합니다 새로운 터미널 세션이 시작되었습니다".split()
JAPANESE = "端末の出力を確認してください。ファイルが見つかりません。テストに合格しました。設定を読み込んでいます。"
CHINESE = "编译失败，请检查配置文件。所有测试均已通过。正在读取缓存数据，请稍候。未找到指定的模块。"
EMOJI = "😀 ✅ 🚀 ❌ 🎉 👩\u200d💻 👍🏽 🇰🇷 ⚠\ufe0f 🔥 📦 🧪".split()


def repeat(rng, size, line):
    out, total = [], 0
    while total < size:
        data = line(rng).encode()
        out.append(data)
        total += len(data)
    return b"".join(out)


def words(rng, least, most):
    return " ".join(rng.choices(WORDS, k=rng.randint(least, most)))


def plain(rng):
    return words(rng, 3, 14) + "\r\n"


def sgr(rng):
    parts = []
    for word in rng.choices(WORDS, k=rng.randint(5, 14)):
        kind = rng.randrange(4)
        style = [f"3{rng.randrange(8)}", f"1;9{rng.randrange(8)}", f"38;5;{rng.randrange(256)}",
                 f"38;2;{rng.randrange(256)};{rng.randrange(256)};{rng.randrange(256)}"][kind]
        parts.append(f"\x1b[{style}m{word}\x1b[0m")
    return " ".join(parts) + "\r\n"


def redraw(rng):
    """A whole frame, as a full-screen program draws it: every row addressed, coloured and cut to the width."""
    frame = ["\x1b[?25l\x1b[H"]
    for row in range(1, ROWS + 1):
        text = (words(rng, 12, 20) + " " * COLS)[:COLS - 8]
        frame.append(f"\x1b[{row};1H\x1b[38;5;240m{row:4} \x1b[0m│ \x1b[3{rng.randrange(8)}m{text[:40]}\x1b[39m{text[40:]}\x1b[K")
    return "".join(frame) + f"\x1b[{rng.randint(1, ROWS)};8H\x1b[?25h"


def cjk(rng):
    text = rng.choice([JAPANESE, CHINESE, "".join(KOREAN)])
    start = rng.randrange(len(text) // 2)
    return text[start:start + rng.randint(10, 50)] + "\r\n"


def mixed(rng):
    parts = [rng.choice(KOREAN if rng.random() < 0.5 else WORDS) for _ in range(rng.randint(4, 12))]
    return " ".join(parts) + f" ({rng.randrange(1000)}ms)\r\n"


def emoji(rng):
    return " ".join(rng.choice(EMOJI) + " " + rng.choice(WORDS) for _ in range(rng.randint(3, 9))) + "\r\n"


def scrolling(rng):
    return rng.choice(["y", "ok", "", "1", "..."]) + "\r\n"


def compiler(rng):
    kind = rng.randrange(10)
    path = f"src/{rng.choice(WORDS)}/{rng.choice(WORDS)}.rs"
    if kind < 7:
        return f"\x1b[1m\x1b[32m   Compiling\x1b[0m {rng.choice(WORDS)}-{rng.choice(WORDS)} v{rng.randrange(9)}.{rng.randrange(30)}.{rng.randrange(20)}\r\n"
    line = rng.randrange(1, 900)
    return (f"\x1b[0m\x1b[1m\x1b[33mwarning\x1b[0m\x1b[0m\x1b[1m: unused {rng.choice(WORDS)}: `{rng.choice(WORDS)}`\x1b[0m\r\n"
            f"\x1b[0m   \x1b[0m\x1b[0m\x1b[1m\x1b[38;5;12m--> \x1b[0m\x1b[0m{path}:{line}:{rng.randrange(80)}\x1b[0m\r\n"
            f"\x1b[0m\x1b[1m\x1b[38;5;12m{line:<4}|\x1b[0m\x1b[0m     let {rng.choice(WORDS)} = {words(rng, 3, 7)};\x1b[0m\r\n")


def diff(rng):
    kind = rng.randrange(12)
    if kind == 0:
        return f"\x1b[36m@@ -{rng.randrange(900)},7 +{rng.randrange(900)},9 @@\x1b[m {words(rng, 2, 5)}\x1b[m\r\n"
    text = "    " * rng.randrange(4) + words(rng, 2, 9)
    if kind < 4:
        return f"\x1b[31m-{text}\x1b[m\r\n"
    if kind < 7:
        return f"\x1b[32m+\x1b[m\x1b[32m{text}\x1b[m\r\n"
    return f" {text}\x1b[m\r\n"


SPEED = dict(plain=plain, sgr=sgr, redraw=redraw, cjk=cjk, korean=mixed, emoji=emoji, scrolling=scrolling, compiler=compiler, diff=diff)


def memory(rng, kind, lines=12_000):
    """Numbered lines, so what is left of them can be told."""
    out = []
    for number in range(1, lines + 1):
        head = f"{number:05} "
        if kind == "typical":
            text = compiler(rng).split("\r\n")[0] if number % 4 == 0 else words(rng, 0, 13)
        elif kind == "filled":
            text = (words(rng, 30, 31) * 2)[:COLS - 7]
        else:
            source = "".join(rng.choices(KOREAN, k=30)) + JAPANESE
            text = source[:(COLS - 6) // 2 - 1]
        out.append(head + text)
    return "\r\n".join(out).encode() + b"\r\n"


def main(directory):
    os.makedirs(directory, exist_ok=True)
    files = {"speed-" + name: repeat(random.Random(name), 4 * MIB, line) for name, line in SPEED.items()}
    files |= {"memory-" + kind: memory(random.Random(kind), kind) for kind in ("typical", "filled", "fullwidth")}
    for name, data in files.items():
        with open(os.path.join(directory, name), "wb") as f:
            f.write(data)


if __name__ == "__main__":
    main(sys.argv[1])
