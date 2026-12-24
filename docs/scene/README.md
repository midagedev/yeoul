# The pictures of the README

They are on the branch `media`. `scene.ansi` is a screen of 80 by 24, printed as any program would print it. Each view shows the same bytes:

| Picture | How |
|---|---|
| `scene.ansi` | `node web/tools/scene.mjs docs/scene/scene.ansi` |
| Web | the view of the npm package in Chromium |
| Swift | `YEOUL_SHOTS=FOLDER swift test --filter testTheScene` |
| Flutter | `YEOUL_RUN='cat docs/scene/scene.ansi' YEOUL_SHOT=FILE` for the example app, cut to 80 columns |
| Android | `theScene` in `TerminalTest.kt`, on the emulator of the workflow `android` |
| The first screen of the site | screenshots of web/demo/site.html in Chromium, one after the other |
| The stream, Korean and Vim | `web/tools/film.mjs` |
| Korean input | `web/tools/film-korean.mjs` |
| 24 terminals | `web/bench/many.mjs` |

None is touched up but for its size.
