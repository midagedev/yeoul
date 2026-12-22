# Contributing

Bug reports, fixes and ideas are welcome, in English or Korean.

## Contributions made with agents are welcome

Use a coding agent for the code, the issue or the pull request, as much as you like. Much of yeoul is written that way. Give it this
page to read first. The bar is the same as for any other change: it does what the description says, and the checks below were really run.

## A bug

The most useful report is the bytes that a program wrote, as few as still show it, the size of the screen, and what another terminal
shows. Look through a recording before you attach it: it has everything that was on the screen.

## A change

- **A test that fails without it.** For how a sequence behaves, say what you followed: a specification, xterm, or what other terminals do.
- **The engine has no dependencies, no `unsafe` and no I/O.** `src/` stays so.
- **One source for two compilers.** `src/` also compiles with Rattle, which knows less of the standard library than `rustc` does:
  [`docs/rattle.md`](docs/rattle.md) says what to avoid. You don't need Rattle, as CI compiles with it.
- **Speed.** If you change the parser or how text gets into the grid, run
  `cargo run --release -p differential --bin bench` before and after.

## Checks

    cargo test --workspace
    cargo fmt --all --check
    cargo clippy --workspace --all-targets -- -D warnings
    bash scripts/scan.sh

For the browser's part:

    web/tools/build-wasm.sh web/out/yeoul.wasm
    cd web && npm ci
    npm run check && node tools/build.mjs
    npx playwright install && npm test
