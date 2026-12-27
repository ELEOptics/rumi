//! The heat load phos-core writes for rumi (phos-core ADR-0034, roadmap R96 plan 4): the document's `power` and
//! `heat_source`, copied unchanged into a `thermal_steady` request, are a request rumi takes as it stands, the
//! grid covers every node of the part it was written for, and the run's heat balances against the document's
//! own totals.
//!
//! oracle: closed-form phos-core's hand-worked document `fixtures/heat_load/heat_load.json` (phos-core commit
//! 6fe9acac, `agent_docs/adr/0034-heat-load/heat_load.json`; ADR-0034's worked slab: 1 W along z through a 2 mm
//! glass slab, 0.2 W on its front face and 0.6 W in its bulk on a 2 × 2 × 3 grid). Its grid total is the exact
//! integral of rumi's trilinear reading of `q` over the grid's box (ADR-0034's cell rule, half a spacing either
//! side of a point cut at the grid's faces, is the trapezoid rule, exact for a trilinear field); the run's heat
//! out through the held face is the face power plus the Tet4 consistent load of `q` at the nodes, the steady
//! energy balance; and that load differs from the grid total by at most the Tet4 interpolation error of a field
//! whose second derivatives the document bounds (`Grid::tet_bound`, summed over the tets).
//! oracle: closed-form the exact integral of `q` over the mesh, each tet cut at the grid planes into pieces inside one
//! cell, where `q` is a cubic (trilinear), each piece integrated by the 5-point rule exact for cubics on a tet
//! (weights -4/5 at the centroid and 9/20 at the four points with barycentrics (1/2, 1/6, 1/6, 1/6); Zienkiewicz and
//! Taylor, "The Finite Element Method", vol. 1, table of tetrahedron rules): the document's grid total to round-off,
//! and the Tet4 load within the summed bound of that exact integral

mod tolerances;

use std::path::{Path, PathBuf};

use rumi_mcp::call;
use serde_json::{Value, json};

/// `fixtures/heat_load/`: the document and the slab it was written for (`fixtures/heat_load/README.md`).
fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/heat_load")
        .join(name)
}

fn fresh(name: &str) -> PathBuf {
    let runs = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&runs);
    runs
}

/// The heat-load document, read as a version-1 reader reads it: any other `version`, or a `frame` other than
/// `step`, is refused (ADR-0034, the version rule).
fn document() -> Value {
    let text = std::fs::read_to_string(fixture("heat_load.json")).expect("heat_load.json");
    let doc: Value = serde_json::from_str(&text).expect("heat_load.json parses");
    assert_eq!(
        doc["version"],
        json!(1),
        "a version-1 reader refuses any other version"
    );
    assert_eq!(
        doc["frame"],
        json!("step"),
        "the grid is in the STEP's frame"
    );
    doc
}

/// Element size of the slab's mesh, in mm: 20 points along its 2 mm.
const SIZE_MM: f64 = 0.1;

fn plane(tag: &str, z: f64) -> Value {
    json!({"tag": tag, "surface": {"kind": "plane", "point_mm": [0.0, 0.0, z], "normal": [0.0, 0.0, 1.0]}})
}

/// A `thermal_steady` request on `slab.step` with the document's `power` and `heat_source` as they stand: the lit
/// face (z = 0) named `opt:0`, as the document names it, and the back face (z = 2 mm) held at 300 K.
fn request(doc: &Value) -> Value {
    json!({
        "mesh": {
            "step_path": fixture("slab.step"),
            "size_mm": SIZE_MM, "order": "linear",
            "mesher": "inhouse",
            "faces": [plane("opt:0", 0.0), plane("back", 2.0)],
        },
        "fixed": [{"axis": "z", "at_mm": 2.0, "t_k": 300.0}],
        "power": doc["power"].clone(),
        "heat_source": doc["heat_source"].clone(),
        "conductivity_w_per_m_k": {"glass": 1.0},
    })
}

fn refused(request: &Value, root: &Path) -> (String, String) {
    let e = call("thermal_steady", &request.to_string(), root).expect_err("refused");
    (e.kind.to_string(), e.detail)
}

