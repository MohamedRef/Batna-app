//! APRI (AST to platelet ratio index).
//!
//! Formula: (AST / AST upper limit of normal) × 100 / platelets [10⁹/L]
//! (Wai et al., Hepatology 2003). Bands follow the book's figure (Lecture 2,
//! p. 34): < 0.5 minimal or no fibrosis, 0.5–1.5 moderate or significant
//! fibrosis, > 1.5 severe fibrosis or cirrhosis. The WHO hepatitis C
//! guidelines (2016) use > 2.0 for cirrhosis; a note says so above 2.0.

use super::{Area, CalcError, CalcSpec, Guide, Inputs, Outcome, Part, normals, num, show, shown};

pub const SPEC: CalcSpec = CalcSpec {
    id: "apri",
    name: "APRI",
    area: Area::Liver,
    fields: &[
        num("ast_u_l", "AST", "U/L", 1.0, 10000.0, 1.0).normal_as(normals::AST_U_L),
        num("ast_uln_u_l", "AST upper limit of normal", "U/L", 10.0, 100.0, 1.0).hint("Often 40 U/L."),
        num("platelets_10e9_l", "Platelets", "×10⁹/L", 1.0, 1500.0, 1.0).normal_as(normals::PLATELETS_10E9_L),
    ],
    source: "Book Lecture 2, p. 34; Wai 2003; WHO HCV guidelines 2016",
    compute,
};

fn compute(i: &Inputs) -> Result<Outcome, CalcError> {
    let ast = i.get_pos("ast_u_l")?;
    let uln = i.get_pos("ast_uln_u_l")?;
    let plt = i.get_pos("platelets_10e9_l")?;
    let score = ast / uln * 100.0 / plt;
    let at = shown(score, 2);
    let (band, label, meaning) = if at < 0.5 {
        ("apri.low", "Below 0.5", "Minimal or no fibrosis.")
    } else if at <= 1.5 {
        ("apri.mid", "0.5–1.5", "Moderate or significant fibrosis.")
    } else {
        ("apri.high", "Above 1.5", "Severe fibrosis or cirrhosis.")
    };
    Ok(Outcome {
        score: Some(score),
        display: show(score, 2),
        band,
        label,
        meaning: meaning.to_owned(),
        page: Some(34),
        parts: vec![Part::new("AST ÷ ULN", ast / uln)],
        notes: if at > 2.0 {
            vec!["WHO 2016 (hepatitis C): above 2.0 suggests cirrhosis.".to_owned()]
        } else if at < 0.5 {
            vec![
                "WHO 2016: below 1.0 makes cirrhosis unlikely; below 0.5 rules out significant fibrosis \
                  (F2–F4, Wai 2003)."
                    .to_owned(),
            ]
        } else if at <= 1.5 {
            vec![
                "Wai 2003: 0.5–1.5 is the indeterminate zone for significant fibrosis (F2–F4): confirm with \
                  transient elastography. The book reads it as moderate or significant fibrosis (p. 34)."
                    .to_owned(),
            ]
        } else {
            Vec::new()
        },
    })
}

/// Next steps per band (book Lecture 2, pp. 34–36, EASL 2021 on
/// non-invasive tests; Lecture 1, p. 13 for cirrhosis care).
pub const GUIDES: &[(&str, Guide)] = &[
    (
        "apri.low",
        Guide {
            next: &[
                "Treat the liver disease and repeat a fibrosis score over time",
                "If it does not fit the clinical picture, confirm with elastography (p. 35)",
            ],
            dd: &[
                "Falsely low: a high platelet count from inflammation, iron deficiency or a myeloproliferative disease hides fibrosis",
                "APRI misses some cirrhosis (sensitivity is modest): a clinical sign of portal hypertension, such as varices, splenomegaly or ascites, outweighs a low score",
            ],
        },
    ),
    (
        "apri.mid",
        Guide {
            next: &[
                "Confirm with transient elastography (Fibroscan) or a combined serum test such as Fibrotest or ELF (pp. 34–35)",
                "Liver stiffness above 20–25 kPa means clinically significant portal hypertension (p. 35)",
            ],
            dd: FALSELY_HIGH,
        },
    ),
    (
        "apri.high",
        Guide {
            next: &[
                "Confirm with elastography; if cirrhosis, HCC ultrasound every 6 months (Lecture 1, p. 13)",
                "Varices: screening endoscopy, unless liver stiffness below 20 kPa and platelets above 150 spare it (Baveno VI, p. 35)",
            ],
            dd: FALSELY_HIGH,
        },
    ),
];

const FALSELY_HIGH: &[&str] = &[
    "An AST rise from acute hepatitis or muscle",
    "A low platelet count from another cause, such as ITP or marrow disease",
];

#[cfg(test)]
mod tests {
    use super::*;

    fn run(ast: f64, uln: f64, plt: f64) -> Outcome {
        compute(&Inputs::new().num("ast_u_l", ast).num("ast_uln_u_l", uln).num("platelets_10e9_l", plt))
            .unwrap()
    }

    #[test]
    fn worked_examples() {
        // (80/40) × 100 / 100 = 2.0: above 1.5 is severe fibrosis or
        // cirrhosis in the book (p. 34), whatever WHO's 2.0 line says.
        let o = run(80.0, 40.0, 100.0);
        assert!((o.score.unwrap() - 2.0).abs() < 1e-9);
        assert_eq!(o.band, "apri.high");
        assert!(o.notes.is_empty());
        assert!(run(60.0, 40.0, 100.0).notes[0].contains("indeterminate"));
        assert!(run(30.0, 40.0, 250.0).notes[0].contains("below 1.0"));
        // 1.75 sat in "significant fibrosis likely" before #90.
        assert_eq!(run(70.0, 40.0, 100.0).band, "apri.high");
        assert_eq!(run(60.0, 40.0, 100.0).band, "apri.mid");
        assert_eq!(run(30.0, 40.0, 250.0).band, "apri.low");
        let high = run(120.0, 40.0, 90.0);
        assert_eq!(high.band, "apri.high");
        assert_eq!(high.notes.len(), 1);
    }
}
