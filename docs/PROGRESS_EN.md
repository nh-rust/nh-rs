# Progress

> English translation of [PROGRESS.md](PROGRESS.md). This document is AI-assisted and may contain errors.

**Current source version:** 1.5.0 · release documentation ready

| Stage | Name | Status |
| --- | --- | --- |
| 0–10 | Bootstrap through release | Complete |
| 1.5 | Localization and documentation | Complete |

## Version 1.5.0

Added language selection, full English UI localization, English documentation, screenshot guidance, and contribution guides in Russian and English.

The English UI and documentation were prepared with AI assistance and may contain mistakes.

English translation covers 100% of the built-in UI, including tooltips, errors, dialogs, progress messages, and dynamic labels. A Linux/XWayland smoke test with mock data verified English fallback, first launch, the invalid-key message, live language switching, persistence, and returning to the existing search.

Development checks: formatting, Clippy, 167 tests, a Linux debug build, rustdoc, and `git diff --check` passed. No duplicate GPUI versions were found.

Release packages are pending. See the [release instructions](../BUILD_EN.md#publishing-on-github).
