//! Inline page and slide citations in rich study text. Offsets are in the
//! original UTF-8 text so bold, highlighted and bidirectional runs survive.
use crate::content::Library;
use crate::i18n::book as tx;
use batna_core::lesson::{Span, StepBody};
use dioxus::prelude::*;
use regex::Regex;
use std::{collections::BTreeSet, ops::Range, sync::OnceLock};

#[derive(Clone)]
pub(crate) struct Source {
    pub id: String,
    pub page: Option<u32>,
    pub quote: Option<String>,
    pub held: Option<Memo<bool>>,
}

fn reference_pattern() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?i)\b(?:(?:ال)?صفحات|(?:ال)?صفحة|ص|(?:ال)?سلايد(?:ات)?|slides?|pages?|pp?\.)[ \t]*([0-9٠-٩۰-۹]+)(?:\s*[-–—]\s*([0-9٠-٩۰-۹]+))?\b").unwrap())
}

/// A word for a picture (شكل، صورة، رسمة، figure) just before a citation:
/// "بص على شكل ص 5" points at the page's figure, not only its text.
fn figure_word() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r"(?i)(?:شكل|أشكال|اشكال|صور[ةه]?|رسم[ةه]?|figures?|fig\.?|diagrams?|pictures?|images?)\W*$",
        )
        .unwrap()
    })
}

/// The most pictures one citation shows.
const MAX_FIGURES: usize = 3;

fn number(s: &str) -> Option<u32> {
    s.chars().try_fold(0u32, |n, c| {
        let d = match c {
            '٠'..='٩' => c as u32 - '٠' as u32,
            '۰'..='۹' => c as u32 - '۰' as u32,
            _ => c.to_digit(10)?,
        };
        n.checked_mul(10)?.checked_add(d)
    })
}

fn slice(spans: &[Span], range: Range<usize>) -> Vec<Span> {
    let mut pos = 0;
    spans
        .iter()
        .filter_map(|s| {
            let start = pos;
            pos += s.text.len();
            let a = start.max(range.start);
            let b = pos.min(range.end);
            (a < b).then(|| Span { text: s.text[a - start..b - start].into(), ..s.clone() })
        })
        .collect()
}

impl Source {
    /// The lesson pictures on pages `lo..=hi` (as `data:` URLs), when the
    /// words just before the citation name a figure. Held back with the
    /// quote while the answer is still hidden.
    fn figures(&self, lo: u32, hi: u32, preceding: &[Span]) -> Vec<String> {
        if self.held.is_some_and(|held| held()) {
            return Vec::new();
        }
        let before: String = preceding.iter().map(|s| s.text.as_str()).collect();
        let tail: String = {
            let chars: Vec<char> = before.chars().collect();
            chars[chars.len().saturating_sub(24)..].iter().collect()
        };
        if !figure_word().is_match(tail.trim_end()) {
            return Vec::new();
        }
        let lib = Library::get();
        let scope = crate::pagesheet::scope(lib, &self.id);
        let mut seen = BTreeSet::new();
        let mut out = Vec::new();
        for (id, file) in &lib.lessons {
            if !crate::pagesheet::in_scope(lib, &scope, id) {
                continue;
            }
            for step in file.lessons.iter().flat_map(|l| &l.steps) {
                if let StepBody::Figure { image: Some(p), .. } = &step.body
                    && step.page.is_some_and(|n| (lo..=hi).contains(&n))
                    && !p.data.is_empty()
                    && seen.insert(p.file.as_str())
                    && out.len() < MAX_FIGURES
                {
                    out.push(p.data.clone());
                }
            }
        }
        out
    }

