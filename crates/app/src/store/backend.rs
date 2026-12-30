//! The review state the screens share: the log replayed through FSRS, the
//! verdicts, and the settings, kept in memory over the store. It implements
//! [`StudyStore`] for the study player and the other study screens.

#[cfg(test)]
mod journey_tests;
#[cfg(test)]
mod replay_perf;
#[cfg(test)]
mod reset_tests;
mod study;

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

use batna_core::content::{Body, Item, Status};
use batna_core::review::verify::{self, Check, Edit, Judgement, Verdict, Verdicts};
use batna_core::review::{LoggedReview, ReviewEvent, StudyStore, StudyStoreHandle};
use batna_core::srs::{self, CardState, ReviewSettings, Scheduler};
use dioxus::prelude::*;

use super::{Store, now_ms};
use crate::content::Library;
use crate::study::PLAYABLE;

/// What [`ReviewBackend::reload`] reports when a read fails.
const REVIEW_LOG: &str = "the review log";
const VERDICTS: &str = "the content checks";

/// Kinds the Cases screen plays, so they come back there when due (#242).
pub const CASE_KINDS: &[&str] = &["case", "calc"];

/// One study item with the lecture it belongs to.
#[derive(Clone, Debug)]
pub struct Entry {
    pub lecture: String,
    pub item: Item,
}

/// Every item in the built-in content, by id, in book order of lectures.
pub type Catalog = BTreeMap<String, Entry>;

pub fn catalog(lib: &Library) -> Catalog {
    lib.lectures
        .values()
        .flat_map(|l| {
            l.items.iter().map(|i| (i.id.clone(), Entry { lecture: l.lecture.clone(), item: i.clone() }))
        })
        .collect()
}

/// The `same_as` groups among the catalog's items (docs/CONTENT.md
/// § Duplicates): each group replays as one item.
pub fn twins(catalog: &Catalog) -> srs::Twins {
    srs::Twins::new(
        catalog.values().filter_map(|e| e.item.same_as.as_ref().map(|t| (e.item.id.clone(), t.clone()))),
    )
}

pub struct ReviewBackend {
    store: &'static Store,
    catalog: Catalog,
    pub settings: ReviewSettings,
    scheduler: Scheduler,
    /// The answers that count as progress: [`ReviewBackend::history`] less
    /// what a reset left out (`batna_core::reset`). The schedule, weak marks
    /// and stats replay this.
    log: Vec<LoggedReview>,
    /// Every answer logged, for activity counts (answers per day).
    history: Vec<LoggedReview>,
    /// The resets in force (#1341).
    resets: batna_core::reset::Resets,
    states: BTreeMap<String, CardState>,
    judgements: BTreeMap<String, Judgement>,
    /// His notes (`batna_core::note`), every live one.
    notes: Vec<batna_core::note::Note>,
    /// Bumps the screens' revision signal after every write.
    on_change: Option<Box<dyn FnMut()>>,
}

/// Rough time per item, for "about N minutes" on Today.
pub fn seconds_for(body: &Body) -> u32 {
    match body {
        Body::Card { .. } | Body::Cloze { .. } => 15,
        Body::Mcq { .. } => 45,
        Body::Enumerate { .. } | Body::Order { .. } => 60,
        Body::Table { .. } => 90,
        Body::Essay { .. } | Body::Calc { .. } => 120,
        Body::Case { .. } => 180,
    }
}

/// What Today shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Overview {
    /// Due items a study session plays (`study::PLAYABLE`).
    pub due: usize,
    /// Due cases and calc items, which the Cases screen plays (#242).
    pub due_cases: Vec<String>,
    pub due_minutes: u32,
    /// New items he can still start today (the daily cap and what's written).
    pub new_today: usize,
    /// New items written and not started yet, ignoring the cap.
    pub unseen: usize,
    pub due_tomorrow: u32,
    /// Items he has checked (✓ or ✎), and items he has seen at all.
    pub checked: usize,
    pub seen: usize,
    pub lectures: Vec<LectureProgress>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LectureProgress {
    pub id: String,
    pub title: String,
    pub total: usize,
    pub seen: usize,
    pub due: usize,
}

