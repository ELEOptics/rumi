//! The general material of ADR-0065: a 6 × 6 stiffness, an expansion tensor (a constant or a curve over
//! temperature) and a conductivity tensor, each in a material frame given as a triad in the part's frame.
//!
//! Voigt order `[xx, yy, zz, xy, yz, zx]` with engineering shear strains, as `elastic`. Everything a
//! solve needs is turned into the part's frame once per material ([`Prepared`], [`conductivity_in_part`]).

use rumi_core::tolerance::MATERIAL_TENSOR;
use rumi_core::{Conductivity, Cte, Ratio, Stress, Temperature};

use crate::Error;
use crate::elastic::ElasticMaterial;

/// A 3 × 3 matrix, row-major.
type M3 = [[f64; 3]; 3];
/// A 6 × 6 matrix, row-major, Voigt order.
type M6 = [[f64; 6]; 6];

/// The index pair of each Voigt entry.
const PAIRS: [[usize; 2]; 6] = [[0, 0], [1, 1], [2, 2], [0, 1], [1, 2], [2, 0]];

fn bad(detail: String) -> Error {
    Error::Material { detail }
}

/// A material frame (ADR-0065): an orthonormal right-handed triad, each axis a unit vector written in
/// the part's frame (the frame of the mesh's coordinates). A material's tensors are given along these
/// axes. The default is the part's own axes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MaterialFrame {
    /// The material's first axis, in the part's frame.
    pub x: [Ratio; 3],
    /// The material's second axis.
    pub y: [Ratio; 3],
    /// The material's third axis.
    pub z: [Ratio; 3],
}

impl Default for MaterialFrame {
    fn default() -> Self {
        Self::PART
    }
}

impl MaterialFrame {
    /// The part's own axes.
    pub const PART: Self = Self {
        x: [Ratio::new(1.0), Ratio::new(0.0), Ratio::new(0.0)],
        y: [Ratio::new(0.0), Ratio::new(1.0), Ratio::new(0.0)],
        z: [Ratio::new(0.0), Ratio::new(0.0), Ratio::new(1.0)],
    };

    /// `R`, the axes as columns: a tensor `A` given in this frame is `R A Rᵀ` in the part's frame.
    fn r(&self) -> M3 {
        let axes = [self.x, self.y, self.z];
        std::array::from_fn(|i| std::array::from_fn(|a| axes[a][i].value()))
    }

    /// Checks the triad: every component finite, every pair of axes orthonormal within
    /// `rumi_core::tolerance::MATERIAL_TENSOR`, and `(x × y) · z > 0`. [`Error::Material`] otherwise,
    /// naming what failed.
    pub fn check(&self) -> Result<(), Error> {
        let axes = [self.x, self.y, self.z].map(|a| a.map(Ratio::value));
        let names = ["x", "y", "z"];
        if axes.iter().flatten().any(|c| !c.is_finite()) {
            return Err(bad(format!(
                "the material frame {axes:?} has a component that is not finite"
            )));
        }
        let tol = MATERIAL_TENSOR.ratio().value();
        for a in 0..3 {
            for b in a..3 {
                let dot: f64 = (0..3).map(|i| axes[a][i] * axes[b][i]).sum();
                let want = if a == b { 1.0 } else { 0.0 };
                if (dot - want).abs() > tol {
                    return Err(bad(format!(
                        "the material frame is not orthonormal: {} · {} = {dot}, want {want} within {tol}",
                        names[a], names[b]
                    )));
                }
            }
        }
        let [x, y, z] = axes;
        let triple = (x[1] * y[2] - x[2] * y[1]) * z[0]
            + (x[2] * y[0] - x[0] * y[2]) * z[1]
            + (x[0] * y[1] - x[1] * y[0]) * z[2];
        if triple <= 0.0 {
            return Err(bad(format!(
                "the material frame is not right-handed: (x × y) · z = {triple}"
            )));
        }
        Ok(())
    }

