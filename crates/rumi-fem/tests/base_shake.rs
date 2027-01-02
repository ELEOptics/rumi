//! oracle: closed-form Miles' equation for one oscillator under a flat acceleration spectrum (derived
//! below from the Lyapunov equation of the oscillator), the stationary covariance of two oscillators
//! driven by one white noise (the Lyapunov equation solved directly, a time-domain method independent of
//! the frequency integral under test), the integral of a log-log straight spectrum, and an
//! Euler–Bernoulli cantilever's tip participation `4 σ₁ / (β₁ L)` (Blevins, *Formulas for Natural
//! Frequency and Mode Shape*, table 8-1); spec ADR-0066 for the refusals.
//!
//! Roadmap row `modal` (R16), ADR-0066, Base shake.
//!
//! Miles' equation, derived. A mode `q̈ + 2 ζ ω q̇ + ω² q = −Γ ü_b` with `ü_b` white, of one-sided PSD
//! `W` per Hz: the two-sided PSD per rad/s is `W / (4π)`, so `ü_b` is white noise of intensity
//! `2π · W / (4π) = W / 2` (`E[w(t) w(s)] = (W / 2) δ(t − s)`). For the state `(q, q̇)` the stationary
//! covariance `P` solves `A P + P Aᵀ + (W / 2) Γ² b bᵀ = 0` with `A = [[0, 1], [−ω², −2ζω]]`,
//! `b = (0, 1)`: entry (1,1) gives `P₁₂ = 0`, entry (1,2) gives `P₂₂ = ω² P₁₁`, entry (2,2) gives
//! `4 ζ ω P₂₂ = (W / 2) Γ²`, so `σ_q² = P₁₁ = Γ² W / (8 ζ ω³)`. With `ζ = 1 / (2Q)` and `ω = 2π f_n`,
//! `σ_q² = Γ² Q W / (32 π³ f_n³)`, and the brief's form `(π/2 · f_n Q W) / (2π f_n)⁴` is the same number:
//! `π f_n Q W / (2 · 16 π⁴ f_n⁴) = Q W / (32 π³ f_n³)`. So the relative-displacement form is exact for any
//! damping over an infinite band. The absolute acceleration `ü_b + q̈ = −(2ζω q̇ + ω² q)` has the variance
//! `ω⁴ P₁₁ + 4 ζ² ω² P₂₂ = ω⁴ σ_q² (1 + 4 ζ²)`: Miles' `√(π/2 · f_n Q W)` drops the `4 ζ²`, the lightly
//! damped limit (not tested: the run reports displacements).
//!
//! A finite band `[f_a, f_b]` leaves out two tails, subtracted from the closed form here: below `f_a`
//! `|H|² = Γ² / ω_n⁴ (1 + O((f / f_n)²))`, so `W Γ² f_a / ω_n⁴`; above `f_b`, `|H|² = Γ² / (2π f)⁴ (1 + O((f_n
//! / f)²))`, so `W Γ² / (3 (2π)⁴ f_b³)`. The neglected terms are `(f_a / f_n)²` and `(f_n / f_b)²` of the
//! tails, under 1e-6 of each tail for the bands below.

mod blocks;
mod tolerances;

use std::f64::consts::PI;

use blocks::{kuhn_box, promote_tet10};
use rumi_core::{AccelerationPsd, Cte, Density, Frequency, Mass, Ratio, Stress};
use rumi_fem::{BaseShake, ElasticMaterial, Error, Modes, Spectrum, base_shake, solve_modes};
use rumi_mesh::{Axis, VolumeMesh};
use tolerances::{SHAKE_QUADRATURE_REL, SHAKE_TIP_REL};

const X: [Ratio; 3] = [Ratio::new(1.0), Ratio::new(0.0), Ratio::new(0.0)];

