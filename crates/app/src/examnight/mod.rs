//! «ملخص ليلة الامتحان» (Mohamed, 2026-12-26): one page per course with
//! what to read the night before its exam, and a button that prints it or
//! saves it as a PDF.
//!
//! His own first: the facts he missed last time he answered them (the weak
//! marks, `crate::weak`), his notes and his highlights. Then the book's:
//! every تحشيشة (an enumerate's hook, a lesson's mnemonic), the high-yield
//! facts (cards and clozes tagged `high-yield`) and the comparison tables.
//! Each part can be switched off, and the sheet can narrow to one lecture.
//!
//! The sheet itself (layout, print stylesheet, print copy) is shared with
//! Steps in `study_ui::ExamSheet`; this module picks Batna's content for it.
//! It is a page on the lecture page stack (`lecture::open`), like the
//! abbreviations dictionary, so Back and leaving the screen close it.

use std::collections::BTreeSet;

use batna_core::content::{Body, Item, OutlineEntry, Status};
use batna_core::highlight::{self as hl, Highlight, Saved};
use batna_core::lesson::StepBody;
use batna_core::note::{Anchor, Note};
use batna_core::program::{course_of, lecture_of};
use batna_core::review::StudyStore;
use dioxus::prelude::*;
use study_ui::{SheetEntry, SheetGroup, SheetPart};

use crate::Ui;
use crate::content::{Library, lecture_no};
use crate::i18n::examnight as tx;
use crate::look::{Css, css};

const CSS: Css = css!("src/examnight/examnight.css");

/// The page id on the lecture page stack.
pub const PAGE: &str = "exam-night";

/// The sheet's parts, in the order they show.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Part {
    Weak,
    Notes,
    Highlights,
    Hooks,
    Key,
    Tables,
}

impl Part {
    pub const ALL: [Part; 6] =
        [Part::Weak, Part::Notes, Part::Highlights, Part::Hooks, Part::Key, Part::Tables];

    pub fn key(self) -> &'static str {
        match self {
            Part::Weak => "weak",
            Part::Notes => "notes",
            Part::Highlights => "highlights",
            Part::Hooks => "hooks",
            Part::Key => "key",
            Part::Tables => "tables",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Part::Weak => tx::PART_WEAK,
            Part::Notes => tx::PART_NOTES,
            Part::Highlights => tx::PART_HIGHLIGHTS,
            Part::Hooks => tx::PART_HOOKS,
            Part::Key => tx::PART_KEY,
            Part::Tables => tx::PART_TABLES,
        }
    }
}

/// What he has made that the sheet gathers, read from the store.
pub struct Mine<'a> {
    /// Items whose last answer was a miss (hidden items already left out).
    pub weak: &'a BTreeSet<String>,
    pub notes: &'a [Note],
    /// Live highlights by lesson id.
    pub highlights: &'a [(String, Highlight)],
    /// Items he hid from study (✗ in the content check).
    pub hidden: &'a dyn Fn(&str) -> bool,
}

/// `{{c1::answer::hint}}` → `**answer**`, so the answer stands out.
pub fn cloze_bold(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(open) = rest.find("{{") {
        out.push_str(&rest[..open]);
        let inner = &rest[open + 2..];
        let Some(close) = inner.find("}}") else {
            out.push_str(&rest[open..]);
            return out;
        };
        let blank = &inner[..close];
        let answer = blank.split("::").nth(1).unwrap_or(blank);
        out.push_str("**");
        out.push_str(answer);
        out.push_str("**");
        rest = &inner[close + 2..];
    }
    out.push_str(rest);
    out
}

/// Lesson markup to the sheet's: `==key term==` reads bold.
fn lesson_text(text: &str) -> String {
    text.replace("==", "**")
}

/// "ص 28", or "سلايد 7" in a lecture taught from slides.
fn cite_item(lib: &Library, item: &Item) -> String {
    if item.src.page == 0 {
        return String::new();
    }
    crate::notes::cite(crate::pagesheet::scope(lib, &item.id).book(), item.src.page)
}

