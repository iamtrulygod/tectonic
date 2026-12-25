//! Small time-series charts, one measure each on a shared time axis.
use eframe::egui::*;
use tectonic::history::when;
use tectonic::planet::Stat;

pub struct Series {
    pub name: &'static str,
    pub unit: &'static str,
    pub log: bool,
    pub get: fn(&Stat) -> f32,
    /// Observed value today, NaN if there is none.
    pub earth: f32,
    pub digits: usize,
}
const fn s(name: &'static str, unit: &'static str, digits: usize, earth: f32, get: fn(&Stat) -> f32) -> Series {
    Series { name, unit, log: false, get, earth, digits }
}
pub static SERIES: &[Series] = &[
    s("Continental crust", "% of surface", 0, 41.0, |s| s.cont_area * 100.0),
    s("Continental crust volume", "\u{d7} today", 2, 1.0, |s| s.crust_vol),
    s("Land above sea level", "% of surface", 0, 29.0, |s| s.land * 100.0),
    s("Continents under the sea", "% of continents", 0, 31.0, |s| s.flooded * 100.0),
    s("Largest continent", "% of continents", 0, 55.0, |s| s.supercont * 100.0),
    s("Plate speed", "mm/yr", 0, 40.0, |s| s.v_rms),
    s("Plates", "count", 0, 15.0, |s| s.plates),
    s("Seafloor made at ridges", "km\u{b2}/yr", 1, 3.4, |s| s.ridge_rate),
    s("Mean seafloor age", "Myr", 0, 64.0, |s| s.seafloor_age),
    s("Mantle potential temperature", "\u{b0}C", 0, 1350.0, |s| s.tp),
    s("Heat lost by the planet's inside", "TW", 0, 46.0, |s| s.q_total),
    s("Heat made by radioactivity", "TW", 0, 20.0, |s| s.made),
    s("Heat that the core gives the mantle", "TW", 1, 9.0, |s| s.q_core),
    s("Volcanism", "km\u{b3}/yr", 0, 28.0, |s| s.volcanism),
    s("Surface temperature", "\u{b0}C", 1, 14.0, |s| s.temp),
    Series { name: "Carbon dioxide", unit: "ppm", log: true, get: |s| s.co2, earth: 280.0, digits: 0 },
    Series { name: "Oxygen", unit: "\u{d7} today", log: true, get: |s| 10f32.powf(s.o2), earth: 1.0, digits: 3 },
    s("Carbon from life buried in rock", "million Gt", 1, 15.0, |s| s.fossil),
    s("Ice cover", "% of surface", 0, 10.0, |s| s.ice * 100.0),
    s("Ocean volume", "\u{d7} today", 2, 1.0, |s| s.water),
    s("Water brought from space so far", "% of ocean", 2, f32::NAN, |s| s.from_space),
    s("Water lost to space so far", "% of ocean", 1, f32::NAN, |s| s.to_space),
    s("Mean ocean depth", "m", 0, 3700.0, |s| s.ocean_depth),
    // The usual 800 m are measured on top of the ice sheets. This is the ground, without ice.
    s("Mean height of the ground on land", "m", 0, 650.0, |s| s.land_elev),
    s("Erosion rate on land", "m/Myr", 0, 50.0, |s| s.erosion),
    s("Rain on land", "m/yr", 2, 0.8, |s| s.rain),
    s("Land under plants", "% of land", 0, 70.0, |s| s.green * 100.0),
    s("Forest", "% of land", 0, 40.0, |s| s.forest * 100.0),
    s("Water passing through glaciers", "thousand km\u{b3}/yr", 1, 4.2, |s| s.ice_gain),
    s("River water reaching the sea", "thousand km\u{b3}/yr", 0, 36.0, |s| s.runoff),
    s("Sediment reaching the sea", "Gt/yr", 1, 17.8, |s| s.sed_flux),
    s("Land draining to inland basins", "% of land", 0, 18.0, |s| s.inland * 100.0),
];
const LINE: Color32 = Color32::from_rgb(0x33, 0x8c, 0xed);
const EARTH: Color32 = Color32::from_rgb(0xe7, 0x66, 0x24);

fn number(v: f32, digits: usize) -> String {
    let a = v.abs();
    if a >= 1e6 {
        format!("{:.1}M", v / 1e6)
    } else if a >= 1e4 {
        format!("{:.0}k", v / 1e3)
    } else if a > 0.0 && a < 0.5 * 10f32.powi(-(digits as i32)) {
        format!("{v:.0e}")
    } else {
        format!("{v:.digits$}")
    }
}

/// Draw every series. Returns a time if the user clicked one.
pub fn show(ui: &mut Ui, stats: &[Stat], span: (f32, f32), now: f32) -> Option<f32> {
    let mut jump = None;
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover());
        ui.painter().circle_filled(r.center(), 4.0, EARTH);
        ui.label(RichText::new("Earth today, as measured").small());
    });
    if stats.is_empty() {
        return None;
    }
    for s in SERIES {
        if let Some(t) = chart(ui, s, stats, span, now) {
            jump = Some(t);
        }
        ui.add_space(6.0);
    }
    jump
}

