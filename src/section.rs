//! A vertical slice through crust and mantle along a great circle.
use eframe::egui::*;
use tectonic::grid::R_EARTH;
use tectonic::history::{Frame, F};
use tectonic::layers::{Layer, LAYERS};
use tectonic::math::*;

pub const LAYERS_SHOWN: [(&str, Color32); 5] = [
    ("Ocean", Color32::from_rgb(38, 92, 150)),
    ("Sediment", Color32::from_rgb(226, 200, 140)),
    ("Continental crust", Color32::from_rgb(196, 132, 96)),
    ("Basaltic crust", Color32::from_rgb(82, 76, 88)),
    ("Lithospheric mantle", Color32::from_rgb(92, 122, 96)),
];
const DEEP: f32 = 300.0;

/// Points on the great circle through `mid` heading `az` degrees east of north.
pub fn point(mid: V3, az: f32, km: f32) -> V3 {
    let (e, n) = mid.east_north();
    let d = e * az.to_radians().sin() + n * az.to_radians().cos();
    let a = km / R_EARTH;
    (mid * a.cos() + d * a.sin()).norm()
}

pub fn show(ui: &mut Ui, f: &Frame, mid: V3, az: f32, len: f32) {
    let mantle: &Layer = LAYERS.iter().find(|l| l.name == "Upper mantle temperature").unwrap();
    let (rect, resp) = ui.allocate_exact_size(ui.available_size(), Sense::hover());
    let p = ui.painter_at(rect);
    let plot = Rect::from_min_max(rect.min + vec2(58.0, 2.0), rect.max - vec2(8.0, 2.0));
    // Two depth scales: relief is drawn far taller than the interior, or it would be invisible.
    let cut = plot.top() + plot.height() * 0.42;
    let top = |z: f32| cut - (z + 9.0) / 17.0 * (cut - plot.top() - 2.0);
    let low = |d: f32| cut + 4.0 + (d / DEEP).clamp(0.0, 1.0) * (plot.bottom() - cut - 4.0);
    p.rect_filled(Rect::from_min_max(plot.min, pos2(plot.right(), cut)), 0.0, Color32::from_rgb(20, 26, 36));
    let g = &f.grid;
    let n = (plot.width() / 2.0) as usize;
    let mut c = g.nearest(f.under(point(mid, az, -len / 2.0)));
    let color = |k: usize| LAYERS_SHOWN[k].1;
    let mut at_mouse = None;
    for k in 0..n {
        let x0 = plot.left() + k as f32 * 2.0;
        let q = f.under(point(mid, az, ((k as f32 + 0.5) / n as f32 - 0.5) * len));
        c = g.walk(q, c);
        let (id, w) = g.bary_from(q, c);
        let v = |x: F| (0..3).map(|k| f.get(x, id[k] as usize) * w[k]).sum::<f32>();
        let bar = |a: f32, b: f32, col: Color32| {
            if b > a {
                p.rect_filled(Rect::from_min_max(pos2(x0, a), pos2(x0 + 2.0, b)), 0.0, col);
            }
        };
        let z = v(F::Z);
        let (hc, ho, sed, lith) = (v(F::Hc), v(F::Ho), v(F::Sed), v(F::Lith));
        // Relief: water, then a skin of whatever the surface is made of.
        if f.land(c as usize) {
            bar(top(z + v(F::Lake)), top(z), color(0));
        } else {
            bar(top(0.0), top(z), color(0));
        }
        let s = (sed.min(9.0 + z)).max(0.0);
        bar(top(z), top(z - s), color(1));
        bar(top(z - s), cut, if hc > 15.0 { color(2) } else { color(3) });
        // Interior, to scale from the surface down.
        let mut d = 0.0;
        for (h, k) in [(sed, 1), (hc, 2), (ho, 3), ((lith - hc - ho - sed).max(0.0), 4)] {
            bar(low(d), low(d + h), color(k));
            d += h;
        }
        let m = mantle.color(mantle.norm(v(F::Up)));
        bar(low(d), plot.bottom(), Color32::from_rgb((m[0] * 255.0) as u8, (m[1] * 255.0) as u8, (m[2] * 255.0) as u8));
        if resp.hover_pos().is_some_and(|h| h.x >= x0 && h.x < x0 + 2.0) {
            at_mouse = Some((x0, q, z, hc + ho + sed, lith));
        }
    }
    let weak = ui.visuals().weak_text_color();
    let font = FontId::proportional(10.0);
    let label = |y: f32, s: &str| p.text(pos2(plot.left() - 5.0, y), Align2::RIGHT_CENTER, s, font.clone(), weak);
    label(top(5.0), "+5 km");
    label(top(0.0), "sea level");
    label(top(-5.0), "\u{2212}5 km");
    for d in [100.0, 200.0, 290.0] {
        label(low(d), &format!("{d:.0} km"));
    }
    p.hline(plot.x_range(), top(0.0), Stroke::new(0.5, weak));
    if let Some((x, q, z, crust, lith)) = at_mouse {
        p.vline(x, plot.y_range(), Stroke::new(1.0, Color32::WHITE));
        let (la, lo) = q.lat_lon();
        resp.on_hover_text_at_pointer(format!("{}\nElevation {:.0} m\nCrust {crust:.0} km thick\nLithosphere {lith:.0} km thick", place(la, lo), z * 1000.0));
    }
}
pub fn place(la: f32, lo: f32) -> String {
    format!("{:.1}\u{b0}{}  {:.1}\u{b0}{}", la.abs(), if la < 0.0 { "S" } else { "N" }, lo.abs(), if lo < 0.0 { "W" } else { "E" })
}