    /// The stress `sigma` (Voigt `[xx, yy, zz, xy, yz, zx]`, in the part's frame, as
    /// [`crate::element_stress_general`] returns it) read along this frame's axes: `Rᵀ σ R`, same Voigt
    /// order. The frame is taken as given ([`MaterialFrame::check`] is the caller's).
    pub fn stress_in_frame(&self, sigma: [Stress; 6]) -> [Stress; 6] {
        let r = self.r();
        let s = tensor(sigma.map(Stress::value));
        // (Rᵀ σ R)_ab = Σ_ij R_ia σ_ij R_jb.
        PAIRS.map(|[a, b]| {
            let mut sum = 0.0;
            for (i, row) in s.iter().enumerate() {
                for (j, sij) in row.iter().enumerate() {
                    sum += r[i][a] * sij * r[j][b];
                }
            }
            Stress::new(sum)
        })
    }
}

/// The symmetric tensor of a Voigt vector whose shear entries are tensor components.
fn tensor(v: [f64; 6]) -> M3 {
    [[v[0], v[3], v[5]], [v[3], v[1], v[4]], [v[5], v[4], v[2]]]
}

/// `R A Rᵀ`.
fn turn(r: &M3, a: &M3) -> M3 {
    std::array::from_fn(|i| {
        std::array::from_fn(|j| {
            let mut sum = 0.0;
            for (p, row) in a.iter().enumerate() {
                for (q, apq) in row.iter().enumerate() {
                    sum += r[i][p] * apq * r[j][q];
                }
            }
            sum
        })
    })
}

/// The 6 × 6 stress transformation of `R` (Bond's matrix): `σ' = M σ` in Voigt order for `σ' = R σ Rᵀ`.
/// Row `I = (i, j)`, column `J = (a, b)`: `R_ia R_ja` for a normal column, `R_ia R_jb + R_ib R_ja` for a
/// shear one (the two tensor entries a Voigt shear stands for).
fn stress_transformation(r: &M3) -> M6 {
    std::array::from_fn(|row| {
        let [i, j] = PAIRS[row];
        std::array::from_fn(|col| {
            let [a, b] = PAIRS[col];
            if a == b {
                r[i][a] * r[j][a]
            } else {
                r[i][a] * r[j][b] + r[i][b] * r[j][a]
            }
        })
    })
}

/// The stiffness `c` (material frame) in the part's frame: `M C Mᵀ`. With engineering shear strains the
/// strain turns with `M⁻ᵀ` (the work `σ · ε` is the same number in both frames), so
/// `σ' = M σ = M C ε = M C Mᵀ ε'`.
fn turn_stiffness(r: &M3, c: &M6) -> M6 {
    let m = stress_transformation(r);
    let mc: M6 =
        std::array::from_fn(|i| std::array::from_fn(|j| (0..6).map(|k| m[i][k] * c[k][j]).sum()));
    std::array::from_fn(|i| std::array::from_fn(|j| (0..6).map(|k| mc[i][k] * m[j][k]).sum()))
}

/// Whether `a` is symmetric within `MATERIAL_TENSOR` of its largest entry; `Err` holds the worst pair.
fn symmetric<const N: usize>(a: &[[f64; N]; N]) -> Result<(), (usize, usize)> {
    let scale = a.iter().flatten().fold(0.0_f64, |m, v| m.max(v.abs()));
    let tol = MATERIAL_TENSOR.ratio().value() * scale;
    for (i, row) in a.iter().enumerate() {
        for (j, aij) in row.iter().enumerate().skip(i + 1) {
            if (aij - a[j][i]).abs() > tol {
                return Err((i, j));
            }
        }
    }
    Ok(())
}

/// `(a + aᵀ) / 2`.
fn symmetric_part<const N: usize>(a: &[[f64; N]; N]) -> [[f64; N]; N] {
    std::array::from_fn(|i| std::array::from_fn(|j| 0.5 * (a[i][j] + a[j][i])))
}

