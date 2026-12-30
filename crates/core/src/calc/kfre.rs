//! Kidney Failure Risk Equation (KFRE), 4-variable.
//!
//! Tangri et al., JAMA 2011, recalibrated for patients outside North America
//! (Tangri et al., JAMA 2016): risk = 1 − S^exp(Σ β × (x − mean)), with age
//! per 10 years (β −0.2201, mean 7.036), male sex (0.2467, 0.5642), eGFR per
//! 5 mL/min/1.73 m² (−0.5567, 7.222) and ln ACR in mg/g (0.4510, 5.137);
//! baseline survival 0.9832 at 2 years and 0.9365 at 5 years. The
//! Nephrology book (Lecture 2, pp. 35–36, KDIGO 2024) uses it to guide
//! referral in CKD G3–G5: a 5-year risk of 3–5% refers to nephrology, a
//! 2-year risk of 10% or more to multidisciplinary care, 40% or more to
//! access and transplant planning. It may not be valid in G1–G2.

use super::{Area, CalcError, CalcSpec, Guide, Inputs, Outcome, Part, choice, num, show, shown};

const SEX: &[(&str, &str)] = &[("male", "Male"), ("female", "Female")];

pub const SPEC: CalcSpec = CalcSpec {
    id: "kfre",
    name: "Kidney Failure Risk Equation (4-variable)",
    area: Area::Renal,
    fields: &[
        num("age_years", "Age", "years", 18.0, 110.0, 1.0),
        choice("sex", "Sex", SEX),
        num("egfr", "eGFR", "mL/min/1.73 m²", 1.0, 150.0, 1.0),
        num("acr_mg_g", "Urine albumin-creatinine ratio", "mg/g", 1.0, 25000.0, 1.0)
            .hint("mg/mmol × 8.84 = mg/g; 3 mg/mmol = 30 mg/g."),
    ],
    source: "Tangri 2011 and 2016 (non-North American calibration); book Nephrology Lecture 2, pp. 35–36 (KDIGO 2024)",
    compute,
};

fn compute(i: &Inputs) -> Result<Outcome, CalcError> {
    let age = i.get_pos("age_years")?;
    let male = i.get_choice("sex", &["male", "female"])? == "male";
    let egfr = i.get_pos("egfr")?;
    let acr = i.get_pos("acr_mg_g")?;
    let parts = vec![
        Part::new("Age", -0.2201 * (age / 10.0 - 7.036)),
        Part::new("Male sex", 0.2467 * (if male { 1.0 } else { 0.0 } - 0.5642)),
        Part::new("eGFR", -0.5567 * (egfr / 5.0 - 7.222)),
        Part::new("ln ACR", 0.4510 * (acr.ln() - 5.137)),
    ];
    let lp: f64 = parts.iter().map(|p| p.points).sum();
    let risk = |s: f64| 100.0 * (1.0 - s.powf(lp.exp()));
    let (two, five) = (risk(0.9832), risk(0.9365));
    // Banded on the risks as shown (one decimal), so "3.0% at 5 years" never
    // reads as below 3%.
    let (two_shown, five_shown) = (shown(two, 1), shown(five, 1));
    let (band, label, meaning) = if two_shown >= 40.0 {
        (
            "kfre.plan_krt",
            "2-year risk 40% or more",
            "Very high risk: plan dialysis access and transplant (KDIGO 2024, book p. 36).",
        )
    } else if two_shown >= 10.0 {
        (
            "kfre.mdt",
            "2-year risk 10% or more",
            "High risk: multidisciplinary CKD care (KDIGO 2024, book p. 36).",
        )
    } else if five_shown >= 3.0 {
        (
            "kfre.refer",
            "5-year risk 3% or more",
            "Refer to nephrology: a 5-year risk of 3–5% or more (KDIGO 2024, book p. 36).",
        )
    } else {
        ("kfre.low", "5-year risk below 3%", "Low risk of kidney failure: CKD care in primary care.")
    };
    let mut notes = vec![format!("2-year risk {}%, 5-year risk {}%.", show(two, 1), show(five, 1))];
    if egfr >= 60.0 {
        notes.push(
            "KFRE is validated in CKD G3–G5 (eGFR below 60); it may not be valid in G1–G2 (p. 35)."
                .to_owned(),
        );
    }
    Ok(Outcome {
        score: Some(five),
        display: format!("{}% at 5 years", show(five, 1)),
        band,
        label,
        meaning: meaning.to_owned(),
        page: Some(35),
        parts,
        notes,
    })
}