impl ReviewBackend {
    pub fn new(store: &'static Store, catalog: Catalog) -> Self {
        let mut b = Self {
            store,
            catalog,
            settings: ReviewSettings::default(),
            scheduler: Scheduler::default(),
            log: Vec::new(),
            history: Vec::new(),
            resets: Default::default(),
            states: BTreeMap::new(),
            judgements: BTreeMap::new(),
            notes: Vec::new(),
            on_change: None,
        };
        b.reload();
        b
    }

    /// Test-only: drops `table` from this backend's store, so the next
    /// write to it fails the way a broken disk would.
    #[cfg(test)]
    pub fn break_table(&self, table: &str) {
        self.store.conn.lock().unwrap().execute(&format!("DROP TABLE {table}"), []).unwrap();
    }

    /// Test-only: sets this backend's store read-only (`true`) or writable
    /// again, so a write fails and a retry after recovery can succeed.
    #[cfg(test)]
    pub fn set_read_only(&self, on: bool) {
        self.store.set_read_only(on);
    }

    /// Re-reads everything from the store.
    pub fn reload(&mut self) {
        self.settings = self.store.review_settings();
        self.scheduler =
            Scheduler::from_settings(&self.settings, super::zone()).with_twins(twins(&self.catalog));
        // A log or verdicts that can't be read keep the last good copy in use
        // (never an empty one that would make every item look new); Today
        // says so and offers to read again (store/health.rs).
        self.resets = self.store.resets();
        match self.store.reviews() {
            Ok(log) => {
                super::read_recovered(REVIEW_LOG);
                self.history = log;
            }
            Err(e) => super::read_failed(REVIEW_LOG, &e),
        }
        match self.store.judgements() {
            Ok(j) => {
                super::read_recovered(VERDICTS);
                self.judgements = j;
            }
            Err(e) => super::read_failed(VERDICTS, &e),
        }
        self.log = self.resets.progress(&self.history);
        self.notes = self.store.notes();
        self.refresh_own();
        self.replay();
    }

    /// A content update switched the library while Batna is open: the
    /// catalog follows it, so a verdict is stored with the item as he sees
    /// it now (its fingerprint), and new items count on Today.
    pub fn library_replaced(&mut self) {
        self.catalog = catalog(Library::get());
        self.reload();
        self.changed();
    }

    /// Puts his own cards in the catalog (and publishes the deck for the
    /// study player), replacing the previous set.
    fn refresh_own(&mut self) {
        let lec = crate::own::publish(self.store.own_cards());
        self.catalog.retain(|id, _| !batna_core::own::is_own(id));
        for item in &lec.items {
            self.catalog.insert(item.id.clone(), Entry { lecture: lec.lecture.clone(), item: item.clone() });
        }
    }

    /// Adds or changes one of his cards.
    pub fn save_own(&mut self, card: &batna_core::own::OwnCard) -> super::Result<()> {
        self.store.put_own_card(card)?;
        self.refresh_own();
        self.changed();
        Ok(())
    }

    /// Deletes one of his cards on every device. Its reviews stay in the log.
    pub fn delete_own(&mut self, id: &str) -> super::Result<()> {
        self.store.delete_own_card(id)?;
        self.refresh_own();
        self.changed();
        Ok(())
    }

    /// Every note he has written.
    pub fn notes(&self) -> &[batna_core::note::Note] {
        &self.notes
    }

    /// The note on `anchor`, if any.
    pub fn note(&self, anchor: &batna_core::note::Anchor) -> Option<&batna_core::note::Note> {
        self.notes.iter().find(|n| &n.anchor == anchor)
    }