/// Whether the symmetric matrix `a` is positive definite: its Cholesky factorization has only positive
/// pivots. A sign test, no tolerance.
fn positive_definite<const N: usize>(a: &[[f64; N]; N]) -> bool {
    let mut l = [[0.0; N]; N];
    for i in 0..N {
        for j in 0..=i {
            let sum: f64 = (0..j).map(|k| l[i][k] * l[j][k]).sum();
            if i == j {
                let pivot = a[i][i] - sum;
                if pivot.is_nan() || pivot <= 0.0 {
                    return false;
                }
                l[i][i] = pivot.sqrt();
            } else {
                l[i][j] = (a[i][j] - sum) / l[j][j];
            }
        }
    }
    true
}

/// The inverse of a symmetric positive definite 3 × 3 matrix, by cofactors.
fn inverse3(a: &M3) -> M3 {
    let cof = |r: usize, c: usize| {
        let (r1, r2) = ((r + 1) % 3, (r + 2) % 3);
        let (c1, c2) = ((c + 1) % 3, (c + 2) % 3);
        a[r1][c1] * a[r2][c2] - a[r1][c2] * a[r2][c1]
    };
    let det = a[0][0] * cof(0, 0) + a[0][1] * cof(0, 1) + a[0][2] * cof(0, 2);
    std::array::from_fn(|i| std::array::from_fn(|j| cof(j, i) / det))
}

/// The nine engineering constants of an orthotropic solid, along its material axes 1, 2, 3
/// (`x`, `y`, `z` of its [`MaterialFrame`]). A convenience that builds a stiffness; the stiffness is the
/// contract (ADR-0065).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EngineeringConstants {
    /// Young's moduli `[E₁, E₂, E₃]`.
    pub e: [Stress; 3],
    /// Poisson's ratio `ν₁₂ = −ε₂ / ε₁` under a uniaxial stress along 1.
    pub nu12: Ratio,
    /// `ν₁₃ = −ε₃ / ε₁` under a uniaxial stress along 1.
    pub nu13: Ratio,
    /// `ν₂₃ = −ε₃ / ε₂` under a uniaxial stress along 2.
    pub nu23: Ratio,
    /// Shear modulus in the 1-2 plane (Voigt entry `xy`).
    pub g12: Stress,
    /// Shear modulus in the 2-3 plane (Voigt entry `yz`).
    pub g23: Stress,
    /// Shear modulus in the 3-1 plane (Voigt entry `zx`).
    pub g31: Stress,
}

impl EngineeringConstants {
    /// The stiffness, in the material frame: the inverse of the compliance
    /// `S₁₁ = 1/E₁`, `S₁₂ = −ν₁₂/E₁`, `S₁₃ = −ν₁₃/E₁`, `S₂₂ = 1/E₂`, `S₂₃ = −ν₂₃/E₂`, `S₃₃ = 1/E₃`
    /// (symmetric), with the shear moduli on the diagonal in the order `xy, yz, zx`. Constants that are
    /// not finite, a modulus that is not positive, or Poisson's ratios that make the compliance
    /// indefinite (no solid has them) are [`Error::Material`].
    pub fn stiffness(&self) -> Result<[[Stress; 6]; 6], Error> {
        let e = self.e.map(Stress::value);
        let g = [self.g12, self.g23, self.g31].map(Stress::value);
        let nu = [self.nu12, self.nu13, self.nu23].map(Ratio::value);
        if e.iter()
            .chain(&g)
            .any(|v| v.is_nan() || *v <= 0.0 || v.is_infinite())
            || nu.iter().any(|v| !v.is_finite())
        {
            return Err(bad(format!(
                "engineering constants E = {e:?}, G = {g:?}, ν = {nu:?}: each modulus must be finite \
                 and positive and each ratio finite"
            )));
        }
        let s: M3 = [
            [1.0 / e[0], -nu[0] / e[0], -nu[1] / e[0]],
            [-nu[0] / e[0], 1.0 / e[1], -nu[2] / e[1]],
            [-nu[1] / e[0], -nu[2] / e[1], 1.0 / e[2]],
        ];
        if !positive_definite(&s) {
            return Err(bad(format!(
                "engineering constants E = {e:?}, ν₁₂, ν₁₃, ν₂₃ = {nu:?} give a compliance that is not \
                 positive definite"
            )));
        }
        let c = inverse3(&s);
        let mut out = [[Stress::new(0.0); 6]; 6];
        for i in 0..3 {
            for j in 0..3 {
                // The inverse of a symmetric matrix, symmetric to the last bit.
                out[i][j] = Stress::new(0.5 * (c[i][j] + c[j][i]));
            }
            out[3 + i][3 + i] = Stress::new(g[i]);
        }
        Ok(out)
    }
}