const DD: &[&str] = &[
    "An AKI or a reversible fall in eGFR (volume depletion, ACE inhibitor start, obstruction): KFRE needs stable CKD",
    "Albuminuria raised by fever, exercise, infection or poor glucose control: repeat the ACR",
];

pub const GUIDES: &[(&str, Guide)] = &[
    (
        "kfre.low",
        Guide {
            next: &[
                "Primary care: blood pressure, an ACE inhibitor or ARB for albuminuria, an SGLT2 inhibitor, statin (KDIGO 2024)",
                "Repeat eGFR and ACR once or twice a year by the KDIGO heat map",
            ],
            dd: DD,
        },
    ),
    (
        "kfre.refer",
        Guide {
            next: &[
                "Refer to nephrology (KDIGO 2024, p. 36)",
                "Maximise kidney protection: ACE inhibitor or ARB, SGLT2 inhibitor, finerenone in type 2 diabetes with albuminuria",
            ],
            dd: DD,
        },
    ),
    (
        "kfre.mdt",
        Guide {
            next: &[
                "Multidisciplinary CKD care: dietitian, anaemia and bone-mineral management, education on kidney replacement options (p. 36)",
                "Protect the arm veins for future access",
            ],
            dd: DD,
        },
    ),
    (
        "kfre.plan_krt",
        Guide {
            next: &[
                "Plan kidney replacement: fistula creation, peritoneal dialysis catheter, or pre-emptive transplant work-up (p. 36)",
                "Conservative care is an option for the frail or very elderly",
            ],
            dd: DD,
        },
    ),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn worked_example() {
        // Man of 60, eGFR 30, ACR 300 mg/g: Σ = 0.2280 + 0.1075 + 0.6803 + 0.2556 = 1.2714;
        // 5-year 1 − 0.9365^3.566 = 20.9%, 2-year 1 − 0.9832^3.566 = 5.9%.
        let i = Inputs::new()
            .num("age_years", 60.0)
            .choice("sex", "male")
            .num("egfr", 30.0)
            .num("acr_mg_g", 300.0);
        let o = compute(&i).unwrap();
        assert!((o.score.unwrap() - 20.9).abs() < 0.1, "{:?}", o.score);
        assert_eq!(o.band, "kfre.refer");
        assert!(o.notes[0].contains("2-year risk 5.9%"));
    }

    /// The band follows the risk as shown: "3.0% at 5 years" is never read
    /// as below 3%, and a 2-year "10.0%" is never below 10%.
    #[test]
    fn the_band_agrees_with_the_risks_on_screen() {
        for egfr in [20.0, 45.0, 55.0] {
            for k in 1..4000 {
                let i = Inputs::new()
                    .num("age_years", 70.0)
                    .choice("sex", "female")
                    .num("egfr", egfr)
                    .num("acr_mg_g", f64::from(k) * 0.5);
                let o = compute(&i).unwrap();
                let five: f64 = o.display.trim_end_matches("% at 5 years").parse().unwrap();
                let two: f64 =
                    o.notes[0].trim_start_matches("2-year risk ").split('%').next().unwrap().parse().unwrap();
                let want = if two >= 40.0 {
                    "kfre.plan_krt"
                } else if two >= 10.0 {
                    "kfre.mdt"
                } else if five >= 3.0 {
                    "kfre.refer"
                } else {
                    "kfre.low"
                };
                assert_eq!(o.band, want, "{} / {}", o.display, o.notes[0]);
            }
        }
    }
}