    fn excerpt(&self, lo: u32, hi: u32, preceding: &[Span]) -> String {
        let lib = Library::get();
        if self.held.is_some_and(|held| held()) {
            return if lib.program.slides(&self.id) { tx::QUOTE_HELD_SLIDE } else { tx::QUOTE_HELD }.into();
        }
        let scope = crate::pagesheet::scope(lib, &self.id);
        let mut quotes = BTreeSet::new();
        for (id, lecture) in &lib.lectures {
            if !crate::pagesheet::in_scope(lib, &scope, id) {
                continue;
            }
            for item in &lecture.items {
                if (lo..=hi).contains(&item.src.page)
                    && let Some(q) = item.src.quote.as_deref()
                {
                    quotes.insert(q.trim());
                }
            }
            if let Some(file) = lib.lessons.get(id) {
                for step in file.lessons.iter().flat_map(|l| &l.steps) {
                    if step.page.is_some_and(|p| (lo..=hi).contains(&p))
                        && let Some(q) = step.quote.as_deref()
                    {
                        quotes.insert(q.trim());
                    }
                }
            }
        }
        quotes.remove("");
        // A verbatim term immediately before the citation can identify a
        // different passage from the one the current step is teaching.
        if let Some(term) = preceding
            .iter()
            .rev()
            .find(|s| s.text.chars().any(char::is_alphanumeric))
            .filter(|s| s.latin)
            .map(|s| s.text.trim().to_lowercase())
            .filter(|s| s.len() >= 4)
        {
            let mut matched = quotes.iter().filter(|q| q.to_lowercase().contains(&term));
            if let Some(q) = matched.next()
                && matched.next().is_none()
            {
                return batna_core::quote::plain(q);
            }
        }
        if self.page.is_some_and(|p| (lo..=hi).contains(&p))
            && let Some(q) = self.quote.as_deref().filter(|q| !q.trim().is_empty())
        {
            return batna_core::quote::plain(q);
        }
        if quotes.len() == 1 {
            return batna_core::quote::plain(quotes.first().unwrap());
        }
        if quotes.is_empty() {
            return tx::NO_INLINE_QUOTE.into();
        }
        let passages: Vec<_> = quotes.into_iter().map(batna_core::quote::plain).collect();
        format!("{}\n\n{}", tx::INLINE_PAGE_PASSAGES, passages.join("\n\n"))
    }
}

pub(super) fn line(spans: Vec<Span>, source: Option<&Source>, button: bool) -> Element {
    let Some(source) = source else {
        return super::text::runs(spans);
    };
    let plain: String = spans.iter().map(|s| s.text.as_str()).collect();
    let mut end = 0;
    let mut parts = Vec::new();
    for hit in reference_pattern().captures_iter(&plain) {
        let matched = hit.get(0).unwrap();
        let Some(lo) = number(&hit[1]).filter(|n| *n > 0) else { continue };
        let hi = hit.get(2).and_then(|m| number(m.as_str())).unwrap_or(lo);
        if hi < lo {
            continue;
        }
        let before = slice(&spans, end..matched.start());
        let hint = source.excerpt(lo, hi, &before);
        let pictures = source.figures(lo, hi, &before).join(" ");
        parts.push(super::text::runs(before));
        let label = matched.as_str();
        parts.push(if button {
            rsx! { button { class: "inline-ref", r#type: "button", "data-inline-hint": "true", "data-peek": hint.clone(),
                "data-peek-img": pictures, aria_label: "{label}", "aria-description": hint, bdi { "{label}" } } }
        } else {
            // A Line is also used inside answer buttons. Keep its text valid
            // inside a control and let the enclosing button handle activation.
            rsx! { span { class: "inline-ref", "data-peek": hint, "data-peek-img": pictures, bdi { "{label}" } } }
        });
        end = matched.end();
    }
    if end == 0 {
        return super::text::runs(spans);
    }
    parts.push(super::text::runs(slice(&spans, end..plain.len())));
    rsx! { for part in parts { {part} } }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_references_accept_script_digits_and_ranges_without_matching_identifiers() {
        let line = "AS4، الصفحات ۱۲–١٤، ص ٣٧، page 25، slides 33-34.";
        let refs: Vec<_> = reference_pattern()
            .captures_iter(line)
            .map(|c| (number(&c[1]).unwrap(), c.get(2).map(|m| number(m.as_str()).unwrap())))
            .collect();
        assert_eq!(refs, vec![(12, Some(14)), (37, None), (25, None), (33, Some(34))]);
    }

    #[test]
    fn lecturer_citation_uses_the_named_point_on_another_page() {
        let context = Source {
            id: "hb.L01.lesson2".into(),
            page: Some(5),
            quote: Some("unrelated step quote".into()),
            held: None,
        };
        let excerpt = context.excerpt(4, 4, &batna_core::lesson::spans("علشان كده **usually not tender** ("));
        assert!(
            excerpt.contains("characteristic morphological changes")
                && excerpt.contains("usually not tender"),
            "{excerpt}"
        );
        assert!(!excerpt.contains(tx::INLINE_PAGE_PASSAGES) && !excerpt.contains("unrelated step quote"));
        assert_eq!(context.excerpt(u32::MAX, u32::MAX, &[]), tx::NO_INLINE_QUOTE);
    }

    #[test]
    fn a_figure_citation_brings_the_page_pictures() {
        let context = Source { id: "hem.L01.lesson2".into(), page: Some(7), quote: None, held: None };
        let named = batna_core::lesson::spans("ليه مباشرة في الـ sinusoids؟ بص على شكل ");
        let pictures = context.figures(5, 5, &named);
        assert_eq!(pictures.len(), 1, "the marrow stroma figure on p5");
        assert!(pictures[0].starts_with("data:image/"));
        // A plain page citation stays text only.
        assert!(context.figures(5, 5, &batna_core::lesson::spans("زي ما في ")).is_empty());
    }
}
