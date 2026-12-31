//! oracle: closed-form the axial frequencies of a free bar, f_n = (n / 2L) √(E/ρ), its six rigid-body
//! modes at zero, and a cantilever's bending frequencies and effective masses from Euler–Bernoulli
//! beam theory (β_n L = 1.8751, 4.6941; Blevins, *Formulas for Natural Frequency and Mode Shape*,
//! table 8-1); property the modes are orthogonal in the mass matrix and in the stiffness matrix, and
//! with a consistent mass the frequencies fall under refinement of a nested mesh.
//!
//! Roadmap row `modal` (R16), ADR-0066. Bars of Kuhn tetrahedra (`tests/blocks`), Tet4 and Tet10.

mod blocks;
mod tolerances;

use blocks::{kuhn_box, promote_tet10};
use rumi_core::{Acceleration, BodyForce, Cte, Density, Force, Length, Ratio, Stress, Temperature};
use rumi_fem::{
    ElasticMaterial, Error, Loads, MassQuadrature, Modes, inertia_force, reactions, solve_modes,
    solve_modes_with,
};
use rumi_mesh::{Axis, VolumeMesh};
use tolerances::{
    AXIAL_FREQUENCY_REL, AXIAL_SHAPE_MIN, CANTILEVER_F1_REL, CANTILEVER_F2_REL,
    CANTILEVER_MASS_REL, LAYER_SHEAR_REL, MASS_REL, MODE_K_ORTHO_REL, MODE_M_ORTHO_REL,
};

/// Aluminium-like: Pa, kg/m³.
const E_PA: f64 = 70e9;
const RHO: f64 = 2700.0;

const AXES: [Axis; 3] = [Axis::X, Axis::Y, Axis::Z];

fn material(mesh: &VolumeMesh, nu: f64) -> Vec<ElasticMaterial> {
    let m = ElasticMaterial {
        e: Stress::new(E_PA),
        nu: Ratio::new(nu),
        alpha: Cte::new(0.0),
    };
    vec![m; mesh.tets.len()]
}

fn density(mesh: &VolumeMesh) -> Vec<Density> {
    vec![Density::new(RHO); mesh.tets.len()]
}

/// Every component of every node on the plane z = 0: a clamped end.
fn clamped_base(mesh: &VolumeMesh) -> Vec<(usize, Axis)> {
    let mut held = Vec::new();
    for (n, p) in mesh.nodes.iter().enumerate() {
        if p.z.value() == 0.0 {
            held.extend(AXES.map(|a| (n, a)));
        }
    }
    held
}

/// `M φ` for a shape, as numbers in kg (the shape is dimensionless): `inertia_force` of the shape read
/// as an acceleration field.
fn mass_times(mesh: &VolumeMesh, shape: &[[Ratio; 3]]) -> Vec<[f64; 3]> {
    let a: Vec<[Acceleration; 3]> = shape
        .iter()
        .map(|n| n.map(|c| Acceleration::new(c.value())))
        .collect();
    inertia_force(mesh, &density(mesh), &a)
        .expect("inertia_force")
        .iter()
        .map(|n| n.map(Force::value))
        .collect()
}

/// `K φ` for a shape, as numbers in N/m: `reactions` of the shape read as a displacement in m, with no
/// load.
fn stiffness_times(mesh: &VolumeMesh, nu: f64, shape: &[[Ratio; 3]]) -> Vec<[f64; 3]> {
    let u: Vec<[Length; 3]> = shape
        .iter()
        .map(|n| n.map(|c| Length::from_m(c.value())))
        .collect();
    let n = mesh.nodes.len();
    let loads = Loads {
        temperature: &vec![Temperature::new(293.15); n],
        t_ref: Temperature::new(293.15),
        body_force: &vec![[BodyForce::new(0.0); 3]; n],
    };
    reactions(mesh, &material(mesh, nu), &loads, &u)
        .expect("reactions")
        .iter()
        .map(|n| n.map(Force::value))
        .collect()
}

fn dot(a: &[[Ratio; 3]], b: &[[f64; 3]]) -> f64 {
    a.iter()
        .zip(b)
        .map(|(p, q)| (0..3).map(|c| p[c].value() * q[c]).sum::<f64>())
        .sum()
}

fn hz(modes: &Modes) -> Vec<f64> {
    modes.frequency.iter().map(|f| f.value()).collect()
}

/// A free bar, 10 × 10 × 40 mm, of 2 × 2 × 8 cells as Tet10, ν = 0.
fn free_bar() -> VolumeMesh {
    promote_tet10(kuhn_box([2, 2, 8], 5.0))
}

