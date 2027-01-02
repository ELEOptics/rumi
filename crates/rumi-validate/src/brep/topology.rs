//! The referential and Euler–Poincaré checks of a [`Brep`] (spec E1-06, Checkers).

use std::collections::BTreeSet;

use rumi_brep::{Brep, TrimKind};

use crate::{Check, Report, Site, Violation};

fn fail(report: &mut Report, check: Check, site: Site, why: String) {
    report.violations.push(Violation { check, site, why });
}

/// Referential integrity. Returns true when every id resolved, so the checks that follow may index.
pub(crate) fn referential(b: &Brep, report: &mut Report) -> bool {
    report.ran.push(Check::Referential);
    let before = report.violations.len();
    let c = Check::Referential;
    let dangling = |report: &mut Report, site: Site, what: &str, id: usize, len: usize| {
        let ok = id < len;
        if !ok {
            fail(
                report,
                c,
                site,
                format!("names {what} {id}, which does not exist"),
            );
        }
        ok
    };
    let mut resolved = true;
    for (i, e) in b.edges().iter().enumerate() {
        resolved &= dangling(
            report,
            Site::BrepEdge(i),
            "curve3d",
            e.curve.index(),
            b.curves3d().len(),
        );
        for v in e.vertices {
            resolved &= dangling(
                report,
                Site::BrepEdge(i),
                "vertex",
                v.index(),
                b.vertices().len(),
            );
        }
        for t in &e.trims {
            resolved &= dangling(
                report,
                Site::BrepEdge(i),
                "trim",
                t.index(),
                b.trims().len(),
            );
        }
    }
    for (i, v) in b.vertices().iter().enumerate() {
        for e in &v.edges {
            resolved &= dangling(
                report,
                Site::BrepVertex(i),
                "edge",
                e.index(),
                b.edges().len(),
            );
        }
    }
    for (i, t) in b.trims().iter().enumerate() {
        if let Some(e) = t.edge {
            resolved &= dangling(
                report,
                Site::BrepTrim(i),
                "edge",
                e.index(),
                b.edges().len(),
            );
        }
        for v in t.vertices {
            resolved &= dangling(
                report,
                Site::BrepTrim(i),
                "vertex",
                v.index(),
                b.vertices().len(),
            );
        }
        resolved &= dangling(
            report,
            Site::BrepTrim(i),
            "curve2d",
            t.curve.index(),
            b.curves2d().len(),
        );
        resolved &= dangling(
            report,
            Site::BrepTrim(i),
            "loop",
            t.loop_.index(),
            b.loops().len(),
        );
    }
    for (i, l) in b.loops().iter().enumerate() {
        resolved &= dangling(
            report,
            Site::BrepLoop(i),
            "face",
            l.face.index(),
            b.faces().len(),
        );
        for t in &l.trims {
            resolved &= dangling(
                report,
                Site::BrepLoop(i),
                "trim",
                t.index(),
                b.trims().len(),
            );
        }
    }
    for (i, f) in b.faces().iter().enumerate() {
        resolved &= dangling(
            report,
            Site::BrepFace(i),
            "surface",
            f.surface.index(),
            b.surfaces().len(),
        );
        for l in &f.loops {
            resolved &= dangling(
                report,
                Site::BrepFace(i),
                "loop",
                l.index(),
                b.loops().len(),
            );
        }
    }
    for (i, s) in b.shells().iter().enumerate() {
        for f in &s.faces {
            resolved &= dangling(
                report,
                Site::BrepShell(i),
                "face",
                f.index(),
                b.faces().len(),
            );
        }
    }
    for s in b.solids() {
        for sh in &s.shells {
            resolved &= dangling(report, Site::Brep, "shell", sh.index(), b.shells().len());
        }
    }
    if !resolved {
        return false;
    }

    // Membership: loops and faces, trims and loops.
    for (i, l) in b.loops().iter().enumerate() {
        if !b.face(l.face).loops.iter().any(|x| x.index() == i) {
            fail(
                report,
                c,
                Site::BrepLoop(i),
                format!("claims face {}, which does not list it", l.face.index()),
            );
        }
        for t in &l.trims {
            if b.trim(*t).loop_.index() != i {
                fail(
                    report,
                    c,
                    Site::BrepLoop(i),
                    format!(
                        "lists trim {}, which names loop {}",
                        t.index(),
                        b.trim(*t).loop_.index()
                    ),
                );
            }
        }
    }
    for (i, t) in b.trims().iter().enumerate() {
        if !b.loop_(t.loop_).trims.iter().any(|x| x.index() == i) {
            fail(
                report,
                c,
                Site::BrepTrim(i),
                format!("claims loop {}, which does not list it", t.loop_.index()),
            );
        }
    }
    // Back-references: an edge's trims and a vertex's edges match the trims' and edges' fields.
    let trim_edge: Vec<Option<usize>> = b
        .trims()
        .iter()
        .map(|t| t.edge.map(|e| e.index()))
        .collect();
    let edge_trims: Vec<Vec<usize>> = b
        .edges()
        .iter()
        .map(|e| e.trims.iter().map(|t| t.index()).collect())
        .collect();
    let edge_vertices: Vec<[usize; 2]> = b
        .edges()
        .iter()
        .map(|e| e.vertices.map(|v| v.index()))
        .collect();
    let vertex_edges: Vec<Vec<usize>> = b
        .vertices()
        .iter()
        .map(|v| v.edges.iter().map(|e| e.index()).collect())
        .collect();
    for (site, why) in
        back_reference_violations(&trim_edge, &edge_trims, &edge_vertices, &vertex_edges)
    {
        fail(report, c, site, why);
    }
    // Stored kinds agree with the edge's trim count.
    for (i, t) in b.trims().iter().enumerate() {
        let Some(e) = t.edge else {
            if t.kind != TrimKind::Singular {
                fail(
                    report,
                    c,
                    Site::BrepTrim(i),
                    "has no edge but is not singular".into(),
                );
            }
            continue;
        };
        if t.kind == TrimKind::Slit {
            continue;
        }
        let users = &b.edge(e).trims;
        let same_loop = users.iter().all(|u| b.trim(*u).loop_ == t.loop_);
        let expected = match users.len() {
            1 => TrimKind::Boundary,
            _ if same_loop => TrimKind::Seam,
            _ => TrimKind::Mated,
        };
        if t.kind != expected {
            fail(
                report,
                c,
                Site::BrepTrim(i),
                format!(
                    "is {:?}, but its edge has {} trims, which makes it {expected:?}",
                    t.kind,
                    users.len()
                ),
            );
        }
    }
    // Ids resolve and ownership agrees, so the checks that follow may index; the trim-vertex rule below
    // is reported but does not stop them (a trim with its sense flipped is still seen by trim-sense).
    let ok = report.violations.len() == before;
    // Trim vertices (reported, not blocking): the start is `edge.vertices[reversed as usize]`.
    for (i, t) in b.trims().iter().enumerate() {
        if let Some(e) = t.edge {
            let want = b.edge(e).vertices[usize::from(t.reversed)];
            if t.vertices[0] != want {
                fail(
                    report,
                    c,
                    Site::BrepTrim(i),
                    format!(
                        "starts at vertex {}, but reversed = {} puts edge {}'s start vertex at {}",
                        t.vertices[0].index(),
                        t.reversed,
                        e.index(),
                        want.index()
                    ),
                );
            }
        }
    }
    ok
}

