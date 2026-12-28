# Contributing

Bug reports and ideas are welcome as [issues](https://github.com/grandtashworth/sue-no-decks/issues).

**Before you write code, open an issue.** So nobody wastes an evening. Changes from outside are merged under the [contributor agreement](CLA.md): you keep your copyright, and your work may be published under both of the [licences](LICENSING.md).

## Checks

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test --workspace
cargo build && tests/window.sh target/debug/sue-no-decks    # needs Xvfb, xdotool, ffmpeg, python3
```

Add a line under `Unreleased` in `CHANGELOG.md`. The rules the code keeps to are in [CLAUDE.md](CLAUDE.md).
