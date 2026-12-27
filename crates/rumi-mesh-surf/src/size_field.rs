//! The surface size field of the thin-wall cap (spec E4-05, row graded-surface), read through a k-d tree (Bentley 1975;
//! the nearest-first descent with a running bound is Friedman, Bentley and Finkel 1977) over its feature points.
//!
//! A part has thousands of feature points about 0.3 h apart, and one can lower the field as far as (h - s) / slope from
//! it, up to 2.9 h, so hundreds are within reach of a point of a wall: a grid read out to that reach would look at them
//! all. The tree looks at the nearest first and stops where no point left can be under the least value found.
//!
//! The answer has the bits of a scan over every point. The least of a set of numbers does not depend on the order they
//! are met in, so only a wrongly skipped point could change it, and none is: a box is skipped when its bound, the least
//! size in it plus slope times the distance to it, is at least the value in hand, and that bound, as rounded, is never
//! over the value of a point in the box, as rounded. Both are the same operations in the same order ([`value`]) on a
//! size no larger and on coordinate differences no larger (a box holds its points, and x to its near side is no farther
//! than x to the point), and rounding to nearest keeps order (a <= b gives fl(a) <= fl(b)) through each subtraction,
//! square, sum, root and product. So the test needs no margin.

/// The most points in a leaf of the tree (a count, not a tolerance, and no part of the answer): a few distances cost
/// about what the two boxes of another level do.
const LEAF: usize = 8;

/// The surface size field of the thin-wall cap (spec E4-05): h_s(x) = min(h, min_i(s_i + slope |x - p_i|)) over the
/// feature points p_i of sizes s_i.
#[derive(Debug)]
pub(crate) struct SizeField {
    /// The feature points of size under `h`, in the tree's order, with their sizes.
    pts: Vec<([f64; 3], f64)>,
    /// The tree, a node before its children, the first of them next to it; empty with no points.
    nodes: Vec<Node>,
    h: f64,
    slope: f64,
    #[cfg(test)]
    pub(crate) reads: Reads,
}

/// A node of the tree: the box and the least size of the points under it.
#[derive(Debug)]
struct Node {
    lo: [f64; 3],
    hi: [f64; 3],
    least: f64,
    below: Below,
}

/// What is under a node: a leaf's points `pts[from..to]`, or the node's two children (the first is the next node).
#[derive(Debug)]
enum Below {
    Points { from: usize, to: usize },
    Second(usize),
}

/// What a field was asked, for the tests of how often it is read and how much of it a read looks at.
#[cfg(test)]
#[derive(Debug, Default)]
pub(crate) struct Reads {
    /// The bits of each point the field was read at, in order.
    pub at: std::cell::RefCell<Vec<[u64; 3]>>,
    /// The feature points whose distance was taken, over all reads.
    pub points: std::cell::Cell<usize>,
}

/// `s + slope |d|`: a feature point's value from the coordinate differences to it, and a box's bound from those to the
/// box. One function, so the two round alike (the module's header).
fn value(s: f64, slope: f64, d: [f64; 3]) -> f64 {
    s + slope * (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
}

/// Adds the tree over `pts` (whose first is the field's point `from`) to `nodes`, putting `pts` in its order: halved at
/// the median of the box's longest side until at most `LEAF` are left. The order is total (`total_cmp`), so the tree is
/// a function of the points.
fn build(pts: &mut [([f64; 3], f64)], from: usize, nodes: &mut Vec<Node>) {
    let (mut lo, mut hi, mut least) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3], f64::INFINITY);
    for (p, s) in pts.iter() {
        for k in 0..3 {
            lo[k] = lo[k].min(p[k]);
            hi[k] = hi[k].max(p[k]);
        }
        least = least.min(*s);
    }
    let at = nodes.len();
    nodes.push(Node {
        lo,
        hi,
        least,
        below: Below::Points {
            from,
            to: from + pts.len(),
        },
    });
    if pts.len() <= LEAF {
        return;
    }
    let side = |k: usize| hi[k] - lo[k];
    let axis = (1..3).fold(0, |a, k| if side(k) > side(a) { k } else { a });
    let half = pts.len() / 2;
    pts.select_nth_unstable_by(half, |(p, _), (q, _)| p[axis].total_cmp(&q[axis]));
    let (first, second) = pts.split_at_mut(half);
    build(first, from, nodes);
    nodes[at].below = Below::Second(nodes.len());
    build(second, from + half, nodes);
}