/// A body of `f.len()` modes with the given frequencies (Hz) and participations along x, y, z, and no
/// shapes: what [`base_shake`] reads of a [`Modes`].
fn synthetic(f: &[f64], gamma: &[[f64; 3]]) -> Modes {
    Modes {
        frequency: f.iter().map(|&v| Frequency::new(v)).collect(),
        rigid: 0,
        shape: vec![Vec::new(); f.len()],
        participation: gamma.iter().map(|g| g.map(Ratio::new)).collect(),
        effective_mass: gamma.iter().map(|g| g.map(|v| Mass::new(v * v))).collect(),
        total_mass: Mass::new(1.0),
        iterations: 0,
        residual: vec![Ratio::new(0.0); f.len()],
    }
}

fn flat(from: f64, to: f64, level: f64) -> Spectrum {
    Spectrum::Flat {
        from: Frequency::new(from),
        to: Frequency::new(to),
        level: AccelerationPsd::new(level),
    }
}

/// The RMS (m) of the combination `Σ_i c_i q_i` along x, for one coefficient per mode.
fn rms_x(response: &rumi_fem::ShakeResponse, c: &[f64]) -> f64 {
    let shape: Vec<[Ratio; 3]> = c
        .iter()
        .map(|&v| [Ratio::new(v), Ratio::new(0.0), Ratio::new(0.0)])
        .collect();
    response.rms(&shape).expect("rms")[0].m()
}

/// Miles' mean square of the relative displacement of one mode of unit participation (m²), over the
/// band `[f_a, f_b]`: the infinite-band closed form less the two tails (module comment).
fn miles_band_ms(f_n: f64, zeta: f64, w: f64, f_a: f64, f_b: f64) -> f64 {
    let q = 1.0 / (2.0 * zeta);
    let infinite = (PI / 2.0 * f_n * q * w) / (2.0 * PI * f_n).powi(4);
    let omega = 2.0 * PI * f_n;
    infinite - w * f_a / omega.powi(4) - w / (3.0 * (2.0 * PI).powi(4) * f_b.powi(3))
}

/// oracle: closed-form Miles' equation, `σ_z = √(π/2 · f_n Q W) / (2π f_n)²` for one mode of unit
/// participation, exact for any ζ over an infinite band (module comment), less the band's two tails.
/// Three dampings; then the participation along a direction, `Γ · d`, scales the RMS by itself.
#[test]
fn one_mode_under_a_flat_spectrum_is_miles() {
    let (f_n, w, f_a, f_b) = (100.0, 0.04, 0.1, 1e5);
    for zeta in [0.01, 0.05, 0.2] {
        let modes = synthetic(&[f_n], &[[1.0, 0.0, 0.0]]);
        let shake = BaseShake {
            direction: X,
            damping: Ratio::new(zeta),
            spectrum: flat(f_a, f_b, w),
        };
        let response = base_shake(&modes, &shake).expect("response");
        let got = rms_x(&response, &[1.0]);
        let want = miles_band_ms(f_n, zeta, w, f_a, f_b).sqrt();
        let rel = (got - want) / want;
        println!("Miles at ζ = {zeta}: {got} m, closed form {want} m, rel {rel:e}");
        assert!(
            rel.abs() <= SHAKE_QUADRATURE_REL,
            "ζ = {zeta}: {got} m, want {want} m (rel {rel:e})"
        );
        // The input's RMS is the flat level over the band.
        let input = response.input_rms().value();
        let want_input = (w * (f_b - f_a)).sqrt();
        assert!(
            ((input - want_input) / want_input).abs() <= SHAKE_QUADRATURE_REL,
            "input RMS {input} m/s², want {want_input}"
        );
        assert_eq!(response.band().map(Frequency::value), [f_a, f_b]);
    }

    // Γ = (0, 1, 1) along d = (0, 3, 4) / 5: Γ · d = 1.4, and the shake direction is normalised.
    let modes = synthetic(&[f_n], &[[0.0, 1.0, 1.0]]);
    let shake = BaseShake {
        direction: [0.0, 3.0, 4.0].map(Ratio::new),
        damping: Ratio::new(0.05),
        spectrum: flat(f_a, f_b, w),
    };
    let response = base_shake(&modes, &shake).expect("response");
    assert_eq!(response.direction().map(Ratio::value), [0.0, 0.6, 0.8]);
    let got = rms_x(&response, &[1.0]);
    let want = 1.4 * miles_band_ms(f_n, 0.05, w, f_a, f_b).sqrt();
    let rel = (got - want) / want;
    println!("Miles with Γ · d = 1.4: {got} m, want {want} m, rel {rel:e}");
    assert!(rel.abs() <= SHAKE_QUADRATURE_REL, "{got} m, want {want} m");
}

