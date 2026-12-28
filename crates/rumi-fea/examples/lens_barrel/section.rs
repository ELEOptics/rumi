//! Draws a mesh cut open along its axis, colored by a value at each node, as an SVG.

use std::fmt::Write;

use rumi_fea::mesh::VolumeMesh;
use rumi_fea::units::{Length, TemperatureChange};

/// Pixels per mm, and the page in pixels: the cut on the left, the color scale on the right.
const SCALE: f64 = 14.0;
const PAGE: [f64; 2] = [660.0, 520.0];
/// Where the point z = 0, y = 0 of the mesh lands on the page.
const ORIGIN: [f64; 2] = [161.0, 240.0];
/// One hue from light to dark, so a darker color always means a hotter part.
const RAMP: [&str; 7] = [
    "#fef0e9", "#fed4bf", "#fcaf88", "#f48647", "#da5f00", "#aa4600", "#7a3200",
];
/// How many shades the drawing uses between the coldest and the hottest value.
const SHADES: usize = 48;

/// A point of the cut: its place on the page and its value in K.
type Corner = [f64; 3];

/// Where the plane x = 0 crosses the element with these corner nodes: a triangle or a quadrilateral for a
/// tetrahedron, a line for a triangle, nothing when they all lie on one side.
fn cut(mesh: &VolumeMesh, rise: &[TemperatureChange], corners: &[usize]) -> Vec<Corner> {
    let cross = |a: usize, b: usize| -> Corner {
        let (p, q) = (&mesh.nodes[a], &mesh.nodes[b]);
        let s = p.x.value() / (p.x.value() - q.x.value());
        let mix = |from: f64, to: f64| from + s * (to - from);
        [
            ORIGIN[0] + SCALE * mix(p.z.value(), q.z.value()),
            ORIGIN[1] - SCALE * mix(p.y.value(), q.y.value()),
            mix(rise[a].value(), rise[b].value()),
        ]
    };
    let (near, far): (Vec<usize>, Vec<usize>) = corners
        .iter()
        .partition(|&&n| mesh.nodes[n].x.value() >= 0.0);
    match (&near[..], &far[..]) {
        ([a, b], [c, d]) => vec![cross(*a, *c), cross(*a, *d), cross(*b, *d), cross(*b, *c)],
        (near, far) => near
            .iter()
            .flat_map(|a| far.iter().map(|b| cross(*a, *b)))
            .collect(),
    }
}

/// The shade at `share` of the way along the ramp, 0 to 1.
fn color(share: f64) -> String {
    let at = share.clamp(0.0, 1.0) * (RAMP.len() - 1) as f64;
    let i = (at as usize).min(RAMP.len() - 2);
    let channel = |hex: &str, k: usize| {
        i64::from_str_radix(&hex[1 + 2 * k..3 + 2 * k], 16).expect("a hex color") as f64
    };
    let mixed = (0..3).map(|k| {
        let (from, to) = (channel(RAMP[i], k), channel(RAMP[i + 1], k));
        format!(
            "{:02x}",
            (from + (at - i as f64) * (to - from)).round() as u8
        )
    });
    format!("#{}", mixed.collect::<String>())
}

/// The mesh cut by the plane x = 0, `rise` its color, with `labels` written below it at their z.
pub fn draw(mesh: &VolumeMesh, rise: &[TemperatureChange], labels: &[(String, Length)]) -> String {
    let top = rise.iter().map(|r| r.value()).fold(0.0, f64::max);
    let mut shades = vec![String::new(); SHADES];
    for tet in &mesh.tets {
        let corners = cut(mesh, rise, tet);
        if corners.is_empty() {
            continue;
        }
        let mean = corners.iter().map(|c| c[2]).sum::<f64>() / corners.len() as f64;
        let path = &mut shades[((mean / top * SHADES as f64) as usize).min(SHADES - 1)];
        for (i, c) in corners.iter().enumerate() {
            let step = if i == 0 { 'M' } else { 'L' };
            write!(path, "{step}{:.1} {:.1}", c[0], c[1]).expect("a String takes any text");
        }
        path.push('Z');
    }
    let mut outline = String::new();
    for triangle in mesh.boundary.values().flatten() {
        if let [a, b] = cut(mesh, rise, triangle)[..] {
            write!(outline, "M{:.1} {:.1}L{:.1} {:.1}", a[0], a[1], b[0], b[1])
                .expect("a String takes any text");
        }
    }

    let mut svg = format!(
        "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 {} {}' role='img' \
         font-family='system-ui, -apple-system, \"Segoe UI\", sans-serif' font-size='15' fill='#191919'>\n\
         <title>Three lenses in a barrel, cut open and colored by temperature</title>\n\
         <rect width='100%' height='100%' rx='8' fill='#ffffff'/>\n\
         <g stroke='#191919' stroke-opacity='0.3' stroke-width='0.4' stroke-linejoin='round'>\n",
        PAGE[0], PAGE[1]
    );
    for (i, path) in shades.iter().enumerate().filter(|(_, p)| !p.is_empty()) {
        let fill = color((i as f64 + 0.5) / SHADES as f64);
        svg += &format!("<path fill='{fill}' d='{path}'/>\n");
    }
    svg += &format!(
        "</g>\n<path fill='none' stroke='#191919' stroke-width='1.3' stroke-linecap='round' d='{outline}'/>\n"
    );
    svg += "<text x='28' y='476' fill='#666666'>absorbed</text>\n";
    for (text, z) in labels {
        let x = ORIGIN[0] + SCALE * z.value();
        svg += &format!("<text x='{x:.0}' y='476' text-anchor='middle'>{text}</text>\n");
    }

    // Sunlight, coming in from the left.
    svg += "<g stroke='#666666' stroke-width='1.5' fill='none'>";
    for y in [-100.0, -50.0, 0.0, 50.0, 100.0] {
        let y = ORIGIN[1] + y;
        svg += &format!("<path d='M28 {y}H112m-9 -5l9 5l-9 5'/>");
    }
    svg += "</g>\n<text x='28' y='116' fill='#666666'>sunlight</text>\n";

    // The color scale.
    let (x, y, height) = (540.0, 80.0, 320.0);
    svg += "<defs><linearGradient id='scale' x1='0' y1='1' x2='0' y2='0'>";
    for (i, hex) in RAMP.iter().enumerate() {
        let share = i as f64 / (RAMP.len() - 1) as f64;
        svg += &format!("<stop offset='{share:.4}' stop-color='{hex}'/>");
    }
    svg += &format!(
        "</linearGradient></defs>\n<rect x='{x}' y='{y}' width='18' height='{height}' fill='url(#scale)'/>\n\
         <text x='{x}' y='46' fill='#666666'><tspan>warmer than</tspan>\
         <tspan x='{x}' dy='19'>the barrel</tspan></text>\n"
    );
    let step = [1.0, 2.0, 5.0, 10.0, 20.0, 50.0]
        .into_iter()
        .find(|s| top / s <= 6.0)
        .unwrap_or(100.0);
    for i in 0..=(top / step) as usize {
        let value = i as f64 * step;
        let tick = y + height * (1.0 - value / top);
        svg += &format!(
            "<path stroke='#666666' d='M{} {tick:.1}h6'/><text x='{}' y='{:.1}'>{value} K</text>\n",
            x + 18.0,
            x + 30.0,
            tick + 5.0
        );
    }
    svg + "</svg>\n"
}
