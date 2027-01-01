//! Modes of a light, finely meshed part beside or on a heavy, coarsely meshed one, whose weight brings the mesh's scale `tr(K) / tr(M)` far
//! below the light part's own (#3607, ADR-0108).
//!
//! oracle: reference each part solved alone; closed-form the motions that supports and joints leave a rigid body

mod blocks;
mod tolerances;

use blocks::kuhn_box;
use rumi_core::{Acceleration, Cte, Density, Length, Ratio, Stress};
use rumi_fem::{ElasticMaterial, Error, Modes, inertia_force, solve_modes, solve_modes_to};
use rumi_mesh::{Axis, VolumeMesh};
use tolerances::{BETTER_SHAPE, CLOSE_SHAPE, FINISHED_SHAPE, LIGHT_PART_HZ_REL};

const AXES: [Axis; 3] = [Axis::X, Axis::Y, Axis::Z];

/// Parts in one mesh, each with its own material.
#[derive(Default)]
struct Model {
    mesh: VolumeMesh,
    material: Vec<ElasticMaterial>,
    density: Vec<Density>,
    held: Vec<(usize, Axis)>,
}

impl Model {
    /// Adds a box of `cells` cells of `step` mm at `at` mm, clamped over its lowest face if `held`, and gives its first node.
    fn add(
        &mut self,
        (cells, step, at): ([usize; 3], [f64; 3], [f64; 3]),
        (e, rho): (f64, f64),
        held: bool,
    ) -> usize {
        let part = kuhn_box(cells, 1.0);
        let first = self.mesh.nodes.len();
        for (i, p) in part.nodes.iter().enumerate() {
            if held && p.z.value() == 0.0 {
                self.held.extend(AXES.map(|a| (first + i, a)));
            }
            let mut to = *p;
            to.x = Length::new(at[0] + step[0] * p.x.value());
            to.y = Length::new(at[1] + step[1] * p.y.value());
            to.z = Length::new(at[2] + step[2] * p.z.value());
            self.mesh.nodes.push(to);
        }
        let tets = part.tets.iter().map(|t| t.map(|n| n + first));
        self.mesh.tets.extend(tets);
        self.mesh.regions.extend(part.regions.iter().cloned());
        let material = ElasticMaterial {
            e: Stress::new(e),
            nu: Ratio::new(0.3),
            alpha: Cte::new(0.0),
        };
        self.material.resize(self.mesh.tets.len(), material);
        self.density.resize(self.mesh.tets.len(), Density::new(rho));
        first
    }

    fn solve(&self, count: usize) -> Result<Modes, Error> {
        solve_modes(&self.mesh, &self.material, &self.density, &self.held, count)
    }

    /// `aᵀ M b` in kg, of two shapes.
    fn mass(&self, a: &[[Ratio; 3]], b: &[[Ratio; 3]]) -> f64 {
        let b: Vec<[Acceleration; 3]> = b
            .iter()
            .map(|n| n.map(|c| Acceleration::new(c.value())))
            .collect();
        let force = inertia_force(&self.mesh, &self.density, &b).expect("inertia_force");
        a.iter()
            .zip(&force)
            .map(|(p, q)| (0..3).map(|c| p[c].value() * q[c].value()).sum::<f64>())
            .sum()
    }
}

/// Aluminum-like: Pa, kg/m³.
const LIGHT: (f64, f64) = (70e9, 2700.0);
/// As stiff, and as heavy as tungsten.
const HEAVY: (f64, f64) = (70e9, 19_000.0);

/// A bar 1 mm square and `length` mm long in cells of 1 × 1 × 2 mm.
fn bar(length: usize) -> ([usize; 3], [f64; 3], [f64; 3]) {
    ([1, 1, length / 2], [1.0, 1.0, 2.0], [0.0; 3])
}

/// A cube of 600 mm in cells of 200 mm, 50 mm from the origin.
const CUBE: ([usize; 3], [f64; 3], [f64; 3]) = ([3; 3], [200.0; 3], [50.0, 0.0, 0.0]);

fn hz(modes: &Modes) -> Vec<f64> {
    modes.frequency.iter().map(|f| f.value()).collect()
}

fn agree(got: &[f64], want: &[f64]) {
    assert_eq!(got.len(), want.len());
    for (g, w) in got.iter().zip(want) {
        assert!(
            (g - w).abs() <= LIGHT_PART_HZ_REL * w,
            "{got:?} Hz, wanted {want:?} Hz"
        );
    }
}