/// Given one mode at 100 Hz or 103 Hz with light damping (ζ = 3e-3, 1e-3 and 1e-4) under a flat spectrum;
/// when the response is computed; then it is Miles' value within `SHAKE_QUADRATURE_REL`: the grid
/// resolves the skirts of a narrow peak out to where the geometric grid takes over (review of row `modal`:
/// before, ζ = 1e-3 missed by 3.3e-5 and 1e-4 by 2.1e-3).
/// oracle: closed-form Miles' equation over the band (module comment)
#[test]
fn a_lightly_damped_mode_is_miles() {
    let (w, f_a, f_b) = (0.04, 0.1, 1e5);
    for f_n in [100.0, 103.0] {
        for zeta in [3e-3, 1e-3, 1e-4] {
            let modes = synthetic(&[f_n], &[[1.0, 0.0, 0.0]]);
            let shake = BaseShake {
                direction: X,
                damping: Ratio::new(zeta),
                spectrum: flat(f_a, f_b, w),
            };
            let response = base_shake(&modes, &shake).expect("response");
            let got = rms_x(&response, &[1.0]);
            let want = miles_band_ms(f_n, zeta, w, f_a, f_b).sqrt();
            let rel = (got - want) / want;
            println!("Miles at {f_n} Hz, ζ = {zeta}: {got} m, closed form {want} m, rel {rel:e}");
            assert!(
                rel.abs() <= SHAKE_QUADRATURE_REL,
                "{f_n} Hz, ζ = {zeta}: {got} m, want {want} m (rel {rel:e})"
            );
        }
    }
}

/// The stationary covariance of the state `(q₁, q̇₁, q₂, q̇₂)` of two oscillators driven by one white
/// noise of intensity `W / 2` (module comment): `A P + P Aᵀ + (W / 2) b bᵀ = 0`, `b = (0, Γ₁, 0, Γ₂)`,
/// solved as 16 linear equations by Gaussian elimination with partial pivoting.
fn lyapunov_two(f: [f64; 2], gamma: [f64; 2], zeta: f64, w: f64) -> [[f64; 4]; 4] {
    let mut a = [[0.0; 4]; 4];
    for m in 0..2 {
        let omega = 2.0 * PI * f[m];
        a[2 * m][2 * m + 1] = 1.0;
        a[2 * m + 1][2 * m] = -omega * omega;
        a[2 * m + 1][2 * m + 1] = -2.0 * zeta * omega;
    }
    let b = [0.0, gamma[0], 0.0, gamma[1]];
    // Unknown P[k][l] is column 4 k + l; equation (i, j) is row 4 i + j.
    let mut sys = vec![vec![0.0; 17]; 16];
    for i in 0..4 {
        for j in 0..4 {
            let row = &mut sys[4 * i + j];
            for k in 0..4 {
                row[4 * k + j] += a[i][k];
                row[4 * i + k] += a[j][k];
            }
            row[16] = -(w / 2.0) * b[i] * b[j];
        }
    }
    for col in 0..16 {
        let pivot = (col..16)
            .max_by(|&p, &q| sys[p][col].abs().total_cmp(&sys[q][col].abs()))
            .expect("a row");
        sys.swap(col, pivot);
        let pivot_row = sys[col].clone();
        for (r, row) in sys.iter_mut().enumerate() {
            if r != col {
                let factor = row[col] / pivot_row[col];
                for (v, p) in row.iter_mut().zip(&pivot_row).skip(col) {
                    *v -= factor * p;
                }
            }
        }
    }
    std::array::from_fn(|k| std::array::from_fn(|l| sys[4 * k + l][16] / sys[4 * k + l][4 * k + l]))
}