/// One item as an entry on the sheet: the fact it teaches, in the shortest
/// form that still holds the answer.
pub fn item_entry(lib: &Library, item: &Item) -> SheetEntry {
    let cite = cite_item(lib, item);
    let fact = |text: String, answer: Option<String>| SheetEntry::Fact { text, answer, cite: cite.clone() };
    match &item.body {
        Body::Card { front, back } => fact(front.clone(), Some(back.clone())),
        Body::Cloze { text, extra } => {
            let mut t = cloze_bold(text);
            if let Some(extra) = extra.as_deref().filter(|e| !e.trim().is_empty()) {
                t = format!("{t} ({extra})");
            }
            fact(t, None)
        }
        Body::Mcq { stem, options, answer, objective, .. } => match objective {
            Some(o) => fact(o.clone(), None),
            None => fact(stem.clone(), options.get(*answer).cloned()),
        },
        Body::Enumerate { prompt, points, hook, .. } => {
            SheetEntry::List { prompt: prompt.clone(), points: points.clone(), hook: hook.clone(), cite }
        }
        Body::Order { prompt, steps } => {
            SheetEntry::List { prompt: prompt.clone(), points: steps.clone(), hook: None, cite }
        }
        Body::Essay { prompt, outline } => {
            let points = outline
                .iter()
                .flat_map(|e| match e {
                    OutlineEntry::Heading(h) => vec![h.clone()],
                    OutlineEntry::Section(s) => {
                        s.iter().map(|(k, v)| format!("{k}: {}", v.join("; "))).collect()
                    }
                })
                .collect();
            SheetEntry::List { prompt: prompt.clone(), points, hook: None, cite }
        }
        Body::Table { title, columns, rows, .. } => {
            SheetEntry::Table { title: title.clone(), columns: columns.clone(), rows: rows.clone(), cite }
        }
        Body::Case { stem, steps } => {
            let answers: Vec<String> = steps
                .iter()
                .map(|s| match s.answer.and_then(|a| s.options.get(a)) {
                    Some(o) => format!("{} → {o}", s.question),
                    None => format!("{} → {}", s.question, s.why),
                })
                .collect();
            SheetEntry::List { prompt: stem.clone(), points: answers, hook: None, cite }
        }
        Body::Calc { stem, expect, interpret, .. } => {
            fact(stem.clone(), Some(format!("{expect}: {interpret}")))
        }
    }
}

/// The lecture of `course` whose printed pages hold `page` (a note on a
/// book page names no lecture).
fn lecture_at(lib: &Library, book: &str, page: u32) -> Option<String> {
    if book.contains('.') {
        return Some(book.to_string());
    }
    lib.index
        .lectures
        .iter()
        .find(|e| course_of(&e.id) == book && e.pages[0] <= page && page <= e.pages[1])
        .map(|e| e.id.clone())
}

/// The lecture a note belongs to, for grouping.
fn note_lecture(lib: &'static Library, note: &Note) -> Option<String> {
    match &note.anchor {
        Anchor::Item(id) | Anchor::Lesson(id) => Some(lecture_of(id).to_string()),
        Anchor::Page { book, page } => lecture_at(lib, book, *page),
    }
}

