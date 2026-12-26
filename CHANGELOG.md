# Changelog

All notable changes, newest first. The format is [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and versions follow [Semantic Versioning](https://semver.org/).

## [Unreleased]

## [0.2.1] - 2026-12-26

### Fixed

- After being minimised or covered, the window came back see-through, with only the parts that changed drawn. All of it is drawn now.

## [0.2.0] - 2026-12-26

### Added

- Your songs: the account's whole library, listed on the desk and kept on this computer. New songs are found when the deck opens. Search, pick, play, pause, step and seek. Songs you have downloaded before play here for nothing; the others open on Suno's page, or use a download if you press twice.
- A price on every key that spends, before anything is pressed, taken from Suno's own price list or measured. SEND shows it again.
- A strip under the header that says what the control under the mouse does, whether it works here or at Suno, and what it costs.
- TO SUNO on each deck uploads it to your library. Tried against a pretend server only so far.
- New songs appear by themselves once Suno has made them.
- If a call's answer is lost, sending the same thing again reuses its key, so Suno doesn't charge twice.
- `deck_library` for Claude, and the labels `@song` and `@new-key`.

### Changed

- The desk is two marked halves: green for this computer, amber for Suno. The console sits outside both.
- The Suno board has short names in a fixed order, large enough to read, coloured by what they do: green looks, blue changes your account, amber spends.
- REC is now REC MIC, and an empty deck says which input it will record.
- FIRE is now SEND.

### Fixed

- After an update, Claude couldn't open the deck from a session that was already running.

## [0.1.1] - 2026-12-26

### Fixed

- Labels such as `@script` in a patch from Claude were sent to Suno as those very words, and paid for. They are filled in now, and a label that is still standing is refused before anything is sent.
- The credit balance was asked of the wrong Suno tool, so credits left and measured costs stayed empty. The deck now asks each tool that might know and keeps the one that answers. Download credits are never mistaken for song credits.

### Added

- `deck_patch` answers with `will_send`: what Suno will really get.

## [0.1.0] - 2026-12-26

### Added

- The desk: script, two audio decks, voice rack, style board, Suno board, patch bay and console in one window that scales as a piece, drawn without a graphics card.
- Local audio: load, record, trim, cut, splice, fade, level, reverse, undo, save, and a voice rack with pitch.
- Suno through its official MCP server, with sign-in in your own browser. The board is built from the tool list Suno sends.
- ARM and FIRE: nothing that may cost credits is sent by accident, or by Claude alone. Costs are measured and kept in a ledger.
- Every message says whether it came from the deck, Suno, the connection or Claude.
- Projects: a dotfile per folder, and a question when there isn't one. Window size remembered per screen.
- A Claude Code plugin that works the open desk, and a status line that shows Claude's 5-hour and weekly use.

[Unreleased]: https://github.com/grandtashworth/sue-no-decks/compare/v0.2.1...HEAD
[0.1.1]: https://github.com/grandtashworth/sue-no-decks/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/grandtashworth/sue-no-decks/releases/tag/v0.1.0
