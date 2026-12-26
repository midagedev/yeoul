# Releasing

```sh
scripts/release.py                    # each version in the files, and whether it is published
scripts/release.py set npm 0.3.1      # writes one, wherever it stands: crate, engine, npm, flutter, android, go
```

1. Set the versions of what has changed. Swift takes its version from the engine. If the engine is new and Flutter's code needs it, Flutter
   needs a new version too.
2. Say what is new: for the crate in `docs/releases/vX.Y.Z.md`, for the engine in `docs/releases/X.Y.Z.md`, for Flutter at the top of
   `flutter/CHANGELOG.md`.
3. Push to `main`, and wait until the tests have passed.
4. `gh workflow run release.yml` tells what it would publish. `gh workflow run release.yml -f publish=true` publishes it.

`release.yml` publishes only versions that aren't published yet, and nothing if a test on `main` failed or is still running.

| What | Where | How |
| --- | --- | --- |
| crate | crates.io, tag `vX.Y.Z` | trusts `release.yml` |
| engine, Swift | GitHub release, tag `X.Y.Z` | built, then a commit on `main` with the checksums |
| npm | npm, tag `npm-vX.Y.Z` | trusts `npm.yml` |
| Flutter | pub.dev, tag `flutter-vX.Y.Z` | trusts this repository with that tag |
| Android | Maven Central, tag `android-vX.Y.Z` | `maven.yml`, by a token that has to be made anew by 2027-12-24 |
| Go | tags `go/vX.Y.Z`, and those of `fyne`, `gio` and `charm` | the libraries of the last run of `go.yml` |

If a part fails, "Re-run failed jobs" goes on from there. A published version can't be replaced: a mistake takes the next number.