/// oracle: closed-form a free bar's axial modes are u_z = cos(n π z / L) at f_n = (n / 2L) √(E/ρ) when
/// ν = 0 (no lateral strain, so the bar is one-dimensional), and a body no support holds has six
/// rigid-body modes at zero frequency. Zero is judged by the solver against `tr(K) / tr(M)`
/// (`rumi_core::tolerance::MODAL_RIGID`, ADR-0066) and reported as exactly 0 Hz.
#[test]
fn a_free_bar_has_six_rigid_modes_and_its_axial_frequencies() {
    let mesh = free_bar();
    let length = 0.040;
    let speed = (E_PA / RHO).sqrt();
    let modes = solve_modes(&mesh, &material(&mesh, 0.0), &density(&mesh), &[], 24).expect("modes");
    let f = hz(&modes);
    assert_eq!(modes.rigid, 6, "frequencies {f:?}");
    for (i, fi) in f.iter().enumerate().take(6) {
        assert_eq!(*fi, 0.0, "rigid mode {i} is reported at {fi} Hz");
    }
    assert!(f[6] > 0.0, "the first elastic mode is at {} Hz", f[6]);
    assert!(f.windows(2).all(|w| w[0] <= w[1]), "not ascending: {f:?}");

    // The n-th axial mode is the elastic mode nearest in shape to u = (0, 0, cos(n π z / L)): the cosine
    // of the angle between the two as nodal vectors. A bending mode of this bar near an axial frequency
    // (its second pair is 0.3% below the first axial mode) mixes with it a little on a mesh that is
    // not symmetric, so the match is near one, not one.
    for k in 1..=2 {
        let closed: Vec<f64> = mesh
            .nodes
            .iter()
            .map(|p| (k as f64 * std::f64::consts::PI * p.z.m() / length).cos())
            .collect();
        let closed_norm = closed.iter().map(|c| c * c).sum::<f64>().sqrt();
        let likeness = |i: usize| -> f64 {
            let shape = &modes.shape[i];
            let along: f64 = shape
                .iter()
                .zip(&closed)
                .map(|(n, c)| n[2].value() * c)
                .sum();
            let size: f64 = shape
                .iter()
                .map(|n| n.iter().map(|c| c.value().powi(2)).sum::<f64>())
                .sum::<f64>()
                .sqrt();
            along.abs() / (size * closed_norm)
        };
        let i = (6..f.len())
            .max_by(|&a, &b| likeness(a).total_cmp(&likeness(b)))
            .expect("an elastic mode");
        let want = k as f64 * speed / (2.0 * length);
        let rel = (f[i] - want) / want;
        println!(
            "free bar: axial mode {k} is mode {i} (likeness {}): {} Hz, closed form {want} Hz, rel {rel:e}",
            likeness(i),
            f[i]
        );
        assert!(
            likeness(i) >= AXIAL_SHAPE_MIN,
            "axial mode {k}: the nearest mode, {i}, is only {} like cos({k} π z / L)",
            likeness(i)
        );
        assert!(
            rel.abs() <= AXIAL_FREQUENCY_REL,
            "axial mode {k}: {} Hz, want {want} Hz (rel {rel:e})",
            f[i]
        );
    }
    println!(
        "free bar: 6 rigid modes at 0 Hz, first elastic {} Hz, {} iterations, largest residual {:e}",
        f[6],
        modes.iterations,
        modes.residual.iter().map(|r| r.value()).fold(0.0, f64::max)
    );
}

/// The cantilever of the bending test: 10 × 10 × 200 mm (slenderness 20), 2 × 2 × 40 cells as Tet10,
/// clamped at z = 0, ν = 0.3.
fn cantilever() -> VolumeMesh {
    promote_tet10(kuhn_box([2, 2, 40], 5.0))
}

const CANTILEVER_NU: f64 = 0.3;

/// Euler–Bernoulli: `f_n = (β_n L)² / (2π L²) · √(E I / (ρ A))`, with `I / A = h² / 12` for a square
/// section of side `h`.
fn euler_bernoulli_hz(beta_l: f64, length: f64, side: f64) -> f64 {
    beta_l * beta_l / (2.0 * std::f64::consts::PI * length * length)
        * (E_PA / RHO * side * side / 12.0).sqrt()
}

/// oracle: closed-form Euler–Bernoulli, β₁L = 1.8751 and β₂L = 4.6941. A square bar bends in two planes
/// at the same frequency, so the lowest four modes are two pairs. The beam theory leaves out shear and
/// rotary inertia, which lower a mode by about half of (β r)² (1 + E / (κ G)), r² = h² / 12, κ = 5/6:
/// 0.15% for the first mode and 0.95% for the second at this slenderness (`CANTILEVER_F1_REL`,
/// `CANTILEVER_F2_REL`).
#[test]
fn a_cantilever_bends_at_the_euler_bernoulli_frequencies() {
    let mesh = cantilever();
    let (length, side) = (0.200, 0.010);
    let modes = solve_modes(
        &mesh,
        &material(&mesh, CANTILEVER_NU),
        &density(&mesh),
        &clamped_base(&mesh),
        4,
    )
    .expect("modes");
    let f = hz(&modes);
    assert_eq!(modes.rigid, 0, "a clamped bar has no rigid mode: {f:?}");
    for (pair, (beta_l, tol)) in [(1.8751, CANTILEVER_F1_REL), (4.6941, CANTILEVER_F2_REL)]
        .into_iter()
        .enumerate()
    {
        let want = euler_bernoulli_hz(beta_l, length, side);
        for i in [2 * pair, 2 * pair + 1] {
            let rel = (f[i] - want) / want;
            println!(
                "cantilever: mode {i} at {} Hz, Euler–Bernoulli {want} Hz, rel {rel:e}",
                f[i]
            );
            assert!(
                rel.abs() <= tol,
                "mode {i}: {} Hz, want {want} Hz within {tol} (rel {rel:e})",
                f[i]
            );
        }
    }
    println!(
        "cantilever: {} iterations, largest residual {:e}",
        modes.iterations,
        modes.residual.iter().map(|r| r.value()).fold(0.0, f64::max)
    );
}

