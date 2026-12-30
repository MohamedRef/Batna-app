use std::collections::BTreeMap;

use batna_core::highlight::{Colour, Shape, Style};
use batna_core::review::{Grade, Origin, ReviewEvent};

use super::*;
use crate::prefs::DevicePrefs;

fn counts(parts: &[SheetPart]) -> BTreeMap<String, usize> {
    parts.iter().map(|p| (p.key.clone(), p.len())).collect()
}

fn all() -> BTreeSet<Part> {
    Part::ALL.into_iter().collect()
}

/// A high-yield card, an enumerate with a hook and a table from one lecture.
fn picks(lecture: &str) -> (String, String, String) {
    let items = &Library::get().lectures[lecture].items;
    let hy = |i: &&Item| i.tags.iter().any(|t| t == "high-yield");
    let card = items.iter().filter(hy).find(|i| matches!(i.body, Body::Card { .. })).unwrap();
    let hook = items.iter().find(|i| matches!(&i.body, Body::Enumerate { hook: Some(_), .. })).unwrap();
    let table = items.iter().find(|i| matches!(i.body, Body::Table { .. })).unwrap();
    (card.id.clone(), hook.id.clone(), table.id.clone())
}

fn highlight(step: usize, quote: &str) -> Highlight {
    Highlight {
        id: "h1".into(),
        step,
        quote: quote.into(),
        prefix: String::new(),
        suffix: String::new(),
        at: 0,
        colour: Colour::Green,
        style: Style::Fill,
        shape: Shape::Pill,
    }
}

#[test]
fn cloze_answers_read_bold() {
    assert_eq!(
        cloze_bold("OR = {{c1::ad/bc}} in {{c2::case-control::design}}"),
        "OR = **ad/bc** in **case-control**"
    );
    assert_eq!(cloze_bold("no blanks"), "no blanks");
    assert_eq!(cloze_bold("open {{c1::x"), "open {{c1::x");
}

#[test]
fn the_sheet_gathers_his_marks_then_the_books_in_order() {
    let lib = Library::get();
    let (card, hook, table) = picks("res.L05");
    let weak = BTreeSet::from([table.clone()]);
    let notes = vec![Note {
        anchor: Anchor::Item(card.clone()),
        text: "اسأل عن الـ OR".into(),
        page: None,
        created_ms: 1,
        edited_ms: 1,
    }];
    let lesson = lib.lessons["res.L05"].lessons[0].id.clone();
    let highlights = vec![(lesson.clone(), highlight(0, "comparison group"))];
    let hidden = |_: &str| false;
    let mine = Mine { weak: &weak, notes: &notes, highlights: &highlights, hidden: &hidden };
    let parts = build(lib, "res", None, &all(), &mine);
    let keys: Vec<&str> = parts.iter().map(|p| p.key.as_str()).collect();
    assert_eq!(keys, ["weak", "notes", "highlights", "hooks", "key", "tables"]);
    let n = counts(&parts);
    assert_eq!((n["weak"], n["notes"], n["highlights"]), (1, 1, 1), "{n:?}");
    assert!(n["hooks"] > 50 && n["key"] > 50 && n["tables"] > 50, "{n:?}");

    // His own: grouped under their lecture, with what they are on.
    let group = &parts[0].groups[0];
    assert_eq!(group.key, "res.L05");
    assert!(matches!(&group.entries[0], SheetEntry::Table { .. }));
    let SheetEntry::Mine { on, tone, .. } = &parts[1].groups[0].entries[0] else { panic!() };
    assert!(tone.is_empty() && !on.is_empty());
    let SheetEntry::Mine { text, tone, on, .. } = &parts[2].groups[0].entries[0] else { panic!() };
    assert_eq!((text.as_str(), tone.as_str()), ("comparison group", "green"));
    assert!(on.contains(&lib.lessons["res.L05"].lessons[0].title));

    // The book's: the hook list, a lesson mnemonic, high-yield cards only,
    // and the tables, every entry citing its slide.
    let l05 = |p: usize| parts[p].groups.iter().find(|g| g.key == "res.L05").unwrap();
    assert!(l05(3).entries.iter().any(|e| matches!(e, SheetEntry::List { hook: Some(_), .. })));
    let item = |id: &str| lib.lectures["res.L05"].items.iter().find(|i| i.id == id).unwrap();
    assert!(l05(3).entries.contains(&item_entry(lib, item(&hook))));
    assert!(l05(4).entries.contains(&item_entry(lib, item(&card))));
    assert!(l05(4).entries.iter().all(|e| matches!(e, SheetEntry::Fact { .. })));
    assert!(l05(5).entries.iter().all(|e| matches!(e, SheetEntry::Table { .. })));
    let SheetEntry::Table { cite, .. } = &l05(5).entries[0] else { panic!() };
    assert!(cite.starts_with(crate::i18n::cite::slide(1).split(' ').next().unwrap()), "{cite}");
    // Lectures run in book order.
    let order: Vec<&str> = parts[5].groups.iter().map(|g| g.key.as_str()).collect();
    let mut sorted = order.clone();
    sorted.sort_by_key(|id| lib.index.lectures.iter().position(|e| e.id == *id));
    assert_eq!(order, sorted);
}