fn read(path: &Path) -> Value {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn number(v: &Value) -> f64 {
    v.as_f64().unwrap_or_else(|| panic!("{v} is not a number"))
}

/// The document's grid: origin and spacing in mm, counts, and `q` in W/mm³ (the file's W/m³ times 1e-9).
struct Grid {
    origin: [f64; 3],
    spacing: [f64; 3],
    counts: [usize; 3],
    q: Vec<f64>,
}

impl Grid {
    fn of(doc: &Value) -> Grid {
        let s = &doc["heat_source"];
        let three = |key: &str| -> [f64; 3] { std::array::from_fn(|c| number(&s[key][c])) };
        let counts = std::array::from_fn(|c| s["counts"][c].as_u64().expect("count") as usize);
        let q = s["q_w_per_m3"]
            .as_array()
            .expect("q_w_per_m3")
            .iter()
            .map(|v| number(v) * 1e-9)
            .collect();
        Grid {
            origin: three("origin_mm"),
            spacing: three("spacing_mm"),
            counts,
            q,
        }
    }

    fn at(&self, i: [usize; 3]) -> f64 {
        let [nx, ny, _] = self.counts;
        self.q[i[0] + nx * (i[1] + ny * i[2])]
    }

    /// The grid's last point along axis `c`, in mm.
    fn end(&self, c: usize) -> f64 {
        self.origin[c] + (self.counts[c] - 1) as f64 * self.spacing[c]
    }

    /// `q` at `p` (mm) by trilinear interpolation between the eight points around it, x fastest (ADR-0034
    /// point 1), written here from the document's definition, not taken from rumi.
    fn sample(&self, p: [f64; 3]) -> f64 {
        let mut cell = [(0_usize, 0.0_f64); 3];
        for c in 0..3 {
            let t =
                ((p[c] - self.origin[c]) / self.spacing[c]).clamp(0.0, (self.counts[c] - 1) as f64);
            let i = (t.floor() as usize).min(self.counts[c] - 2);
            cell[c] = (i, t - i as f64);
        }
        let mut q = 0.0;
        for corner in 0..8_usize {
            let mut weight = 1.0;
            let mut index = [0; 3];
            for c in 0..3 {
                let up = (corner >> c) & 1;
                weight *= if up == 1 { cell[c].1 } else { 1.0 - cell[c].1 };
                index[c] = cell[c].0 + up;
            }
            q += weight * self.at(index);
        }
        q
    }

    /// The exact integral of the trilinear field over the grid's box, in W: the trapezoid rule along each axis
    /// (weight half a spacing at an end point, a spacing inside), which is ADR-0034's cell volume of each point.
    fn integral(&self) -> f64 {
        let weight = |c: usize, i: usize| {
            let end = i == 0 || i == self.counts[c] - 1;
            self.spacing[c] * if end { 0.5 } else { 1.0 }
        };
        let mut sum = 0.0;
        for k in 0..self.counts[2] {
            for j in 0..self.counts[1] {
                for i in 0..self.counts[0] {
                    sum += self.at([i, j, k]) * weight(0, i) * weight(1, j) * weight(2, k);
                }
            }
        }
        sum
    }

    /// The largest `|q_xy| + |q_xz| + |q_yz|` over the corners of cell `(i, j, k)`, in W/mm⁵: inside a cell `q` is
    /// trilinear, its Hessian has only these mixed terms, and each is linear in the third axis, so its largest size
    /// in the cell is at one of its corners.
    fn curvature(&self, [i, j, k]: [usize; 3]) -> f64 {
        let d = self.spacing;
        let q = |a: usize, b: usize, c: usize| self.at([i + a, j + b, k + c]);
        let mut m = 0.0_f64;
        for corner in 0..8_usize {
            let [a, b, c] = [corner & 1, (corner >> 1) & 1, (corner >> 2) & 1];
            let xy = (q(1, 1, c) - q(0, 1, c) - q(1, 0, c) + q(0, 0, c)) / (d[0] * d[1]);
            let xz = (q(1, b, 1) - q(0, b, 1) - q(1, b, 0) + q(0, b, 0)) / (d[0] * d[2]);
            let yz = (q(a, 1, 1) - q(a, 0, 1) - q(a, 1, 0) + q(a, 0, 0)) / (d[1] * d[2]);
            m = m.max(xy.abs() + xz.abs() + yz.abs());
        }
        m
    }

    /// The largest jump, in W/mm⁴, of the derivative of `q` along axis `c` across the inner grid plane `p` along it
    /// (bilinear on the plane, so largest at one of its grid points).
    fn kink(&self, c: usize, p: usize) -> f64 {
        let (a, b) = ((c + 1) % 3, (c + 2) % 3);
        let mut jump = 0.0_f64;
        for u in 0..self.counts[a] {
            for v in 0..self.counts[b] {
                let at = |w: usize| {
                    let mut i = [0; 3];
                    (i[c], i[a], i[b]) = (w, u, v);
                    self.at(i)
                };
                let above = (at(p + 1) - at(p)) / self.spacing[c];
                let below = (at(p) - at(p - 1)) / self.spacing[c];
                jump = jump.max((above - below).abs());
            }
        }
        jump
    }

    /// A bound, in W, on how far the Tet4 consistent load of `q` on the tet with these corners (mm) can be from
    /// the integral of `q` over it.
    ///
    /// The linear interpolant's error at `x` in the tet is `Σ λ_i R_i`, `R_i` the Taylor remainder of `q` from `x`
    /// to corner `i` along the segment between them, which stays in the tet (the gradient terms cancel since
    /// `Σ λ_i (x_i − x) = 0`). In a cell the second derivative along a unit `e` is `e·H e`, at most
    /// `|q_xy| + |q_xz| + |q_yz|` (`|2 e_a e_b| ≤ 1`), at most `M`, the largest `curvature` of the cells the tet's
    /// box meets; so `|R_i| ≤ M |x_i − x|² / 2 ≤ M h² / 2`, `h` the tet's longest edge (the integral form of the
    /// remainder; derived here, not quoted). Where the segment crosses an inner grid plane normal to axis `c`, the
    /// derivative along `c` jumps there by at most `kink`, which adds at most `kink · h` to the remainder; only a tet
    /// whose box straddles the plane can have such a segment. The load's error on the tet is at most its volume
    /// times the largest error in it.
    fn tet_bound(&self, corners: [[f64; 3]; 4], volume: f64) -> f64 {
        let mut h = 0.0_f64;
        for (i, j) in [(0, 1), (0, 2), (0, 3), (1, 2), (1, 3), (2, 3)] {
            let e: [f64; 3] = std::array::from_fn(|c| corners[i][c] - corners[j][c]);
            h = h.max((e[0] * e[0] + e[1] * e[1] + e[2] * e[2]).sqrt());
        }
        // Per axis, the tet's extent in grid units, and the cells it meets.
        let mut span = [(0_usize, 0_usize); 3];
        let mut kinks = 0.0;
        for c in 0..3 {
            let t = |x: f64| (x - self.origin[c]) / self.spacing[c];
            let lo = corners
                .iter()
                .map(|p| t(p[c]))
                .fold(f64::INFINITY, f64::min);
            let hi = corners
                .iter()
                .map(|p| t(p[c]))
                .fold(f64::NEG_INFINITY, f64::max);
            let last_cell = self.counts[c] - 2;
            let cell = |x: f64| (x.max(0.0).floor() as usize).min(last_cell);
            span[c] = (cell(lo), cell(hi));
            for p in 1..self.counts[c] - 1 {
                if lo < p as f64 && (p as f64) < hi {
                    kinks += self.kink(c, p) * h;
                }
            }
        }
        let mut m = 0.0_f64;
        for k in span[2].0..=span[2].1 {
            for j in span[1].0..=span[1].1 {
                for i in span[0].0..=span[0].1 {
                    m = m.max(self.curvature([i, j, k]));
                }
            }
        }
        volume * (m * h * h / 2.0 + kinks)
    }
}

/// `t` cut by the plane where axis `c` is `at` into tets on either side (with `t` itself when the plane misses its
/// inside): a lone vertex gives a tet and a prism, two against two give two prisms, a vertex on the plane gives a tet
/// and a pyramid, two on it give two tets. Each prism is three tets, each pyramid two. Each piece's corners are `t`'s
/// corners and points on its edges, with axis `c` set to `at` exactly.
fn cut(t: [[f64; 3]; 4], c: usize, at: f64) -> Vec<[[f64; 3]; 4]> {
    let s = t.map(|p| p[c] - at);
    let (below, above): (Vec<usize>, Vec<usize>) = {
        let b = (0..4).filter(|&i| s[i] < 0.0).collect();
        let a = (0..4).filter(|&i| s[i] > 0.0).collect();
        (b, a)
    };
    if below.is_empty() || above.is_empty() {
        return vec![t];
    }
    let on: Vec<usize> = (0..4).filter(|&i| s[i] == 0.0).collect();
    let x = |i: usize, j: usize| -> [f64; 3] {
        let f = s[i] / (s[i] - s[j]);
        let mut p: [f64; 3] = std::array::from_fn(|k| t[i][k] + f * (t[j][k] - t[i][k]));
        p[c] = at;
        p
    };
    // A prism with triangles `a` and `b`, `a[i]` joined to `b[i]`.
    let prism = |a: [[f64; 3]; 3], b: [[f64; 3]; 3]| {
        vec![
            [a[0], a[1], a[2], b[2]],
            [a[0], a[1], b[1], b[2]],
            [a[0], b[0], b[1], b[2]],
        ]
    };
    match (below.len(), above.len(), on.len()) {
        (1, 3, 0) | (3, 1, 0) => {
            let (lone, rest) = if below.len() == 1 {
                (below[0], &above)
            } else {
                (above[0], &below)
            };
            let cuts = [0, 1, 2].map(|k| x(lone, rest[k]));
            let mut pieces = vec![[t[lone], cuts[0], cuts[1], cuts[2]]];
            pieces.extend(prism(cuts, [0, 1, 2].map(|k| t[rest[k]])));
            pieces
        }
        (2, 2, 0) => {
            let ([b0, b1], [a0, a1]) = ([below[0], below[1]], [above[0], above[1]]);
            let (p00, p01, p10, p11) = (x(b0, a0), x(b0, a1), x(b1, a0), x(b1, a1));
            let mut pieces = prism([t[b0], p00, p01], [t[b1], p10, p11]);
            pieces.extend(prism([t[a0], p00, p10], [t[a1], p01, p11]));
            pieces
        }
        (1, 2, 1) | (2, 1, 1) => {
            let z = t[on[0]];
            let (lone, pair) = if below.len() == 1 {
                (below[0], &above)
            } else {
                (above[0], &below)
            };
            let (p0, p1) = (x(lone, pair[0]), x(lone, pair[1]));
            let (a0, a1) = (t[pair[0]], t[pair[1]]);
            vec![[t[lone], z, p0, p1], [z, p0, a0, a1], [z, p0, a1, p1]]
        }
        (1, 1, 2) => {
            let p = x(below[0], above[0]);
            let (z0, z1) = (t[on[0]], t[on[1]]);
            vec![[t[below[0]], z0, z1, p], [t[above[0]], z0, z1, p]]
        }
        _ => unreachable!("four corners, at least one either side"),
    }
}

fn tet_volume([a, b, c, d]: [[f64; 3]; 4]) -> f64 {
    let sub = |p: [f64; 3], q: [f64; 3]| [p[0] - q[0], p[1] - q[1], p[2] - q[2]];
    let (u, v, w) = (sub(b, a), sub(c, a), sub(d, a));
    let det = u[0] * (v[1] * w[2] - v[2] * w[1]) - u[1] * (v[0] * w[2] - v[2] * w[0])
        + u[2] * (v[0] * w[1] - v[1] * w[0]);
    det.abs() / 6.0
}

impl Grid {
    /// The exact integral of `q` over the tet `t` (mm), in W: `t` cut at every inner grid plane into pieces each
    /// inside one cell, each piece by the 5-point rule exact for cubics (the oracle above).
    fn exact_on(&self, t: [[f64; 3]; 4]) -> f64 {
        let mut pieces = vec![t];
        for c in 0..3 {
            for p in 1..self.counts[c] - 1 {
                let at = self.origin[c] + p as f64 * self.spacing[c];
                pieces = pieces.into_iter().flat_map(|t| cut(t, c, at)).collect();
            }
        }
        pieces
            .into_iter()
            .map(|t| {
                let point = |w: [f64; 4]| -> [f64; 3] {
                    std::array::from_fn(|k| (0..4).map(|i| w[i] * t[i][k]).sum())
                };
                let mut sum = -0.8 * self.sample(point([0.25; 4]));
                for i in 0..4 {
                    let mut w = [1.0 / 6.0; 4];
                    w[i] = 0.5;
                    sum += 0.45 * self.sample(point(w));
                }
                tet_volume(t) * sum
            })
            .sum()
    }
}

/// Given the document's `power` and `heat_source` copied unchanged into a `thermal_steady` request on the slab it
/// was written for; when `call` runs it; then every node is inside the grid, the lit face takes the document's
/// face power, and the heat out through the held face is the face power plus the consistent load of `q` at the
/// nodes, which is the document's grid total within the interpolation bound.
#[test]
fn the_documents_heat_load_runs_as_it_stands_and_balances() {
    let doc = document();
    let grid = Grid::of(&doc);
    let source = &doc["source"];
    let faces_w: f64 = doc["power"]
        .as_array()
        .expect("power")
        .iter()
        .map(|p| number(&p["p_w"]))
        .sum();
    let (grid_w, absorbed_faces_w) = (
        number(&source["grid_bulk_w"]),
        number(&source["absorbed_faces_w"]),
    );
    // The document's own totals: `absorbed_faces_w` is the sum of `power`, and the grid total is the exact
    // integral of the field rumi reads (the oracle's first step).
    assert!(
        (faces_w - absorbed_faces_w).abs() <= tolerances::DOCUMENT_SUM_REL * absorbed_faces_w,
        "power sums to {faces_w} W, the document says {absorbed_faces_w} W"
    );
    let integral = grid.integral();
    assert!(
        (integral - grid_w).abs() <= tolerances::DOCUMENT_SUM_REL * grid_w,
        "the trilinear field integrates to {integral} W over the grid's box, the document says {grid_w} W"
    );

    let runs = fresh("the_documents_heat_load_runs_as_it_stands_and_balances");
    let out = call("thermal_steady", &request(&doc).to_string(), &runs).expect("thermal_steady");
    let dir = runs.join(&out.run_id);

    // Every node is inside the grid (rumi samples within COINCIDENT of its box and refuses beyond).
    let slack = rumi_core::tolerance::COINCIDENT.length().value();
    let nodal = read(&dir.join("nodal.json"));
    let nodal = nodal.as_array().expect("nodal.json");
    for n in nodal {
        for c in 0..3 {
            let x = number(&n["xyz_mm"][c]);
            assert!(
                x >= grid.origin[c] - slack && x <= grid.end(c) + slack,
                "node at {} is outside the grid along axis {c}",
                n["xyz_mm"]
            );
        }
    }

    // The mesh, from the run's `result.vtk` (its geometry; the temperatures after it are not read).
    let vtk = std::fs::read_to_string(dir.join("result.vtk")).expect("result.vtk");
    let geometry = vtk.split("POINT_DATA").next().expect("geometry");
    let mesh = rumi_mesh::vtk::read_vtk(geometry).expect("result.vtk reads back");
    let xyz: Vec<[f64; 3]> = mesh
        .nodes
        .iter()
        .map(|p| [p.x.value(), p.y.value(), p.z.value()])
        .collect();
    assert_eq!(xyz.len(), nodal.len(), "one node per nodal.json entry");
    let sub = |a: [f64; 3], b: [f64; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let q: Vec<f64> = xyz.iter().map(|&p| grid.sample(p)).collect();
    let (mut load, mut volume, mut bound, mut h) = (0.0, 0.0, 0.0, 0.0_f64);
    let mut exact = 0.0;
    for tet in &mesh.tets {
        exact += grid.exact_on(tet.map(|n| xyz[n]));
        let corners = tet.map(|n| xyz[n]);
        let [a, b, c, d] = corners;
        let (u, v, w) = (sub(b, a), sub(c, a), sub(d, a));
        let det = u[0] * (v[1] * w[2] - v[2] * w[1]) - u[1] * (v[0] * w[2] - v[2] * w[0])
            + u[2] * (v[0] * w[1] - v[1] * w[0]);
        let vol = det.abs() / 6.0;
        volume += vol;
        load += vol * tet.iter().map(|&n| q[n]).sum::<f64>() / 4.0;
        bound += grid.tet_bound(corners, vol);
        for (i, j) in [(0, 1), (0, 2), (0, 3), (1, 2), (1, 3), (2, 3)] {
            let e = sub(corners[i], corners[j]);
            h = h.max((e[0] * e[0] + e[1] * e[1] + e[2] * e[2]).sqrt());
        }
    }

    // The steady energy balance: the held face gives out the face power and the load.
    let r = read(&dir.join("reactions.json"));
    for p in doc["power"].as_array().expect("power") {
        let (face, want) = (p["face"].as_str().expect("face"), number(&p["p_w"]));
        let got = number(&r[face]);
        assert!(
            (got - want).abs() <= tolerances::HEAT_FLOW_REL * want.abs(),
            "{face} takes {got} W, the document puts {want} W on it: {r}"
        );
    }
    let out_w = -number(&r["back"]);
    let put_in = faces_w + load;
    assert!(
        (out_w - put_in).abs() <= tolerances::HEAT_FLOW_REL * put_in,
        "the held face gives out {out_w} W, the face power and the load put in {put_in} W: {r}"
    );

    // Against the document's totals: the load is the grid total within the interpolation bound, plus whatever
    // of the grid's box the mesh does not fill (or overfills), at the largest `q` (round-off on this slab).
    let box_volume: f64 = (0..3).map(|c| grid.end(c) - grid.origin[c]).product();
    let q_max = grid.q.iter().fold(0.0_f64, |m, q| m.max(q.abs()));
    let bound = bound + (box_volume - volume).abs() * q_max;
    let gap = load - grid_w;
    println!(
        "slab at {SIZE_MM} mm: {} nodes, {} tets, longest edge {h:.4} mm, volume {volume:.12} mm³; \
         out {out_w:.9} W against the document's {:.9} W; load {load:.9} W, gap {gap:.3e} W, bound {bound:.3e} W",
        xyz.len(),
        mesh.tets.len(),
        absorbed_faces_w + grid_w
    );
    assert!(
        gap.abs() <= bound,
        "the load {load} W is {gap:e} W from the document's {grid_w} W, past the bound {bound:e} W"
    );

    // The exact integral of `q` over the mesh is the document's grid total to round-off (the mesh fills the grid's
    // box, and the field rumi reads is the document's), and the Tet4 load is within the interpolation bound of it.
    let tet4_bound = bound - (box_volume - volume).abs() * q_max;
    println!(
        "exact integral of q over the mesh {exact:.15} W (document {grid_w:.15} W, {:.3e} relative); load - exact \
         {:.3e} W, bound {tet4_bound:.3e} W",
        (exact - grid_w) / grid_w,
        load - exact
    );
    assert!(
        (exact - grid_w).abs() <= tolerances::EXACT_INTEGRAL_REL * grid_w,
        "q integrates exactly to {exact} W over the mesh, the document's grid total is {grid_w} W"
    );
    assert!(
        (load - exact).abs() <= tet4_bound,
        "the load {load} W is {:e} W from the exact {exact} W, past the bound {tet4_bound:e} W",
        load - exact
    );
}

/// Given the request above with one of the document's other keys inside it (its `version` in `heat_source`, its
/// `source` beside the loads), or its grid moved half a spacing along x; when `call` runs each; then each is
/// `invalid_request`: the loads are `deny_unknown_fields`, and a node outside the grid is named.
#[test]
fn the_documents_other_keys_and_a_grid_that_misses_a_node_are_refused() {
    let doc = document();
    let runs = fresh("the_documents_other_keys_and_a_grid_that_misses_a_node_are_refused");

    let mut versioned = request(&doc);
    versioned["heat_source"]["version"] = doc["version"].clone();
    let (kind, detail) = refused(&versioned, &runs);
    assert_eq!(kind, "invalid_request", "{detail}");
    assert!(detail.contains("unknown field `version`"), "{detail}");

    let mut sourced = request(&doc);
    sourced["source"] = doc["source"].clone();
    let (kind, detail) = refused(&sourced, &runs);
    assert_eq!(kind, "invalid_request", "{detail}");
    assert!(detail.contains("unknown field `source`"), "{detail}");

    let mut moved = request(&doc);
    let x = number(&moved["heat_source"]["origin_mm"][0]);
    let dx = number(&moved["heat_source"]["spacing_mm"][0]);
    moved["heat_source"]["origin_mm"][0] = json!(x + dx / 2.0);
    let (kind, detail) = refused(&moved, &runs);
    assert_eq!(kind, "invalid_request", "{detail}");
    assert!(detail.contains("is outside the source grid"), "{detail}");
}