/// An expansion table (ADR-0065): temperature against the **instantaneous** coefficient tensor
/// `α(T) = dε_th/dT`, linear between points. The thermal strain from `a` to `b` is `∫ α dT`, exact for
/// the piecewise linear table; a temperature outside the table is an error, never an extrapolation.
#[derive(Debug, Clone, PartialEq)]
pub struct ExpansionCurve {
    /// `(T, α)` in strictly increasing `T`, at least two; `α` a symmetric tensor in the material frame,
    /// shear entries as tensor components.
    pub points: Vec<(Temperature, [[Cte; 3]; 3])>,
}

impl ExpansionCurve {
    /// An isotropic curve: `α(T)` times the identity at each `(T, α)`.
    pub fn isotropic(points: &[(Temperature, Cte)]) -> Self {
        Self::principal(&points.iter().map(|&(t, a)| (t, [a; 3])).collect::<Vec<_>>())
    }

    /// A curve along the material axes: `diag(α₁, α₂, α₃)` at each `(T, [α₁, α₂, α₃])`.
    pub fn principal(points: &[(Temperature, [Cte; 3])]) -> Self {
        Self {
            points: points.iter().map(|&(t, a)| (t, diagonal(a))).collect(),
        }
    }

    /// Checks the table: at least two points, temperatures finite and strictly increasing, every tensor
    /// finite and symmetric within `MATERIAL_TENSOR`. [`Error::Material`] otherwise.
    pub fn check(&self) -> Result<(), Error> {
        if self.points.len() < 2 {
            return Err(bad(format!(
                "an expansion table needs at least two points, got {}",
                self.points.len()
            )));
        }
        for (i, (t, alpha)) in self.points.iter().enumerate() {
            let a = alpha.map(|row| row.map(Cte::value));
            if !t.value().is_finite() || a.iter().flatten().any(|v| !v.is_finite()) {
                return Err(bad(format!(
                    "expansion table point {i} ({} K) is not finite",
                    t.value()
                )));
            }
            if let Err((p, q)) = symmetric(&a) {
                return Err(bad(format!(
                    "expansion table point {i} ({} K) is not symmetric: entries ({p}, {q}) and \
                     ({q}, {p}) are {} and {}",
                    t.value(),
                    a[p][q],
                    a[q][p]
                )));
            }
        }
        for (i, pair) in self.points.windows(2).enumerate() {
            let (a, b) = (pair[0].0.value(), pair[1].0.value());
            if a >= b {
                return Err(bad(format!(
                    "expansion table temperatures must be strictly increasing: point {i} is {a} K and \
                     point {} is {b} K",
                    i + 1
                )));
            }
        }
        Ok(())
    }

    /// The thermal strain tensor `∫ α dT` from `from` to `to`, in the material frame (shear entries as
    /// tensor components, dimensionless). The table is checked first; `from` or `to` outside it is
    /// [`Error::OutsideCurve`] naming the temperature.
    pub fn strain(&self, from: Temperature, to: Temperature) -> Result<[[Ratio; 3]; 3], Error> {
        self.check()?;
        let table = Table::new(self, &MaterialFrame::PART.r());
        let (lo, hi) = (table.inside(from, None)?, table.inside(to, None)?);
        let (a, b) = (table.integral(lo), table.integral(hi));
        let v: [f64; 6] = std::array::from_fn(|k| b[k] - a[k]);
        // Back from engineering shear strains to tensor components.
        let t = tensor([v[0], v[1], v[2], 0.5 * v[3], 0.5 * v[4], 0.5 * v[5]]);
        Ok(t.map(|row| row.map(Ratio::new)))
    }
}

