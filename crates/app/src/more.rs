//! Phones: the bottom bar keeps four screens (Today, Lessons, Review,
//! Questions) and a "More" tab. More opens a bounded sheet above the bar,
//! grouped as in the 2026-10 redesign: practice (Cases, Oral, Calculators)
//! and your references and tools (the course map, go to a page,
//! References, abbreviations, your notes, the exam-night sheet, a new card, Progress, Settings). From 600dp the rail and sidebar show every screen and the
//! tools ([`ToolButtons`]), so the tab and the sheet hide (shape.css).

use dioxus::prelude::*;

use crate::{Screen, Ui, i18n, icons, settings};

/// Screens that sit under More on phones, in the order they appear there.
pub const SCREENS: [Screen; 3] = [Screen::Cases, Screen::Oral, Screen::Stats];

/// Something that opens over the current screen rather than being a tab:
/// label, icon, opener.
#[derive(Clone, Copy)]
pub struct Tool {
    pub label: &'static str,
    pub icon: fn() -> Element,
    pub open: fn(Ui),
    /// True while the tool is the page on show (the sidebar marks it).
    pub shown: fn(Ui) -> bool,
}

fn never(_: Ui) -> bool {
    false
}

/// Whether the page `id` is on top of the current screen.
fn page_shown(ui: Ui, id: &str) -> bool {
    crate::lecture::shown(*ui.screen.read()).as_deref() == Some(id)
}

pub const CALCULATORS: Tool = Tool {
    label: i18n::calc::TITLE,
    icon: icons::calculator,
    open: crate::case::open_calculators,
    shown: crate::case::calculators_shown,
};
pub const REFERENCES: Tool = Tool {
    label: i18n::refs::TITLE,
    icon: icons::references,
    open: crate::lecture::open_references,
    shown: |ui| page_shown(ui, crate::lecture::REFERENCES),
};
pub const COURSES: Tool = Tool {
    label: i18n::courses::TITLE,
    icon: icons::courses,
    open: crate::courses::open_map,
    shown: |ui| page_shown(ui, crate::courses::MAP),
};
pub const ABBREVIATIONS: Tool = Tool {
    label: i18n::abbr::DICT_TITLE,
    icon: icons::abbreviations,
    open: |ui| crate::abbrdict::open(ui, None),
    shown: |ui| page_shown(ui, crate::abbrdict::PAGE),
};
// A sheet over the screen, not a page.
pub const GO_PAGE: Tool =
    Tool { label: i18n::gopage::TOOL, icon: icons::go_page, open: crate::gopage::open, shown: never };
pub const NOTES: Tool = Tool {
    label: i18n::notes::LIST_TITLE,
    icon: icons::notes,
    open: crate::notes::open_list,
    shown: crate::notes::list_shown,
};
pub const EXAM_NIGHT: Tool = Tool {
    label: i18n::examnight::TITLE,
    icon: icons::exam_night,
    open: crate::examnight::open_tool,
    shown: crate::examnight::shown,
};
pub const ADD_CARD: Tool = Tool {
    label: i18n::refs::ADD_CARD,
    icon: icons::add_card,
    open: |_| crate::own::open_new(),
    shown: never,
};

/// The tools the rail and sidebar list under the screens from 600dp (More
/// holds them on phones).
pub const TOOLS: [Tool; 8] =
    [COURSES, GO_PAGE, REFERENCES, ABBREVIATIONS, NOTES, EXAM_NIGHT, ADD_CARD, CALCULATORS];

/// The tool on show now, if any: it takes the nav mark from the screen
/// under it, so only one item is ever the current page.
pub fn open_tool(ui: Ui) -> Option<&'static str> {
    TOOLS.iter().find(|t| (t.shown)(ui)).map(|t| t.label)
}

/// The nav name of a tool's page (`lecture::shown` ids), for the return
/// bar: the page id itself ("notes") means nothing to him.
pub fn page_label(id: &str) -> Option<&'static str> {
    [
        (crate::courses::MAP, COURSES.label),
        (crate::lecture::REFERENCES, REFERENCES.label),
        (crate::abbrdict::PAGE, ABBREVIATIONS.label),
        (crate::notes::PAGE, NOTES.label),
        (crate::examnight::PAGE, EXAM_NIGHT.label),
    ]
    .into_iter()
    .find_map(|(page, label)| (page == id).then_some(label))
}