/// Given cantilevers 10 mm square and 1300 and 2000 mm long, whose first eigenvalue is so far below the mesh's own scale that rounding moves it
/// by more than `MODAL_EIGENVALUE` of itself in every iteration; when the first pair of modes is asked for; then it is found, and it is
/// Euler–Bernoulli's (#3528: both were refused, with a residual a hundred times better than asked).
/// oracle: closed-form Euler–Bernoulli, β₁L = 1.8751 (`CANTILEVER_F1_REL`; shear and rotary inertia are smaller still for so slender a bar)
#[test]
fn a_slender_cantilever_bends_at_the_euler_bernoulli_frequency() {
    for cells in [130, 200] {
        let mesh = promote_tet10(kuhn_box([1, 1, cells], 10.0));
        let length = cells as f64 * 0.010;
        let modes = solve_modes(
            &mesh,
            &material(&mesh, CANTILEVER_NU),
            &density(&mesh),
            &clamped_base(&mesh),
            2,
        )
        .unwrap_or_else(|e| panic!("{length} m: {e}"));
        assert_eq!(modes.rigid, 0, "{length} m: {:?}", hz(&modes));
        let want = euler_bernoulli_hz(1.8751, length, 0.010);
        for f in hz(&modes) {
            println!(
                "{length} m: {f} Hz, Euler–Bernoulli {want} Hz, {} iterations",
                modes.iterations
            );
            assert!(
                (f - want).abs() <= CANTILEVER_F1_REL * want,
                "{length} m: {f} Hz, want {want} Hz"
            );
        }
    }
}

/// A bar 10 mm square and `cells · step` mm long, one cell across, its cells drawn out to `step` mm along it.
fn drawn_out_bar(cells: usize, step: f64) -> VolumeMesh {
    let mut mesh = kuhn_box([1, 1, cells], 10.0);
    for node in &mut mesh.nodes {
        node.z = Length::new(node.z.value() * step / 10.0);
    }
    promote_tet10(mesh)
}

/// Given a cantilever 10 mm square and 4 m long, whose first eigenvalue is under `MODAL_RIGID` of the mesh's own scale; when 2 and 4 modes are
/// asked for; then none is a rigid-body mode, for the end is held, and each is Euler–Bernoulli's (#3606: the first pair was reported at 0 Hz).
/// oracle: closed-form Euler–Bernoulli, β₁L = 1.8751 and β₂L = 4.6941 (`CANTILEVER_F1_REL`)
#[test]
fn a_held_part_has_no_rigid_mode_however_low_its_frequency() {
    let mesh = drawn_out_bar(100, 40.0);
    let held = clamped_base(&mesh);
    for count in [2, 4] {
        let modes = solve_modes(
            &mesh,
            &material(&mesh, CANTILEVER_NU),
            &density(&mesh),
            &held,
            count,
        )
        .unwrap_or_else(|e| panic!("{count} modes: {e}"));
        println!(
            "{count} modes: {:?} Hz, {} iterations",
            hz(&modes),
            modes.iterations
        );
        assert_eq!(modes.rigid, 0, "{:?}", hz(&modes));
        for (i, f) in hz(&modes).into_iter().enumerate() {
            let want = euler_bernoulli_hz([1.8751, 4.6941][i / 2], 4.0, 0.010);
            assert!(
                (f - want).abs() <= CANTILEVER_F1_REL * want,
                "mode {i}: {f} Hz, want {want} Hz"
            );
        }
    }
}

/// Given a held cantilever so long that rounding hides its first frequency; when its modes are asked for; then the solve is refused and says that
/// mode 1 is too low, instead of a made-up frequency or 0 Hz.
/// oracle: closed-form the eigenvalue goes with the inverse fourth power of the length: at 16 m it is 1/256 of the 4 m bar's, 4e-15 of the mesh's scale
#[test]
fn a_frequency_that_rounding_hides_is_refused() {
    let mesh = drawn_out_bar(40, 400.0);
    let (m, rho) = (material(&mesh, CANTILEVER_NU), density(&mesh));
    match solve_modes(&mesh, &m, &rho, &clamped_base(&mesh), 1) {
        Err(Error::Modes { detail }) => {
            println!("{detail}");
            for part in [
                "mode 1 is too low",
                "tr(K) / tr(M) of what moves in it",
                "the supports leave 0 of those",
            ] {
                assert!(detail.contains(part), "{part}: {detail}");
            }
        }
        other => panic!("want a refusal, got {:?}", other.map(|m| hz(&m))),
    }
}

/// `one` and a copy of it moved by `offset` mm, which share the nodes that fall on each other.
fn joined(one: &VolumeMesh, offset: [f64; 3]) -> VolumeMesh {
    let mut two = one.clone();
    let place: Vec<usize> = one
        .nodes
        .iter()
        .map(|p| {
            let mut moved = *p;
            moved.x = Length::new(p.x.value() + offset[0]);
            moved.y = Length::new(p.y.value() + offset[1]);
            moved.z = Length::new(p.z.value() + offset[2]);
            let same = two.nodes.iter().position(|q| *q == moved);
            same.unwrap_or_else(|| {
                two.nodes.push(moved);
                two.nodes.len() - 1
            })
        })
        .collect();
    two.tets
        .extend(one.tets.iter().map(|t| t.map(|n| place[n])));
    two.regions.extend(one.regions.iter().cloned());
    two
}

