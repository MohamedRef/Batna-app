//! Lille model: response to corticosteroids in severe alcoholic hepatitis.
//!
//! Formula (Louvet et al., Hepatology 2007), with bilirubin in µmol/L,
//! albumin in g/L and prothrombin time in seconds:
//! R = 3.19 − 0.101 × age + 0.147 × albumin (day 0) + 0.0165 × (bilirubin
//! day 0 − bilirubin day 7) − 0.206 × renal insufficiency (creatinine above
//! 1.3 mg/dL) − 0.0065 × bilirubin day 0 − 0.0096 × PT;
//! Lille = e^(−R) / (1 + e^(−R)). A score of 0.45 or more is no response:
//! stop the steroid. Mathurin et al., Gut 2011, split it further: ≤ 0.16
//! complete, 0.16–0.56 partial, ≥ 0.56 null response. The book does not
//! print it; the Maddrey and Glasgow guides send here at day 7.
//!
//! Inputs follow the app's units (bilirubin mg/dL, albumin g/dL) and are
//! converted (bilirubin × 17.1, albumin × 10).

use super::{Area, CalcError, CalcSpec, Guide, Inputs, Outcome, Part, normals, num, show, shown};

pub const SPEC: CalcSpec = CalcSpec {
    id: "lille",
    name: "Lille model (steroid response)",
    area: Area::Liver,
    fields: &[
        num("age_years", "Age", "years", 18.0, 100.0, 1.0),
        num("albumin_g_dl", "Albumin, day 0", "g/dL", 0.5, 7.0, 0.1).normal_as(normals::ALBUMIN_G_DL),
        num("bilirubin_day0_mg_dl", "Bilirubin, day 0", "mg/dL", 0.1, 60.0, 0.1)
            .normal_as(normals::BILIRUBIN_MG_DL)
            .hint("µmol/L ÷ 17.1 = mg/dL."),
        num("bilirubin_day7_mg_dl", "Bilirubin, day 7 of the steroid", "mg/dL", 0.1, 60.0, 0.1)
            .normal_as(normals::BILIRUBIN_MG_DL)
            .hint("µmol/L ÷ 17.1 = mg/dL. Day 4 is also used (Garcia-Saenz-de-Sicilia 2017)."),
        num("creatinine_mg_dl", "Creatinine, day 0", "mg/dL", 0.1, 20.0, 0.1)
            .normal_as(normals::CREATININE_MG_DL)
            .hint("µmol/L ÷ 88.4 = mg/dL. Above 1.3 counts as renal insufficiency."),
        num("pt_s", "Prothrombin time, day 0", "s", 8.0, 120.0, 0.1),
    ],
    source: "Louvet 2007 (Lille model); Mathurin 2011 (response groups). Not in the book.",
    compute,
};

fn compute(i: &Inputs) -> Result<Outcome, CalcError> {
    let age = i.get_pos("age_years")?;
    let alb = i.get_pos("albumin_g_dl")? * 10.0;
    let b0 = i.get_pos("bilirubin_day0_mg_dl")? * 17.1;
    let b7 = i.get_pos("bilirubin_day7_mg_dl")? * 17.1;
    let renal = i.get_pos("creatinine_mg_dl")? > 1.3;
    let pt = i.get_pos("pt_s")?;
    let parts = vec![
        Part::new("Constant", 3.19),
        Part::new("Age", -0.101 * age),
        Part::new("Albumin (g/L)", 0.147 * alb),
        Part::new("Bilirubin fall (µmol/L)", 0.0165 * (b0 - b7)),
        Part::new("Renal insufficiency", if renal { -0.206 } else { 0.0 }),
        Part::new("Bilirubin day 0 (µmol/L)", -0.0065 * b0),
        Part::new("Prothrombin time", -0.0096 * pt),
    ];
    let r: f64 = parts.iter().map(|p| p.points).sum();
    let score = (-r).exp() / (1.0 + (-r).exp());
    let at = shown(score, 2);
    let (band, label, meaning) = if at < 0.45 {
        (
            "lille.responder",
            "Responder (< 0.45)",
            "Responding to the steroid: complete the 28-day course. 6-month survival about 85% (Louvet 2007).",
        )
    } else {
        (
            "lille.non_responder",
            "Non-responder (0.45 or more)",
            "Not responding: stop the steroid. 6-month survival about 25% (Louvet 2007).",
        )
    };
    let group = if at <= 0.16 {
        "complete response (≤ 0.16)"
    } else if at < 0.56 {
        "partial response (0.16–0.56)"
    } else {
        "null response (≥ 0.56)"
    };
    Ok(Outcome {
        score: Some(score),
        display: show(score, 2),
        band,
        label,
        meaning: meaning.to_owned(),
        page: None,
        parts,
        notes: vec![format!("Mathurin 2011: {group}.")],
    })
}

pub const GUIDES: &[(&str, Guide)] = &[
    (
        "lille.responder",
        Guide {
            next: &[
                "Continue prednisolone 40 mg a day to 28 days, then stop or taper over 2 weeks",
                "Lifelong abstinence is what decides survival beyond 6 months: alcohol-use treatment now",
                "Watch for infection on the steroid; nutrition 35–40 kcal/kg and protein 1.2–1.5 g/kg a day",
            ],
            dd: &[
                "A falling bilirubin from a cause other than steroid response: a resolving biliary obstruction or haemolysis",
                "Wrong day: the model is validated at day 7 (and day 4); earlier, it overestimates response",
            ],
        },
    ),
    (
        "lille.non_responder",
        Guide {
            next: &[
                "Stop the steroid: more days add infection risk without benefit (Louvet 2007)",
                "Supportive care and nutrition; early liver transplant only in selected first presentations in expert centres",
                "Screen for infection again (blood, urine, ascitic tap, chest X-ray)",
            ],
            dd: &[
                "An infection or GI bleed that kept the bilirubin up: treat it and judge again",
                "Another cause of jaundice: biliary obstruction (ultrasound), drug-induced liver injury, hepatitis E or B flare",
                "Acute-on-chronic liver failure with renal failure (hepatorenal syndrome)",
            ],
        },
    ),
];

#[cfg(test)]
mod tests {
    use super::*;

    fn run(age: f64, alb: f64, b0: f64, b7: f64, cr: f64, pt: f64) -> Outcome {
        compute(
            &Inputs::new()
                .num("age_years", age)
                .num("albumin_g_dl", alb)
                .num("bilirubin_day0_mg_dl", b0)
                .num("bilirubin_day7_mg_dl", b7)
                .num("creatinine_mg_dl", cr)
                .num("pt_s", pt),
        )
        .unwrap()
    }

    #[test]
    fn worked_example() {
        // Age 50, albumin 25 g/L, bilirubin 300 → 200 µmol/L, no renal
        // insufficiency, PT 20 s: R = 3.19 − 5.05 + 3.675 + 1.65 − 1.95 −
        // 0.192 = 1.323; Lille = e^−1.323 / (1 + e^−1.323) = 0.210.
        let o = run(50.0, 2.5, 300.0 / 17.1, 200.0 / 17.1, 1.0, 20.0);
        assert!((o.score.unwrap() - 0.210).abs() < 0.001, "{:?}", o.score);
        assert_eq!(o.band, "lille.responder");
        // Bilirubin unchanged, renal insufficiency, older: no response.
        let o = run(65.0, 2.5, 25.0, 25.0, 2.0, 25.0);
        assert_eq!(o.band, "lille.non_responder");
        assert!(o.notes[0].contains("null"));
    }
}