/// Euler–Poincaré per shell: V − E + F − R = 2 (1 − genus), V, E, F the distinct vertices, edges and faces
/// reached from the shell's faces, R the inner loops (L − F), in integers. Every id must resolve.
pub(crate) fn euler_poincare(b: &Brep, report: &mut Report) {
    report.ran.push(Check::EulerPoincare);
    for (si, shell) in b.shells().iter().enumerate() {
        let faces: BTreeSet<usize> = shell.faces.iter().map(|f| f.index()).collect();
        let (mut vs, mut es) = (BTreeSet::new(), BTreeSet::new());
        let mut loops = 0usize;
        for &f in &faces {
            for &l in &b.faces()[f].loops {
                loops += 1;
                for &t in &b.loop_(l).trims {
                    let t = b.trim(t);
                    vs.extend(t.vertices.iter().map(|v| v.index()));
                    es.extend(t.edge.map(|e| e.index()));
                }
            }
        }
        let rings = loops as i64 - faces.len() as i64;
        let chi = vs.len() as i64 - es.len() as i64 + faces.len() as i64 - rings;
        let want = 2 * (1 - i64::from(shell.genus));
        if chi != want {
            fail(
                report,
                Check::EulerPoincare,
                Site::BrepShell(si),
                format!(
                    "has V {} - E {} + F {} - R {rings} = {chi}, but genus {} needs {want}",
                    vs.len(),
                    es.len(),
                    faces.len(),
                    shell.genus
                ),
            );
        }
    }
}

