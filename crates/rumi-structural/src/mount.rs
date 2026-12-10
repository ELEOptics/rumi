//! Mounts (ADR-0019) resolved to the global displacement components `rumi_fem::solve_elastic` eliminates.

use std::collections::{BTreeMap, BTreeSet};

use rumi_core::tolerance::COINCIDENT;
use rumi_core::{Error, Length, Point3};
use rumi_mesh::{Axis, VolumeMesh};

use crate::Mount;

/// Resolves `mounts` on `mesh` and merges them after the already resolved roller constraints `rollers`
/// into one `(node, axis, u)` per constrained component, rollers first, then mounts in order.
///
/// Errors are `Error::Failed` with `what` = `"mount"`: a `Point` with a non-finite coordinate (the detail
/// names the mount); a `Face` naming no boundary tag of `mesh` (the
/// detail lists the known tags); a `Face` whose tag has no node (the detail names the mount); a `Point`
/// on no node within `rumi_core::tolerance::COINCIDENT` (the detail names the point, the nearest node
/// and its distance in mm); a `Point` within `COINCIDENT` of more than one node (the detail names the
/// point and the node ids); a mount whose `u` gives none of x, y, z (the detail names the mount and
/// says "no component given"); a mount whose `u` gives a non-finite value (the detail names the mount,
/// the axis and the value); a component two constraints give different values (the detail names both).
/// Two equal values are one constraint.
#[cfg(test)]
pub(crate) fn resolve(
    mesh: &VolumeMesh,
    rollers: &[(usize, Axis, Length)],
    mounts: &[Mount],
) -> Result<Vec<(usize, Axis, Length)>, Error> {
    Ok(resolve_owned(mesh, rollers, mounts)?
        .into_iter()
        .map(|(constraint, _)| constraint)
        .collect())
}

/// What set a constrained component: the first constraint to give it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Owner {
    /// The entry of `rollers` at this position.
    Roller(usize),
    /// The mount at this index.
    Mount(usize),
}

/// A constraint `(node, axis, u)` with what set it.
pub(crate) type Owned = ((usize, Axis, Length), Owner);

/// [`resolve`], each constraint with its [`Owner`].
pub(crate) fn resolve_owned(
    mesh: &VolumeMesh,
    rollers: &[(usize, Axis, Length)],
    mounts: &[Mount],
) -> Result<Vec<Owned>, Error> {
    let failed = |detail: String| Error::Failed {
        what: "mount",
        detail,
    };
    // A constraint's name in a message: a roller (`None`) or the mount at that index.
    let label = |source: Option<usize>| match source.map(|i| (i, &mounts[i])) {
        None => "a roller".to_string(),
        Some((i, Mount::Face { name, .. })) => format!("mount {i} (face \"{name}\")"),
        Some((i, Mount::Point { at, .. })) => format!("mount {i} (point {})", xyz(at)),
    };
    // Each constrained (node, axis) once, with the constraint that set it, in insertion order.
    let mut out: Vec<Owned> = Vec::new();
    let mut by_component: BTreeMap<(usize, usize), (usize, Option<usize>)> = BTreeMap::new();
    let mut add = |node: usize, axis: Axis, u: Length, owner: Owner| {
        let source = match owner {
            Owner::Roller(_) => None,
            Owner::Mount(i) => Some(i),
        };
        match by_component.get(&(node, axis as usize)) {
            Some(&(i, first)) if out[i].0.2 != u => Err(failed(format!(
                "node {node} {axis:?}: {} gives {} mm, {} gives {} mm",
                label(first),
                out[i].0.2.value(),
                label(source),
                u.value()
            ))),
            Some(_) => Ok(()),
            None => {
                by_component.insert((node, axis as usize), (out.len(), source));
                out.push(((node, axis, u), owner));
                Ok(())
            }
        }
    };

    for (k, &(node, axis, u)) in rollers.iter().enumerate() {
        add(node, axis, u, Owner::Roller(k))?;
    }
    let axes = [Axis::X, Axis::Y, Axis::Z];
    for (i, mount) in mounts.iter().enumerate() {
        let (nodes, u): (BTreeSet<usize>, _) = match mount {
            Mount::Face { name, u } => {
                let known = mesh.face_tags();
                if !known.contains(&name.as_str()) {
                    return Err(failed(format!(
                        "mount {i}: no face tag \"{name}\"; known: {}",
                        known.join(", ")
                    )));
                }
                (mesh.face_nodes(name, true).into_iter().collect(), u)
            }
            Mount::Point { at, u } => {
                let xyz = xyz(at);
                if let Some(c) = [at.x, at.y, at.z].iter().find(|c| !c.value().is_finite()) {
                    return Err(failed(format!(
                        "mount {i}: point {xyz} has a coordinate that is not finite ({} mm)",
                        c.value()
                    )));
                }
                let tol = COINCIDENT.length().value();
                let dist = |q: &Point3| {
                    let d =
                        [(q.x, at.x), (q.y, at.y), (q.z, at.z)].map(|(a, b)| a.value() - b.value());
                    d.iter().map(|c| c * c).sum::<f64>().sqrt()
                };
                // One scan: the nodes within `tol`, and the nearest node with its distance.
                let mut hits: Vec<usize> = Vec::new();
                let mut nearest: Option<(usize, f64)> = None;
                for (n, q) in mesh.nodes.iter().enumerate() {
                    let d = dist(q);
                    if d <= tol {
                        hits.push(n);
                    }
                    if nearest.is_none_or(|(_, best)| d < best) {
                        nearest = Some((n, d));
                    }
                }
                let node = match hits[..] {
                    [node] => node,
                    [] => {
                        let near = nearest
                            .map(|(n, d)| format!("; nearest node {n} at {d} mm"))
                            .unwrap_or_default();
                        return Err(failed(format!(
                            "mount {i}: point {xyz} is on no mesh node within {tol} mm{near}"
                        )));
                    }
                    _ => {
                        let ids: Vec<String> = hits.iter().map(usize::to_string).collect();
                        return Err(failed(format!(
                            "mount {i}: point {xyz} is within {tol} mm of more than one node: {}",
                            ids.join(", ")
                        )));
                    }
                };
                (BTreeSet::from([node]), u)
            }
        };
        if nodes.is_empty() {
            return Err(failed(format!(
                "{}: the face tag has no node",
                label(Some(i))
            )));
        }
        if u.iter().all(Option::is_none) {
            return Err(failed(format!("{}: no component given", label(Some(i)))));
        }
        for (axis, c) in axes.iter().zip(u) {
            if let Some(c) = c.filter(|c| !c.value().is_finite()) {
                return Err(failed(format!(
                    "{} {axis:?}: value {} mm is not finite",
                    label(Some(i)),
                    c.value()
                )));
            }
        }
        for node in nodes {
            for (axis, c) in axes.iter().zip(u) {
                if let Some(c) = c {
                    add(node, *axis, *c, Owner::Mount(i))?;
                }
            }
        }
    }
    Ok(out)
}

