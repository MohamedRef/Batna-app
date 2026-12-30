# Batna handoff: everything a new agent needs

This file lets any new agent, account or chat continue Batna from where the
last one stopped, with no other history. Read it top to bottom once, then
`CLAUDE.md` (working conventions) and the doc for the area you touch.

**Keep it current.** Every PR that changes behaviour, process, commands,
secrets, deploys or the state of the work updates this file in the same PR:
the section it affects (feature notes go in § 10), § 11 Current state if it
changed, and one line in § 13 Log. See `AGENTS.md`.

Last full refresh: 2026-11-09, main at `d6214ce` (= release `v2026.11.2`).

**Contents:** 1 What Batna is · 2 Architecture · 3 Build, test, run · 4 CI ·
5 Merge routine · 6 Releases, secrets, URLs · 7 Content · 8 Sources outside
git · 9 Testing · 10 Feature notes · 11 Current state and open work ·
12 Resume message · 13 Log

---

## 1. What Batna is

- **Batna (باطنة)**: a personal internal-medicine study app for one learner,
  **Mohamed Refaat** (GitHub `MohamedRef`), who is studying an Egyptian
  **MSc in General Internal Medicine**. Exam: **January 2027**.
- Study model: short retrieval sessions, FSRS spaced repetition, MCQ bank with
  explanations, key-feature cases, interactive Egyptian-Arabic lessons,
  calculators, oral-exam mode, stats and planner, Anki export.
- Devices: **Galaxy S24 Ultra** (phone, ~384dp), **Galaxy Tab S11** (753dp
  portrait / 1205×680dp landscape), **MacBook Air M2**, plus a **web** build.
- Personal only: never published to a store. Releases are sideloaded APKs, a
  self-signed Mac app, and a web site on Cloudflare.
- Repo `MohamedRef/Batna-app` is **public on purpose** while testing (free
  Actions minutes). Mohamed makes it private later. Don't flag it.