/// Given two boxes of 10 × 10 × 20 mm, the second beside the first with a gap, or meeting it along one edge or in one corner; when the first is
/// clamped, and when nothing is; then the rigid-body modes are the second one's 6, its turn about the edge, or its 3 about the corner, and 6
/// more with nothing held, all at exactly 0 Hz, and the next mode is an elastic one.
/// oracle: closed-form the motions between two rigid bodies: 6 without a joint, 1 at a hinge, 3 at a ball joint
#[test]
fn a_loose_part_keeps_its_rigid_modes_beside_a_held_one() {
    for (offset, between) in [
        ([15.0, 0.0, 0.0], 6),
        ([10.0, 10.0, 0.0], 1),
        ([10.0, 10.0, 20.0], 3),
    ] {
        let one = kuhn_box([2, 2, 4], 5.0);
        let two = joined(&one, offset);
        let first = one.nodes.len();
        let fixed: Vec<(usize, Axis)> = clamped_base(&one);
        assert!(fixed.iter().all(|(n, _)| *n < first));
        // The edge along z meets the clamped end in one node, which a hinge leaves where it is.
        for (held, want) in [(fixed, between), (Vec::new(), between + 6)] {
            let modes = solve_modes(&two, &material(&two, 0.3), &density(&two), &held, want + 2)
                .unwrap_or_else(|e| panic!("{offset:?}: {e}"));
            assert_eq!(modes.rigid, want, "{offset:?}: {:?}", hz(&modes));
            assert!(hz(&modes)[..want].iter().all(|f| *f == 0.0));
            assert!(hz(&modes)[want] > 1.0, "{offset:?}: {:?}", hz(&modes));
        }
    }
}

/// Given two boxes of 20 mm that meet along one edge whose nodes lie off a straight line by 1e-8 of that, as rounded coordinates do; when nothing
/// holds them; then they turn about the edge: 7 rigid-body modes, as with a straight edge (review of #3606: refused as too low).
/// oracle: closed-form a hinge leaves 1 motion between two bodies; the stiffness against turning goes with the square of the offset, 1e-16 of
/// the boxes' own, which rounding hides
#[test]
fn a_hinge_line_that_is_straight_to_rounding_still_turns() {
    let one = kuhn_box([2, 2, 4], 5.0);
    let mut two = joined(&one, [10.0, 10.0, 0.0]);
    let off = [0.0, 1.0, -1.0, 0.5, -0.3];
    let on_edge = |p: &rumi_core::Point3| p.x.value() == 10.0 && p.y.value() == 10.0;
    for (node, off) in two.nodes.iter_mut().filter(|p| on_edge(p)).zip(off) {
        node.x = Length::new(node.x.value() + off * 1e-8 * 20.0);
    }
    let modes = solve_modes(&two, &material(&two, 0.3), &density(&two), &[], 8).expect("modes");
    assert_eq!(modes.rigid, 7, "{:?}", hz(&modes));
}

/// Given a cantilever 1 mm square and 240 mm long in cells of 1 × 1 × 2 mm beside a clamped cube of 600 mm and 19,000 kg/m³ in cells of 200 mm, whose
/// weight brings the mesh's scale `tr(K) / tr(M)` far below the bar's own; when 2 and 4 modes are asked for; then the bar's are found, for the
/// rounding of a mode is that of the part that moves in it (review of #3528: 2 modes refused after 300 iterations).
/// oracle: reference the same bar without the cube, whose own first mode, at 379 Hz, is above the bar's fourth, at 276 Hz
#[test]
fn a_light_part_beside_a_heavy_one_keeps_its_modes() {
    let mut bar = kuhn_box([1, 1, 120], 1.0);
    for node in &mut bar.nodes {
        node.z = Length::new(2.0 * node.z.value());
    }
    let mut both = bar.clone();
    let cube = kuhn_box([3, 3, 3], 200.0);
    let first = both.nodes.len();
    both.nodes.extend(cube.nodes.iter().map(|p| {
        let mut moved = *p;
        moved.x = Length::new(p.x.value() + 50.0);
        moved
    }));
    both.tets
        .extend(cube.tets.iter().map(|t| t.map(|n| n + first)));
    both.regions.extend(cube.regions.iter().cloned());
    let mut rho = density(&bar);
    rho.resize(both.tets.len(), Density::new(19_000.0));
    for count in [2, 4] {
        let alone = solve_modes(
            &bar,
            &material(&bar, 0.3),
            &density(&bar),
            &clamped_base(&bar),
            count,
        )
        .expect("the bar alone");
        let modes = solve_modes(
            &both,
            &material(&both, 0.3),
            &rho,
            &clamped_base(&both),
            count,
        )
        .unwrap_or_else(|e| panic!("{count} modes: {e}"));
        println!(
            "{count} modes: {:?} Hz, {} iterations",
            hz(&modes),
            modes.iterations
        );
        assert_eq!(modes.rigid, 0);
        for (got, want) in hz(&modes).into_iter().zip(hz(&alone)) {
            assert!(
                (got - want).abs() <= CANTILEVER_F1_REL * want,
                "{got} Hz, alone {want} Hz"
            );
        }
    }
}