/// Given a clamped bar of 400 mm beside a clamped cube; when 1 and 4 modes are asked for; then they are the bar's own.
/// oracle: reference the bar without the cube, whose first mode, at 379 Hz, is above the bar's fourth, at 100 Hz
#[test]
fn a_long_bar_beside_a_heavy_cube_has_the_modes_it_has_alone() {
    let (mut alone, mut both) = (Model::default(), Model::default());
    alone.add(bar(400), LIGHT, true);
    both.add(bar(400), LIGHT, true);
    both.add(CUBE, HEAVY, true);
    for count in [1, 4] {
        let want = alone.solve(count).expect("the bar alone");
        let got = both
            .solve(count)
            .unwrap_or_else(|e| panic!("{count} modes: {e}"));
        assert_eq!(got.rigid, 0);
        agree(&hz(&got), &hz(&want));
    }
}

/// Given a loose bar of 400 mm beside a clamped cube; when 8 modes are asked for; then six are at exactly 0 Hz, and the others are the bar's own.
/// oracle: closed-form a free body has six rigid-body motions; reference the bar without the cube
#[test]
fn a_loose_bar_beside_a_heavy_cube_has_six_rigid_modes_and_its_own() {
    let (mut alone, mut both) = (Model::default(), Model::default());
    alone.add(bar(400), LIGHT, false);
    both.add(bar(400), LIGHT, false);
    both.add(CUBE, HEAVY, true);
    let want = alone.solve(8).expect("the bar alone");
    let got = both.solve(8).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!((got.rigid, want.rigid), (6, 6));
    assert!(hz(&got)[..6].iter().all(|f| *f == 0.0), "{:?}", hz(&got));
    agree(&hz(&got)[6..], &hz(&want)[6..]);
}

/// A clamped block of 600 mm in cells of 200 mm. On the middle cell of its top a neck stands, whose sides halve in each layer down to 1.6 mm, and on
/// the neck a bar 1 mm square and 400 mm long: one mesh, one body. `LIGHT` above the block, `HEAVY` in it.
fn bar_on_a_block() -> Model {
    let mut model = Model::default();
    model.add(([3; 3], [200.0; 3], [0.0; 3]), HEAVY, true);
    let top = |x: f64, y: f64, m: &VolumeMesh| {
        let at =
            |p: &rumi_core::Point3| p.x.value() == x && p.y.value() == y && p.z.value() == 600.0;
        m.nodes.iter().position(at).expect("a node of the block")
    };
    // The bar's cells, its lowest nodes joined to the block's by a neck one cell wide whose sides halve in each layer.
    let halvings = 8;
    let neck = model.add(
        ([1, 1, halvings + 200], [1.0; 3], [0.0, 0.0, 1000.0]),
        LIGHT,
        false,
    );
    let mut place: Vec<usize> = (0..model.mesh.nodes.len()).collect();
    let mut z = 600.0;
    let mut heights = vec![z];
    for layer in 0..halvings + 200 {
        z += if layer < halvings {
            200.0 / f64::from(1 << layer)
        } else {
            2.0
        };
        heights.push(z);
    }
    for (n, to) in place.iter_mut().enumerate().skip(neck) {
        let p = model.mesh.nodes[n];
        let (i, j) = (p.x.value(), p.y.value());
        let layer = (p.z.value() - 1000.0) as usize;
        if layer == 0 {
            *to = top(200.0 + 200.0 * i, 200.0 + 200.0 * j, &model.mesh);
            continue;
        }
        let side = (200.0 / f64::from(1 << layer.min(halvings))).max(1.0);
        let node = &mut model.mesh.nodes[n];
        node.x = Length::new(300.0 + side * (i - 0.5));
        node.y = Length::new(300.0 + side * (j - 0.5));
        node.z = Length::new(heights[layer]);
    }
    // The four nodes that the block's replace are the neck's first four: the last four take their places.
    let last = model.mesh.nodes.len() - 4;
    for k in 0..4 {
        assert!(place[neck + k] < neck, "the neck's lowest nodes come first");
        model.mesh.nodes[neck + k] = model.mesh.nodes[last + k];
        place[last + k] = neck + k;
    }
    model.mesh.nodes.truncate(last);
    for t in &mut model.mesh.tets {
        *t = t.map(|n| place[n]);
    }
    model
}

