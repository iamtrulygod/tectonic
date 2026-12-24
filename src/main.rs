#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! Desktop application. Run without arguments, or see `Shot` for scripted screenshots.
mod app;
mod charts;
mod files;
mod pen;
mod section;

use eframe::egui;

/// A small globe: sea, two landmasses and a rift.
fn icon() -> egui::IconData {
    use tectonic::math::*;
    let n = 64;
    let mut rgba = vec![];
    for y in 0..n {
        for x in 0..n {
            let (u, v) = ((x as f32 + 0.5) / 32.0 - 1.0, 1.0 - (y as f32 + 0.5) / 32.0);
            let d = 1.0 - (u * u + v * v) * 1.06;
            let q = v3(u, v, d.max(0.0).sqrt());
            let h = fbm(q * 1.7, 5, 4);
            let c = if (u + 0.35 * v + 0.1 * h).abs() < 0.07 { [235, 95, 60] } else if h > 0.06 { [112, 142, 84] } else { [28, 88, 158] };
            let s = 0.55 + 0.45 * sat(0.5 * q.z + 0.4 * v - 0.3 * u + 0.4);
            rgba.extend(c.map(|c| (c as f32 * s) as u8));
            rgba.push((sat(d * 16.0) * 255.0) as u8);
        }
    }
    egui::IconData { rgba, width: n, height: n }
}

fn main() -> eframe::Result {
    let shot = app::Shot::from_args();
    let size = shot.as_ref().map_or([1500.0, 920.0], |s| s.size);
    let opt = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_title("Tectonic").with_inner_size(size).with_min_inner_size([1180.0, 640.0]).with_icon(icon()).with_active(!shot.as_ref().is_some_and(|s| s.quiet())),
        renderer: eframe::Renderer::Wgpu,
        ..Default::default()
    };
    eframe::run_native("Tectonic", opt, Box::new(|cc| Ok(Box::new(app::App::new(cc, shot)))))
}