impl SizeField {
    /// The field of feature points `pts` of sizes `s`, capped at `h`, growing at `slope`.
    pub(crate) fn new(pts: Vec<[f64; 3]>, s: Vec<f64>, h: f64, slope: f64) -> Self {
        // A point of size h or over asks for no less than h anywhere.
        let mut pts: Vec<_> = pts.into_iter().zip(s).filter(|(_, s)| *s < h).collect();
        let mut nodes = Vec::new();
        if !pts.is_empty() {
            build(&mut pts, 0, &mut nodes);
        }
        SizeField {
            pts,
            nodes,
            h,
            slope,
            #[cfg(test)]
            reads: Reads::default(),
        }
    }

    /// The mesh size, where the field does not ask for less.
    pub(crate) fn h(&self) -> f64 {
        self.h
    }

    /// The field at `x`.
    pub(crate) fn at(&self, x: [f64; 3]) -> f64 {
        #[cfg(test)]
        self.reads.at.borrow_mut().push(x.map(f64::to_bits));
        if self.nodes.is_empty() {
            return self.h;
        }
        self.least_under(0, self.bound(0, x), x, self.h)
    }

    /// At most the value at `x` of any point under node `i`, as rounded.
    fn bound(&self, i: usize, x: [f64; 3]) -> f64 {
        let n = &self.nodes[i];
        let d = [0, 1, 2].map(|k| (n.lo[k] - x[k]).max(x[k] - n.hi[k]).max(0.0));
        value(n.least, self.slope, d)
    }