- **Kabar** (`MohamedRef/Kabar-app`) is his separate Indonesian/Javanese app
  with the same architecture. Never push Batna work there and never depend on
  Kabar crates; copy a module and credit it ("adapted from kabar-app main:
  <path>").

### Talking to Mohamed

- Reply in **Egyptian Arabic**, short. Code, comments, commits, docs: English.
- He wants **status and statistics as Markdown tables**.
- "Do everything yourself": open PRs and squash-merge them yourself once CI
  is green. Still **ask before anything that costs money** or changes the
  stack, and before anything that can't be undone outside the repo.
- Treat his asks as seeds and expand them sensibly; he dislikes being a
  bottleneck. He prefers the agent does console/browser setup itself and only
  asks him to sign in.
- A bare "." or "?" from him is not an approval.
- PRs he opens from ChatGPT/Codex under his login ("No merge requested"):
  review the whole diff critically, fix and improve on the branch, then merge
  (his standing rule, 2026-10-30).
- New releases only when he says «طلّع ألفا» (§ 6).

The update settings and offer sheet show the package transfer in bytes and percent. Update settings also show the installed and offered builds together.

## 2. Architecture

Rust stable (edition 2024, `rust-version` 1.90), one Cargo workspace,
Dioxus 0.7 (HTML/CSS UI in a WebView), SQLite, plus minimal Kotlin for Android.

Batna pins study-libs rev `d60b723` for UI primitives, wide lesson layout,
Anki collection encoding, review history, sync retry, updater verification,
document chooser state, sheet snapping, read-only metadata and wire fixtures.
The shared study UI and lesson allocator provide the calendar. The study calendar shows total planned minutes in each date cell and opens a lesson from its full row. The month and selected day sit side by side when the calendar has enough space.
Batna owns its version rules, signed feed types, retry ceiling, Android picker,
floating info sheets, lesson content and Anki templates and media.

| Crate | Package | What |
|---|---|---|
| `crates/core` | `batna-core` | Pure logic: content schema types, FSRS (`srs`), review store traits + HLC (`review`), session composer, exam/MCQ shuffling, calculators (`calc`: all in `REGISTRY`; README's count is checked by a test, `calc::normals`, `calc::guide`), lab ranges (`labs`), glossary finder, update feed checks, content pack format (`pack`). No UI, no IO; builds for wasm32. |
| `crates/protocol` | `batna-protocol` | Every type that crosses a process boundary (sync ops, `sync::TABLES`, HLC, auth, update feed). Versioned serde. |
| `crates/app` | `batna-app` | The Dioxus app for desktop, Android and web (`--no-default-features --features web`). One module dir per feature: `today`, `study`, `bank`, `case`, `oral`, `learn` (lessons), `lecture`, `calc`, `stats`, `plan`, `own` (own cards), `abbrdict`/`abbrsheet`, `labs`, `hover` (glossary peek), `pagesheet` (book page chips), `settings`, `update`, `cloud`, `store`, `platform`, `i18n/` (all Arabic UI text, one file per feature). |
| `crates/anki` | `batna-anki` | `.apkg` deck builder shared by tools and the app's «صدّر لـ Anki». |
| `crates/server` | `batna-server` | **Batna Cloud**: Cloudflare Worker (workers-rs) + one Durable Object per account (devices, sync hub) + `Login` DO per username. No D1. |
| `crates/tools` | `batna-tools` | `validate`, `packs`, `anki`, `refs` (book page refs), `ids`, `content` (next-id/new-item/diff/preflight), `verdicts`, `update` (keygen/manifest/sign/verify/channels/changes). |

Other top-level paths: `content/` (all study content, § 7), `android/`
(Kotlin glue: WebViewGuard, BackKey, UpdateInstaller, notifications, Share),
`web/` (index.html, sw.js service worker), `assets/`, `scripts/`, `fixtures/`
(recorded replies, test feeds), `changes/` (What's new fragments), `vendor/`
(Dioxus 0.7.10 `dioxus-desktop` + `dioxus-interpreter-js` patched so the
screen survives Android destroying its edit socket; see `vendor/README.md`,
and re-check it before any Dioxus upgrade).

Key design rules (also in `CLAUDE.md`):
- Synced tables carry `account_id`, `device_id`, HLC, tombstone. Reviews are
  append-only events; statuses and settings are LWW by HLC.
- **A new synced table must be added to `batna_protocol::sync::TABLES`** and
  written through the store so it is queued in `sync_outbox`; otherwise the
  hub rejects it. The Worker that knows the table must be deployed: check the
  "Deploy Batna Cloud" run of that PR and re-run it the same day if it fails
  (#780's deploy failed on a 504 and the hub rejected `notes` for two days).
  A hub that doesn't know a table answers `UnknownTable`; the client keeps
  those ops in the outbox, skips that table until the next connection, and
  sends them again then. `store/sync.rs` `RESEND` queues a table's own rows
  again once, for ops an older build dropped.
- Layout by window width (compact <600dp, medium <840dp, expanded ≥840dp),
  never by device. Logical CSS properties only (RTL). English medical text
  inside Arabic UI is wrapped in `<bdi>`.
- App code must also compile for wasm: no `std::time::Instant/SystemTime`, no
  `std::thread::spawn` (use `web_time`, `platform::time`).

## 3. Build, test, run

`just` drives everything (`brew install just`; in a cloud container it is
usually missing, so run the recipe lines by hand). `.env` (git-ignored, from
`.env.example`) holds `BATNA_CLOUD_URL`, `BATNA_GOOGLE_CLIENT_ID`,
`BATNA_GOOGLE_CLIENT_SECRET` for local builds.

| Task | Command |
|---|---|
| Full gate before every commit | `just check` = `scripts/check-tracked-files.sh`, `scripts/check-file-sizes.sh` (warns only), `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `batna-tools validate`, `batna-tools packs build --check` |
| Content only | `cargo run -q -p batna-tools -- validate`; `just content-preflight` |
| Lesson coverage (#833) | `batna-tools lessons --summary` (course table) · `--report <course>` (TSV per lesson) · `--warnings [<course>]` |
| Mac / Linux desktop | `just run` (`BATNA_DATA_DIR=<dir>` for a throwaway profile) |
| Android | `just android-keystore` (once), `just apk`, `just devices`, install with adb ([RUN.md](RUN.md)) |
| Mac app bundle | `just bundle-mac` (self-signed; first install `xattr -dr com.apple.quarantine /Applications/Batna.app`) |
| Web | `just web` (dev), `just web-release` → `target/web/batna` |
| Cloud local | `just cloud-dev`; end-to-end test `node crates/server/tests/e2e.mjs` (fake Google, two devices, local workerd) |
| Coverage | `just coverage` (floor in `scripts/coverage-floor`, now **94**%) |
| Anki file | `cargo run -q -p batna-tools -- anki --out <dir>` → one `batna.apkg`, a subdeck per lecture |

Container gotchas:
- Linux desktop builds need `apt-get install libgtk-3-dev libwebkit2gtk-4.1-dev libxdo-dev`.
  Without them use `cargo test --workspace --exclude batna-app` and rely on CI.
- Two target dirs (Batna + Kabar) fill a 40 GB allowance; delete one before building the other.
- `*.workers.dev` is blocked by the cloud proxy: verify deploys through Actions runs.
- `gh` works for REST (`gh api repos/...`) but not GraphQL; secrets and job-log endpoints return 403.
- Screenshots: Xvfb + `BATNA_WINDOW_SIZE=412x915` (phone) / `753x1130` / `1205x680` (tablet), or
  the web build + Playwright (preinstalled Chromium).

More: [RUN.md](RUN.md), [TESTING.md](TESTING.md), [WEB.md](WEB.md), [CLOUD.md](CLOUD.md).

## 4. CI and workflows (what runs when)

Mohamed (2026-11-04, firm): **pull requests run only the fast checks**; heavy
jobs are periodic or manual. Never re-add PR/push triggers to heavy workflows.

| Workflow | Runs on | What |
|---|---|---|
| `ci.yml` | PR + push to main (newer run cancels older) | PR: `check` job (fmt, clippy, tests, content, ids, What's new file) + Android arm64 clippy. Main only: the Study perf diagnostics into the job summary (§ 10), web wasm build, Worker build + cloud e2e. |
| `coverage.yml` | every 4 h on main (skips if unchanged) + manual | line-coverage floor (94%). Red run → fix in its own PR. |
| `batna-android-preview.yml` | manual only (schedule off since 2026-12-07: releases carry every change) | signed preview APK → `batna-preview` release + feed |
| `settings-browser.yml`, `screens-browser.yml` | every 4 h + manual; PR only when the test file changes | Playwright checks of Settings / screens on the web build |
| `lesson-figures.yml` | PRs that touch `content/lessons/**` (+ manual) | the `figures` group of `screens-browser.cjs` alone (`--figures-only`): no drawn label may run past its picture at phone width (#980). Every new or changed figure passes it before merging |
| `android-webview-regression.yml` | `android/**` changes + manual | Kotlin/JVM tests |
| `mac.yml` | manual only (input `runner`: `macos-15` or `macos-26`; no schedule since 2026-12-30) (+ once when `mac.yml` itself changes on main), **never on PRs** | macOS build; manual runs on main also upload a signed `Batna-Mac-preview-<sha>` artifact (§ 10). Don't wait on it to merge. |
| `cloud-e2e-regression.yml` | PR only when `crates/server/tests/e2e.mjs` or this file changes + manual | full local Worker e2e (fake Google, two devices) |
| `web-deploy.yml` | push to main touching app/content/web, and after a release | builds wasm, deploys Worker `batna-web` (every file must stay under Cloudflare's 25 MiB asset limit: the content pack goes in 20 MiB parts) |
| `cloud-deploy.yml` | push to main touching server/protocol/Cargo + manual | deploys Worker `batna-cloud` |
| `release.yml` | manual only | alpha/beta/stable release (§ 6) |
| `content-feed.yml` | push to main touching `content/**` + manual (dry run option) | content-only update on the stable, beta and alpha feeds, built with the released app's tools (study-libs `content-feed`; `docs/RELEASE.md` §5); a red run on main opens an alert issue |
| `audit.yml` | weekly (Mon 05:17 UTC) + manual, **never on PRs** | `cargo audit` against RustSec (audit F23). A finding → fix in its own PR. |

Failure alerts: CI, both deploys, coverage, Mac, advisories, the content
feed, both browser checks and the WebView regression end with an `Alert if
main breaks` job (study-libs `failure-alert`, given `needs-json: ${{
toJSON(needs) }}`): when the workflow fails on main it opens one
"<workflow> failed on main" issue (or comments on it), and the next pass
closes it. Any needed job that did not pass or skip counts as a failure, a
Mac job no runner picked up included, and so does a scheduled run that ended
cancelled (2026-12-24); pull requests, cancelled push runs and runs started
by hand are left alone. It is a job inside each workflow, not a separate `workflow_run`
workflow, so the Actions list shows real runs only (2026-12-12). A new
workflow that nobody watches gets the same last job.

Advisory output (big Rust files) goes in the job summary, not in warning
annotations, so a yellow annotation means something to act on. Actions are
pinned by commit on Node 24 versions (`actions/upload-artifact` v7,
`download-artifact` v8, `cache` v6, `setup-gradle` v6 with
`cache-provider: basic`, the open-source cache).

Gotcha: `cloud-deploy.yml` finishes **green but skipped** when
`CLOUDFLARE_API_TOKEN` is missing. Check that the step "Deploy" succeeded.

## 5. Merge routine

1. Branch from `origin/main`; PR with base `main`.
2. Add `changes/<topic>.yaml` (every PR; CI fails without one):
   `- {kind: new|improved|fixed, ar_eg: "...", en: "...", scope: hb, open: hb.L16.lesson1}`,
   one line per change Mohamed can see, max 160 chars per text, quote lines
   containing `:`. Give a `scope` (course id or app area) whenever you can, and
   an `open` (lesson, lecture or screen) when the line is about one; the
   What's new sheet groups by scope and opens the target (RELEASE.md §5).
   Housekeeping PRs add a file holding `[]`.
3. Update this file if behaviour, process, commands or state changed.
4. Before merging: merge latest `origin/main` into the branch, run the checks,
   wait for green CI on that commit, then **squash-merge yourself**.
   It's fine to merge when CI is green and only slightly behind main with no
   overlap. Never force-push `main`. If main is red, look for an open fix PR first.
   Since 2026-11-21 (Mohamed) `main` requires the two PR checks,
   «fmt, clippy, tests, content» and «Android arm64 compiles» (not strict:
   the branch need not be up to date), and the repo allows auto-merge, so
   `gh pr merge <n> --auto --squash --delete-branch` merges the PR once both
   pass. Admins could bypass the checks; don't.
5. A session may only push its own designated branch; deleting other
   branches returns 403.

## 6. Releases and updates

- **One release flow (Mohamed, 2026-11-26):** Batna, Kabar and Steps run Release the same way: a run publishes; tick "Dry run" to only build and sign the APK and Batna.app.
- **Numbering (Mohamed, 2026-11-08):** calendar versions `YEAR.MONTH.N`
  (`2026.11.1` = first release of November 2026) and one build number for
  every build, preview or release (commits on `main`). Android versionCode
  = 20000000 + build; Mac CFBundleVersion = build. Release tags `v<version>`
  (the old ones are `batna-v1.0.0-alpha.1…3`). `scripts/version.sh` works it
  out; `Cargo.toml` keeps `2026.11.0` and is never bumped by hand. Details:
  `docs/RELEASE.md` §1.
- Channels: `batna-preview` (CI, by hand only since 2026-12-07), `batna-alpha`, `batna-beta`,
  `batna-stable` (feed tags: never rename, installed apps read them).
- **New content needs no release (Mohamed, 2026-12-07):** after a merge that
  changes `content/`, `content-feed.yml` publishes a content-only feed on
  stable, beta and alpha (the released app's tools build the pack, the app
  files are carried over, «الجديد في الدروس» lists the changed lessons). Only
  app code needs a release. `docs/RELEASE.md` §5.
- **Beta is published since 2026-11-21** (`v2026.11.19`, Mohamed: «طلع
  بيتا»); a beta release also updates the alpha feed. **Stable is published
  since 2026-12-02** (`v2026.12.3`; each app now releases on stable as soon
  as its work merges, Mohamed 2026-12-02). A 404 feed is
  `Failure::NotPublished`, not a network failure: picking a channel probes
  its `update.json` first and a 404 refuses the pick (`Status::unpublished`,
  a note under the picker); a device already on an empty channel sees
  `NOT_PUBLISHED` with «ارجع لألفا» (`Act::FollowAlpha`). Offline, the pick
  goes through as before. Issue #1351.
- **Alpha or beta only when Mohamed says so** («طلّع ألفا» / «طلّع بيتا»).
  Steps: Actions › Release › Run workflow (channel alpha or beta); no bump
  PR.
  It builds the content pack, release APK (Linux), Batna.app (macOS), signs
  the feed and publishes. Then verify `update.json` with
  `batna-tools update verify` against `crates/app/update-key.pub`.
- Preview builds are signed with the release keys too, so any build can switch
  channel in Settings › Updates.
- Over-the-air: signed `update.json` (+ `.sig`) per channel; separate signed
  **content pack** so content/CSS changes reach devices without reinstalling
  (CI skips the APK when only content/changes/docs/CSS changed). Details:
  [RELEASE.md](RELEASE.md), [COMPATIBILITY.md](COMPATIBILITY.md).
- What's new comes from `changes/*.yaml` (Morphe-style sheet before/after an update).
  A long release groups by course (`scope`), and a line with `open` opens its
  lesson, lecture or screen (#1340). A digest line, a box of finished lessons
  the release changed, and a search/filter over the changelog sit on top
  (`crates/app/src/update/groups.rs`, `filter.rs`).
- A check shows the app's answer as soon as the feed is read; a newer
  content pack downloads after it (Settings shows «بيجيب الدروس…»), then an
  automatic build download. Every update request fails after 20 s without
  progress (lookup, connect, each read), so a connection Android cut while
  the phone was locked doesn't hold the check for minutes.
- One function says what each update phase shows (`update/stage.rs`:
  headline, detail, hint, manual steps, buttons); Settings › Updates, the
  Today banner and the "what's new" sheet all render it, so a failure can't
  hide in one of them again (#1338). A failed download/install keeps its
  banner (until «بعدين») and opens the sheet in offer mode.
- The sheet's offer mode swaps its body by step (#1339): notes while
  available/ready, then a step view (ring + MB while downloading, installing,
  done, failed, permission) with the notes behind «إيه الجديد فيها؟»; the
  footer always shows the step. A download button carries the size. On a
  metered network a manual download asks first (`stage::MeteredConfirm`,
  mounted once in the shell); «استنى الواي فاي» sets `prefs.wifi_download`
  and the next unmetered `step` downloads it, in any mode.
- The content pack also ships in two parts (#1354, RELEASE.md § Content
  packs): text (~7 MB) and pictures (~16 MB). A device downloads the text,
  reuses its kept pictures part when the hash is the same, and takes the
  joined result only if it hashes to the signed full pack; otherwise it
  downloads the full pack. Older apps fetch the full pack as before.
- The content pack has its own lock (`Updater::content_job`), apart from the
  check/download/install lock (`job`): a tap on «نزّلها» or «ثبّتها» waits
  for a running job instead of being dropped, and never waits for the pack.
- Offline at a check: the loop looks again at its next half-hourly step
  (`RETRY_OFFLINE`), not six hours later, and in automatic mode on Wi-Fi a
  download the network cut resumes at the next step. Every content and
  update file is written to `<name>.part`, flushed (`sync_all`) and then
  renamed (`write_whole`). A pack found torn or missing on disk at start is
  dropped for that start but not refused, so the next check fetches it
  again; only a pack that fails to open or stops Batna starting is refused.

### Secrets (names only, values never in git)

| Where | Name | What |
|---|---|---|
| GitHub Actions | `BATNA_UPDATE_SECRET` | Ed25519 feed signing key |
| | `BATNA_ANDROID_KEYSTORE`, `BATNA_ANDROID_KEYSTORE_PASSWORD` | APK release keystore |
| | `BATNA_MAC_CERT_P12`, `BATNA_MAC_CERT_PASSWORD` | self-signed "Batna Code Signing" identity |
| | `BATNA_GOOGLE_CLIENT_SECRET` | Google Desktop client secret (one shared value with Kabar) |
| | `CLOUDFLARE_API_TOKEN` | deploys batna-cloud and batna-web |
| | `BATNA_ALLOWED_EMAILS` | who may sign in to Batna Cloud |
| Mac Keychain | `batna-update`, `batna-android`, `batna-codesign` | originals, made by `scripts/release-secrets.sh` (also `~/.batna/`) |
| Mac `.env` | `BATNA_CLOUD_URL`, `BATNA_GOOGLE_CLIENT_ID`, `BATNA_GOOGLE_CLIENT_SECRET` | local builds |
| Worker | `ALLOWED_EMAILS`, `TOKEN_SIGNING_KEY` | set by the deploy workflow |
| Content environment | `BATNA_VERDICTS_KEY` | verdicts read key from Settings › Sync, for `batna-tools verdicts --cloud` (reads his ✓ ✎ ✗ marks only) |
| | `BATNA_ALLAM_KEY` | opens Dr. Allam's sealed course in `content/allam/` (key id `148444bd`); Mohamed keeps it, not in CI (docs/ALLAM.md) |

Public (not secret): Google client ids in `crates/server/wrangler.toml`
(`GOOGLE_CLIENT_IDS`, Desktop + "Batna web"), `WEB_ORIGINS`.

### Live URLs

| What | URL |
|---|---|
| Batna Cloud (sync) | https://batna-cloud.hamorefaat85.workers.dev |
| Batna web | https://batna-web.hamorefaat85.workers.dev |
| Releases | https://github.com/MohamedRef/Batna-app/releases |

Sign-in: Google (Desktop client, PKCE loopback; web redirect client) **or
username + password** (Argon2id on device, `Login` DO; changing
`PASSWORD_PARAMS` or the salt prefix invalidates every password). "Not my
device" sign-in wipes the study DB on sign-out. On macOS the session lives in
`<data dir>/cloud-session.json`, not the Keychain (self-signed apps re-prompt).
[CLOUD.md](CLOUD.md) § 4.1.

## 7. Content

### Courses

The MSc has 20 courses ([courses/COURSES.md](courses/COURSES.md),
`content/program.yaml`). Content exists for 9, from the Alexandria Faculty of
Medicine "Internal Medicine Postgraduate Lectures" (2025) and research slides:

| Course id | Course | Source | Lectures in `content/<id>/` |
|---|---|---|--:|
| `hb` | Hepatology (book ch. 1) | part 1 | 20 |
| `git` | Gastroenterology (ch. 2) | part 1 | 11 |
| `rheum` | Rheumatology & Immunology (ch. 3) | part 2 | 21 |
| `hem` | Hematology (ch. 4) | part 2 | 12 |
| `endo` | Endocrinology (ch. 5) | part 3 | 7 |
| `dm` | Diabetes, Metabolism, Lipids (ch. 6) | part 3 | 23 |
| `geri` | Geriatrics (ch. 7) | part 4 | 13 |
| `neph` | Nephrology (ch. 8) | part 5 | 14 |
| `res` | Basics of Research | slide decks (21 lectures 3 Oct–12 Dec 2026) | 20 (L01–L20) |

Semester 1 = `res`, `hem`, `hb`. Not started (no material yet): `cvs`,
`chest`, `neuro`, `trop`, `img`, `bioch`, `phys`, `path`, `clinpath`,
`pharm`, `micro`. Never rename `hb.*` ids (they are synced review keys);
ids are never reused or renumbered (retired ids in `content/ids-retired.txt`).
No bare "L03" codes in the UI: always course + number/title.

Files: `content/<course>/LNN.yaml` (`batna.content/v1` items: card, cloze,
mcq, enumerate, case, table, order, calc, essay),
`content/lessons/<course>/LNN.yaml` (`batna.lesson/v1` interactive Arabic
lessons), `content/book-refs/<course>/` (page chips), `content/glossary.yaml`
(abbreviations), `content/calc-quotes.yaml`, `content/approved.txt`.
How to write: [CONTENT.md](CONTENT.md), [LESSONS.md](LESSONS.md),
[AUTHORING.md](AUTHORING.md), [SPLIT.md](SPLIT.md) (original thread rules;
quote cap there is outdated), course briefs in [courses/](courses/).

### Content rules (Mohamed's decisions; all still in force)

1. **The book's answer is the exam answer.** Guideline differences go in
   `update:` with guideline name + year, never as silent changes.
2. **Every item ships `status: unverified`.** Only Mohamed approves, through
   his in-app export → `content/approved.txt`.
3. **The textbook never goes in git**: no PDF, no extracted text
   (`check-tracked-files.sh` blocks `*.pdf` and any `book/` path). Items
   paraphrase and cite `src.page` (printed page of that chapter).
4. **Quotes: no length cap.** `src.quote` is the page's own words: the full
   paragraph/bullet that proves the fact. Tables are drawn as real tables;
   any mnemonic gets its breakdown in a small table under it; abbreviations
   are spelled in full the first time with the short form in brackets. No
   «من الكتاب بالنص» label.
5. **Abbreviations**: `batna-tools validate` fails on any lesson word with
   ≥2 capitals not in `content/glossary.yaml`. Add a `kind: abbr` entry
   (likeliest meaning first), a `course:` sense when the meaning differs per
   course, or put it in `plain:` if it is not an abbreviation. Per-course
   «قاموس الاختصارات» page + «اختصارات N» chip on lesson steps.
6. **تحشيشة (enumerate hooks)**: every `enumerate` item has a `hook`, an
   Egyptian-Arabic mnemonic, plain text, no extra facts; write ranges in
   Arabic words ("من 2 لـ 3") so RTL doesn't flip them. All 1,927 lists in 9
   courses are done; new enumerates need one. Combined file for Mohamed:
   `python3 -I scripts/content-tools/tahshishat-gen.py <repo> <out-prefix>`.
   A lesson step that teaches a list with a تحشيشة lists it in `remind:` so it
   shows again there (from another lesson too, with a link back).
7. **Calculators** must rest on cited original papers/guidelines. Every
   result band states what it means, the **next step** and the **DD**
   (`GUIDES` per module; app test `every_result_has_a_next_step` blocks a band
   without a guide, and core `every_clinical_band_has_a_next_step_and_a_differential`
   plus app `every_clinical_result_has_a_differential` block an empty next step
   or DD on any non-research band; a research band's DD is "what else could
   explain it", headed «ممكن يكون إيه تاني»). Where the book's rule is
   clinically dangerous, the band follows the source criteria and a note gives
   the book's wording (Runyon 2-of-3 secondary peritonitis; Atlanta organ
   failure = modified Marshall ≥ 2); where a guideline gives a different band
   for the same value (FIB-4 at 65 or over, BCLC single nodule > 5 cm) the band
   uses it and says so. A guide names only scores Batna has, or marks one
   "(not in Batna)". A calculator the book does not print (Maddrey, GAHS,
   Lille) shows its original paper where the page chip would be. Normal ranges in `calc::normals` (book first, then NBME
   lab values April 2026). Every cited page has its book quote
   (`content/calc-quotes.yaml`). Each calculator needs an Arabic blurb in
   `i18n::calc`. Always call `spec.run`, never `(spec.compute)`. Regenerate
   [CALCULATORS.md](CALCULATORS.md) after adding one.
8. **Lab values** in lessons/cards show a normal-range chip (`batna_core::labs::LABS`).
9. **Images**: no generated images. Crops of the book's own figures
   (`book: true`, page cited) or open-licence images with credit, in
   `content/lessons/img/`, small WebP. Code-drawn SVG where clearer.
   **Every figure of the book goes in its lesson** (Mohamed, 2026-11-14,
   #983): at its page, right after the step that refers to it, explained in
   the lesson's context; inventoried per lecture in
   `content/book-figures/<course>/LNN.yaml` and checked by `validate`
   (LESSONS.md rule 10 and § Book figures). All nine courses, Hematology and
   Hepatology first, one PR per lecture; `batna-tools figures` prints the
   progress table kept on #983. Done for all 141 lectures on 2026-11-14:
   930 figures shown, 1,415 skipped with reasons. A new or rewritten
   lecture needs its inventory before `validate` counts it done.
10. **Arabic number agreement** in UI: 1 singular, 2 dual, 3–10 plural,
    0 and 11+ singular. Use `i18n::count::count(n, &NOUN)` / `count_text` /
    `word`; never `format!("{n} درس")`.
11. **No dead UI**: anything that looks like a card/tile/row/chip opens what
    it shows (`.tap` classes; `dead_ends.rs` test lists tappable classes).
12. YAML gotchas: unquoted flow lists split on commas (quote options); quote
    titles containing `: `; deleting an item also removes it from lesson
    `practice` lists.
13. No real patient data to any AI engine; tests never call live APIs.
14. **Lesson count follows the lecture** (Mohamed, 2026-11-13, #828): about
    one lesson per four book pages with cards, at most about 25 cards and two
    book topics per lesson, each still 6–10 minutes and 8–16 steps
    ([LESSONS.md](LESSONS.md) rule 8). Lesson order stays as it is. A page
    with nothing to teach goes in `content/lesson-skips.yaml` with a reason
    (default until he says otherwise), not a filler step. Hepatology is the
    depth bar (#827); additions are labelled as not from the book. Width
    counts the pages a lesson's steps cite, not its `pages` span; research
    lessons count slides, up to 16. A lesson wide on purpose is listed with
    its reason in `content/lesson-wide.yaml` (#828).
15. **The key is not the longest option** (Mohamed, 2026-11-13, #816; every
    question with options since #1349). Test-wise learners pick the longest
    option, so in authored MCQs, case steps, lesson checks and lesson
    mini-case steps give the wrong options the key's shape and length (a dose
    and interval on every drug, a reason on every action) or trim the key,
    without making them less wrong. `batna-tools cue` lists the share per kind
    and lecture (`--kind mcq|case|check|lesson-case`, `--list <lecture>` names
    each cued question); `validate` prints each kind's share and its five
    highest lectures; the test `every_kind_stays_under_its_ceiling`
    (`crates/tools/src/cue.rs`) fails above `Kind::ceiling`, which each
    rewrite PR lowers, never raises. Options printed in a source
    (`book-question`, `slide-question`, `past-paper`, `lecture-quiz`) stay as
    printed and are not counted. Nor is a lesson check or mini-case step
    that asks one of its lecture's printed questions (#1402): it keeps the
    item's options (all of them, or all but one; order, case, spacing and a
    final full stop aside), and `cue` leaves it out like the item.
    A second count, the long pair (#1366): two options that both stand out
    by length with the key one of them. Lengthening one wrong option per
    question passes the first count and keeps the cue, so rewrite every
    wrong option of a question. `batna-tools cue` prints it per kind;
    `the_long_pair_stays_under_its_ceiling` fails above `Kind::pair_ceiling`
    (2026-11-19: MCQs 1.1%, case steps 0.0%, lesson checks 1.3%, lesson
    mini-cases 0.0%). 2026-12-24 (critic BC-2): the last 63 MCQs in hb, neph, dm, git and
    hem whose key was clearly the longest were rewritten; authored MCQs 8.9%
    → 7.6%, `Kind::Mcq` ceiling 25 → 9. All four kinds are done for the nine courses (#1366).
    A third count, the single stand-out (#1377): where exactly one option is
    clearly longest (at least 25% and `PAIR_MARGIN` characters longer than
    the next), how often picking it wins against guessing on those same
    questions. `cue` prints it per kind; `stand_out_choice_does_not_beat_chance_by_over_five_points`
    fails when it beats chance by more than five points (2026-12-03: MCQs
    15.5% vs 22.1%, case steps 15.2% vs 25.0%, lesson checks 23.7% vs
    25.2%, lesson mini-cases 21.4% vs 26.1%).
    What is left (25 MCQs, 20 lesson checks) repeats a
    question, a list or example titles the book prints, so it stays as
    printed. A weaker, separate signal is still open: where one option alone
    stands out as the longest, it is the key in 32% of MCQs and 29% of
    lesson checks (chance 22% and 25%); case steps and mini-cases sit at
    chance.
16. **NNT and NNH are rounded up** to the next whole patient (Mohamed,
    2026-12-02), in every course and in the `nnt` calculator. Where a slide
    prints a truncated value (res.L19 slides 101-103: 3, 5, 6), the item
    keys the rounded-up value (4, 6, 7) and notes the slide's number.
17. **Off-lecture revision questions** (2026-12-24): a revision MCQ on a
    topic no lecture slide covers (lead-time and length-time bias, the 3 Rs,
    animal handling) is added to the nearest lecture, cites the nearest
    slide as `src`, carries tags `revision, off-book` and an `update:` whose
    `ref` names the revision deck and slide.
18. **Duplicate questions share one review: `same_as`** (Mohamed,
    2026-12-02). Both items stay in their lectures; `same_as: <id>` on one
    makes an answer to either count for both (docs/CONTENT.md § Duplicates).
    The log stays append-only: the shared schedule is derived at replay.
    `validate` refuses unknown ids, self-links, chains or cycles and kind
    mismatches.

## 8. Sources outside git (important)

The book PDFs, their extracted page text and page images are copyrighted and
**must never be committed**. They lived in the old project's shared folder
`/mnt/project-files/medstudy/` (about 880 MB):

| Path (under `medstudy/`) | What |
|---|---|
| `book/internal-medicine-pg-part1.pdf` … `part5-nephrology.pdf` | the five textbook PDFs |
| `book/LNN.txt` | hepatology text by printed page (printed p = PDF p + 4) |
| `courses/<id>/text/LNN.txt` | other courses: `=== book page N (PDF page M) ===` blocks + tesseract OCR of image pages |
| `courses/<id>/img/pNNN.jpg` | page images at 200 dpi |
| `courses/res/slides/*.pdf` | research slide decks (`src.page` = slide number). A lecture taught as several decks is one merged PDF (`res-L09.pdf` = budget 1–14 + ethics 15–85 + plagiarism 86–141; `res-L13.pdf` = writing a paper 1–53 + Vancouver 54–120; `res-L08.pdf` = problems 1–63 + Dr Sahar's full revision deck 64–183, the file she sent when the revision video lost its screen sharing); the original files are in `slides/originals/` |
| `../Lecture N ….pdf`, `../Dr Sahar Revision.pdf`, `../Revision Dr Eman Anwar.pdf`, `../Biostatistics Revision.pdf`, `../Revision Dr Heba.pdf` (project-folder root) | enriched lecture copies: frames of the recorded lecture (video slide numbering, not the deck's), then Arabic study notes of what the lecturer said (text layer: `pdftotext` + NFKC). Facts only said in the talk cite the slide being discussed and carry the tag `lecturer`; revision questions carry `revision` |
| `anki/batna.apkg` | the latest Anki export |
| `book-issues.md` | errors found in the book |

**Backup: the private repo `MohamedRef/Batna-sources`** (since 2026-11-05)
holds this whole folder at its root (PDFs, extracted text, page images,
briefs, `book-issues.md`), plus **every other file of the old project folder**
under `project-files/` (screenshots, art, audits, tahshishat exports, uploads;
files over 100 MB split in `project-files/big/`) and the project's memory
notes under `project-memory/`. About 2.5 GB; see its README. **Never copy anything from it into Batna-app**
(public). Clone it and set `BATNA_SOURCES=<clone>` for the content scripts.
When new books, slides or extracted text arrive, commit them there too. If it
is ever gone, rebuild the text from the PDFs: `pdftotext -layout -f M -l M` per page
into the format above, `pdftoppm -r 200 -jpeg` for images, `tesseract` for
image-only pages. Content scripts take the folder from `BATNA_SOURCES`
(default `/mnt/project-files/medstudy`): see
[scripts/content-tools/README.md](../scripts/content-tools/README.md).

**Dr. Mahmoud Allam's revision course** (24 days, 101 YouTube videos, Egyptian
Arabic; Mohamed's transcripts, 2026-11-21) is the one source kept **inside**
Batna-app, sealed: `content/allam/` holds the 86 lessons, the 101 subtitle files,
the index and the per-lesson notes on where he differs from the book, encrypted with Mohamed's key, as Steps keeps its VQ bank.
`batna-tools allam open DIR` with `BATNA_ALLAM_KEY` opens them outside the repo
([docs/ALLAM.md](ALLAM.md)). Lessons link to the second where he explains them and
quote none of his words.

## 9. Testing

- ~95% line coverage (floor 94, ratchet = one point under main). Run
  `just coverage` before merging a PR that adds code.
- Tests never use the real profile (#1378): under `cfg(test)`,
  `prefs::data_dir()` is a scratch folder of the test process unless
  `BATNA_DATA_DIR` points elsewhere. Before, `cargo test` on the Mac read and
  wrote the installed app's folder (`~/Library/Application Support/app.batna`:
  its `device-prefs.txt` and the packs in `updates/`) and failed six tests
  there. Code that reaches another real folder (Downloads, Anki) needs a test
  override too (`store::paths::export_to_for_test`).
- Harnesses: FakeCloud sync harness + workerd e2e; click-through DOM tests
  (`testdom.rs`, `test_dom.rs`, `tap_dom.rs`, `testing.rs`; merging them is
  open work); Playwright browser checks in `crates/app/tests/*.cjs`.
- Android Back: the shared `study-shell` controller keeps one history trap; `BackKey.kt` routes
  the Back key through the page («every Back = one step; exit only from
  Today»). Tests must use `history.system()`, not `history.back()`.
- Android crash reports start from Settings › Your data › diagnostics
  (WebViewGuard records renderer loss and exit reasons).
- Journey test (audit F23): `store/backend/journey_tests.rs` runs first
  launch → grade → restart → restore → two-device sync on one review state.
  What only a device can show (process death, TalkBack, 200% text…) is the
  manual matrix in `docs/NATIVE_QA.md`; record runs there against their
  exact commit.
- Shared plumbing with Kabar: `docs/INFRA_PARITY.md` (audit F24, same file
  in both repos). A fix there says in its PR whether Kabar needs it too.

## 10. Feature notes (what exists, where, and why)

- Today opens the first unfinished scheduled lesson from the same agenda it displays. When cards are ready, the shared study-start row puts the timed card session beside the lesson and keeps both routes independent.
- 2026-11-26. The full-month study calendar groups scheduled lessons under linked curriculum headings. Both calendar and agenda route each heading to its course or unit and each lesson to its player.

Durable notes on recent features, distilled from the PRs of 2026-11-07/08.
Add a bullet here when a PR adds something a later agent must know.

### Lessons

- **Study timer** (2026-12-07, Mohamed): a quiet timer in the lesson bar
  (shared `study_ui::StudyTimer`, study-libs #66; `learn/timer.rs`). A thin
  ring fills toward the planner's `daily_minutes` (the agenda's goal), with
  today's minutes and «فاضل N» beside it; in a narrow bar (`.ls-bar` is the
  `study-bar` container) the minutes sit inside the ring, and in focus mode
  the ring is alone. A press opens a popover card (this lesson, today, goal,
  left) with «اخفي العدّاد»; hidden, a small clock stays. Today = answer time
  in the review log + active lesson-page time, one synced setting per device
  (`study_time.<device>`, `DayTime`; try-it answers come off it, the log has
  them). The page script counts only visible, focused time with input in the
  last 3 minutes; going idle keeps the first minute. Hidden is the synced
  `study_timer` setting.

- **Study time dashboard** (2026-12-07, Mohamed): Stats opens on «وقتي»
  (shared `study_ui::TimeDashboard` + `study_ui::time_stats`, study-libs #68;
  `stats/time.rs`). Lesson-page time is kept per lesson and local hour, one
  synced setting per device and study day (`study_log.<device>.<day>`, a
  `DayLog`; the old `study_time.<device>` today total is carried over once;
  time not yet written when the study day rolls over at 4 am is written to
  its own day's record first, 2026-12-24);
  answers come from the review log (`history()`, a reset's older answers
  too; the lesson timer counts the same answers, 2026-12-30). One answer
  counts at most 20 minutes (`time_stats::answer_ms`: a card left open over
  lunch is not an hour), and minutes are whole minutes on the timer and the
  dashboard alike (study-libs #79). Tiles open what they show (today → Today, goal days → the plan,
  streak → the calendar, total → the day chart), a bar or calendar cell
  opens that day's panel, courses open to lectures. Goal streak: one rest
  day a week keeps it, today never breaks it, a broken streak is never
  shown. Progress' minutes and study days count lesson time, and its
  activity card opens «وقتي». Screenshots: `BATNA_STATS_DEMO=1
  APP_BROWSER_FIXTURES=<dir> cargo test -p batna-app --no-default-features
  export_time_fixture -- --ignored`.
  The daily goal (`PlanSettings::daily_minutes`, «هدفك اليومي», default 60)
  is set on the agenda, and on its own card at the top of the planner when
  there is no agenda (no exam day yet, or every exam past), so the goal tile
  always leads to it (UX round 2026-12-24). The week and month spans are the
  last 7 and 30 days and say so («7 أيام», «30 يوم»); time with no lesson is
  a plain row (study-libs #75).

- The reader header shows the lesson's position in its lecture. Its switch
  displays completed versus assigned lessons from the same agenda as Today.
  The exercise step meter stays independent. Mixed-direction explanation
  paragraphs have explicit direction and keep the user's line-spacing setting.

- The Lessons index uses the shared `study_ui` curriculum tree. A course opens
  its lectures in place and each lecture opens its own lessons. A lesson's
  printed page or slide range is beside its title. Lesson rows open the player
  and the lecture page stays available as a separate action. Depth reads from
  one accent rail, not stacked fills: courses are large rows over a hairline,
  the open lecture has an accent bar, and lessons hang on a line with a node
  coloured by the row's `data-state` (done green, current/next accent, new a ring).
  Each lecture shows its book-order number in a small round badge, and the open course and lecture
  show a `CurriculumProgress` bar (done of total lessons and a percentage).
- Opening a lesson or changing step focuses its active card. Short cards centre between the sticky controls and tall cards open at the heading.
- The book page sheet expands referenced lesson steps in place as read-only previews, preserving the active attempt and answer lock.

- **Video links** (2026-11-21): a lesson's optional `videos:` list
  (`batna_core::lesson::Video`: YouTube id, start second, label, who) shows
  inside a collapsed «مقاطع الشرح» list with the clip count in the player header (`learn/player.rs` `VideoLink`, class
  `ls-video`). Each opens `https://youtu.be/<id>?t=<at>` through
  `cloud::open_url`. The links point into Dr. Allam's revision course,
  mapped by hand from his sealed transcripts (docs/ALLAM.md). Rules:
  [LESSONS.md](LESSONS.md) § Videos.
- **Lecturer notes** (2026-11-21): a step's optional `lecturer:` list
  (`LecturerNote`: tone + text) shows under the step as asides
  (`.ls-lecturer`), held like the book quote: under a question, a reveal or
  a table with hidden cells only once answered or opened
  (`player::lecturer_shown`). Dr. Allam's explanation goes in this way, not as
  new steps, because his notes and weak-fact marks (`<lesson>#<k>`) and the
  book-ref locks (`<lesson>#N`) are keyed by step position. Pack schema 6
  (videos and lecturer notes).
- **Focus layout** (#767, replaces #739's two-pane grid): from 840px up the
  player is one centred column (40rem; 44rem with 1.125rem text from
  1200px, ≈ 60–75 characters a line), short steps centred vertically and tall
  steps aligned below the toolbar on entry, the lesson name a muted header above the card, Back/Next following
  the card (sticky while a long step scrolls). Phones keep the bottom nav.
  `crates/app/src/learn/learn.css`; `screens-browser.cjs` asserts it at
  840/1280/1600px. Research basis: [LESSONS.md](LESSONS.md) § Reading layout.
- **Book map on lesson search rows** (#830): each search result has a third
  line with the page range (`BookPages`, «سلايد» for slide courses) and the
  lecture's `topics` titles for the lesson's topics (`learn::section_titles`),
  one clipped line in list view, hidden in compact view; the player header
  shows the same range beside the lecture title.
- **Book page → lesson step** (#831): the page sheet lists the lesson
  steps citing the page in that book («الشرح في الدروس», rows «<lesson> ·
  خطوة N», `pagesheet::explain::explains`) or says none does. A row expands a read-only preview
  in the same sheet and a second tap folds it. «اشرحهولي» opens at the first
  step citing the card's `src.page` (`learn::step_on_page`). The lecture page
  has a collapsible «بترتيب الكتاب» outline (`lecture/outline.rs`): one row per
  page with the section (majority topic of its cards), the steps and the card
  count; a row opens the page sheet.
- **«صفحة» is the book's word** (#832): the lesson's flip view is «تقليب»
  and counts «خطوة 3 من 12» like the steps view; «صفحة»/«ص» only ever mean a
  book page.
- **Reading settings** («Aa» in the lesson bar, and Settings › Look; adapted
  from Steps-app main: `crates/app/src/learn/reading.rs`): text size
  (×0.9/1/1.15/1.3 on step text only, the bar and buttons stay), line spacing
  (×0.86/1/1.2) and line width (Narrow 34/37rem, Book = the focus column
  40/44rem, Wide 52/60rem; 840px and up only, phones are always full width).
  Device-local in `device-prefs.txt` (`read_size`, `read_spacing`,
  `read_width`; older files load the defaults), never synced. The popover sits
  over the step so the text never jumps; while open, «Aa» is the Escape/Back
  target. `data-read-*` on `.ls-player`, rules in `learn/reading.css`; tests
  `reading_choices_restyle_the_lesson_and_close_before_the_lesson`.
- **Text by importance**: `==key==` is a pill in `--mark`/`--mark-ink`, true
  yellow `#ffd43b` on Paper/Night/Black/Night shift (Mohamed's pick; he
  rejected a gold highlighter band), teal on Study themes; test
  `the_key_term_pill_stands_out`. Headings and `**terms**` use full `--text`;
  body text is `--text` softened 16% toward the card; meta stays muted.
- **Study themes** (`batna_core::theme`): `study` (warm off-white, charcoal
  text), `study-dim` (warm graphite, parchment text), `system-study`.
  AA-tested; `study_themes_are_calm` keeps contrast 7–15:1, no pure
  white/black.
- **Own highlights** (#770): select words in the open step → a bar
  (`learn/highlight.js`) with 5 colours, fill/underline, pill/rectangle; tap a
  highlight to edit or remove it; style is remembered per device
  (localStorage). Each highlight is one synced setting
  `hl.<lesson>.<id>` = `batna_core::highlight::Saved` (or `{"gone":true}`),
  so no new sync table. Anchored by quote + 32 chars of context + position
  (`highlight::locate`, mirrored in JS). Shapes are drawn in a `.uhl-layer`
  under the text (`[data-uhl-host]`), never by editing Dioxus nodes; fill text
  darkens via `::highlight(uhl-ink)`. Tests: `learn::highlight`,
  `batna_core::highlight`, `crates/app/tests/highlight-browser.cjs`.
- **Repeated topics remind their تحشيشة** (#771, Mohamed's ask from the ACLF
  card): steps take `remind: [<item id> | <lesson id>:<WORD>]`; the player
  (`learn/remind.rs`) shows each in a dotted box, with «📖 من درس …» opening
  the teaching lesson. 791 reminders on 689 steps in 126 lesson files (script
  match ≥80% of an enumerate's points or ≥70% of a mnemonic's letters, every
  off-topic match dropped by hand, plus 13 cross-lecture twins). Question,
  reveal and hidden-cell steps never get one. `pack::SCHEMA` = 3, so this
  needs an app build, not a content-only update. Checks:
  `lesson::remind_problems` and `batna-tools validate`
  (`lessons::remind_targets`). Rule: [LESSONS.md](LESSONS.md) rule 13.
- **Marks on a picture** (#984, for #983's rule that the book's pictures
  are explained in the lesson): an image figure takes up to 8 `marks:`
  (`{ at: [x, y], label, kind?, size? }`, `at` as 0–1 fractions from the
  picture's top left; kinds point, arrow, box, bracket; box and bracket need
  `size`). `learn/steps/marks.rs` draws them over the picture in the accent
  colour, numbered, positioned in percentages of the picture's own box so
  they stay put at every width and in the zoomed viewer, and lists the
  English labels under it in a named list. «ورّيني العلامات» (48dp, key `M`,
  also in the viewer bar) shows and hides them; they start hidden when the
  next step is a question (`Lesson::marks_start_shown`). Checks:
  `lesson::mark_problems` (at most 8, `at` and the area inside 0–1, a plain
  label, size only and always on box/bracket, image figures only); labels go
  through the abbreviation rule via `Step::shown_text`. `pack::SCHEMA` = 4,
  so content with marks needs an app build. Browser check:
  `crates/app/tests/marks-browser.cjs`. How to write them:
  [LESSONS.md](LESSONS.md) § Marks on a picture.
- **Pictures on cards, questions and cases** (#1154): a `card`, `mcq` or
  `case` item may carry `image: { file, book: true }` and optional `marks:`
  (same shape as a lesson figure's). The file must be one of the same
  lecture's lesson figures (no new crops): the pack carries the bytes once,
  in the lesson, and `Library::item_picture` fills the item's copy at show
  time. `learn::ItemPicture` shows it above the question in study, the bank,
  cases and oral mode, zoomable like a lesson figure, with its marks hidden
  until the answer is out (a case: after its first step). The bank has an
  «اللي فيها صورة بس» filter (`exam::Filter::pictures`); the Anki export puts
  the picture at the top of each of the item's notes and in the collection's
  media (`batna_anki::Options::pictures`, `media_name`). Checks:
  `validate::item_picture_problems` (kinds, book figure, file type, marks)
  and `lesson::validate` (file is a lesson figure of the lecture).
  `pack::SCHEMA` = 5. Browser fixture `study-item-card-picture` appears once
  a picture card exists. How to write them: [CONTENT.md](CONTENT.md).
- Lesson checks and mini-case parts order their options like the bank
  (`learn/steps/choices.rs` → `exam::option_order`: uniform, numeric
  options smallest first, "None of the above" and the like in the book's
  order). Order, match and sort steps keep the order-puzzle shuffle
  (`order::grade::shuffled`), which keeps items off their own place; on
  options it put a key written first at A one time in nine (#1397).

### Study sessions

- **A new paper never closes one on hand without asking** (2026-12-26,
  `bank/waiting.rs`). `bank::start` (search, mistakes retest, the planner's
  lesson quiz, setup Start, retry wrong) holds the new paper in `WAITING`
  when a paper is left (paused) or running with an answer, a draft or a move;
  the Bank shows «عندك أسئلة لسه شغّالة» with keep (resumes a left paper) or
  start (a timed paper is handed in as it stands, a tutor set ends). An
  untouched paper is replaced without asking. Once the paper on hand ends some
  other way (submitted, a tutor set left) the card goes (`waiting::settle`),
  and a left timed paper never answered is dropped, not saved as a 0 / N
  paper in the history (2026-12-30). Study's own «study these»
  already asked (`PENDING`, #319).

- **`same_as` twins are one review** (2026-12-24). `Scheduler::twins`
  (`study_review::same_as::Twins`, built from the catalog in
  `ReviewBackend::reload`) replays every answer to a linked item under the
  group's key and copies that state to each member; `step` does the same, so
  it still equals a full replay. Each lecture sees its own member due; a
  session (`session::compose`), a bank paper and a mock (`exam::once_per_group`)
  play one member; Today, the forecast and the new-item cap count the group
  once; the bank keeps one last result per group (under the key). The FSRS
  refit trains on the group as one item. The group shares one weak mark
  (`weak::weak_ids` keys the log by group), a session started on explicit
  ids plays one member (`study::planning::plan_items`), and a catch-up share
  is cut only from the due items the session can play (`playable_due`).

- **New items come from the courses he takes now** (#1380): a mixed
  session (Today's start, Study's setup, Today's «جديد متاح» tile) takes new
  items in book order (the index: hb, res, git, hem…) and only from courses
  whose status is Active (`courses::takes_new`: his choice on the map, else
  `program.yaml`'s default res, hem, hb), through `session::Inputs::new_in`;
  due reviews still come from every course. `plan::plan_for` spreads only
  those courses' items. A pick with no active course still teaches it, and
  with no active course nothing narrows. Before, the id order put Diabetes
  first and the plan counted all nine courses (150 a day, "tight").
- **An exam day per course** (Mohamed, 2026-12-09): `PlanSettings::course_exams`
  (course id → day, in the synced `plan` setting) beside the general `exam`,
  which covers the courses without their own (`exam_for`). `batna_core::plan`
  groups courses by exam day and takes new items nearest exam first, each day
  enough that every group finishes before its own first-pass deadline; each
  exam has its own final window and second pass (the learn days after the
  previous exam). Today's lessons follow the same order through study-libs
  `agendas_with_deadlines` (a lesson's deadline is its course's final
  window). A plan saved before this field gets `plan::KNOWN_COURSE_EXAMS`
  (research `res` on 2027-01-04) until he saves course days of his own; a
  device with no plan yet gets none, so the planner asks for the exam day.
  Each device keeps the course days it last saw in the synced plan
  (device-only `local.plan.course_exams_seen`): when a build before #1568
  re-saves the plan without the field, a newer device puts those days back
  instead of losing them (2026-12-24). The limit: a device that never saw
  the course days (a fresh install) gets only the known research day, and
  the older build itself shows none; save the plan once on a newer device
  to write them back for everyone.
  The setup card («عدّل الخطة») has a date per active course; the status card
  lists the exams nearest first; mock and weak-topic days name their courses.
- **Final review** (Mohamed, 2026-12-26): the final window is never shorter
  than 21 days (`PlanSettings::final_window`, `plan::FINAL_REVIEW_DAYS`;
  plans saved with `final_days: 10` get 21 too). From 21 days before a
  course's exam the plan brings no new items or lessons for it, Today's
  lesson card and «اسبق الخطة» skip it, and Today shows «المراجعة النهائية»
  with one session (`batna_core::final_review`): per course, nearest exam
  first, its mistakes log, its weak items (last answer a miss) and the seen
  items of its weakest topics, then its `high-yield` items (seen first),
  40 items at most. Courses sharing an exam day go together, source by
  source, so one course's long high-yield list never crowds out another's
  mistakes; a `same_as` pair is one item; items answered today wait for
  tomorrow, so a second tap brings the next 40 and an empty card says the
  day's review is done. Today's mixed session starts no new items in a
  course in final review (`study::new_in_outside`). The days alternate
  mock and final review as before.
- **Weakest topics on Today** (2026-12-26): a card with the three weakest
  topics (`stats::weakest_topics`), each row opening a session on that topic
  (`stats::TopicButton`); hidden until there are enough answers.
- **Keyboard** (#740, Anki-style, `crates/app/src/shortcuts/`): Space reveals,
  1–4 grade, Space/Enter = Good after reveal, `Z` = Undo, RTL arrows in
  lessons (Right = back, Left = next when allowed), A–E, Cmd/Ctrl+1–7,
  Cmd/Ctrl+, and `?` help. A modal owns shortcuts; typing fields,
  contenteditable, auto-repeat and IME composition are ignored.
- **Focus continuity** (#745): after keyboard/screen-reader reveal, grading,
  Undo or lesson step change, focus is restored; never on pointer clicks, in a
  modal or while typing. `keyboard-focus-browser.cjs`.
- **Resume**: `SESSION`/`PHASE` are app-lifetime signals, so switching tabs
  keeps the card (#754 tests a same-process remount and foreground scroll).
  Today shows **Continue** for a live unfinished session and returns to the
  same queue without re-planning or touching Undo (#755).
- **Durable checkpoint** (#756, #757, #763): a device-local versioned
  `SessionCheckpoint` in `meta.local.study.session.v1` (not synced) keeps
  queue order, progress, Again retries, outcomes and the review ids Undo
  needs; it is saved after start, grade, Undo and append, cleared on End or
  finish, and read before Today renders. It is trusted only when its review
  marker matches the committed review log; otherwise (crash between grade and
  save, unknown cards, altered events) it is dropped and the app starts
  normally, never re-recording grades. Marker `v2` is an O(1) random revision
  in `meta`, rotated by migration 4's INSERT/UPDATE/DELETE triggers on review
  events in the same transaction; `v1` checkpoints are checked once against
  the old full-log hash, then upgraded. A borrowed-device wipe keeps and
  rotates the revision row.
- **Background time** (#753): returning from background
  (`visibilitychange`/`pageshow`) resets only the running item's answer clock.
  `study-visibility.test.cjs`.
- **A save that fails is never silent** (engineering audit F02, 2026-11-11):
  every grading entry point logs through `StudyStore::record_logged` and acts
  on its result, never through the fire-and-forget `record`. Study, a lesson's
  Try step (`learn/practice.rs`) and Oral (`oral/mod.rs`) keep the item and
  the answer, say so and let him rate again; the question bank keeps refused
  answers in `bank/unsaved.rs` (`UNSAVED`) with a «احفظها تاني» button and
  hides «sent to review» until they are in the log. Tests use
  `Store::set_read_only` (SQLite `query_only`) to refuse and then accept
  writes.
- **Finishing a lesson** (audit F09, 2026-11-11): the done mark and the
  cleared place are written in one transaction (`Store::finish_place`,
  `store/places.rs`, on `put_lww_in`). A refusal keeps him on the last step
  with «ما عرفتش أسجّل إن الدرس خلص» and Retry; a refused place save
  mid-lesson says so too (`WriteFailed` in `learn/player.rs`).
- **Reads that fail** (audit F10): `ReviewBackend::reload` keeps the last
  good review log and verdicts when a read fails, and `Store::setting`
  reports a database error instead of reading it as "never set"
  (`store/health.rs`: `read_failed`/`read_error`); Today shows it with
  «اقرأ تاني».
- **Storage that didn't open** (audit F11): the in-memory session is said
  above every screen (`persistence::VolatileNotice` in `main.rs`) with what
  will be lost and a button to Settings › Data to export.
- **Sync ops that can't go up** (audit F12, F13, 2026-11-11): an op Batna
  Cloud refuses for good, or an outbox row this build can't read, moves to
  the local `sync_held` table (migration 7, never synced or exported) with
  its reason instead of vanishing (`store/held.rs`; the engine settles a
  push with `Store::settle_outbox`). Settings › Sync shows a «تغييرات ما
  اترفعتش» card (`cloud/held_ui.rs`) with «ابعتهم تاني» (back to the
  outbox) and «سيبهم» (asks first). Newest 1000 kept.
- **One answer, one item** (audit F15, 2026-11-11): a local answer newer
  than everything in the log updates only its item (`Scheduler::step`,
  `core/src/replay.rs`); anything out of order, a reload, sync, import or
  retraction still replays the whole log. Tests assert step = full replay
  after every answer (random grades/origins/gaps; and a debug check in every
  app test). Release timings (hosted Linux, `replay_timings`): 10k answers
  3.6 ms full vs 0.05 ms step; 50k 20 ms vs 0.25 ms; 100k 43 ms vs 0.6 ms.
- **Sync never stalls** (2026-11-15): the engine bounds every network
  wait (`cloud/engine.rs`: connect 20 s, send/ping/close 10 s), so a network
  that swallows packets can't freeze it on «مش متصل». An open socket that
  delivered nothing for 65 s gets an app-level ping and is replaced if that
  goes unanswered for 15 s. Backoff caps at 1 minute (`Backoff::MAX_MS`,
  was 5). `Command::Resume` (the app back in front, or the WebView's
  `online` event) skips the backoff and replaces a socket silent for 40 s;
  `Command::SyncNow` (Settings › Sync «زامن دلوقتي», and «جرّب دلوقتي» on a
  waiting sign-in) closes the socket and connects at once. `Kick` only
  pushes. FakeCloud knobs `set_stalled`, `mute`, `upgrades`, `connections`
  test these; timings are short under `cfg(test)` (`quick`).
- **Live content switches are bounded** (audit F17): old libraries are
  leaked (screens hold `&'static`), so a run switches packs live at most
  `MAX_LIVE_RELOADS` (2) times; a later pack opens at the next start.
- **New content opens off the UI thread** (2026-12-02): reading, hashing
  and decoding a pack takes seconds on a phone, and doing it on the UI
  thread froze every button (Settings › Updates included) while «بيجيب
  الدروس والأسئلة الجديدة…» still showed. `use_content_switch` now opens it
  with `study_platform::off_thread` (`Updater::prepare_content`,
  `content::Library::prepare`) and only swaps it in at a calm moment
  (`finish_content`, dropped if a newer pack came meanwhile, or as soon as nothing waits); saving the
  last good pack (`pack_settled`) runs on its own thread too. A channel
  pick shows at once (`Status::switching`) and stops a content download
  still running for the old channel at its next read (`content_epoch`,
  `get_limited_until`) instead of waiting minutes for it.
- **Two connections, bounded waits** (audit F16): the UI's connection
  waits at most `UI_BUSY` (750 ms) for the sync engine's write lock, then
  the write fails into the screen's own saving/retry state; the sync
  connection waits up to `SYNC_BUSY` (5 s) (`store/contention.rs`). Before,
  SQLite's default failed a UI write at once while sync wrote. Every
  transaction begins IMMEDIATE (the connection's default behaviour), since
  a read that turns into a write mid-transaction fails without waiting;
  the export's snapshot stays a deferred read.
- **Export is one moment** (audit F14): `Store::export` reads every table
  in one read transaction, so a sync merge on the other connection can't
  tear it.
- **Not yet verified natively**: Android process death and OS kills, macOS
  relaunch, S24 Ultra lock/unlock, keyboard and Back with a running session.

### Study signals from Steps-app (2026-11-09)

Ported from Mohamed's `MohamedRef/Steps-app` (a Batna fork), credited in each file's header.

- **Confidence and error reason** (`batna_core::review::{Confidence, ErrorReason}`, `crates/app/src/metacog/`): an optional sure / unsure / guess tap before an answer shows (study and bank), and an optional reason chip after a miss (knowledge, misread, second-guessed, reasoning, timing). In study a reason chip also rates Again; in tutor mode it replaces the logged answer (retract, then log again at its first time). Both are optional fields on the append-only `ReviewEvent` and two nullable columns (store migration 5); events from older builds read without them, and an older build keeps the answer and drops the tags. The Worker stores payloads as JSON, so it needs no migration.
- **Mistakes log**: misses he was sure of come first and are marked «كنت متأكد»; chips count and filter by reason (`stats::mistake_reasons`, `mistakes_with_reason`).
- **Retest sure misses** (`stats::retest_due`): misses he was sure of, 2–7 days old and not answered right since, come back from the mistakes view (cards as a study session, MCQs as a tutor set).
- **Catch-up plan** (`crates/app/src/catchup/`): when far more reviews are due than he usually does in a day, Today offers a plan that spreads them over 2–7 days in minutes, most overdue first, optionally pausing new items. A synced setting; `study/planning.rs` cuts the session's due list to today's share.

### Info sheet (book page, abbreviations)

- **Floating card on tablet and Mac** (#773, Mohamed 2026-11-09): docked at the window's foot, a drag up made the «ص N» / abbreviations sheet a very tall strip. From 600dp wide and 480dp tall, `crate::sheet::Sheet` is a floating card (`.bsheet.float`, end of `assets/sheet.css`), placed by `assets/sheet.js` under the chip that opened it, else above, else on the side with more room (content scrolls), else centred; height capped at min(36rem, 76% of the window) until sized by hand.
- He moves it by its heading row and sizes it from any of its four edges or four corners (`.bsheet-rz`, from `sheet.rs` `RESIZE_EDGES`; a grip mark in the foot's end corner). The size is kept in localStorage `batna.sheet.float`; a double-click on an edge forgets it.
- Phones (and phone landscape under 480dp tall) keep the resizable bottom sheet. Crossing the breakpoint switches between the two.

### Notes, weak-fact marks, go to page (from Steps-app)

Ported from `MohamedRef/Steps-app` (its PR text credits each source path).
Batna's books number pages per course (Gastroenterology starts again at 1)
and `res` numbers slides per lecture, so everything page-shaped carries a
**book**: a course id (`hb`) or a slide lecture id (`res.L02`), the same key
as `pagesheet::Scope::book()` / `Scope::of_book()`.

- **Notes** (`batna_core::note`, `crate::notes`, `store/notes.rs`): synced LWW
  table `notes` (migration 6, in `sync::TABLES`), one row per anchor
  (`item:<id>`, `lesson:<lesson>#<step>`, `page:<book>:<n>`), JSON `Note`
  with the page it cited when saved. «＋ ملاحظة» chip on study items (text
  held back until the answer shows), MCQ explanations and lesson steps; the
  page sheet lists a page's notes (`PageNotes { book, page }`); the list
  «ملاحظاتك» is a lecture-stack page (`notes::PAGE`), sorted by the
  program's course order then page, filtered by course, searchable. Max 2000
  characters; empty text deletes. Notes on items go to Anki in a sixth
  field, `Notes` (both note types; «My note» last on the back), from the
  app's export and `batna-tools anki --own <backup>`; the first import after
  2026-11-11 asks Anki to update the note types (docs/ANKI.md).
- **Weak-fact marks** (`crate::weak`): computed from the review log (last
  answer Again = weak; a right answer clears; `same_as` twins share it),
  nothing new to sync. A lesson
  step whose page (in its own book) holds a weak item shows «راجعها تاني»;
  the page sheet lists the weak cards with «ذاكر … دلوقتي» and counts weak
  questions. Synced setting `weak_marks` (default on), Settings › Study.
- **Go to page** (`crate::gopage`): More / the rail «روح لصفحة» or Ctrl/⌘+G.
  Course chips (courses with lectures), a lecture picker for slide courses;
  starts on the course in view, else the last book used (device-only
  `gopage.book`). A page outside every lecture offers the nearest one. Quick
  search (`shortcuts/palette.rs`) turns «30» / «ص 30» into one hit per
  course book that has that page.

### Exam-night sheet («ملخص ليلة الامتحان», 2026-12-26)

One page per course (`crate::examnight`, a lecture-stack page `examnight::PAGE`;
More / the rail, and a chip beside the abbreviations on Lessons) with what to
read the night before the exam. Parts, in order, each switchable: his weak
items (last answer a miss, `crate::weak`), his notes (`notes`; a book-page
note sits under the lecture whose pages hold it), his lesson highlights
(`hl.<course>.*` settings), every تحشيشة (enumerate items with a `hook`, then
lesson `mnemonic` steps), high-yield cards and clozes (tag `high-yield`), and
every table item. A lecture picker narrows it to one lecture; hidden (✗) and
rejected items never show. The sheet's layout, print stylesheet and print
script are shared with Steps (`study_ui::ExamSheet`, `print_js`,
`EXAM_SHEET_CSS`). «اطبع أو احفظ PDF» copies the sheet under `body` as
`#study-print` (the only thing that prints, black on white) and opens the
print dialog: Android `app.batna.PrintPage` (PrintManager over the app's
WebView, A4), the Mac WebView's print, `window.print()` on the web; «Save as
PDF» there makes the PDF.

### Start over («ابدأ من الأول», #1341)

Mohamed can restart progress for one course or the whole curriculum
(Settings › بياناتك › «لفة تانية», and «ابدأ المقرر ده من الأول» on a course
on the map). **Nothing is deleted.** A reset is one synced LWW setting,
`reset.<course>` or `reset.all`, holding a `batna_core::reset::Marker` (its
HLC, an id, `papers`, and the catch-up plan that was running). Readers leave
out progress in scope at or before the marker:

- answers by HLC (`Resets::progress`): `ReviewBackend` keeps `log` (what
  counts: schedule, weak marks, stats, bank last results, planner) and
  `history` (every answer: answers per day, catch-up, the Stats period
  cards). An offline device's older answers that sync later stay out; its
  answers after the reset count;
- lesson marks `lesson.<id>` and places `lessonpos.<id>` by wall time
  (`crate::reset::counts_at`, used by `learn::mark`, the player, `part_way`).
  They are stamped with `crate::reset::stamp` (#1353): now, or just after a
  covering marker whose time is ahead of this clock (its HLC followed a
  faster device), so a lesson finished right after a reset reads as done;
- finished papers only when a whole-curriculum reset ticked them (`papers`);
- own cards' schedules restart only with `reset.all` (their ids are `own.…`).

Verdicts, notes, highlights, own cards, course statuses, settings and the
review events themselves are never touched (never delete or tombstone review
events for this). Undo = a tombstone on the marker (`Store::remove_reset`);
the reset's catch-up plan comes back. A reset refuses while a study session
or a timed paper is open, saves a backup first (`data_export::backup_now`;
no backup, no reset), takes a second tap for one course and the typed word
«ابدأ» for everything. A course reset shrinks a running catch-up plan to what
is still due; the whole curriculum ends it. Tests: `store/backend/reset_tests.rs`
(sync with an offline tablet, restore, exact undo, answer undo, untouched
tables, export/import) and `reset/tests.rs` (the card by taps).

Settings › بياناتك shows the last backup saved on this device (time and
rows, device-only `local.backup.last`, written by every export and the
reset's backup) and, when it is over two weeks old (or none was made) and he
has answered something since, one quiet line suggesting a new one (#1353).

Restore (`import.rs`) refuses a file over 50 MB only when it isn't a Batna
export; a backup Batna wrote itself (`"format": "batna-export"` in its first
4 KB) is read up to 1 GB. A backup from a newer Batna with tables this build
doesn't have merges the rest and says so (`ImportPlan::unknown`, «حدّث التطبيق
وادمجها تاني»).
### Back to where I was (2026-11-29)

A jump across the curriculum («اشرحهولي», a book page's lesson step or
lecture, a lecture chip, a search result, a case or the calculators) leaves
a way back when it starts from a spot with progress in it: a lesson part-way
(its step), a running review session or its summary, a question paper or its
results, an open case or calc item, or a lecture page. The page the jump
opens shows «ارجع للي كنت فيه» stuck to the top of the scroller, naming the
spot (lesson title and «خطوة k من n»); it reopens that spot exactly, chained
jumps go back one at a time, × lets them all go, and it hides by itself once
he is back on the spot. A jump from a list screen (Today, the lessons list)
leaves none. Order and bar are shared (`study_shell::ReturnTrail`,
`study_ui::ReturnBar`, study-libs #49); `crates/app/src/returns.rs` says what
a spot is and how to reopen it; every open function (`learn::open`,
`lecture::open`, `case::open_*`, `bank::practise`, `search::open_item`, the
page sheet's study buttons) calls `returns::leave` first. Tests:
`learn::tests::a_jump_*`, `returns::tests`.

### Last place across devices (2026-12-01)

The lesson and step he is at, or the lesson he just finished, is one synced
setting, `study.last` (`study_lesson_scheduler::LastPlace`, last writer
wins; `learn/last.rs`). The player writes it when a lesson opens, on every
step and saved answer, and when the lesson is finished; each write pushes the
outbox at once (`cloud::push_now`) rather than on the 2-second tick. Going to
the back or leaving the page pushes too (`study_sync::FOREGROUND_JS`: `false`
→ Kick, `true` → Resume, which reconnects and pulls). Today's
«ابدأ مذاكرة الدروس» follows `study_lesson_scheduler::continue_lesson`: a
lesson left part-way on any device reopens at its saved step (`lessonpos.<id>`);
once it is finished, the day's own rotation picks the next lesson as before
(Mohamed, 2026-12-01). A lesson opened at a step only to look (`open_at`:
a book page, «اشرحهولي») doesn't write the place on opening; moving on or
answering there does. With no plan, the hero's lesson shortcut does the same.
Tests: `learn::last::tests`, `today::tests::todays_lesson_button_reopens_*`.

### UWorld-style explanations (2026-12-01)

- Every MCQ explanation (bank tutor sets, timed papers, mocks, the result's review list, the mistakes log's retest, lecture and topic practice: all through `bank::question::QuestionView`) shows «الشرح», then one why line per option with the right answer ✓ «صح» and his wrong pick ✗ «إجابتك», then the item's `objective` under «الهدف التعليمي» (English, isolated), the page and note chips, after a miss «اللي ورا الغلطة» (`bank::behind`, ported from Steps: up to 4 cards of the question's topic on its page, then its topic, and a button that studies them now), the ✓ / ✎ / ✗ check and any update. Phones keep each why line under its option; the list shows from 840dp.
- A case step with `why_options` shows one line per option (same marks) after the pick, then its `why` under «الخلاصة»; a step without them looks as before (`case::player::why_lines`).
- The why list and the objective are study-libs' `study_ui::{WhyList, Objective}` with `EXPLANATION_CSS` (loaded in `main.rs`), shared with Steps; their colours use `--ui-ok` and the new `--ui-bad` roles (fallbacks `--good`, `--bad`).
- An MCQ may carry `explanation:` (2026-12-02): paragraphs and small tables shown under «الشرح» before the why lines, through study-libs `study_ui::Explanation` (`bank::question::explain_blocks` maps them); search indexes it with the objective; the Anki back carries it before the why lines (`explanation_html`). Rule: docs/CONTENT.md (Deep explanations). Tests: `validate::tests::an_mcq_explanation_*`, `batna_anki` `the_back_carries_the_objective_*`, `bank::flow` tutor set.
- The Anki export puts the objective after an MCQ's why lines and a case step's why lines after its `why` (`batna_anki::notes_for`).
- MCQs never enter spaced review (`study::PLAYABLE`), so the bank is the one place an MCQ explanation shows. The ✎ editor doesn't offer `objective` yet.
- Content rule: docs/CONTENT.md (Explanations are UWorld style). Tests: `bank::flow::a_tutor_set_checks_each_answer_once_and_logs_it`, `bank::behind::tests`, `case::tests::a_step_with_why_options_*`, `batna_anki` `the_back_carries_the_objective_*`.

### Full-text search (#1350)

- `batna_core::search`: one `Index` of every lesson step's shown text
  (`Step::shown_text` plus a figure's `alt`), each lesson's title, hook,
  goals and recap, and every non-rejected item's text (`item_text`: front,
  back, cloze answers without markup, stem, options, why, points, outline,
  table cells, guideline update). Folding as the calculator search, plus
  Latin accents («sjogren» = «Sjögren», also in the lesson highlight
  `search/mark.js`) and dashes read as spaces («Child–Pugh» = «child pugh»). Every word must be in
  one step (else anywhere in the lesson; it then opens at the step with the
  most). Page quotes are not searched.
- App `search/`: the index is built off the UI thread at launch (`warm`,
  ~0.1 s on CI; the web builds it on the first search). Queries under 3
  letters search titles only. The Lessons screen lists, under its title
  matches, «في شرح N درس» and «في الكروت والأسئلة» with the text around the
  word marked, a chip per course (the course in view first), 20 rows a page.
  A lesson opens at the step (`learn::open_at`) and `mark.js` marks the words
  with the CSS Custom Highlight API (no DOM change). An item opens where it
  plays (study session of one item, tutor MCQ, case or calc item) and
  «افتح الدرس اللي بيشرحها» opens its lesson at the word.
- Tests: the issue's 12 terms each find at least the lessons and cards
  measured in #1350 (`search/tests.rs`).

### Content-check file (✓ ✎ ✗ export, #1352)

- Settings › Your data › «صدّر مراجعاتك للمحتوى» (`verify/export.rs`) writes
  `batna-verdicts-<date>.yaml` and remembers the last file in the synced
  setting `verify.exported` (`{at_ms, verdicts}`), so a file made on the Mac
  counts on the phone too. The card says when the last file was made and how
  many marks it held, and lists marks given since («لسه مش في ملف: ✗ 7 · ✎ 3»;
  `batna_core::review::verify::Unsent`).
- «ابعت الملف» (Android and Mac) writes the file and opens the system share
  menu with it attached: `platform/share.rs`; Android `ShareFile.kt` copies it
  to `cache/share/` and serves it read-only through `ShareFileProvider`
  (authority `<package>.share`, one-off URI grant); Mac `NSSharingServicePicker`
  on the key window. «احفظه بس» keeps the old save (Android "Save to"). The
  web has no share button: its one button downloads the file.
- Making the file counts as sent (the share menu does not say where it went).
- Today shows one quiet line («N علامة علّمت عليها ✗ لسه ما اتبعتتش للتصليح»,
  opens Settings › Your data) once the oldest unsent ✗ is 3 days old
  (`verify::export::WAIT_MS`).
- Read key (Mohamed chose it 2026-11-16): Settings › Sync «مفتاح قراءة علامات
  المحتوى» (`cloud/read_key.rs`) makes a key that reads only his marks from
  Batna Cloud (`GET /v1/verdicts`, `batna_server::read_key`, docs/CLOUD.md
  § 4.2). `batna-tools verdicts --cloud [--save FILE] [--approve]` reads with
  `BATNA_VERDICTS_KEY` (environment secret, never in git) and prints the same
  fix list as for a file; `--save` writes the export for `anki --verdicts`.
- Fixed ✗ items (`verify/fixed.rs`): a content update that changes an item
  he marked ✗ already brings it back to review (its mark's fingerprint no
  longer fits). Today now says so once («N … اتصلّحوا في التحديث»), with
  «راجعهم دلوقتي» (a session of those items, which ask ✓ ✎ ✗ again) and
  «تمام». Seen ones are kept in the synced setting `verify.fixed_seen`
  (id → fingerprint of the fixed text), so a later fix is new again.

### Study reminders (#1384)

- `reminders/plan.rs` words and times the next reminders; Android
  (`Reminders.kt` `wallClock`) and the Mac (`UNCalendarNotificationTrigger`)
  arm each from its `date` and `time` in the device's zone, so 19:00 stays
  19:00 across Egypt's summer-time change. `at` is only their fallback and
  now uses the offset in force at that moment (`Zone::utc_from_local`).
- A reminder belongs to the study day its time falls in (from 4 am, like an
  answer): armed after midnight, the calendar day is already the next study
  day, so "target met" and `due[0]` stay with the evening before, and that
  day's reminder still rings with its own count.

### Desktop (Mac) layout

- Full-window canvas, wider labelled sidebar, 1280×820 default window (#739).
- Resizable question/explanation panes (`desk::Panes`, keyboard-operable
  divider, reset, width saved per device) and **Focus Mode** for running Study
  and lessons, hiding the sidebar but keeping Back/End, progress and grades
  (#741). Since 2026-11-29 the focus button is the shared
  `study_ui::FocusToggle` (study-libs #50) on every width and platform, in
  lessons, running Study and question sets: it hides everything marked
  `data-study-chrome` (sidebar, rail, top bar) and, on Android, the status and
  navigation bars (`platform::system_bars::use_immersive`, `SystemBars.immersive`).
  Since 2026-12-01 it is the icon alone on every width (study-libs #55); its
  label is the accessible name and tooltip.
  Saved per device as `desk_focus`; the app root carries `data-study-focus`.
- Today is task-first: from 1200px the task column takes 3/5 (#742).
- **⌘K / Ctrl+K palette** (#743, #744): offline, searches screens, lectures,
  lessons and calculators (Arabic-aware: the calculator search's `fold` for
  hamza, ة/ه, ى/ي, tashkeel and Arabic digits; text in `i18n/palette.rs`), opens Settings sections, and
  `questions <lecture>` starts lecture-filtered practice. Max 12 results:
  title hits first, then up to 3 lessons and 2 cards whose text holds the
  words (§ 10 Full-text search) and a «كل النتايج» row to the Lessons screen.
- **Copy** (2026-11-29, `study_shell::plain_copy_script`): ⌘C, Edit › Copy and the right-click
  Copy put plain text on the clipboard (the WebView's rich HTML pasted as a
  picture in some apps). Right-click shows the system menu only over a
  selection or a text field (an empty spot would offer only Reload), so
  `with_disable_context_menu(false)` is safe. Android launches with the same
  setting so a long press can select text; the web keeps the browser's menu.

### Phone layout (S24 Ultra, ~384dp)

- Phone focus (2026-12-26): under 600dp with «تركيز» on, Study, lesson
  practice and question sets keep only the way out, the progress, the item
  with its answer and the rating. Everything marked `data-study-extra` hides
  (study-libs `FOCUS_CSS`): the kind/new badges, the where-from line, the
  how-to hints, the confidence chips, the note/page/lesson tools, the book
  quote, the bank's lecture chips, "cards behind this" and Report. Wrappers
  that only carry the marker use `.focus-extra` (`display: contents`). The
  focus button sits at the start of the second toolbar row (it stretched
  across the row before).

- Top-bar search button (`shortcuts::MobileSearchButton`) opens the same ⌘K
  palette, results scroll above the keyboard (#746).
- 48dp touch targets: bottom tabs and More Close (#747), list sort/layout,
  section actions, calculator Reset and breakdowns (#748), bank scope and
  history (#750), medical table controls (#758). `mobile-touch-browser.cjs`
  measures them at 320/384px with normal and larger text.
- Running Study toolbar: progress on its own row, Undo and End on a 48dp row,
  grades above the safe area (#749); checked at 384×520 (keyboard open, #751).

### Performance baselines (hosted Linux CI, not phone frame times)

Ignored diagnostics run in main CI only (not on PRs) and print to the job summary; no timing gate.

| What | 100 / 1,000 / 3,000 reviews (p50) |
|---|---|
| Study grade → next card, TestDom (#752) | 2.4 ms p50, 65.6 ms p95 (16 cards) |
| `ReviewBackend::replay` (#761) | 0.22 / 1.39 / 4.03 ms |
| Full grade commit + replay (#761) | 0.35 / 1.51 / 4.57 ms |
| Checkpoint marker, `v1` full hash (#759) | 0.90 / 8.87 / 26.98 ms |
| Checkpoint marker, `v2` revision (#763) | 9 / 11 / 9 µs |

`StudyData::load` (Today, lecture page, progress, plan; every render) and the
props compare of the result, release build, 141 lectures / 16,186 items, empty
log (`stats::perf`, ignored, run by hand): 11.7 ms and 4.5 ms when each load
copied every lecture; 0.04 ms and ~0 once the book-order lectures are one
shared `Arc<[Lecture]>` per library (`stats::book_lectures`, 2026-12-30).

Next: profile real interaction latency on the S24 Ultra before optimizing
further; don't change FSRS or Undo speculatively.

### CI and build notes

- APK bundling in `batna-android-preview.yml` and `release.yml` runs through
  `scripts/android-bundle.sh`, which retries up to twice (after 1 and 3
  minutes) when Gradle cannot fetch from Maven, and every job that bundles
  (`batna-android-preview.yml`, `release.yml`, `mac.yml`) gets `dx` from
  `.github/actions/dx` (Actions cache per version/OS/arch; `cargo-binstall`
  with the job token on Linux, source build on macOS; adapted from Steps-app
  #837).
- The Cloud Worker e2e uses a throwaway `wrangler.e2e.toml` with
  `worker-build --release --no-opt` (Binaryen downloads kept failing with
  HTTP 504, #760) and a pinned, cached `wasm-bindgen-cli` 0.2.129 built from
  crates.io (`WASM_BINDGEN_BIN`, #762). Production `wrangler.toml` and deploys
  are unchanged.
- Signed Mac preview without a release (#765): Actions › Mac › Run workflow ›
  main, then download the `Batna-Mac-preview-<sha>` artifact (30 days). It is
  a build of that commit, not a version or a feed. Unzip twice, move Batna.app
  to Applications, `xattr -dr com.apple.quarantine /Applications/Batna.app`.
  Fails rather than ship unsigned if `BATNA_MAC_CERT_*` is missing.
- Linux apt installs (Coverage, Lesson figures, Screens and Settings browser runs)
  go through the shared study-libs action `.github/actions/apt-install`
  (pinned by commit, like `dx`), with `packages:` or `chromium-deps:` (the
  Playwright CLI, for `install-deps chromium`); with neither it only switches
  apt to a working mirror before `playwright install --with-deps`. It walks a
  mirror list (Azure, archive.ubuntu.com, kernel.org, MIT), skips names that
  don't resolve, rewrites every Ubuntu source in `/etc/apt` (any
  `*.archive.ubuntu.com`, `security.ubuntu.com`, and `apt-mirrors.txt`) to the
  chosen mirror and time-boxes each try (2026-11-11 both ubuntu.com names
  failed DNS; 2026-11-30 the runner's `us-east-1.ec2` mirror and
  security.ubuntu.com refused connections). It replaced `scripts/ci-apt-install.sh`.

- Android helper activities (`SignInReturnActivity` behind «ارجع لباطنة»,
  Share, the update-notice tap) bring the running Batna forward through
  `android/.../BatnaFront.kt`: the task that already holds `MainActivity`
  (which is `singleTop`) moves to the front, and the launcher intent is only
  the fallback. After a manual install the installer's task does not match
  the launcher intent, and a second `MainActivity` in one process crashes the
  app (seen in Kabar v2026.11.25, 2026-11-29). `scripts/android-check-apk.sh`
  guards `singleTop`. Settings › Your data diagnostics also show the last Java
  crash (`WebViewGuard`) and the last Rust panic (`last-panic.txt` in the data
  folder, `diag::keep_panics_in`).

## 11. Current state (2026-12-30)

UI round 2026-12-30 (Batna + Steps + study-libs #81): shared controls size to `--target` (48dp), sheets take and return keyboard focus, one nav mark per page, Arabic page names on the return bar, count-correct headings and English kept whole in Arabic lines. Open UI leftovers: the «وقتي» goal calendar and 30-day bars are under 48dp (needs a redesign), and the bank auto-scroll at 1280 hides the stem after checking.

Mac nightly (2026-12-24): when no macOS arm64 runner picks the nightly up, `mac.yml` tries again hours later (14:23 UTC, on `macos-26`) instead of right away, and the alert issue now opens for a job no runner picked up. The 12-17 immediate retry failed together with the first try on Steps (12-22, 12-23).

The code is MIT licensed since 2026-12-01 (`LICENSE`); third-party files and any book material keep their own licences (`ATTRIBUTION.md`).

Today groups lessons from active courses in compact cards. Progress shows each study day's assignments and recorded work through the exam, with dedicated review and mock days preserved. Each course can have its own exam day (research: 4 January 2027); the plan and Today's lessons take the nearest exam first. A device with no plan yet asks for the exam day, and course days survive a plan re-saved by an older build (2026-12-24).
Today groups lessons from active courses in compact cards. Progress shows each study day's assignments and recorded work through the exam, with dedicated review and mock days preserved. Each course can have its own exam day (research: 4 January 2027); the plan and Today's lessons take the nearest exam first. Today's countdown names that exam's courses when there is more than one exam day. The daily goal is set in the planner with or without an exam day. A course is «مقرر» in every UI string.

Research calculators (2026-12-30): NNT/NNH shows 100 / ARR (or ARI for a harm) unrounded before rounding up, as the L07 slides work it; LR+ at 100% specificity and LR− at 0% say why they have no finite value; "LR-" is accepted as a measure name; a negative input names its own field.

Final review (2026-12-26): from 21 days before a course's exam Today stops its new lessons and offers one session on its mistakes, weak items and high-yield items, nearest exam first; a Today card lists the three weakest topics.

Every PR is also reviewed by the Gitar bot (AGENTS.md § Gitar review bot); SonarQube Cloud runs only on the experiment branch `claude/project-thread-hg4b5l`, never on main.

MCQ explanations are UWorld style (2026-12-01, § 10 UWorld-style explanations): the right answer and why, why each other option is wrong, the educational objective, and after a miss the cards behind it; case steps may explain each option too. Every MCQ (2798) has an `objective` and every case step with options has `why_options`. MCQs may add a deep `explanation:` (paragraphs and small tables) before the why lines (2026-12-02); every MCQ (2798) now has one (2026-12-02 content round).

Wide lessons share horizontal space between choices, sorting bins or lecturer notes; a step's reminders (تحشيشة) and lecturer notes sit in a side column beside it (2026-11-29). Inline page and glossary hints preserve the active step.

Refresh this table (and its date) in any PR that changes one of its rows.
Releases are not in git: `gh release list -R MohamedRef/Batna-app` (or the
repo's Releases page) is the truth for the Releases row; content numbers
come from `batna-tools packs build --check` (its last line).

| Area | State |
|---|---|
| App | Feature-complete for alpha: Today (with a catch-up plan), study (confidence and miss reasons), bank, cases, oral, lessons (with «Aa» reading settings and book figures), 111 calculators (every band with its meaning, next step and DD), stats/planner, own cards + Share, own lesson highlights, own notes, weak-fact marks, go to page, exam-night sheet per course (print or PDF), full-text search, start over per course, Anki export, abbreviations, lab chips, themes (Paper, Night, Night shift, true black, Study, Study dim, three System themes), sync (with «زامن دلوقتي»), password login, OTA app + content updates (what's new by course), web |
| Releases | `v2026.11.22` (2026-11-22, alpha, build 1179 at `a3bc679`); `v2026.11.21` (2026-11-22, alpha, build 1177 at `fe5c674`); `v2026.11.20` (2026-11-21, **beta**, build 1169; it also updated alpha; = main `153f16a`: the reminder link fix #1431); `v2026.11.19` (2026-11-21, beta, the first; = main `d9a757f`: Dr. Allam's course); `v2026.11.18` (2026-11-19, alpha). Alpha or beta only when Mohamed says so; previews by hand only (since 2026-12-07). The stable feed is not published (the app reads its 404 as "nothing here yet") |
| Content | 9 courses, 141 lectures, 1,059 lessons in 141 lesson files, 15,557 items, 936 lesson pictures (18 MB, book figures and open-licence images; 2026-11-16). 2026-11-13 to 11-15: lesson depth passes, book figures placed in lessons at their pages (#983) and on cards/MCQs/cases (#1154). `res` L01–L20 written and checked against the enriched lecture copies. Approved by Mohamed: none yet (`content/approved.txt` holds no ids) 2026-11-19 review round (#1385): first-mention spell-outs fixed in every course (#1383), every question the 11-16 option rewrite changed read against its page (no key turned wrong), and the lesson text of hb, hem and res checked against the book; printed lesson copies keep the printed options (#1402). 2026-11-21: Dr. Allam's revision course (docs/ALLAM.md) gives 771 video links on 432 lessons and 412 lecturer notes on 263 lessons in eight courses (all but res), every note checked against the book by a separate agent |
| Desktop / phone UX | Mac batch #739–#745 and phone batch #746–#751, #758 merged (§ 10); native Mac and S24 Ultra QA is with Mohamed |
| Study resume | Same-process resume, Today Continue and durable checkpoint merged (§ 10); process death not yet tested on a device. Lesson place syncs live and Today reopens it on any device (2026-12-01, § 10 Last place across devices) |
| Info sheet | Bottom sheet on phones; on tablet and Mac a floating card by the tapped chip, movable and resizable (§ 10 Info sheet) |
| Brand | Liver maroon since 2026-11-26 (Mohamed approved the UI review): Paper/Night/True black and the launcher icon use the liver brand `#7a2e2a` (Night `#eba5ae`), liver-tissue green for right, bile gold for notes, burnt orange/amber for wrong, so Batna never looks like Steps' petrol. The redrawn liver mark (B0, 2026-11-08) sits beside the name in the top bar and sidebar (`brand.rs`); the update sheet shows `assets/src/icon/full.svg` itself, so it follows the launcher icon |
| Critic / review rounds | Restarted at Mohamed's ask on 2026-11-13: strength reviews #820 (11-13) and #1356 (11-16), with rounds on 11-14 and 11-15 too. Each round files issues; owners fix and merge |
| Open PRs / issues | On 2026-11-19: the #1385 round (tracker #1385) merged; left open there: two quote fixes that need `refs --write` where the book text is (hb.L17.lesson3 step 1, hem.L04.lesson3 step 7) |
| Coverage | 95.05% when last measured (2026-11-04); floor 94 |

### Open work and known gaps

| Area | What |
|---|---|
| Content | Courses with no material yet; `res` L21 is the revision session (practice sets, no new lecture); L01–L20 done; everything stays `unverified` until he approves in-app |
| Glossary / audit | Split remaining ICP/SBP stop-gap senses into `course:` entries; 2026-11-04 audit leftovers (ambiguous abbreviations, quote cuts) only if Mohamed asks |
| Mac | Mohamed (2026-11-07) kept being asked for the login Keychain password ("app.batna.cloud") after updates and wants it gone for good. Main builds keep the session in `cloud-session.json` (since #612), and the prompt was traced to local builds of an older checkout; confirm on his Mac after the next update. If it returns, the cause is each build being signed differently (Keychain ACL): fix with a stable signing identity or storage not tied to the build |
| UX backlog | Weak-topic insight on Today; configurable review shortcuts with conflict checks; medical reading polish (mixed Arabic/English, zoomable figures, optional haptics) |
| Device QA (Mohamed) | Native Mac: WKWebView shortcuts, pane dragging, window resizing, focus, IME. S24 Ultra: Back-key routing, update notifications, lock/unlock freeze fix (`vendor/`, tested on desktop sockets only), Study across background, lock and process death. Browser screenshots are SSR previews, not device checks |
| Low, deliberately not fixed | IndexedDB handle never closed per save; Argon2 on the web main thread (~0.5 s); a second tab on a borrowed computer wipes the first tab's data |
| Calculators | Review round 2026-12-01 fixed (Runyon, Atlanta/Marshall, CHA₂DS₂-VASc, MELD, FIB-4, BCLC, notes, 9 new calculators). Still open: `calc` practice items for the 59 calculators with none (content lanes, critique #2); the R-ISS (hem p. 183) and ASDAS (rheum p. 289) figure tables need Mohamed's `quote-ok` read off the page image before their quotes can carry the tables |
| Test debt | Merge the duplicate click-test helpers (`testdom.rs`, `test_dom.rs`, `tap_dom.rs`, `testing.rs`); more calculator tests against original-paper examples and cut-offs |
| Content tags and updates | `high-yield` rule written (CONTENT.md, 2026-12-24) but existing tags predate it (shares 26–35% by course): a bulk re-tag waits for Mohamed. The 175 groups `batna-tools sisters` listed were read on 2026-12-24: the items that taught an outdated fact got the `update:` of their sister, the rest test a different fact from the same passage and stay listed |
| Big files | 14 Rust files over 800 lines (`scripts/check-file-sizes.sh`); split each when a PR already changes it a lot (AGENTS.md § Small files) |

Duplicate questions (2026-12-24): `same_as` links an item to another that asks the same question, and the two share one review schedule (§ 7 rule 18). Five pairs are linked (dm, geri, res); rheum.L21.016 (enumerate) and hb.L13.074 (card) are not, as their kinds differ.

Curriculum critic round 2026-12-01 fixed (2026-12-02): 13 content lanes worked every finding of the deep review (reports outside git: `/mnt/project-files/medstudy/critique/round-2026-12-01/`, open decisions in its `NEEDS-MOHAMED.md`). Book errors and contradictions carry `update:` notes, off-book exam topics are tagged `off-book` with an `update:` and a lesson aside «مش في الكتاب», longest-option keys rewritten, orphan hooks given `remind:`, long lessons split. Calculators: fixes (ascitic PMN, Atlanta/Marshall, CHA2DS2-VASc, MELD, FIB-4, King's, BCLC) and 8 new (Lille, R-ISS, DIPSS, ASDAS-CRP, BASDAI, SLEDAI-2K, KFRE, Kt/V PD), 111 in all; every clinical calculator has a `kind: calc` practice item.

## 12. Resume message

Mohamed can paste this into any new chat or account to continue:

> Continue work on my apps Batna (`MohamedRef/Batna-app`) and Kabar
> (`MohamedRef/Kabar-app`). Before anything else, read `AGENTS.md` and
> `docs/HANDOFF.md` in each repo you touch and follow them. Reply to me in
> Egyptian Arabic. Keep `docs/HANDOFF.md` updated in every PR that changes
> behaviour, process or state.

## 13. Log

- 2026-12-30. UI round (study-libs #81 bumped for study-ui/update-ui): quick search rows no longer squeeze (`.palette-result` keeps its height); only the open page carries the nav mark (a tool page such as the course map, notes or exam night takes it from the screen under it, `more::open_tool`); the return bar names tool pages in Arabic and never offers an ended session; info sheets take focus and hand it back to their opener; case and order go two-column only with room (1100px beside the sidebar, 840px with the slim rail); exam-night picker and chips, order move buttons, device sign-out, onboarding, Today chips and pill, Progress tabs and weekdays at 48dp; lessons search gets its own line on phones; the grade panel is shorter on phones; counts agree past 100 and for 1–2 weakest topics; Today says «بكرة: N مراجعات» and the exam-day line; Progress names its rolling 7/30-day windows; the recap hides «0 learned» and says the exam is tomorrow; «high-yield», «Save as PDF» and English titles stay whole in Arabic lines; screen readers hear Arabic calendar dates, which time «شيل» removes, which lecture «لحد هنا» marks, and each lecture's progress.
- 2026-12-30. Restore: a backup Batna wrote is never refused as too big (the 50 MB guess applies only to other files, its own read up to 1 GB); a backup from a newer Batna says which part stays behind until the app is updated (§ 10 Start over).
- 2026-12-30. Updates: a check the network stopped is tried again at the loop's next step (30 min, was 6 h) and an automatic download the network cut resumes then; content files are flushed to disk before their rename, and a pack torn on disk is fetched again instead of being refused for good (§ 6).
- 2026-12-30. `StudyData` shares one book-order `Arc<[Lecture]>` per library (`stats::book_lectures`) instead of copying every lecture on each Today, lecture page and progress render: load 11.7 ms → 0.04 ms, props compare 4.5 ms → ~0 (release, 16,186 items; `stats::perf`).
- 2026-12-30. Bank: the «keep or start» card goes once the paper on hand is submitted or a tutor set is left, and a left timed paper never answered is dropped instead of saved as 0 / N (§ 10 Study sessions).
- 2026-12-30. Review fixes: `same_as` twins share one weak mark; Today's «بكرة» counts reviews due on tomorrow's study day (not later today); a catch-up share is cut only from reviews the session can play, and an explicit-id session plays a twin pair once.
- 2026-12-30. Final review fixes: a second tap brings the next items (today's answers wait for tomorrow), `same_as` pairs come once, courses sharing an exam day bring every mistake before any high-yield, and Today's mixed session starts no new items in a course in final review.
- 2026-12-30. Study time fixes (study-libs #79): «وقتي» shows whole minutes like the lesson timer (59:40 read 60 against a 60-minute goal that was not met), one answer counts at most 20 minutes of study time on the timer and the dashboard, the timer counts `history()` answers like the dashboard (a course reset no longer takes today's time off it), and its answer time is recounted at the 4 am rollover.
- 2026-12-30. Research course pre-exam polish (exam 2027-01-04): 11 review lanes re-checked res.L01–L20 items and lessons against the slides, lecture notes and the four revision PDFs; 85 new items (mostly `revision`), slide-reference and explanation fixes, ~40 lesson checks that copied bank stems rewritten, long keys evened out; book-refs re-verified (verdict rows outside git). Open for Mohamed: res.L06.091 and res.L03.118 keys (no key on the revision slides; kept).
- 2026-12-30. Sync: a remote op that can never merge here (bad or newer row) is set aside in `meta` and reported instead of stopping its page, so one bad op no longer stalls sync for good (`docs/CLOUD.md` § sync paragraph).
- 2026-12-30. Clinical content round (Mohamed «اصلاحات وتحسينات»): 13 lanes reviewed every hb, neph, endo, rheum, geri, dm, git and hem lecture against the book (#1593 #1595–#1602 #1604 #1606–#1608). About 240 `update:` notes added or moved to current guidelines (ADA 2026, Baveno VII, GOLD 2025, EULAR 2023, AHA/ASA 2026 stroke, Rome V, WHO 2024 HBV and others), with the book's answer kept as the key; key-by-length cues cut in MCQs, case steps, lesson checks and mini-cases (lesson checks 12.8% → 7.4%, mini-cases 9.8% → 6.9%); fuller wrong-option whys in neph cases; one wrong distractor fact (neph.L11.048, postpartum HELLP) and one wrong arithmetic why (rheum SSc score) fixed. Lane reports: medstudy/critique/round-2026-12-30/ (outside git).
- 2026-12-30. Bank and lessons fixes: search folds Latin accents (sjogren finds Sjögren, the step highlight too); a calc answer typed in Arabic digits or with a decimal comma (١٫٨, 1,8) counts; KFRE bands on the risks as shown (3.0% is never "below 3%"); a lesson whose step count changed after a content update reopens on the same step with its answers (`Attempt::regrown`), not at step 1.
- 2026-12-30. Restore on Android: the file picker (`Documents.kt`) copies a backup up to 1 GB, not 50 MB, so a big backup picked on the phone reaches the restore check (`import::plan_file`, which still refuses any non-backup past 50 MB) instead of failing at the copy.
- 2026-12-30. Research calculators checked against the L02/L05/L07/L11/L14/L16/L17 slides: NNT notes show the unrounded 100 / ARR and name ARI/RRI for a harm; clear errors for an infinite LR+ or LR−; "LR-" alias fixed (get_option turns '-' into '_'); negative P = I × D and attributable-risk inputs name their own field.
- 2026-12-30. The Mac nightly is off (Mohamed 2026-12-30: no scheduled runs when nothing changed, so the nightly is off): `mac.yml` runs by hand only (Actions › Mac › Run workflow), and its afternoon second try and "Mac run needed?" gate are gone. Releases still build and test the Mac app. Kabar and Steps match.
- 2026-12-30. Batna Cloud hardening (docs/CLOUD.md §4.1, §6): a password change signs out the other password sessions; refresh and password sign-in no longer need `GOOGLE_CLIENT_IDS`; made-up account ids and usernames store nothing; idle pings write "last seen" at most every 5 minutes; the hub refuses a payload that isn't the op's own stamped row.
- 2026-12-26. Final review mode: the final window is at least 21 days (old 10-day plans too); in it a course gets no new lessons and Today offers «المراجعة النهائية» (mistakes, weak items, high-yield, nearest exam first, `batna_core::final_review`). Today also shows the three weakest topics, each opening its own session (§ 10 Final review).
- 2026-12-26. Exam-night sheet per course («ملخص ليلة الامتحان», § 10): weak items, notes, highlights, تحشيشات, high-yield facts and tables on one page, by lecture, with print / Save as PDF (Android `PrintPage.kt`, Mac WebView print, web `window.print()`); layout and print copy shared in study-ui (`ExamSheet`).
- 2026-12-26. A new question paper asks before closing one he is part-way through (bank/waiting.rs); phone focus hides marked extras (study-libs `data-study-extra`), and the phone Study focus button no longer stretches across its row.
- 2026-12-24. Review leftovers: all 175 `batna-tools sisters` groups read; 37 items that taught a dated book fact with no warning got their sister's `update:` (no key changed, no new claim), 157 groups stay listed because their items test different facts. Four research items (res.L12.054, L20.007, L20.049, L20.084) name options by their text, since options are shuffled.
- 2026-12-24. Code review fixes: a miss reason picked after going back to an earlier tutor question is saved (a paper keeps every checked question's logged event; ported from Steps); lesson time not yet written at the 4 am rollover goes to its own day; a fresh plan no longer gets the research day, so the planner asks for the exam day; a plan re-saved by an older build gets back the course days this device saw (§ 10 An exam day per course). Steps' reminder UTC-offset finding was already fixed here (#1384).
- 2026-12-24. `macos-14` is no longer offered ("configuration 'macos-14-arm64-us-default' is not supported"), so the Mac second try and the `runner` input use `macos-26` (Steps: no `macos-15` runner in 15 min the same morning, `macos-26` ran in 10 and passed).
- 2026-12-24. Critic round 12-24, Batna content (BC-5, BC-3): `docs/CONTENT.md` now holds the written `high-yield` rule (the book's own emphasis words, printed-question facts, classification tables, decision doses and cut-offs; no bulk re-tag, Mohamed decides on a library pass) and the sister-update rule. `validate` prints how many groups of items in one lecture and topic share a `src.quote` with only some carrying `update:` (175 on 2026-12-24, an upper bound: many are different facts from one table), and `batna-tools sisters [--list <lecture or course>]` names them (`crates/tools/src/sisters.rs`). It only warns.
- 2026-12-24. Critic round 12-24, Batna content (BC-6): the 336 wrong-option whys under 70 characters in git (181) and dm (155) now also say what the option would fit (from the item, its lecture and the cited page); none is under 70 characters now.
- 2026-12-24. Critic round 12-24, Batna content (BC-1/2/4/8, part of BC-3): 63 MCQs whose key was clearly the longest option got every wrong option rewritten (no new claims; MCQ longest-key 8.9% → 7.6%, ceiling 25 → 9); four give-away stems reworded (hb.L18.169, hem.L05.022, dm.L21.029, git.L05.087); hem.L09.019 offers only diagnoses; three whys named options by letter (hb.L03.125, rheum.L15.051/.053) and now quote the text; hb.L03.086/.105 carry the Baveno VII update of hb.L03.053.
- 2026-12-24. `same_as` (Mohamed's 2026-12-02 decision): an item may name another that asks the same question; both stay in their lectures and share one review schedule, derived at replay (the log is untouched). Shared code in study-libs `study_review::same_as`; `validate` refuses unknown ids, self-links, chains, cycles and kind mismatches. Linked dm.L04.020, geri.L01.011, res.L06.089, res.L07.102 and res.L19.063 to their twins (critique 2026-12-24 BC-7, BRES-8).
- 2026-12-24. Research fixes before the 4 January exam (critique round 2026-12-24, `batna-res`): res.L19 NNT/NNH keyed rounded up (4, 6, 7) with the slide's truncated 3/5/6 noted (§ 7 rule 16); hospital-control question made single-answer with a note on Dr Heba's selection-bias reading; 8 new revision items (lead-time and length-time bias, the 3 Rs, euthanasia, scruffing, single blind); fresh numbers in four lesson checks; the significance calculator's type I error hint corrected.
- 2026-12-24. Platform review: the 12-17 Mac retry started right away into the same busy window and failed with the first try (Steps 12-22, 12-23), and the alert stayed silent (it read the unpicked job as skipped). `mac.yml` now tries again at 14:23 UTC on `macos-26` only when no Mac run passed that day; every alert job passes `needs-json` (study-libs failure-alert), so any job that did not pass or skip alerts; the content feed alerts too.
- 2026-12-24. UX round fixes: the daily goal can be set without an exam day (planner goal card); Today's and the recap's countdown name the exam's courses when there is more than one exam day; a lecture's case tile opens its one case or the Cases tab narrowed to that lecture; agenda strings moved to `i18n/plan.rs` with counted minutes, short dates and a `bdi` lesson title; «وقتي» isolates English titles and names its rolling windows; minutes read «25د» on the timer, agenda and dashboard alike; the UI says «مقرر» for a course everywhere (use it in `changes/*.yaml` too); compact media queries end at 599.98px.
- 2026-12-17. The Mac nightly was red on 12-14, 12-15 and 12-17 with nothing tested: no hosted macOS runner picked the job up in 15 min (GitHub capacity). `mac.yml` now ends with a `Retry if no Mac runner` job: a scheduled run that did not pass starts the workflow once more by dispatch (a dispatched run never retries itself).
- 2026-12-14. Release pages look like RustDesk's (Mohamed): the shared study-libs `release-page` action writes a download table (columns Android, macOS, web; row ARM64), first-time steps and the changelog, and names the files `<App>-<version>-android-arm64.apk` and `<App>-<version>-macos-arm64.zip` (`scripts/release-notes.sh` is gone). A dry run now builds the page into the run's summary, unsigned, and publishes nothing. The update feeds keep their file names.
- 2026-12-12. The WebView renderer tests resolve Gradle plugins and test libraries from Google's mirror of Maven Central first, since Maven Central answers 429 to busy runners.
- 2026-12-12. The new `Alert if main breaks` job failed on every main run: the shared action's description held an expression, which GitHub evaluates. Fixed in study-libs #72 and re-pinned; its test now refuses an expression outside `runs`.
- 2026-12-12. Tidy Actions: the separate `alerts.yml` is gone; each watched workflow ends with an `Alert if main breaks` job (study-libs #71), so about half the runs in the Actions list disappear. Actions moved to Node 24 versions, every job has a clear name, and big-file advisories go in the job summary instead of warning annotations.
- 2026-12-09. An exam day per course in the planner; research set to 4 January 2027; the plan and Today's lessons take the nearest exam first (study-libs `agendas_with_deadlines`; Mohamed).
- 2026-12-09. Review follow-up: a course whose exam has passed no longer sets a lesson deadline (its lessons come last); the setup card keys course dates by id.
- 2026-12-07. Study time dashboard «وقتي» in Stats: per-lesson, per-hour lesson time synced per device and day, streak, comparisons, courses, hours and feedback (study-libs #68, `stats/time.rs`; Mohamed).
- 2026-12-07. The Android preview APK no longer runs on a schedule (Mohamed: releases carry every change now); it runs by hand only. `release.yml` now saves the `batna-android-preview` Rust cache itself, since the preview no longer warms it.
- 2026-12-07. Lesson bar study timer: today's minutes toward the planner's daily minutes and what is left, hideable (synced), pauses in the background and when idle (study-libs #66 `StudyTimer`, `learn/timer.rs`; Mohamed).
- 2026-12-07. New content reaches stable, beta and alpha without a release: `content-feed.yml` (study-libs `content-feed`) builds the pack with the released app's tools and publishes a content-only feed after each content merge; its "what's new" is `batna-tools content changes` (lessons and lectures added or changed). Settings › Updates shows the content download (which part, size, percent), and the content row opens «الجديد في الدروس», only the course lines by build.

- 2026-12-07. res.L08 now holds Dr Sahar's full revision deck as slides 64–183 (the old `Dr Sahar Revision.pdf` had only the last 54 video frames): 35 new items (`revision`, spoken points `lecturer`), lessons 7–10 (descriptive, cross-sectional, case-control, the nine biases and cohort) with 14 slide figures; repeated slides are skipped with the lecture they are taught in.
- 2026-12-03. `batna-tools cue` also measures the single stand-out option (#1377): picking the one clearly longest option wins MCQs 15.5% (chance 22.1%), case steps 15.2% (25.0%), lesson checks 23.7% (25.2%), lesson mini-cases 21.4% (26.1%), all at or under chance; a test fails if any kind beats chance by over five points. No question changed.
- 2026-12-03. Nothing fails unseen: `alerts.yml` opens a "<workflow> failed on main" issue when CI on main, a deploy or a scheduled check fails (closed by the next green run), and `scripts/web/build.sh` fails before deploying when any web file passes 24 MiB, warning from 20 MiB (study-libs #63 `failure-alert`, `check-assets.py`).
- 2026-12-03. The web content pack ships as `pack/0`, `pack/1`, ... (20 MiB each; study-shell `split-pack.py` / `web-pack.mjs`, study-libs #62): `content.pack` reached 25.4 MiB and Cloudflare static assets refuse files over 25 MiB, so every web deploy since 2026-12-02 21:09 UTC had failed.
- 2026-12-02. Settings › Updates no longer freezes while new lessons come in: the pack opens off the UI thread (`study_platform::off_thread`), and a channel pick shows at once and stops the old channel's content download (§ 10; Mohamed).
- 2026-12-02. An inline page citation that names a figure («بص على شكل ص 5», figure, صورة, رسمة just before it) shows that page's lesson pictures (up to 3, same course or lecture) above the text in its card (`inline_ref::figures`, `data-peek-img` in `hover.js`; Mohamed).
- 2026-12-02. Calculator review fixes (critique round 2026-12-01, `calc.md`): secondary peritonitis needs 2 of Runyon's 3 criteria (or polymicrobial / PMN > 5,000); CHA₂DS₂-VASc rebuilt around stroke risk (Friberg 2012 annual rates, ESC 2020 bands, CHA₂DS₂-VA note, the book's forced-high recent stroke/valvular items, endoscopy reading as a note, Blood area); MELD 3-month mortality and MELD 3.0 note; FIB-4 uses 2.0 at 65 or over and flags under 35; BCLC single nodule > 5 cm is stage A; notes for APRI, BISAP, Baveno VII, SOS EBMT 2016, King's pH and Bernal lactate, Hillier sodium, GBS ≥ 7; µmol/L hints; new `modified_marshall`, `lille`, `r_iss`, `dipss`, `asdas_crp`, `basdai`, `sledai_2k`, `kfre`, `kt_v_pd` (111 calculators); every band has a DD, enforced by tests.
- 2026-12-02. Curriculum critic round 2026-12-01 fixed across all courses (§ 11): updates for book errors, off-book exam topics flagged, calculator fixes + 8 new calculators + a practice item per calculator, every MCQ and case step explained UWorld style.
- 2026-12-02. All 2798 MCQs got a deep explanation, sized to the question (29 lanes; wrong facts in old why lines fixed, no keys changed; neph.L04.095 and res.L13.052 wording fixed). MCQs take a deep `explanation:` (paragraphs and small tables, study_ui `Explanation`) shown before the why lines; Mohamed approved generalising it to every Batna MCQ, sized to the question (Steps not in this round).
- 2026-12-01. MCQ explanations are UWorld style: the right answer ✓ and his pick ✗ with every option's why line, the new `objective` («الهدف التعليمي»), and after a miss «اللي ورا الغلطة» (ported from Steps); case steps take `why_options`; both reach the Anki back. The why list and objective come from study-libs `study_ui` (§ 10 UWorld-style explanations).
- 2026-12-01. A lesson opened from a book page or «اشرحهولي» only to look no longer becomes the last place Today reopens (review finding on #1495).
- 2026-12-01. the GitHub Actions in `.github/` are pinned to full commit SHAs (tag in a comment), checkouts that need no git credentials set `persist-credentials: false`, and wrangler is pinned to 4.169.1 (SonarQube Cloud and zizmor findings, Batna #1544). Bump a pin by replacing the SHA and its comment together.
- 2026-12-01. The page quote card's scroll linger only extends a countdown a finger or pen release started (`lingering` in `hover.js`), so a mouse wheel over a hovered or pinned card never closes it (Gitar on #1546).
- 2026-12-01. Review-bot trial fixes (Gitar on replays of the last 40 PRs, SonarQube Cloud on an experiment branch): the page quote card's linger restarts on each scroll inside it (#1538), a lesson reopened by «ارجع للي كنت فيه» keeps its × destination (`returns::Spot::Lesson.from`, #1539), calendar labels use `i18n::count` (#1541), the minutes unit lives in i18n (#1542), the update sheet logo is `aria-hidden` (#1543), hb.L01 FIB-4 keeps `(مش في الكتاب)` (#1540).
- 2026-12-01. The code is now under the MIT License (`LICENSE`, Cargo `license = "MIT"`, Mohamed); third-party files and any book material keep their own licences (`ATTRIBUTION.md`).
- 2026-12-01. Today's lesson button reopens the lesson left part-way on any device at its step; the place (`study.last`) syncs at once and on going to the back (§ 10 Last place across devices; study-libs #56).
- 2026-12-01. The focus button shows only its icon on every width (study-libs #55, Mohamed); «تركيز» / «اطلع من التركيز» stay its accessible name and tooltip.
- 2026-11-30. Dependency advisories went red on RUSTSEC-2026-0620 (`curve25519-dalek` 4.1.3): `ed25519-dalek` 3 brings 5.1.0, with study-libs `update-verify` on the same version; CI apt installs use the shared study-libs `apt-install` action instead of `scripts/ci-apt-install.sh`.
- 2026-11-30. Coverage on main had slipped to 93.99% (floor 94): a core test now runs the calculator field builders (`calc/spec.rs`) at runtime.
- 2026-11-30. Today adopted the shared lesson and review start cards (study-libs #53).
- 2026-11-29. On a wide lesson pane (44rem and up: tablet landscape, the Mac, wide web) a step's reminders (تحشيشة) join the lecturer notes in a side column beside the step instead of under it (`study_ui::lesson_split`, `data-study-split-part="aside"`, study-libs #51; `learn/player.rs` `Stage`: `.ls-stage-main`, `.ls-stage-aside`). Narrow panes and the narrow reading width keep one column.
- 2026-11-29. «ارجع للي كنت فيه»: after a jump from a lesson step, a review card, a question, a case or a lecture page, a bar goes straight back to that spot (§ 10 Back to where I was; study-libs #49).

- 2026-11-29. Copying selected text gives plain text everywhere (`study_shell::plain_copy_script`, study-libs #48): a `copy` handler writes only `text/plain`; the desktop WebView's right-click menu (with Copy) is back, shown only over a selection or a text field; Android no longer cancels `contextmenu`, so long-press selection works. Test: `node --test crates/app/tests/plain-copy.test.cjs` (runs the shared test).

- 2026-11-29. A page-citation quote card stays open while a finger or pen touches or scrolls it, closes 2 s after the finger lifts or at once on a tap outside (`assets/hover.js`; node test in `tests/ui-runtime.test.mjs`).

- 2026-11-29. Lecture numbers in the Lessons tree became round badges (study-libs #47).

- 2026-11-29. Numbered lectures in the Lessons tree and added progress bars to the open course and lecture (study-libs #46).

- 2026-11-29: the «تركيز» (focus) button moved to the shared library (study-libs #50) and now shows on phone, tablet, Mac and web in lessons, Study and question sets; on Android it also hides the system bars.
- 2026-11-29. Restyled the Lessons tree with one accent rail and per-lesson progress nodes (study-libs #45).

- 2026-11-29. Added the lecture and daily lesson progress switch and reorganized the blood-based score explanation.

- 2026-11-29. Grouped the Lessons index by course and lecture with the shared curriculum tree.
- 2026-11-29: «ارجع لباطنة» after Google sign-in, Share and the update-notice tap no longer start a second Batna screen (it crashed Kabar after a manual install): `BatnaFront` + `singleTop`; diagnostics keep the last Java crash and Rust panic.
- 2026-11-29: the update sheet still drew the pre-rebrand gold liver inline; it now embeds `assets/src/icon/full.svg` (a test checks the maroon ground). The 2026.11.34 APK already shipped the maroon launcher icon.
- 2026-11-26: Release gained a "Dry run" option (off by default), matching Steps; the three apps share one release flow.
- 2026-11-26: lesson `**terms**` drop to weight 500 (ten or more per step competed with the `==key==` pill), and the Lessons search and abbreviations chip share one row.
- 2026-11-26: Batna's own colours: Paper, Night and True black move from petrol to liver maroon (rose on dark), wrong becomes burnt orange/amber, and the launcher icons are re-exported on the maroon ground (`just icons`).
- 2026-11-26. The full-month study calendar groups scheduled lessons under linked curriculum headings. Both calendar and agenda route each heading to its course or unit and each lesson to its player.

- 2026-11-26: restored the full-month calendar at every viewport width. The approved grouped design is recorded below.

- 2026-11-26: the README reads the beta feed, and open browser sessions check for new builds through study-shell.

- 2026-11-26. Updated calendar navigation, workload labels and lesson rows.

- 2026-11-25. Tests for the lesson agenda (day and daily-time pickers, lesson quiz), Today's lessons, step previews and calendar labels bring scheduled line coverage back above the 94% floor (it had dropped to 93.97% after the shared agenda and calendar landed).
- 2026-11-24. Release can select the standard macOS 26 Apple Silicon runner when the macOS 15 image has no available capacity.
- 2026-11-24. Today opens assigned lessons in the player and starts card review from its dedicated button. The shared lesson disclosure expands in place.
- 2026-11-24. Shared lesson cards use compact mobile rows with local scrolling, stronger subject headings, and localized minute badges.
- 2026-11-24. Today groups assigned lessons by course in curriculum order, shows the next unfinished lesson, and folds extra lessons into each course card. The shared study-ui component presents compact mobile rows, theme-aware scrolling and subject headings, localized minute badges, and optional quizzes.

- 2026-11-24. The required Linux-hosted CI now checks the app without the desktop WebView feature, using the same SSR approach as Steps. Desktop compilation and bundling stay in the Mac workflow, and Android keeps its separate check. Browser regression retains its test dependencies.

- 2026-11-24. Show named daily assignments on Today and add the shared study calendar to Progress. Unfinished lessons return to the next day's allocation. Past dates show recorded progress.

- 2026-11-24. Today shows the unfinished lesson count, estimated time and next lesson. The day and budget controls sit with the detailed assignment list.

- 2026-11-24. Use shared SQLite snapshot encoding and Mac bundle staging. Keep schema migrations, update policy and signing checks with the app.

- 2026-11-24. Write Anki archives with the shared collection and media packager. Keep the app's deck hierarchy, note models, identities and content mapping.

- 2026-11-24. Pin the common Dioxus renderer, use shared settings search, and compute FSRS review intervals with the shared rounding rule. Keep local study clocks and serialized ratings.

- 2026-11-24. Use shared Worker SQL and the pinned Dioxus installer. Assessment and Anki use common seeded option ordering, and the lesson player uses shared focus behavior. Settings use the shared navigation surface.

- 2026-11-24. Update the lockfile to `cookie` 0.18.3 and `url` 2.5.9 for RUSTSEC-2026-0594 and RUSTSEC-2026-0592.

- 2026-11-23. Adopt the reviewed study-libs infrastructure and protect the preceding beta wire shape in a regression test.

- **Shared UI primitives.** Cards, card actions and settings navigation rows use the pinned study-libs components. Feature classes and theme values come from the app.

- 2026-11-23: The update settings and offer sheet use the shared study-libs download-progress view. Update state, labels and theme stay with the app.

- 2026-11-23: Lesson scheduling uses the same pinned study-libs crate as the other apps. This app supplies eligible lessons, days and time budgets.

- 2026-11-23: Today leads with the assigned lesson names grouped by course, with a button to open the first unfinished lesson.

- 2026-11-23. Summarized repeated outside-book labels and added scoped, full-text hints for inline citations and lesson references. Wide exercises and notes use more of the reading surface. Browser CI retries Chromium's system dependencies on another Ubuntu mirror if package downloads fail.
- 2026-11-23. Slide citations use slide-specific copy, leaving a tutor set asks for confirmation, and Today restores a saved session only on its study day. Older checkpoints without a saved date retain the existing compatibility path.

Newest first. One line per PR (or batch) that changes behaviour, process or
state; details live in the PR and in § 10.

- 2026-11-23: Today and Planner now assign named lessons across active courses with a synced daily time budget, reserve time for review and offer a matching question paper without replacing a running exam.
- 2026-11-23: opening or moving through a lesson brings its card into focus. Book-page explanations now expand inside the sheet.
- 2026-11-23: the lesson header folds its timestamped clips into one labeled disclosure.
- 2026-11-22: released `v2026.11.22` on alpha for Mac and Android, including readable keyboard numbers on the highlighted review rating (#1445).
- 2026-11-22: review rating keyboard numbers use the selected button’s foreground colour and outline.
- 2026-11-22: released `v2026.11.21` on alpha for Mac and Android, including the navigation fix to protect the running or paused exam when opening a question from search (#1443).
- 2026-11-22: opening an MCQ from search returns to the bank and keeps a running or saved paper available without replacing or submitting it.
- 2026-11-21: merge gate (Mohamed): `main` requires «fmt, clippy, tests, content» and «Android arm64 compiles», and auto-merge is allowed; `gh pr merge <n> --auto --squash --delete-branch` merges once both pass (§ 5).
- 2026-11-21: a tight plan suggests a higher review cap only up to `plan::MAX_SUGGESTED_CAP` (300, twice the default); past it the note says high-yield first (#1437, Mohamed chose the ceiling). The cap he sets by hand still goes to 1000.
- 2026-11-21: a screen's own entry (sidebar, More, Go menu, quick search) goes through `Ui::go`; for Cases it leaves the Calculators tab (`case::leave_calculators`), so «حالات» no longer opens the calculators after a visit to الحاسبات.
- 2026-11-21: the web deploy runs `scripts/version.sh preview` (full history), so the web app shows the preview's version and build in Settings › عن باطنة instead of `2026.11.0` with no build.
- 2026-11-21: Updates parity with Kabar (#732): a failed feed check preserves Ready/Installing/NeedsPermission/Installed and `download_locked` reuses an already-verified build; full builds' content packs wait for their APK before advancing `shown_build` or `last_run`; `set_channel` serializes under `job`, poisoned update locks recover, notification downloads ask `MeteredConfirm`, What's new deduplicates preview/release lines and preserves unseen baselines, and Arabic counts handle 0 and 100+.
- 2026-11-21: beta `v2026.11.20` (main `153f16a`, build 1169), at Mohamed's ask after the reminder link fix (#1431); the `batna-beta` and `batna-alpha` `update.json` verified with `batna-tools update verify` against the five files.
- 2026-11-21: the «📖 من درس» link under a reminder and the «اشرحهولي» link put their words in one `span.st-link-text`: inside the flex `.st-link` button each text run had been its own column, so a long lesson title broke a word or letter per line on the phone (Mohamed's screenshot, hb.L01.lesson2 step 9).
- 2026-11-21: first beta, `v2026.11.19` (main `d9a757f`), at Mohamed's ask: the `batna-beta` feed exists now and the same release updated `batna-alpha`; both `update.json` verified with `batna-tools update verify` against the five files.
- 2026-11-21: the 86 per-lesson notes on Dr. Allam's course (where he differs from the book, with pages; his parts outside the syllabus) sealed with the transcripts in `content/allam/notes/` (275 sealed files now).
- 2026-11-21: Dr. Allam's course, the rest: geriatrics (58 lecturer notes from his cardiology, chest and neurology lessons; 84 proposed: 40 kept, 18 edited, 26 dropped), round 2 for the other seven courses (62 notes from his later lessons, checked against the book and the round-1 notes), every video link refreshed (771 on 432 lessons; the 6 kept by hand where more fit), and lecturer notes under a reveal or a hidden table now wait like the book quote. Glossary: HOCM, aVF, aVL; HDH plain.
- 2026-11-21: Dr. Allam's explanation in rheumatology: 43 lecturer notes on 31 lessons (his lessons RHEUM-L01 to L06, HEME-L08, GIT-L02, CVS-L04 and others), each checked by a separate agent against the book (49 proposed: 25 kept, 18 edited, 6 dropped), and the links from his lessons mapped since #1419; "HeberDen" (his letter trick) is a plain word.
- 2026-11-21: Dr. Allam's explanation in diabetes and metabolism: 20 lecturer notes on 17 lessons (his lessons ENDO-L03, L06 and L07, CVS-L01 and others), each checked by a separate agent against the book (21 proposed: 3 kept, 17 edited, 1 dropped), and the links from his lessons mapped since #1419.
- 2026-11-21: Dr. Allam's explanation in nephrology: 43 lecturer notes on 30 lessons (his lessons NEPHRO-L01 to L06, ENDO-L04 and L05 and others), each checked by a separate agent against the book (44 proposed: 24 kept, 19 edited, 1 dropped), and the links from his lessons mapped since #1419.
- 2026-11-21: Dr. Allam's explanation in endocrinology: 27 lecturer notes on 21 lessons (his lessons ENDO-L01 to L05, HEP-L03 and others), each checked by a separate agent against the book (28 proposed: 16 kept, 11 edited, 1 dropped), and the links from his lessons mapped since #1419.
- 2026-11-21: Dr. Allam's explanation in haematology: 60 lecturer notes on 33 lessons (his lessons HEME-L01 to L10, HEP-L01, L04 and L08 and others), each checked by a separate agent against the book (68 proposed: 38 kept, 22 edited, 8 dropped), and the links from his lessons mapped since #1419; TIBC in the glossary.
- 2026-11-21: Dr. Allam's explanation in gastroenterology: 38 lecturer notes on 28 lessons (his lessons GIT-L01 to L05, HEME-L01 and L02, HEP-L05 and others), each checked by a separate agent against the book (40 proposed: 16 kept, 22 edited, 2 dropped), and the links from his lessons mapped since #1419.
- 2026-11-21: Dr. Allam's explanation in hepatology: 61 lecturer notes on 44 lessons (from his lessons HEP-L01 to L08, GIT-L03 and others), each proposed from his transcript and then checked by a separate agent against the book (70 proposed: 41 kept, 20 edited, 9 dropped); SAD and SAAD listed as plain words.
- 2026-11-21: lecturer notes on lesson steps (`lecturer:`, LESSONS.md § Videos): Dr. Allam's explanation rides on the step it adds to, so step positions that notes, marks and book-ref locks use never move; shown under a question only once answered. Pack schema 6, which also covers #1419's `videos` (older apps keep their content until they update).
- 2026-11-21: lesson video links (LESSONS.md § Videos): `videos:` on a lesson, validated (YouTube id shape, start, label, at most 6, no repeats), shown as «▶ label · clock» buttons in the player header that open YouTube at that second; the first links into Dr. Allam's revision course (the lessons of his that were mapped first), with the rest and his asides to follow per course.
- 2026-11-21: Dr. Allam's revision course sealed in git (docs/ALLAM.md): `batna-tools allam keygen | seal | open`, XChaCha20-Poly1305 over DEFLATE (adapted from Steps' VQ), 189 files in `content/allam/`; `validate` checks their shape, and opens them when `BATNA_ALLAM_KEY` is set.
- 2026-11-20: CI: APK builds retry Maven (`scripts/android-bundle.sh`), and `dx` comes from the Actions cache on Linux and macOS (`.github/actions/dx`, adapted from Steps-app #837).
- 2026-11-19: lesson teaching text checked against the book (#1385): every step of hb L02–L10 and L12–L20 (#1410), hem L01–L12 (#1412) and res L01–L20 (this PR) read against its quote and page, book figures against captions and alt text. No check or case key was wrong; about 200 fixes: captions and alt text describing what a picture does not show, numbers and lists back to the book, wrong lesson cross-references, claims credited to the book or lecturer without a source, SVG marks (hem.L10 P50, res.L05 pyramid). Two quote fixes wait for `refs --write` where the book text is: hb.L17.lesson3 step 1 and hem.L04.lesson3 step 7.
- 2026-11-19: review of the 2026-11-16 option rewrite (#1385): every changed question of the nine courses read against its page and quote; no key turned wrong by the rewrite. About 90 fixes in #1403 (dm), #1405 (hb), #1406 (res), #1407 (endo, geri), #1408 (git), #1409 (neph), #1411 (rheum): wrong options the stem rules out, wrong options made partly right, wrong facts in wrong options, whys still explaining the old option, pronouns; two older key wordings (dm.L16.044's reason, git.L08.086's duodenal aspirate).
- 2026-11-19: glossary spell-outs in the other eight courses (#1383; #1389–#1394, #1396, #1399): the first-sense slips found in hb (wrong sense, a mnemonic read as an abbreviation or split at its bold letters, doubled glosses, a shorthand expanded to its molecule, an expansion with no bracketed abbreviation) fixed in dm, endo, geri, git, hem, neph, res and rheum; course senses for APS and TBG (geri) and PO (rheum).
- 2026-11-19: screens-browser counts a study table's cells inside `.tb-scroll` as reachable, like a lesson table's (#1413): since #1380 the fixture's first table is hb.L01's four-column Child-Pugh, whose reveal buttons overflow 320 px inside the sideways scroller.
- 2026-11-19: lesson copies of printed questions keep the printed options (#1402): 12 lesson checks and mini-case steps that ask a book or slide question (dm.L13, geri.L03, geri.L07, res.L06 ×2, res.L19, rheum.L09, L13, L14 ×3, L19) had them reworded by the 2026-11-16 rewrite, and rheum.L04.020, L09.048 and L09.051 had lost them before; all are back to the printed options. `batna-tools cue` leaves out a lesson question whose options are a printed item's of its lecture (62 such steps): lesson checks 1.3% long pair (20 of 1539), mini-cases 0.0%.
- 2026-11-19: glossary spell-outs in hepatology (#1383): 11 first-mention expansions that took the glossary's first sense now say what the lecture means (CPP cerebral perfusion pressure ×3, SBP systolic, APA antiphospholipid, CLD cholestatic liver dysfunction, 5'-nucleotidase, the BIC and ABCDE, «A HAT» and «BAD VAPS» mnemonics); `course: hb` senses for CPP, HAT and BAD fix their hover peek.
- 2026-11-19: review fixes in hem and dm: hem.L04.031/033 and the hem.L04.lesson2 acquired table quoted the Chediak-Higashi paragraph (now the book's p65 lines), a thalassaemia mini-case option that the step's own reason made right, a leukemoid check above the book's 50,000 line, and a dm.L01.126 reason left from an older option.
- 2026-11-19: hyphenated English terms in Arabic lines stay whole (#1400): calculator blurbs and hints (CKD-EPI, HLA-B27, non-Hodgkin, case-control, pre-test, Anti-dsDNA, anti-Sm) and the import errors' batna-export are one LTR isolate with a word joiner after the hyphen, like «high-yield» (#1388); the calculator search drops those marks; the palette's all-results line counts with `i18n::count`.
- 2026-11-19: NNT rounds up a whole patient without float dust (CER 33.3 / EER 13.3 gave 6, now 5; 1.2 / 0.4 gave 126, now 125), as `sample_size::up` already did (#1385).
- 2026-11-19: reminders follow the study day (#1384): armed after midnight once the evening's study was done, the next day's reminders no longer stay quiet and show that day's own count; a time before 4 am counts for the evening before; the fallback `at` uses the offset in force at that moment (`Zone::utc_from_local`). Android and the Mac already armed from `date` and `time` in the device's zone (§ 10 Study reminders).
- 2026-11-19: mixed sessions and the exam plan take new items from the courses he takes now, in book order (#1380): Today's session started with Diabetes (id order) and the plan spread all nine courses over the exam days.
- 2026-11-19: `batna-core` `update::tests::a_linux_build_has_no_app_updates` runs on Linux only and a Mac build checks its own platform, so `cargo test --workspace` passes on the Mac (#1385).
- 2026-11-19: lesson checks and mini-case parts order their options like the bank (#1397): the order-puzzle shuffle they used put a key written first (97% of lesson checks) at A in 12% of 4-option steps and never in 2-option ones, and shuffled "None of the above"; now uniform, with the bank's rules for numeric and pointing options.
- 2026-11-19: tests keep out of the real profile (#1378): `prefs::data_dir()` is a scratch folder per test process, so `just check` on the Mac no longer rewrites the installed app's device prefs or opens its content packs (six tests failed there on the old pack); RUN.md's Mac folder is `app.batna`.
- 2026-11-19: «high-yield» in the tight-plan lines (Today, planner) is one LTR isolate with a word joiner after the hyphen, so RTL no longer breaks it as «-high / yield» at a line end (#1385).
- 2026-11-16: long-pair cue, authored MCQs (#1366): 1,214 wrong options in 452 MCQs across the nine courses rewritten the full way; MCQs 21.1% → 1.1%, ceiling 1.5%. The 25 left stay as printed: 10 with the options in the book quote, 2 whose options are the terms of a book table, and, to be safe, 6 tagged `revision` and 7 research items that read as printed exam questions. This closes #1366: case steps 33.8% → 0.0%, lesson mini-cases 40.7% → 0.2%, lesson checks 32.1% → 1.4%, MCQs 21.1% → 1.1%.
- 2026-11-16: long-pair cue, lesson checks (#1366): 1,009 wrong options in 489 lesson checks across the nine courses rewritten the full way; lesson checks 32.1% → 1.4%, ceiling 1.5%. The 23 left repeat what the book prints (21 printed questions, the research steps list in `res.L01.lesson2`, the example titles in `res.L03.lesson9`). Where one option clearly stands out as the longest it is now the key in 29% of checks (was 34%; chance 25%).
- 2026-11-16: long-pair cue, lesson mini-cases (#1366): 459 wrong options in 254 mini-case questions across the nine courses rewritten the full way; lesson mini-cases 40.7% → 0.2%, ceiling 0.5%. The one left is the book's printed question in `res.L06.lesson4`. Where one option clearly stands out as the longest, it is the key in 24% of mini-cases and 23% of case steps (chance 25–26%), so no reverse cue was created.
- 2026-11-16: long-pair cue, last five courses' case steps (#1366): 400 wrong options in 196 case steps of endo, geri, git, neph and rheum (and one left in hem) rewritten the full way; case steps 14.4% → 0.0%, ceiling 0.5%. Every course's case steps are done.
- 2026-11-16: long-pair cue, research (#1366): 72 wrong options in 36 res case steps rewritten the full way; case steps 17.0% → 14.4%, ceiling 14.5%. The three semester 1 courses (res, hem, hb) and dm are done.
- 2026-11-16: long-pair cue, hepatology (#1366): 139 wrong options in 70 hb case steps rewritten the full way; case steps 22.2% → 17.0%, ceiling 17.5%.
- 2026-11-16: long-pair cue, diabetes (#1366): 226 wrong options in 113 dm case steps rewritten the full way (every wrong option of the question, no new medical claim); case steps 30.4% → 22.2%, ceiling 22.5%.
- 2026-11-16: long-pair cue (#1366): `batna-tools cue` also counts questions where two options stand out by length and the key is one of them, with a ceiling per kind; the #1360 rewrites had moved the key from longest to second longest. First batch done the full way: 103 wrong options in 50 hematology case steps (every wrong option of the question, no new medical claim); case steps 33.8% → 30.4%. Also `hem.L11.118` step 1 said «him» of a woman.
- 2026-11-16: kept pictures part survives the clean-up (#1367): it was `pictures-<sha>.pack`, which `clear_downloads` removed on every up-to-date check, app download, install and channel switch, so pictures were fetched again each time; now `content.pictures-<sha>.pack`. The parts test runs those clean-ups between two content updates.
- 2026-11-16: Today says when a content update fixed items he marked ✗ (#1352 point 4): one note, «راجعهم دلوقتي» opens them in a session, «تمام» hides it (synced `verify.fixed_seen`; § 10 Content-check file).
- 2026-11-16: content pack in parts (#1354): `packs build` writes `batna-content-text.pack` and `batna-content-pictures.pack`; feeds list them as `content-text` / `content-pictures`; devices fetch the text and keep unchanged pictures, joined bytes checked against the signed full pack.
- 2026-11-16: § 11 Current state refreshed (#1355): release v2026.11.13, 1,059 lessons / 15,557 items / 936 pictures, review rounds since 11-13, open work; it now says where the release and content numbers come from.
- 2026-11-16: #1353: Settings › بياناتك shows the last backup on this device and a quiet line when it is old; lesson marks and places after a reset are stamped after the marker, so a lesson finished right after «ابدأ من الأول» reads as done even when the marker's time is ahead of this clock.
- 2026-11-16: longest-option cue rewrites in all 9 courses (#1349), worst lectures first: about 1,260 wrong options given the key's shape and length (4 keys trimmed), every lecture at or under a third per kind; case steps 52.8% → 13.9%, lesson checks 47.3% → 19.3%, lesson mini-case steps 54.2% → 13.2%; ceilings 14 / 19.5 / 13.5%. All `status: unverified`.
- 2026-11-16: full-text search (#1350): the Lessons screen and ⌘K find words inside lesson steps, cards and questions, open the lesson at the step with the word marked, and the item where it plays (§ 10 Full-text search).
- 2026-11-16: verdicts read key (#1352 point 3): Settings › Sync makes a key that reads only his ✓ ✎ ✗ marks (`GET /v1/verdicts`); `batna-tools verdicts --cloud` builds the fix list from Batna Cloud with `BATNA_VERDICTS_KEY` (§ 10 Content-check file, docs/CLOUD.md § 4.2).
- 2026-11-16: Updates: a channel with no feed (404, beta and stable today) is "nothing published here yet", not a network failure; picking one is refused with a note, and a device already on one gets one tap back to alpha (#1351).
- 2026-11-16: longest-option cue for every question with options (#1349): `batna-tools cue` counts case steps (52.8%), lesson checks (47.3%) and lesson mini-case steps (54.2%) beside MCQs (24.3%), with a ceiling per kind (25 / 53 / 47.5 / 54.5%) and `--kind` / `--list`; rewrites follow, worst lectures first (content rule 15).
- 2026-11-16: content-check export remembers the last file (synced `verify.exported`), shows marks not in it yet, sends it through the Android/Mac share menu in one tap, and Today mentions unsent ✗ after 3 days (#1352; § 10 Content-check file).
- 2026-11-16: res.L09 slide 62 (blank in the deck PDF) read from the lecture video at about 37:35: the «Essential» diagram of 8 informed-consent elements; new enumerate card res.L09.123 and a lesson4 step, both checked by hand (`quote-ok`) in the res verdicts.
- 2026-11-15: Settings › Sync «زامن دلوقتي» forces a sync now; the sync engine bounds connect/send waits, replaces silent sockets, caps its backoff at 1 minute and retries at once when the app comes back or the network returns (§ 10 Sync never stalls).
- 2026-11-15: What's new finishes #1340: a digest line per release (changes, courses, the busiest course), a box of lessons you had finished that the release changed (each opens), and changelog search with course and kind filters across every kept build.
- 2026-11-15: What's new groups a release by course (#1340): `changes/*.yaml` lines take an optional `scope` (course id or app area) and `open` (lesson, lecture or screen), carried in the feed; the sheet shows the app, then one folded row per course with counts, and a line opens its lesson (closing it brings the sheet back). A one-off pass scoped 1114 of 1199 existing lines; old feed lines get theirs by their Arabic text when a manifest is built. Digest line, "changed since you did it" and search are still open in #1340.
- 2026-11-15: «ابدأ من الأول» (#1341): reset progress for one course or the whole curriculum with one synced marker (`reset.<course>` / `reset.all`), nothing deleted, undo by removing it; backup first, refused under an open session or paper (§ 10 Start over).
- 2026-11-15: #1339: update sheet step views (download ring, installing, done, failed), size on the download button (sheet, banner, Settings), and a mobile-data confirm with «استنى الواي فاي» queueing the download for the next unmetered check.
- 2026-11-15: #1338: the "what's new" sheet shows failed downloads/installs (headline, detail, «جرّب تاني», manual steps for TooNew/KeyChanged) and «افتح الإذن» for NeedsPermission, from one shared `update::stage` used by Settings, banner and sheet; a failed update keeps its banner.
- 2026-11-15: «نزّلها» did nothing while the content pack was downloading (the tap lost the updater's one lock to the pack and was dropped silently); the pack now has its own lock and download/install taps wait for a running job instead of being dropped; the lessons row in Settings › Updates always has a line ("same as the app" or its own build) and says when a newer pack is downloading.
- 2026-11-15: every lesson has a figure step (backlog of #981 cleared on 2026-11-14), so a lesson with none now fails `validate` instead of warning; rheum.L19 lesson4 (pathology, kidney) moved before lesson3 (skin, joints) so lesson starts follow the book (#834).
- 2026-11-15: last pass of #1155 over the 79 photograph steps whose caption still names a place with no marks: all but one point at an arrow, label or panel letter the book prints, or describe the cell rather than a place; rheum.L16 feet given the two marks its card already had.
- 2026-11-15: dependency advisories green: `zip` 4 → 9 (`crates/anki`, RUSTSEC-2026-0367/0368/0369/0429) and `rsa` 0.9 → 0.10 + `sha2` 0.11 (`crates/server`, RUSTSEC-2023-0071; the `pkcs1v15` feature is now opt-in, keys decode with `BoxedUint`). The 6 remaining audit lines are warnings (unmaintained/unsound transitive crates, no fix upstream or GTK-only).
- 2026-11-15: Actions check: the two-pane study/bank split at 840px lets the side column shrink to 40% of the pane (`assets/desk.css`), and a book picture button is at least one tap target tall (`learn.css`), which turns the scheduled lesson and study browser check green again; the nightly Mac flake in `store::contention` now bounds the UI wait by `SYNC_BUSY` instead of 3x `UI_BUSY`.
- 2026-11-14: figure skip reasons that said "restates" for a diagram, algorithm or chart the lesson already rebuilds now say "rebuilt in the lesson as the <kind> step «title» on pN" (68 of 98), so the `validate` warning lists only figures given in words alone: 31, all research slides (#1156 closed).
- 2026-11-14: marks on the book's photographs where a caption points by position and the book prints no arrow (#1155): 344 pictures checked, 102 steps given marks, captions now point to the numbers; marks start hidden when a question follows (no new field). One PR per lecture (#1258–#1314).
- 2026-11-14: diagrams and algorithms given in words only now shown (#1156 part A): crops or SVG redraws in 24 lectures (#1192–#1309); 4 kept skipped as plain text in boxes. 39 lesson readings of uncaptioned pictures labelled «التفسير المقبول (مش في الكتاب)» (#1215–#1229).
- 2026-11-14: one recognition card/MCQ per photograph-kind book figure (#1154): 264 items from 326 pictures (62 skipped with reasons), `image:` on the same lesson file, all unverified (#1187–#1249).
- 2026-11-14: res.L15 slide 90 pie: caption gives the slide 89 table shares (24/40/20/16%); the printed labels (17/29/43/11%) match Oxyuris keyed as 15 instead of 5, so the table wins.
- 2026-11-14: dm.L03 lesson5 gains a Table 9.1 step, a micro/macroalbuminuria explain step and a check (p28; quote-ok lines in the dm verdicts).
- 2026-11-14: `batna-tools validate` warns (never fails) on a diagram, algorithm or chart whose skip reason says it "restates" the lesson's text, and prints the count with the other warnings; `batna-tools figures` lists them under its table (#1156).
- 2026-11-14: cards, MCQs and cases can carry a book picture (#1154): `image:` + `marks:` on the item, shown above the question in study, bank, cases and oral (marks after the answer), bank filter «اللي فيها صورة بس», pictures in the Anki export; `pack::SCHEMA` 4 → 5. Recognition items follow per lecture.
- 2026-11-14: `batna-tools lessons --warnings` lists lessons with no figure step (rule 10, #981: 131 of 1,059 on this date), and `--report`/`--summary` count them; hb.L12, hb.L16 and rheum.L05 recorded in `content/lesson-skips.yaml` (coverage reviewed, nothing uncited).
- 2026-11-14: book figures placed in every lecture (#983): 141 of 141 inventoried, 930 figures shown (book crops at WebP quality 50, a few marked or redrawn) and 1,415 skipped with reasons, one PR per lecture (#987–#1131). git.L11 TIPS and dm.L12 statin notes aligned with the book in #1132.
- 2026-11-14: marks on a lesson picture (#984): `marks:` on image figures (point, arrow, box, bracket; up to 8), drawn numbered over the picture with the labels listed under it, toggle «ورّيني العلامات» (key M, hidden before a question); `pack::SCHEMA` 3 → 4; `marks-browser.cjs` in the screens browser job.
- 2026-11-14: lesson images smaller and figures selective (Mohamed): only figures that add meaning (LESSONS.md rule 10 skip list widened); `figure-crop.py` saves WebP quality 50, aim ≤60 KB; new `shrink-images.py` re-encoded the existing images (lesson image folder about 13.0 → 8.0 MB). Research figures come from the slide decks (`figure-candidates.py res.LNN`, `figure-crop.py --lecture`).
- 2026-11-14: book figures rule (#983, Mohamed): every picture and diagram of the book in its lesson at its page, explained there (LESSONS.md rule 10 rewritten, § Book figures); `content/book-figures/` inventories checked by `validate` (`figures.rs`), `batna-tools figures` progress table, `scripts/content-tools/figure-candidates.py` worklist and contact sheets. No lecture inventoried yet.
- 2026-11-14: lesson browser check green again (#980): three clipped figure labels fixed (dm.L02, dm.L08, neph.L07); `screens-browser.cjs` now runs every check group after the layout pass and reports all failures together; new `lesson-figures.yml` runs the figure-label check on every PR that touches lessons.
- 2026-11-14: wide lessons (#828): width now counts the pages a lesson's steps cite (research: slides, limit 16), and `content/lesson-wide.yaml` lists 13 lessons wide on purpose with their reasons; res.L05.lesson5 split (retrospective cohort → lesson7), res.L12.lesson6 and res.L03.lesson4 topics corrected. Wide-lesson warnings 140 → 0.
- 2026-11-13: longest-option cue, nephrology (#816): 43 distractors made as long as their keys, every neph lecture at or under 25%; bank share 26.3% → 24.4%, ceiling 25%. Hepatology (32%) and geriatrics (33%) were already lower and are left for now.
- 2026-11-13: longest-option cue, rheumatology (#816): 47 distractors made as long as their keys, every rheum lecture but L03 (27%) at or under 25%; bank share 28.4% → 26.3%, ceiling 27%.
- 2026-11-13: longest-option cue, research (#816): 60 distractors made as long as their keys, every res lecture at or under 25%; bank share 31.1% → 28.4%, ceiling 29%.
- 2026-11-13: longest-option cue, diabetes and metabolism (#816): 67 distractors made as long as their keys, every dm lecture at or under 25%; bank share 34.0% → 31.1%, ceiling 31.5%.
- 2026-11-13: longest-option cue, endocrinology (#816): 29 distractors made as long as their keys, every endo lecture at or under 25%; bank share 35.3% → 34.0%, ceiling 34.5%.
- 2026-11-13: longest-option cue, gastroenterology (#816): 47 distractors made as long as their keys, every git lecture at or under 25%; bank share 37.4% → 35.3%, ceiling 36%.
- 2026-11-13: longest-option cue (#816): `batna-tools cue` and a line in `validate`; bank share 39.3% → 37.4% after rewriting 42 hematology distractors (every hem lecture at or under 25%); ceiling test at 38% (content rule 15).
- 2026-11-13: neph.L10 to the Hepatology bar: 4 → 5 lessons (UTI treatment and special groups → lesson5), reasons labelled «التفسير المقبول (مش في الكتاب)», words per page 152 → 225 on the `lessons --report` count, every page taught; p351 (review questions) skipped in `content/lesson-skips.yaml` (#827–#829).
- 2026-11-13: endo.L07 to the Hepatology bar: 6 → 10 lessons (lesson4 → lesson7 hypercalcaemia causes, lesson8 crisis; lesson5 → lesson9 maintenance; lesson6 → lesson10 pheo treatment), every list with its reason, every page cited, words per page 79 → 256; added to `content/lesson-skips.yaml` (#827–#829).
- 2026-11-13: neph.L09 to the Hepatology bar: 7 → 11 lessons (lesson4 → lesson8, lesson5 → lesson9, lesson6 → lesson10, lesson7 → lesson11), reasons labelled «التفسير المقبول (مش في الكتاب)», six new book-figure crops (dialysis, HLA, cross-match, three-signal), words per page 83 → 225 on the `lessons --report` count, the 9 pages without a step now taught; `neph.L09: {}` in `content/lesson-skips.yaml` (#827–#829).
- 2026-11-13: dm.L10 to the Hepatology bar: 3 lessons kept, reasons added to every list and labelled «التفسير المقبول (مش في الكتاب)», words per page 205 → 254; p129 (review questions only) listed in `content/lesson-skips.yaml` (#827–#829).
- 2026-11-13: endo.L06 to the Hepatology bar: 4 → 6 lessons (lesson1 split → lesson5 screening/patterns, lesson4 → lesson6 binding/RTH/algorithm), every list with its reason, words per page 148 → 236; added to `content/lesson-skips.yaml` (#827–#829).
- 2026-11-13: dm.L09 to the Hepatology bar: 5 → 9 lessons (sulfonylureas → lesson6, TZDs → lesson7, DPP-4 and oral GLP-1 → lesson8, the algorithm → lesson9), reasons labelled «التفسير المقبول (مش في الكتاب)», pp105 and 116 now taught, words per page 113 → 225; in `content/lesson-skips.yaml` (#827–#829).
- 2026-11-13: neph.L08 to the Hepatology bar: 7 → 17 lessons (lesson1 → lesson8 normal histology and lesson9 terms, lesson2 → lesson10, lesson3 → lesson11 and lesson12, lesson4 → lesson13, lesson5 → lesson14, lesson6 → lesson15 LCAT and lesson16 Fabry, lesson7 → lesson17), every case read line by line with reasons labelled «التفسير المقبول (مش في الكتاب)», 35 new book-figure crops, words per page 43 → 225 on the `lessons --report` count, the 37 pages without a step now taught; p198 (title page) skipped in `content/lesson-skips.yaml` (#827–#829).
- 2026-11-13: endo.L05 to the Hepatology bar: 5 → 8 lessons (lesson1 split → lesson6 markers/localization, lesson4 → lesson8 somatostatinoma/ectopic, lesson5 → lesson9 carcinoid treatment/syndromes), every list with its reason, words per page 105 → 226; p83 (scan images only) skipped in `content/lesson-skips.yaml` (#827–#829).
- 2026-11-13: hb.L14 to the depth bar: 5 → 6 lessons (lesson3 → lesson3 blood and sepsis + lesson6 IBD and granulomas), p267 (pregnancy imaging, six pregnancy-only diseases) and p260 coagulation taught, p273 (essay questions) skipped, words per page 182 → 222; in `content/lesson-skips.yaml` (#828, #829).
- 2026-11-13: hb.L13 to the depth bar: 8 → 13 lessons (lesson3 → lesson9 AIH regimens; lesson4 → lesson10 PBC clinical + lesson11 PBC treatment; lesson6 → lesson12 PSC emerging drugs; lesson8 → lesson13 IgG4 mimics and treatment), pp. 233–239 and 248 taught, p251 (essay questions) skipped, words per page 142 → 225; glossary gains MAdCAM; in `content/lesson-skips.yaml` (#828, #829).
- 2026-11-13: neph.L07 to the Hepatology bar: 7 → 13 lessons (lesson1 → lesson8, lesson2 → lesson9, lesson3 → lesson10, lesson5 → lesson11, lesson6 → lesson12, lesson7 → lesson13), reasons labelled «التفسير المقبول (مش في الكتاب)», seven new drawings, words per page 75 → 225 on the `lessons --report` count, the 10 pages without a step now taught; in `content/lesson-skips.yaml` (#827–#829).
- 2026-11-13: dm.L08 to the Hepatology bar: 3 → 5 lessons (food groups split → lesson4, glycaemic index split → lesson5), reasons labelled «التفسير المقبول (مش في الكتاب)», p91 now taught, words per page 101 → 228; in `content/lesson-skips.yaml` (#827–#829).
- 2026-11-13: rheum.L21 to the Hepatology bar: 3 → 4 lessons (lesson2 renal/GI/heart → lesson4), reasons labelled «التفسير المقبول (مش في الكتاب)», two new SVGs, words per page 146 → 281, explain steps without a reason 8/10 → 0/12; p353 (review MCQs) skipped (#827–#829).
- 2026-11-13: rheum.L05 to the Hepatology bar: 2 → 3 lessons (lesson1 split → lesson3 for T and B cell tolerance; the two principal factors moved into lesson1), reasons labelled «التفسير المقبول (مش في الكتاب)», one new SVG figure, words per page 165 → 367 on the `lessons --report` count; p77 (agenda) now taught, no pages left without a step (#827–#829).
- 2026-11-13: dm.L07 to the Hepatology bar: 4 → 6 lessons (risk + pathogenesis split → lesson5, silent signs split → lesson6), reasons labelled «التفسير المقبول (مش في الكتاب)», 3 new SVG figures, HF on p86 corrected to high frequency, words per page 135 → 250; in `content/lesson-skips.yaml` (#827–#829).
- 2026-11-13: rheum.L04 to the Hepatology bar: 3 → 4 lessons (lesson2 split → lesson4 for CAPS and work-up; the Sapporo criteria moved beside the antibodies), reasons labelled «التفسير المقبول (مش في الكتاب)», one new SVG figure, words per page 164 → 286 on the `lessons --report` count; p76 (book MCQs) skipped in `content/lesson-skips.yaml` (#827–#829).
- 2026-11-13: endo.L04 to the Hepatology bar: 7 → 13 lessons (heart failure moved from lesson1 to lesson2, lesson5 → lesson8, lesson6 → lesson9/lesson10, lesson7 → lesson11/lesson12/lesson13), every list with its reason, a new cirrhosis figure, words per page 82 → 225, pp55/70/72/75 now taught; p71 (word-for-word repeat) and p76 (review questions) skipped in `content/lesson-skips.yaml` (#827–#829).
- 2026-11-13: rheum.L03 to the Hepatology bar: 5 → 7 lessons (lesson3 split → lesson6 for type I treatment, lesson5 → lesson7 for type IV), reasons labelled «التفسير المقبول (مش في الكتاب)», two new SVG figures, words per page 105 → 266 on the `lessons --report` count; p67 (book MCQs) skipped in `content/lesson-skips.yaml` (#827–#829).
- 2026-11-13: rheum.L20 to the Hepatology bar: 6 → 8 lessons (lesson1 → 7, lesson5 → 8; imaging moved from lesson3 to lesson4), reasons labelled «التفسير المقبول (مش في الكتاب)», five new SVGs, words per page 105 → 236, explain steps without a reason 18/21 → 0/26; fixed "PT" expanded as prothrombin time in the non-drug step (#827–#829).
- 2026-11-13: rheum.L19 to the Hepatology bar: 5 → 8 lessons (lesson1 → 6, lesson2 pathology → lesson4, lesson4 → 7, lesson5 → 8), reasons labelled «التفسير المقبول (مش في الكتاب)», five new SVGs, words per page 130 → 269, explain steps without a reason 18/20 → 0/23; p325 (review MCQs) skipped (#827–#829).
- 2026-11-13: hb.L11 reviewed for depth: already 576 words per page; reasons labelled on the last two lists; lesson1 and lesson2 keep three short topics each (noted in the file, no split for a 7-page lecture with 4 lessons); in `content/lesson-skips.yaml` (#828, #829).
- 2026-11-13: rheum.L13 to the Hepatology bar: 3 → 6 lessons (lesson1 split → lesson4 and lesson5, lesson3 → lesson6), a reason for every list labelled «التفسير المقبول (مش في الكتاب)» where the book gives none, three new figures, all ten book MCQs as checks, words per page 124 → 300; pp218–220 (MCQ keys) skipped in `content/lesson-skips.yaml` (#827–#829).
- 2026-11-13: hem.L08 to the Hepatology bar: 5 → 9 lessons (lesson2 → lesson6, lesson3 → lesson7, lesson4 → lesson8, lesson5 → lesson9), reasons labelled «التفسير المقبول (مش في الكتاب)», three book photo crops from p127 (a photo-only page), three new SVGs, p132 taught, words per page 126 → 292 on the `lessons --report` count; added to `content/lesson-skips.yaml` (#827–#829).
- 2026-11-13: dm.L06 to the Hepatology bar: 3 → 4 lessons (stages and neuro exam split → lesson4), reasons labelled «التفسير المقبول (مش في الكتاب)», words per page 127 → 242; in `content/lesson-skips.yaml` (#827–#829).
- 2026-11-13: geri.L13 to the Hepatology bar: 5 → 6 lessons (goals move from lesson1 to lesson2, lesson5 split → lesson6 for the markers), reasons labelled «التفسير المقبول (مش في الكتاب)», tricyclic side effects now include constipation as the book lists, words per page 161 → 328 on the `lessons --report` count; in `content/lesson-skips.yaml` (#827–#829).
- 2026-11-13: neph.L06 to the Hepatology bar: 5 → 9 lessons (lesson1 split → lesson6, lesson2 → lesson7, lesson4 → lesson8, lesson5 → lesson9), reasons labelled «التفسير المقبول (مش في الكتاب)», four new drawings, words per page 159 → 425 on the `lessons --report` count; in `content/lesson-skips.yaml` (#827–#829).
- 2026-11-13: geri.L12 to the Hepatology bar: 3 → 4 lessons (lesson1 split → lesson4: EASI and barriers), reasons labelled «التفسير المقبول (مش في الكتاب)», the six EASI questions, words per page 139 → 286 on the `lessons --report` count; in `content/lesson-skips.yaml` (#827–#829).
- 2026-11-13: hb.L10 to the depth bar: 5 → 8 lessons (lesson1 split → lesson6: presentation; lesson4 → lesson7: liver support; lesson5 → lesson8: primary vs secondary ALF and King's College), reasons labelled «التفسير المقبول (مش في الكتاب)», words per page 249 → 308; in `content/lesson-skips.yaml` (#828, #829).
- 2026-11-13: git.L02 to the Hepatology bar: 5 → 9 lessons (lesson1 → 6, lesson2 → 7, lesson3 → 8, lesson5 → 9), reasons labelled «التفسير المقبول (مش في الكتاب)», 13 book figures, every page cited (p75 questions page skipped), words per page 63 → 227 on the `lessons --report` count; `git.L02` in `content/lesson-skips.yaml` (#827–#829).
- 2026-11-13: git.L06 to the Hepatology bar: 5 → 8 lessons (lesson3 → 6; lesson4 → 7; lesson5 → 8), reasons labelled «التفسير المقبول (مش في الكتاب)», 1 book figure (p219 perianal fistula MRI), every page cited, words per page 141 → 261 on the `lessons --report` count; `git.L06` in `content/lesson-skips.yaml` (#827–#829).
- 2026-11-13: git.L05 to the Hepatology bar: 4 → 9 lessons (lesson1 → 5; lesson2 → 6; lesson3 → 7; lesson4 → 8, 9), reasons labelled «التفسير المقبول (مش في الكتاب)», every page cited (p205 questions page skipped), words per page 73 → 248 on the `lessons --report` count; `git.L05` in `content/lesson-skips.yaml` (#827–#829).
- 2026-11-13: git.L04 to the Hepatology bar: 7 → 15 lessons (lesson1 → 8; lesson2 → 9, 10; lesson3 → 11; lesson4 → 12; lesson6 → 13, 14; lesson7 → 15), reasons labelled «التفسير المقبول (مش في الكتاب)», every page cited (p184 questions page skipped), words per page 91 → 280 on the `lessons --report` count; `git.L04` in `content/lesson-skips.yaml` (#827–#829).
- 2026-11-13: git.L03 to the Hepatology bar: 7 → 16 lessons (lesson1 → 8, 9; lesson2 → 10, 11; lesson3 → 12; lesson4 → 13; lesson5 → 14, 15; lesson6 → 16), reasons labelled «التفسير المقبول (مش في الكتاب)», 3 book figures, every page cited, words per page 91 → 225 on the `lessons --report` count; `git.L03` in `content/lesson-skips.yaml` (#827–#829).
- 2026-11-13: git.L01 to the Hepatology bar: 6 → 12 lessons (lesson1 → 7, lesson3 → 8, lesson4 → 9 and 11, lesson5 → 10, lesson6 → 12), reasons labelled «التفسير المقبول (مش في الكتاب)», 6 book figures + 3 drawings, every page cited, words per page 88 → 227 on the `lessons --report` count; `git.L01` in `content/lesson-skips.yaml` (#827–#829).
- 2026-11-13: rheum.L18 to the Hepatology bar: 3 → 5 lessons (lesson2 → 4, lesson3 → 5), reasons labelled «التفسير المقبول (مش في الكتاب)», two new SVGs, words per page 172 → 298, explain steps without a reason 7/13 → 0/13 (#827–#829).
- 2026-11-13: geri.L11 to the Hepatology bar: 5 → 7 lessons (lesson4 split → lesson6, lesson5 split → lesson7), reasons labelled «التفسير المقبول (مش في الكتاب)», four new figures, p189 now taught, words per page 113 → 235 on the `lessons --report` count; in `content/lesson-skips.yaml` (#827–#829).
- 2026-11-13: endo.L03 to the Hepatology bar: 4 → 6 lessons (lesson1 split → lesson5, lesson4 → lesson6), every list with its reason, three new figures, words per page 142 → 274; p42 (review questions) skipped in `content/lesson-skips.yaml` (#827–#829).
- 2026-11-13: hem.L07 to the Hepatology bar: 5 → 8 lessons (lesson1 → lesson6, lesson2 → lesson7, lesson4 → lesson8; supportive moved to lesson4), reasons labelled «التفسير المقبول (مش في الكتاب)», three new SVGs, words per page 172 → 301 on the `lessons --report` count; added to `content/lesson-skips.yaml` (#827–#829).
- 2026-11-13: dm.L21 to the Hepatology bar: 4 → 5 lessons (lesson1 split → lesson5 secondary causes), reasons labelled «التفسير المقبول (مش في الكتاب)», words per page 132 → 272 on the `lessons --report` count, no uncited pages; listed in `content/lesson-skips.yaml` (#827–#829).
- 2026-11-13: dm.L22 to the Hepatology bar: 3 → 4 lessons (lesson1 split → lesson4 pleiotropic effects and JUPITER), reasons labelled «التفسير المقبول (مش في الكتاب)», words per page 112 → 225 on the `lessons --report` count, no uncited pages; p281–282 skipped in `content/lesson-skips.yaml` because the book's printed pages jump from 280 to 283 (#827–#829).
- 2026-11-13: dm.L23 to the Hepatology bar: 4 → 7 lessons (new lesson5 diabetes, lesson6 lower is better and unmet need, lesson7 bempedoic acid), reasons labelled «التفسير المقبول (مش في الكتاب)», words per page 110 → 226 on the `lessons --report` count, p293 and p300 now cited; listed in `content/lesson-skips.yaml` (#827–#829).
- 2026-11-13: dm.L20 to the Hepatology bar: 3 → 5 lessons (lesson2 split → lesson4, lesson3 split → lesson5), reasons labelled «التفسير المقبول (مش في الكتاب)», three new figures, words per page 149 → 381 on the `lessons --report` count, no uncited pages; listed in `content/lesson-skips.yaml` (#827–#829).
- 2026-11-13: rheum.L14 to the Hepatology bar: 4 → 7 lessons (new lesson5, lesson6 and lesson7 split off the old four; ids kept, order kept), a reason for every list labelled «التفسير المقبول (مش في الكتاب)» where the book gives none, three new figures, the ten book MCQs as checks at their answer pages, words per page 121 → 282; pp229–232 (MCQ keys) skipped in `content/lesson-skips.yaml` (#827–#829).
- 2026-11-13: rheum.L15 to the Hepatology bar: 3 → 5 lessons (new lesson4 split off lesson1 with the imaging from lesson2, new lesson5 split off lesson3; ids kept, order kept), a reason for every list labelled «التفسير المقبول (مش في الكتاب)» where the book gives none, book MCQ 1 as a check, words per page 146 → 322; p240 (MCQs without a key) skipped in `content/lesson-skips.yaml`; glossary gains DMOAD (#827–#829).
- 2026-11-13: rheum.L12 to the Hepatology bar: 5 → 10 lessons (lesson1 split → lesson6, lesson3 → lesson7, lesson4 → lesson8, lesson5 → lesson9 and lesson10), a reason for every list labelled «التفسير المقبول (مش في الكتاب)» where the book gives none, six new figures, words per page 158 → 374; p210 (review MCQs) skipped in `content/lesson-skips.yaml` (#827–#829).
- 2026-11-13: rheum.L17 to the Hepatology bar: 5 → 9 lessons (lesson1 → 6, lesson2/3 → 7, lesson4 → 8, lesson5 → 9), reasons labelled «التفسير المقبول (مش في الكتاب)», four new SVGs, words per page 119 → 270, explain steps without a reason 23/27 → 0/31; p300 now taught (#827–#829).
- 2026-11-13: dm.L18 to the Hepatology bar: 4 → 8 lessons (lesson2 split → lesson5 pathogenesis and acute treatment, lesson3 → lesson6 xanthine oxidase inhibitors, lesson4 → lesson7 tophi and kidney and lesson8 workup), reasons labelled «التفسير المقبول (مش في الكتاب)», four new figures, p245 now taught, words per page 159 → 340 on the `lessons --report` count; listed in `content/lesson-skips.yaml` (#827–#829).
- 2026-11-13: rheum.L11 to the Hepatology bar: 4 → 7 lessons (lesson1 split → lesson5, lesson3 → lesson6, lesson4 → lesson7), a reason for every list labelled «التفسير المقبول (مش في الكتاب)» where the book gives none, four new figures, book MCQs as checks, words per page 91 → 307; p196 (review MCQs) skipped in `content/lesson-skips.yaml` (#827–#829).
- 2026-11-13: rheum.L02 to the Hepatology bar: 7 → 9 lessons (lesson3 split → lesson8; the p45–47 summary from lesson5 and lesson6 → lesson9), reasons labelled «التفسير المقبول (مش في الكتاب)», two new SVG figures, words per page 96 → 232 on the `lessons --report` count; p51 (book questions) skipped in `content/lesson-skips.yaml` (#827–#829).
- 2026-11-13: rheum.L01 to the Hepatology bar: 5 → 8 lessons (lesson1 split → lesson6, lesson2 → lesson7, lesson5 → lesson8), reasons labelled «التفسير المقبول (مش في الكتاب)», three new SVG figures, words per page 96 → 238 on the `lessons --report` count; p22 (book MCQs) skipped in `content/lesson-skips.yaml` (#827–#829).
- 2026-11-13: hem.L03 to the Hepatology bar: 7 → 12 lessons (lesson3 → lesson8 thalassaemia treatment, lesson4 → lesson9 sickle labs/treatment, lesson5 → lesson10 AIHA, lesson6 → lesson11 HUS, lesson7 → lesson12 PNH DD/treatment), pages 44 and 49 now taught, 9 new figures and 4 cases; words per page 95 → 226; listed in `content/lesson-skips.yaml` (#827–#829).
- 2026-11-13: dm.L19 to the Hepatology bar: 3 → 5 lessons (lesson1 split → lesson4 metabolism and reverse transport, lesson2 split → lesson5 HDL and Lp(a)), reasons labelled «التفسير المقبول (مش في الكتاب)», a new Lp(a) figure, words per page 198 → 356 on the `lessons --report` count; listed in `content/lesson-skips.yaml` (#827–#829).
- 2026-11-13: dm.L17 to the Hepatology bar: 6 → 8 lessons (lesson2 split → lesson7 risk factors and symptoms, lesson6 split → lesson8 monitoring), reasons labelled «التفسير المقبول (مش في الكتاب)», two new figures, every page 214–232 cited, words per page 150 → 274 on the `lessons --report` count; listed in `content/lesson-skips.yaml` (#827–#829).
- 2026-11-13: hb.L09 to the depth bar: 7 → 9 lessons (HRS lesson6 split → lesson8, SBP/SFP lesson7 split → lesson9), p162 (HRS-non-AKI, clinical picture) taught, reasons labelled «التفسير المقبول (مش في الكتاب)», words per page 222 → 251; in `content/lesson-skips.yaml` (#828, #829).
- 2026-11-13: dm.L16 to the Hepatology bar: 4 → 5 lessons (lesson2 split → lesson5, Case 3 HHS), every case read with its reasons labelled «التفسير المقبول (مش في الكتاب)», three new figures, all pages 196–213 cited, words per page 71 → 255 on the `lessons --report` count; listed in `content/lesson-skips.yaml` (#827–#829).
- 2026-11-13: hb.L15 lessons split to the lesson-count rule: 7 → 10 (lesson5 → lesson8 ERCP and surgery, lesson7 → lesson9 and lesson10 cysts), pp. 304 and 307 taught (book figure p307), p310 skipped as references; words per page 205 → 247 on the `lessons --report` count (#828, #829).
- 2026-11-13: hem.L06 to the Hepatology bar: 5 → 8 lessons (lesson1 → lesson6, lesson2 → lesson7, lesson4 → lesson8), reasons labelled «التفسير المقبول (مش في الكتاب)», book figures p85 and p88, three new SVGs, words per page 124 → 235 on the `lessons --report` count; added to `content/lesson-skips.yaml` (#827–#829).
- 2026-11-13: hb.L01 lessons split for #828/#829: 7 → 10 (lesson3 → +lesson8 further decompensation/HCC/ACLF, lesson4 → +lesson9 labs, lesson6 → +lesson10 transplant/ACLF treatment), p22 now cited, practice cards follow their pages; words per page 219 → 281; lecture added to `content/lesson-skips.yaml`.
- 2026-11-13: rheum.L16 to the Hepatology bar: 7 → 13 lessons (lesson1 → 8, lesson4 → 9, lesson5 → 10, lesson6 → 11, lesson7 → 12 and 13), reasons labelled «التفسير المقبول (مش في الكتاب)», book joint figure p243 and four new SVGs, words per page 102 → 238, explain steps without a reason 27/38 → 3/53; p278 (review questions) skipped (#827–#829).
- 2026-11-13: dm.L11 to the Hepatology bar: 4 → 5 lessons (lesson1 split → lesson5), p133 taught with the book's insulin action curves, reasons labelled «التفسير المقبول (مش في الكتاب)», words per page 113 → 263; in `content/lesson-skips.yaml` (#827–#829).
- 2026-11-13: endo.L02 to the Hepatology bar: 6 → 8 lessons (lesson4 split → lesson7, lesson5 → lesson8), every list with its reason, four new figures, words per page 121 → 238; p30 (review questions) skipped in `content/lesson-skips.yaml` (#827–#829).
- 2026-11-13: endo.L01 to the Hepatology bar: 5 → 8 lessons (lesson2 split → lesson6, lesson3 → lesson7, lesson5 → lesson8), every list with its reason, three new figures, words per page 202 → 349; added to `content/lesson-skips.yaml` (#827–#829).
- 2026-11-13: neph.L01 to the Hepatology bar: 6 → 9 lessons (lesson1 split → lesson2 takes Henderson, lesson2 split → lesson7, lesson3 split → lesson8, lesson5 split → lesson9), reasons labelled «التفسير المقبول (مش في الكتاب)», 4 new figures, words per page 142 → 278 on the `lessons --report` count; glossary gains ENaC and NH3 (#827–#829).
- 2026-11-13: git.L11 to the Hepatology bar: 4 → 7 lessons (lesson1 split → lesson5 takes the causes; lesson3 split → lesson6 takes endoscopy, the management order moved to lesson2; lesson4 split → lesson7 takes risk, Child-Pugh, MELD, screening and rebleeding prevention), reasons labelled «التفسير المقبول (مش في الكتاب)», p311 MELD now taught, words per page 176 → 326; p312 (review questions) skipped (#827–#829).
- 2026-11-13: neph.L02 to the Hepatology bar: 6 → 15 lessons in book order (lesson1 → lesson7, lesson8; lesson2 → lesson9; lesson3 → lesson10, lesson15; lesson4 → lesson11; lesson5 → lesson12, lesson13; lesson6 → lesson14), every list given its reason labelled «التفسير المقبول (مش في الكتاب)», 10 new figures, pages 27, 38, 43, 52, 60 and 66 now cited, words per page 77 → 246 on the `lessons --report` count; glossary gains G3aA2 and NH4 (#827–#829).
- 2026-11-13: neph.L03 to the Hepatology bar: 3 → 6 lessons in book order (lesson1 → lesson4; lesson2 → lesson5; lesson3 → lesson6), every list given its reason labelled «التفسير المقبول (مش في الكتاب)», 2 new figures (CRS-2 vicious circle, diuretic resistance along the nephron), NKCC2 in the glossary, words per book page 163 → 365, no page without a step (#955).
- 2026-11-13: neph.L04 to the Hepatology bar: 4 → 7 lessons in book order (lesson1 → lesson5; lesson3 → lesson6; lesson4 → lesson7), every list given its reason labelled «التفسير المقبول (مش في الكتاب)», 2 new figures (pressure natriuresis, angiotensin II on the efferent arteriole in renal artery stenosis), page 93 now taught, page 97 skipped (two unlabelled stent-graft X-rays), words per book page 113 → 268.
- 2026-11-13: neph.L05 to the Hepatology bar: 4 → 8 lessons in book order (lesson1 → lesson5; lesson2 → lesson6; lesson3 → lesson7; lesson4 → lesson8), every list given its reason labelled «التفسير المقبول (مش في الكتاب)», page 119 now taught, words per book page 77 → 227.
- 2026-11-13: git.L10 to the Hepatology bar: 6 → 8 lessons (lesson1 split → lesson7 takes the dysphagia classification; lesson6 split → lesson8 takes the GERD treatment ladder), reasons labelled «التفسير المقبول (مش في الكتاب)», dysphagia tree and Barrett ladder figures, words per page 113 → 225; every page cited (#827–#829).
- 2026-11-13: git.L09 to the Hepatology bar: 3 → 6 lessons (lesson1 split → lesson4 takes protein, carbohydrate and the mucosal phase; lesson2 split → lesson5 takes the clinical picture; lesson3 split → lesson6 takes absorption tests and imaging), reasons labelled «التفسير المقبول (مش في الكتاب)», fat-loss and anemia-type figures, words per page 142 → 290; every page cited (#827–#829).
- 2026-11-13: git.L08 to the Hepatology bar: 4 → 6 lessons (lesson1 split → lesson5 takes the clinical picture; lesson4 split → lesson6 takes bacterial overgrowth, tropical sprue and short bowel), reasons labelled «التفسير المقبول (مش في الكتاب)», Whipple and short-bowel figures, words per page 161 → 288; every page cited (#827–#829).
- 2026-11-13: git.L07 to the Hepatology bar: 3 → 4 lessons (lesson1 split → lesson4; Table 2 moved to lesson3), reasons labelled «التفسير المقبول (مش في الكتاب)», Treitz figure, words per page 196 → 354; p233 (review questions) skipped (#827–#829).
- 2026-11-13: geri.L10 to the Hepatology bar: 4 → 7 lessons (lesson1 → lesson2 takes the classification, lesson2 split → lesson5, lesson3 split → lesson6, lesson4 split → lesson7), reasons labelled «التفسير المقبول (مش في الكتاب)», alveolar wall and nintedanib figures, p185 now taught, words per page 113 → 271 on the `lessons --report` count; in `content/lesson-skips.yaml` (#827–#829).
- 2026-11-13: dm.L01 to the Hepatology bar: 6 → 9 lessons (lesson1 split → lesson7 classification, lesson4 → lesson8 A1C, lesson5 → lesson9 glycosuria/polyuria), reasons labelled «التفسير المقبول (مش في الكتاب)», three new drawings; words per page 154 → 317 on the `lessons --report` count; in `content/lesson-skips.yaml` (#827–#829).
- 2026-11-13: dm.L02 to the Hepatology bar: 4 → 5 lessons (lesson2 split → lesson5 weight loss, p21–23), reasons labelled «التفسير المقبول (مش في الكتاب)», a weight staircase drawing; words per page 188 → 273 on the `lessons --report` count; in `content/lesson-skips.yaml` (#827–#829).
- 2026-11-13: dm.L03 to the Hepatology bar: 4 → 5 lessons (lesson1 split → lesson5 DKD screening, p28–29), reasons labelled «التفسير المقبول (مش في الكتاب)», a DKD road drawing; words per page 173 → 270 on the `lessons --report` count; p36 (review questions) skipped with a reason in `content/lesson-skips.yaml` (#827–#829).
- 2026-11-13: lesson tables: an opened hidden cell in the first column (a row header) now carries `data-opened` like the other cells, so it turns green and `a_table_hides_cells_until_tapped` no longer fails when it claims such a table (geri.L07, hem.L02, res.L07 and others hide column 0).
- 2026-11-13: dm.L04 to the Hepatology bar: 4 → 6 lessons (lesson4 split → lesson5 lipids, p46–47, and lesson6 statin choice and antiplatelet, p48–50), reasons labelled «التفسير المقبول (مش في الكتاب)», a risk ladder and an LDL goal drawing; words per page 93 → 227 on the `lessons --report` count; p50 essay plan now cited; in `content/lesson-skips.yaml` (#827–#829).
- 2026-11-13: dm.L05 to the Hepatology bar: 4 → 8 lessons (lesson1 → lesson5 Wagner and screening, lesson2 → lesson6 deformity and Charcot, lesson3 → lesson7 vascular and investigations, lesson4 → lesson8 amputation, conclusion and the p65 book questions), reasons labelled «التفسير المقبول (مش في الكتاب)», three new drawings; words per page 158 → 278 on the `lessons --report` count; no wide-lesson warnings left; in `content/lesson-skips.yaml` (#827–#829).
- 2026-11-13: hem.L02 to the Hepatology bar: 4 → 5 lessons (lesson3 split → lesson5: MCV table + aplastic anaemia, p15), onset step moved to lesson2, new RI and haemolysis reveals, MCV ruler figure; words per page 204 → 280; listed in `content/lesson-skips.yaml` (#827–#829).
- 2026-11-13: hem.L04 to the Hepatology bar: 3 → 5 lessons (lesson2 split → lesson4: blood film, p66; lesson3 split → lesson5: other counts, p68–69), reasons labelled «التفسير المقبول (مش في الكتاب)», book marrow section p60 (`img/hem/L04-marrow-section.webp`), words per page 106 → 227 on the `lessons --report` count; in `content/lesson-skips.yaml` (#827–#829).
- 2026-11-13: geri.L06 to the Hepatology bar: 5 → 6 lessons (lesson5 split → lesson6), reasons labelled «التفسير المقبول (مش في الكتاب)», 3 new SVG figures, words per page 129 → 302 on the `lessons --report` count; in `content/lesson-skips.yaml` (#827–#829).
- 2026-11-13: geri.L07 to the Hepatology bar: 5 → 8 lessons (lesson1 split → lesson6, lesson7; lesson2 split → lesson8), reasons labelled «التفسير المقبول (مش في الكتاب)», new SVG figures, words per page 91 → 233 on the `lessons --report` count; pp 125, 127–130 skipped with reasons in `content/lesson-skips.yaml` (#827–#829).
- 2026-11-13: geri.L08 to the Hepatology bar: 6 → 8 lessons (new lesson7 from parts of lesson1 and lesson2, lesson4 split → lesson8), reasons labelled «التفسير المقبول (مش في الكتاب)», new SVG figures, words per page 94 → 226 on the `lessons --report` count; every page cited, in `content/lesson-skips.yaml` (#827–#829).
- 2026-11-13: geri.L09 to the Hepatology bar: 4 → 6 lessons (lesson1 split → lesson5, lesson3 split → lesson6), reasons labelled «التفسير المقبول (مش في الكتاب)», 3 new SVG figures, words per page 105 → 309 on the `lessons --report` count; pp 167–168 (references, review questions) skipped with reasons in `content/lesson-skips.yaml` (#827–#829).
- 2026-11-13: hem.L10 to the Hepatology bar: 5 → 8 lessons (lesson3 split → lesson6, lesson4 → lesson7, lesson5 → lesson8), reasons labelled «التفسير المقبول (مش في الكتاب)», four new SVGs, words per page 131 → 258 on the `lessons --report` count; added to `content/lesson-skips.yaml` (#827–#829).
- 2026-11-13: geri.L05 to the Hepatology bar: 3 → 4 lessons (lesson1 split → lesson4 ischaemic stroke and risk factors), reasons labelled «التفسير المقبول (مش في الكتاب)», words per page 208 → 314 on the `lessons --report` count; added to `content/lesson-skips.yaml` (#827–#829).
- 2026-11-13: geri.L04 to the Hepatology bar: 6 → 9 lessons (lesson2 split → lesson7 risk/diagnosis, lesson5 → lesson8 three Ds/treatment, lesson6 → lesson9 depression treatment), reasons labelled «التفسير المقبول (مش في الكتاب)», book AD pathways figure p60, words per page 87 → 225 on the `lessons --report` count, pages 60/72/81/83 now cited; added to `content/lesson-skips.yaml` (#827–#829).
- 2026-11-13: geri.L03 to the Hepatology bar: 5 → 6 lessons (lesson1 split → lesson6, the kidney and drug dosing), reasons labelled «التفسير المقبول (مش في الكتاب)», words per page 162 → 248 on the `lessons --report` count; added to `content/lesson-skips.yaml` (#827–#829).
- 2026-11-13: geri.L02 to the Hepatology bar: 4 → 6 lessons (lesson1 split → lesson5, lesson2 split → lesson6), reasons labelled «التفسير المقبول (مش في الكتاب)», book renal corpuscle figure p27, words per page 131 → 227 on the `lessons --report` count; added to `content/lesson-skips.yaml` (#827–#829).
- 2026-11-13: hb.L20 lessons split to the lesson-count rule: 6 → 7 (lesson1 → lesson7 screening, assessment and dry weight), p419 skipped (blank), every explain gives its reason, labelled «التفسير المقبول (مش في الكتاب)» where the book has none; words per page 214 → 252 on the `lessons --report` count (#828, #829).
- 2026-11-13: geri.L01 to the Hepatology bar: 6 → 7 lessons (lesson5 split → lesson7), reasons labelled «التفسير المقبول (مش في الكتاب)», systolic/diastolic SVG, PS (5) case on p24, words per page 144 → 243 on the `lessons --report` count; added to `content/lesson-skips.yaml` (#827–#829).
- 2026-11-13: hb.L19 lessons split to the lesson-count rule: 5 → 9 (lesson1 → lesson6 pathogenesis, lesson4 → lesson7 complications and lesson8 diagnosis and imaging pp. 390–396, lesson5 → lesson9 p397, differential diagnosis, first aid and post-cholecystectomy), imaging pages 394–397 taught with two book crops plus a p388 crop, pp. 393 and 401 skipped with reasons, reasons labelled «التفسير المقبول (مش في الكتاب)»; words per page 132 → 235 on the `lessons --report` count (#828, #829).
- 2026-11-13: web deploy fixed after Rust 1.100: `scripts/web/build.sh` finds the content pack by package id, since cargo now writes build output to `build/batna-app/<hash>/` (deploys had failed since #821).
- 2026-11-13: res.L14 lessons already teach every slide that carries a card; the title and thank-you slides are listed in `content/lesson-skips.yaml`, so an uncited slide is now an error for this lecture (part of #829).
- 2026-11-13: res.L20 lessons cover every slide that carries a card (6 → 8 lessons: new lesson7 p-value vs CI and the forest plot, lesson8 checklists by design with STARD); the other slides are listed in `content/lesson-skips.yaml` (part of #829).
- 2026-11-13: res.L19 lessons cover every slide that carries a card (7 → 11 lessons: new lesson8 skills and information mastery, lesson9 the 5 As and building PICO, lesson10 PICO examples, lesson11 appraising validity); the other slides are listed in `content/lesson-skips.yaml` (part of #829).
- 2026-11-13: res.L18 lessons cover every slide that carries a card (steps for slides 11, 14, 29, 33, 34 and 35); the other slides are listed in `content/lesson-skips.yaml` (part of #829).
- 2026-11-13: res.L17 lessons cover every slide that carries a card (new step for slide 18; slide 7 cards practised only in the lesson that cites it); the title slide is listed in `content/lesson-skips.yaml` (part of #829).
- 2026-11-13: res.L16 lessons cover every slide that carries a card (steps for slides 6, 9, 28 and 31); the other slides are listed in `content/lesson-skips.yaml` (part of #829).
- 2026-11-13: res.L15 lessons cover every slide that carries a card: lesson3 split (new lesson8, building intervals) and lesson6 split (new lesson9, the mode and choosing a measure), 45 cards now taught in their lesson; the other slides are listed in `content/lesson-skips.yaml` (part of #829).
- 2026-11-13: res.L13 lessons cover every slide that carries a card: lesson8 split (new lesson10, the journal article reference), 15 new steps; the other slides are listed in `content/lesson-skips.yaml` (part of #829).
- 2026-11-13: res.L12 lessons cover every slide that carries a card: lesson6 split (new lesson7, quiz review), 13 new steps; the other slides are listed in `content/lesson-skips.yaml` (part of #829).
- 2026-11-13: res.L11 lessons cover every slide that carries a card: lesson3 split (new lesson7, cluster and multistage), 20 new steps and quiz checks; the other slides are listed in `content/lesson-skips.yaml` (part of #829).
- 2026-11-13: res.L10 lessons cover every slide that carries a card: lesson4 split (new lesson9, closed questions and rating scales), lesson7 split (new lesson10, key words to summary), 27 new steps; the other slides are listed in `content/lesson-skips.yaml` (part of #829).
- 2026-11-13: res.L09 lessons cover every slide that carries a card: 6 → 12 lessons (new lesson7-12: history, benefits and justice, REC why, REC process, plagiarism forms, citing yourself and references), a step for each such slide; the other slides are listed in `content/lesson-skips.yaml` (part of #829).
- 2026-11-13: res.L08 lessons cover every slide that carries a card: lesson4 split (new lesson6, design problems on slides 41-51), 18 new steps; the other slides are listed in `content/lesson-skips.yaml` (part of #829).
- 2026-11-13: res.L07 lessons cover every slide that carries a card: lesson1 split (new lesson9 on sample size), lesson3 split (new lesson10 on randomization steps), 30 new steps; the other slides are listed in `content/lesson-skips.yaml` (part of #829).
- 2026-11-13: res.L06 lessons cover every slide that carries a card (steps for slides 15, 16 and 23); the other slides are listed in `content/lesson-skips.yaml` (part of #829).
- 2026-11-13: res.L05 lessons cover every slide that carries a card (5 → 6 lessons; cohort measures of risk split into new lesson6); the other slides are listed in `content/lesson-skips.yaml` (part of #829).
- 2026-11-13: res.L04 lessons cover every slide that carries a card (4 → 6 lessons; the design tree and pyramid into new lesson5, case reports and exploratory studies into new lesson6); the other slides are listed in `content/lesson-skips.yaml` (part of #829).
- 2026-11-13: res.L03 lessons cover every slide that carries a card (7 → 9 lessons; FINER split at E into new lesson8, the title into new lesson9); the other slides are listed in `content/lesson-skips.yaml` (part of #829).
- 2026-11-13: res.L02 lessons cover every slide that carries a card (7 → 8 lessons; the mortality lesson split at slide 63 into new lesson8); `practice` cards moved to the lesson that cites their slide; the other slides are listed in `content/lesson-skips.yaml` (part of #829).
- 2026-11-13: res.L01 lessons cover every slide that carries a card (4 → 6 lessons; course and definition split, priority criteria split at criterion 3); the other slides are listed in `content/lesson-skips.yaml` (part of #829).
- 2026-11-13: neph.L12 to the Hepatology bar: 4 → 8 lessons (lesson1 → lesson5, lesson2 → lesson6, lesson3 → lesson7, lesson4 → lesson8), reasons labelled «التفسير المقبول (مش في الكتاب)», new AKI-schema SVG, words per page 153 → 372 on the `lessons --report` count; added to `content/lesson-skips.yaml` (#827–#829).
- 2026-11-13: dm.L14 to the Hepatology bar: 3 lessons kept (6 pages), reasons for every list labelled «التفسير المقبول (مش في الكتاب)», p184 (essay questions) skipped with a reason, words per page 140 → 240; in `content/lesson-skips.yaml` (#827–#829).
- 2026-11-13: dm.L15 to the Hepatology bar: lesson1 split (new dm.L15.lesson5, precipitants and clinical picture), 4 → 5 lessons, reasons for every list labelled «التفسير المقبول (مش في الكتاب)», p195 (essay questions) skipped with a reason, words per page 128 → 288; in `content/lesson-skips.yaml` (#827–#829).
- 2026-11-13: dm.L13 to the Hepatology bar: 5 → 6 lessons (lesson5 split → lesson6), the p171–172 preconception checklist moved into lesson4 so lesson2 covers pp162–166, p178 (review MCQs) skipped with a reason, reasons labelled «التفسير المقبول (مش في الكتاب)», words per page 115 → 226; in `content/lesson-skips.yaml` (#827–#829).
- 2026-11-13: hem.L09 to the Hepatology bar: 5 → 9 lessons (lesson2 split → lesson6, lesson3 → lesson7, lesson4 → lesson8, lesson5 → lesson9), reasons labelled «التفسير المقبول (مش في الكتاب)», words per page 130 → 271 on the `lessons --report` count; p155 (references, essay questions) skipped in `content/lesson-skips.yaml` (#827–#829).
- 2026-11-13: dm.L12 to the Hepatology bar: 6 → 8 lessons (lesson1 split → lesson7, lesson6 split → lesson8), p157 taught, p160 (review questions) skipped with a reason, reasons labelled «التفسير المقبول (مش في الكتاب)», words per page 112 → 260; in `content/lesson-skips.yaml` (#827–#829).
- 2026-11-13: neph.L13 to the Hepatology bar: 4 → 8 lessons (lesson1 → lesson5, lesson3 → lesson6, lesson4 → lesson7 and lesson8), reasons labelled «التفسير المقبول (مش في الكتاب)», pages 434, 435, 440 and 444 now taught, words per page 85 → 227 on the `lessons --report` count; added to `content/lesson-skips.yaml` (#827–#829).
- 2026-11-13: neph.L11 to the Hepatology bar: 6 → 16 lessons (lesson1–lesson6 keep their ids, lesson7–lesson16 split from them, all in book order), reasons labelled «التفسير المقبول (مش في الكتاب)», words per page 57 → 144 on the `lessons --report` count (190 over the 44 teaching pages); reference pages 396–409 skipped in `content/lesson-skips.yaml` (#827–#829).
- 2026-11-13: hb.L03 lessons for #828/#829: 6 → 7 (lesson6 → +lesson7 TIPS and rebleeding prevention); the book's review questions on pp. 57, 59, 60, 64 get steps in lesson7 (answers outside the book as `update` steps), pp. 58, 61–63 skipped with reasons; words per page 194 → 224; uncited pages 8 → 0.
- 2026-11-13: hem.L12 to the Hepatology bar: 6 → 7 lessons (lesson5 split → lesson7: WHO classification and Hodgkin vs NHL), reasons labelled «التفسير المقبول (مش في الكتاب)», book histology figure p201 (diffuse vs follicular), p201 now cited, words per page 117 → 239 on the `lessons --report` count; added to `content/lesson-skips.yaml` (#827–#829).
- 2026-11-13: hb.L04 lessons for #828/#829: 6 → 7 (lesson6 → +lesson7 thrombotic risk and drug management), book lobule figure p65 (was the only uncited page), lesson2 cards on p74 moved to lesson3; words per page 206 → 218.
- 2026-11-13: hem.L11 to the Hepatology bar: 5 → 8 lessons (lesson1 → lesson6, lesson2 → lesson7, lesson4 → lesson8; CRAB moved into lesson1 so lesson order follows the pages), reasons labelled «التفسير المقبول (مش في الكتاب)», three new SVGs, p189 (IgE myeloma) now cited, words per page 155 → 323 on the `lessons --report` count; added to `content/lesson-skips.yaml` (#827–#829).
- 2026-11-13: neph.L14 to the Hepatology bar: 9 → 15 lessons (lesson3 → lesson10, lesson4 → lesson11, lesson6 → lesson12, lesson7 → lesson13, lesson8 → lesson14, lesson9 → lesson15, each new part right after its parent), reasons labelled «التفسير المقبول (مش في الكتاب)», 16 new glossary abbreviations, words per page 60 → 223 on the `lessons --report` count, 14 uncited pages now taught; added to `content/lesson-skips.yaml` (#827–#829).
- 2026-11-13: hem.L05 to the Hepatology bar: 4 → 7 lessons (lesson1 → lesson5, lesson2 → lesson6, lesson3 → lesson7), reasons labelled «التفسير المقبول (مش في الكتاب)», book haemarthrosis photo p75, three new SVGs, words per page 137 → 277 on the `lessons --report` count; added to `content/lesson-skips.yaml` (#827–#829).
- 2026-11-13: rheum.L06 to the Hepatology bar: 5 → 8 lessons (lesson1 split → lesson6, lesson3 → lesson7, lesson5 → lesson8), every list given its reason, book lymphoid-organ figure p83, words per page 110 → 247 on the `lessons --report` count; p83 and p103 now taught; in `content/lesson-skips.yaml` (#827–#829).
- 2026-11-13: hb.L02 lessons split for #828/#829: 4 → 6 (lesson1 → +lesson6 clinic pathways, lesson3 → +lesson5 FIB-4/APRI/combined scores, new ELF step); practice cards follow their pages; words per page 323 → 339; lecture added to `content/lesson-skips.yaml`.
- 2026-11-13: rheum.L07 to the Hepatology bar: 4 → 5 lessons (lesson4 split → lesson5, complement activities), every list given its reason, words per page 85 → 226 on the `lessons --report` count; p122 now taught; in `content/lesson-skips.yaml` (#827–#829).
- 2026-11-13: hb.L17 lessons split to the lesson-count rule: 5 → 7 (lesson1 → lesson6 risk factors, lesson3 → lesson7 MRI and duct imaging), p334 taught in lesson4, every practice card on a page its lesson cites; words per page 222 → 262 on the `lessons --report` count (#828, #829).
- 2026-11-13: rheum.L08 to the Hepatology bar: 6 → 11 lessons in book order (lesson2 split → lesson7, lesson3 → lesson8, lesson4 → lesson9, lesson5 → lesson10, lesson6 → lesson11), every list given its reason, book PAN angiogram p143, wrong TA/LP/CSF expansions fixed, words per page 70 → 225 on the `lessons --report` count; p134, p142, p143, p145, p148 and p152 now taught, p163 (review questions) skipped with a reason in `content/lesson-skips.yaml` (#827–#829).
- 2026-11-13: hb.L08 to the depth bar: 6 → 7 lessons (lesson1 split → lesson7: mechanism + classification; the FARE mnemonic is now `hb.L08.lesson7:FARE`), reasons labelled «التفسير المقبول (مش في الكتاب)», duplicate essay cards dropped from lesson6, words per page 218 → 259; in `content/lesson-skips.yaml` (#828, #829).
- 2026-11-13: rheum.L09 to the Hepatology bar: 3 → 5 lessons in book order (p167 antibodies and workup split out of lesson2 and lesson3 → lesson4, book questions p169–p172 → new lesson5), every list given its reason, words per page 98 → 301 on the `lessons --report` count; p169–p172 now taught; in `content/lesson-skips.yaml` (#827–#829).
- 2026-11-13: rheum.L10 to the Hepatology bar: 2 → 4 lessons in book order (molecules and IL-17/IL-12/23 split out → lesson3, biosimilars in practice and kinase inhibitors split out of lesson2 → lesson4), every list given its reason, words per page 108 → 358 on the `lessons --report` count; every page already had a step; in `content/lesson-skips.yaml` (#827–#829).
- 2026-11-13: hb.L18 lessons split to the lesson-count rule: 7 → 10 (lesson5 → lesson10 staging, lesson6 → lesson11 transplant and PEI, lesson7 → lesson12 second line, BCLC D and prognosis), p374 taught, reasons labelled «التفسير المقبول (مش في الكتاب)»; words per page 166 → 226 on the `lessons --report` count (#828, #829).
- 2026-11-13: hem.L01 to the Hepatology bar: 3 → 5 lessons (lesson1 split → lesson4, lesson3 split → lesson5), reasons labelled «التفسير المقبول (مش في الكتاب)», book marrow figure p5, words per page 186 → 323 on the `lessons --report` count; first lecture in `content/lesson-skips.yaml` (#827–#829).
- 2026-11-13: `validate` checks lesson coverage against the book (`coverage.rs`, `content/lesson-skips.yaml`, `batna-tools lessons`); 204 lessons' `pages` narrowed to the pages their steps cite; LESSONS.md rule 8 rewritten for Mohamed's lesson-count rule (#833, part of #828/#829).
- 2026-11-13: lesson flip view renamed «تقليب» and counts steps, not «صفحة» (#832).
- 2026-11-13: a book page lists and opens the lesson steps that explain it; «اشرحهولي» opens at the card's page step; lecture page «بترتيب الكتاب» outline (#831).
- 2026-11-13: lesson rows show their book pages and book sections; the lesson header shows the page range (#830).
- 2026-11-13: 52 cut quotes completed from the book pages (sentence continues on the next page or in the list below); four trailing fragments where the book itself breaks off were dropped and logged in `medstudy/book-issues.md` (#804, #805, #807–#812).
- 2026-11-13: res.L15.113, res.L15.117, res.L17.001 and their lesson steps get `update:` notes (n vs n − 1, 152.16 unrounded, p-value meaning); slide answers unchanged (#802).
- 2026-11-13: stray root file from a mistyped command removed; `check-tracked-files.sh` now fails on tracked paths with shell characters or root names with spaces (#817).
- 2026-11-13: README content table (141 lectures, courses not written yet) and calculator count (102) corrected; `batna-tools` tests `readme_tests.rs` now fail when README's lecture or calculator numbers drift (#803, #818).
- 2026-11-13: `no-key` book questions whose key comes from outside the book now carry `update:` with a named reference (12 items); geri.L01.010/.011 tagged `no-key` (#815).
- 2026-11-13: catch-up plan and weak-fact lines count by `i18n::count` (#801); `grammar_tests.rs` covers `catchup::*` and `weak::*`.
- 2026-11-13: hb.L05 lessons for #828/#829: stay 5; diagnosis moved from lesson2 (now natural history + clinical) to open lesson3 (diagnosis + DAAs), practice cards follow the pages each lesson cites; words per page 472.
- 2026-11-13: hb.L06 lessons for #828/#829: stay 7; the two p112 conclusion reveals move from lesson1 and lesson5 to close lesson7 (spans now 97-98 and 105-106), lesson7 topics 3 → 2, off-page practice cards follow their pages; words per page 318.
- 2026-11-13: hb.L07 lessons for #828/#829: 7 → 8 (lesson7 → +lesson8 needlestick PEP with two reveals, a timing check and the p124 short-account questions), lesson7 topics 3 → 2, hb.L07.081 to lesson5; words per page 432 → 462.
- 2026-11-11: res.L07.121 covers the slide 72 table (Drug A/B × insulin, 523 patients) the lecturer showed without explaining; open L03–L11 questions (L11 quiz 92–94 keys, L09 video-only plagiarism slides) kept as they are, unverified.
- 2026-11-11: Settings and Screens browser runs point apt at a resolving mirror (`scripts/ci-apt-install.sh`) before `playwright install --with-deps`.
- 2026-11-11: journey test (launch → grade → restart → restore → two-device sync), native QA matrix `docs/NATIVE_QA.md`, weekly `cargo audit`, and the shared `docs/INFRA_PARITY.md` checklist (engineering audit F23, F24, § 9).
- 2026-11-11: a local answer updates only its own item instead of replaying the whole log (43 ms → 0.6 ms at 100k answers); live content switches are bounded to 2 a run; UI writes wait up to 750 ms for the sync lock instead of failing at once (engineering audit F15–F17, § 10 Study sessions).
- 2026-11-11: res.L18 (non-parametric tests, correlation, regression; 37 slides), res.L19 (introduction to EBM; 125 slides) and res.L20 (critical appraisal; 69 slides) from the enriched lecture PDFs (video frames + Arabic notes): slide text retyped from the images in `courses/res/text/L18–L20.txt`, Arabic notes kept beside them as `LNN-notes-ar.txt`; 45 + 115 + 100 items, 4 + 7 + 6 lessons; glossary gains ANOVA, MLogRA, CME, LBP, EBHC, GP, EMBASE, DARE, PIER, ARI, NNH, ES, PRISMA, STARD.
- 2026-11-11: res.L17 (hypothesis testing, 33 slides from the enriched lecture PDF): 52 items, 5 lessons; calculators `chi_square` (2×2) and `t_test` (one sample, paired, two groups) reproduce the slides' coffee X² and haemoglobin t examples.
- 2026-11-11: CI apt installs go through `scripts/ci-apt-install.sh` (first resolving mirror of Azure, archive.ubuntu.com, kernel.org, MIT; time-boxed) after ubuntu.com DNS failures hung CI for an hour.
- 2026-11-11: res.L16 (normal distribution curve and Z-score): 47 items, 4 lessons; the `z_score` calculator now uses the lecture's bands (ordinary within ±2, unusual beyond ±2, extreme beyond ±3) instead of ±1.96. Slide 34's 13-answer key has no questions in the deck, so it was left out.
- 2026-11-11: res.L03–L11 checked against the enriched lecture copies and the four revisions: 63 new items (tags `lecturer`, `revision`), lecturer's explanations in lessons, res.L08.020 second correct option fixed.
- 2026-11-11: res.L02 gap-fill from the lecture's video recording (same 70 slides plus the lecturer's spoken points and the 8 pages of Arabic notes): 16 items, lesson 7; calculators `disease_duration`, `death_rate`, `perinatal_mr`, `mmr` (`calc/frequency.rs`); new slide verdicts in `courses/res/verdicts/L02.tsv`.
- 2026-11-11: sync ops the hub refuses (or the device can't read) are held with their reason and shown in Settings › Sync with send-again / let-go; the export is one read snapshot (engineering audit F12–F14, § 10 Study sessions).
- 2026-11-11: the Batna Cloud deploy for #780 had failed (504), so the hub rejected `notes`; deploy re-run, ops on a table the hub doesn't know now wait in the outbox, and notes are queued again once.
- 2026-11-11: finishing a lesson is one transaction with a Retry; a failed read keeps the last good copy and says so on Today; an in-memory session is announced on every screen (engineering audit F09–F11, § 10 Study sessions).
- 2026-11-11: answers the store refuses outside the main Study session (lesson Try, Oral, question bank) are no longer lost silently: the item stays or the answer is kept with a retry (engineering audit F02, § 10 Study sessions).
- 2026-11-11: his notes on items ride in the Anki deck (`Notes` field on Batna Basic and Batna Cloze; docs/ANKI.md), from Steps-app.
- 2026-11-11: res.L15 (introduction to biostatistics: variables, tables, graphs, mean/median/mode, range and SD): 118 items, 7 lessons. Source is the video-frame PDF (142 slides + 7 pages of Arabic notes); slide text typed from the frames into `courses/res/text/L15.txt`, generators in `courses/res/gen-L15/`.
- 2026-11-11: res.L12 (bias and confounders, 61 image-only slides from the lecture video, hand-transcribed in `courses/res/text/L12.txt`): 83 items with the 7-question quiz keyed from the lecturer's notes, 6 lessons with 7 drawn figures; glossary gains STD.
- 2026-11-11: res.L14 (screening and diagnostic accuracy, 31 slides) written: 65 items, 5 lessons; calculators `predictive_values` (slide 25 formula) and `post_test_probability` (likelihood ratios; Deeks 2004, Fagan 1975, Jaeschke 1994); `diagnostic_accuracy` guides now cite the L14 slides; glossary gains AUC, ROC, TP/FP/FN/TN, SpPin, SnNout.
- 2026-11-11: res.L13 (writing a scientific paper + Vancouver referencing, two decks merged as 120 slides): 101 items, 9 lessons; slide text hand-transcribed from the video-frame slides.
- 2026-11-09: lesson reading settings («Aa»: text size, line spacing, line width per device), ported from Steps-app.
- 2026-11-09: notes (synced `notes` table), weak-fact marks and go to page (Ctrl/⌘+G, per-course books) ported from Steps-app (§ 10 Notes, weak-fact marks, go to page).
- 2026-11-09: from Steps-app: confidence and error reason on answers (migration 5), sure misses first in the mistakes log with a 2–7 day retest, and a catch-up plan for a review backlog (§ 10 Study signals).
- 2026-11-09: a release with no new `changes/` lines says «تصليحات صغيرة وتنضيف.» on its page instead of repeating the previous release's lines (the release page reads the feed's newest history entry only when it is this version's).
- 2026-11-09: the GitHub release page is written in Egyptian Arabic only; a `changes/` line without Arabic text is left out (Mohamed).
- 2026-11-09: the book-page / abbreviations sheet floats as a movable, resizable card by the tapped chip on tablet and Mac; phones keep the bottom sheet (#773).
- 2026-11-09: review of the Mac/phone/Study batch (#739–#765): quick-search text moved to `i18n/palette.rs`, the search folds Arabic spelling like the calculator search, the Study perf diagnostics run on main only (PRs stay fast).
- 2026-11-09: handoff reorganised (per-PR journal folded into § 10, open work as a table) and checked against main; README brought up to date.
- 2026-11-08: `v2026.11.2` released: repeated topics remind their تحشيشة (#771, `remind:` on lesson steps, 791 reminders, «من درس …» link; `pack::SCHEMA` 3).
- 2026-11-08: `v2026.11.1` released, the first calendar version.
- 2026-11-08: rebrand B0 (#769): liver redrawn on petrol `#245f7c` with a green bile drop (`assets/src/icon/*.svg`); the same mark heads the top bar, rail and sidebar (`brand.rs`, a test keeps it equal to the icon).
- 2026-11-08: own highlights in lessons (#770): select → colour, fill/underline, pill/rect; one synced setting per highlight.
- 2026-11-08: lesson focus layout (#767): one centred reading column ≥840px, text by importance, key-term pill, Study / Study dim / System study themes.
- 2026-11-08: calendar versions `2026.11.N` and one build counter for previews and releases (#768, Mohamed's ask); `scripts/version.sh`, versionCode 20000000 + build, tags `v<version>`, no bump PR. The `1.0.0-alpha.4` bump (#766) merged just before and was never released.
- 2026-11-08: signed Mac preview as an Actions artifact (#765).
- 2026-11-08: Study checkpoint marker O(1) via review-event triggers, migration 4 (#763, #764); perf diagnostics for the marker, replay and grade path (#759, #761).
- 2026-11-08: Cloud e2e CI made reliable: `--no-opt` test build (#760), pinned `wasm-bindgen-cli` (#762).
- 2026-11-08: durable Study checkpoint (#756) with crash-safety tests (#757); Today Continue resumes a live session (#755); same-process remount and foreground scroll tests (#754).
- 2026-11-08: answer clock ignores background time (#753); grade-to-next-card CI baseline (#752).
- 2026-11-08: phone batch: top-bar search opens the ⌘K palette (#746); 48dp targets for navigation, lists, calculators, bank and tables (#747, #748, #750, #758); Study toolbar rows and 384×520 check (#749, #751).
- 2026-11-07/08: Mac batch: full-window layout (#739), Anki-style keys (#740), resizable panes + Focus Mode (#741), task-first Today (#742), ⌘K palette and its destinations (#743, #744), keyboard focus continuity (#745).
- 2026-11-08: the Keychain prompt ("app.batna.cloud") was traced to local builds of a checkout older than #612; still reported after updates, so it stays open work (§ 11).
- 2026-11-06: `1.0.0-alpha.3` released on Mohamed's ask, so the Mac app (alpha feed only) gets the lock/unlock and update-check fixes.
- 2026-11-06: Android screen froze after lock/unlock: Dioxus's edit socket patched in `vendor/` (edits resent until acknowledged); update check shows the app result before the content pack downloads, requests time out after 20 s of no progress.
- 2026-11-06: res.L11 lesson 4 sampling tree labels wrapped (they failed the nightly lesson browser check).
- 2026-11-05: res.L11 (sampling and sample size): 82 items, 6 lessons; two sample-size calculators reproduce the slides' Epi Info numbers.
- 2026-11-05: res.L10 (data collection, questionnaires, searching the literature): 107 items, 8 lessons.
- 2026-11-05: res.L09 (budget, ethics, plagiarism): 113 items, 6 lessons; glossary gains REC, CIOMS, WAME, WMA, MLA and `res` senses of PI, CV, APA.
- 2026-11-05: Mac nightly green again (tests expect the Mac's own answers; menu test skipped on macOS).
- 2026-11-05: big files split (i18n per feature; core `lesson`, `calc`, `labs`, `session`); AGENTS.md § Small files; `check-file-sizes.sh` warns in CI.
- 2026-11-05: sources and the whole project folder + memory notes backed up to the private repo `MohamedRef/Batna-sources` (§ 8).
- 2026-11-05: handoff docs added (`AGENTS.md`, this file, course briefs, content scripts).
- 2026-11-04: `1.0.0-alpha.2` released (#726); final critic round closed.

### Release signing change, 2026-11-28

The first build using the new Android certificate and update verification key requires a manual installation. Export the existing Android data before uninstalling. The macOS bundle uses a new per-app self-signed certificate with the same common name. Verify the new fingerprints before installing.

- Android release certificate SHA-256: `b7b814c7acd478c62add5d2d5dfd640706da908304eb7645356c09b03a4fedd6`
- macOS signing certificate SHA-256: `9a72432980e8bb3ce973adf5677b20f66d865121e922b021eece1a50465ddbf2`
