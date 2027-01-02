//! Mass properties of a solid by Gauss-Green over each face's pcurves (spec E3-05, Algorithm 4).
//!
//! Every integral over a face's trimmed `(u, v)` domain `D` becomes a boundary integral
//! `integral_D f = closed-integral F dv` with `F(u, v) = integral from u0 to u of f(s, v) ds` (Green's theorem;
//! Sommariva and Vianello 2009), evaluated by Gauss-Legendre on the exact NURBS surface and pcurves, with no
//! tessellation. The divergence theorem turns volume and first moments into face integrals.

use rumi_core::Error;
use rumi_core::tolerance::KNOT_ROUND_OFF;
use rumi_core::units::{Area, Length, Param, Point3, Ratio, Volume};

use crate::query::surface_periods;
use crate::{Brep, Face, FaceId, LoopId, SolidId};

/// Pcurve samples per knot span for the search of knot-line crossings (spec E3-05 "Samples per knot span").
// TODO #1059: the same constant as `query::SAMPLES_PER_SPAN`, private there; reuse it once that is `pub(crate)`.
const SAMPLES_PER_SPAN: usize = 16;

/// Extra Gauss points on top of the exact polynomial count, for the area integrand `|S_u x S_v|` and a
/// rational surface or pcurve, whose integrands no finite rule integrates exactly. Spec E3-05 provisioned 8;
/// the mass item measured the need (see the constant's use in `Orders`).
const EXTRA_POINTS: usize = 8;

/// The largest tabulated order; a longer rule is split into equal parts (spec E3-05, Algorithm 4.4).
const MAX_ORDER: usize = 64;

/// The tabulated orders (A&S 25.4).
const ORDERS: [usize; 17] = [2, 3, 4, 5, 6, 7, 8, 9, 10, 12, 16, 20, 24, 32, 40, 48, 64];

/// Components of the face integrals, in order: area `|N|`, volume `S.N / 3`, first moments `S_c^2 N_c / 2`
/// (x, y, z), vector area `N` (x, y, z), and the plain `(u, v)` area.
const COMPONENTS: usize = 9;

type Sums = [f64; COMPONENTS];

/// Area, volume, centroid and closure of a solid.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MassProperties {
    /// Surface area, the sum over every face of every shell.
    pub area: Area,
    /// Enclosed volume, voids subtracted (their faces' normals point out of the material).
    pub volume: Volume,
    /// Centre of volume.
    pub centroid: Point3,
    /// `|sum over faces of the vector area| / area`: zero for a closed shell. Reported, not enforced.
    pub closure: Ratio,
}

/// Gauss-Legendre nodes and weights on `[-1, 1]` of each tabulated order, to 17 significant digits: the
/// non-negative nodes in increasing order (0 first for an odd order) and their weights. Abramowitz and
/// Stegun 25.4, computed in 60-digit arithmetic (Newton on `P_n`) and rounded.
#[rustfmt::skip]
const GAUSS: [(usize, &[f64], &[f64]); 17] = [
    (2, &[0.5773502691896257], &[1.0]),
    (
        3,
        &[0.0, 0.7745966692414834],
        &[0.8888888888888888, 0.5555555555555556],
    ),
    (
        4,
        &[0.33998104358485626, 0.8611363115940526],
        &[0.6521451548625461, 0.34785484513745385],
    ),
    (
        5,
        &[0.0, 0.5384693101056831, 0.906179845938664],
        &[0.5688888888888889, 0.47862867049936647, 0.23692688505618908],
    ),
    (
        6,
        &[0.2386191860831969, 0.6612093864662645, 0.932469514203152],
        &[0.46791393457269104, 0.3607615730481386, 0.17132449237917036],
    ),
    (
        7,
        &[
            0.0,
            0.4058451513773972,
            0.7415311855993945,
            0.9491079123427585,
        ],
        &[
            0.4179591836734694,
            0.3818300505051189,
            0.27970539148927664,
            0.1294849661688697,
        ],
    ),
    (
        8,
        &[
            0.1834346424956498,
            0.525532409916329,
            0.7966664774136267,
            0.9602898564975363,
        ],
        &[
            0.362683783378362,
            0.31370664587788727,
            0.22238103445337448,
            0.10122853629037626,
        ],
    ),
    (
        9,
        &[
            0.0,
            0.3242534234038089,
            0.6133714327005904,
            0.8360311073266358,
            0.9681602395076261,
        ],
        &[
            0.3302393550012598,
            0.31234707704000286,
            0.26061069640293544,
            0.1806481606948574,
            0.08127438836157441,
        ],
    ),
    (
        10,
        &[
            0.14887433898163122,
            0.4333953941292472,
            0.6794095682990244,
            0.8650633666889845,
            0.9739065285171717,
        ],
        &[
            0.29552422471475287,
            0.26926671930999635,
            0.21908636251598204,
            0.1494513491505806,
            0.06667134430868814,
        ],
    ),
    (
        12,
        &[
            0.1252334085114689,
            0.3678314989981802,
            0.5873179542866175,
            0.7699026741943047,
            0.9041172563704749,
            0.9815606342467192,
        ],
        &[
            0.24914704581340277,
            0.2334925365383548,
            0.20316742672306592,
            0.16007832854334622,
            0.10693932599531843,
            0.04717533638651183,
        ],
    ),
    (
        16,
        &[
            0.09501250983763744,
            0.2816035507792589,
            0.45801677765722737,
            0.6178762444026438,
            0.755404408355003,
            0.8656312023878318,
            0.9445750230732326,
            0.9894009349916499,
        ],
        &[
            0.1894506104550685,
            0.18260341504492358,
            0.16915651939500254,
            0.14959598881657674,
            0.12462897125553388,
            0.09515851168249279,
            0.062253523938647894,
            0.027152459411754096,
        ],
    ),
    (
        20,
        &[
            0.07652652113349734,
            0.22778585114164507,
            0.37370608871541955,
            0.5108670019508271,
            0.636053680726515,
            0.7463319064601508,
            0.8391169718222188,
            0.912234428251326,
            0.9639719272779138,
            0.9931285991850949,
        ],
        &[
            0.15275338713072584,
            0.14917298647260374,
            0.14209610931838204,
            0.13168863844917664,
            0.11819453196151841,
            0.10193011981724044,
            0.08327674157670475,
            0.06267204833410907,
            0.04060142980038694,
            0.017614007139152118,
        ],
    ),
    (
        24,
        &[
            0.06405689286260563,
            0.1911188674736163,
            0.3150426796961634,
            0.4337935076260451,
            0.5454214713888396,
            0.6480936519369755,
            0.7401241915785544,
            0.820001985973903,
            0.8864155270044011,
            0.9382745520027328,
            0.9747285559713095,
            0.9951872199970213,
        ],
        &[
            0.12793819534675216,
            0.1258374563468283,
            0.12167047292780339,
            0.1155056680537256,
            0.10744427011596563,
            0.09761865210411388,
            0.08619016153195327,
            0.0733464814110803,
            0.05929858491543678,
            0.04427743881741981,
            0.028531388628933663,
            0.0123412297999872,
        ],
    ),
    (
        32,
        &[
            0.04830766568773832,
            0.1444719615827965,
            0.23928736225213706,
            0.33186860228212767,
            0.42135127613063533,
            0.5068999089322294,
            0.5877157572407623,
            0.6630442669302152,
            0.7321821187402897,
            0.7944837959679424,
            0.84936761373257,
            0.8963211557660521,
            0.9349060759377397,
            0.9647622555875064,
            0.9856115115452684,
            0.9972638618494816,
        ],
        &[
            0.0965400885147278,
            0.09563872007927486,
            0.09384439908080457,
            0.09117387869576389,
            0.08765209300440381,
            0.08331192422694675,
            0.07819389578707031,
            0.0723457941088485,
            0.06582222277636185,
            0.058684093478535544,
            0.050998059262376175,
            0.04283589802222668,
            0.03427386291302143,
            0.02539206530926206,
            0.01627439473090567,
            0.007018610009470096,
        ],
    ),
    (
        40,
        &[
            0.03877241750605082,
            0.11608407067525521,
            0.1926975807013711,
            0.2681521850072537,
            0.3419940908257585,
            0.413779204371605,
            0.4830758016861787,
            0.5494671250951282,
            0.6125538896679802,
            0.6719566846141796,
            0.7273182551899271,
            0.7783056514265194,
            0.8246122308333117,
            0.8659595032122595,
            0.9020988069688743,
            0.9328128082786765,
            0.9579168192137917,
            0.9772599499837743,
            0.990726238699457,
            0.9982377097105593,
        ],
        &[
            0.0775059479784248,
            0.07703981816424797,
            0.07611036190062624,
            0.07472316905796826,
            0.07288658239580406,
            0.07061164739128678,
            0.0679120458152339,
            0.06480401345660104,
            0.06130624249292894,
            0.05743976909939155,
            0.05322784698393682,
            0.04869580763507223,
            0.04387090818567327,
            0.038782167974472016,
            0.033460195282547844,
            0.0279370069800234,
            0.02224584919416696,
            0.01642105838190789,
            0.010498284531152813,
            0.004521277098533191,
        ],
    ),
    (
        48,
        &[
            0.03238017096286936,
            0.0970046992094627,
            0.1612223560688917,
            0.22476379039468905,
            0.28736248735545555,
            0.34875588629216075,
            0.4086864819907167,
            0.4669029047509584,
            0.523160974722233,
            0.5772247260839727,
            0.6288673967765136,
            0.6778723796326639,
            0.7240341309238146,
            0.7671590325157404,
            0.8070662040294426,
            0.8435882616243935,
            0.8765720202742479,
            0.9058791367155696,
            0.9313866907065543,
            0.9529877031604309,
            0.9705915925462473,
            0.9841245837228269,
            0.9935301722663508,
            0.9987710072524261,
        ],
        &[
            0.06473769681268392,
            0.06446616443595009,
            0.06392423858464819,
            0.06311419228625402,
            0.062039423159892665,
            0.06070443916589388,
            0.059114839698395635,
            0.057277292100403214,
            0.055199503699984165,
            0.05289018948519367,
            0.05035903555385447,
            0.04761665849249048,
            0.04467456085669428,
            0.04154508294346475,
            0.03824135106583071,
            0.03477722256477044,
            0.03116722783279809,
            0.027426509708356948,
            0.02357076083932438,
            0.01961616045735553,
            0.015579315722943849,
            0.01147723457923454,
            0.0073275539012762625,
            0.0031533460523058385,
        ],
    ),
    (
        64,
        &[
            0.024350292663424433,
            0.07299312178779904,
            0.12146281929612056,
            0.16964442042399283,
            0.21742364374000708,
            0.2646871622087674,
            0.31132287199021097,
            0.3572201583376681,
            0.4022701579639916,
            0.4463660172534641,
            0.48940314570705296,
            0.5312794640198946,
            0.571895646202634,
            0.6111553551723933,
            0.6489654712546573,
            0.6852363130542333,
            0.7198818501716109,
            0.7528199072605319,
            0.7839723589433414,
            0.8132653151227975,
            0.8406292962525803,
            0.8659993981540928,
            0.8893154459951141,
            0.9105221370785028,
            0.9295691721319396,
            0.9464113748584028,
            0.9610087996520538,
            0.973326827789911,
            0.983336253884626,
            0.9910133714767443,
            0.9963401167719553,
            0.9993050417357722,
        ],
        &[
            0.048690957009139724,
            0.04857546744150343,
            0.048344762234802954,
            0.04799938859645831,
            0.04754016571483031,
            0.04696818281621002,
            0.046284796581314416,
            0.04549162792741814,
            0.044590558163756566,
            0.04358372452932345,
            0.04247351512365359,
            0.04126256324262353,
            0.03995374113272034,
            0.038550153178615626,
            0.03705512854024005,
            0.035472213256882386,
            0.033805161837141606,
            0.03205792835485155,
            0.030234657072402478,
            0.028339672614259483,
            0.02637746971505466,
            0.024352702568710874,
            0.022270173808383253,
            0.02013482315353021,
            0.017951715775697343,
            0.015726030476024718,
            0.013463047896718643,
            0.011168139460131128,
            0.008846759826363947,
            0.006504457968978363,
            0.004147033260562468,
            0.001783280721696433,
        ],
    ),
];