fn diagonal(a: [Cte; 3]) -> [[Cte; 3]; 3] {
    std::array::from_fn(|i| std::array::from_fn(|j| if i == j { a[i] } else { Cte::new(0.0) }))
}

/// A material's thermal expansion, in its material frame.
#[derive(Debug, Clone, PartialEq)]
pub enum Expansion {
    /// One coefficient tensor at every temperature: `ε_th = α (T − t_ref)`. Symmetric, shear entries as
    /// tensor components.
    Constant([[Cte; 3]; 3]),
    /// The coefficient as a table over temperature: `ε_th = ∫ α dT` from `t_ref` to `T`.
    Curve(ExpansionCurve),
}

impl Expansion {
    /// The same coefficient along every axis.
    pub fn isotropic(alpha: Cte) -> Self {
        Self::principal([alpha; 3])
    }

    /// One coefficient along each material axis: `diag(α₁, α₂, α₃)`.
    pub fn principal(alpha: [Cte; 3]) -> Self {
        Self::Constant(diagonal(alpha))
    }
}

/// A general thermo-elastic material (ADR-0065), by value: a stiffness and an expansion in a material
/// frame. One per region; the solvers take one reference per tet.
#[derive(Debug, Clone, PartialEq)]
pub struct GeneralMaterial {
    /// `σ = C ε` in the material frame, Voigt `[xx, yy, zz, xy, yz, zx]` with engineering shear strains
    /// (`γ = 2 ε`), so `C₄₄` is the shear modulus of the xy plane. Symmetric and positive definite.
    pub stiffness: [[Stress; 6]; 6],
    /// The thermal expansion, in the material frame.
    pub expansion: Expansion,
    /// The material frame, in the part's frame.
    pub frame: MaterialFrame,
}

impl GeneralMaterial {
    /// The isotropic material `m` as a general one: its stiffness, `α` times the identity, the part's
    /// axes. Solved through the general functions it gives [`crate::solve_elastic`]'s result to
    /// round-off.
    pub fn isotropic(m: ElasticMaterial) -> Self {
        Self::isotropic_with(m.e, m.nu, Expansion::isotropic(m.alpha))
    }

    /// An isotropic stiffness (Young's modulus `e`, Poisson's ratio `nu`) with any `expansion`: the way
    /// to give an isotropic material an expansion curve.
    pub fn isotropic_with(e: Stress, nu: Ratio, expansion: Expansion) -> Self {
        Self {
            stiffness: crate::elastic::d(e.value(), nu.value()).map(|row| row.map(Stress::new)),
            expansion,
            frame: MaterialFrame::PART,
        }
    }

    /// Checks the material (ADR-0065): every entry finite; the stiffness symmetric within
    /// `rumi_core::tolerance::MATERIAL_TENSOR` of its largest entry and positive definite; the expansion
    /// symmetric within the same (a curve: [`ExpansionCurve::check`]); the frame orthonormal within the
    /// same and right-handed. [`Error::Material`] naming what failed. Every solve makes this check; a
    /// caller makes it first to refuse a request early.
    pub fn check(&self) -> Result<(), Error> {
        let c = self.stiffness.map(|row| row.map(Stress::value));
        if c.iter().flatten().any(|v| !v.is_finite()) {
            return Err(bad("the stiffness has an entry that is not finite".into()));
        }
        if let Err((i, j)) = symmetric(&c) {
            return Err(bad(format!(
                "the stiffness is not symmetric: entries ({i}, {j}) and ({j}, {i}) are {} and {} Pa",
                c[i][j], c[j][i]
            )));
        }
        if !positive_definite(&symmetric_part(&c)) {
            return Err(bad(
                "the stiffness is not positive definite (some strain would store no energy, or \
                 release it)"
                    .into(),
            ));
        }
        match &self.expansion {
            Expansion::Constant(alpha) => {
                let a = alpha.map(|row| row.map(Cte::value));
                if a.iter().flatten().any(|v| !v.is_finite()) {
                    return Err(bad("the expansion has an entry that is not finite".into()));
                }
                if let Err((i, j)) = symmetric(&a) {
                    return Err(bad(format!(
                        "the expansion is not symmetric: entries ({i}, {j}) and ({j}, {i}) are {} \
                         and {} 1/K",
                        a[i][j], a[j][i]
                    )));
                }
            }
            Expansion::Curve(curve) => curve.check()?,
        }
        self.frame.check()
    }
}