/// One row in More.
#[derive(Clone, Copy)]
pub enum Row {
    /// A screen of the bar (its label and icon).
    Screen(Screen),
    /// A tool that opens over the current screen.
    Tool(Tool),
    /// The Settings sheet.
    Settings,
}

impl Row {
    fn label(self) -> &'static str {
        match self {
            Row::Screen(screen) => screen.label(),
            Row::Tool(t) => t.label,
            Row::Settings => Screen::Settings.label(),
        }
    }

    fn is(self, screen: Screen) -> bool {
        matches!(self, Row::Screen(s) if s == screen)
    }

    /// Whether this row is the page on show (one row at most).
    fn current(self, ui: Ui, screen: Screen) -> bool {
        match self {
            Row::Screen(_) => self.is(screen) && open_tool(ui).is_none(),
            Row::Tool(t) => (t.shown)(ui),
            Row::Settings => false,
        }
    }
}

/// More's groups: a heading and its rows, in order.
const GROUPS: [(&str, &[Row]); 2] = [
    (
        i18n::nav::MORE_PRACTICE,
        &[Row::Screen(Screen::Cases), Row::Screen(Screen::Oral), Row::Tool(CALCULATORS)],
    ),
    (
        i18n::nav::MORE_TOOLS,
        &[
            Row::Tool(COURSES),
            Row::Tool(GO_PAGE),
            Row::Tool(REFERENCES),
            Row::Tool(ABBREVIATIONS),
            Row::Tool(NOTES),
            Row::Tool(EXAM_NIGHT),
            Row::Tool(ADD_CARD),
            Row::Screen(Screen::Stats),
            Row::Settings,
        ],
    ),
];

pub fn holds(screen: Screen) -> bool {
    SCREENS.contains(&screen)
}

/// The bar class for a screen: More's screens hide from the phone bar.
pub fn nav_class(screen: Screen) -> &'static str {
    if holds(screen) { "nav-item nav-extra" } else { "nav-item" }
}

