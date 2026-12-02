//! Anki decks from Batna content: one `.apkg` with a `Batna` deck, a level
//! per course and a subdeck per lecture (`Batna::Hepatology::01 Liver
//! Cirrhosis`). Shared by
//! `batna-tools anki` and the app's «export to Anki» button.
//!
//! An `.apkg` is a zip of an Anki SQLite collection (`collection.anki2`, the
//! schema-11 layout every Anki and AnkiDroid imports) and a `media` index.
//! Model, deck and note ids, field names and GUIDs match the interim
//! `/mnt/project-files/medstudy/anki/make_apkg.py` (genanki), so decks
//! imported from either one update in place and keep their review history.
//!
//! Note types: Batna Basic (Front, Back, Source, Update, Id, Notes) and Batna
//! Cloze (Text, Extra, Source, Update, Id, Notes). `Notes` holds Mohamed's own
//! note on the item (`batna_core::note`), shown last on the back; it was added
//! after make_apkg.py, so the first import of a deck with it asks Anki to
//! update the note type (adapted from Steps-app main: crates/anki/src/lib.rs). MCQ, enumerate, essay, order and calc
//! items become Basic notes; a case becomes one note per step and a table one
//! note per blank. Tags: `hb::L01`, `topic::<slug>`, `approved` or
//! `unverified`, `draft` for unmerged lectures, and the item's own tags.

use std::collections::{BTreeMap, BTreeSet};

use batna_core::content::{Body, Item, Lecture, OutlineEntry, Status};
#[cfg(test)]
use rusqlite::Connection;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use study_anki::{CollectionNote, encode_collection, write_apkg};
pub use study_anki::{guid_for, stable_id};