/// oracle: closed-form the covariance of two oscillators under one white noise, from the Lyapunov
/// equation (`lyapunov_two`), less the band's tails: two modes 5% apart at ζ = 0.02, where the cross
/// term `E[q₁ q₂]` is about 40% of `E[q₁²]`. The sum `q₁ + q₂` and the difference `q₁ − q₂` differ by
/// four times the cross term; the square root of the sum of squares (no cross term) gets both wrong by
/// tens of percent.
#[test]
fn two_close_modes_keep_the_cross_term() {
    let (f, gamma, zeta, w, f_a, f_b) = ([100.0, 105.0], [1.0, 1.0], 0.02, 0.04, 0.1, 1e5);
    let modes = synthetic(&f, &[[gamma[0], 0.0, 0.0], [gamma[1], 0.0, 0.0]]);
    let shake = BaseShake {
        direction: X,
        damping: Ratio::new(zeta),
        spectrum: flat(f_a, f_b, w),
    };
    let response = base_shake(&modes, &shake).expect("response");
    let p = lyapunov_two(f, gamma, zeta, w);
    let omega = f.map(|v| 2.0 * PI * v);
    println!(
        "two modes: E[q1²] = {:e}, E[q2²] = {:e}, E[q1 q2] = {:e} m² (cross / E[q1²] = {})",
        p[0][0],
        p[2][2],
        p[0][2],
        p[0][2] / p[0][0]
    );
    for c in [[1.0, 1.0], [1.0, -1.0], [1.0, 0.0], [0.3, 2.0]] {
        let infinite = c[0] * c[0] * p[0][0] + c[1] * c[1] * p[2][2] + 2.0 * c[0] * c[1] * p[0][2];
        let low = w
            * f_a
            * (c[0] * gamma[0] / omega[0].powi(2) + c[1] * gamma[1] / omega[1].powi(2)).powi(2);
        let high = w / (3.0 * (2.0 * PI).powi(4) * f_b.powi(3))
            * (c[0] * gamma[0] + c[1] * gamma[1]).powi(2);
        let want = (infinite - low - high).sqrt();
        let srss = (c[0] * c[0] * p[0][0] + c[1] * c[1] * p[2][2]).sqrt();
        let got = rms_x(&response, &c);
        let rel = (got - want) / want;
        println!(
            "two modes, {c:?}: {got} m, closed form {want} m (rel {rel:e}); without the cross term {srss} m"
        );
        assert!(
            rel.abs() <= SHAKE_QUADRATURE_REL,
            "{c:?}: {got} m, want {want} m (rel {rel:e})"
        );
    }
}

/// oracle: closed-form a spectrum given as a table is straight on log-log axes between its points, so on
/// a segment `S = S₀ (f / f₀)^k` with `k = ln(S₁ / S₀) / ln(f₁ / f₀)` and `∫ S df = S₀ f₀ / (k + 1) ·
/// ((f₁ / f₀)^(k+1) − 1)`; the input's RMS is the square root of the sum. A table of two equal levels is
/// the flat spectrum over its band, to the bit.
#[test]
fn a_table_spectrum_is_straight_on_log_log_axes() {
    let table = [(20.0, 0.01), (80.0, 0.04), (350.0, 0.04), (2000.0, 0.01)];
    let modes = synthetic(&[150.0, 900.0], &[[1.0, 0.0, 0.0], [0.5, 0.0, 0.0]]);
    let shake = |spectrum| BaseShake {
        direction: X,
        damping: Ratio::new(0.05),
        spectrum,
    };
    let spectrum = Spectrum::Table(
        table
            .iter()
            .map(|&(f, s)| (Frequency::new(f), AccelerationPsd::new(s)))
            .collect(),
    );
    let response = base_shake(&modes, &shake(spectrum)).expect("response");
    let mut ms = 0.0;
    for pair in table.windows(2) {
        let ((f0, s0), (f1, s1)) = (pair[0], pair[1]);
        let k = (s1 / s0).ln() / (f1 / f0).ln();
        ms += s0 * f0 / (k + 1.0) * ((f1 / f0).powf(k + 1.0) - 1.0);
    }
    let (got, want) = (response.input_rms().value(), ms.sqrt());
    println!("table input RMS {got} m/s², closed form {want} m/s²");
    assert!(
        ((got - want) / want).abs() <= SHAKE_QUADRATURE_REL,
        "{got} m/s², want {want}"
    );
    assert_eq!(response.band().map(Frequency::value), [20.0, 2000.0]);

    let level = 0.02;
    let as_table = Spectrum::Table(vec![
        (Frequency::new(20.0), AccelerationPsd::new(level)),
        (Frequency::new(2000.0), AccelerationPsd::new(level)),
    ]);
    let a = base_shake(&modes, &shake(as_table)).expect("table");
    let b = base_shake(&modes, &shake(flat(20.0, 2000.0, level))).expect("flat");
    for c in [[1.0, 0.0], [0.0, 1.0], [1.0, 1.0]] {
        assert_eq!(rms_x(&a, &c), rms_x(&b, &c));
    }
    assert_eq!(a.input_rms(), b.input_rms());
}

