//! The response to a base shake by modal superposition (ADR-0066, Base shake): the supports move
//! together along a direction with an acceleration of a given one-sided power spectral density, and the
//! relative motion `z = Σ_i φ_i q_i` has the modal covariance `C_ij = ∫ Re(H_i H_j*) S df`, cross terms
//! kept (the complete combination). SI inside: Hz, m, s.

use std::f64::consts::PI;

use rumi_core::{Acceleration, AccelerationPsd, Area, Frequency, Length, Ratio};

use crate::{Error, Modes};

/// Points per octave of the geometric part of the frequency grid (ADR-0066): each interval spans at
/// most a ratio of `2^(1/16)`, over which the response away from a resonance is a smooth power law.
const PER_OCTAVE: f64 = 16.0;

/// Steps of the angle θ across (−π/2, π/2) in each mode's resonance grid `f_i (1 + ζ tan θ)`
/// (ADR-0066): the substitution in which a resonance peak is flat.
const RESONANCE_STEPS: usize = 64;

/// Points per octave of each mode's skirt grid (ADR-0066): offsets `f_i (1 ± ζ r^k)`, `r = 2^(1/4)`,
/// from `ζ` out to where their own spacing passes the geometric grid's. Beyond about `10 ζ` the
/// resonance falls off as the inverse square of the offset, which the θ grid steps over in factors of
/// two and the geometric grid in steps fixed in `f`, too coarse for a narrow peak's skirts; a power law
/// over a ratio of `2^(1/4)` is a 3-point rule's easy case (about 4e-9 of Miles' value for ζ from 1e-4
/// to 0.2, `tests/base_shake.rs`).
const SKIRT_PER_OCTAVE: f64 = 4.0;

/// The 3-point Gauss–Legendre rule on (−1, 1): nodes and weights (exact to degree 5).
const GAUSS_NODES: [f64; 3] = [-0.774_596_669_241_483_4, 0.0, 0.774_596_669_241_483_4];
const GAUSS_WEIGHTS: [f64; 3] = [5.0 / 9.0, 8.0 / 9.0, 5.0 / 9.0];

/// A one-sided power spectral density of the base acceleration, in (m/s²)²/Hz.
#[derive(Debug, Clone, PartialEq)]
pub enum Spectrum {
    /// A flat level over the band `from` to `to` (`0 < from < to`, the level positive).
    Flat {
        /// The band's lower end.
        from: Frequency,
        /// The band's upper end.
        to: Frequency,
        /// The level over the band.
        level: AccelerationPsd,
    },
    /// Frequency against level, at least two points, frequencies positive and strictly increasing,
    /// levels positive; straight lines on log-log axes between points (as vibration specifications
    /// are drawn), nothing outside the table.
    Table(Vec<(Frequency, AccelerationPsd)>),
}

impl Spectrum {
    /// The spectrum's points `(f, S)` as numbers, checked.
    fn points(&self) -> Result<Vec<(f64, f64)>, Error> {
        let points: Vec<(f64, f64)> = match self {
            Spectrum::Flat { from, to, level } => {
                vec![(from.value(), level.value()), (to.value(), level.value())]
            }
            Spectrum::Table(table) => table.iter().map(|(f, s)| (f.value(), s.value())).collect(),
        };
        let refuse = |detail: String| Err(Error::BaseShake { detail });
        if points.len() < 2 {
            return refuse(format!(
                "a spectrum needs at least two points, got {}",
                points.len()
            ));
        }
        for &(f, s) in &points {
            if !(f.is_finite() && f > 0.0 && s.is_finite() && s > 0.0) {
                return refuse(format!(
                    "the spectrum's point ({f} Hz, {s} (m/s²)²/Hz) is not a positive, finite frequency \
                     and level"
                ));
            }
        }
        if let Some(pair) = points.windows(2).find(|w| w[1].0 <= w[0].0) {
            return refuse(format!(
                "the spectrum's frequencies must increase: {} Hz then {} Hz",
                pair[0].0, pair[1].0
            ));
        }
        Ok(points)
    }
}

/// A base shake: the direction the supports move along (any length but zero; normalised), the modal
/// damping ratio ζ of every mode (`0 < ζ < 1`), and the base acceleration's spectrum along it.
#[derive(Debug, Clone, PartialEq)]
pub struct BaseShake {
    /// The direction of the motion, in the mesh's axes.
    pub direction: [Ratio; 3],
    /// The damping ratio of every mode (ζ = 1 / (2Q)).
    pub damping: Ratio,
    /// The base acceleration's one-sided power spectral density along `direction`.
    pub spectrum: Spectrum,
}

/// A checked shake: its unit direction and its spectrum's points `(f, S)`.
type Checked = ([f64; 3], Vec<(f64, f64)>);

