//! Read a cited step in the book sheet without mounting a player or recording an attempt.
use super::text::{Line, Rich};
use batna_core::lesson::{Step, StepBody};
use dioxus::prelude::*;

#[component]
pub(crate) fn StepPreview(step: &'static Step, of: String) -> Element {
    use_context_provider(|| super::inline_ref::Source {
        id: of.clone(),
        page: step.page,
        quote: step.quote.clone(),
        held: None,
    });
    let body = match &step.body {
        StepBody::Figure { title, svg, image, alt, caption, marks } => rsx! {
            figure {
                if let Some(title) = title { strong { Line { text: title.clone() } } }
                if let Some(image) = image {
                    img { src: image.data.clone(), alt: alt.clone() }
                    if let (Some(author), Some(license)) = (&image.credit, &image.license) {
                        small { bdi { "{author} · {license}" } }
                    }
                } else {
                    div { role: "img", aria_label: alt.clone(), dangerous_inner_html: svg.clone() }
                }
                figcaption { Rich { text: caption.clone() } }
                if !marks.is_empty() {
                    ol { for mark in marks { li { Line { text: mark.label.clone() } } } }
                }
            }
        },
        StepBody::Table { title, columns, rows, .. } => rsx! {
            div { class: "bk-preview-table",
                table {
                    caption { Line { text: title.clone() } }
                    thead { tr { for col in columns { th { scope: "col", Line { text: col.clone() } } } } }
                    tbody { for row in rows { tr { for cell in row { td { Line { text: cell.clone() } } } } } }
                }
            }
        },
        StepBody::Mnemonic { word, parts, hook } => rsx! {
            strong { Line { text: word.clone() } }
            dl { for part in parts { dt { Line { text: part.key.clone() } } dd { Rich { text: part.text.clone() } } } }
            if let Some(hook) = hook { Rich { text: hook.clone() } }
        },
        StepBody::Try { items } => rsx! {
            for id in items {
                if let Some((_, item)) = super::practice::find(id) {
                    div { key: "{id}",
                        for text in batna_core::search::item_text(item) { Rich { text } }
                    }
                }
            }
        },
        StepBody::Check { .. } | StepBody::Order { .. } | StepBody::Match { .. } | StepBody::Sort { .. } => {
            rsx! {
                super::steps::AnsweredBefore { body: step.body.clone() }
            }
        }
        StepBody::Case { stem, steps } => rsx! {
            Rich { text: stem.clone() }
            for part in steps {
                if let Some(text) = &part.reveal { Rich { text: text.clone() } }
                strong { Line { text: part.question.clone() } }
                if let Some(answer) = part.answer.and_then(|i| part.options.get(i)) { Rich { text: answer.clone() } }
                Rich { text: part.why.clone() }
            }
        },
        StepBody::Explain { title, text } => rsx! {
            if let Some(title) = title { strong { Line { text: title.clone() } } }
            Rich { text: text.clone() }
        },
        StepBody::Aside { tone, text } => rsx! { super::steps::Aside { tone: *tone, text: text.clone() } },
        StepBody::Reveal { prompt, answer } => {
            rsx! { strong { Line { text: prompt.clone() } } Rich { text: answer.clone() } }
        }
        StepBody::Update { text, reference } => {
            rsx! { Rich { text: text.clone() } small { bdi { "{reference}" } } }
        }
    };
    rsx! {
        {body}
        for note in &step.lecturer { super::steps::Aside { tone: note.tone, text: note.text.clone() } }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Props, Clone, PartialEq)]
    struct P {
        steps: Vec<(&'static Step, String)>,
    }

    fn app(p: P) -> Element {
        rsx! {
            for (i, (step, of)) in p.steps.into_iter().enumerate() {
                div { key: "{i}", class: "bk-step-preview", StepPreview { step, of } }
            }
        }
    }

    /// One cited step of every kind the book sheet can preview, drawn read-only.
    #[test]
    fn every_kind_of_step_previews_without_a_player() {
        crate::store::use_memory_store();
        let mut seen = std::collections::HashSet::new();
        let mut steps = Vec::new();
        for (_, lesson) in crate::content::Library::get().all_lessons() {
            for step in &lesson.steps {
                let kind = std::mem::discriminant(&step.body);
                let image = matches!(&step.body, StepBody::Figure { image: Some(_), .. });
                if seen.insert((kind, image)) {
                    steps.push((step, lesson.id.clone()));
                }
            }
        }
        if steps.is_empty() {
            return; // no lessons embedded
        }
        let count = steps.len();
        let mut dom = VirtualDom::new_with_props(app, P { steps });
        dom.rebuild_in_place();
        let html = dioxus::ssr::render(&dom);
        assert_eq!(html.matches("bk-step-preview").count(), count, "{html}");
    }
}