/// oracle: closed-form an Euler–Bernoulli cantilever's first mode, mass-normalised, has the tip value
/// `2 / √m` and the participation `√m · 2 σ₁ / (β₁ L)` (`∫₀ᴸ φ dx = 2 σ / β` for the shape of unit mean
/// square, whose tip value is 2), so the tip's relative displacement under a base shake along the bending
/// direction, the response truncated to that one mode, is `4 σ₁ / (β₁ L) ≈ 1.566` times Miles' value at
/// the mode's frequency (the computed one: the frequency's own error is `tests/modes.rs`'s). A 10 × 20 ×
/// 200 mm bar clamped at z = 0, bending first across its 10 mm side (along x).
#[test]
fn a_cantilever_tip_under_one_mode_is_miles_times_its_participation() {
    let mesh: VolumeMesh = promote_tet10(kuhn_box([2, 4, 40], 5.0));
    let material = ElasticMaterial {
        e: Stress::new(70e9),
        nu: Ratio::new(0.3),
        alpha: Cte::new(0.0),
    };
    let held: Vec<(usize, Axis)> = mesh
        .nodes
        .iter()
        .enumerate()
        .filter(|(_, p)| p.z.value() == 0.0)
        .flat_map(|(n, _)| [Axis::X, Axis::Y, Axis::Z].map(|a| (n, a)))
        .collect();
    let modes = solve_modes(
        &mesh,
        &vec![material; mesh.tets.len()],
        &vec![Density::new(2700.0); mesh.tets.len()],
        &held,
        1,
    )
    .expect("modes");
    let tip = mesh
        .nodes
        .iter()
        .position(|p| p.x.value() == 5.0 && p.y.value() == 10.0 && p.z.value() == 200.0)
        .expect("the tip's centre node");
    let (zeta, w, f_a, f_b) = (0.05, 0.04, 1.0, 1e4);
    let shake = BaseShake {
        direction: X,
        damping: Ratio::new(zeta),
        spectrum: flat(f_a, f_b, w),
    };
    let response = base_shake(&modes, &shake).expect("response");
    let shape = [modes.shape[0][tip]];
    let got = response.rms(&shape).expect("rms")[0].m();

    let beta_l: f64 = 1.8751;
    let sigma = (beta_l.sinh() - beta_l.sin()) / (beta_l.cosh() + beta_l.cos());
    let f_1 = modes.frequency[0].value();
    let want = 4.0 * sigma / beta_l * miles_band_ms(f_1, zeta, w, f_a, f_b).sqrt();
    let rel = (got - want) / want;
    println!(
        "cantilever tip at {f_1} Hz: {got} m RMS, 4σ/(βL) = {} times Miles = {want} m, rel {rel:e}",
        4.0 * sigma / beta_l
    );
    assert!(
        rel.abs() <= SHAKE_TIP_REL,
        "tip RMS {got} m, want {want} m (rel {rel:e})"
    );
}