#[test]
fn parts_lectures_and_hidden_items_narrow_the_sheet() {
    let lib = Library::get();
    let (card, _, table) = picks("res.L05");
    let weak = BTreeSet::from([table.clone(), card.clone()]);
    let none = |_: &str| false;
    let mine = Mine { weak: &weak, notes: &[], highlights: &[], hidden: &none };
    let only = BTreeSet::from([Part::Weak, Part::Tables]);
    let parts = build(lib, "res", Some("res.L05"), &only, &mine);
    assert_eq!(parts.iter().map(|p| p.key.as_str()).collect::<Vec<_>>(), ["weak", "tables"]);
    assert!(parts.iter().all(|p| p.groups.iter().all(|g| g.key == "res.L05")));
    assert_eq!(parts[0].len(), 2);
    // An item he hid is never on it.
    let hide = |id: &str| id == table;
    let mine = Mine { weak: &weak, notes: &[], highlights: &[], hidden: &hide };
    let parts = build(lib, "res", Some("res.L05"), &only, &mine);
    assert_eq!(parts[0].len(), 1);
    assert!(
        !parts[1].groups[0].entries.contains(&item_entry(
            lib,
            lib.lectures["res.L05"].items.iter().find(|i| i.id == table).unwrap()
        ))
    );
    // Another course's sheet holds none of it.
    let parts =
        build(lib, "hb", None, &only, &Mine { weak: &weak, notes: &[], highlights: &[], hidden: &none });
    assert_eq!(parts[0].len(), 0);
}

#[test]
fn a_note_on_a_book_page_sits_under_the_lecture_of_that_page() {
    let lib = Library::get();
    let entry = lib.index.lectures.iter().find(|e| e.id == "hb.L03").unwrap();
    let note = Note {
        anchor: Anchor::page("hb", entry.pages[0]),
        text: "portal HTN".into(),
        page: Some(entry.pages[0]),
        created_ms: 1,
        edited_ms: 1,
    };
    assert_eq!(note_lecture(lib, &note).as_deref(), Some("hb.L03"));
    let slide = Note { anchor: Anchor::page("res.L02", 7), ..note };
    assert_eq!(note_lecture(lib, &slide).as_deref(), Some("res.L02"));
}

#[derive(Props, Clone, PartialEq)]
struct With {
    missed: String,
}

#[allow(non_snake_case)]
fn Host(p: With) -> Element {
    use_context_provider(|| Ui {
        screen: Signal::new(crate::Screen::Learn),
        prefs: Signal::new(DevicePrefs::default()),
        focus: Signal::new(false),
    });
    use_context_provider(|| {
        let review = crate::store::test_review();
        review.backend.borrow_mut().record(ReviewEvent {
            item_id: p.missed.clone(),
            grade: Grade::Again,
            origin: Origin::Study,
            at_ms: 1_793_610_000_000,
            took_ms: 5_000,
            confidence: None,
            reason: None,
        });
        review
    });
    use_hook(|| *COURSE.write() = Some("res".into()));
    rsx! { ExamNight {} }
}

#[test]
fn the_page_shows_the_sheet_its_choices_and_the_print_button() {
    crate::store::use_thread_store();
    let lesson = Library::get().lessons["res.L05"].lessons[0].id.clone();
    let h = highlight(0, "comparison group");
    crate::store::save_setting(&hl::key(&lesson, &h.id), &Saved::Live(h));
    let (card, ..) = picks("res.L05");
    let mut dom = VirtualDom::new_with_props(Host, With { missed: card });
    dom.rebuild_in_place();
    let html = dioxus::ssr::render(&dom);
    assert!(html.contains(&format!("id=\"{}\"", study_ui::SHEET_ID)), "{html}");
    assert!(html.contains(tx::PRINT) && html.contains(tx::ALL_LECTURES));
    for part in Part::ALL {
        assert!(html.contains(part.label()), "{}", part.key());
        // No notes yet, so that part alone stays off the sheet.
        let drawn = html.contains(&format!("data-part=\"{}\"", part.key()));
        assert_eq!(drawn, part != Part::Notes, "{}", part.key());
    }
    assert!(html.contains("data-tone=\"green\""), "his highlight is on the sheet");
    assert!(html.contains(tx::UNVERIFIED));
}

#[test]
fn the_picker_and_chips_are_full_touch_targets() {
    let css = CSS.text();
    let rule = |head: &str| {
        let at = css.find(head).unwrap_or_else(|| panic!("{head}"));
        css[at..at + css[at..].find('}').unwrap()].to_string()
    };
    assert!(rule(".xn-lecture select {\n").contains("min-block-size: var(--target"));
    assert!(rule(".xn-row > button.tap-chip {").contains("min-block-size: var(--target"));
    // background-color, never the shorthand that would wipe the drawn caret.
    assert!(!rule(".xn-lecture select {\n").contains("background:"));
}
