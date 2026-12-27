//! The warnings of a file's own gaps (spec E4-09, ADR-0093): a part whose file puts an edge or vertex farther off its face
//! than the chord is meshed, and every such gap is said on stderr before the mesh, in the run ([`crate::run::GAP_NOTE`]) and in
//! the error when the mesh fails.

use std::io::Write as _;

use rumi_brep::Brep;
use rumi_core::Error;
use rumi_core::units::Length;
use rumi_mesh_surf::{FileGap, file_gaps};

use crate::{first_solid, sized_params, tet10::FaceChords};

/// The most gaps told one by one, on stderr and in [`crate::run_warnings`]; the rest are counted, and the run's file has
/// them all. A count, not a tolerance: a file read wrongly can have a gap at every edge.
const TOLD: usize = 20;

/// The file gaps of a model meshed at one size, the largest first.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Gaps {
    /// Each gap's text, without the size of the elements.
    texts: Vec<String>,
    /// "a gap of 3.0 mm at face 0, edge 0", the largest.
    largest: Option<String>,
}

impl Gaps {
    /// The gaps of `solids` meshed at `max_edge` and `chords`, a solid of several named by its product.
    pub(crate) fn of(
        solids: &[(&Brep, &str)],
        max_edge: Length,
        chords: &FaceChords,
    ) -> Result<Self, Error> {
        let params = sized_params(max_edge, chords.default);
        let mut found: Vec<(String, FileGap)> = Vec::new();
        for ((brep, product), faces) in solids.iter().zip(&chords.faces) {
            let part = if solids.len() > 1 {
                format!("part {product:?}, ")
            } else {
                String::new()
            };
            let gaps = file_gaps(brep, first_solid(brep)?, &params, faces);
            found.extend(gaps.into_iter().map(|g| (part.clone(), g)));
        }
        found.sort_by(|a, b| b.1.size.value().total_cmp(&a.1.size.value()));
        Ok(Self {
            largest: found.first().map(|(part, g)| {
                let size = mm(g.size.value());
                format!(
                    "a gap of {size} mm at {part}face {}, {}",
                    g.face.index(),
                    g.at
                )
            }),
            texts: found
                .iter()
                .map(|(part, g)| text(part, g, max_edge.value()))
                .collect(),
        })
    }

    /// Every gap's text, the largest first.
    pub(crate) fn texts(&self) -> &[String] {
        &self.texts
    }

    /// `e` with the largest gap as a possible cause, when there is one.
    pub(crate) fn blame(&self, e: Error) -> Error {
        match (e, &self.largest) {
            (Error::Failed { what, detail }, Some(gap)) => Error::Failed {
                what,
                detail: format!("{detail}; the file has {gap}, which may be the cause"),
            },
            (e, _) => e,
        }
    }
}

/// The text of one gap of the part `part` (empty for a model of one), under elements of `h` mm.
fn text(part: &str, gap: &FileGap, h: f64) -> String {
    let (face, at) = (gap.face.index(), gap.at);
    let (size, chord) = (gap.size.value(), gap.chord.length().value());
    let mut text = format!(
        "{part}face {face}: {at} lies up to {} mm off the face in the file, more than the {} mm chord. Beside that {} the \
         mesh may be off the face by up to {} mm.",
        mm(size),
        mm(chord),
        at.kind(),
        mm(chord + size),
    );
    if size > h {
        text += &format!(
            " This gap is larger than the elements ({} mm). The file may have been read wrongly: check the part's shape \
             before you use any result.",
            mm(h)
        );
    }
    text
}

/// `x` mm to two significant digits, in plain decimals.
fn mm(x: f64) -> String {
    digits(x, 2)
}

/// `x` to `n` significant digits, in plain decimals.
pub(crate) fn digits(x: f64, n: u32) -> String {
    let after = (f64::from(n) - 1.0 - x.abs().log10().floor()).max(0.0);
    format!("{x:.*}", after as usize)
}

/// The texts of `texts` to tell: the first [`TOLD`], then how many more there are.
pub(crate) fn told(texts: &[String]) -> Vec<String> {
    let mut out: Vec<String> = texts.iter().take(TOLD).cloned().collect();
    if texts.len() > TOLD {
        out.push(format!(
            "{} more gaps in the file are larger than the chord.",
            texts.len() - TOLD
        ));
    }
    out
}

/// Says each of [`told`] on stderr.
pub(crate) fn warn(texts: &[String]) {
    for text in told(texts) {
        // Not `eprintln!`, which panics when stderr is closed.
        let _ = writeln!(std::io::stderr(), "warning: {text}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rumi_core::tolerance::{DistTol, IMPORT_BOOLEAN};

    /// Given two copies of `beyond_far.step`'s cube named as two parts, whose edge the file puts 0.015 mm off two faces; when their
    /// gaps are listed at the 0.01 mm chord; then each text and the largest name the part.
    /// oracle: property a face number alone does not say which solid it is of
    #[test]
    fn a_gap_of_one_of_several_solids_names_its_part() {
        let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/step/beyond_far.step");
        let bytes = std::fs::read(fixture).unwrap();
        let model = rumi_step::read(&bytes, IMPORT_BOOLEAN, rumi_validate::BrepChecks).unwrap();
        let brep = &model.solids[0].brep;
        let h = Length::new(2.0);
        let chords = FaceChords {
            default: DistTol::new(Length::new(0.01)),
            faces: vec![Default::default(); 2],
        };
        let gaps = Gaps::of(&[(brep, "mount"), (brep, "lens")], h, &chords).unwrap();
        let starts: Vec<&str> = (gaps.texts().iter())
            .map(|t| t.split(" lies").next().unwrap())
            .collect();
        let want = [("mount", 0), ("mount", 2), ("lens", 0), ("lens", 2)]
            .map(|(part, face)| format!("part {part:?}, face {face}: edge 0"));
        assert_eq!(starts, want);
        let error = gaps.blame(Error::Failed {
            what: "mesh-tet",
            detail: "no".into(),
        });
        assert!(
            error
                .to_string()
                .contains("a gap of 0.015 mm at part \"mount\", face 0, edge 0")
        );
    }

    /// Given 22 gaps; when they are told; then the first 20 are, and that there are 2 more.
    /// oracle: closed-form 22 less 20
    #[test]
    fn past_twenty_gaps_the_rest_are_counted() {
        let texts: Vec<String> = (0..22).map(|i| format!("gap {i}")).collect();
        let said = told(&texts);
        assert_eq!(said[..20], texts[..20]);
        assert_eq!(
            said[20..],
            ["2 more gaps in the file are larger than the chord."]
        );
        assert_eq!(told(&texts[..20]), texts[..20]);
    }

    /// oracle: closed-form two significant digits in plain decimals
    #[test]
    fn a_length_is_told_to_two_digits() {
        let told = [0.01403, 0.01, 0.0058, 3.0, 12.4, 0.95].map(mm);
        assert_eq!(told, ["0.014", "0.010", "0.0058", "3.0", "12", "0.95"]);
    }
}