    /// Saves what he typed on `anchor`: empty text deletes the note.
    pub fn save_note(
        &mut self,
        anchor: batna_core::note::Anchor,
        text: &str,
        page: Option<u32>,
    ) -> std::result::Result<(), NoteError> {
        use batna_core::note::{Save, save};
        let existing = self.note(&anchor).cloned();
        match save(anchor.clone(), text, page, existing.as_ref(), now_ms()).map_err(NoteError::Check)? {
            Save::Put(n) => self.store.put_note(&n),
            Save::Delete => self.store.delete_note(&anchor),
        }
        .map_err(NoteError::Store)?;
        self.notes = self.store.notes();
        self.changed();
        Ok(())
    }

    /// Items whose last answer was a miss, hidden ones left out
    /// (`crate::weak`).
    pub fn weak(&self) -> std::collections::BTreeSet<String> {
        let mut weak = crate::weak::weak_ids(&self.log, &self.scheduler.twins);
        weak.retain(|id| !self.hidden(id));
        weak
    }

    /// Re-reads everything and tells the screens (after an import).
    /// After the store changed from outside this run (a sync, a restore, an
    /// import): reload the review state and every synced-setting global.
    pub fn reload_and_notify(&mut self) {
        self.reload();
        crate::synced::reload();
        self.changed();
    }

    fn replay(&mut self) {
        self.states = self.scheduler.replay_all(&self.log);
    }

    /// Adds an answer just logged here. One newer than everything in the
    /// log changes only its item (`Scheduler::step`, audit F15); anything
    /// else (a clock set back) replays the whole log, which stays the rule.
    fn log_answer(&mut self, logged: batna_core::review::LoggedReview) {
        self.history.push(logged.clone());
        // An answer made here sorts after every reset this device has seen,
        // so it always counts; the check keeps that true by construction.
        if !self.resets.counts(&logged) {
            return;
        }
        let newest = batna_core::replay::newest(&self.log).cloned();
        let stepped = self.scheduler.step(&mut self.states, newest.as_ref(), &logged);
        self.log.push(logged);
        if !stepped {
            self.replay();
        }
        #[cfg(test)]
        debug_assert_eq!(self.states, self.scheduler.replay_all(&self.log), "a step left the replay");
    }

    fn changed(&mut self) {
        if let Some(f) = &mut self.on_change {
            f();
        }
    }

    pub fn entry(&self, item_id: &str) -> Option<&Entry> {
        self.catalog.get(item_id)
    }

    pub fn judgement(&self, item_id: &str) -> Option<&Judgement> {
        self.judgements.get(item_id)
    }

    /// Items he marked ✗ whose content changed since (a content update fixed
    /// them): they are back in review and ask ✓ / ✎ / ✗ again (#1352),
    /// with the item's fingerprint now.
    pub fn fixed_wrong(&self) -> Vec<(String, String)> {
        self.judgements
            .iter()
            .filter(|(_, j)| j.verdict == Verdict::Wrong)
            .filter_map(|(id, j)| {
                let e = self.entry(id)?;
                (!j.current(&e.item)).then(|| (id.clone(), verify::fingerprint(&e.item)))
            })
            .collect()
    }

    /// Whether to ask ✓ / ✎ / ✗ for an item. Unknown items never ask.
    pub fn check(&self, item_id: &str) -> Check {
        match self.entry(item_id) {
            Some(e) => verify::check(&e.item, self.judgement(item_id)),
            None => Check::Settled,
        }
    }

    /// Records ✓ / ✎ / ✗ on the item as it is now. False when it wasn't
    /// saved (reported to the log).
    pub fn judge(&mut self, item_id: &str, verdict: Verdict, edit: Edit, note: Option<String>) -> bool {
        let Some(entry) = self.entry(item_id) else {
            crate::diag::report!("no item {item_id} to judge");
            return false;
        };
        let j = Judgement {
            verdict,
            edit: if verdict == Verdict::Edited { edit } else { Edit::new() },
            note: note.map(|n| n.trim().to_string()).filter(|n| !n.is_empty()),
            fingerprint: verify::fingerprint(&entry.item),
            at_ms: now_ms(),
        };
        if let Err(e) = self.store.set_judgement(item_id, Some(&j)) {
            super::write_failed(&format!("the verdict on {item_id}"), &e);
            return false;
        }
        super::write_recovered(&format!("the verdict on {item_id}"));
        self.judgements.insert(item_id.to_string(), j);
        self.changed();
        true
    }