/// A conductivity tensor in a material frame (ADR-0065): heat flux `q = −k ∇T`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ConductivityTensor {
    /// The tensor in the material frame, W/(m·K). Symmetric and positive definite.
    pub k: [[Conductivity; 3]; 3],
    /// The material frame, in the part's frame.
    pub frame: MaterialFrame,
}

impl ConductivityTensor {
    /// The isotropic conductivity `k` as a tensor: `k` times the identity, the part's axes.
    pub fn isotropic(k: Conductivity) -> Self {
        Self::principal([k; 3], MaterialFrame::PART)
    }

    /// One conductivity along each axis of `frame`: `diag(k₁, k₂, k₃)`.
    pub fn principal(k: [Conductivity; 3], frame: MaterialFrame) -> Self {
        let zero = Conductivity::new(0.0);
        Self {
            k: std::array::from_fn(|i| std::array::from_fn(|j| if i == j { k[i] } else { zero })),
            frame,
        }
    }

    /// Checks the tensor (ADR-0065): every entry finite, symmetric within
    /// `rumi_core::tolerance::MATERIAL_TENSOR` of its largest entry, positive definite, and the frame
    /// orthonormal and right-handed. [`Error::Material`] naming what failed.
    pub fn check(&self) -> Result<(), Error> {
        let k = self.k.map(|row| row.map(Conductivity::value));
        if k.iter().flatten().any(|v| !v.is_finite()) {
            return Err(bad(
                "the conductivity has an entry that is not finite".into()
            ));
        }
        if let Err((i, j)) = symmetric(&k) {
            return Err(bad(format!(
                "the conductivity is not symmetric: entries ({i}, {j}) and ({j}, {i}) are {} and {} \
                 W/(m·K)",
                k[i][j], k[j][i]
            )));
        }
        if !positive_definite(&symmetric_part(&k)) {
            return Err(bad("the conductivity is not positive definite".into()));
        }
        self.frame.check()
    }

    /// The tensor in the part's frame, `R k Rᵀ`, symmetric to the last bit. The tensor is taken as given
    /// ([`ConductivityTensor::check`] first).
    pub(crate) fn in_part(&self) -> M3 {
        let k = symmetric_part(&self.k.map(|row| row.map(Conductivity::value)));
        symmetric_part(&turn(&self.frame.r(), &k))
    }
}

/// An expansion table in the part's frame, ready to integrate: at each table temperature the
/// engineering thermal strain rate (Voigt, 1/K) and its integral from the first point.
#[derive(Debug, Clone)]
struct Table {
    t: Vec<f64>,
    alpha: Vec<[f64; 6]>,
    cumulative: Vec<[f64; 6]>,
}

impl Table {
    /// `curve` (checked) turned by `r` into the part's frame.
    fn new(curve: &ExpansionCurve, r: &M3) -> Self {
        let t: Vec<f64> = curve.points.iter().map(|(t, _)| t.value()).collect();
        let alpha: Vec<[f64; 6]> = curve
            .points
            .iter()
            .map(|(_, a)| engineering(&turn(r, &symmetric_part(&a.map(|row| row.map(Cte::value))))))
            .collect();
        let mut cumulative = vec![[0.0; 6]];
        for i in 1..t.len() {
            let width = t[i] - t[i - 1];
            let before = cumulative[i - 1];
            // The trapezoid of a linear piece is its exact integral.
            cumulative.push(std::array::from_fn(|k| {
                before[k] + 0.5 * width * (alpha[i - 1][k] + alpha[i][k])
            }));
        }
        Self {
            t,
            alpha,
            cumulative,
        }
    }