fn chart(ui: &mut Ui, s: &Series, stats: &[Stat], span: (f32, f32), now: f32) -> Option<f32> {
    let weak = ui.visuals().weak_text_color();
    let near = |t: f32| &stats[stats.partition_point(|x| x.t < t).min(stats.len() - 1)];
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 74.0), Sense::click_and_drag());
    if !ui.is_rect_visible(rect) {
        return None;
    }
    let p = ui.painter_at(rect);
    let plot = Rect::from_min_max(rect.min + vec2(0.0, 19.0), rect.max - vec2(40.0, 2.0));
    let x_of = |t: f32| plot.left() + (t - span.0) / (span.1 - span.0) * plot.width();
    let t_of = |x: f32| span.0 + (x - plot.left()) / plot.width() * (span.1 - span.0);
    let tr = |v: f32| if s.log { v.max(1e-9).log10() } else { v };
    // One point per pixel column: the mean of the steps that fall in it.
    let cols = plot.width() as usize;
    let mut sum = vec![(0f64, 0u32); cols + 1];
    for st in stats {
        let v = tr((s.get)(st));
        let k = (x_of(st.t) - plot.left()).clamp(0.0, cols as f32) as usize;
        if v.is_finite() {
            sum[k].0 += v as f64;
            sum[k].1 += 1;
        }
    }
    let pts: Vec<(f32, f32)> = sum.iter().enumerate().filter(|e| e.1 .1 > 0).map(|(k, e)| (plot.left() + k as f32, (e.0 / e.1 as f64) as f32)).collect();
    let (mut lo, mut hi) = pts.iter().fold((tr(s.earth), tr(s.earth)), |a, p| (a.0.min(p.1), a.1.max(p.1)));
    if !s.log && lo > 0.0 && lo < 0.6 * hi {
        lo = 0.0;
    }
    let pad = ((hi - lo) * 0.06).max(1e-3);
    hi += pad;
    if lo != 0.0 {
        lo -= pad;
    }
    let y_of = |v: f32| plot.bottom() - (v - lo) / (hi - lo) * plot.height();
    p.rect_filled(plot, 2.0, ui.visuals().extreme_bg_color);
    let grid = Stroke::new(1.0, ui.visuals().widgets.noninteractive.bg_stroke.color.gamma_multiply(0.6));
    let mut t = (span.0 / 1000.0).ceil() * 1000.0;
    while t < span.1 {
        p.vline(x_of(t), plot.y_range(), grid);
        t += 1000.0;
    }
    let un = |v: f32| number(if s.log { 10f32.powf(v) } else { v }, s.digits);
    let small = FontId::proportional(10.0);
    p.text(pos2(plot.right() + 4.0, plot.top()), Align2::LEFT_TOP, un(hi - pad), small.clone(), weak);
    p.text(pos2(plot.right() + 4.0, plot.bottom()), Align2::LEFT_BOTTOM, un(if lo == 0.0 { 0.0 } else { lo + pad }), small, weak);
    p.with_clip_rect(plot.expand(1.0)).add(Shape::line(pts.iter().map(|q| pos2(q.0, y_of(q.1))).collect(), Stroke::new(1.6, LINE)));
    if span.1 >= 0.0 && !s.earth.is_nan() {
        p.circle(pos2(x_of(0.0).min(plot.right() - 1.0), y_of(tr(s.earth))), 4.0, EARTH, Stroke::new(1.5, ui.visuals().panel_fill));
    }
    p.vline(x_of(now), plot.y_range(), Stroke::new(1.0, ui.visuals().strong_text_color()));
    // Hovering reads another moment without moving the planet.
    let hover = resp.hover_pos().filter(|q| plot.expand(2.0).contains(*q)).map(|q| near(t_of(q.x)));
    let shown = hover.unwrap_or_else(|| near(now));
    if hover.is_some() {
        let x = x_of(shown.t);
        p.vline(x, plot.y_range(), Stroke::new(1.0, weak));
        p.circle_filled(pos2(x, y_of(tr((s.get)(shown))).clamp(plot.top(), plot.bottom())), 3.0, LINE);
    }
    p.text(rect.left_top(), Align2::LEFT_TOP, s.name, FontId::proportional(12.5), ui.visuals().text_color());
    let at = if hover.is_some() { format!("  {}", when(shown.t)) } else { String::new() };
    let v = format!("{} {}{at}", number((s.get)(shown), s.digits), s.unit);
    p.text(pos2(plot.right(), rect.top()), Align2::RIGHT_TOP, v, FontId::proportional(12.0), ui.visuals().strong_text_color());
    let hit = (resp.clicked() || resp.dragged()).then(|| resp.interact_pointer_pos()).flatten();
    hit.map(|q| t_of(q.x).clamp(span.0, stats.last().unwrap().t))
}

/// Everything in the charts as text, for a spreadsheet.
pub fn csv(stats: &[Stat]) -> String {
    let mut o = String::from("Time (Myr)");
    for s in SERIES {
        o += &format!(",{} ({})", s.name, s.unit);
    }
    for st in stats {
        o += &format!("\n{:.3}", st.t);
        for s in SERIES {
            o += &format!(",{}", (s.get)(st));
        }
    }
    o + "\n"
}