    /// Takes a verdict back: the item is unverified again. False when it
    /// wasn't saved (reported to the log).
    pub fn undo_judgement(&mut self, item_id: &str) -> bool {
        if let Err(e) = self.store.set_judgement(item_id, None) {
            super::write_failed(&format!("taking back the verdict on {item_id}"), &e);
            return false;
        }
        super::write_recovered(&format!("taking back the verdict on {item_id}"));
        self.judgements.remove(item_id);
        self.changed();
        true
    }

    /// False when the settings weren't saved (reported to the log).
    pub fn set_settings(&mut self, mut settings: ReviewSettings) -> bool {
        // The background refit writes `fsrs` straight to the store, so the
        // copy these settings were built from may be older (#248). No screen
        // edits the fit, so the stored one always wins.
        settings.fsrs = self.store.review_settings().fsrs;
        if let Err(e) = self.store.put_review_settings(&settings) {
            super::write_failed("review settings", &e);
            return false;
        }
        super::write_recovered("review settings");
        self.settings = settings;
        self.scheduler =
            Scheduler::from_settings(&self.settings, super::zone()).with_twins(twins(&self.catalog));
        self.replay();
        self.changed();
        true
    }

    /// Items falling due on each of the next `days` study days (index 0 is
    /// today, overdue included). Items marked ✗ are left out.
    pub fn due_forecast(&self, days: usize, now_ms: i64) -> Vec<u32> {
        self.scheduler.forecast(self.states.values().filter(|s| self.comes_back(&s.item_id)), now_ms, days)
    }

    /// Answers logged today (every screen, evidence included).
    /// The study day `now_ms` falls in (the rollover hour applied).
    pub fn study_day(&self, now_ms: i64) -> i64 {
        self.scheduler.day.day(now_ms)
    }

    /// Answers logged on each of the last `days` study days, oldest first
    /// (the last entry is today).
    pub fn answers_per_day(&self, days: usize, now_ms: i64) -> Vec<u32> {
        let today = self.scheduler.day.day(now_ms);
        let mut out = vec![0; days];
        for l in &self.history {
            let ago = today - self.scheduler.day.day(l.event.at_ms);
            if (0..days as i64).contains(&ago) {
                out[days - 1 - ago as usize] += 1;
            }
        }
        out
    }

    pub fn answers_today(&self, now_ms: i64) -> usize {
        let today = self.scheduler.day.day(now_ms);
        self.history.iter().filter(|l| self.scheduler.day.day(l.event.at_ms) == today).count()
    }

    /// New items started on each of the last `days` study days, oldest
    /// first (the last entry is today).
    pub fn learned_per_day(&self, days: usize, now_ms: i64) -> Vec<u32> {
        let today = self.scheduler.day.day(now_ms);
        let mut out = vec![0; days];
        let started = self.scheduler.twins.first_per_group(self.states.values(), |s| s.item_id.as_str());
        for first in started.into_iter().filter_map(|s| s.first_review_ms) {
            let ago = today - self.scheduler.day.day(first);
            if (0..days as i64).contains(&ago) {
                out[days - 1 - ago as usize] += 1;
            }
        }
        out
    }

    pub fn reviews_logged(&self) -> usize {
        self.history.len()
    }

    /// Items in `scope` that have a schedule now (seen at least once), for
    /// the reset sheet's "N cards restart".
    pub fn seen_in(&self, scope: &batna_core::reset::Scope) -> usize {
        self.states.keys().filter(|id| scope.covers(id) && self.catalog.contains_key(*id)).count()
    }