    /// `t` as a number when it lies in the table; [`Error::OutsideCurve`] naming it (and `node`)
    /// otherwise.
    fn inside(&self, t: Temperature, node: Option<usize>) -> Result<f64, Error> {
        let (min, max) = (self.t[0], self.t[self.t.len() - 1]);
        if t.value() >= min && t.value() <= max {
            Ok(t.value())
        } else {
            Err(Error::OutsideCurve {
                temperature: t,
                node,
                min: Temperature::new(min),
                max: Temperature::new(max),
            })
        }
    }

    /// `∫ α dT` from the table's first temperature to `t`, which is taken at the table's nearer end when
    /// it lies outside (callers check given temperatures with [`Table::inside`]; only a quadrature
    /// point's interpolated value comes here unchecked).
    fn integral(&self, t: f64) -> [f64; 6] {
        let last = self.t.len() - 1;
        let t = t.clamp(self.t[0], self.t[last]);
        // The piece [t_i, t_{i+1}] holding t.
        let i = self.t.partition_point(|&p| p <= t).clamp(1, last) - 1;
        let width = self.t[i + 1] - self.t[i];
        let s = (t - self.t[i]) / width;
        std::array::from_fn(|k| {
            let at_t = self.alpha[i][k] + s * (self.alpha[i + 1][k] - self.alpha[i][k]);
            self.cumulative[i][k] + 0.5 * (t - self.t[i]) * (self.alpha[i][k] + at_t)
        })
    }
}

/// The engineering Voigt vector `[xx, yy, zz, 2 xy, 2 yz, 2 zx]` of a symmetric strain tensor.
fn engineering(a: &M3) -> [f64; 6] {
    [
        a[0][0],
        a[1][1],
        a[2][2],
        2.0 * a[0][1],
        2.0 * a[1][2],
        2.0 * a[2][0],
    ]
}

/// A [`GeneralMaterial`] in the part's frame, for one solve: what the element kernels read.
#[derive(Debug, Clone)]
pub(crate) struct Prepared {
    /// The stiffness in the part's frame, Pa, symmetric to the last bit.
    pub(crate) d: M6,
    thermal: Thermal,
}

#[derive(Debug, Clone)]
enum Thermal {
    /// The engineering thermal strain per kelvin, in the part's frame.
    Constant([f64; 6]),
    /// The table in the part's frame and its integral up to the stress-free temperature.
    Curve { table: Table, at_ref: [f64; 6] },
}

impl Prepared {
    /// Checks `material` and turns it into the part's frame, for a solve whose stress-free temperature is
    /// `t_ref`. A `t_ref` outside an expansion table is [`Error::OutsideCurve`].
    pub(crate) fn new(material: &GeneralMaterial, t_ref: Temperature) -> Result<Self, Error> {
        material.check()?;
        let r = material.frame.r();
        let c = symmetric_part(&material.stiffness.map(|row| row.map(Stress::value)));
        let d = symmetric_part(&turn_stiffness(&r, &c));
        let thermal = match &material.expansion {
            Expansion::Constant(alpha) => {
                let a = symmetric_part(&alpha.map(|row| row.map(Cte::value)));
                Thermal::Constant(engineering(&turn(&r, &a)))
            }
            Expansion::Curve(curve) => {
                let table = Table::new(curve, &r);
                let at_ref = table.integral(table.inside(t_ref, None)?);
                Thermal::Curve { table, at_ref }
            }
        };
        Ok(Self { d, thermal })
    }

    /// Checks that `t`, the temperature of `node`, lies in the expansion table, if there is one.
    pub(crate) fn covers(&self, t: Temperature, node: usize) -> Result<(), Error> {
        match &self.thermal {
            Thermal::Constant(_) => Ok(()),
            Thermal::Curve { table, .. } => table.inside(t, Some(node)).map(|_| ()),
        }
    }