impl BaseShake {
    /// Whether the shake can be answered by some body: a damping ratio in (0, 1), a non-zero finite
    /// direction and a spectrum as [`Spectrum`] states; otherwise [`Error::BaseShake`] saying which. A
    /// caller checks a request with this before it solves the modes.
    pub fn check(&self) -> Result<(), Error> {
        self.checked().map(|_| ())
    }

    /// The unit direction and the spectrum's points, checked.
    fn checked(&self) -> Result<Checked, Error> {
        let refuse = |detail: String| Err(Error::BaseShake { detail });
        let zeta = self.damping.value();
        if !(zeta > 0.0 && zeta < 1.0) {
            return refuse(format!("the damping ratio {zeta} is not between 0 and 1"));
        }
        let d = self.direction.map(Ratio::value);
        let size = d.iter().map(|v| v * v).sum::<f64>().sqrt();
        if !(size.is_finite() && size > 0.0) {
            return refuse(format!("the direction {d:?} is zero or not finite"));
        }
        Ok((d.map(|v| v / size), self.spectrum.points()?))
    }
}

/// The stationary response of a body's modes to a [`BaseShake`] ([`base_shake`]): the modal covariance
/// of the relative motion, from which [`ShakeResponse::rms`] gives the RMS of any linear combination of
/// the modes (a node's shape, or the area mean of a face's).
#[derive(Debug, Clone, PartialEq)]
pub struct ShakeResponse {
    direction: [f64; 3],
    band: [f64; 2],
    input_mean_square: f64,
    /// `C_ij = E[q_i q_j]`, m², row-major `count × count`.
    covariance: Vec<f64>,
    count: usize,
}

impl ShakeResponse {
    /// The unit direction of the shake.
    pub fn direction(&self) -> [Ratio; 3] {
        self.direction.map(Ratio::new)
    }

    /// The spectrum's band: its first and last frequency.
    pub fn band(&self) -> [Frequency; 2] {
        self.band.map(Frequency::new)
    }

    /// The RMS of the base acceleration over the band, `√∫ S df`.
    pub fn input_rms(&self) -> Acceleration {
        Acceleration::new(self.input_mean_square.sqrt())
    }

    /// Signed covariance `E[q_i q_j]` in mm² for two zero-based indices in the
    /// original [`Modes`] order. Returns `None` if either index is out of range.
    pub fn modal_covariance(&self, i: usize, j: usize) -> Option<Area> {
        if i >= self.count || j >= self.count {
            return None;
        }
        let square_meter = Length::from_m(1.0).value().powi(2);
        Some(Area::new(
            self.covariance[i * self.count + j] * square_meter,
        ))
    }

    /// The RMS, per component, of the relative displacement `Σ_i shape[i] q_i`, for `shape[i]` mode
    /// `i`'s shape at a point (as [`Modes::shape`] gives it) or any linear combination of the shapes
    /// (an area mean): `√(cᵀ C c)` with the cross terms between modes kept. One entry per mode, or
    /// [`Error::BaseShake`].
    pub fn rms(&self, shape: &[[Ratio; 3]]) -> Result<[Length; 3], Error> {
        if shape.len() != self.count {
            return Err(Error::BaseShake {
                detail: format!(
                    "{} coefficients for a response of {} modes",
                    shape.len(),
                    self.count
                ),
            });
        }
        Ok(std::array::from_fn(|c| {
            let mut ms = 0.0;
            for (i, si) in shape.iter().enumerate() {
                for (j, sj) in shape.iter().enumerate() {
                    ms += si[c].value() * self.covariance[i * self.count + j] * sj[c].value();
                }
            }
            // A sum of round-off sign on a zero combination is not a negative variance.
            Length::from_m(ms.max(0.0).sqrt())
        }))
    }
}

/// The value at `f` of the log-log straight segment from `(f0, s0)` to `(f1, s1)`.
fn log_log(f: f64, (f0, s0): (f64, f64), (f1, s1): (f64, f64)) -> f64 {
    if s0 == s1 {
        return s0;
    }
    s0 * (f / f0).powf((s1 / s0).ln() / (f1 / f0).ln())
}