/// Given a slender bar that a neck joins to a heavy, coarse block, all one body; when one mode and four are asked for; then the first pair is the
/// bar's bending in its two planes.
/// oracle: reference the same solve with a `mode_residual` of 1e-4, which the residual passes without help
#[test]
fn a_thin_bar_on_a_heavy_block_is_solved() {
    let model = bar_on_a_block();
    let loose = Ratio::new(1e-4);
    for count in [1, 4] {
        let want = solve_modes_to(
            &model.mesh,
            &model.material,
            &model.density,
            &model.held,
            count,
            100,
            loose,
        )
        .expect("1e-4");
        println!("{:?} in {}", hz(&want), want.iterations);
        let got = model
            .solve(count)
            .unwrap_or_else(|e| panic!("{count} modes: {e}"));
        assert_eq!(got.rigid, 0);
        agree(&hz(&got), &hz(&want));
    }
}

/// Given a light bar of 80 mm that hangs by one corner on a clamped rod of 17 m, heavy and soft, whose first frequencies are lower than what
/// rounding does to the bar's; when 1 to 5 modes are asked for; then the bar's three turns are at 0 Hz, no other mode is, and in those three the
/// rod stands still.
/// oracle: closed-form a ball joint leaves three motions, all of them turns about the joint
#[test]
fn a_bar_that_hangs_by_a_corner_has_three_rigid_modes_and_no_false_one() {
    let mut model = Model::default();
    let rod = ([1, 1, 85], [200.0; 3], [0.0; 3]);
    model.add(rod, (1e7, 19_000.0), true);
    let (cells, step, _) = bar(80);
    let first = model.add((cells, step, [200.0, 0.0, 200.0]), LIGHT, false);
    let on_rod = model.mesh.nodes[..first]
        .iter()
        .position(|p| *p == model.mesh.nodes[first])
        .expect("the corner lies on a node of the rod");
    let last = model.mesh.nodes.len() - 1;
    for n in model.mesh.tets.iter_mut().flatten() {
        *n = match *n {
            n if n == first => on_rod,
            n if n == last => first,
            n => n,
        };
    }
    model.mesh.nodes.swap_remove(first);
    for count in [1, 3, 5] {
        let modes = model
            .solve(count)
            .unwrap_or_else(|e| panic!("{count} modes: {e}"));
        assert_eq!(modes.rigid, count.min(3), "{:?}", hz(&modes));
        for (i, shape) in modes.shape.iter().enumerate() {
            let mut rod = shape.clone();
            rod[first..].fill([Ratio::new(0.0); 3]);
            let share = model.mass(&rod, &rod);
            // A shape's mass is 1 kg: all of it is in the rod for its own modes, and none for the bar's turns.
            let want = if i < 3 { 0.0 } else { 1.0 };
            assert!(
                (share - want).abs() <= FINISHED_SHAPE,
                "mode {} of {count}: {share} of it is the rod's",
                i + 1
            );
            assert_eq!(hz(&modes)[i] == 0.0, i < 3, "{:?}", hz(&modes));
        }
    }
}

/// Twenty clamped bars of `length` mm, each longer than the one before by `more` of the first's length, beside a clamped cube: the frequency of the
/// first mode and the share of its shape that is not in the longest bar, or `None` where the solve does not converge. The frequency is checked
/// against the longest bar's alone.
fn first_of_twenty_bars(length: usize, more: f64) -> Option<f64> {
    let (cells, step, _) = bar(length);
    let stretched = |i: u8| [step[0], step[1], step[2] * (1.0 + more * f64::from(i))];
    let mut model = Model::default();
    let mut longest = 0;
    for i in 0..20 {
        let at = [-5.0 * f64::from(i), 0.0, 0.0];
        longest = model.add((cells, stretched(i), at), LIGHT, true);
    }
    let nodes = model.mesh.nodes.len() - longest;
    model.add(CUBE, HEAVY, true);
    let mut alone = Model::default();
    alone.add((cells, stretched(19), [0.0; 3]), LIGHT, true);
    let want = alone.solve(1).expect("the longest bar alone");
    let modes = match model.solve(1) {
        Ok(modes) => modes,
        Err(Error::Modes { detail }) => {
            println!("{detail}");
            return None;
        }
        Err(e) => panic!("{e}"),
    };
    agree(&hz(&modes), &hz(&want));
    let mut others = modes.shape[0].clone();
    others[longest..longest + nodes].fill([Ratio::new(0.0); 3]);
    let share = model.mass(&others, &others).sqrt();
    println!(
        "{length} mm, {more} longer each: {share:.1e} of the shape is not the longest bar's, {} iterations",
        modes.iterations
    );
    Some(share)
}