    /// The schedule as replayed now, for tests that compare before and after.
    #[cfg(test)]
    pub fn states(&self) -> &BTreeMap<String, CardState> {
        &self.states
    }

    /// The verdicts export (`batna.verdicts/v1`), every verdict on every item.
    pub fn verdicts(&self, now_ms: i64) -> Verdicts {
        Verdicts::from_judgements(self.judgements.iter().map(|(id, j)| (id.as_str(), j)), now_ms)
    }

    /// Verdicts given after `since_ms` (the last export), by kind.
    pub fn unsent_verdicts(&self, since_ms: Option<i64>) -> batna_core::review::verify::Unsent {
        batna_core::review::verify::Unsent::from_judgements(self.judgements.values(), since_ms)
    }

    pub fn verdict_counts(&self) -> HashMap<Verdict, usize> {
        let mut out = HashMap::new();
        for j in self.judgements.values() {
            *out.entry(j.verdict).or_default() += 1;
        }
        out
    }

    fn hidden(&self, item_id: &str) -> bool {
        self.check(item_id) == Check::Hidden
    }

    fn kind(&self, item_id: &str) -> Option<&'static str> {
        self.entry(item_id).map(|e| e.item.body.kind())
    }

    /// Items some screen brings back when due: a session's kinds and the
    /// Cases screen's. MCQs are scored in the bank and have no review round,
    /// so their schedule never shows as work (#242).
    fn comes_back(&self, item_id: &str) -> bool {
        self.kind(item_id).is_some_and(|k| PLAYABLE.contains(&k) || CASE_KINDS.contains(&k))
            && !self.hidden(item_id)
    }

    fn due_states(&self, now_ms: i64) -> Vec<&CardState> {
        self.scheduler.due(self.states.values().filter(|s| self.comes_back(&s.item_id)), now_ms)
    }

    /// Due items a study session can play, most urgent first.
    pub fn session_due(&self, now_ms: i64) -> Vec<String> {
        self.due_states(now_ms)
            .into_iter()
            .filter(|s| self.kind(&s.item_id).is_some_and(|k| PLAYABLE.contains(&k)))
            .map(|s| s.item_id.clone())
            .collect()
    }

    pub fn overview(&self, lib: &Library, now_ms: i64) -> Overview {
        let (due, cases): (Vec<_>, Vec<_>) = self
            .due_states(now_ms)
            .into_iter()
            .partition(|s| self.kind(&s.item_id).is_some_and(|k| PLAYABLE.contains(&k)));
        // A `same_as` group is one review: count it once overall, and once
        // in each lecture it is due in.
        let twins = &self.scheduler.twins;
        let all_due = due;
        let due = twins.first_per_group(all_due.iter().copied(), |s| s.item_id.as_str());
        let due_minutes = due
            .iter()
            .filter_map(|s| self.entry(&s.item_id))
            .map(|e| seconds_for(&e.item.body))
            .sum::<u32>()
            .div_ceil(60);
        let unseen = twins
            .first_per_group(
                self.catalog.keys().filter(|id| !self.states.contains_key(*id) && !self.hidden(id)),
                |id| id.as_str(),
            )
            .len();
        // Due on tomorrow's study day: a short interval that lands later
        // today is today's, one that lands after tomorrow's start is still
        // tomorrow's.
        let tomorrow = self.scheduler.day.day(now_ms) + 1;
        let due_tomorrow = twins
            .first_per_group(
                self.states.values().filter(|s| {
                    s.due_ms.is_some_and(|d| d > now_ms && self.scheduler.day.day(d) == tomorrow)
                        && self.comes_back(&s.item_id)
                }),
                |s| s.item_id.as_str(),
            )
            .len() as u32;
        let checked = self
            .catalog
            .iter()
            .filter(|(id, e)| verify::check(&e.item, self.judgement(id)) == Check::Settled)
            .count();
        let mut lectures = Vec::new();
        for entry in &lib.index.lectures {
            let Some(lec) = lib.lectures.get(&entry.id) else { continue };
            let seen = lec.items.iter().filter(|i| self.states.contains_key(&i.id)).count();
            if seen == 0 {
                continue;
            }
            let lec_due = twins
                .first_per_group(
                    all_due.iter().filter(|s| self.entry(&s.item_id).is_some_and(|e| e.lecture == entry.id)),
                    |s| s.item_id.as_str(),
                )
                .len();
            lectures.push(LectureProgress {
                id: entry.id.clone(),
                title: entry.title.clone(),
                total: lec.items.len(),
                seen,
                due: lec_due,
            });
        }
        Overview {
            due: due.len(),
            due_cases: cases.into_iter().map(|s| s.item_id.clone()).collect(),
            due_minutes,
            new_today: self.new_left_today(now_ms).min(unseen),
            unseen,
            due_tomorrow,
            checked,
            seen: self.states.keys().filter(|id| self.catalog.contains_key(*id)).count(),
            lectures,
        }
    }
}

