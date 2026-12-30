# Batna: working conventions

**New here? Start with [`AGENTS.md`](AGENTS.md) and [`docs/HANDOFF.md`](docs/HANDOFF.md).** They hold the full picture (architecture, commands, CI, releases, secrets by name, URLs, content rules, current state).

Batna (باطنة) is a personal internal-medicine study app in Rust, for one learner: Mohamed, who is studying for an Egyptian MSc in General Internal Medicine. His exam is in January 2027. Batna is personal and is never published to a store. The `MohamedRef/Batna-app` repo stays public on purpose while testing (free Actions minutes); Mohamed makes it private afterwards, so do not flag its visibility.

It lives in its own repo, `MohamedRef/Batna-app`, on `main`. It moved there from the old `batna` branch of `MohamedRef/Kabar-app` on 2026-10-28, with its full history. **Kabar (`MohamedRef/Kabar-app`) is a separate app: never push or open PRs there for Batna work, and never depend on Kabar crates.** Copy a Kabar module when it helps, adapt it, and credit the source path in a comment ("adapted from kabar-app main: <path>").

The original plan is in `docs/SPLIT.md` (copied from `/mnt/project-files/medstudy/SPLIT.md`) and the course briefs in `docs/courses/`. Where they differ from this file or `docs/HANDOFF.md`, this file and HANDOFF win (for example, quotes have no length cap now).

## Non-negotiables
- $0 a month. Ask before adding anything that could cost money.
- No secrets in the repo, ever.
- **The textbook never goes in git**: no PDF and no extracted text (cropped book figures for lessons are the one exception). Items paraphrase it and cite `src.page`. Each `quote` is the page's own words with no length cap (Mohamed, 2026-10-29): as much as proves the fact and gives the full reference for further reading, e.g. a whole table as text, one row per line. CI blocks the PDF and extracted-text files.
- Every content item ships `status: unverified`. Only Mohamed approves (`content/approved.txt`, from his in-app export).
- The book's answer is the exam answer. Guideline differences go in `update:` with the guideline name and year, never as silent changes.
- No real patient data to any AI engine. Tests never call live APIs.
- No generated images. Lesson figures may be real images (Mohamed, 2026-10-28): crops of the book's own figures (`book: true`, cited by page) or open-licence images with credit, licence and source, in `content/lessons/img/` (see `docs/LESSONS.md` § Images). Only figures: the book's text still never goes in git.

## Language
- Reply to Mohamed in Egyptian Arabic, and keep it short. Code, comments, commit messages and docs are in English.
- UI text is Egyptian Arabic (`crates/app/src/i18n/`, one file per feature). Medical content is in English, wrapped in `<bdi>` inside Arabic UI.

## Workflow
- Branch from `origin/main` and open PRs with base `main`. Before merging, merge the latest `origin/main`, run `just check`, wait for green CI, then squash-merge it yourself. `main` requires the two PR checks, and `gh pr merge <n> --auto --squash --delete-branch` merges once they pass (Mohamed, 2026-11-21).
- `just check` = check-tracked-files, `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `batna-tools validate`.
- Keep `docs/RUN.md` current.
- **Keep `docs/HANDOFF.md` current**: every PR that changes behaviour, process, commands, CI, secrets, deploys, content rules or the state of the work updates it in the same PR (affected section, Current state, one Log line). See `AGENTS.md`.
- The Mac workflow runs by hand only (Mohamed, 2026-12-30: the nightly is off; the release builds and tests the Mac app itself), never per PR or per merge. No PR waits for it; a failure is fixed in its own PR.
- Every PR adds `changes/<topic>.yaml` or appends to one (one line per change Mohamed can see: `kind` new/improved/fixed, `ar_eg`, optional `en`); the app's "What's new" is built from these (`docs/RELEASE.md` §5). Housekeeping PRs add a file holding `[]`. CI fails a PR without one.

## Code
- Rust stable, edition 2024. Workspace: `crates/core` (pure logic, no UI, no IO, builds for wasm32), `crates/protocol` (types that cross a process boundary, versioned), `crates/app` (Dioxus 0.7 + HTML/CSS; desktop, Android, web), `crates/anki` (Anki deck builder), `crates/server` (Batna Cloud Worker) and `crates/tools`.
- A new synced table goes in `batna_protocol::sync::TABLES` and is written through the store's `sync_outbox`, or the hub rejects it.
- UI: logical CSS properties only (RTL). Layout by window width (compact under 600dp, medium under 840dp, expanded 840dp and up), never by device name.
- Review events are append-only. Statuses and settings are last-writer-wins. Synced tables carry `account_id`, `device_id`, an HLC timestamp and a tombstone.

## Tone
Warm, specific and encouraging. No guilt, no fear, no fake urgency, no dark patterns.
