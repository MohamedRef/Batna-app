# Batna releases

Current beta for Android and Mac [![Current beta](https://img.shields.io/badge/dynamic/json?url=https%3A%2F%2Fgithub.com%2FMohamedRef%2FBatna-app%2Freleases%2Fdownload%2Fbatna-beta%2Fupdate.json&query=%24.version&label=beta)](https://github.com/MohamedRef/Batna-app/releases/tag/batna-beta)

CI computes calendar versions and stamps the build through the pinned study-libs release-version action. Local release commands still use `scripts/version.sh`.

Batna is for one learner, on his own devices: the Galaxy S24 Ultra, the Galaxy
Tab S11 and the Mac. A release is a signed APK sideloaded onto both Galaxy
devices, plus a Batna.app built on the Mac. There are no store listings and no
paid developer accounts. Everything here costs $0.

The first **alpha** (`1.0.0-alpha.1`) was cut on 2026-11-02, when Mohamed
said go; since 2026-11-08 releases are numbered by the calendar
(`2026.11.1`, §1). Releases are built and published by the **Release** workflow
(`.github/workflows/release.yml`, run by hand; §4). The CI *preview* APKs
(§3) are built by hand only (since 2026-12-07).

Adapted from Kabar's `docs/RELEASE.md` on `main`. Batna has its own keys,
its own feed and its own package (`app.batna`). It never shares anything
with Kabar.

## 1. Versions and build numbers

Since 2026-11-08 (Mohamed: the old `1.0.0-alpha.N` numbering read as silly)
Batna uses calendar versions and one build counter, the way Ubuntu (`24.04`)
and JetBrains (`2024.3`) name releases and the way Android and Apple split a
version people read from a build number that only grows.

| What | Rule | Example |
|---|---|---|
| Version | `YEAR.MONTH.N` in Cairo time, N = this month's releases so far + 1 | `2026.11.1`, `2026.11.2`, `2026.12.1` |
| Build number | Commits on `main` (`git rev-list --count HEAD`): one counter for previews and releases | `812` |
| Release tag | `v<version>` | `v2026.11.1` |
| Channel | Not part of the number: alpha (default), beta or stable, picked when the Release workflow runs; previews are their own channel | |
| Android `versionCode` | `20000000 + build` (`batna_core::update::version_code`) | `20000812` |
| Android `versionName` | The version | `2026.11.1` |
| Mac `CFBundleShortVersionString` / `CFBundleVersion` | The version / the build | `2026.11.1` / `812` |
| In the app (Settings › About, Updates) | Version and build | `2026.11.1 · بناء 812` |
| Preview build | The latest release's version, its own build | `2026.11.1 · بناء 845` |
| Web app (`web-deploy.yml`) | Like a preview: the latest release's version, the build of its commit | `2026.11.20 · بناء 1172` |

`scripts/version.sh release` prints the next release's version and build,
`scripts/version.sh preview` a preview's, and `scripts/version.sh apply V`
writes V into `Cargo.toml` for the build (CI only, never committed). The
`version` committed in `Cargo.toml` stays `2026.11.0`: local builds and the
previews before the first calendar release carry it. Nothing is bumped by
hand before a release any more.

Why it is safe to switch: every calendar version sorts above every
`1.0.0-alpha.N` (2026 > 1), and `20000000 + build` is above every old
versionCode (`1.0.0-alpha.4` was `10000104`), so installed apps take the
first new build as an ordinary update. Old-style versions still parse
(`batna_core::update::Version`), since old feeds and installed apps carry
them. The feed tags (`batna-preview`, `batna-alpha`, …) never change: the
installed apps read them. The versionCode may never go down; the preview
workflow refuses to publish a build below the live feed's.

Before 2026-11-08: `1.0.0-alpha.1` (2026-11-02) to `1.0.0-alpha.3`
(2026-11-06), tagged `batna-v1.0.0-alpha.N`, versionCode from the version
(`1.2.3-alpha.4` → `10203104`), build number = the run number of the
workflow that made it (so releases said "build 3" and previews "build 629").

## 2. One-time setup on the Mac

| Step | Command | Notes |
|---|---|---|
| Tools | `brew install just`, Rust, `cargo install dioxus-cli --version 0.7.10`, Android SDK + NDK | Same as `docs/RUN.md` |
| Release signing key | `just android-keystore` | Writes `~/.batna/batna-release.jks`. The password goes into the Keychain (`batna-android`). **Back the file and password up.** Android only installs an update signed with the same key, so losing it means uninstalling Batna and starting over. |
| Mac signing identity | `just mac-codesign-cert` | A free self-signed "Batna Code Signing" certificate. Every Batna.app keeps the same identity, so the updater keeps trusting it. |
| Update key | `just update-keygen` | Once, before the first alpha. Writes `crates/app/update-key.pub` (commit it) and keeps the secret in the Keychain (`batna-update`). See §5. |
| Icons | `just icons` (only after editing `assets/src/icon/*.svg`) | Needs `pip install cairosvg pillow`. The exported PNGs are committed. |

## 3. Builds

| What | Command | Output |
|---|---|---|
| Signed release APK | `just apk` | `dist/android/batna.apk` (arm64, not debuggable, R8, versionCode from the build number, §1) |
| Install on a device | `just devices`, then `just install-android <serial>` | Installs over the previous Batna signed with the same key |
| Mac app | `just bundle-mac` | `dist/mac/Batna.app`, signed "Batna Code Signing" once that exists |
| CI preview APK | By hand only since 2026-12-07 (Mohamed: releases carry every change; it was every 4 hours before) (`.github/workflows/batna-android-preview.yml`) | `batna-preview.apk` on the `batna-preview` prerelease. Signed with the release keys since 2026-11-02 (§4), so it installs over the alpha and back. It updates itself from the same release (§5). |

Preview and release APKs carry the same release keys (since 2026-11-02), so
each installs over the other and keeps your data. Only a preview from before
that date (signed with the old CI preview key) needs one reinstall: export
first (Settings › Your data), or let sync bring it back.

## 4. Release day (only once Mohamed says go)

### From CI (the usual way)

1. Once, on the Mac: `scripts/release-secrets.sh`. It makes (or reuses) the
   update key, the Android release keystore and the "Batna Code Signing"
   identity exactly as §2 does, and copies them into the repo's Actions
   secrets with `gh secret set` (`BATNA_UPDATE_SECRET`,
   `BATNA_ANDROID_KEYSTORE`, `BATNA_ANDROID_KEYSTORE_PASSWORD`,
   `BATNA_MAC_CERT_P12`, `BATNA_MAC_CERT_PASSWORD`). Commit
   `crates/app/update-key.pub` the first time. Back up `~/.batna/` and the
   Keychain items `batna-update`, `batna-android`, `batna-codesign`.
2. Nothing to bump: the workflow names the release (§1).
3. Actions › Release › Run workflow (channel: alpha unless Mohamed says
   beta or stable). It works out the version and build number
   (`scripts/version.sh release`), builds the content pack, the
   release APK (Linux) and Batna.app (macOS runner), signs them with the
   keys above, bakes in Batna Cloud and the Google client (sync), and
   publishes:
   - `v<version>` (e.g. `v2026.11.1`): `Batna-<version>-android-arm64.apk`,
     `Batna-<version>-macos-arm64.zip` and `SHA256SUMS.txt` for installing by
     hand. The page is laid out like RustDesk's releases (study-libs `release-page`): a download table with one column per platform (Android, macOS, web) and one row per architecture, first-time steps, then the changelog (Egyptian Arabic, the feed's own lines).
     A dry run builds the page into the run's summary and publishes nothing;
   - the channel feed(s) (`batna-alpha`, …): the signed `update.json`
     that installed release builds read (§5).
4. The first time only, install by hand: install the APK on both Galaxy
   devices (it installs over a preview build, which carries the same release
   key; only a preview from before 2026-11-02 needs one reinstall), and on the Mac
   move Batna.app to Applications and run
   `xattr -dr com.apple.quarantine /Applications/Batna.app` once (it is
   self-signed). Every later release reaches them over the air.

### By hand on the Mac (fallback)

1. `scripts/version.sh apply "$(scripts/version.sh release | cut -d' ' -f1)"`
   (don't commit the change).
2. Run `just check`, then `just apk` and `just bundle-mac`.
3. Install by hand the first time. Copy `Batna.app` to Applications, and run
   `just install-android <serial>` for the phone and the tablet.
4. Walk the device checks: study a session on each device, check that
   reminders ring on one device only, and check that export and import
   round-trip.
5. Tag it, e.g. `git tag v2026.11.1`.
6. From the second alpha on, `just publish-update` sends it over the air
   instead of step 3 (§5).

Before installing anything, **Settings → Your data → Export everything** is a
cheap backup.

## 5. Updates over the air

Adapted from Kabar's design (`docs/RELEASE.md` §5 on Kabar-app `main`), with Batna's
own key, its own feeds and one extra asset: the content pack.

### The feed

Each channel is one GitHub release of this repository (`MohamedRef/Batna-app`). Downloading from a
public release needs no token and costs nothing.

| Channel | Release tag | Who follows it |
|---|---|---|
| Preview | `batna-preview` | `main`, by hand only (since 2026-12-07). Signed with the release keys since 2026-11-02, so any build can pick it in Settings › Updates and go back to alpha later. |
| Alpha | `batna-alpha` | Release builds, from the first alpha on. |
| Beta | `batna-beta` | Since 2026-11-21 (`v2026.11.19`). A beta also reaches alpha followers. |
| Stable | `batna-stable` | Later. A stable release reaches everyone. |

A feed holds `update.json`, `update.json.sig` (Ed25519 over the exact bytes),
and the files the manifest names: the APK, the zipped Batna.app, and
`batna-content-….pack`. The types and checks are `batna_core::update`.

What a device checks before it uses anything:

1. The signature, against the public key built into the app
   (`crates/app/update-key.pub`; previews of `main` are signed with the same
   release key, pull-request builds with a one-off key). Nothing in an
   unsigned or changed manifest is read.
2. The channel inside the manifest is the one asked for, the format is one
   this build understands, and every file name is a plain name (no paths,
   no URLs).
3. The version and build are newer than what is installed.
4. Each download's size and SHA-256 match the signed manifest. The file is
   hashed again just before it is installed.

Size caps: 256 KB for `update.json` and its signature, 400 MB for a build.

A build download that stops (the line drops, Batna is closed) keeps its
`<file>.part`; the next try, a few seconds later or at the next check or tap,
asks only for the rest with an HTTP `Range` request (GitHub's release CDN
serves ranges). The whole file is still hashed at the end, and a resumed
file that doesn't match is fetched once more from the start. Content packs
download whole, in two parts when the feed has them (§ Content packs).

### Content packs

A new content pack is offered whenever its SHA-256 differs from the pack in
use, even when the app build itself is unchanged, and even with app updates
off. A pack from an older build than the one installed is never taken, and
the app decodes it with `batna_core::pack` before switching to it, so a pack
this build can't read is never used.

**Pack integrity.** `Pack::problems` (`crates/core/src/pack.rs`) checks
what a device must not open: index and lecture schema tags, lecture ids
listed once and only lectures the index lists, item and lesson ids used
once and under their own lecture, lesson `practice` and `try` items and
`topics` that exist in the pack, and the program's own rules. It runs in
memory with no YAML, so it is cheap: `batna-tools packs build` refuses to
build a pack with problems, the app refuses (and remembers) a downloaded
pack with problems, and a pack already on disk or a last-good backup with
problems is dropped at start in favour of the built-in content. Authoring
rules that need the YAML (approvals) stay in `batna-tools
validate`.

**Parts (#1354).** `batna-tools packs build` also writes the pack's two
parts: `batna-content-text.pack` (the pack with the lesson pictures' data
taken out, about 7 MB) and `batna-content-pictures.pack` (every picture by
file name, about 16 MB; `batna_core::pack::Pictures`). Feeds list them as
`content-text` and `content-pictures` beside the full `content` pack, and
`update verify` checks both are there and join into the full pack's exact
bytes (`pack::join_parts`; the build refuses parts that don't). A device
deciding to take a new pack downloads the text part, takes the pictures
from its own copy (`updates/content.pictures-<sha256>.pack`, `update/parts.rs`;
named `content.*` so the routine clean-up of the updates folder keeps it, #1367)
when the feed's has the same hash, else downloads them, joins, and keeps
the result only when it hashes to the full pack's signed SHA-256. Anything
else (no parts, a cut download, another encoder) falls back to downloading
the full pack. Older apps skip the unknown platforms and fetch the full
pack as before. So a text-only change costs about 7 MB instead of 25 MB.

A pack also carries the app's stylesheets (`Pack::look`, every `.css` file
under `crates/app`), so a change to the look needs no install either. The
manifest's `ui_build` names the app build they were made with, and only a
running build with exactly that number uses them (`crates/app/src/look.rs`);
any other build takes the lectures and keeps its own look. Strings, icons,
layout and logic are code and still come with an APK.

**Publishing preflight.** `just publish-update-dry-run [channel]`
(`scripts/update-preflight.sh`, default `preview`) runs every publishing
step for a content-only update without uploading anything, on any machine
and with no secrets: validate the source; build the pack (`Pack::problems`
and the round-trip); download the channel's live `update.json` and pack,
run `ids check` against that pack and write the per-lecture diff
(`dist/preflight/impact.md`); write the manifest carrying the live feed's
builds (so no APK is made); sign it with a throwaway key; `update verify`
it like a device (signature, sizes, SHA-256, then the pack checks); and
print each file's size and digest (`dist/preflight/report.md`). The
preview workflow runs the same id check against the live preview pack
before it signs and puts the diff in the job summary. `update verify` now
also decodes the content pack and runs `Pack::problems`, so a feed devices
would refuse fails before upload.

**Content impact preflight.** To see whether a change needs a new APK,
run `just content-impact BASE` (for example, `just content-impact HEAD^1`).
Pull-request CI writes the same classification and affected paths to the
GitHub Actions job summary; `just content-impact-test` tests the rules.
The preview publisher uses `scripts/content_impact.py --check-content-only`
instead of its own separate path filter. Any unknown path, including
`content/glossary.yaml` (which is compiled into the app), forces a full
build. Content-only eligibility never bypasses validation, signing, or feed
verification. Changing these rules requires adjusting the classifier tests.

**Content on the release channels (Mohamed, 2026-12-07).** Stable, beta
and alpha get new content without a release too: after a merge that changes
`content/`, `.github/workflows/content-feed.yml` runs study-libs'
`content-feed` action. For each feed it checks out the commit the feed's app
was released from (tag `v<version>`), puts today's `content/` in it, and runs
that commit's `batna-tools validate`, `ids check --base-pack <live pack>` and
`packs build`, so the pack is one the installed app reads and its stylesheets
are that app's own. A different pack becomes a content-only feed: the APK and
Batna.app are carried (`--carry`), the build is `main`'s commit count, the
`commit` stays the release's (so the next release's "what's new" still counts
`changes/` from it), and file names carry the build. The history entry is
`batna-tools content changes` (new lectures, each new or changed lesson by
its title, and per lecture how many cards and questions were added or
changed), which Settings › Updates › «الدروس والأسئلة والشكل» lists by course
as «الجديد في الدروس». Content the released tools refuse waits for the next
release; nothing is published while Release runs, or if the feed changed
while the job ran. Run it by hand with "Dry run" to see what it would publish.

While a pack downloads, Settings › Updates shows which file (the text, the
pictures, or the whole pack, "1 من 2"), its size, megabytes so far and the
percentage; when this device already has the feed's pictures it says only the
text comes.

**Content-only feeds.** When everything merged since the build on the
preview feed is under `content/index.yaml`, `content/program.yaml`, a course
folder such as `content/hb/`, `content/lessons/`,
`changes/`, `docs/`, a top-level `.md` or a `crates/app/**/*.css` file, CI
builds no APK: `batna-tools update manifest --carry android-arm64` keeps the
feed's APK entry as it is (same file, its own `build`), and only the pack is
new; `batna-tools validate` runs before the pack is built, and
`update verify --carried android-arm64` checks the feed without the APK file,
which stays on the release. Apps compare an asset's own `build`, so nothing is offered for install;
the pack is downloaded in the background and switched to live once Mohamed
is between sessions (the calm moments a quiet install waits for). The sheet
doesn't open by itself for it: a quiet card on Today names the first change
and opens "What's new" (titled "تحديث محتوى") on a tap. Settings and the
sheet show the app build and the content apart ("بناء 40 · المحتوى من 45").
Open screens and the review catalog follow the new pack. A pack that
downloads whole but fails its checks, won't decode, or carries a stylesheet
that reaches outside the app (`@import`, a remote `url(…)`, script) is
refused and remembered in `content.unreadable.json` with the app build that
refused it, so it isn't fetched again until the app changes; a cut or
mismatched download is not remembered and the next check tries again. A
feed naming the pack in use downloads nothing, and one naming the last good
pack takes it from disk. The preview workflow builds the pack before the APK and bakes its
digest into the app (`BATNA_BUILTIN_CONTENT`; `just apk` and `just bundle-mac` do
the same through `just content-digest`), so a phone that has just
installed that APK doesn't download the same content again. A pack that is opened three times in a row without
Batna getting past its first screen is rejected for good (`content.rejected`)
and the last settled, verified content pack is restored if compatible; otherwise the built-in content comes back (`crates/app/src/update/recovery.rs`). The last-good pack is saved only after a calm screen has run on it, never immediately after download. Backup files are content-addressed and the backup pointer is published last so interrupted writes preserve the older backup. The glossary is built into the app, so a glossary change is
a full build.

### Keys

| Key | Where it lives | Made by |
|---|---|---|
| Release update key (secret) | Mac Keychain, service `batna-update` | `just update-keygen`, once. The public half is committed as `crates/app/update-key.pub`. |
| Preview update key | None any more: previews of `main` use the release update key (Actions secret `BATNA_UPDATE_SECRET`); pull-request builds make a one-off key | `scripts/release-secrets.sh` (the release key) |

`crates/app/update-key.pub` holds no key until `just update-keygen` runs, so
until then a release build trusts no feed at all. Back the secret up with the
Android keystore: losing it means every installed build has to be updated by
hand once.

### Publishing (prepared, not run)

Only once Mohamed says go:

1. `just apk` and `just bundle-mac` (§3).
2. `just publish-update "notes in English" "ملاحظات بالمصري"`.

`scripts/update-publish.sh` zips Batna.app with `ditto`, builds the content
pack, writes one manifest per channel the version belongs to, signs it with
the Keychain key, verifies it with `batna-tools update verify`, and uploads
the files first and the signed manifest last, so a device never reads a
manifest whose files aren't there yet.

By hand, the same steps are:

```sh
cargo run -q -p batna-tools -- update manifest --channel alpha \
  --asset android-arm64=dist/android/batna.apk \
  --asset macos-arm64=dist/mac/Batna.app.zip \
  --asset content=dist/packs/batna-content.pack \
  --asset content-text=dist/packs/batna-content-text.pack \
  --asset content-pictures=dist/packs/batna-content-pictures.pack --out dist/update/alpha
BATNA_UPDATE_SECRET="$(security find-generic-password -s batna-update -w)" \
  cargo run -q -p batna-tools -- update sign dist/update/alpha
cargo run -q -p batna-tools -- update verify dist/update/alpha
```

### On the device

`crates/app/src/update/` checks the feed 20 seconds after launch and then
every 6 hours, in the background. **Settings › التحديثات** opens with what is
on this device: the app (version, CI build number, commit) and, apart from
it, the lessons, questions and look (the content-only build in use and when
it was published, or "came with the app"), marked "جديد عليك" until its
"What's new" is seen; each row opens the changes. Then one "دوّر على تحديث"
looks for both at once and says what it found for each half (the app's
phase, and for the content: up to date, new and waiting for a calm moment,
or not reachable), with when it last looked. Then two per-device choices:

| Choice | Options |
|---|---|
| How it updates | **لوحده** (automatic, the default): downloads on Wi-Fi only and installs at a calm moment. **قولّي الأول** (tell me first): says so, and downloads and installs on a tap. **لأ** (off): only on "دوّر على تحديث". |
| Channel | Preview, alpha, beta or stable, on any build (a preview build starts on preview, a release build on alpha). Preview brings `main` when a preview is built by hand; on the Mac it brings content only (no Mac preview build). Going back from preview to alpha offers the next alpha version. |

When something is ready, a card above the current screen says so, with the
first two lines of what's new (below) and "إيه الجديد؟". "بعدين" hides it
until the next version.

**"A new Batna is out" notification.** On Android a JobScheduler job
(`UpdateCheckJob` in `android/…/UpdateNotice.kt`) runs about every four hours,
even while Batna is closed and across reboots. It loads Batna's native
library and calls Rust's `update::background_check` over JNI, so the feed is
checked with the same signature and hash checks, and in automatic mode on
Wi-Fi the build is downloaded too. The app's own six-hourly checks send the
notification as well, when Batna is in the background. There is one per
version and step (out, then downloaded and ready), with the first three lines
of what's new and a **نزّلها** or **ثبّتها** button. A tap opens the "what's
new" sheet and the button starts the download or the install. A tap while
Batna is already open is picked up within two seconds (the tap's activity is
translucent, so the page may never hide), and a tap left over a minute is
dropped. The job marks a notification as sent only after Android showed it
(`UpdateCheckJob.shown`), so one Android refused goes out at the next run
(Batna-app#165). Nothing is sent while Batna is in front
(the card covers that), for a version whose card was closed, in "لأ" mode, with
Settings › Updates' switch off, or when Android's notification switch is off.
The Mac gets the same notification once UNUserNotificationCenter lands
(Batna-app#50).

**What's new.** Every pull request adds or extends
`changes/<topic>.yaml` (CI fails one that adds no line: `batna-tools update
changes --gate HEAD^1` compares the merge commit with its own base, and a
comment or whitespace edit doesn't count), one line per change, in Egyptian Arabic (`en`
optional), each `new`, `improved` or `fixed`:

```yaml
- kind: fixed
  ar_eg: المؤقت في الامتحان التجريبي مبقاش بيقف
  en: The mock timer no longer stops
  scope: bank            # optional, give it whenever you can
  open: bank             # optional
```

`scope` says what the line is about, so the sheet can group a release by
course (#1340): a course id of `content/program.yaml` (`hb`, `res`…) or an
app area (`app`, `today`, `learn`, `study`, `bank`, `cases`, `oral`,
`stats`, `calc`, `notes`, `sync`, `updates`, `settings`, `anki`, `web`,
`mac`; `batna_core::update::AREAS`). `open` makes the line a link: a lesson
(`hb.L16.lesson1`), a lecture (`hb.L16`) or a screen (`today`, `learn`,
`study`, `bank`, `cases`, `oral`, `stats`, `settings`). A line that opens a
lesson or lecture needs no scope (its course is taken from the id). The
pull request check refuses a scope that is neither a course nor an area,
and an `open` lesson or lecture that isn't in `content/`. Both fields are
optional and older apps ignore them. On 2026-11-15 a one-off pass gave 1114
of the 1199 existing lines a scope (and 668 an `open`) from the files the
commit that wrote each line touched; lines whose words predate the fields
get them in the feed too, because building a manifest looks each history
line up by its Egyptian Arabic in today's files (`changes::label`). Adding a
scope or target to an existing line doesn't make it a new line.

Above the course rows, a release with lines in two or more courses opens
with one digest line ("306 تغيير في 9 مقررات والتطبيق؛ الأكتر: كبد (46)"), and
a box lists the lessons you had finished before that build that its lines
open (a line opening a lecture counts each of its lessons); each one opens
the lesson. Settings › Updates › سجل التغييرات has a search box, a course
picker and kind chips: while any is set, the matching lines of every kept
build replace the timeline, newest first (Arabic marks and alef forms are
ignored, as in Settings search).

A file holding `[]` says there's nothing to tell (CI, refactors, docs). When
a feed is built (CI for `batna-preview`, `just publish-update` for releases),
`batna-tools update manifest --previous <current update.json> --changes`
gathers the files added since the commit the feed carries now, one pull
request at a time, plus the lines a pull request appended to an existing
file (a fragment that is moved or renamed keeps its old lines old). A commit with no file (pushed straight to main, or merged before the
check) is looked up by title in `changes/retro/titles.yaml`, which also
rewrites the English-only lines older feeds carry; failing that it falls
back to its title in English, and titles starting with CI, docs, refactor,
test and the like are skipped. That build's entry goes on top of the feed's `history` (40
builds, inside the signed `update.json`, so nothing extra to download or
trust), and the notes older apps read are its first three lines.
`batna-tools update changes
[--since <commit>]` previews what the next build will say.

The app keeps every history it verifies (`updates/history.json`) and shows
it in one sheet, laid out like Morphe Manager's update dialog (ideas only,
none of its code): the installed build → the new one, how many builds that
is and a count per kind, then a timeline with the newest build open and a
card per kind ("اعرض الكل" past six lines). A build whose lines span more
than one group shows a row per group instead (`update/groups.rs`): the app
first, then each course by its short name (the course in focus, then the
active ones, then the program's order), then lines nothing places, each row
with its count and a small chip per kind; rows start folded when the build
has more than eight lines. A line with an `open` target this build knows is
a button: it opens the lesson, lecture or screen, and closing the lesson or
lecture brings the sheet (and Settings under it) back; leaving for another
screen drops it. On a phone it fills the screen under Batna's icon; GitHub (the channel's releases page) and the download or install button stay pinned at the bottom. It opens from the banner's "إيه
الجديد؟", from the notification, and from Settings › التحديثات (also "سجل
التغييرات": every build so far); downloading and installing happen in it
too. At the first launch after an update it opens once by itself, listing
everything since the build that ran before.

| Device | How the new build goes in |
|---|---|
| Android | `android/…/UpdateInstaller.kt` checks the APK (same package, same signing key, a versionCode no lower than the installed one) and hands it to PackageInstaller. Android asks once for "Install unknown apps", then shows its own confirmation. On Android 12+, once Batna installed itself, automatic mode updates quietly while Batna is in the background, and never during a study session, bank block, case or oral round. When notifications are allowed, one says the new version is in. |
| Mac | The verified `Batna.app.zip` is unzipped with `ditto` next to the running app, its code signature is checked against the running one ("Batna Code Signing"), and the two are swapped with renames, so a failure leaves the old app in place. In automatic mode it goes in at the next launch; otherwise "ثبّتها وافتح تاني". |
| Content pack | Kept in `<data>/updates/content.pack`, and switched to live once he is between sessions (else at the next start). No install. |

Automatic downloads wait while Android says the network is metered (mobile
data or Data Saver). Study data never moves: it stays in the data folder
across every update.

Trying it without GitHub (development builds only): build `batna-tools update
manifest` and `sign` into a folder with a test key, serve it with
`python3 -m http.server`, and run a debug build with
`BATNA_UPDATE_URL=http://127.0.0.1:8000 BATNA_UPDATE_KEY=<public key>
BATNA_UPDATE_PLATFORM=android-arm64 BATNA_BUILD=1`.