/// Given a plate of 20 × 20 × 1 mm held over its whole lower face, whose lowest modes all shear it through its thickness and lie within a few
/// percent of each other, many more of them than the block has guard vectors; when the first mode is asked for; then it is found, near the
/// frequency at which an unbounded layer shears (#3528: refused after 300 iterations).
/// oracle: closed-form a layer of thickness `h` held on one side shears at `√(G/ρ) / 4h`, a quarter wave (`LAYER_SHEAR_REL`)
#[test]
fn a_thin_plate_held_over_its_face_shears_through_its_thickness() {
    let mesh = promote_tet10(kuhn_box([20, 20, 1], 1.0));
    let modes = solve_modes(
        &mesh,
        &material(&mesh, CANTILEVER_NU),
        &density(&mesh),
        &clamped_base(&mesh),
        1,
    )
    .expect("the first mode");
    let shear_modulus = E_PA / (2.0 * (1.0 + CANTILEVER_NU));
    let want = (shear_modulus / RHO).sqrt() / (4.0 * 0.001);
    let got = modes.frequency[0].value();
    println!(
        "plate: {got} Hz, a layer {want} Hz, {} iterations",
        modes.iterations
    );
    assert!(
        (got - want).abs() <= LAYER_SHEAR_REL * want,
        "{got} Hz, want {want} Hz"
    );
}

/// oracle: closed-form the effective mass of an Euler–Bernoulli cantilever's bending mode along the
/// bending direction is `4 σ_n² / (β_n L)²` of its mass, σ_n = (sinh βL − sin βL) / (cosh βL + cos βL):
/// 0.6131 for the first mode and 0.1883 for the second. The two planes share a frequency, so each pair
/// of modes carries that share along x and along y together, and none along the axis. The total mass is
/// ρ V.
#[test]
fn a_cantilever_mode_carries_its_effective_mass() {
    let mesh = cantilever();
    let mass = RHO * 0.010 * 0.010 * 0.200;
    let modes = solve_modes(
        &mesh,
        &material(&mesh, CANTILEVER_NU),
        &density(&mesh),
        &clamped_base(&mesh),
        4,
    )
    .expect("modes");
    assert!(
        (modes.total_mass.value() - mass).abs() <= MASS_REL * mass,
        "total mass {} kg, want {mass}",
        modes.total_mass.value()
    );
    for (pair, beta_l) in [1.8751_f64, 4.6941].into_iter().enumerate() {
        let sigma = (beta_l.sinh() - beta_l.sin()) / (beta_l.cosh() + beta_l.cos());
        let want = 4.0 * sigma * sigma / (beta_l * beta_l) * mass;
        let (even, odd) = (
            &modes.effective_mass[2 * pair],
            &modes.effective_mass[2 * pair + 1],
        );
        for (axis, (a, b)) in even.iter().zip(odd.iter()).enumerate().take(2) {
            let got: f64 = a.value() + b.value();
            println!(
                "cantilever: pair {pair} carries {got} kg along axis {axis}, closed form {want} kg"
            );
            assert!(
                (got - want).abs() <= CANTILEVER_MASS_REL * mass,
                "pair {pair}, axis {axis}: effective mass {got} kg, want {want} kg"
            );
        }
        for i in [2 * pair, 2 * pair + 1] {
            let along = modes.effective_mass[i][2].value();
            assert!(
                along <= CANTILEVER_MASS_REL * mass,
                "bending mode {i} carries {along} kg along the axis"
            );
            // The effective mass is the participation squared, for a modal mass of 1 kg.
            for axis in 0..3 {
                let gamma = modes.participation[i][axis].value();
                assert_eq!(modes.effective_mass[i][axis].value(), gamma * gamma);
            }
        }
    }
}

/// oracle: property the modes are M-orthonormal, `φ_iᵀ M φ_j = δ_ij` (a modal mass of 1 kg), and
/// K-orthogonal, `φ_iᵀ K φ_j = (2π f_i)² δ_ij`, to round-off scaled by the eigenvalue. Checked with the
/// mass and the stiffness the crate's other functions build (`inertia_force`, `reactions`), on a held
/// body and on a free one (whose rigid modes have `φᵀ K φ = 0`).
#[test]
fn modes_are_orthogonal_in_the_mass_and_in_the_stiffness() {
    let cases = [
        ("cantilever", cantilever(), CANTILEVER_NU, true, 6),
        ("free bar", free_bar(), 0.0, false, 12),
    ];
    for (name, mesh, nu, clamped, count) in cases {
        let held = if clamped {
            clamped_base(&mesh)
        } else {
            Vec::new()
        };
        let modes =
            solve_modes(&mesh, &material(&mesh, nu), &density(&mesh), &held, count).expect("modes");
        // A held component stays where it is.
        for shape in &modes.shape {
            for &(n, axis) in &held {
                assert_eq!(shape[n][axis as usize].value(), 0.0);
            }
        }
        let lambda: Vec<f64> = hz(&modes)
            .iter()
            .map(|f| (2.0 * std::f64::consts::PI * f).powi(2))
            .collect();
        let first_elastic = lambda[modes.rigid];
        let m_phi: Vec<_> = modes.shape.iter().map(|s| mass_times(&mesh, s)).collect();
        let k_phi: Vec<_> = modes
            .shape
            .iter()
            .map(|s| stiffness_times(&mesh, nu, s))
            .collect();
        let (mut worst_m, mut worst_k) = (0.0_f64, 0.0_f64);
        for i in 0..count {
            for j in 0..count {
                let delta = if i == j { 1.0 } else { 0.0 };
                let m = dot(&modes.shape[i], &m_phi[j]);
                assert!(
                    (m - delta).abs() <= MODE_M_ORTHO_REL,
                    "{name}: φ_{i}ᵀ M φ_{j} = {m}"
                );
                worst_m = worst_m.max((m - delta).abs());
                let k = dot(&modes.shape[i], &k_phi[j]);
                let scale = lambda[i].max(lambda[j]).max(first_elastic);
                assert!(
                    (k - delta * lambda[i]).abs() <= MODE_K_ORTHO_REL * scale,
                    "{name}: φ_{i}ᵀ K φ_{j} = {k}, want {} (scale {scale})",
                    delta * lambda[i]
                );
                worst_k = worst_k.max((k - delta * lambda[i]).abs() / scale);
            }
        }
        println!(
            "{name}: {count} modes, worst |φᵀMφ − δ| = {worst_m:e}, worst |φᵀKφ − λδ| / λ = {worst_k:e}"
        );
    }
}