/// Given 20 bars of 800 mm, each 1% longer than the one before, beside a heavy cube; when one mode is asked for; then it is refused, or it is the
/// longest bar's alone: a shape that still has other bars in it is not finished.
/// oracle: property parts that do not touch have no mode in common; reference the longest bar alone
#[test]
fn close_modes_of_many_bars_are_finished_or_refused() {
    if let Some(share) = first_of_twenty_bars(800, 0.01) {
        assert!(share <= FINISHED_SHAPE, "{share}");
    }
}

/// The first `count` modes of 20 bars of `length` mm, each longer than the one before by `more` of the first's length, beside a heavy cube in cells of
/// `cell` mm: the largest share of a shape that is not in its own bar.
fn outside_its_bar(length: usize, more: f64, cell: f64, count: usize) -> f64 {
    let (cells, step, _) = bar(length);
    let mut model = Model::default();
    let mut first = Vec::new();
    for i in 0..20 {
        let at = [-5.0 * f64::from(i), 0.0, 0.0];
        let longer = [step[0], step[1], step[2] * (1.0 + more * f64::from(i))];
        first.push(model.add((cells, longer, at), LIGHT, true));
    }
    first.push(model.add((CUBE.0, [cell; 3], CUBE.2), HEAVY, true));
    let modes = model.solve(count).expect("a solve that converges");
    let mut largest = 0.0_f64;
    for shape in &modes.shape {
        // What the shape keeps without the nodes of one bar, for the bar that it keeps least without.
        let without = |part: &[usize]| {
            let mut others = shape.clone();
            others[part[0]..part[1]].fill([Ratio::new(0.0); 3]);
            model.mass(&others, &others).sqrt()
        };
        let share = first.windows(2).map(without).fold(f64::INFINITY, f64::min);
        largest = largest.max(share);
    }
    println!(
        "{length} mm, {more} longer each: {largest:.1e} of a shape is not its bar's, {} iterations",
        modes.iterations
    );
    largest
}

/// Given 20 bars of 200 mm, each 0.001% longer than the one before, beside a heavy cube; when eight modes are asked for; then each is one bar's, as
/// finished as before #3662: the solve goes on working on a mode that its own scale already lets pass.
/// oracle: property parts that do not touch have no mode in common; measurement 3.5e-6 before #3662, and 1.2e-3 where the solve leaves such modes alone
#[test]
fn modes_that_pass_by_their_own_scale_still_get_better() {
    let share = outside_its_bar(200, 1e-5, 100.0, 8);
    assert!(share <= BETTER_SHAPE, "{share}");
}

/// Given 20 bars of 140 mm, each 0.001% longer than the one before, beside a heavy cube, whose own rounding is below the residual asked for; when four
/// modes are asked for; then they are as finished as before #3662: ten times the residual is for modes that rounding keeps from it, not for these.
/// oracle: property as above; measurement 1.4e-3 before #3662, and 1.3e-2 where every mode may miss the residual ten times through the inverse
#[test]
fn a_mode_that_rounding_does_not_hide_gets_no_allowance() {
    let share = outside_its_bar(140, 1e-5, 100.0, 4);
    assert!(share <= CLOSE_SHAPE, "{share}");
}

/// Given a bar of 400 mm beside a heavy cube, whose residual by the mesh's scale rounding keeps over the one asked for; when it is solved; then the modes
/// are taken only after ten iterations in which that residual reached no new lowest value: while it falls, the modes still get better.
/// oracle: property of sentence 4 in ADR-0108: the first iteration sets the lowest value, so ten more without a new one are at least eleven
#[test]
fn modes_that_only_their_own_scale_lets_pass_are_waited_for() {
    let mut model = Model::default();
    model.add(bar(400), LIGHT, true);
    model.add(CUBE, HEAVY, true);
    let modes = model.solve(4).expect("a solve that converges");
    assert!(modes.iterations >= 11, "{}", modes.iterations);
}