/// Builds the sheet of `course` (narrowed to `lecture` when given) with the
/// parts in `parts`, lectures in book order within each part.
pub fn build(
    lib: &'static Library,
    course: &str,
    lecture: Option<&str>,
    parts: &BTreeSet<Part>,
    mine: &Mine,
) -> Vec<SheetPart> {
    let lectures: Vec<&str> = lib
        .index
        .lectures
        .iter()
        .map(|e| e.id.as_str())
        .filter(|id| course_of(id) == course && lecture.is_none_or(|l| l == *id))
        .collect();
    let heading = |id: &str| format!("{}. {}", lecture_no(id), lib.title(id));
    let live = |i: &&Item| i.status != Status::Rejected && !(mine.hidden)(&i.id);
    let items = |id: &str| lib.lectures.get(id).map(|l| l.items.iter().filter(live).collect::<Vec<_>>());
    let mut out = Vec::new();
    for part in Part::ALL.into_iter().filter(|p| parts.contains(p)) {
        let mut groups = Vec::new();
        for &id in &lectures {
            let entries: Vec<SheetEntry> = match part {
                Part::Weak => items(id)
                    .unwrap_or_default()
                    .into_iter()
                    .filter(|i| mine.weak.contains(&i.id))
                    .map(|i| item_entry(lib, i))
                    .collect(),
                Part::Notes => notes_of(lib, id, mine.notes),
                Part::Highlights => highlights_of(lib, id, mine.highlights),
                Part::Hooks => hooks_of(lib, id, &items(id).unwrap_or_default()),
                Part::Key => items(id)
                    .unwrap_or_default()
                    .into_iter()
                    .filter(|i| matches!(i.body, Body::Card { .. } | Body::Cloze { .. }))
                    .filter(|i| i.tags.iter().any(|t| t == "high-yield"))
                    .map(|i| item_entry(lib, i))
                    .collect(),
                Part::Tables => items(id)
                    .unwrap_or_default()
                    .into_iter()
                    .filter(|i| matches!(i.body, Body::Table { .. }))
                    .map(|i| item_entry(lib, i))
                    .collect(),
            };
            if !entries.is_empty() {
                groups.push(SheetGroup { key: id.to_string(), heading: heading(id), entries });
            }
        }
        out.push(SheetPart { key: part.key().to_string(), heading: part.label().to_string(), groups });
    }
    out
}

/// His notes on a lecture's items, lesson steps and book pages, in page order.
fn notes_of(lib: &'static Library, lecture: &str, notes: &[Note]) -> Vec<SheetEntry> {
    let mut mine: Vec<(Option<u32>, &Note)> = notes
        .iter()
        .filter(|n| note_lecture(lib, n).as_deref() == Some(lecture))
        .map(|n| (crate::notes::place(lib, n).map(|(_, p)| p), n))
        .collect();
    mine.sort_by(|a, b| (a.0.is_none(), a.0, &a.1.anchor).cmp(&(b.0.is_none(), b.0, &b.1.anchor)));
    mine.into_iter()
        .map(|(_, n)| SheetEntry::Mine {
            text: n.text.clone(),
            on: match n.anchor {
                Anchor::Page { .. } => String::new(),
                _ => crate::notes::label(lib, &n.anchor),
            },
            tone: String::new(),
            cite: crate::notes::place(lib, n).map(|(b, p)| crate::notes::cite(&b, p)).unwrap_or_default(),
        })
        .collect()
}

/// His highlights in a lecture's lessons, lesson by lesson, step by step.
fn highlights_of(lib: &Library, lecture: &str, highlights: &[(String, Highlight)]) -> Vec<SheetEntry> {
    let Some(file) = lib.lessons.get(lecture) else { return Vec::new() };
    let mut out = Vec::new();
    for lesson in &file.lessons {
        let mut here: Vec<&Highlight> =
            highlights.iter().filter(|(l, _)| *l == lesson.id).map(|(_, h)| h).collect();
        here.sort_by_key(|h| (h.step, h.at));
        for h in here {
            let page = lesson.steps.get(h.step).and_then(|s| s.page);
            out.push(SheetEntry::Mine {
                text: h.quote.clone(),
                on: tx::in_lesson(&lesson.title),
                tone: h.colour.as_str().to_string(),
                cite: page
                    .map(|p| crate::notes::cite(crate::pagesheet::scope(lib, lecture).book(), p))
                    .unwrap_or_default(),
            });
        }
    }
    out
}