/// The next tabulated order at or above `n`; `MAX_ORDER` above it.
fn tabulated(n: usize) -> usize {
    ORDERS
        .iter()
        .copied()
        .find(|&o| o >= n)
        .unwrap_or(MAX_ORDER)
}

/// All `n` nodes and weights of the tabulated order `n` on `[-1, 1]`.
fn nodes(n: usize) -> impl Iterator<Item = (f64, f64)> {
    let (_, xs, ws) = GAUSS
        .iter()
        .find(|(o, ..)| *o == n)
        .expect("n is a tabulated order");
    let zero_first = n % 2 == 1;
    xs.iter()
        .zip(ws.iter())
        .enumerate()
        .flat_map(move |(i, (&x, &w))| {
            let mirrored = !(zero_first && i == 0);
            std::iter::once((x, w)).chain(mirrored.then_some((-x, w)))
        })
}

/// A rule of at least `n` points as `(equal parts, tabulated order per part)`: one part up to `MAX_ORDER`,
/// else `ceil(n / 32)` parts each at the next tabulated order at or above `n / parts`.
fn rule_for(n: usize) -> (usize, usize) {
    if n <= MAX_ORDER {
        (1, tabulated(n))
    } else {
        let parts = n.div_ceil(32);
        (parts, tabulated(n.div_ceil(parts)))
    }
}

/// Gauss-Legendre of `f` over `[a, b]` with `rule`, component-wise.
fn quad(
    a: f64,
    b: f64,
    (parts, order): (usize, usize),
    mut f: impl FnMut(f64) -> Result<Sums, Error>,
) -> Result<Sums, Error> {
    let mut acc = [0.0; COMPONENTS];
    for k in 0..parts {
        let lo = a + (b - a) * k as f64 / parts as f64;
        let hi = a + (b - a) * (k + 1) as f64 / parts as f64;
        let (mid, half) = ((lo + hi) / 2.0, (hi - lo) / 2.0);
        for (x, w) in nodes(order) {
            let v = f(mid + half * x)?;
            for (s, c) in acc.iter_mut().zip(v) {
                *s += w * half * c;
            }
        }
    }
    Ok(acc)
}

fn failed(detail: String) -> Error {
    Error::Failed {
        what: "brep mass",
        detail,
    }
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn norm(a: [f64; 3]) -> f64 {
    a.iter().map(|x| x * x).sum::<f64>().sqrt()
}

fn xyz(v: &rumi_core::units::Vector3) -> [f64; 3] {
    [v.x.value(), v.y.value(), v.z.value()]
}

/// One face's surface, knot lines and rules.
struct FaceIntegrator<'a> {
    brep: &'a Brep,
    surface: &'a rumi_nurbs::Surface,
    /// Distinct knots of the surface per direction, ends included.
    knots: [Vec<f64>; 2],
    /// The surface domain per direction.
    domain: [(f64, f64); 2],
    period: [Option<f64>; 2],
    /// Surface degrees `(p, q)`.
    degrees: (usize, usize),
    /// The rule of the inner integral `F`.
    inner: (usize, usize),
}

impl<'a> FaceIntegrator<'a> {
    fn new(brep: &'a Brep, f: &Face) -> Result<Self, Error> {
        let surface = brep.surface(f.surface);
        let (su, sv) = surface.spans();
        let ((u0, u1), (v0, v1)) = surface.domains();
        let degrees = surface.degrees();
        Ok(Self {
            brep,
            surface,
            knots: [
                su.iter().map(|k| k.value()).collect(),
                sv.iter().map(|k| k.value()).collect(),
            ],
            domain: [(u0.value(), u1.value()), (v0.value(), v1.value())],
            period: surface_periods(brep, f, "brep mass")?.map(|p| p.map(|p| p.value())),
            degrees,
            inner: rule_for((3 * degrees.0).div_ceil(2) + EXTRA_POINTS),
        })
    }

    /// The integrands at `(u, v)`.
    fn integrand(&self, u: f64, v: f64) -> Result<Sums, Error> {
        let d = self
            .surface
            .partials(Param::new(u), Param::new(v), 1)
            .map_err(|e| failed(format!("surface: {e}")))?;
        let (s, su, sv) = (xyz(&d[0]), xyz(&d[1]), xyz(&d[2]));
        let n = cross(su, sv);
        let mut out = [0.0; COMPONENTS];
        out[0] = norm(n);
        out[1] = (s[0] * n[0] + s[1] * n[1] + s[2] * n[2]) / 3.0;
        for c in 0..3 {
            out[2 + c] = 0.5 * s[c] * s[c] * n[c];
            out[5 + c] = n[c];
        }
        out[8] = 1.0;
        Ok(out)
    }

