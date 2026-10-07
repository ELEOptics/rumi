//! Invariant checkers (E2-05, E4-02). [`Validate::validate`] runs the checks a structure has and returns a
//! [`Report`]: the checks that ran and their violations, each naming the check, the element or face and why.
//!
//! A report records what ran because a report from no check must not read as a pass (No fake numbers):
//! [`Report::is_pass`] is true only when at least one check ran and none found a violation.

use std::fmt;

use rumi_mesh::VolumeMesh;

mod mesh;

/// One invariant check.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum Check {
    /// Every tet and triangle index lies within `nodes`, and `regions` is parallel to `tets`.
    Index,
    /// Every tet is positively oriented and every boundary triangle is wound with the outward normal
    /// (`CONVENTIONS.md`, Meshes).
    Orientation,
}

impl fmt::Display for Check {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Check::Index => "index",
            Check::Orientation => "orientation",
        })
    }
}

/// Where a violation is: a node, a tet, or a boundary triangle by face tag and index within it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Site {
    /// The node at this index in `nodes`.
    Node(usize),
    /// The tet at this index in `tets`.
    Tet(usize),
    /// Triangle `triangle` of boundary face `tag`.
    Face {
        /// The face tag (a key of `boundary`).
        tag: String,
        /// The triangle's index within the face's list.
        triangle: usize,
    },
}

impl fmt::Display for Site {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Site::Node(n) => write!(f, "node {n}"),
            Site::Tet(t) => write!(f, "tet {t}"),
            Site::Face { tag, triangle } => write!(f, "face {tag:?} triangle {triangle}"),
        }
    }
}

/// One failed invariant: which check, where, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Violation {
    /// The check that found it.
    pub check: Check,
    /// The element or face it is at.
    pub site: Site,
    /// Why, as a predicate on the site (`is wound inward`).
    pub why: String,
}

impl fmt::Display for Violation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {} {}", self.check, self.site, self.why)
    }
}

/// The checks that ran, in order, and the violations they found.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Report {
    ran: Vec<Check>,
    violations: Vec<Violation>,
}

impl Report {
    /// The checks that ran, in the order they ran.
    pub fn ran(&self) -> &[Check] {
        &self.ran
    }

    /// Every violation found, in the order found.
    pub fn violations(&self) -> &[Violation] {
        &self.violations
    }

    /// True when at least one check ran and none found a violation. A report from no check is not a pass.
    pub fn is_pass(&self) -> bool {
        !self.ran.is_empty() && self.violations.is_empty()
    }
}

impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.ran.is_empty() {
            return f.write_str("no check ran");
        }
        let ran: Vec<String> = self.ran.iter().map(Check::to_string).collect();
        write!(f, "ran {}", ran.join(", "))?;
        if self.violations.is_empty() {
            return f.write_str("; no violation");
        }
        for v in &self.violations {
            write!(f, "; {v}")?;
        }
        Ok(())
    }
}

/// A structure with invariant checks.
pub trait Validate {
    /// Runs every check this structure has and reports what ran and what it found.
    fn validate(&self) -> Report;
}

impl Validate for VolumeMesh {
    /// Runs the index check, then, if it found nothing (the others would index out of range), orientation.
    /// A mesh with no tets runs no check: there is nothing to validate, and an empty mesh must not read as a
    /// pass.
    fn validate(&self) -> Report {
        mesh::validate(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_report_ran_no_check() {
        // oracle: spec CLAUDE.md No fake numbers: a report from no check must not read as a pass.
        let report = VolumeMesh::default().validate();
        assert!(report.ran().is_empty(), "ran: {:?}", report.ran());
        assert!(report.violations().is_empty());
        assert!(!report.is_pass(), "a report from no check reads as a pass");
        assert_eq!(report.to_string(), "no check ran");
    }
}