/// oracle: property with a consistent mass and a conforming mesh the eigenvalues are Rayleigh quotients
/// over a subspace, so a nested refinement (each Kuhn cell cut into eight) can only lower each one:
/// frequencies converge from above. A 10 × 10 × 100 mm cantilever, Tet4 and Tet10.
#[test]
fn frequencies_fall_under_refinement() {
    for (name, quadratic) in [("Tet4", false), ("Tet10", true)] {
        let mut previous: Option<Vec<f64>> = None;
        for (cells, h) in [([1, 1, 10], 10.0), ([2, 2, 20], 5.0), ([4, 4, 40], 2.5)] {
            let tet4 = kuhn_box(cells, h);
            let mesh = if quadratic { promote_tet10(tet4) } else { tet4 };
            let modes = solve_modes(
                &mesh,
                &material(&mesh, CANTILEVER_NU),
                &density(&mesh),
                &clamped_base(&mesh),
                4,
            )
            .expect("modes");
            let f = hz(&modes);
            println!(
                "{name} at {h} mm: {f:?} Hz ({} iterations)",
                modes.iterations
            );
            if let Some(coarse) = &previous {
                for (i, (fine, coarse)) in f.iter().zip(coarse).enumerate() {
                    assert!(
                        fine < coarse,
                        "{name}: mode {i} rose under refinement, {coarse} Hz to {fine} Hz"
                    );
                }
            }
            previous = Some(f);
        }
    }
}

/// oracle: property the solve is deterministic (a fixed starting block, ADR-0066): the same request
/// gives the same modes, bit for bit.
#[test]
fn the_same_request_gives_the_same_modes() {
    let mesh = promote_tet10(kuhn_box([1, 1, 4], 10.0));
    let solve = || {
        solve_modes(
            &mesh,
            &material(&mesh, CANTILEVER_NU),
            &density(&mesh),
            &clamped_base(&mesh),
            5,
        )
        .expect("modes")
    };
    assert_eq!(solve(), solve());
}

/// oracle: spec ADR-0066: a request the solve cannot meet is refused with what is wrong.
#[test]
fn bad_requests_are_refused() {
    let mesh = kuhn_box([1, 1, 1], 10.0);
    let (m, rho) = (material(&mesh, 0.3), density(&mesh));
    let free = 3 * mesh.nodes.len();
    for count in [0, free + 1] {
        let err = solve_modes(&mesh, &m, &rho, &[], count).expect_err("a bad mode count");
        assert!(matches!(err, Error::Modes { .. }), "{count}: {err:?}");
    }
    assert_eq!(
        solve_modes(&mesh, &m[1..], &rho, &[], 1),
        Err(Error::SourceLength {
            len: m.len() - 1,
            nodes: m.len()
        })
    );
    assert_eq!(
        solve_modes(&mesh, &m, &rho[1..], &[], 1),
        Err(Error::SourceLength {
            len: rho.len() - 1,
            nodes: rho.len()
        })
    );
    assert_eq!(
        solve_modes(&mesh, &m, &rho, &[(mesh.nodes.len(), Axis::X)], 1),
        Err(Error::NodeOutOfRange {
            node: mesh.nodes.len(),
            nodes: mesh.nodes.len()
        })
    );
    // Every component held: nothing is free to move.
    let all: Vec<(usize, Axis)> = (0..mesh.nodes.len())
        .flat_map(|n| AXES.map(|a| (n, a)))
        .collect();
    let err = solve_modes(&mesh, &m, &rho, &all, 1).expect_err("no free component");
    assert!(matches!(err, Error::Modes { .. }), "{err:?}");
    // The whole block is the whole space: every mode of a one-cell cube held on one face.
    let base = clamped_base(&mesh);
    let count = free - base.len();
    let modes = solve_modes(&mesh, &m, &rho, &base, count).expect("every mode");
    assert_eq!(modes.frequency.len(), count);
}

/// oracle: closed-form a mass integrated by the stiffness's rule (one point for Tet4, four for Tet10)
/// still sums `N_a` to one at every point, so a body keeps its mass ρ V and its six rigid-body modes;
/// property `MassQuadrature::Exact` is `solve_modes` to the bit. The two rules' frequencies are printed,
/// not compared: they differ at the order of the mesh's error (`rumi-ccx/tests/modal.rs` compares the
/// stiffness rule with CalculiX, which integrates the mass so).
#[test]
fn the_stiffness_rule_keeps_the_mass_and_the_rigid_modes() {
    for (name, mesh) in [
        ("Tet4", kuhn_box([2, 2, 8], 5.0)),
        ("Tet10", promote_tet10(kuhn_box([2, 2, 8], 5.0))),
    ] {
        let (m, rho) = (material(&mesh, 0.3), density(&mesh));
        let exact = solve_modes(&mesh, &m, &rho, &[], 8).expect("exact");
        assert_eq!(
            solve_modes_with(&mesh, &m, &rho, &[], 8, MassQuadrature::Exact).expect("exact"),
            exact
        );
        let reduced = solve_modes_with(&mesh, &m, &rho, &[], 8, MassQuadrature::StiffnessRule)
            .expect("stiffness rule");
        let mass = RHO * 10e-3 * 10e-3 * 40e-3;
        assert!(
            (reduced.total_mass.value() - mass).abs() <= MASS_REL * mass,
            "{name}: mass {} kg, want {mass}",
            reduced.total_mass.value()
        );
        assert_eq!(reduced.rigid, 6, "{name}: {:?}", hz(&reduced));
        println!(
            "{name}: first elastic mode {} Hz with the exact mass, {} Hz with the stiffness's rule",
            exact.frequency[6].value(),
            reduced.frequency[6].value()
        );
    }
}