/// Back-reference violations over plain index tables: `trim_edge[t]` is trim `t`'s edge, `edge_trims[e]` and
/// `vertex_edges[v]` the stored lists, `edge_vertices[e]` edge `e`'s end vertices. All ids must resolve.
fn back_reference_violations(
    trim_edge: &[Option<usize>],
    edge_trims: &[Vec<usize>],
    edge_vertices: &[[usize; 2]],
    vertex_edges: &[Vec<usize>],
) -> Vec<(Site, String)> {
    let mut out = Vec::new();
    // One pass over the trims, one over the edges; each set is then compared with the stored list.
    let mut used_by: Vec<BTreeSet<usize>> = vec![BTreeSet::new(); edge_trims.len()];
    for (t, e) in trim_edge.iter().enumerate() {
        if let Some(e) = *e {
            used_by[e].insert(t);
        }
    }
    for (i, (stored, actual)) in edge_trims.iter().zip(&used_by).enumerate() {
        let stored: BTreeSet<usize> = stored.iter().copied().collect();
        if stored != *actual {
            out.push((
                Site::BrepEdge(i),
                format!("lists trims {stored:?}, but trims {actual:?} use it"),
            ));
        }
    }
    let mut ending_at: Vec<BTreeSet<usize>> = vec![BTreeSet::new(); vertex_edges.len()];
    for (e, vs) in edge_vertices.iter().enumerate() {
        for &v in vs {
            ending_at[v].insert(e);
        }
    }
    for (i, (stored, actual)) in vertex_edges.iter().zip(&ending_at).enumerate() {
        let stored: BTreeSet<usize> = stored.iter().copied().collect();
        if stored != *actual {
            out.push((
                Site::BrepVertex(i),
                format!("lists edges {stored:?}, but edges {actual:?} end at it"),
            ));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    // oracle: property Euler-Poincare, Mantyla 1988 ch. 2 (a tetrahedron shell: V 4, E 6, F 4, R 0)
    use rumi_brep::{BrepBuilder, LoopKind, NoChecker, TrimInput};
    use rumi_core::units::{Length, Param, Point2, Point3};
    use rumi_nurbs::{Curve2D, Curve3D, Surface};

    use super::*;
    use crate::Validate;

    fn p3(x: f64, y: f64, z: f64) -> Point3 {
        Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        }
    }

    fn p2(x: f64, y: f64) -> Point2 {
        Point2 {
            x: Length::new(x),
            y: Length::new(y),
        }
    }

    fn knots() -> Vec<Param> {
        [0., 0., 1., 1.].map(Param::new).to_vec()
    }

    /// A tetrahedron shell with `faces` of its four faces (each a triangle loop of three trims).
    fn tetrahedron(faces: usize) -> rumi_brep::Brep {
        tetrahedron_with(faces, false)
    }

    /// As [`tetrahedron`]; `flip_first` states the first trim's `reversed` the wrong way round.
    fn tetrahedron_with(faces: usize, flip_first: bool) -> rumi_brep::Brep {
        let mut b = BrepBuilder::new(NoChecker);
        let raw = [[0., 0., 0.], [1., 0., 0.], [0., 1., 0.], [0., 0., 1.]];
        let pts = raw.map(|[x, y, z]| p3(x, y, z));
        let verts: Vec<_> = pts.iter().map(|&p| b.add_vertex(p)).collect();
        let dom = (Param::new(0.), Param::new(1.));
        let mut edges = std::collections::HashMap::new();
        let mut ids = Vec::new();
        // Faces as vertex cycles with outward-consistent travel: each edge is walked once each way.
        let cycles = [[0, 2, 1], [0, 1, 3], [1, 2, 3], [2, 0, 3]];
        for cyc in cycles.iter().take(faces) {
            // The face's own planar patch S(u, v) = A + u (B - A) + v (C - A), A, B, C its first three vertices.
            let (pa, pb, pc3) = (pts[cyc[0]], pts[cyc[1]], pts[cyc[2]]);
            let pd = p3(
                raw[cyc[1]][0] + raw[cyc[2]][0] - raw[cyc[0]][0],
                raw[cyc[1]][1] + raw[cyc[2]][1] - raw[cyc[0]][1],
                raw[cyc[1]][2] + raw[cyc[2]][2] - raw[cyc[0]][2],
            );
            let patch = Surface::new(
                1,
                1,
                knots(),
                knots(),
                vec![vec![pa, pc3], vec![pb, pd]],
                None::<Vec<Vec<rumi_core::units::Ratio>>>,
            )
            .unwrap();
            let s = b.add_surface(patch);
            let mut trims = Vec::new();
            for k in 0..3 {
                let (a, z) = (cyc[k], cyc[(k + 1) % 3]);
                let key = (a.min(z), a.max(z));
                let (edge, first) = *edges.entry(key).or_insert_with(|| {
                    let c = b
                        .add_curve3d(Curve3D::new(1, knots(), vec![pts[a], pts[z]], None).unwrap());
                    (b.add_edge(c, dom, [verts[a], verts[z]]), a)
                });
                // The loop's corners in (u, v), so the pcurves close (loop closure runs on this fixture too).
                let corner = [p2(0., 0.), p2(1., 0.), p2(0., 1.)];
                let pc = b.add_curve2d(
                    Curve2D::new(1, knots(), vec![corner[k], corner[(k + 1) % 3]], None).unwrap(),
                );
                trims.push(b.add_trim(TrimInput {
                    edge: Some(edge),
                    vertices: [verts[a], verts[z]],
                    reversed: (first != a) ^ (flip_first && trims.is_empty() && ids.is_empty()),
                    kind: None,
                    curve: pc,
                    domain: dom,
                }));
            }
            let l = b.add_loop(LoopKind::Outer, trims);
            ids.push(b.add_face(s, false, vec![l], None));
        }
        let shell = b.add_shell(ids, 0);
        b.add_solid(vec![shell]);
        b.build().expect("the tetrahedron builds")
    }

    #[test]
    fn euler_counts_a_tetrahedron_shell() {
        let b = tetrahedron(4);
        assert_eq!(
            (b.vertices().len(), b.edges().len(), b.faces().len()),
            (4, 6, 4)
        );
        let report = b.validate();
        assert_eq!(report.ran(), Check::BREP);
        assert!(report.is_pass(), "{report}");
    }

    #[test]
    fn missing_face_breaks_euler() {
        let report = tetrahedron(3).validate();
        assert_eq!(report.ran(), Check::BREP);
        let of = |c: Check| -> Vec<&Site> {
            report
                .violations()
                .iter()
                .filter(|v| v.check == c)
                .map(|v| &v.site)
                .collect()
        };
        assert_eq!(of(Check::EulerPoincare), [&Site::BrepShell(0)], "{report}");
        // Three faces of the tetrahedron leave the three edges of the missing face with one trim each.
        let edges: Vec<usize> = of(Check::TrimSense)
            .iter()
            .map(|s| match s {
                Site::BrepEdge(i) => *i,
                other => panic!("trim-sense violation at {other:?}"),
            })
            .collect();
        assert_eq!(edges.len(), 3, "{report}");
        assert_eq!(report.violations().len(), 4, "{report}");
    }

    // oracle: spec E1-06 Referential (the trim's start vertex is edge.vertices[reversed as usize])
    #[test]
    fn trim_start_vertex_under_reversed_fails_referential() {
        let report = tetrahedron_with(4, true).validate();
        let hits: Vec<&Violation> = report
            .violations()
            .iter()
            .filter(|v| v.check == Check::Referential)
            .collect();
        assert_eq!(hits.len(), 1, "{report}");
        assert_eq!(hits[0].site, Site::BrepTrim(0), "{report}");
        assert!(hits[0].why.contains("start vertex"), "{report}");
    }

    // oracle: spec E1-06 Checkers, Referential (an edge's stored trims equal the trims that name it)
    #[test]
    fn referential_flags_an_edge_missing_a_trim() {
        // Edge 0 is used by trims 0 and 1 but stores only trim 0; edge 1 stores a trim that names edge 0.
        let trim_edge = [Some(0), Some(0), Some(1)];
        let edge_trims = [vec![0], vec![2, 1]];
        let edge_vertices = [[0, 1], [1, 2]];
        let vertex_edges = [vec![0], vec![0, 1], vec![1]];
        let v = back_reference_violations(&trim_edge, &edge_trims, &edge_vertices, &vertex_edges);
        assert_eq!(v.len(), 2, "{v:?}");
        assert_eq!(v[0].0, Site::BrepEdge(0));
        assert_eq!(v[1].0, Site::BrepEdge(1));
    }

    // oracle: property the check is linear (spec E1-06: each checker is O(trims)); a quadratic scan of
    // this size takes minutes in a debug build, a linear one milliseconds
    #[test]
    fn back_references_scale_linearly() {
        let n = 100_000;
        let trim_edge: Vec<Option<usize>> = (0..n).map(Some).collect();
        let edge_trims: Vec<Vec<usize>> = (0..n).map(|i| vec![i]).collect();
        let edge_vertices: Vec<[usize; 2]> = (0..n).map(|i| [i, (i + 1) % n]).collect();
        let mut vertex_edges: Vec<Vec<usize>> = vec![Vec::new(); n];
        for (e, vs) in edge_vertices.iter().enumerate() {
            vertex_edges[vs[0]].push(e);
            vertex_edges[vs[1]].push(e);
        }
        let start = std::time::Instant::now();
        let v = back_reference_violations(&trim_edge, &edge_trims, &edge_vertices, &vertex_edges);
        assert!(v.is_empty(), "{v:?}");
        assert!(
            start.elapsed() < std::time::Duration::from_secs(5),
            "{:?}",
            start.elapsed()
        );
    }
}