/// Every تحشيشة of a lecture: its enumerate lists that carry a hook, then
/// its lessons' mnemonics.
fn hooks_of(lib: &Library, lecture: &str, items: &[&Item]) -> Vec<SheetEntry> {
    let mut out: Vec<SheetEntry> = items
        .iter()
        .filter(|i| matches!(&i.body, Body::Enumerate { hook: Some(h), .. } if !h.trim().is_empty()))
        .map(|i| item_entry(lib, i))
        .collect();
    let book = crate::pagesheet::scope(lib, lecture).book().to_string();
    for lesson in lib.lessons.get(lecture).map(|f| f.lessons.as_slice()).unwrap_or_default() {
        for step in &lesson.steps {
            if let StepBody::Mnemonic { word, parts, hook } = &step.body {
                out.push(SheetEntry::List {
                    prompt: lesson_text(word),
                    points: parts
                        .iter()
                        .map(|p| format!("**{}**: {}", p.key, lesson_text(&p.text)))
                        .collect(),
                    hook: hook.as_deref().map(lesson_text),
                    cite: step.page.map(|p| crate::notes::cite(&book, p)).unwrap_or_default(),
                });
            }
        }
    }
    out
}

/// Every live highlight in the course's lessons, by lesson id.
fn course_highlights(course: &str) -> Vec<(String, Highlight)> {
    crate::store::shared()
        .settings_with_prefix::<Saved>(&format!("hl.{course}."))
        .into_iter()
        .filter_map(|(key, saved)| {
            let Saved::Live(h) = saved else { return None };
            let lesson = key.strip_prefix("hl.")?.strip_suffix(&format!(".{}", h.id))?.to_string();
            debug_assert_eq!(hl::key(&lesson, &h.id), key);
            Some((lesson, h))
        })
        .collect()
}

/// The course the page shows; set by whoever opens it.
pub(crate) static COURSE: GlobalSignal<Option<String>> = Signal::global(|| None);
/// The one lecture it narrows to (`None`: the whole course).
static LECTURE: GlobalSignal<Option<String>> = Signal::global(|| None);
/// The parts switched on.
static PARTS: GlobalSignal<BTreeSet<Part>> = Signal::global(|| Part::ALL.into_iter().collect());

/// Opens the sheet over the current screen at `course` (`None`: the course
/// in view, else the first one).
pub fn open(ui: Ui, course: Option<String>) {
    crate::pagesheet::close();
    let course = course.or_else(crate::courses::focus::current);
    if *COURSE.peek() != course {
        *LECTURE.write() = None;
    }
    *COURSE.write() = course;
    crate::lecture::open(ui, PAGE);
}

/// More's and the rail's way in.
pub fn open_tool(ui: Ui) {
    open(ui, None);
}

/// Whether the sheet is the page on show (the sidebar marks its tool).
pub fn shown(ui: Ui) -> bool {
    crate::lecture::shown(*ui.screen.read()).as_deref() == Some(PAGE)
}

/// The courses with lectures, in the program's order.
fn courses(lib: &Library) -> Vec<(&str, &str)> {
    lib.program
        .courses
        .iter()
        .filter(|c| lib.index.lectures.iter().any(|e| course_of(&e.id) == c.id))
        .map(|c| (c.id.as_str(), c.short.as_str()))
        .collect()
}