/// Given a free box of 2 × 2 × 3 nodes (36 components) and a request for 24 of its modes, so the block
/// of 32 vectors reaches the top of the spectrum; when the modes are solved; then the solve succeeds with
/// six rigid modes, M-orthonormal shapes and the lowest elastic modes the solve of 8 modes gives (review
/// of row `modal`: the Rayleigh–Ritz step's `YᵀMY` was singular to round-off there).
/// oracle: property the modes of one pencil do not depend on how many are asked (within the stopping
/// rule's `MODAL_EIGENVALUE`); M-orthonormality and the rigid count of a free body (ADR-0066)
#[test]
fn a_block_that_reaches_the_top_of_the_spectrum_still_solves() {
    for (name, mesh) in [
        ("Tet4", kuhn_box([1, 1, 2], 5.0)),
        ("Tet10", promote_tet10(kuhn_box([1, 1, 1], 5.0))),
    ] {
        let (m, rho) = (material(&mesh, 0.3), density(&mesh));
        let free = 3 * mesh.nodes.len();
        let count = free * 2 / 3;
        let many = solve_modes(&mesh, &m, &rho, &[], count)
            .unwrap_or_else(|e| panic!("{name}: {count} of {free} modes: {e}"));
        let few = solve_modes(&mesh, &m, &rho, &[], 8).expect("8 modes");
        assert_eq!(many.rigid, 6, "{name}: {:?}", hz(&many));
        for i in 6..8 {
            let (a, b) = (many.frequency[i].value(), few.frequency[i].value());
            assert!(
                (a - b).abs() <= rumi_core::tolerance::MODAL_EIGENVALUE.ratio().value() * b,
                "{name}: mode {i}: {a} Hz with {count} asked, {b} Hz with 8"
            );
        }
        for i in 0..count {
            let mi = mass_times(&mesh, &many.shape[i]);
            for (j, shape_j) in many.shape.iter().enumerate().take(count) {
                let got: f64 = (shape_j.iter().zip(&mi))
                    .map(|(s, v)| (0..3).map(|c| s[c].value() * v[c]).sum::<f64>())
                    .sum();
                let want = if i == j { 1.0 } else { 0.0 };
                assert!(
                    (got - want).abs() <= MODE_M_ORTHO_REL,
                    "{name}: φ{i}ᵀ M φ{j} = {got}"
                );
            }
        }
        println!(
            "{name}: {count} of {free} modes in {} iterations, highest {} Hz",
            many.iterations,
            many.frequency[count - 1].value()
        );
    }
}

/// Given a box with 243 free components; when 101 modes are asked for and 101 allowed; then they are found, and the lowest are those that
/// `solve_modes` finds; four of at most three are refused with that number, and more than the box has with the box's own.
/// oracle: reference `solve_modes` on the same box; closed-form 81 nodes of 3 components each
#[test]
fn the_most_modes_are_the_caller_s() {
    use rumi_core::tolerance::MODAL_RESIDUAL;
    let mesh = kuhn_box([2, 2, 8], 5.0);
    let (m, rho) = (material(&mesh, 0.3), density(&mesh));
    let asked = |count, most| rumi_fem::solve_modes_at_most(&mesh, &m, &rho, &[], count, most);
    let many = asked(101, 101).expect("101 modes");
    let few = solve_modes(&mesh, &m, &rho, &[], 12).expect("12 modes");
    assert_eq!(many.frequency.len(), 101);
    for (a, b) in many.frequency.iter().zip(&few.frequency) {
        let (a, b) = (a.value(), b.value());
        assert!(
            (a - b).abs() <= MODAL_RESIDUAL.ratio().value() * b,
            "{a} against {b}"
        );
    }
    for (count, most, text) in [(4, 3, "at most 3 "), (244, 1_000, "243 free displacement")] {
        match asked(count, most) {
            Err(Error::Modes { detail }) => assert!(detail.contains(text), "{detail}"),
            other => panic!("{count} of {most}: {:?}", other.map(|m| m.frequency.len())),
        }
    }
}