/// The More tab and its sheet.
#[component]
pub fn More() -> Element {
    let ui = use_context::<Ui>();
    let settings = use_context::<settings::SettingsNav>();
    let mut open = use_signal(|| false);
    let current = *ui.screen.read();
    rsx! {
        button {
            class: "nav-item nav-more",
            "aria-current": if holds(current) || open_tool(ui).is_some() { "page" } else { "false" },
            "aria-expanded": if open() { "true" } else { "false" },
            "aria-haspopup": "dialog",
            "aria-label": i18n::nav::MORE,
            onclick: move |_| open.toggle(),
            span { class: "glyph", aria_hidden: "true", {icons::more()} }
            span { class: "label", {i18n::nav::MORE} }
        }
        if open() {
            div { class: "more-backdrop", onclick: move |_| open.set(false) }
            div {
                class: "more-sheet",
                role: "dialog",
                aria_label: i18n::nav::MORE,
                onkeydown: move |e| {
                    if e.key() == Key::Escape {
                        open.set(false);
                    }
                },
                for (title, rows) in GROUPS {
                    div { key: "{title}", class: "more-group", role: "group", aria_label: title,
                        h2 { class: "more-group-title", {title} }
                        for (k, &row) in rows.iter().enumerate() {
                            button {
                                key: "{k}",
                                class: "more-row",
                                "aria-current": if row.current(ui, current) { "page" } else { "false" },
                                onclick: move |_| {
                                    open.set(false);
                                    match row {
                                        Row::Screen(screen) => ui.go(screen),
                                        Row::Tool(t) => (t.open)(ui),
                                        Row::Settings => settings.show(None),
                                    }
                                },
                                span { class: "row-icon", aria_hidden: "true",
                                    match row {
                                        Row::Screen(screen) => icons::nav(screen),
                                        Row::Tool(t) => (t.icon)(),
                                        Row::Settings => icons::nav(Screen::Settings),
                                    }
                                }
                                span { class: "label", {row.label()} }
                                span { class: "chev", aria_hidden: "true" }
                            }
                        }
                    }
                }
                // Back (Android) or a tap here closes the sheet.
                button {
                    class: "btn btn-ghost more-close",
                    "data-back": "true",
                    onclick: move |_| open.set(false),
                    {i18n::settings::CLOSE}
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phone_bar_is_today_lessons_review_questions_more() {
        let bar: Vec<Screen> = Screen::NAV.into_iter().filter(|s| !holds(*s)).collect();
        assert_eq!(bar, [Screen::Today, Screen::Learn, Screen::Study, Screen::Bank]);
    }

    #[test]
    fn a_tool_page_takes_the_nav_mark_from_the_screen_under_it() {
        crate::store::use_memory_store();
        fn app() -> Element {
            use_context_provider(settings::SettingsNav::new);
            use_context_provider(|| Ui {
                screen: Signal::new(Screen::Stats),
                prefs: Signal::new(Default::default()),
                focus: Signal::new(false),
            });
            rsx! {
                for screen in Screen::NAV {
                    crate::NavButton { key: "{screen:?}", screen, class: nav_class(screen) }
                }
                More {}
                ToolButtons {}
            }
        }
        let mut t = crate::testdom::TestDom::new(app);
        let marked = |t: &crate::testdom::TestDom| t.texts("[aria-current=page] .label");
        assert_eq!(marked(&t), [Screen::Stats.label(), i18n::nav::MORE], "the screen alone");
        for (open, label) in [
            (crate::courses::open_map as fn(Ui), COURSES.label),
            (crate::notes::open_list, NOTES.label),
            (crate::examnight::open_tool, EXAM_NIGHT.label),
        ] {
            t.in_root(|| open(use_context::<Ui>()));
            t.settle();
            // The phone's More tab and the rail's tool (each shows at its own width).
            assert_eq!(marked(&t), [i18n::nav::MORE, label], "{label} is the one page marked");
            t.in_root(crate::lecture::close_all);
            t.settle();
        }
    }

    #[test]
    fn every_screen_is_reachable_on_a_phone() {
        // Nothing is dropped: a screen off the bar is in one of More's groups.
        for screen in Screen::NAV.into_iter().filter(|s| holds(*s)) {
            assert!(
                GROUPS.iter().any(|(_, rows)| rows.iter().any(|r| r.is(screen))),
                "{screen:?} has no row in More"
            );
        }
        let grouped: Vec<Screen> = GROUPS
            .iter()
            .flat_map(|(_, rows)| rows.iter())
            .filter_map(|r| if let Row::Screen(s) = r { Some(*s) } else { None })
            .collect();
        assert_eq!(grouped, SCREENS);
        assert!(
            GROUPS.iter().any(|(_, rows)| rows.iter().any(|r| matches!(r, Row::Settings))),
            "Settings is in More"
        );
        // Every tool the rail lists is in More too, so phones reach it.
        for tool in TOOLS {
            assert!(
                GROUPS.iter().any(|(_, rows)| rows.iter().any(|r| r.label() == tool.label)),
                "{} has no row in More",
                tool.label
            );
        }
    }
}

/// From 600dp: the tools under the screens in the rail and sidebar (phones
/// reach them through More).
#[component]
pub fn ToolButtons() -> Element {
    let ui = use_context::<Ui>();
    rsx! {
        div { class: "nav-tools", role: "group", aria_label: i18n::nav::MORE_TOOLS,
            for tool in TOOLS {
                button {
                    key: "{tool.label}",
                    class: "nav-item nav-tool",
                    "aria-current": if (tool.shown)(ui) { "page" } else { "false" },
                    aria_label: tool.label,
                    title: tool.label,
                    onclick: move |_| (tool.open)(ui),
                    span { class: "glyph", aria_hidden: "true", {(tool.icon)()} }
                    span { class: "label", {tool.label} }
                }
            }
        }
    }
}
