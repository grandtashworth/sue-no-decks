# Contributing

Bug reports and ideas are welcome as [issues](https://github.com/grandtashworth/sue-no-decks/issues).

**Before you write code, open an issue.** Changes from outside are only merged once we have agreed on how they are licensed, so please ask first and don't waste an evening.

## Checks

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test --workspace
cargo build && tests/window.sh target/debug/sue-no-decks    # needs Xvfb, xdotool, ffmpeg, python3
```

Add a line under `Unreleased` in `CHANGELOG.md`. The rules the code keeps to are in [CLAUDE.md](CLAUDE.md).