    /// `F(u, v)`: the integrands integrated along `u` from the start of the domain, one rule per `u` span. In a
    /// closed direction `F` extends periodically, `F(u + kP, v) = F(u, v) + k F(u1, v)`, with the surface
    /// evaluated at `u mod P` (and `v mod P` in a closed `v`).
    fn inner(&self, u: f64, v: f64) -> Result<Sums, Error> {
        let (mut u, mut v, mut k) = (u, v, 0.0);
        if let Some(p) = self.period[0] {
            k = ((u - self.domain[0].0) / p).floor();
            u -= k * p;
        }
        if let Some(p) = self.period[1] {
            v = self.domain[1].0 + (v - self.domain[1].0).rem_euclid(p);
        }
        let mut acc = self.inner_in_domain(u, v)?;
        if k != 0.0 {
            let whole = self.inner_in_domain(self.domain[0].1, v)?;
            for (a, w) in acc.iter_mut().zip(whole) {
                *a += k * w;
            }
        }
        Ok(acc)
    }

    /// `F(u, v)` for `(u, v)` inside the surface domain.
    fn inner_in_domain(&self, u: f64, v: f64) -> Result<Sums, Error> {
        let mut acc = [0.0; COMPONENTS];
        for w in self.knots[0].windows(2) {
            if w[0] >= u {
                break;
            }
            let part = quad(w[0], w[1].min(u), self.inner, |s| self.integrand(s, v))?;
            for (a, p) in acc.iter_mut().zip(part) {
                *a += p;
            }
        }
        Ok(acc)
    }

    /// `(u, v)` inside the surface domain, up to `slack` per direction (then clamped onto it); a closed
    /// direction is not limited, `inner` extends `F` there. A pcurve fitted to its edge may overshoot the
    /// domain of an open direction by the trim's own parameter tolerance (its edge tolerance over the surface's
    /// speed, `Trim::tolerance`), no more.
    fn clamp(&self, uv: [f64; 2], slack: [f64; 2]) -> Result<[f64; 2], Error> {
        let mut out = uv;
        for k in 0..2 {
            if self.period[k].is_some() {
                continue;
            }
            let (lo, hi) = self.domain[k];
            if uv[k] < lo - slack[k] || uv[k] > hi + slack[k] {
                return Err(failed(format!(
                    "a loop leaves the surface domain: {} = {} outside [{lo}, {hi}] by more than {}",
                    ["u", "v"][k],
                    uv[k],
                    slack[k]
                )));
            }
            out[k] = uv[k].clamp(lo, hi);
        }
        Ok(out)
    }

    /// The whole periods that bring the loop's `(u, v)` box middle into the surface domain, in each closed
    /// direction, as the shift to add to its pcurves.
    fn loop_shift(&self, id: LoopId) -> Result<[f64; 2], Error> {
        let (mut lo, mut hi) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
        for t in &self.brep.loop_(id).trims {
            let t = self.brep.trim(*t);
            let c = self.brep.curve2d(t.curve);
            let (a, z) = (t.domain.0.value(), t.domain.1.value());
            for s in [a, (a + z) / 2.0, z] {
                let q = c
                    .evaluate(Param::new(s))
                    .map_err(|e| failed(format!("pcurve: {e}")))?;
                for (k, x) in [q.x.value(), q.y.value()].into_iter().enumerate() {
                    lo[k] = lo[k].min(x);
                    hi[k] = hi[k].max(x);
                }
            }
        }
        let mut shift = [0.0; 2];
        for k in 0..2 {
            if let Some(p) = self.period[k] {
                let mid = (lo[k] + hi[k]) / 2.0;
                shift[k] = -((mid - self.domain[k].0) / p).floor() * p;
            }
        }
        Ok(shift)
    }

    /// The knot lines of `axis` that a polyline `pts` may cross: the interior knots, and in a closed direction
    /// every knot, the domain ends included, repeated by whole periods across the polyline's range.
    fn lines(&self, axis: usize, knots: &[f64], pts: &[[f64; 2]]) -> Vec<f64> {
        let Some(p) = self.period[axis] else {
            return knots
                .iter()
                .skip(1)
                .take(knots.len().saturating_sub(2))
                .copied()
                .collect();
        };
        let lo = pts.iter().map(|q| q[axis]).fold(f64::INFINITY, f64::min);
        let hi = pts
            .iter()
            .map(|q| q[axis])
            .fold(f64::NEG_INFINITY, f64::max);
        let first = ((lo - self.domain[axis].1) / p).floor() as i64;
        let last = ((hi - self.domain[axis].0) / p).ceil() as i64;
        let mut out = Vec::new();
        for k in first..=last {
            out.extend(knots.iter().map(|x| x + k as f64 * p));
        }
        out.retain(|x| *x > lo && *x < hi);
        out
    }

    /// The parameters at which to cut the pcurve's piece `[a, z]`: its own knots, and every crossing of an
    /// interior knot line of the surface (`F` is only `C^(p-1)` across one), found on a polyline of
    /// `SAMPLES_PER_SPAN` points per span and bisected to `KNOT_ROUND_OFF`.
    fn cuts(
        &self,
        c: &rumi_nurbs::Curve2D,
        a: f64,
        z: f64,
        shift: [f64; 2],
    ) -> Result<Vec<f64>, Error> {
        let mut knots = vec![a];
        knots.extend(
            c.spans()
                .iter()
                .map(|k| k.value())
                .filter(|k| *k > a && *k < z),
        );
        knots.push(z);
        let at = |t: f64| -> Result<[f64; 2], Error> {
            let q = c
                .evaluate(Param::new(t))
                .map_err(|e| failed(format!("pcurve: {e}")))?;
            Ok([q.x.value() + shift[0], q.y.value() + shift[1]])
        };
        let round_off = KNOT_ROUND_OFF.param().value();
        let mut cuts = knots.clone();
        for w in knots.windows(2) {
            let n = SAMPLES_PER_SPAN;
            let ts: Vec<f64> = (0..=n)
                .map(|i| w[0] + (w[1] - w[0]) * i as f64 / n as f64)
                .collect();
            let pts = ts.iter().map(|t| at(*t)).collect::<Result<Vec<_>, _>>()?;
            for (axis, inner) in self.knots.iter().enumerate() {
                for line in self.lines(axis, inner, &pts) {
                    let line = &line;
                    for i in 0..n {
                        let (g0, g1) = (pts[i][axis] - line, pts[i + 1][axis] - line);
                        if g1 == 0.0 && g0 != 0.0 {
                            cuts.push(ts[i + 1]);
                        } else if g0 * g1 < 0.0 {
                            let (mut lo, mut hi) = (ts[i], ts[i + 1]);
                            for _ in 0..200 {
                                if hi - lo <= round_off * lo.abs().max(hi.abs()).max(1.0) {
                                    break;
                                }
                                let mid = (lo + hi) / 2.0;
                                if (at(mid)?[axis] - line) * g0 > 0.0 {
                                    lo = mid;
                                } else {
                                    hi = mid;
                                }
                            }
                            cuts.push((lo + hi) / 2.0);
                        }
                    }
                }
            }
        }
        cuts.sort_by(f64::total_cmp);
        cuts.dedup_by(|b, a| *b - *a <= round_off * a.abs().max(1.0));
        Ok(cuts)
    }

    /// `integral F dv` along one trim, in travel order.
    fn trim(&self, id: crate::TrimId, shift: [f64; 2]) -> Result<Sums, Error> {
        let t = self.brep.trim(id);
        let c = self.brep.curve2d(t.curve);
        let (a, z) = (t.domain.0.value(), t.domain.1.value());
        let (p, q) = self.degrees;
        // A lifted pcurve answers its placeholder's degree 1: its rule is sized by the edge it inverts.
        let degree = c.lifted().map_or(c.degree(), |l| l.edge.degree());
        let rule = rule_for((degree * (3 * p + 3 * q)).div_ceil(2) + EXTRA_POINTS);
        let slack = t.tolerance.map(|tol| tol.param().value());
        let mut acc = [0.0; COMPONENTS];
        for w in self.cuts(c, a, z, shift)?.windows(2) {
            if w[1] <= w[0] {
                continue;
            }
            let part = quad(w[0], w[1], rule, |s| {
                let d = c
                    .derivatives(Param::new(s), 1)
                    .map_err(|e| failed(format!("pcurve: {e}")))?;
                let [u, v] = self.clamp(
                    [d[0].x.value() + shift[0], d[0].y.value() + shift[1]],
                    slack,
                )?;
                let dv = d[1].y.value();
                Ok(self.inner(u, v)?.map(|x| x * dv))
            })?;
            for (s, p) in acc.iter_mut().zip(part) {
                *s += p;
            }
        }
        Ok(acc)
    }
}