    /// The engineering thermal strain (Voigt, part's frame) at the point whose temperature is
    /// `Σ weights_i · temperature_i`: a constant coefficient times `Σ weights_i (temperature_i − t_ref)`
    /// (the sum the isotropic kernels form), or the table's integral from `t_ref` to the interpolated
    /// temperature.
    pub(crate) fn thermal_strain(
        &self,
        weights: &[f64],
        temperature: &[f64],
        t_ref: f64,
    ) -> [f64; 6] {
        match &self.thermal {
            Thermal::Constant(per_kelvin) => {
                let dt: f64 = weights
                    .iter()
                    .zip(temperature)
                    .map(|(w, t)| w * (t - t_ref))
                    .sum();
                per_kelvin.map(|a| a * dt)
            }
            Thermal::Curve { table, at_ref } => {
                let t: f64 = weights.iter().zip(temperature).map(|(w, t)| w * t).sum();
                let to = table.integral(t);
                std::array::from_fn(|k| to[k] - at_ref[k])
            }
        }
    }
}

#[cfg(test)]
mod tests {
    //! oracle: closed-form the rotation of a second-order tensor written out for a turn about z
    //! (`σ'_xx = c² σ_xx + s² σ_yy − 2 s c σ_xy`, and so on: Timoshenko and Goodier, *Theory of
    //! Elasticity*, 3rd ed., §9 and §74), and the area under a piecewise linear function.

    use super::*;
    use crate::tolerances::{QUADRATURE_REL, TENSOR_ROTATION_ABS};

    /// Bond's matrix for a turn by θ about z against the plane-stress rotation formulas written out.
    #[test]
    fn stress_transformation_about_z_is_the_textbook_one() {
        let theta = 0.4_f64;
        let (s, c) = theta.sin_cos();
        let r = [[c, -s, 0.0], [s, c, 0.0], [0.0, 0.0, 1.0]];
        let m = stress_transformation(&r);
        // σ in the material frame; σ' = R σ Rᵀ in the part's frame.
        let sig = [3.0, -1.0, 2.0, 0.7, -0.4, 0.9];
        let got: [f64; 6] = std::array::from_fn(|i| (0..6).map(|j| m[i][j] * sig[j]).sum());
        let [xx, yy, zz, xy, yz, zx] = sig;
        let want = [
            c * c * xx + s * s * yy - 2.0 * s * c * xy,
            s * s * xx + c * c * yy + 2.0 * s * c * xy,
            zz,
            s * c * (xx - yy) + (c * c - s * s) * xy,
            s * zx + c * yz,
            c * zx - s * yz,
        ];
        for (g, w) in got.iter().zip(want) {
            assert!(
                (g - w).abs() <= TENSOR_ROTATION_ABS,
                "{got:?} against {want:?}"
            );
        }
    }

    /// The area under the table between any two temperatures in it, by hand for a two-piece table.
    #[test]
    fn table_integral_is_the_area_under_the_pieces() {
        let curve = ExpansionCurve::isotropic(&[
            (Temperature::new(200.0), Cte::new(1.0e-6)),
            (Temperature::new(300.0), Cte::new(3.0e-6)),
            (Temperature::new(350.0), Cte::new(2.0e-6)),
        ]);
        // From 250 K (α = 2e-6) to 300 K: 50 · (2 + 3)/2 e-6; from 300 K to 320 K (α = 2.6e-6):
        // 20 · (3 + 2.6)/2 e-6.
        let want = 125.0e-6 + 56.0e-6;
        let got = curve
            .strain(Temperature::new(250.0), Temperature::new(320.0))
            .expect("inside the table");
        assert!(
            (got[0][0].value() - want).abs() <= QUADRATURE_REL * want,
            "{got:?}"
        );
        assert_eq!(got[0][1].value(), 0.0);
        // Backwards is the negative, and the ends are in the table.
        let back = curve
            .strain(Temperature::new(350.0), Temperature::new(200.0))
            .expect("the ends are inside");
        let whole = 100.0 * 2.0e-6 + 50.0 * 2.5e-6;
        assert!(
            (back[2][2].value() + whole).abs() <= QUADRATURE_REL * whole,
            "{back:?}"
        );
    }
}