#[component]
pub fn ExamNight() -> Element {
    let review = crate::store::use_review();
    let lib = Library::get();
    let list = courses(lib);
    let Some(course) = COURSE()
        .filter(|c| list.iter().any(|(id, _)| id == c))
        .or_else(|| list.first().map(|(id, _)| id.to_string()))
    else {
        return rsx! {};
    };
    let course_title =
        lib.program.courses.iter().find(|c| c.id == course).map(|c| c.title.clone()).unwrap_or_default();
    let lectures: Vec<(String, String)> = lib
        .index
        .lectures
        .iter()
        .filter(|e| course_of(&e.id) == course)
        .map(|e| (e.id.clone(), format!("{}. {}", lecture_no(&e.id), e.title)))
        .collect();
    let lecture = LECTURE().filter(|l| lectures.iter().any(|(id, _)| id == l));
    let on = PARTS();
    let parts = {
        let b = review.backend.borrow();
        let weak = b.weak();
        let highlights = course_highlights(&course);
        let hidden = |id: &str| b.is_hidden(id);
        let mine = Mine { weak: &weak, notes: b.notes(), highlights: &highlights, hidden: &hidden };
        build(lib, &course, lecture.as_deref(), &on, &mine)
    };
    let total: usize = parts.iter().map(SheetPart::len).sum();
    let title = match &lecture {
        Some(l) => format!("{} · {}", tx::TITLE, lib.lecture_tag(l)),
        None => format!("{} · {}", tx::TITLE, lib.course_short(&course)),
    };
    let sub = match &lecture {
        Some(l) => format!("{} · {}", lib.title(l), tx::entries(total)),
        None => format!("{course_title} · {}", tx::entries(total)),
    };
    let mut printing = use_signal(|| None::<Result<(), String>>);

    rsx! {
        style { {crate::lecture::CSS.text()} }
        style { {study_ui::EXAM_SHEET_CSS} }
        style { {CSS.text()} }
        div { class: "lec-page xn",
            div { class: "xn-top",
                button {
                    class: "icon-button lec-back",
                    "data-back": "true",
                    aria_label: crate::i18n::lecture::BACK,
                    title: crate::i18n::lecture::BACK,
                    onclick: move |_| crate::lecture::close(),
                    span { aria_hidden: "true", "→" }
                }
                header { class: "page-head",
                    h1 { {tx::TITLE} }
                    p { class: "page-sub", {tx::LEAD} }
                }
            }
            div { class: "xn-row", role: "group", aria_label: tx::COURSES,
                for (id, short) in list {
                    button {
                        key: "{id}",
                        class: "chip tap-chip",
                        "data-tone": if id == course { "accent" } else { "" },
                        aria_pressed: if id == course { "true" } else { "false" },
                        onclick: move |_| {
                            *COURSE.write() = Some(id.to_string());
                            *LECTURE.write() = None;
                        },
                        "{short}"
                    }
                }
            }
            label { class: "xn-lecture",
                span { {tx::LECTURE} }
                select {
                    dir: "auto",
                    onchange: move |e| {
                        let v = e.value();
                        *LECTURE.write() = (!v.is_empty()).then_some(v);
                    },
                    option { value: "", selected: lecture.is_none(), {tx::ALL_LECTURES} }
                    for (id, name) in lectures {
                        option { key: "{id}", value: "{id}", selected: lecture.as_deref() == Some(id.as_str()), "{name}" }
                    }
                }
            }
            div { class: "xn-row", role: "group", aria_label: tx::PARTS,
                for part in Part::ALL {
                    button {
                        key: "{part.key()}",
                        class: "chip tap-chip",
                        "data-tone": if on.contains(&part) { "accent" } else { "" },
                        aria_pressed: if on.contains(&part) { "true" } else { "false" },
                        onclick: move |_| {
                            let mut parts = PARTS.write();
                            if !parts.remove(&part) {
                                parts.insert(part);
                            }
                        },
                        {part.label()}
                    }
                }
            }
            div { class: "xn-print",
                button {
                    class: "btn btn-primary",
                    disabled: total == 0,
                    onclick: move |_| {
                        let title = format!("Batna - {course_title} - exam night");
                        spawn(async move { printing.set(Some(crate::platform::print::sheet(&title).await)) });
                    },
                    {tx::PRINT}
                }
                p { class: "muted small", {tx::PRINT_HINT} }
                if let Some(Err(_)) = printing() {
                    p { class: "small", role: "status", {tx::PRINT_FAILED} }
                }
            }
            study_ui::ExamSheet { title, sub, parts, empty: tx::EMPTY.to_string() }
            if total > 0 {
                p { class: "muted small", {tx::UNVERIFIED} }
            }
        }
    }
}

/// The Lessons screen's way in, beside the abbreviations.
#[component]
pub fn OpenButton() -> Element {
    let ui = use_context::<Ui>();
    rsx! {
        button { class: "chip tap-chip xn-open", onclick: move |_| open(ui, None), {tx::TITLE} }
    }
}

#[cfg(test)]
mod tests;
