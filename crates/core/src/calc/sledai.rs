//! SLEDAI-2K: disease activity in systemic lupus erythematosus.
//!
//! Items and weights from Gladman et al., J Rheumatol 2002 (SLEDAI-2K),
//! scored for the last 10 days. The Rheumatology book grades the severity
//! that drives treatment by it (Lecture 19, p. 324): mild SLEDAI ≤ 6,
//! moderate 7–12, severe > 12.

use super::{Area, CalcError, CalcSpec, Field, Guide, Inputs, Outcome, Part, flag};

/// (key, label, weight).
const ITEMS: &[(&str, &str, f64)] = &[
    ("seizure", "Seizure (recent onset)", 8.0),
    ("psychosis", "Psychosis", 8.0),
    ("organic_brain", "Organic brain syndrome", 8.0),
    ("visual", "Visual disturbance (retinal changes)", 8.0),
    ("cranial_nerve", "Cranial nerve disorder", 8.0),
    ("lupus_headache", "Lupus headache (severe, persistent)", 8.0),
    ("cva", "Cerebrovascular accident (new)", 8.0),
    ("vasculitis", "Vasculitis (ulcers, gangrene, nail-fold infarcts…)", 8.0),
    ("arthritis", "Arthritis (2 or more joints)", 4.0),
    ("myositis", "Myositis", 4.0),
    ("urinary_casts", "Urinary casts (heme-granular or RBC)", 4.0),
    ("haematuria", "Haematuria (> 5 RBC/hpf, no other cause)", 4.0),
    ("proteinuria", "Proteinuria (> 0.5 g/24 h)", 4.0),
    ("pyuria", "Pyuria (> 5 WBC/hpf, no infection)", 4.0),
    ("rash", "Inflammatory rash", 2.0),
    ("alopecia", "Alopecia (abnormal hair loss)", 2.0),
    ("mucosal_ulcers", "Mucosal ulcers", 2.0),
    ("pleurisy", "Pleurisy", 2.0),
    ("pericarditis", "Pericarditis", 2.0),
    ("low_complement", "Low complement (C3 or C4)", 2.0),
    ("anti_dsdna", "Raised anti-dsDNA", 2.0),
    ("fever", "Fever > 38 °C (no infection)", 1.0),
    ("thrombocytopenia", "Platelets < 100 × 10⁹/L", 1.0),
    ("leukopenia", "WBC < 3 × 10⁹/L (not drug-induced)", 1.0),
];

const FIELDS: &[Field] = &[
    flag("seizure", "Seizure (recent onset)"),
    flag("psychosis", "Psychosis"),
    flag("organic_brain", "Organic brain syndrome"),
    flag("visual", "Visual disturbance (retinal changes)"),
    flag("cranial_nerve", "Cranial nerve disorder"),
    flag("lupus_headache", "Lupus headache (severe, persistent)"),
    flag("cva", "Cerebrovascular accident (new)"),
    flag("vasculitis", "Vasculitis (ulcers, gangrene, nail-fold infarcts…)"),
    flag("arthritis", "Arthritis (2 or more joints)"),
    flag("myositis", "Myositis"),
    flag("urinary_casts", "Urinary casts (heme-granular or RBC)"),
    flag("haematuria", "Haematuria (> 5 RBC/hpf, no other cause)"),
    flag("proteinuria", "Proteinuria (> 0.5 g/24 h)"),
    flag("pyuria", "Pyuria (> 5 WBC/hpf, no infection)"),
    flag("rash", "Inflammatory rash"),
    flag("alopecia", "Alopecia (abnormal hair loss)"),
    flag("mucosal_ulcers", "Mucosal ulcers"),
    flag("pleurisy", "Pleurisy"),
    flag("pericarditis", "Pericarditis"),
    flag("low_complement", "Low complement (C3 or C4)"),
    flag("anti_dsdna", "Raised anti-dsDNA"),
    flag("fever", "Fever > 38 °C (no infection)"),
    flag("thrombocytopenia", "Platelets < 100 × 10⁹/L"),
    flag("leukopenia", "WBC < 3 × 10⁹/L (not drug-induced)"),
];

pub const SPEC: CalcSpec = CalcSpec {
    id: "sledai_2k",
    name: "SLEDAI-2K (lupus activity)",
    area: Area::Rheum,
    fields: FIELDS,
    source: "Gladman 2002 (SLEDAI-2K); book Rheumatology Lecture 19, p. 324 (severity by SLEDAI)",
    compute,
};