/// oracle: spec ADR-0066: a shake the response cannot answer is refused with what is wrong.
#[test]
fn bad_shakes_are_refused() {
    let modes = synthetic(&[100.0, 200.0], &[[1.0, 0.0, 0.0], [0.5, 0.0, 0.0]]);
    let good = || BaseShake {
        direction: X,
        damping: Ratio::new(0.05),
        spectrum: flat(10.0, 1000.0, 0.01),
    };
    assert!(base_shake(&modes, &good()).is_ok());
    let refused = |shake: BaseShake, modes: &Modes, what: &str| {
        let err = base_shake(modes, &shake).expect_err(what);
        assert!(matches!(err, Error::BaseShake { .. }), "{what}: {err:?}");
        println!("{what}: {err}");
    };

    let mut rigid = modes.clone();
    rigid.rigid = 1;
    rigid.frequency[0] = Frequency::new(0.0);
    refused(good(), &rigid, "a rigid-body mode");
    refused(good(), &synthetic(&[], &[]), "no mode");
    for zeta in [0.0, -0.1, 1.0, f64::NAN] {
        let mut s = good();
        s.damping = Ratio::new(zeta);
        refused(s, &modes, &format!("damping {zeta}"));
    }
    for d in [[0.0; 3], [f64::NAN, 0.0, 1.0], [f64::INFINITY, 0.0, 0.0]] {
        let mut s = good();
        s.direction = d.map(Ratio::new);
        refused(s, &modes, &format!("direction {d:?}"));
    }
    for (from, to, level) in [
        (100.0, 100.0, 0.01),
        (100.0, 10.0, 0.01),
        (0.0, 100.0, 0.01),
        (10.0, 100.0, 0.0),
        (10.0, f64::INFINITY, 0.01),
    ] {
        let mut s = good();
        s.spectrum = flat(from, to, level);
        refused(s, &modes, &format!("band {from}..{to} at {level}"));
    }
    for table in [
        vec![(10.0, 0.01)],
        vec![(10.0, 0.01), (10.0, 0.02)],
        vec![(10.0, 0.01), (100.0, 0.02), (50.0, 0.01)],
        vec![(10.0, 0.01), (100.0, -0.02)],
        vec![(-10.0, 0.01), (100.0, 0.02)],
    ] {
        let mut s = good();
        s.spectrum = Spectrum::Table(
            table
                .iter()
                .map(|&(f, v)| (Frequency::new(f), AccelerationPsd::new(v)))
                .collect(),
        );
        refused(s, &modes, &format!("table {table:?}"));
    }
    // A combination of the wrong length is refused by the response, not read short.
    let response = base_shake(&modes, &good()).expect("response");
    let err = response
        .rms(&[[Ratio::new(1.0); 3]])
        .expect_err("one coefficient for two modes");
    assert!(matches!(err, Error::BaseShake { .. }), "{err:?}");
}

/// oracle: property (plan #3682) the variance of q₁ ± q₂ is C₁₁ + C₂₂ ± 2C₁₂.
/// Opposite participation in the two close modes makes their covariance negative.
#[test]
fn modal_covariance_matches_two_mode_rms_projections_in_square_millimeters() {
    let modes = synthetic(&[100.0, 105.0], &[[1.0, 0.0, 0.0], [-0.5, 0.0, 0.0]]);
    let shake = BaseShake {
        direction: X,
        damping: Ratio::new(0.02),
        spectrum: flat(20.0, 2000.0, 0.04),
    };
    let response = base_shake(&modes, &shake).expect("response");
    let entry = |i, j| -> rumi_core::Area { response.modal_covariance(i, j).expect("mode pair") };
    let a = entry(0, 0).value();
    let b = entry(1, 1).value();
    let cross = entry(0, 1).value();
    assert!(cross < 0.0);
    assert_eq!(entry(0, 1), entry(1, 0));

    for sign in [1.0, -1.0] {
        let shape = [[1.0, 0.0, 1.0], [0.0, 1.0, sign]].map(|v| v.map(Ratio::new));
        let rms = response.rms(&shape).expect("RMS projections");
        for (variance, length) in [a, b, a + b + 2.0 * sign * cross].into_iter().zip(rms) {
            let expected = length.value().powi(2);
            assert!((variance - expected).abs() <= SHAKE_QUADRATURE_REL * expected);
        }
    }
    for (i, j) in [(2, 0), (0, 2), (usize::MAX, 1), (1, usize::MAX)] {
        assert_eq!(response.modal_covariance(i, j), None);
    }
}