    /// The least of `m` and the values at `x` of the points under node `i`, whose [`Self::bound`] is `bound`.
    fn least_under(&self, i: usize, bound: f64, x: [f64; 3], mut m: f64) -> f64 {
        if bound >= m {
            return m;
        }
        match self.nodes[i].below {
            Below::Points { from, to } => {
                for (p, s) in &self.pts[from..to] {
                    #[cfg(test)]
                    self.reads.points.set(self.reads.points.get() + 1);
                    let v = value(*s, self.slope, [p[0] - x[0], p[1] - x[1], p[2] - x[2]]);
                    if v < m {
                        m = v;
                    }
                }
                m
            }
            Below::Second(j) => {
                let (a, b) = ((i + 1, self.bound(i + 1, x)), (j, self.bound(j, x)));
                // The lower bound first: it is the likelier to bring `m` down past the other's.
                let (near, far) = if b.1 < a.1 { (b, a) } else { (a, b) };
                let m = self.least_under(near.0, near.1, x, m);
                self.least_under(far.0, far.1, x, m)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rumi_core::tolerance::{GRADE_SLOPE, MESH_THIN_K};

    /// Given one feature point of size 1 mm at the origin, h = 10 mm and slope 0.35; when the field is read; then it is
    /// 1 at the point, 1 + 0.35 x 2 = 1.7 at 2 mm, and h far off.
    /// oracle: closed-form h_s(x) = min(h, s + slope |x - p|)
    #[test]
    fn a_size_field_grows_from_its_point_at_its_slope_up_to_h() {
        let f = SizeField::new(vec![[0.0; 3]], vec![1.0], 10.0, 0.35);
        assert_eq!(f.at([0.0; 3]), 1.0);
        assert_eq!(f.at([2.0, 0.0, 0.0]), 1.0 + 0.35 * 2.0);
        assert_eq!(f.at([100.0, 0.0, 0.0]), 10.0);
    }

    /// The definition, read off every point: the field before it had an index.
    fn scan(pts: &[[f64; 3]], s: &[f64], h: f64, slope: f64, x: [f64; 3]) -> f64 {
        let mut m = h;
        for (p, s) in pts.iter().zip(s) {
            let d = ((p[0] - x[0]).powi(2) + (p[1] - x[1]).powi(2) + (p[2] - x[2]).powi(2)).sqrt();
            let v = s + slope * d;
            if v < m {
                m = v;
            }
        }
        m
    }

    /// Fixed numbers in [0, 1), from a linear congruential sequence.
    fn sequence(mut state: u64) -> impl FnMut() -> f64 {
        move || {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (state >> 11) as f64 / (1u64 << 53) as f64
        }
    }

    /// Given fields of 0 to 2,000 seeded points (in a box, on a plate's two walls, on a line, all at one place, on a
    /// lattice of equal distances) with sizes from near 0 to past h; when each is read at the points themselves, at
    /// random near and far, and, for every point, on both sides of its cutoff sphere |x - p| = (h - s) / slope to within
    /// a few units in the last place; then each answer has the bits of the definition's own scan over every point.
    /// oracle: differential the definition min(h, min_i(s_i + slope |x - p_i|)) evaluated over every point
    #[test]
    fn a_size_field_read_has_the_bits_of_the_scan_over_every_point() {
        let mut next = sequence(12_345);
        let slope = GRADE_SLOPE.value();
        let (mut under, mut capped, mut reads) = (0, 0, 0);
        for round in 0..60 {
            let n = [0, 1, 2, 3, 9, 60, 400, 2_000][round % 8];
            // The mesh sizes of a part in micrometres, millimetres and metres.
            let h = [30.0, 0.007, 29.745_094_825_088_29, 4.0e3][round % 4];
            let shape = round % 5;
            let pts: Vec<[f64; 3]> = (0..n)
                .map(|_| {
                    let r = [next(), next(), next()];
                    match shape {
                        0 => r.map(|c| 12.0 * h * (c - 0.5)),
                        1 => [
                            12.0 * h * r[0],
                            12.0 * h * r[1],
                            (r[2] * 2.0).floor() * 0.07 * h,
                        ],
                        2 => [40.0 * h * r[0], 5.0 * h, -h],
                        3 => [h, -2.0 * h, 0.1 * h],
                        _ => r.map(|c| (c * 9.0).floor() * 0.3 * h),
                    }
                })
                .collect();
            let s: Vec<f64> = (0..n)
                .map(|i| match i % 7 {
                    0 => h * next() * 0.01,
                    1 => h * (1.0 + 0.1 * next()),
                    2 => h,
                    3 => h.next_down(),
                    4 | 5 => h * 0.2,
                    _ => h * next(),
                })
                .collect();
            let mut xs = vec![[0.0; 3], [1.0e6 * h, 0.0, -1.0e6 * h], [f64::MAX, 0.0, 0.0]];
            xs.extend(pts.iter().take(300));
            for _ in 0..300 {
                let far = if next() < 0.2 { 60.0 } else { 14.0 };
                xs.push([next(), next(), next()].map(|c| far * h * (c - 0.3)));
            }
            for (p, s) in pts.iter().zip(&s).take(200) {
                let r = (h - s) / slope;
                let (z, a) = (2.0 * next() - 1.0, std::f64::consts::TAU * next());
                let e = (1.0 - z * z).sqrt();
                for (dir, r) in [
                    ([1.0, 0.0, 0.0], r),
                    ([1.0, 0.0, 0.0], r.next_down()),
                    ([1.0, 0.0, 0.0], r.next_up()),
                    ([e * a.cos(), e * a.sin(), z], r),
                    ([e * a.cos(), e * a.sin(), z], r.next_down().next_down()),
                    ([e * a.cos(), e * a.sin(), z], r.next_up().next_up()),
                ] {
                    xs.push([0, 1, 2].map(|k| p[k] + r * dir[k]));
                }
            }
            let f = SizeField::new(pts.clone(), s.clone(), h, slope);
            for x in xs {
                let want = scan(&pts, &s, h, slope, x);
                let got = f.at(x);
                assert_eq!(
                    got.to_bits(),
                    want.to_bits(),
                    "round {round}, {n} points, at {x:?}: {got:e}, the scan {want:e}"
                );
                reads += 1;
                if want < h {
                    under += 1;
                } else {
                    capped += 1;
                }
            }
        }
        assert!(
            under > reads / 10 && capped > reads / 10,
            "{under} reads under h and {capped} at h"
        );
    }

    /// Given the two walls of a plate 24 h x 24 h and 0.07 h thick, a feature point every 0.3 h on each (12,800 points,
    /// about 500 of them within the reach (h - s) / slope of a point of the wall); when the field is read at 1,000 points
    /// of the walls; then a read takes the distance to under 1 in 100 of the points.
    /// oracle: property the points past the running least s_i + slope |x - p_i| cannot lower it, so with equal sizes a
    /// read needs its nearest points, not all those within reach
    #[test]
    fn a_size_field_read_looks_at_few_of_the_points_within_its_reach() {
        let mut next = sequence(777);
        let h = 30.0;
        let t = 0.07 * h;
        let mut pts = Vec::new();
        for i in 0..80 {
            for j in 0..80 {
                for z in [0.0, t] {
                    pts.push([
                        0.3 * h * (f64::from(i) + 0.5 * next()),
                        0.3 * h * (f64::from(j) + 0.5 * next()),
                        z,
                    ]);
                }
            }
        }
        let n = pts.len();
        let f = SizeField::new(
            pts,
            vec![MESH_THIN_K.value() * t; n],
            h,
            GRADE_SLOPE.value(),
        );
        let queries = 1_000;
        for _ in 0..queries {
            f.at([24.0 * h * next(), 24.0 * h * next(), t * next().round()]);
        }
        let looked = f.reads.points.get();
        assert!(
            looked < queries * n / 100,
            "{looked} distances in {queries} reads of {n} points"
        );
    }
}