/// Why a note didn't save.
#[derive(Debug)]
pub enum NoteError {
    Check(batna_core::note::Problem),
    Store(super::StoreError),
}

/// The review state in context, with a revision the screens subscribe to.
#[derive(Clone)]
pub struct Review {
    pub backend: Rc<RefCell<ReviewBackend>>,
    pub revision: Signal<u64>,
}

/// Called once in `App`: opens the store, provides [`Review`] and the
/// [`StudyStoreHandle`] for the study screens, and starts the weekly FSRS
/// refit in the background.
pub fn use_provide_review() {
    let review = use_context_provider(|| {
        let backend = Rc::new(RefCell::new(ReviewBackend::new(super::shared(), catalog(Library::get()))));
        let mut revision = Signal::new(0);
        backend.borrow_mut().on_change = Some(Box::new(move || *revision.write() += 1));
        spawn_refit();
        Review { backend, revision }
    });
    use_context_provider(|| StudyStoreHandle(review.backend.clone() as Rc<RefCell<dyn StudyStore>>));
}

/// Test-only: a [`Review`] over its own fresh in-memory store, so a test's
/// answers never leak into another test through the shared store.
#[cfg(test)]
pub fn test_review() -> Review {
    let store: &'static Store =
        Box::leak(Box::new(Store::open_in_memory().expect("an in-memory database always opens")));
    test_review_on(store)
}

/// Test-only: a [`Review`] over `store` (the test thread's `shared()`, for
/// code that reads both).
#[cfg(test)]
pub fn test_review_on(store: &'static Store) -> Review {
    let backend = Rc::new(RefCell::new(ReviewBackend::new(store, catalog(Library::get()))));
    let mut revision = Signal::new(0);
    backend.borrow_mut().on_change = Some(Box::new(move || *revision.write() += 1));
    Review { backend, revision }
}

/// The review state, subscribed: the calling component re-renders after
/// every answer, verdict or settings change.
pub fn use_review() -> Review {
    let review = use_context::<Review>();
    let _ = (review.revision)();
    review
}

/// Fits personal FSRS parameters once a week when there are enough reviews
/// (`MIN_REVIEWS_TO_OPTIMIZE`). Off the UI thread; the new parameters apply
/// from the next launch.
fn spawn_refit() {
    let _ = std::thread::Builder::new().name("fsrs-refit".into()).spawn(|| {
        let store = super::shared();
        let now = now_ms();
        let settings = store.review_settings();
        if !settings.refit_due(now) {
            return;
        }
        let Ok(log) = store.reviews() else { return };
        let scheduler = Scheduler::from_settings(&settings, super::zone());
        if let Some(params) = scheduler.optimize(&log, now) {
            // Re-read so a settings change made meanwhile isn't lost.
            let mut latest = store.review_settings();
            latest.fsrs = Some(params);
            let _ = store.put_review_settings(&latest);
        }
    });
}

#[cfg(test)]
mod tests;