/// The cut term of a face whose loops turn (spec E3-05, "The cut term"): the `+1` and `-1` loops are joined by a
/// segment at one `u`, there and back. The two passes sit a period apart in `F`'s extension, so they do not
/// cancel: they leave `integral F(u1, v) dv` from the `+1` loop's `v` to the `-1` loop's, the same whatever the
/// path (the seamed face's closing side). Zero without a turning loop; `Failed` unless there are exactly two,
/// turning once in `u` in opposite senses.
fn cut_term(integrator: &FaceIntegrator, id: FaceId, f: &Face) -> Result<Sums, Error> {
    let mut turning = Vec::new();
    for l in &f.loops {
        let t = crate::query::turns(integrator.brep, *l)?;
        if t != [0, 0] {
            turning.push((*l, t));
        }
    }
    let mut out = [0.0; COMPONENTS];
    if turning.is_empty() {
        return Ok(out);
    }
    let pair = match turning[..] {
        [(a, [1, 0]), (b, [-1, 0])] | [(b, [-1, 0]), (a, [1, 0])] => Some((a, b)),
        _ => None,
    };
    let (Some((up, down)), None) = (pair, integrator.period[1]) else {
        return Err(failed(format!(
            "face {}: its turning loops {:?} are not two that turn once in u, in opposite senses",
            id.index(),
            turning.iter().map(|(_, t)| *t).collect::<Vec<_>>()
        )));
    };
    let v_of = |l: LoopId| -> Result<f64, Error> {
        let t = integrator.brep.trim(integrator.brep.loop_(l).trims[0]);
        let q = integrator
            .brep
            .curve2d(t.curve)
            .evaluate(t.domain.0)
            .map_err(|e| failed(format!("pcurve: {e}")))?;
        Ok(q.y.value() + integrator.loop_shift(l)?[1])
    };
    let (va, vb) = (v_of(up)?, v_of(down)?);
    let (lo, hi) = (va.min(vb), va.max(vb));
    let mut breaks = vec![lo];
    breaks.extend(
        integrator.knots[1]
            .iter()
            .copied()
            .filter(|k| *k > lo && *k < hi),
    );
    breaks.push(hi);
    let rule = rule_for((3 * integrator.degrees.1).div_ceil(2) + EXTRA_POINTS);
    let end = integrator.domain[0].1;
    for w in breaks.windows(2) {
        let part = quad(w[0], w[1], rule, |v| integrator.inner_in_domain(end, v))?;
        for (o, x) in out.iter_mut().zip(part) {
            *o += x * (vb - va).signum();
        }
    }
    Ok(out)
}

/// The face's contributions: area, volume, moments, vector area (the first `COMPONENTS - 1` entries of
/// `Sums`; the last is the plain `(u, v)` area, checked here and then zero).
fn face_sums(brep: &Brep, id: FaceId) -> Result<Sums, Error> {
    let f = brep.face(id);
    let sigma = if f.reversed { -1.0 } else { 1.0 };
    let integrator = FaceIntegrator::new(brep, f)?;
    let mut raw = cut_term(&integrator, id, f)?;
    for l in &f.loops {
        let shift = integrator.loop_shift(*l)?;
        for t in &brep.loop_(*l).trims {
            for (r, x) in raw.iter_mut().zip(integrator.trim(*t, shift)?) {
                *r += x;
            }
        }
    }
    // The loops run counter-clockwise (outer) on a face that is not reversed and clockwise on a reversed one
    // (spec E3-05, Inputs), so `sigma` times their signed `(u, v)` area is the positive area of the domain.
    let uv_area = sigma * raw[8];
    if uv_area.is_nan() || uv_area <= 0.0 {
        return Err(failed(format!(
            "face {}: its loops enclose a (u, v) area of {uv_area}, not positive: the loops run the wrong way for reversed = {}",
            id.index(),
            f.reversed
        )));
    }
    raw[0] *= sigma;
    raw[8] = 0.0;
    Ok(raw)
}

/// Area, volume, centroid and closure of `solid`, over every face of every shell (spec E3-05 Algorithm 4).
///
/// `Failed` when a face's loops do not enclose a positive `(u, v)` area (the loop-orientation precondition of
/// the spec), when a loop leaves the domain of an open surface direction (a closed direction is extended by
/// whole periods), when a curve or surface cannot be evaluated, or when the volume is not positive.
pub fn properties(brep: &Brep, solid: SolidId) -> Result<MassProperties, Error> {
    let mut sum = [0.0; COMPONENTS];
    for shell in &brep.solid(solid).shells {
        for face in &brep.shell(*shell).faces {
            for (s, x) in sum.iter_mut().zip(face_sums(brep, *face)?) {
                *s += x;
            }
        }
    }
    let (area, volume) = (sum[0], sum[1]);
    if volume.is_nan() || volume <= 0.0 || area.is_nan() || area <= 0.0 {
        return Err(failed(format!(
            "area {area} and volume {volume} are not both positive"
        )));
    }
    Ok(MassProperties {
        area: Area::new(area),
        volume: Volume::new(volume),
        centroid: Point3 {
            x: Length::new(sum[2] / volume),
            y: Length::new(sum[3] / volume),
            z: Length::new(sum[4] / volume),
        },
        closure: Ratio::new(norm([sum[5], sum[6], sum[7]]) / area),
    })
}

