# Contributing to nh-rs

[Русская версия](CONTRIBUTING.md)

Thanks for your interest in nh-rs. This guide covers local development, translating the interface and documentation, and opening issues.

> This English translation was prepared with AI assistance and may contain errors.

## Before you start

1. Check the open [issues](https://github.com/nh-rust/nh-rs/issues) and the current [development plan](docs/PLAN_EN.md).
2. For a major feature, open an issue describing the proposal and discuss it before starting work.
3. Do not include real API keys, tokens, `*.age` files, personal data, or content from the service.
4. The project targets Linux and Windows. macOS changes are not accepted.

## Local development

```bash
git clone https://github.com/nh-rust/nh-rs.git
cd nh-rs
cargo check --locked
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

For shared code and `local-web` changes, repeat the Cargo checks with `--features local-web` (before `-- -D warnings` for Clippy).

To work on the UI without network access, run `NH_RS_MOCK_API=1 cargo run`. See the [development guide](docs/DEVELOPMENT_EN.md) for setup and build instructions.

Before opening a pull request, run `git diff --check` and make sure it does not include `target/`, build artifacts, or secrets.

## Translating the interface

- Russian is the source language for the interface.
- English translations are in `src/ui/i18n.rs`.
- In `local-web`, the `labels` dictionary in `src/local_web/web/app.js` holds
  both locales. Add both strings and verify language changes after pairing.
- When adding or changing a string, include its English translation in the same pull request. For dynamic text, use `tr_format!` with complete format strings for both languages.
- Check Russian, English, and System language modes.
- If an English phrase seems off, comment on the relevant issue or propose a correction.
- When documenting significant translation changes in the changelog, mention that the English text was prepared with AI assistance and may contain errors.

## Translating the documentation

English translations live alongside the Russian documents as `*_EN.md` files, for example `docs/API.md` and `docs/API_EN.md`.

- Preserve the heading structure and links to the source files.
- Describe implemented behavior and clearly mark anything that is still planned.
- When you edit a Russian document, update its `_EN.md` counterpart in the same pull request.
- AI-assisted translations can contain errors. Submit corrections in small commits that are easy to review.

## Opening an issue

Before opening an issue, check whether it has already been reported.

### Bug reports

Include:

- a brief description and the expected behavior;
- what actually happened and steps to reproduce it;
- the nh-rs version, operating system, and installation type;
- the API mode (`NH_RS_MOCK_API=1` or the live API), without your key;
- a safe log excerpt or a screenshot with no personal data.

### Suggestions

Describe what the user is trying to accomplish, how the change would help, any potential limitations, and an example of how it would be used. For a translation suggestion, include the original string, your proposed wording, and the language.

Never attach API keys, passwords, decrypted contents of `api-key.age`, or actual pages from the service.

## Pull requests

- Keep each pull request focused on one task.
- Update the documentation and changelog for user-visible changes.
- Describe the checks you ran and the platforms you ran them on.
- Wait for review and respond to feedback in the same pull request thread.