/// The response of `modes` to `shake` (ADR-0066, Base shake), by modal superposition of the relative
/// motion: mode `i`, of frequency `f_i` and participation `Γ_i = Γ_i · d` along the shake's unit
/// direction `d`, has the transfer function `H_i(f) = −Γ_i / ((2π)² (f_i² − f² + 2 i ζ f_i f))` from the
/// base acceleration to its coordinate (m per m/s²), and `C_ij = ∫ Re(H_i H_j*) S df` over the band is
/// integrated by a 3-point Gauss–Legendre rule on every interval of a grid that is the union of the
/// spectrum's points, a geometric grid of 16 points per octave from the band's start, and, per mode,
/// `f_i (1 + ζ tan θ)` for 64 equal steps of θ across (−π/2, π/2) inside the band.
///
/// Only the modes given respond: the caller chooses how many to cover the band. Refused
/// ([`Error::BaseShake`]): no mode, a rigid-body or non-positive frequency (a body nothing carries has no
/// bounded relative motion), a damping ratio outside (0, 1), a direction that is zero or not finite, and
/// a spectrum that is not as [`Spectrum`] states.
pub fn base_shake(modes: &Modes, shake: &BaseShake) -> Result<ShakeResponse, Error> {
    let refuse = |detail: String| Err(Error::BaseShake { detail });
    let count = modes.frequency.len();
    if count == 0 || modes.participation.len() != count {
        return refuse(format!(
            "{count} frequencies and {} participations: a response needs at least one mode, each \
             with its participation",
            modes.participation.len()
        ));
    }
    let f_n: Vec<f64> = modes.frequency.iter().map(|f| f.value()).collect();
    if modes.rigid > 0 || f_n.iter().any(|f| !(f.is_finite() && *f > 0.0)) {
        return refuse(format!(
            "the body has a rigid-body mode ({} of them; frequencies {f_n:?} Hz): nothing carries it, \
             so its motion relative to the supports has no bound; hold it",
            modes.rigid
        ));
    }
    let (direction, points) = shake.checked()?;
    let zeta = shake.damping.value();
    let band = [points[0].0, points[points.len() - 1].0];

    let gamma: Vec<f64> = modes
        .participation
        .iter()
        .map(|g| (0..3).map(|c| g[c].value() * direction[c]).sum())
        .collect();

    // The grid.
    let mut grid: Vec<f64> = points.iter().map(|p| p.0).collect();
    let step = 2f64.powf(1.0 / PER_OCTAVE);
    let mut f = band[0] * step;
    while f < band[1] {
        grid.push(f);
        f *= step;
    }
    let skirt = 2f64.powf(1.0 / SKIRT_PER_OCTAVE);
    for &fi in &f_n {
        for k in 1..RESONANCE_STEPS {
            let theta = -PI / 2.0 + k as f64 * PI / RESONANCE_STEPS as f64;
            let f = fi * (1.0 + zeta * theta.tan());
            if f > band[0] && f < band[1] {
                grid.push(f);
            }
        }
        // The skirts: relative offsets from ζ by factors of `skirt` until their spacing passes the
        // geometric grid's (`step − 1` of f), and below 1 so the lower side stays above 0 Hz.
        let mut offset = zeta;
        while offset * (skirt - 1.0) < step - 1.0 && offset < 1.0 {
            for f in [fi * (1.0 + offset), fi * (1.0 - offset)] {
                if f > band[0] && f < band[1] {
                    grid.push(f);
                }
            }
            offset *= skirt;
        }
    }
    grid.sort_by(f64::total_cmp);
    grid.dedup();

    let scale = (2.0 * PI).powi(4);
    let mut input_mean_square = 0.0;
    let mut covariance = vec![0.0; count * count];
    let mut segment = 0;
    let mut a = vec![0.0; count];
    let mut b = vec![0.0; count];
    for interval in grid.windows(2) {
        let (lo, hi) = (interval[0], interval[1]);
        // The spectrum's points are in the grid, so an interval lies in one segment.
        while points[segment + 1].0 < hi {
            segment += 1;
        }
        let (mid, half) = (0.5 * (lo + hi), 0.5 * (hi - lo));
        for (x, w) in GAUSS_NODES.iter().zip(GAUSS_WEIGHTS) {
            let f = mid + half * x;
            let weight = w * half * log_log(f, points[segment], points[segment + 1]);
            input_mean_square += weight;
            // D_i = f_i² − f² + 2 i ζ f_i f = a_i + i b_i; Re(H_i H_j*) = Γ_i Γ_j (a_i a_j + b_i b_j)
            // / ((2π)⁴ |D_i|² |D_j|²).
            for i in 0..count {
                let (re, im) = (f_n[i] * f_n[i] - f * f, 2.0 * zeta * f_n[i] * f);
                let size = re * re + im * im;
                a[i] = gamma[i] * re / size;
                b[i] = gamma[i] * im / size;
            }
            for i in 0..count {
                for j in 0..=i {
                    covariance[i * count + j] += weight * (a[i] * a[j] + b[i] * b[j]) / scale;
                }
            }
        }
    }
    for i in 0..count {
        for j in 0..i {
            covariance[j * count + i] = covariance[i * count + j];
        }
    }
    Ok(ShakeResponse {
        direction,
        band,
        input_mean_square,
        covariance,
        count,
    })
}