/// The area of one face: its own term of [`properties`]'s area, by the same Gauss-Green integral (spec E3-05,
/// Algorithm 4). For a tagged face (an optical face, a datum) whose area a caller checks against a formula.
///
/// # Errors
/// As [`properties`], for this face: `Failed` when its loops do not enclose a positive `(u, v)` area, leave an
/// open direction's domain, or a curve or the surface cannot be evaluated.
pub fn face_area(brep: &Brep, face: FaceId) -> Result<Area, Error> {
    Ok(Area::new(face_sums(brep, face)?[0]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BrepBuilder, FaceId, LoopKind, NoChecker, TrimInput};
    use rumi_core::tolerance::DistTol;
    use rumi_core::tolerance::{BREP_DEFAULT, MASS_OCCT_REL, NURBS_ORACLE};
    use rumi_core::units::{Length, Point2, Ratio, Vector3};
    use rumi_nurbs::{
        Curve2D, Curve3D, Frame, Surface, circle_arc_2d, circle_arc_3d, cylinder_patch,
        sphere_patch,
    };
    use std::f64::consts::{PI, TAU};

    fn pt3(x: f64, y: f64, z: f64) -> Point3 {
        Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        }
    }

    #[test]
    fn legendre_nodes_match_the_table() {
        // paper: Abramowitz and Stegun 25.4, Table 25.4: abscissas and weights of the orders 2 to 5
        let table: [(usize, &[(f64, f64)]); 4] = [
            (2, &[(0.577_350_269_189_625_8, 1.0)]),
            (
                3,
                &[
                    (0.0, 0.888_888_888_888_889),
                    (0.774_596_669_241_483_4, 0.555_555_555_555_555_6),
                ],
            ),
            (
                4,
                &[
                    (0.339_981_043_584_856_3, 0.652_145_154_862_546_1),
                    (0.861_136_311_594_052_6, 0.347_854_845_137_453_9),
                ],
            ),
            (
                5,
                &[
                    (0.0, 0.568_888_888_888_888_9),
                    (0.538_469_310_105_683_1, 0.478_628_670_499_366_5),
                    (0.906_179_845_938_664, 0.236_926_885_056_189_1),
                ],
            ),
        ];
        let tol = NURBS_ORACLE.ratio().value();
        for (n, rows) in table {
            let full: Vec<(f64, f64)> = nodes(n).collect();
            assert_eq!(full.len(), n, "order {n}");
            for (x, w) in rows {
                for sign in [1.0, -1.0] {
                    if *x == 0.0 && sign < 0.0 {
                        continue;
                    }
                    assert!(
                        full.iter()
                            .any(|(a, b)| (a - sign * x).abs() <= tol && (b - w).abs() <= tol),
                        "order {n}: ({}, {w}) missing from {full:?}",
                        sign * x
                    );
                }
            }
        }
        // Every tabulated order integrates x^k exactly for k <= 2n - 1 (A&S 25.4).
        for n in [2, 3, 4, 5, 6, 7, 8, 9, 10, 12, 16, 20, 24, 32, 40, 48, 64] {
            assert_eq!(tabulated(n), n);
            for k in 0..2 * n {
                let got: f64 = nodes(n).map(|(x, w)| w * x.powi(k as i32)).sum();
                let want = if k % 2 == 1 {
                    0.0
                } else {
                    2.0 / (k as f64 + 1.0)
                };
                assert!(
                    (got - want).abs() <= tol,
                    "order {n}, x^{k}: {got} vs {want}"
                );
            }
        }
        // The next tabulated order at or above n.
        assert_eq!(tabulated(1), 2);
        assert_eq!(tabulated(11), 12);
        assert_eq!(tabulated(13), 16);
        assert_eq!(tabulated(33), 40);
        assert_eq!(tabulated(65), 64);
    }

    /// A piece of a loop in `(u, v)`.
    enum Piece {
        Seg([f64; 2], [f64; 2]),
        /// A full circle about `c`, counter-clockwise from angle 0.
        Circle([f64; 2], f64),
    }

    /// A 3D curve on a surface through `pts`, four points of a piece at 0, 1/3, 2/3 and 1 of its way: a
    /// straight line from the first to the last when they are collinear or coincide, else the circle through
    /// the first three, from the first point to the last (a full circle when they meet).
    fn on_surface(pts: [Point3; 4]) -> Curve3D {
        let v = |p: Point3| [p.x.value(), p.y.value(), p.z.value()];
        let sub = |a: [f64; 3], b: [f64; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
        let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let cross = |a: [f64; 3], b: [f64; 3]| {
            [
                a[1] * b[2] - a[2] * b[1],
                a[2] * b[0] - a[0] * b[2],
                a[0] * b[1] - a[1] * b[0],
            ]
        };
        let len = |a: [f64; 3]| dot(a, a).sqrt();
        let vec3 = |a: [f64; 3]| Vector3 {
            x: Length::new(a[0]),
            y: Length::new(a[1]),
            z: Length::new(a[2]),
        };
        let p = Param::new;
        let [p0, p1, p2, p3] = pts.map(v);
        let (a, b) = (sub(p1, p0), sub(p2, p0));
        let n = cross(a, b);
        let near = BREP_DEFAULT.length().value();
        let closed = len(sub(p3, p0)) <= near;
        let straight = len(n) <= NURBS_ORACLE.ratio().value() * len(a) * len(b);
        if straight || (closed && len(a) <= near && len(b) <= near) {
            let k = [0., 0., 1., 1.].map(p).to_vec();
            return Curve3D::new(1, k, vec![pts[0], pts[3]], None).unwrap();
        }
        // The circle's centre, then the sweep from the first point to the last.
        let (aa, bb) = (dot(a, a), dot(b, b));
        let w = cross(
            [
                aa * b[0] - bb * a[0],
                aa * b[1] - bb * a[1],
                aa * b[2] - bb * a[2],
            ],
            n,
        );
        let k = 2.0 * dot(n, n);
        let c = [p0[0] + w[0] / k, p0[1] + w[1] / k, p0[2] + w[2] / k];
        let (x, e) = (sub(p0, c), sub(p3, c));
        let z = n.map(|t| t / len(n));
        let y = cross(z, x);
        let sweep = if closed {
            TAU
        } else {
            dot(e, y).atan2(dot(e, x)).rem_euclid(TAU)
        };
        let frame = Frame {
            origin: pt3(c[0], c[1], c[2]),
            x_axis: vec3(x),
            z_axis: vec3(z),
        };
        circle_arc_3d(&frame, Length::new(len(x)), p(0.), p(sweep)).unwrap()
    }

    /// A face on `surf` whose loop is `pieces` in order. Each trim has its own edge, whose 3D curve lies on
    /// the surface along the piece (`on_surface`); mass properties read the pcurves only.
    fn add_face(b: &mut BrepBuilder, surf: Surface, reversed: bool, pieces: &[Piece]) -> FaceId {
        add_face_loops(b, surf, reversed, &[pieces])
    }

    /// `add_face` with several loops, the first `Outer`, the rest `Inner`.
    fn add_face_loops(
        b: &mut BrepBuilder,
        surf: Surface,
        reversed: bool,
        loops: &[&[Piece]],
    ) -> FaceId {
        let p = Param::new;
        // A point of a closed surface, from a (u, v) that may be a whole period outside the domain.
        let ((u0, u1), _) = surf.domains();
        let at = |uv: [f64; 2]| {
            let u = if (u0.value()..=u1.value()).contains(&uv[0]) {
                uv[0]
            } else {
                u0.value() + (uv[0] - u0.value()).rem_euclid(u1.value() - u0.value())
            };
            let ((_, _), (v0, v1)) = surf.domains();
            let v = if (v0.value()..=v1.value()).contains(&uv[1]) {
                uv[1]
            } else {
                v0.value() + (uv[1] - v0.value()).rem_euclid(v1.value() - v0.value())
            };
            surf.evaluate(p(u), p(v)).unwrap()
        };
        let sid = b.add_surface(surf.clone());
        let mut ids = Vec::new();
        for (k, pieces) in loops.iter().enumerate() {
            let starts: Vec<_> = pieces
                .iter()
                .map(|pc| match pc {
                    Piece::Seg(a, _) => *a,
                    Piece::Circle(c, r) => [c[0] + r, c[1]],
                })
                .collect();
            let vs: Vec<_> = starts.iter().map(|s| b.add_vertex(at(*s))).collect();
            let mut trims = Vec::new();
            for (i, pc) in pieces.iter().enumerate() {
                let (v0, v1) = (vs[i], vs[(i + 1) % vs.len()]);
                let path = |t: f64| match pc {
                    Piece::Seg(a, z) => [a[0] + (z[0] - a[0]) * t, a[1] + (z[1] - a[1]) * t],
                    Piece::Circle(c, r) => [c[0] + r * (TAU * t).cos(), c[1] + r * (TAU * t).sin()],
                };
                let curve3 = on_surface([0., 1. / 3., 2. / 3., 1.].map(|t| at(path(t))));
                let domain3 = curve3.domain();
                let c3 = b.add_curve3d(curve3);
                let e = b.add_edge(c3, domain3, [v0, v1]);
                let q = |v: [f64; 2]| Point2 {
                    x: Length::new(v[0]),
                    y: Length::new(v[1]),
                };
                let (c2, domain) = match pc {
                    Piece::Seg(a, z) => (
                        Curve2D::new(
                            1,
                            [0., 0., 1., 1.].map(p).to_vec(),
                            vec![q(*a), q(*z)],
                            None,
                        )
                        .unwrap(),
                        (p(0.), p(1.)),
                    ),
                    Piece::Circle(c, r) => (
                        circle_arc_2d(q(*c), Length::new(*r), p(0.), p(TAU)).unwrap(),
                        (p(0.), p(TAU)),
                    ),
                };
                let curve = b.add_curve2d(c2);
                trims.push(b.add_trim(TrimInput {
                    edge: Some(e),
                    vertices: [v0, v1],
                    reversed: false,
                    kind: None,
                    curve,
                    domain,
                }));
            }
            let kind = if k == 0 {
                LoopKind::Outer
            } else {
                LoopKind::Inner
            };
            ids.push(b.add_loop(kind, trims));
        }
        b.add_face(sid, reversed, ids, None)
    }

    /// The planar quad `o + u a + v b`, `u`, `v` in `[0, 1]`, as a face with outward normal `a x b`. With
    /// `reversed` the surface is built with the axes swapped (its own normal inward), the face reversed, and
    /// its loop clockwise in `(u, v)`.
    fn quad(bd: &mut BrepBuilder, o: [f64; 3], a: [f64; 3], b: [f64; 3], reversed: bool) -> FaceId {
        quad_with(bd, o, a, b, reversed, reversed)
    }

    /// `quad` with the axis swap and the face flag chosen apart, so a test can build the wrong pairing.
    fn quad_with(
        bd: &mut BrepBuilder,
        o: [f64; 3],
        a: [f64; 3],
        b: [f64; 3],
        swap: bool,
        reversed: bool,
    ) -> FaceId {
        let (a, b) = if swap { (b, a) } else { (a, b) };
        let corner = |s: f64, t: f64| {
            pt3(
                o[0] + s * a[0] + t * b[0],
                o[1] + s * a[1] + t * b[1],
                o[2] + s * a[2] + t * b[2],
            )
        };
        let p = Param::new;
        let surf = Surface::new(
            1,
            1,
            [0., 0., 1., 1.].map(p).to_vec(),
            [0., 0., 1., 1.].map(p).to_vec(),
            vec![
                vec![corner(0., 0.), corner(0., 1.)],
                vec![corner(1., 0.), corner(1., 1.)],
            ],
            None,
        )
        .unwrap();
        let ccw = [[0., 0.], [1., 0.], [1., 1.], [0., 1.]];
        let mut loop_pts = ccw.to_vec();
        if swap {
            // The swapped axes mirror (u, v), so the physical counter-clockwise order runs clockwise in (u, v).
            loop_pts = vec![[0., 0.], [0., 1.], [1., 1.], [1., 0.]];
        }
        let pieces: Vec<Piece> = (0..4)
            .map(|i| Piece::Seg(loop_pts[i], loop_pts[(i + 1) % 4]))
            .collect();
        add_face(bd, surf, reversed, &pieces)
    }

    /// The box with corner `o` and edge lengths `d`, six faces, outward normals.
    fn box_solid(o: [f64; 3], d: [f64; 3], reversed: bool) -> (Brep, SolidId) {
        let mut b = BrepBuilder::new(NoChecker);
        let at = |k: [f64; 3]| [o[0] + k[0] * d[0], o[1] + k[1] * d[1], o[2] + k[2] * d[2]];
        let (x, y, z) = ([d[0], 0., 0.], [0., d[1], 0.], [0., 0., d[2]]);
        let faces = vec![
            quad(&mut b, at([0., 0., 0.]), y, x, reversed),
            quad(&mut b, at([0., 0., 1.]), x, y, reversed),
            quad(&mut b, at([0., 0., 0.]), z, y, reversed),
            quad(&mut b, at([1., 0., 0.]), y, z, reversed),
            quad(&mut b, at([0., 0., 0.]), x, z, reversed),
            quad(&mut b, at([0., 1., 0.]), z, x, reversed),
        ];
        let sh = b.add_shell(faces, 0);
        let s = b.add_solid(vec![sh]);
        (b.build().unwrap(), s)
    }

    /// A cylinder of radius `r` and height `h` about the vertical axis through `(cx, cy)`, base at `z0`.
    fn cylinder_solid(c: [f64; 2], r: f64, z0: f64, h: f64) -> (Brep, SolidId) {
        cylinder_solid_from(c, r, z0, h, false)
    }

    /// `cylinder_solid`, with the side loop's first pcurve point on the `u` domain end `TAU` when `from_end`.
    fn cylinder_solid_from(
        c: [f64; 2],
        r: f64,
        z0: f64,
        h: f64,
        from_end: bool,
    ) -> (Brep, SolidId) {
        cylinder_solid_at(c, r, z0, h, from_end, 0.0)
    }

    /// `cylinder_solid_from`, with the side loop's `u` range `[u_start, u_start + TAU]` (a whole period, anywhere).
    fn cylinder_solid_at(
        c: [f64; 2],
        r: f64,
        z0: f64,
        h: f64,
        from_end: bool,
        u_start: f64,
    ) -> (Brep, SolidId) {
        let mut b = BrepBuilder::new(NoChecker);
        let p = Param::new;
        let frame = Frame {
            origin: pt3(c[0], c[1], z0),
            x_axis: Vector3 {
                x: Length::new(1.),
                y: Length::new(0.),
                z: Length::new(0.),
            },
            z_axis: Vector3 {
                x: Length::new(0.),
                y: Length::new(0.),
                z: Length::new(1.),
            },
        };
        let side = cylinder_patch(
            &frame,
            Length::new(r),
            (p(0.), p(TAU)),
            (Length::new(z0), Length::new(z0 + h)),
        )
        .unwrap();
        let (z1, t, s0) = (z0 + h, u_start + TAU, u_start);
        let mut loop_pieces = vec![
            Piece::Seg([s0, z0], [t, z0]),
            Piece::Seg([t, z0], [t, z1]),
            Piece::Seg([t, z1], [s0, z1]),
            Piece::Seg([s0, z1], [s0, z0]),
        ];
        if from_end {
            // Start at (TAU, z0): the same loop, rotated by one piece.
            loop_pieces.rotate_left(1);
        }
        let side = add_face(&mut b, side, false, &loop_pieces);
        let faces = vec![
            side,
            cap_face(&mut b, c, r, z1, true),
            cap_face(&mut b, c, r, z0, false),
        ];
        let sh = b.add_shell(faces, 0);
        let s = b.add_solid(vec![sh]);
        (b.build().unwrap(), s)
    }

    /// A cylinder cap: the bilinear square of side 2r about `c` at height `z`, with a circle pcurve; `up` picks
    /// the normal.
    fn cap_face(b: &mut BrepBuilder, c: [f64; 2], r: f64, z: f64, up: bool) -> FaceId {
        let p = Param::new;
        let o = pt3(c[0] - r, c[1] - r, z);
        let (ex, ey) = (pt3(c[0] + r, c[1] - r, z), pt3(c[0] - r, c[1] + r, z));
        let far = pt3(c[0] + r, c[1] + r, z);
        // `up`: S_u = +x, S_v = +y, normal +z; else the axes swap and the normal is -z.
        let net = if up {
            vec![vec![o, ey], vec![ex, far]]
        } else {
            vec![vec![o, ex], vec![ey, far]]
        };
        let s = Surface::new(
            1,
            1,
            [0., 0., 1., 1.].map(p).to_vec(),
            [0., 0., 1., 1.].map(p).to_vec(),
            net,
            None,
        )
        .unwrap();
        add_face(b, s, false, &[Piece::Circle([0.5, 0.5], 0.5)])
    }

    /// `cylinder_solid` with the side surface's `u` and `v` swapped: `u` the height, `v` the angle, so it is
    /// closed in `v`, its normal points inward (the face is reversed) and its loop runs clockwise in `(u, v)`
    /// over `v` in `[v_start, v_start + TAU]`.
    fn cylinder_solid_closed_in_v(
        c: [f64; 2],
        r: f64,
        z0: f64,
        h: f64,
        v_start: f64,
    ) -> (Brep, SolidId) {
        let mut b = BrepBuilder::new(NoChecker);
        let p = Param::new;
        // A full circle, four quarter arcs: knots, points and weights as `rumi_nurbs::circle_arc_2d` makes them.
        let w = std::f64::consts::FRAC_1_SQRT_2;
        let mut ring = Vec::new();
        for k in 0..4 {
            let a = k as f64 * PI / 2.0;
            ring.push((a.cos(), a.sin(), 1.0));
            let m = a + PI / 4.0;
            ring.push((m.cos() / w, m.sin() / w, w));
        }
        ring.push((1.0, 0.0, 1.0));
        let mut kv = vec![0.0; 3];
        for k in 1..4 {
            kv.extend([k as f64 * PI / 2.0; 2]);
        }
        kv.extend([TAU; 3]);
        let z = [z0, z0 + h];
        let net = z
            .iter()
            .map(|&zz| {
                ring.iter()
                    .map(|&(x, y, _)| pt3(c[0] + r * x, c[1] + r * y, zz))
                    .collect()
            })
            .collect();
        let weights = z
            .iter()
            .map(|_| ring.iter().map(|&(_, _, w)| Ratio::new(w)).collect())
            .collect();
        let side = Surface::new(
            1,
            2,
            [z0, z0, z0 + h, z0 + h].map(p).to_vec(),
            kv.iter().map(|&k| p(k)).collect(),
            net,
            Some(weights),
        )
        .unwrap();
        let (z1, s0, t) = (z0 + h, v_start, v_start + TAU);
        let side = add_face(
            &mut b,
            side,
            true,
            &[
                Piece::Seg([z0, s0], [z0, t]),
                Piece::Seg([z0, t], [z1, t]),
                Piece::Seg([z1, t], [z1, s0]),
                Piece::Seg([z1, s0], [z0, s0]),
            ],
        );
        let faces = vec![
            side,
            cap_face(&mut b, c, r, z1, true),
            cap_face(&mut b, c, r, z0, false),
        ];
        let sh = b.add_shell(faces, 0);
        let s = b.add_solid(vec![sh]);
        (b.build().unwrap(), s)
    }

    fn near(got: f64, want: f64) -> bool {
        (got - want).abs() <= MASS_OCCT_REL.ratio().value() * want.abs().max(1.0)
    }

    fn assert_mass(m: &MassProperties, area: f64, volume: f64, centroid: [f64; 3]) {
        let c = [m.centroid.x, m.centroid.y, m.centroid.z].map(|l| l.value());
        assert!(
            near(m.area.value(), area),
            "area {} vs {area}",
            m.area.value()
        );
        assert!(
            near(m.volume.value(), volume),
            "volume {} vs {volume}",
            m.volume.value()
        );
        for k in 0..3 {
            assert!(near(c[k], centroid[k]), "centroid {c:?} vs {centroid:?}");
        }
        assert!(
            m.closure.value() <= MASS_OCCT_REL.ratio().value(),
            "closure {}",
            m.closure.value()
        );
    }

    #[test]
    fn box_and_cylinder_match_closed_form() {
        // closed-form: a box a x b x c has area 2(ab + bc + ca), volume abc, centroid at its middle; a cylinder
        // of radius r and height h has area 2 pi r (r + h), volume pi r^2 h, centroid at mid-height
        let (b, s) = box_solid([1., 2., 3.], [10., 20., 30.], false);
        assert_mass(&properties(&b, s).unwrap(), 2200., 6000., [6., 12., 18.]);
        let (b, s) = cylinder_solid([1., -1.], 5., 2., 12.);
        assert_mass(
            &properties(&b, s).unwrap(),
            2. * PI * 5. * 17.,
            PI * 25. * 12.,
            [1., -1., 8.],
        );
    }

    /// Given a box 10 x 20 x 30 and a cylinder of radius 5 and height 12; when each face's area is read; then
    /// the box's faces are its three rectangles twice, the cylinder's its wall and two discs, and they sum to
    /// the solid's area.
    #[test]
    fn face_areas_match_closed_form() {
        // closed-form: a rectangle a x b has area ab; a cylinder wall 2 pi r h, a disc pi r^2
        let (b, s) = box_solid([1., 2., 3.], [10., 20., 30.], false);
        let faces = b.shell(b.solid(s).shells[0]).faces.clone();
        let areas: Vec<f64> = faces
            .iter()
            .map(|f| face_area(&b, *f).unwrap().value())
            .collect();
        for (got, want) in areas.iter().zip([200., 200., 600., 600., 300., 300.]) {
            assert!(near(*got, want), "box face area {got} vs {want}");
        }
        let (b, s) = cylinder_solid([1., -1.], 5., 2., 12.);
        let faces = b.shell(b.solid(s).shells[0]).faces.clone();
        let mut areas: Vec<f64> = faces
            .iter()
            .map(|f| face_area(&b, *f).unwrap().value())
            .collect();
        let total: f64 = areas.iter().sum();
        assert!(near(total, properties(&b, s).unwrap().area.value()));
        areas.sort_by(f64::total_cmp);
        for (got, want) in areas.iter().zip([PI * 25., PI * 25., 2. * PI * 5. * 12.]) {
            assert!(near(*got, want), "cylinder face area {got} vs {want}");
        }
    }

    /// Given a box and a cylinder; when each face's box is taken (`query::face_bbox`); then a box face's box is its
    /// rectangle and the cylinder wall's is `[c - r, c + r]` across and `[0, h]` along the axis.
    /// oracle: closed-form (the box and the cylinder's extents, row `step-faces`)
    #[test]
    fn face_boxes_match_closed_form() {
        let close = |got: Point3, want: [f64; 3]| {
            let g = [got.x, got.y, got.z].map(|l| l.value());
            (0..3).all(|k| {
                (g[k] - want[k]).abs() <= NURBS_ORACLE.ratio().value() * want[k].abs().max(1.0)
            })
        };
        let (b, s) = box_solid([1., 2., 3.], [10., 20., 30.], false);
        let faces = b.shell(b.solid(s).shells[0]).faces.clone();
        // Faces 0 and 1 are the bottom (z = 3) and top (z = 33) rectangles.
        for (face, z) in [(faces[0], 3.), (faces[1], 33.)] {
            let (lo, hi) = crate::query::face_bbox(&b, face).unwrap();
            assert!(
                close(lo, [1., 2., z]) && close(hi, [11., 22., z]),
                "{lo:?} {hi:?}"
            );
        }
        // Base at z0 = 0: the fixture's frame origin is at z0 and its heights run over [z0, z0 + h] from it.
        let (b, s) = cylinder_solid([1., -1.], 5., 0., 12.);
        let faces = b.shell(b.solid(s).shells[0]).faces.clone();
        // The fixture builds the wall first, then the two caps (`cylinder_solid_at`); its wall is a NURBS patch
        // (`cylinder_patch`) with no analytic tag, so it is picked by that order, not by an area compare.
        let wall = faces[0];
        let (lo, hi) = crate::query::face_bbox(&b, wall).unwrap();
        assert!(
            close(lo, [-4., -6., 0.]) && close(hi, [6., 4., 12.]),
            "{lo:?} {hi:?}"
        );
    }

    /// A whole sphere of radius `r` about `c`: one face, seam and poles, the loop counter-clockwise in `(u, v)`.
    fn sphere_solid(c: [f64; 3], r: f64) -> (Brep, SolidId) {
        let mut b = BrepBuilder::new(NoChecker);
        let p = Param::new;
        let v3 = |x, y, z| Vector3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        };
        let frame = Frame {
            origin: pt3(c[0], c[1], c[2]),
            x_axis: v3(1., 0., 0.),
            z_axis: v3(0., 0., 1.),
        };
        let h = std::f64::consts::FRAC_PI_2;
        let surf = sphere_patch(&frame, Length::new(r), (p(0.), p(TAU)), (p(-h), p(h))).unwrap();
        let f = add_face(
            &mut b,
            surf,
            false,
            &[
                Piece::Seg([0., -h], [TAU, -h]),
                Piece::Seg([TAU, -h], [TAU, h]),
                Piece::Seg([TAU, h], [0., h]),
                Piece::Seg([0., h], [0., -h]),
            ],
        );
        let sh = b.add_shell(vec![f], 0);
        let s = b.add_solid(vec![sh]);
        (b.build().unwrap(), s)
    }

    /// A cylinder side of radius 5 and height 12 about the vertical axis, its loops the given pieces in `(u, v)`.
    fn seam_free_side(loops: &[&[Piece]]) -> (Brep, SolidId) {
        let mut b = BrepBuilder::new(NoChecker);
        let p = Param::new;
        let v3 = |x, y, z| Vector3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        };
        let frame = Frame {
            origin: pt3(0., 0., 0.),
            x_axis: v3(1., 0., 0.),
            z_axis: v3(0., 0., 1.),
        };
        let side = cylinder_patch(
            &frame,
            Length::new(5.),
            (p(0.), p(TAU)),
            (Length::new(0.), Length::new(12.)),
        )
        .unwrap();
        let f = add_face_loops(&mut b, side, false, loops);
        let sh = b.add_shell(vec![f], 0);
        let s = b.add_solid(vec![sh]);
        (b.build().unwrap(), s)
    }

    #[test]
    fn a_seam_free_cylinder_matches_closed_form() {
        // closed-form: the side of a cylinder of radius 5 and height 12 as two rims and no seam has area
        // 2 pi r h, the seamed face's, though the rims start at different u
        let (bottom, top) = (
            [Piece::Seg([0.5, 0.], [0.5 + TAU, 0.])],
            [Piece::Seg([2.0 + TAU, 12.], [2.0, 12.])],
        );
        let (b, s) = seam_free_side(&[&bottom, &top]);
        let face = b.solids()[0].shells[0];
        let face = b.shell(face).faces[0];
        let sums = face_sums(&b, face).unwrap();
        let want = TAU * 5. * 12.;
        assert!(near(sums[0], want), "area {} vs {want}", sums[0]);
        let _ = s;
    }

    #[test]
    fn turning_loops_that_do_not_pair_are_failed() {
        // a face with one turning loop, three, or two that turn the same way is Failed, naming the face
        let up = |z| [Piece::Seg([0., z], [TAU, z])];
        let down = |z| [Piece::Seg([TAU, z], [0., z])];
        let (a, b, c) = (up(0.), up(6.), up(12.));
        let (d, e) = (down(6.), down(12.));
        for loops in [
            vec![&a[..]],
            vec![&a[..], &b[..], &e[..]],
            vec![&a[..], &b[..]],
            vec![&a[..], &d[..], &c[..]],
        ] {
            let (br, s) = seam_free_side(&loops);
            let err = properties(&br, s).unwrap_err();
            assert!(
                matches!(&err, Error::Failed { what: "brep mass", detail } if detail.contains("turning loops")),
                "{err:?}"
            );
        }
    }

    #[test]
    fn sphere_matches_closed_form() {
        // closed-form: area 4 pi r^2, volume 4 pi r^3 / 3, centroid at the centre
        let (b, s) = sphere_solid([1., 2., 3.], 10.);
        let m = properties(&b, s).unwrap();
        println!("sphere: {m:?}");
        assert_mass(&m, 400. * PI, 4000. * PI / 3., [1., 2., 3.]);
    }

    #[test]
    fn reversed_faces_give_the_same_properties() {
        // metamorphic: building every face with swapped axes, reversed, and clockwise loops changes nothing
        let (b, s) = box_solid([1., 2., 3.], [10., 20., 30.], true);
        assert_mass(&properties(&b, s).unwrap(), 2200., 6000., [6., 12., 18.]);
    }

    #[test]
    fn a_loop_overshooting_between_the_widening_samples_integrates_within_its_widened_trim_tolerance()
     {
        // oracle: closed-form (the unit square of the plane z = 0 has area 1; its bottom edge, the cubic
        // y = -3 s (1 - s)^2 c at x = s, dips 4c/9 = 1.78e-3 mm below the domain at s = 1/3, between the
        // eighths a sparse sample reads, over the 1e-3 default and under the 2e-3 ceiling; the dip adds c/4)
        const C: f64 = 4.0e-3;
        let p = Param::new;
        let mut b = BrepBuilder::new(NoChecker).with_ceiling(DistTol::new(Length::new(2.0e-3)));
        let surf = Surface::new(
            1,
            1,
            [0., 0., 1., 1.].map(p).to_vec(),
            [0., 0., 1., 1.].map(p).to_vec(),
            vec![
                vec![pt3(0., 0., 0.), pt3(0., 1., 0.)],
                vec![pt3(1., 0., 0.), pt3(1., 1., 0.)],
            ],
            None,
        )
        .unwrap();
        let sid = b.add_surface(surf);
        let q = |x: f64, y: f64| Point2 {
            x: Length::new(x),
            y: Length::new(y),
        };
        let corners = [[0., 0.], [1., 0.], [1., 1.], [0., 1.]];
        let vs: Vec<_> = corners
            .iter()
            .map(|c| b.add_vertex(pt3(c[0], c[1], 0.)))
            .collect();
        let mut trims = Vec::new();
        for i in 0..4 {
            let (a, z) = (corners[i], corners[(i + 1) % 4]);
            let (c3, c2) = if i == 0 {
                let k3 = [0., 0., 0., 0., 1., 1., 1., 1.].map(p).to_vec();
                let ys = [0.0, -C, 0.0, 0.0];
                let xs = [0.0, 1.0 / 3.0, 2.0 / 3.0, 1.0];
                (
                    Curve3D::new(
                        3,
                        k3.clone(),
                        (0..4).map(|j| pt3(xs[j], ys[j], 0.)).collect(),
                        None,
                    )
                    .unwrap(),
                    Curve2D::new(3, k3, (0..4).map(|j| q(xs[j], ys[j])).collect(), None).unwrap(),
                )
            } else {
                let k = [0., 0., 1., 1.].map(p).to_vec();
                (
                    Curve3D::new(
                        1,
                        k.clone(),
                        vec![pt3(a[0], a[1], 0.), pt3(z[0], z[1], 0.)],
                        None,
                    )
                    .unwrap(),
                    Curve2D::new(1, k, vec![q(a[0], a[1]), q(z[0], z[1])], None).unwrap(),
                )
            };
            let c3 = b.add_curve3d(c3);
            let e = b.add_edge(c3, (p(0.), p(1.)), [vs[i], vs[(i + 1) % 4]]);
            let c2 = b.add_curve2d(c2);
            trims.push(b.add_trim(TrimInput {
                edge: Some(e),
                vertices: [vs[i], vs[(i + 1) % 4]],
                reversed: false,
                kind: None,
                curve: c2,
                domain: (p(0.), p(1.)),
            }));
        }
        let l = b.add_loop(LoopKind::Outer, trims);
        let f = b.add_face(sid, false, vec![l], None);
        let brep = b.build().expect("under the ceiling");
        let area = face_sums(&brep, f).expect("the dip is within the widened tolerance")[0];
        let want = 1.0 + C / 4.0;
        assert!(
            (area - want).abs() <= MASS_OCCT_REL.ratio().value() * want,
            "area {area} vs the unit square plus the dip {want}"
        );
    }

    #[test]
    fn a_loop_starting_on_the_domain_end_is_shifted_by_its_box_middle() {
        // closed-form: a cylinder's side loop whose first pcurve point is on u1 = TAU is shifted by its (u, v)
        // box middle (PI, inside the domain), so it is integrated: area 2 pi r h + 2 pi r^2, volume pi r^2 h
        let (r, h) = (5., 12.);
        let (b, s) = cylinder_solid_from([0., 0.], r, 0., h, true);
        assert_mass(
            &properties(&b, s).unwrap(),
            TAU * r * h + TAU * r * r,
            PI * r * r * h,
            [0., 0., h / 2.],
        );
    }

    #[test]
    fn a_loop_across_or_shifted_by_whole_periods_gives_the_same_integral() {
        // closed-form: the cylinder's side loop over u in [u_start, u_start + TAU] for u_start = -PI (across the
        // domain start), 0, PI (across the end) and 5 TAU + 1 (whole periods away) all give the same
        // area 2 pi r h + 2 pi r^2 and volume pi r^2 h: F extends periodically, `F(u + kP) = F(u) + k F(u1)`
        let (r, h) = (5., 12.);
        for u_start in [-PI, 0.0, PI, 5.0 * TAU + 1.0] {
            let (b, s) = cylinder_solid_at([0., 0.], r, 0., h, false, u_start);
            assert_mass(
                &properties(&b, s).unwrap(),
                TAU * r * h + TAU * r * r,
                PI * r * r * h,
                [0., 0., h / 2.],
            );
        }
    }

    #[test]
    fn a_surface_closed_in_v_gives_the_closed_form() {
        // closed-form: a cylinder with u and v swapped (closed in v), its side loop over v in [v_start,
        // v_start + TAU] for v_start = 0, PI (across the v domain end) and 5 TAU + 1 (whole periods away), has
        // area 2 pi r h + 2 pi r^2 and volume pi r^2 h: the v wrap in `inner`, `lines` for axis 1 and `clamp`
        // skipping a closed v
        let (r, h) = (5., 12.);
        for v_start in [0.0, PI, 5.0 * TAU + 1.0] {
            let (b, s) = cylinder_solid_closed_in_v([0., 0.], r, 0., h, v_start);
            assert_mass(
                &properties(&b, s).unwrap(),
                TAU * r * h + TAU * r * r,
                PI * r * r * h,
                [0., 0., h / 2.],
            );
        }
    }

    #[test]
    fn loops_the_wrong_way_for_the_flag_are_failed() {
        // spec E3-05 Inputs: a face that is not reversed with a clockwise loop encloses a negative (u, v) area
        let mut b = BrepBuilder::new(NoChecker);
        let f = quad_with(&mut b, [0.; 3], [1., 0., 0.], [0., 1., 0.], true, false);
        let sh = b.add_shell(vec![f], 0);
        let s = b.add_solid(vec![sh]);
        let brep = b.build().unwrap();
        let e = properties(&brep, s).unwrap_err();
        assert!(
            matches!(&e, Error::Failed { what: "brep mass", detail } if detail.contains("not positive")),
            "{e:?}"
        );
    }

    #[test]
    fn translation_and_scale_move_the_properties() {
        // metamorphic: translating by d keeps area and volume and moves the centroid by d; scaling by 3 scales
        // area by 9, volume by 27 and the centroid about the origin by 3
        let (a, sa) = box_solid([0., 0., 0.], [10., 20., 30.], false);
        let (b, sb) = box_solid([4., -5., 6.], [10., 20., 30.], false);
        let (c, sc) = box_solid([0., 0., 0.], [30., 60., 90.], false);
        let (a, b, c) = (
            properties(&a, sa).unwrap(),
            properties(&b, sb).unwrap(),
            properties(&c, sc).unwrap(),
        );
        assert_mass(&b, a.area.value(), a.volume.value(), [9., 5., 21.]);
        assert_mass(
            &c,
            9. * a.area.value(),
            27. * a.volume.value(),
            [15., 30., 45.],
        );
    }
}