fn compute(i: &Inputs) -> Result<Outcome, CalcError> {
    let mut parts = Vec::new();
    for (key, label, w) in ITEMS {
        parts.push(Part::new(*label, if i.get_flag(key)? { *w } else { 0.0 }));
    }
    let score: f64 = parts.iter().map(|p| p.points).sum();
    let (band, label, meaning) = if score == 0.0 {
        ("sledai_2k.none", "No activity (0)", "No clinical or laboratory activity in the last 10 days.")
    } else if score <= 6.0 {
        ("sledai_2k.mild", "Mild (6 or less)", "Mild disease by the book's grading (SLEDAI ≤ 6, p. 324).")
    } else if score <= 12.0 {
        (
            "sledai_2k.moderate",
            "Moderate (7–12)",
            "Moderate disease by the book's grading (SLEDAI 7–12, p. 324).",
        )
    } else {
        (
            "sledai_2k.severe",
            "Severe (above 12)",
            "Severe disease by the book's grading (SLEDAI > 12, p. 324).",
        )
    };
    // Only lit items in the breakdown: 24 rows of zeros hide the answer.
    parts.retain(|p| p.points > 0.0);
    Ok(Outcome {
        score: Some(score),
        display: format!("{score}"),
        band,
        label,
        meaning: meaning.to_owned(),
        page: Some(324),
        parts,
        notes: vec![
            "Score what is present in the last 10 days and due to lupus. The book also grades by organ: \
             organ-threatening disease (cerebritis, myelitis, pneumonitis, mesenteric vasculitis) or platelets \
             < 20 is severe whatever the score (p. 324). A rise of 4 or more is a flare."
                .to_owned(),
        ],
    })
}

const DD: &[&str] = &[
    "Infection mimicking a flare (fever, cytopenia, raised CRP; in lupus the CRP usually stays normal): culture before more immunosuppression",
    "Drug effects: cytopenias from azathioprine, mycophenolate or cyclophosphamide; steroid psychosis",
    "Antiphospholipid syndrome (thrombosis, stroke) or TTP rather than active lupus",
];

pub const GUIDES: &[(&str, Guide)] = &[
    (
        "sledai_2k.none",
        Guide {
            next: &[
                "Keep hydroxychloroquine for everyone; taper glucocorticoids to 5 mg a day or less and stop if possible (EULAR 2023)",
                "Monitor every 3–6 months: urine, blood count, complement, anti-dsDNA",
            ],
            dd: &[
                "Damage, not activity: fixed deficits (SLICC damage index, not in Batna) do not score here",
                "Fibromyalgia or depression causing symptoms without activity",
            ],
        },
    ),
    (
        "sledai_2k.mild",
        Guide {
            next: &[
                "Hydroxychloroquine, short low-dose glucocorticoid if needed; methotrexate, azathioprine or mycophenolate if it persists (p. 324)",
                "Sun protection, vitamin D, vaccines",
            ],
            dd: DD,
        },
    ),
    (
        "sledai_2k.moderate",
        Guide {
            next: &[
                "Glucocorticoid pulse or moderate dose plus methotrexate, azathioprine or mycophenolate first line; belimumab or anifrolumab if not controlled (p. 324)",
                "Check kidneys (urine protein, sediment) and blood count at each visit",
            ],
            dd: DD,
        },
    ),
    (
        "sledai_2k.severe",
        Guide {
            next: &[
                "Admit if organ-threatening: IV methylprednisolone pulses plus mycophenolate or cyclophosphamide; rituximab if refractory (p. 324)",
                "Lupus nephritis suspected: kidney biopsy",
            ],
            dd: DD,
        },
    ),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weights_and_bands() {
        assert_eq!(compute(&Inputs::new()).unwrap().band, "sledai_2k.none");
        // Arthritis 4 + rash 2 = 6: mild.
        let o = compute(&Inputs::new().flag("arthritis", true).flag("rash", true)).unwrap();
        assert_eq!((o.score, o.band, o.parts.len()), (Some(6.0), "sledai_2k.mild", 2));
        // + low complement 2 = 8: moderate.
        let o =
            compute(&Inputs::new().flag("arthritis", true).flag("rash", true).flag("low_complement", true))
                .unwrap();
        assert_eq!(o.band, "sledai_2k.moderate");
        // Seizure 8 + proteinuria 4 + fever 1 = 13: severe.
        let o = compute(&Inputs::new().flag("seizure", true).flag("proteinuria", true).flag("fever", true))
            .unwrap();
        assert_eq!((o.score, o.band), (Some(13.0), "sledai_2k.severe"));
    }

    #[test]
    fn items_match_fields() {
        assert_eq!(ITEMS.len(), FIELDS.len());
        for ((k, l, _), f) in ITEMS.iter().zip(FIELDS) {
            assert_eq!((*k, *l), (f.key, f.label));
        }
    }
}