/// Same CSS as make_apkg.py; Anki's night mode adds `.nightMode`.
const CSS: &str = ".card{font-family:system-ui,sans-serif;font-size:18px;line-height:1.5;text-align:left;color:#1d2420;background:#fff}
.nightMode .card{color:#e6ebe7;background:#1b211e}
.src{margin-top:14px;font-size:13px;color:#6b766f}
.upd{margin-top:10px;padding:6px 8px;border-left:3px solid #c08a1e;font-size:14px}
.why{font-size:15px}.cloze{font-weight:bold;color:#2f6b4f}
.mine{margin-top:10px;padding:6px 8px;border-left:3px solid #2f6b4f;font-size:15px}";

const BACK_TAIL: &str = r#"<div class="src">{{Source}}</div>{{#Update}}<div class="upd">Update: {{Update}}</div>{{/Update}}{{#Notes}}<div class="mine">My note: {{Notes}}</div>{{/Notes}}"#;

const LETTERS: &[u8] = b"ABCDEFGH";

/// Reads a lesson picture's bytes by its file under `content/lessons/img/`.
pub type ReadPicture<'a> = dyn Fn(&str) -> Option<Vec<u8>> + 'a;

/// What decides which items go in, and how they are tagged.
#[derive(Default)]
pub struct Options<'a> {
    /// Item ids Mohamed approved: tagged `approved`, like items whose file
    /// status is `approved`.
    pub approved: Option<&'a BTreeSet<String>>,
    /// Item ids he marked ✗ wrong: left out.
    pub wrong: Option<&'a BTreeSet<String>>,
    /// Items he edited (✎), already applied: used instead of the book version.
    pub edits: Option<&'a BTreeMap<String, Item>>,
    /// Lectures not merged yet: tagged `draft`.
    pub drafts: Option<&'a BTreeSet<String>>,
    /// The MSc's courses: every course gets its own level,
    /// `Batna::Basics of Research::03 …`. Without it, lectures sit straight
    /// under `Batna` with their old names (`Batna::L01 …`).
    pub program: Option<&'a batna_core::program::Program>,
    /// His notes by item id: each goes in the `Notes` field of the item's notes.
    pub notes: Option<&'a BTreeMap<String, String>>,
    /// An item's picture file (`hem/L08-cml-film.webp`, under
    /// `content/lessons/img/`) as bytes (#1154). Without it, or when it gives
    /// nothing, the item's notes go without the picture.
    pub pictures: Option<&'a ReadPicture<'a>>,
}

fn has(set: Option<&BTreeSet<String>>, id: &str) -> bool {
    set.is_some_and(|s| s.contains(id))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Model {
    Basic,
    Cloze,
}

impl Model {
    pub fn id(self) -> i64 {
        match self {
            Model::Basic => stable_id("batna-basic-v1"),
            Model::Cloze => stable_id("batna-cloze-v1"),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Note {
    pub model: Model,
    pub deck: i64,
    /// Front/Back/Source/Update/Id/Notes, or Text/Extra/Source/Update/Id/Notes.
    pub fields: [String; 6],
    pub tags: Vec<String>,
    pub guid: String,
}

impl Note {
    /// Card ordinals: one for Basic, one per distinct `{{cN::…}}` for Cloze.
    fn card_ords(&self) -> Vec<u32> {
        match self.model {
            Model::Basic => vec![0],
            Model::Cloze => {
                let ords: BTreeSet<u32> = batna_core::content::cloze_blanks(&self.fields[0])
                    .unwrap_or_default()
                    .into_iter()
                    .filter(|(n, _)| *n > 0)
                    .map(|(n, _)| n - 1)
                    .collect();
                if ords.is_empty() { vec![0] } else { ords.into_iter().collect() }
            }
        }
    }
}

pub struct Deck {
    /// (deck id, full name, description)
    pub decks: Vec<(i64, String, String)>,
    pub notes: Vec<Note>,
    /// Notes per lecture, in order.
    pub per_lecture: Vec<(String, usize)>,
    /// Items left out: rejected or marked ✗.
    pub skipped: usize,
    /// Pictures the notes show, by their name in the collection's media.
    pub media: BTreeMap<String, Vec<u8>>,
}

impl Deck {
    pub fn card_count(&self) -> usize {
        self.notes.iter().map(|n| n.card_ords().len()).sum()
    }
}

/// `Batna::Hepatology::03 Portal hypertension`: course, then the lecture's
/// number in it and its real title (Mohamed, 2026-10-29), so decks nest the
/// way the app lists them. Anki keeps cards it already has in their old
/// deck on import (`Batna::L03 …` from before), so the import note says how
/// to move them. Without a program: `Batna::L03 Portal hypertension`.
pub fn deck_name(lec: &Lecture, program: Option<&batna_core::program::Program>) -> String {
    if lec.lecture == batna_core::own::LECTURE {
        return format!("Batna::{}", batna_core::own::TITLE);
    }
    let num = lec.lecture.split_once('.').map(|(_, n)| n).unwrap_or(&lec.lecture);
    match course_deck(lec, program) {
        Some(course) => format!("{course}::{:0>2} {}", num.trim_start_matches('L'), lec.title),
        None => format!("Batna::{num} {}", lec.title),
    }
}

/// `Batna::Hepatology`: the lecture's course level.
fn course_deck(lec: &Lecture, program: Option<&batna_core::program::Program>) -> Option<String> {
    let course = program?.course_for(&lec.lecture)?;
    Some(format!("Batna::{}", course.title))
}

pub fn build(lectures: &[Lecture], opts: &Options<'_>) -> Deck {
    let mut deck = Deck {
        decks: vec![(stable_id("batna-deck-root"), "Batna".into(), ROOT_DESC.into())],
        notes: Vec::new(),
        per_lecture: Vec::new(),
        skipped: 0,
        media: BTreeMap::new(),
    };
    for lec in lectures {
        let did = stable_id(&format!("batna-deck-{}", lec.lecture));
        let desc = if lec.lecture == batna_core::own::LECTURE {
            "Cards Mohamed wrote himself in Batna.".to_string()
        } else {
            let what =
                if opts.program.is_some_and(|p| p.slides(&lec.lecture)) { "Slides" } else { "Book pp." };
            format!(
                "{} · {what} {}–{}{}",
                esc(&lec.title),
                lec.book.pages[0],
                lec.book.pages[1],
                lec.author.as_deref().map(|a| format!(" · {}", esc(a))).unwrap_or_default()
            )
        };
        if let Some(name) = course_deck(lec, opts.program)
            && !deck.decks.iter().any(|(_, n, _)| *n == name)
        {
            let id =
                stable_id(&format!("batna-deck-course-{}", batna_core::program::course_of(&lec.lecture)));
            deck.decks.push((id, name, String::new()));
        }
        deck.decks.push((did, deck_name(lec, opts.program), desc));
        let before = deck.notes.len();
        let draft = has(opts.drafts, &lec.lecture);
        for item in &lec.items {
            if item.status == Status::Rejected || has(opts.wrong, &item.id) {
                deck.skipped += 1;
                continue;
            }
            // An edit is his own text, not yet checked against the book.
            let (item, approved) = match opts.edits.and_then(|e| e.get(&item.id)) {
                Some(edited) => (edited, false),
                // Approved in the content file, or by his ✓ / approved.txt (#254).
                None => (item, item.status == Status::Approved || has(opts.approved, &item.id)),
            };
            let mut notes = notes_for(item, lec, did, approved);
            // A picture item (#1154): the picture heads every note's front.
            if let Some(p) = &item.image
                && let Some(bytes) = opts.pictures.and_then(|f| f(&p.file))
            {
                let name = media_name(&p.file);
                let img = format!(r#"<img src="{}"><br>"#, esc(&name));
                notes.iter_mut().for_each(|n| n.fields[0].insert_str(0, &img));
                deck.media.insert(name, bytes);
            }
            if let Some(mine) = opts.notes.and_then(|n| n.get(&item.id)) {
                notes.iter_mut().for_each(|n| n.fields[5] = esc(mine));
            }
            if draft {
                notes.iter_mut().for_each(|n| n.tags.push("draft".into()));
            }
            deck.notes.extend(notes);
        }
        deck.per_lecture.push((lec.lecture.clone(), deck.notes.len() - before));
    }
    deck
}

const ROOT_DESC: &str = "Batna: Alexandria Internal Medicine Postgraduate Lectures, Chapter 1 (Hepato-Biliary). \
Re-import a newer batna.apkg to update the cards; your reviews are kept. Cards tagged <b>unverified</b> \
are not checked yet: trust the book page on the back.";

/// The notes for one item, ported from make_apkg.py's `notes_for`.
pub fn notes_for(item: &Item, lec: &Lecture, deck: i64, approved: bool) -> Vec<Note> {
    let own = batna_core::own::is_own(&item.id);
    let src = match (own, item.src.page) {
        (true, 0) => esc(&lec.title),
        _ => format!("{} · Book p. {}", esc(&lec.title), item.src.page),
    };
    let upd =
        item.update.as_ref().map(|u| format!("{} ({})", esc(&u.text), esc(&u.reference))).unwrap_or_default();
    let (chapter, num) = lec.lecture.split_once('.').unwrap_or((&lec.lecture, ""));
    let mut tags = vec![
        format!("{chapter}::{num}"),
        format!("topic::{}", item.topic.as_deref().unwrap_or("misc")),
        if approved { "approved" } else { "unverified" }.to_string(),
    ];
    if own {
        // His own cards carry `own` (from the item) and the lecture they belong with.
        tags.truncate(1);
    }
    tags.extend(item.tags.iter().cloned());
    let tags: Vec<String> = tags.iter().map(|t| t.split_whitespace().collect::<Vec<_>>().join("-")).collect();
    let id = item.id.as_str();

    let basic = |front: String, back: String, suffix: &str| Note {
        model: Model::Basic,
        deck,
        fields: [front, back, src.clone(), upd.clone(), format!("{id}{suffix}"), String::new()],
        tags: tags.clone(),
        guid: guid_for(&format!("{id}{suffix}")),
    };
    let letter = |i: usize| LETTERS.get(i).map(|&b| b as char).unwrap_or('?');
    // `order[shown] = original index`; see `option_order`.
    let options = |opts: &[String], order: &[usize]| {
        order
            .iter()
            .enumerate()
            .map(|(shown, &i)| format!("{}. {}", letter(shown), esc(&opts[i])))
            .collect::<Vec<_>>()
            .join("<br>")
    };
    let shown_letter = |order: &[usize], i: usize| letter(order.iter().position(|&o| o == i).unwrap_or(i));

    match &item.body {
        Body::Card { front, back } => vec![basic(esc(front), esc(back), "")],
        Body::Cloze { text, extra } => vec![Note {
            model: Model::Cloze,
            deck,
            fields: [
                esc(text),
                esc(extra.as_deref().unwrap_or("")),
                src.clone(),
                upd.clone(),
                id.to_string(),
                String::new(),
            ],
            tags: tags.clone(),
            guid: guid_for(id),
        }],
        Body::Mcq { stem, options: opts, answer, why, explanation, objective } => {
            let order = option_order(id, opts);
            let why = why_lines(&order, why);
            vec![basic(
                format!("{}<br><br>{}", esc(stem), options(opts, &order)),
                format!(
                    "<b>{}</b><br>{}{why}{}",
                    shown_letter(&order, *answer),
                    explanation_html(explanation),
                    objective_html(objective.as_deref())
                ),
                "",
            )]
        }
        Body::Enumerate { prompt, points, pass, hook } => vec![basic(
            format!("{}<br><i>({} points; pass at {pass})</i>", esc(prompt), points.len()),
            match hook {
                Some(h) => format!(r#"{}<div dir="rtl">😄 {}</div>"#, list(points), esc(h)),
                None => list(points),
            },
            "",
        )],
        Body::Essay { prompt, outline } => {
            let mut body = String::from("<ol>");
            for entry in outline {
                match entry {
                    OutlineEntry::Heading(h) => body.push_str(&format!("<li>{}</li>", esc(h))),
                    OutlineEntry::Section(map) => {
                        for (head, points) in map {
                            body.push_str(&format!("<li><b>{}</b>{}</li>", esc(head), list(points)));
                        }
                    }
                }
            }
            body.push_str("</ol>");
            vec![basic(format!("Essay outline: {}", esc(prompt)), body, "")]
        }
        Body::Case { stem, steps } => {
            let mut shown = esc(stem);
            let mut out = Vec::new();
            for (n, step) in steps.iter().enumerate() {
                let n = n + 1;
                if let Some(reveal) = step.reveal.as_deref().filter(|r| !r.is_empty()) {
                    shown.push_str(&format!("<br><br>{}", esc(reveal)));
                }
                let order = option_order(&format!("{id}#s{n}"), &step.options);
                let answer = match step.answer {
                    Some(a) if !step.options.is_empty() => format!("<b>{}</b> ", shown_letter(&order, a)),
                    _ => String::new(),
                };
                out.push(basic(
                    format!(
                        "{shown}<br><br><b>Step {n}:</b> {}<br>{}",
                        esc(&step.question),
                        options(&step.options, &order)
                    ),
                    format!("{answer}{}{}", esc(&step.why), why_lines(&order, &step.why_options)),
                    &format!("#s{n}"),
                ));
            }
            out
        }
        Body::Table { title, columns, rows, blanks } => blanks
            .iter()
            .filter_map(|&[r, c]| {
                let row = rows.get(r)?;
                Some(basic(
                    format!(
                        "{}: <b>{}</b> → <b>{}</b>?",
                        esc(title),
                        esc(row.first()?),
                        esc(columns.get(c)?)
                    ),
                    esc(row.get(c)?),
                    &format!("#r{r}c{c}"),
                ))
            })
            .collect(),
        Body::Order { prompt, steps } => {
            vec![basic(format!("Put in order: {}", esc(prompt)), list(steps), "")]
        }
        Body::Calc { stem, question, expect, interpret, .. } => vec![basic(
            format!(
                "{}<br><br>{}",
                esc(stem),
                esc(question.as_deref().unwrap_or("Calculate and interpret."))
            ),
            format!("{}<br>{}", esc(expect), esc(interpret)),
            "",
        )],
    }
}

/// A picture's name in the collection's media: Anki keeps media in one flat
/// folder, so `hem/L08-cml-film.webp` becomes `batna-hem-L08-cml-film.webp`.
pub fn media_name(file: &str) -> String {
    format!("batna-{}", file.replace(['/', '\\'], "-"))
}

/// Python's `html.escape`, then newlines as `<br>` (make_apkg.py's `esc`).
pub fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#x27;"),
            '\n' => out.push_str("<br>"),
            c => out.push(c),
        }
    }
    out
}

/// One `why` line per option, in the order the note shows them (UWorld
/// style: why each option is right or wrong). Empty when there are none.
fn why_lines(order: &[usize], why: &[String]) -> String {
    order
        .iter()
        .enumerate()
        .filter_map(|(shown, &i)| Some((shown, why.get(i)?)))
        .map(|(shown, w)| {
            format!(
                r#"<div class="why"><b>{}</b>: {}</div>"#,
                LETTERS.get(shown).map(|&b| b as char).unwrap_or('?'),
                esc(w)
            )
        })
        .collect()
}

/// An MCQ's teaching explanation before its why lines: paragraphs with
/// `**bold**` runs and small tables; empty when it has none.
fn explanation_html(blocks: &[batna_core::content::Explain]) -> String {
    use batna_core::content::Explain;
    let rich = |t: &str| {
        let mut out = String::new();
        for (i, part) in esc(t).split("**").enumerate() {
            if i % 2 == 1 {
                out.push_str(&format!("<b>{part}</b>"));
            } else {
                out.push_str(part);
            }
        }
        out
    };
    let mut html = String::new();
    for block in blocks {
        match block {
            Explain::Para(p) => html.push_str(&format!("<p>{}</p>", rich(p))),
            Explain::Table(batna_core::content::TableBlock { table }) => {
                html.push_str(r#"<table class="explain">"#);
                html.push_str("<tr>");
                for c in &table.columns {
                    html.push_str(&format!("<th>{}</th>", rich(c)));
                }
                html.push_str("</tr>");
                for row in &table.rows {
                    html.push_str("<tr>");
                    for c in row {
                        html.push_str(&format!("<td>{}</td>", rich(c)));
                    }
                    html.push_str("</tr>");
                }
                html.push_str("</table>");
            }
        }
    }
    if html.is_empty() { html } else { format!(r#"<div class="explanation">{html}</div>"#) }
}

/// An MCQ's educational objective after its why lines; empty when it has none.
fn objective_html(objective: Option<&str>) -> String {
    match objective.map(str::trim).filter(|o| !o.is_empty()) {
        Some(o) => format!(r#"<div class="objective"><b>Educational objective:</b> {}</div>"#, esc(o)),
        None => String::new(),
    }
}

fn list(items: &[String]) -> String {
    let lis: String = items.iter().map(|i| format!("<li>{}</li>", esc(i))).collect();
    format!("<ol>{lis}</ol>")
}

/// The order a note shows its options in (`order[shown] = original index`):
/// the bank's rule (`batna_core::exam::option_order`), seeded by the note id,
/// so the book's key isn't always A and a re-import keeps the same order.
pub fn option_order(note_id: &str, options: &[String]) -> Vec<usize> {
    let digest = Sha256::digest(note_id.as_bytes());
    let seed = u64::from_be_bytes(digest[..8].try_into().unwrap());
    batna_core::exam::option_order(options, &mut batna_core::exam::Rng::new(seed))
}

fn model_json(model: Model, deck: i64, now_s: i64) -> Value {
    let (name, fields, qfmt, afmt, kind) = match model {
        Model::Basic => (
            "Batna Basic",
            ["Front", "Back", "Source", "Update", "Id", "Notes"],
            "{{Front}}".to_string(),
            format!(r#"{{{{FrontSide}}}}<hr id="answer">{{{{Back}}}}{BACK_TAIL}"#),
            0,
        ),
        Model::Cloze => (
            "Batna Cloze",
            ["Text", "Extra", "Source", "Update", "Id", "Notes"],
            "{{cloze:Text}}".to_string(),
            format!("{{{{cloze:Text}}}}<br>{{{{Extra}}}}{BACK_TAIL}"),
            1,
        ),
    };
    let flds: Vec<Value> = fields
        .iter()
        .enumerate()
        .map(|(i, f)| {
            json!({"name": f, "ord": i, "font": "Liberation Sans", "media": [], "rtl": false, "size": 20, "sticky": false})
        })
        .collect();
    json!({
        "css": CSS,
        "did": deck,
        "flds": flds,
        "id": model.id().to_string(),
        "latexPost": "\\end{document}",
        "latexPre": "\\documentclass[12pt]{article}\n\\special{papersize=3in,5in}\n\\usepackage[utf8]{inputenc}\n\\usepackage{amssymb,amsmath}\n\\pagestyle{empty}\n\\setlength{\\parindent}{0in}\n\\begin{document}\n",
        "latexsvg": false,
        "mod": now_s,
        "name": name,
        "req": [[0, "all", [0]]],
        "sortf": 0,
        "tags": [],
        "tmpls": [{
            "name": if model == Model::Basic { "Card 1" } else { "Cloze" },
            "ord": 0, "qfmt": qfmt, "afmt": afmt,
            "bafmt": "", "bqfmt": "", "bfont": "", "bsize": 0, "did": null
        }],
        "type": kind,
        "usn": -1,
        "vers": []
    })
}

/// The deck as `.apkg` bytes with Batna models and ordered notes.
pub fn to_apkg(deck: &Deck, now_ms: i64) -> Result<Vec<u8>, String> {
    let first_deck = deck.decks.last().map(|d| d.0).unwrap_or(1);
    let models = [Model::Basic, Model::Cloze]
        .into_iter()
        .map(|model| (model.id().to_string(), model_json(model, first_deck, now_ms / 1000)))
        .collect();
    let notes = deck.notes.iter().map(|note| CollectionNote {
        guid: &note.guid,
        model_id: note.model.id(),
        deck_id: note.deck,
        fields: &note.fields,
        tags: &note.tags,
        card_ordinals: note.card_ords(),
    });
    let collection = encode_collection(&models, &deck.decks, notes, now_ms)?;

    write_apkg(&collection, deck.media.iter().map(|(name, bytes)| (name.as_str(), bytes.as_slice())))
}

#[cfg(test)]
mod tests {
    use std::io::Read as _;

    use super::*;

    fn fixture() -> Lecture {
        serde_yaml_ng::from_str(include_str!("../../../fixtures/content/sample.yaml")).unwrap()
    }

    #[test]
    fn ids_match_the_python_exporter() {
        // Values from genanki.guid_for and make_apkg.py's mid().
        assert_eq!(guid_for("hb.L01.001"), "kO@wJGlHO&");
        assert_eq!(guid_for("hb.L01.006#s2"), "HxUBC_F~bH");
        assert_eq!(Model::Basic.id(), 89_591_256);
        assert_eq!(Model::Cloze.id(), 4_060_380_611);
        assert_eq!(stable_id("batna-deck-hb.L01"), 755_872_679);
        assert_eq!(deck_name(&fixture(), None), "Batna::L01 Liver Cirrhosis");
        let program: batna_core::program::Program =
            serde_yaml_ng::from_str(include_str!("../../../content/program.yaml")).unwrap();
        assert_eq!(deck_name(&fixture(), Some(&program)), "Batna::Hepatology::01 Liver Cirrhosis");
        let mut res = fixture();
        res.lecture = "res.L03".into();
        res.title = "Research question".into();
        assert_eq!(deck_name(&res, Some(&program)), "Batna::Basics of Research::03 Research question");
        let opts = Options { program: Some(&program), ..Default::default() };
        let deck = build(&[fixture(), res.clone(), res], &opts);
        let names: Vec<_> = deck.decks.iter().map(|(_, n, _)| n.as_str()).collect();
        assert_eq!(names.iter().filter(|n| **n == "Batna::Basics of Research").count(), 1, "{names:?}");
        assert_eq!(names.iter().filter(|n| **n == "Batna::Hepatology").count(), 1, "{names:?}");
        assert_eq!(esc("a<b & \"c\"\nd'"), "a&lt;b &amp; &quot;c&quot;<br>d&#x27;");
    }

    #[test]
    fn options_shuffle_per_note_and_keep_the_book_order_when_they_must() {
        let s = |xs: &[&str]| xs.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        let four = s(&["Propranolol", "Carvedilol", "Band ligation", "TIPS"]);
        // Same id, same order: a re-import doesn't move the options.
        assert_eq!(option_order("hb.L04.001", &four), option_order("hb.L04.001", &four));
        // Across notes the key lands on every letter, not always A.
        let keys: BTreeSet<usize> = (1..=40)
            .map(|n| option_order(&format!("hb.L04.{n:03}"), &four).iter().position(|&i| i == 0).unwrap())
            .collect();
        assert_eq!(keys.len(), 4, "{keys:?}");
        // "All of the above" and number ladders keep their sense.
        assert_eq!(option_order("hb.L01.001", &s(&["a", "b", "c", "All of the above"])), [0, 1, 2, 3]);
        assert_eq!(option_order("hb.L01.001", &s(&["HPS", "PoPH", "Both", "Neither"])), [0, 1, 2, 3]);
        assert_eq!(option_order("hb.L01.001", &s(&["Above 30", "Above 10", "Above 20"])), [1, 2, 0]);
    }

    #[test]
    fn the_back_carries_the_objective_and_a_case_step_s_why_per_option() {
        let mut lec = fixture();
        let mut mcq_id = String::new();
        let mut case_id = String::new();
        for item in &mut lec.items {
            match &mut item.body {
                Body::Mcq { explanation, objective, .. } if mcq_id.is_empty() => {
                    *objective = Some("Child-Pugh C <10> means high risk.".into());
                    *explanation = vec![
                        batna_core::content::Explain::Para("Score **all five** parts (p12).".into()),
                        batna_core::content::Explain::Table(batna_core::content::TableBlock {
                            table: batna_core::content::ExplainTable {
                                columns: vec!["Class".into(), "Points".into()],
                                rows: vec![vec!["C".into(), "10–15".into()]],
                            },
                        }),
                    ];
                    mcq_id = item.id.clone();
                }
                Body::Case { steps, .. } if case_id.is_empty() => {
                    let s = steps.iter_mut().find(|s| !s.options.is_empty()).unwrap();
                    s.why_options = s.options.iter().map(|o| format!("Because of {o}.")).collect();
                    case_id = item.id.clone();
                }
                _ => {}
            }
        }
        let deck = build(std::slice::from_ref(&lec), &Options::default());
        let back = |id: &str| deck.notes.iter().find(|n| n.fields[4] == id).unwrap().fields[1].clone();
        let mcq = back(&mcq_id);
        assert!(
            mcq.contains(r#"<div class="explanation"><p>Score <b>all five</b> parts (p12).</p><table class="explain"><tr><th>Class</th><th>Points</th></tr><tr><td>C</td><td>10–15</td></tr></table></div>"#),
            "{mcq}"
        );
        assert!(mcq.find("explanation") < mcq.find(r#"class="why""#).or(mcq.find("objective")), "{mcq}");
        assert!(mcq.ends_with(r#"<div class="objective"><b>Educational objective:</b> Child-Pugh C &lt;10&gt; means high risk.</div>"#), "{mcq}");
        let step = deck
            .notes
            .iter()
            .filter(|n| n.fields[4].starts_with(&format!("{case_id}#s")))
            .map(|n| n.fields[1].clone())
            .find(|b| b.contains("Because of"))
            .expect("a step with why lines");
        assert!(step.contains(r#"<div class="why"><b>A</b>: Because of"#), "{step}");
        // Without them the back stays as it was.
        let plain = build(std::slice::from_ref(&fixture()), &Options::default());
        assert!(plain.notes.iter().all(|n| !n.fields[1].contains("objective")
            && !n.fields[1].contains("explanation")
            && !n.fields[1].contains("Because of")));
    }

    #[test]
    fn approved_status_in_the_file_tags_approved() {
        let mut lec = fixture();
        lec.items[1].status = Status::Approved;
        let deck = build(std::slice::from_ref(&lec), &Options::default());
        let id = lec.items[1].id.clone();
        let note = deck.notes.iter().find(|n| n.fields[4] == id).unwrap();
        assert!(note.tags.contains(&"approved".to_string()), "{:?}", note.tags);
        assert!(deck.notes[0].tags.contains(&"unverified".to_string()));
    }

    #[test]
    fn his_note_rides_on_every_note_of_its_item() {
        let lec = fixture();
        let mine = BTreeMap::from([
            ("hb.L01.006".to_string(), "Orthodeoxia <HPS>".to_string()),
            ("hb.L01.001".to_string(), "Child-Pugh".to_string()),
        ]);
        let deck = build(std::slice::from_ref(&lec), &Options { notes: Some(&mine), ..Options::default() });
        let field = |id: &str| deck.notes.iter().find(|n| n.fields[4] == id).map(|n| n.fields[5].clone());
        assert_eq!(field("hb.L01.001").as_deref(), Some("Child-Pugh"));
        // A case's every step carries it, escaped like any field.
        assert_eq!(field("hb.L01.006#s1").as_deref(), Some("Orthodeoxia &lt;HPS&gt;"));
        assert_eq!(field("hb.L01.006#s2").as_deref(), Some("Orthodeoxia &lt;HPS&gt;"));
        let others = deck
            .notes
            .iter()
            .filter(|n| n.fields[4] != "hb.L01.001" && !n.fields[4].starts_with("hb.L01.006"));
        assert!(others.clone().count() > 0 && others.into_iter().all(|n| n.fields[5].is_empty()));
        // The back shows it only when there is one.
        assert!(BACK_TAIL.contains("{{#Notes}}") && BACK_TAIL.contains("{{Notes}}"));
        // Without notes the field is empty everywhere.
        let plain = build(std::slice::from_ref(&lec), &Options::default());
        assert!(plain.notes.iter().all(|n| n.fields[5].is_empty()));
    }

    #[test]
    fn every_kind_becomes_notes() {
        let lec = fixture();
        let approved = BTreeSet::from(["hb.L01.001".to_string()]);
        let opts = Options { approved: Some(&approved), ..Options::default() };
        let deck = build(std::slice::from_ref(&lec), &opts);
        // 7 one-note items + 2 case steps + 3 table blanks.
        assert_eq!(deck.notes.len(), 12);
        assert_eq!(deck.card_count(), 14, "the cloze has three blanks");
        assert_eq!(deck.notes[0].tags, ["hb::L01", "topic::definition", "approved"]);
        assert_eq!(
            deck.notes[1].tags,
            ["hb::L01", "topic::child-pugh", "unverified", "numbers", "high-yield"]
        );
        // Options are shuffled per note id (#87); the answer and the why lines follow.
        let mcq = &deck.notes[2];
        assert!(
            mcq.fields[0]
                .ends_with("A. Class A<br>B. Cannot be scored without the INR<br>C. Class C<br>D. Class B")
        );
        assert!(mcq.fields[1].starts_with(
            "<b>D</b><br><div class=\"why\"><b>A</b>: Class A needs 5-6 points; he has 8.</div><div class=\"why\"><b>B</b>: The book&#x27;s table"
        ));
        let step2 = deck.notes.iter().find(|n| n.fields[4] == "hb.L01.006#s2").unwrap();
        assert!(step2.fields[0].contains("PaO2 falls by 6 mmHg on standing.<br><br><b>Step 2:</b>"));
        assert!(
            step2.fields[0].ends_with(
                "A. Liver transplantation<br>B. Long-term oxygen alone<br>C. TIPS<br>D. Carvedilol"
            )
        );
        assert_eq!(step2.fields[1], "<b>A</b> LT improves oxygenation at 1 year. TIPS can worsen shunting.");
        let blank = deck.notes.iter().find(|n| n.fields[4] == "hb.L01.007#r2c1").unwrap();
        assert_eq!(blank.fields[0], "Child-Pugh points: <b>Bilirubin (mg/dL)</b> → <b>1 point</b>?");
        assert_eq!(blank.fields[1], "&lt;2");
        let calc = deck.notes.last().unwrap();
        assert_eq!(calc.fields[2], "Liver Cirrhosis · Book p. 14");
        assert!(calc.fields[3].starts_with("US organ allocation moved to MELD 3.0"));
        assert_eq!(
            deck.decks.iter().map(|d| d.1.as_str()).collect::<Vec<_>>(),
            ["Batna", "Batna::L01 Liver Cirrhosis"]
        );
    }

    #[test]
    fn wrong_items_drop_out_and_edits_replace_the_book_text() {
        let lec = fixture();
        let wrong = BTreeSet::from(["hb.L01.003".to_string()]);
        let approved = BTreeSet::from(["hb.L01.001".to_string(), "hb.L01.008".to_string()]);
        let mut edited = lec.items[0].clone();
        if let Body::Card { back, .. } = &mut edited.body {
            *back = "Fibrosis plus nodules.".into();
        }
        let edits = BTreeMap::from([("hb.L01.001".to_string(), edited)]);
        let drafts = BTreeSet::from(["hb.L01".to_string()]);
        let opts = Options {
            approved: Some(&approved),
            wrong: Some(&wrong),
            edits: Some(&edits),
            drafts: Some(&drafts),
            program: None,
            notes: None,
            pictures: None,
        };
        let deck = build(&[lec], &opts);
        assert_eq!(deck.skipped, 1);
        assert_eq!(deck.notes.len(), 11);
        assert_eq!(deck.notes[0].fields[1], "Fibrosis plus nodules.");
        assert!(deck.notes[0].tags.contains(&"unverified".to_string()));
        let order = deck.notes.iter().find(|n| n.fields[4] == "hb.L01.008").unwrap();
        assert_eq!(order.tags, ["hb::L01", "topic::management", "approved", "draft"]);
    }

    #[test]
    fn a_picture_item_carries_its_picture_into_the_media() {
        let mut lec = fixture();
        lec.items[0].image = Some(batna_core::lesson::Picture {
            file: "hem/L08-film.webp".into(),
            book: true,
            ..Default::default()
        });
        let read = |f: &str| (f == "hem/L08-film.webp").then(|| b"RIFF-webp".to_vec());
        let deck = build(&[lec.clone()], &Options { pictures: Some(&read), ..Options::default() });
        assert!(deck.notes[0].fields[0].starts_with(r#"<img src="batna-hem-L08-film.webp"><br>"#));
        assert!(!deck.notes[1].fields[0].contains("<img"));
        let bytes = to_apkg(&deck, 1_800_000_000_000).unwrap();
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
        let mut media = String::new();
        zip.by_name("media").unwrap().read_to_string(&mut media).unwrap();
        assert_eq!(media, r#"{"0":"batna-hem-L08-film.webp"}"#);
        let mut file = Vec::new();
        zip.by_name("0").unwrap().read_to_end(&mut file).unwrap();
        assert_eq!(file, b"RIFF-webp");
        // No reader, or a missing file: the note goes without the picture.
        let deck = build(&[lec], &Options::default());
        assert!(!deck.notes[0].fields[0].contains("<img") && deck.media.is_empty());
    }

    #[test]
    fn the_apkg_is_an_anki_collection() {
        let dir = tempfile::tempdir().unwrap();
        let deck = build(&[fixture()], &Options::default());
        let bytes = to_apkg(&deck, 1_800_000_000_000).unwrap();

        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
        let mut media = String::new();
        zip.by_name("media").unwrap().read_to_string(&mut media).unwrap();
        assert_eq!(media, "{}");
        let mut collection = Vec::new();
        zip.by_name("collection.anki2").unwrap().read_to_end(&mut collection).unwrap();
        let db_path = dir.path().join("collection.anki2");
        std::fs::write(&db_path, &collection).unwrap();

        // Read it back the way the brief asks: with Python's sqlite3.
        let script = r#"
import json, sqlite3, sys
db = sqlite3.connect(sys.argv[1])
assert db.execute("pragma integrity_check").fetchone()[0] == "ok"
notes = db.execute("select count(*) from notes").fetchone()[0]
cards = db.execute("select count(*) from cards").fetchone()[0]
orphans = db.execute("select count(*) from cards where nid not in (select id from notes)").fetchone()[0]
models, decks = map(json.loads, db.execute("select models, decks from col").fetchone())
fields = db.execute("select flds from notes where guid = 'kO@wJGlHO&'").fetchone()[0].split("\x1f")
names = sorted(d["name"] for d in decks.values())
print(notes, cards, orphans, sorted(m["name"] for m in models.values()), names, fields[4])
"#;
        let out =
            match std::process::Command::new("python3").args(["-I", "-c", script]).arg(&db_path).output() {
                Ok(out) => out,
                Err(e) => {
                    eprintln!("python3 not found ({e}); checking with rusqlite only");
                    let db = Connection::open(&db_path).unwrap();
                    let n: i64 = db.query_row("select count(*) from notes", [], |r| r.get(0)).unwrap();
                    assert_eq!(n, 12);
                    return;
                }
            };
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        assert_eq!(
            String::from_utf8_lossy(&out.stdout).trim(),
            "12 14 0 ['Batna Basic', 'Batna Cloze'] ['Batna', 'Batna::L01 Liver Cirrhosis', 'Default'] hb.L01.001"
        );
    }
}
