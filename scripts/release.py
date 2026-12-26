#!/usr/bin/env python3
"""The versions of all that yeoul publishes. docs/releasing.md has how a release goes.

release.py                  what is in the files, and what is published
release.py set NAME VERSION writes a version wherever it stands: crate, engine, npm, flutter, android or go
release.py plan             the same as the first, for release.yml: what has to be published, as outputs of a step
release.py sums DIR         writes the checksums of the engine's libraries in DIR into Package.swift and libraries.dart
"""

import hashlib
import json
import os
import re
import subprocess
import sys
import urllib.error
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
NUMBER = r"\d+\.\d+\.\d+"
SITE = ["web/demo/site.html", "web/demo/ko.html"]
SWIFT = rf'(from: (?:"|&quot;|`)?){NUMBER}'
# Where each version stands. The first place counts.
PLACES = {
    "crate": [
        ("Cargo.toml", rf'(?m)(^version = "){NUMBER}'),
        *((lock, rf'(name = "yeoul"\nversion = "){NUMBER}') for lock in ("Cargo.lock", "native/Cargo.lock", "web/binding/Cargo.lock")),
    ],
    "engine": [
        ("native/Cargo.toml", rf'(?m)(^version = "){NUMBER}'),
        ("native/Cargo.lock", rf'(name = "yeoul-native"\nversion = "){NUMBER}'),
        ("Package.swift", rf"(releases/download/){NUMBER}"),
        ("flutter/lib/src/libraries.dart", rf"(release = '){NUMBER}"),
        ("web/package/llms.txt", rf"(midagedev/yeoul` from `){NUMBER}"),
        *((file, SWIFT) for file in ("swift/README.md", "web/demo/guides/swiftui-terminal.html", *SITE)),
    ],
    "npm": [("web/package/package.json", rf'("version": "){NUMBER}')],
    "flutter": [("flutter/pubspec.yaml", rf"(?m)(^version: ){NUMBER}"), ("flutter/example/pubspec.lock", rf'(  yeoul:\n(?:    .*\n)*?    version: "){NUMBER}')],
    "android": [
        ("android/yeoul/build.gradle.kts", rf'(?m)(^version = "){NUMBER}'),
        *((file, rf"(yeoul-android:){NUMBER}") for file in ("android/README.md", *SITE)),
    ],
    "go": [("go/VERSION", rf"(^){NUMBER}")],
}
TAGS = {"crate": "v", "engine": "", "npm": "npm-v", "flutter": "flutter-v", "android": "android-v", "go": "go/v"}


def version(name):
    file, pattern = PLACES[name][0]
    return re.search(pattern.replace(NUMBER, f"({NUMBER})"), (ROOT / file).read_text())[2]


def write(name, new):
    for file, pattern in PLACES[name]:
        path = ROOT / file
        text, count = re.subn(pattern, rf"\g<1>{new}", path.read_text())
        if count != 1:
            sys.exit(f"{file} has the version of {name} {count} times")
        path.write_text(text)


def get(address):
    """What is there, or None if nothing is. Anything else that goes wrong is an error, not an answer."""
    headers = {"User-Agent": "release-check"}
    if address.startswith("https://api.github.com/") and os.environ.get("GH_TOKEN"):
        headers["Authorization"] = f"Bearer {os.environ['GH_TOKEN']}"
    try:
        with urllib.request.urlopen(urllib.request.Request(address, headers=headers), timeout=30) as answer:
            return answer.read()
    except urllib.error.HTTPError as error:
        if error.code == 404:
            return None
        raise


def published(name, number):
    if name == "crate":
        lines = (get("https://index.crates.io/ye/ou/yeoul") or b"").decode().splitlines()
        return any(json.loads(line)["vers"] == number for line in lines)
    if name == "engine":
        return get(f"https://api.github.com/repos/midagedev/yeoul/releases/tags/{number}") is not None
    if name == "npm":
        return get(f"https://registry.npmjs.org/yeoul/{number}") is not None
    if name == "flutter":
        return any(it["version"] == number for it in json.loads(get("https://pub.dev/api/packages/yeoul"))["versions"])
    if name == "android":
        folder = f"https://repo1.maven.org/maven2/io/github/midagedev/yeoul-android/{number}"
        return get(f"{folder}/yeoul-android-{number}.pom") is not None
    # The last tag that go/tools/release.sh makes.
    found = subprocess.run(["git", "ls-remote", "--tags", "origin", f"refs/tags/go/charm/v{number}"], cwd=ROOT, check=True, capture_output=True)
    return bool(found.stdout.strip())


def plan():
    new, wrong = {}, []
    for name in PLACES:
        number = version(name)
        fresh = not published(name, number)
        new[name] = number if fresh else ""
        print(f"{name:8} {number:8} {'to be published' if fresh else 'is published'}")
        notes = f"docs/releases/{TAGS[name]}{number}.md"
        if fresh and name in ("crate", "engine") and not (ROOT / notes).is_file():
            wrong.append(f"{notes} is missing: what is new, for the release on GitHub")
    if new["flutter"] and not (ROOT / "flutter/CHANGELOG.md").read_text().startswith(f"## {new['flutter']}\n"):
        wrong.append(f"flutter/CHANGELOG.md doesn't begin with ## {new['flutter']}")
    return new, wrong


def sums(folder):
    def sha(path):
        return hashlib.sha256(path.read_bytes()).hexdigest()

    dart = ROOT / "flutter/lib/src/libraries.dart"
    text = dart.read_text()
    wanted = set(re.findall(r"'([\w-]+)': '[0-9a-f]{64}'", text))
    for path in Path(folder).iterdir():
        target = re.match(r"(.+)-(?:lib)?yeoul_native\.\w+$", path.name)
        if not target:
            continue
        text, count = re.subn(rf"('{target[1]}': ')[0-9a-f]{{64}}", rf"\g<1>{sha(path)}", text)
        if count != 1:
            sys.exit(f"libraries.dart doesn't have {target[1]}")
        wanted.remove(target[1])
    if wanted:
        sys.exit(f"no library for {', '.join(sorted(wanted))}")
    dart.write_text(text)
    package = ROOT / "Package.swift"
    text, count = re.subn(r'(checksum: ")[0-9a-f]{64}', rf"\g<1>{sha(Path(folder) / 'CYeoul.xcframework.zip')}", package.read_text())
    if count != 1:
        sys.exit("Package.swift has no checksum")
    package.write_text(text)


def main(arguments):
    match arguments:
        case ["set", name, number] if name in PLACES and re.fullmatch(NUMBER, number):
            write(name, number)
        case ["sums", folder]:
            sums(folder)
        case [] | ["plan"]:
            new, wrong = plan()
            if arguments and os.environ.get("GITHUB_OUTPUT"):
                with open(os.environ["GITHUB_OUTPUT"], "a") as file:
                    file.writelines(f"{name}={number}\n" for name, number in new.items())
            if wrong:
                sys.exit("\n".join(wrong))
        case _:
            sys.exit(__doc__)


main(sys.argv[1:])