/// A point's coordinates in mm, for a message.
fn xyz(at: &Point3) -> String {
    format!("({}, {}, {}) mm", at.x.value(), at.y.value(), at.z.value())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(x: f64, y: f64, z: f64) -> Point3 {
        Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        }
    }

    /// Two tets sharing face (1, 2, 3); boundary tags `bottom` (z = 0) and `side` (y = 0) share edge 0-1.
    fn two_tets() -> VolumeMesh {
        VolumeMesh {
            nodes: vec![
                p(0.0, 0.0, 0.0),
                p(1.0, 0.0, 0.0),
                p(0.0, 1.0, 0.0),
                p(0.0, 0.0, 1.0),
                p(1.0, 1.0, 1.0),
            ],
            tets: vec![[0, 1, 2, 3], [1, 2, 3, 4]],
            regions: vec!["metal".into(), "metal".into()],
            boundary: BTreeMap::from([
                ("bottom".to_string(), vec![[0, 1, 2]]),
                ("side".to_string(), vec![[0, 1, 3]]),
            ]),
            ..Default::default()
        }
    }

    fn mm(v: f64) -> Option<Length> {
        Some(Length::new(v))
    }

    fn failed_detail(r: Result<Vec<(usize, Axis, Length)>, Error>) -> String {
        match r {
            Err(Error::Failed {
                what: "mount",
                detail,
            }) => detail,
            other => panic!("want a mount failure, got {other:?}"),
        }
    }

    #[test]
    fn face_by_name() {
        // oracle: spec, ADR-0019: a `Face` gives every node of its tag the set components; `bottom` is
        // nodes 0, 1, 2. A `Point` on node 4 gives node 4 its components.
        let mounts = [
            Mount::Face {
                name: "bottom".into(),
                u: [None, None, mm(0.5)],
            },
            Mount::Point {
                at: p(1.0, 1.0, 1.0),
                u: [mm(0.0), None, None],
            },
        ];
        let got = resolve(&two_tets(), &[], &mounts).unwrap();
        let want = vec![
            (0, Axis::Z, Length::new(0.5)),
            (1, Axis::Z, Length::new(0.5)),
            (2, Axis::Z, Length::new(0.5)),
            (4, Axis::X, Length::new(0.0)),
        ];
        assert_eq!(got, want);
    }

    #[test]
    fn face_mount_on_tet10_fixes_mid_nodes() {
        // oracle: spec, ADR-0019: a `Face` gives every node of its tag the set components; on a Tet10
        // mesh the tag's nodes include the mid-edge nodes 5, 6, 7 of triangle (0, 1, 2).
        let mut mesh = two_tets();
        mesh.nodes
            .extend([p(0.5, 0.0, 0.0), p(0.5, 0.5, 0.0), p(0.0, 0.5, 0.0)]);
        mesh.boundary_mids
            .insert("bottom".to_string(), vec![[5, 6, 7]]);
        let mounts = [Mount::Face {
            name: "bottom".into(),
            u: [None, None, mm(0.0)],
        }];
        let got = resolve(&mesh, &[], &mounts).unwrap();
        let nodes: Vec<usize> = got.iter().map(|&(n, _, _)| n).collect();
        assert_eq!(nodes, vec![0, 1, 2, 5, 6, 7]);
    }

    #[test]
    fn unknown_face_lists_known() {
        // oracle: spec, ADR-0019: an unknown face tag fails listing the known ones.
        let mounts = [Mount::Face {
            name: "top".into(),
            u: [mm(0.0); 3],
        }];
        let detail = failed_detail(resolve(&two_tets(), &[], &mounts));
        assert!(
            detail.contains("\"top\"") && detail.contains("bottom") && detail.contains("side"),
            "{detail}"
        );
    }

    #[test]
    fn point_off_node_is_an_error() {
        // oracle: spec, ADR-0019: a point on no node within COINCIDENT fails naming the point, no snap
        // to the nearest node (node 0 is 0.5 mm away).
        let mounts = [Mount::Point {
            at: p(0.5, 0.0, 0.0),
            u: [mm(0.0); 3],
        }];
        let detail = failed_detail(resolve(&two_tets(), &[], &mounts));
        assert!(detail.contains("(0.5, 0, 0)"), "{detail}");
    }

    #[test]
    fn point_off_node_names_the_nearest() {
        // oracle: spec, the fixture's node coordinates: (1, 1, 1.25) is 0.25 mm from node 4 at
        // (1, 1, 1), and farther from every other node; the failure names node 4 and that distance, so
        // a round-off is told from a wrong corner.
        let mounts = [Mount::Point {
            at: p(1.0, 1.0, 1.25),
            u: [mm(0.0); 3],
        }];
        let detail = failed_detail(resolve(&two_tets(), &[], &mounts));
        assert!(
            detail.contains("(1, 1, 1.25)") && detail.contains("nearest node 4 at 0.25 mm"),
            "{detail}"
        );
    }

    #[test]
    fn point_with_non_finite_coordinate_is_a_mount_error() {
        // oracle: spec, ADR-0019: a `Point` with a NaN or infinite coordinate fails naming the mount and
        // the coordinate, not as "on no mesh node" with a NaN distance.
        let mounts = [Mount::Point {
            at: p(0.0, f64::NAN, 0.0),
            u: [mm(0.0); 3],
        }];
        let detail = failed_detail(resolve(&two_tets(), &[], &mounts));
        assert!(
            detail.contains("mount 0") && detail.contains("not finite"),
            "{detail}"
        );
    }

    #[test]
    fn point_on_two_nodes_is_an_error() {
        // oracle: #216: a point within COINCIDENT of two nodes (node 5 duplicates node 4, as an
        // unmerged interface would) fails naming the point and both node ids, instead of
        // constraining node 4 and leaving node 5 free.
        let mut mesh = two_tets();
        mesh.nodes.push(p(1.0, 1.0, 1.0));
        let mounts = [Mount::Point {
            at: p(1.0, 1.0, 1.0),
            u: [mm(0.0); 3],
        }];
        let detail = failed_detail(resolve(&mesh, &[], &mounts));
        assert!(
            detail.contains("(1, 1, 1)") && detail.contains("4, 5"),
            "{detail}"
        );
    }

    #[test]
    fn face_mount_on_a_quad_tag() {
        // oracle: closed-form, ADR-0058: a `Face` on a tag held only in `boundary_quads` fixes the
        // quad's four corners instead of failing "no face tag".
        let mut mesh = two_tets();
        mesh.boundary_quads
            .insert("quad".to_string(), vec![[0, 1, 4, 3]]);
        let mounts = [Mount::Face {
            name: "quad".into(),
            u: [mm(0.0); 3],
        }];
        let got = resolve(&mesh, &[], &mounts).unwrap();
        let nodes: BTreeSet<usize> = got.iter().map(|c| c.0).collect();
        assert_eq!(nodes, BTreeSet::from([0, 1, 3, 4]));
        assert_eq!(got.len(), 12);
    }

    #[test]
    fn face_with_no_node_is_an_error() {
        // oracle: spec, ADR-0019: a `Face` gives every node of its tag the set components; a tag with no
        // triangle has no node, and fails naming the mount instead of adding no constraint silently.
        let mut mesh = two_tets();
        mesh.boundary.insert("empty".to_string(), vec![]);
        let mounts = [Mount::Face {
            name: "empty".into(),
            u: [mm(0.0); 3],
        }];
        let detail = failed_detail(resolve(&mesh, &[], &mounts));
        assert!(detail.contains("mount 0 (face \"empty\")"), "{detail}");
    }

    #[test]
    fn conflicting_values_name_both_mounts() {
        // oracle: spec, ADR-0019: `bottom` and `side` share nodes 0 and 1; z = 0 against z = 0.1 there
        // fails naming both mounts.
        let mounts = [
            Mount::Face {
                name: "bottom".into(),
                u: [None, None, mm(0.0)],
            },
            Mount::Face {
                name: "side".into(),
                u: [None, None, mm(0.1)],
            },
        ];
        let detail = failed_detail(resolve(&two_tets(), &[], &mounts));
        assert!(
            detail.contains("\"bottom\"") && detail.contains("\"side\""),
            "{detail}"
        );
    }

    #[test]
    fn equal_values_are_one_constraint() {
        // oracle: spec, ADR-0019: equal values at a shared node are fine, and nodes 0 and 1 are
        // constrained once each.
        let mounts = [
            Mount::Face {
                name: "bottom".into(),
                u: [None, None, mm(0.0)],
            },
            Mount::Face {
                name: "side".into(),
                u: [None, None, mm(0.0)],
            },
        ];
        let got = resolve(&two_tets(), &[], &mounts).unwrap();
        let nodes: Vec<usize> = got.iter().map(|&(n, _, _)| n).collect();
        assert_eq!(nodes, vec![0, 1, 2, 3]);
    }

    #[test]
    fn mount_with_no_component_is_an_error() {
        // oracle: spec, ADR-0019: a mount gives a value to any of x, y, z; one that gives none fails
        // naming its label instead of being dropped silently.
        let mounts = [Mount::Face {
            name: "bottom".into(),
            u: [None, None, None],
        }];
        let detail = failed_detail(resolve(&two_tets(), &[], &mounts));
        assert!(
            detail.contains("mount 0 (face \"bottom\")") && detail.contains("no component given"),
            "{detail}"
        );
    }

    #[test]
    fn non_finite_value_is_a_mount_error() {
        // oracle: spec, ADR-0019: a mount gives a value to a component; a NaN is no value, and fails
        // naming the mount, the axis and the value instead of reaching the solver.
        let mounts = [Mount::Face {
            name: "bottom".into(),
            u: [None, mm(f64::NAN), None],
        }];
        let detail = failed_detail(resolve(&two_tets(), &[], &mounts));
        assert!(
            detail.contains("mount 0 (face \"bottom\")")
                && detail.contains("Y")
                && detail.contains("NaN"),
            "{detail}"
        );
    }

    #[test]
    fn roller_and_mount_conflict() {
        // oracle: spec, #191: rollers merge first as constraints; a roller fixing node 0's z to zero and
        // a mount setting it to 0.5 fail naming the roller and the mount (`solve_elastic` would keep the
        // last silently).
        let rollers = [(0, Axis::Z, Length::new(0.0))];
        let mounts = [Mount::Face {
            name: "bottom".into(),
            u: [None, None, mm(0.5)],
        }];
        let detail = failed_detail(resolve(&two_tets(), &rollers, &mounts));
        assert!(
            detail.contains("roller") && detail.contains("\"bottom\""),
            "{detail}"
        );
    }

    #[test]
    fn roller_and_mount_equal_are_one_constraint() {
        // oracle: spec, #191 and ADR-0019: rollers merge first; a roller fixing node 0's z to zero and
        // a `bottom` mount (nodes 0, 1, 2) setting z to zero agree, so node 0's z is one constraint,
        // the roller's, and the mount adds nodes 1 and 2 after it.
        let rollers = [(0, Axis::Z, Length::new(0.0))];
        let mounts = [Mount::Face {
            name: "bottom".into(),
            u: [None, None, mm(0.0)],
        }];
        let got = resolve(&two_tets(), &rollers, &mounts).unwrap();
        let want = vec![
            (0, Axis::Z, Length::new(0.0)),
            (1, Axis::Z, Length::new(0.0)),
            (2, Axis::Z, Length::new(0.0)),
        ];
        assert_eq!(got, want);
    }
}