/// Given a box with 675 free components; when 150 modes are asked for and allowed; then they are found in under a third of the iterations the
/// solve may take, and the first 100 are those that `solve_modes` finds.
/// oracle: reference `solve_modes` on the same box; measurement 18 and 19 iterations for 150 modes of a bar in two sizes with twice as many
/// vectors as modes (2026-12-27, ADR-0104), where eight guard vectors took 179 in the smaller
#[test]
fn far_more_modes_than_the_default_allows_are_found() {
    use rumi_core::tolerance::{MODAL_MAX_ITERATIONS, MODAL_MAX_MODES, MODAL_RESIDUAL};
    let mesh = kuhn_box([4, 4, 8], 5.0);
    let (m, rho) = (material(&mesh, 0.3), density(&mesh));
    let many = rumi_fem::solve_modes_at_most(&mesh, &m, &rho, &[], 150, 150).expect("150 modes");
    let few = solve_modes(&mesh, &m, &rho, &[], MODAL_MAX_MODES).expect("100 modes");
    assert_eq!(many.frequency.len(), 150);
    assert!(
        3 * many.iterations < MODAL_MAX_ITERATIONS,
        "{}",
        many.iterations
    );
    for (a, b) in many.frequency.iter().zip(&few.frequency) {
        let (a, b) = (a.value(), b.value());
        assert!(
            (a - b).abs() <= MODAL_RESIDUAL.ratio().value() * b,
            "{a} against {b}"
        );
    }
}

/// Given a box with 243 free components; when more than `rumi_core::tolerance::MODAL_MAX_MODES` modes are
/// asked (one more, and 100000); then the solve refuses with `Error::Modes` naming the maximum, and the
/// maximum itself is solved.
/// oracle: spec ADR-0066 (subspace iteration for tens of modes; review of row `modal`: nothing bounded
/// the count but the free components, so 100000 modes would have tried to hold about 240 GB)
#[test]
fn more_modes_than_the_maximum_are_refused() {
    use rumi_core::tolerance::MODAL_MAX_MODES;
    let mesh = kuhn_box([2, 2, 8], 5.0);
    let (m, rho) = (material(&mesh, 0.3), density(&mesh));
    assert!(3 * mesh.nodes.len() > MODAL_MAX_MODES + 1);
    for count in [MODAL_MAX_MODES + 1, 100_000] {
        let err = solve_modes(&mesh, &m, &rho, &[], count).expect_err("too many modes");
        match &err {
            Error::Modes { detail } => assert!(
                detail.contains(&MODAL_MAX_MODES.to_string()),
                "{count}: {detail}"
            ),
            other => panic!("{count}: {other:?}"),
        }
    }
}

/// Given a box held at one end; when its modes are asked for with the default residual given; then they are those of `solve_modes`, bit for
/// bit. With a residual a thousand times larger the solve takes fewer iterations, no mode's residual is above it, and no frequency moves by
/// more than it. A residual that is not above 0 and below 1 is refused by the setting's name.
/// oracle: reference `solve_modes` on the same box; spec E8-01 `mode_residual` for the range and the limit on each mode's residual
#[test]
fn how_accurate_the_modes_are_is_the_caller_s() {
    use rumi_core::tolerance::{MODAL_MAX_MODES, MODAL_RESIDUAL};
    let mesh = kuhn_box([2, 2, 8], 5.0);
    let (m, rho) = (material(&mesh, 0.3), density(&mesh));
    let held = clamped_base(&mesh);
    let asked = |residual: f64| {
        let most = MODAL_MAX_MODES;
        rumi_fem::solve_modes_to(&mesh, &m, &rho, &held, 12, most, Ratio::new(residual))
    };
    let today = solve_modes(&mesh, &m, &rho, &held, 12).expect("modes");
    let default = MODAL_RESIDUAL.ratio().value();
    let same = asked(default).expect("the default given");
    let bits = |m: &Modes| -> Vec<u64> {
        let shapes = m.shape.iter().flatten().flatten().map(|c| c.value());
        (m.frequency.iter().map(|f| f.value()))
            .chain(shapes)
            .map(f64::to_bits)
            .collect()
    };
    assert_eq!(bits(&same), bits(&today));
    assert_eq!(same.iterations, today.iterations);

    let loose = 1000.0 * default;
    let fast = asked(loose).expect("a loose residual");
    println!("{} iterations, loose {}", today.iterations, fast.iterations);
    assert!(fast.iterations < today.iterations);
    assert!(fast.residual.iter().all(|r| r.value() <= loose));
    for (a, b) in fast.frequency.iter().zip(&today.frequency) {
        assert!((a.value() - b.value()).abs() <= loose * b.value());
    }

    for bad in [0.0, 1.0, -default, f64::NAN, f64::INFINITY] {
        match asked(bad) {
            Err(Error::Modes { detail }) => {
                assert!(detail.contains("mode_residual"), "{detail}");
                assert!(detail.contains("above 0 and below 1"), "{detail}");
            }
            other => panic!("{bad}: {:?}", other.map(|m| m.iterations)),
        }
    }
}

/// Given the same box; when a residual far below rounding is asked for; then the solve is refused, and the text names the setting and its value.
/// oracle: spec E8-01 `mode_residual` (a solve that doesn't get there names the setting and its value)
#[test]
fn a_residual_below_rounding_is_refused_by_its_name() {
    use rumi_core::tolerance::MODAL_MAX_MODES;
    let mesh = kuhn_box([2, 2, 4], 5.0);
    let (m, rho) = (material(&mesh, 0.3), density(&mesh));
    let residual = Ratio::new(f64::EPSILON * f64::EPSILON);
    match rumi_fem::solve_modes_to(&mesh, &m, &rho, &[], 8, MODAL_MAX_MODES, residual) {
        Err(Error::Modes { detail }) => {
            println!("{detail}");
            let value = format!("mode_residual {:e}", residual.value());
            assert!(detail.contains(&value), "{detail}");
            assert!(detail.contains("did not converge"), "{detail}");
        }
        other => panic!("{:?}", other.map(|m| m.iterations)),
    }
}
