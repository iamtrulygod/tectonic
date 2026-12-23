//! Uploads one frame to the GPU and draws it with `shader.wgsl`.
use crate::grid::Grid;
use crate::history::{Frame, F};
use crate::layers::*;
use crate::math::*;
use bytemuck::{Pod, Zeroable};
use eframe::egui::{self, Pos2, Rect};
use eframe::egui_wgpu::{self, wgpu, CallbackResources, CallbackTrait, ScreenDescriptor};
use rayon::prelude::*;
use std::collections::HashMap;
use std::sync::Arc;
use wgpu::util::DeviceExt;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Projection {
    Globe,
    Equirect,
    Mollweide,
}

/// Camera: how unit vectors map to the screen.
#[derive(Clone, Copy, PartialEq)]
pub struct View {
    pub kind: Projection,
    /// Degrees.
    pub lon: f32,
    pub lat: f32,
    pub zoom: f32,
}
const S2: f32 = std::f32::consts::SQRT_2;
const PI: f32 = std::f32::consts::PI;

impl View {
    /// Screen points per globe radius, or per radian on a map.
    pub fn scale(&self, r: Rect) -> f32 {
        let fit = match self.kind {
            Projection::Globe => r.width().min(r.height()) * 0.46,
            Projection::Equirect => (r.width() / (2.0 * PI)).min(r.height() / PI) * 0.97,
            Projection::Mollweide => (r.width() / (4.0 * S2)).min(r.height() / (2.0 * S2)) * 0.97,
        };
        fit * self.zoom
    }
    /// Camera axes: right, up, towards the viewer.
    pub fn axes(&self) -> (V3, V3, V3) {
        let f = V3::from_lat_lon(self.lat, self.lon);
        let (e, n) = f.east_north();
        (e, n, f)
    }
    pub fn unproject(&self, r: Rect, p: Pos2) -> Option<V3> {
        let k = self.scale(r);
        let (x, y) = ((p.x - r.center().x) / k, -(p.y - r.center().y) / k);
        match self.kind {
            Projection::Globe => {
                let d = 1.0 - x * x - y * y;
                let (e, n, f) = self.axes();
                (d >= 0.0).then(|| (e * x + n * y + f * d.max(0.0).sqrt()).norm())
            }
            Projection::Equirect => {
                let lat = y + self.lat.to_radians();
                (x.abs() <= PI && lat.abs() <= PI / 2.0).then(|| V3::from_lat_lon(lat.to_degrees(), x.to_degrees() + self.lon))
            }
            Projection::Mollweide => {
                let y = y / S2 + self.lat.to_radians().sin();
                if y.abs() > 1.0 {
                    return None;
                }
                let th = y.asin();
                let lon = PI * x / (2.0 * S2 * th.cos().max(1e-4));
                let lat = ((2.0 * th + (2.0 * th).sin()) / PI).clamp(-1.0, 1.0).asin();
                (lon.abs() <= PI).then(|| V3::from_lat_lon(lat.to_degrees(), lon.to_degrees() + self.lon))
            }
        }
    }
    pub fn project(&self, r: Rect, q: V3) -> Option<Pos2> {
        let k = self.scale(r);
        let at = |x: f32, y: f32| Some(r.center() + egui::vec2(x * k, -y * k));
        if self.kind == Projection::Globe {
            let (e, n, f) = self.axes();
            return if q.dot(f) > 0.03 { at(q.dot(e), q.dot(n)) } else { None };
        }
        let (lat, lon) = q.lat_lon();
        let lon = ((lon - self.lon + 540.0).rem_euclid(360.0) - 180.0).to_radians();
        let lat = lat.to_radians();
        if self.kind == Projection::Equirect {
            return at(lon, lat - self.lat.to_radians());
        }
        let mut th = lat;
        for _ in 0..12 {
            let d = 2.0 + 2.0 * (2.0 * th).cos();
            if d < 1e-4 {
                break;
            }
            th -= (2.0 * th + (2.0 * th).sin() - PI * lat.sin()) / d;
        }
        let th = th.clamp(-PI / 2.0, PI / 2.0);
        at(2.0 * S2 / PI * lon * th.cos(), S2 * (th.sin() - self.lat.to_radians().sin()))
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Default)]
struct Cell {
    g: [f32; 3],
    z: f32,
    val: f32,
    ice: f32,
    veg: f32,
    temp: f32,
    precip: f32,
    river: f32,
    volc: f32,
    strain: f32,
    cont: f32,
    marks: u32,
    damage: f32,
    lake: f32,
}
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Default)]
struct PlateGpu([[f32; 4]; 4]);
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Default)]
struct Uniform {
    right: [f32; 4],
    up: [f32; 4],
    fwd: [f32; 4],
    rect: [f32; 4],
    map: [f32; 4],
    show: [f32; 4],
    pick: [f32; 4],
    size: [u32; 4],
    back: [f32; 4],
}

/// One frame and layer, ready to upload.
pub struct Scene {
    grid: Arc<Grid>,
    cells: Vec<Cell>,
    plates: Vec<PlateGpu>,
    lut: Vec<[f32; 4]>,
    kind: Kind,
    o2: f32,
    id: u64,
}

/// Gives each plate a colour unlike those of the other plates present.
#[derive(Default)]
pub struct Painter {
    slots: HashMap<u32, usize>,
    count: u64,
}
impl Painter {
    pub fn scene(&mut self, f: &Frame, layer: &Layer) -> Scene {
        self.slots.retain(|k, _| f.plates.iter().any(|p| p.0 == *k));
        for p in &f.plates {
            if !self.slots.contains_key(&p.0) {
                let mut used = [0; PLATE_COLORS];
                self.slots.values().for_each(|&s| used[s] += 1);
                let s = (0..PLATE_COLORS).min_by_key(|&s| (used[s], (s + p.0 as usize * 5) % PLATE_COLORS)).unwrap();
                self.slots.insert(p.0, s);
            }
        }
        let g = &f.grid;
        // Land below sea level is drawn as a low plain, or the ocean would seem to cover it.
        let z: Vec<f32> = f.f[F::Z as usize].iter().enumerate().map(|(i, &z)| if f.land(i) { z.max(0.004) } else { z }).collect();
        // Plants reach the water's edge, so sea cells carry on the cover of the coast beside them.
        let green = |x: F, i: usize| {
            if f.land(i) {
                return f.get(x, i);
            }
            let (sum, n) = g.nb(i).iter().filter(|&&j| f.land(j as usize)).fold((0.0, 0), |s, &j| (s.0 + f.get(x, j as usize), s.1 + 1));
            sum / n.max(1) as f32
        };
        let cells = (0..g.n)
            .into_par_iter()
            .map(|i| {
                let d = g.grad(i, |j| z[j]);
                let v = (layer.get)(f, i);
                Cell {
                    g: [d.x, d.y, d.z],
                    z: z[i],
                    val: if v.is_nan() { -1.0 } else { layer.norm(v) },
                    ice: f.get(F::Ice, i),
                    // Whole part: plant cover in 1/255. Fraction: share of forest.
                    veg: (sat(green(F::Veg, i)) * 255.0).round() + sat(green(F::Wood, i)) * 0.99,
                    temp: f.get(F::Temp, i),
                    precip: f.get(F::Precip, i),
                    river: f.get(F::River, i),
                    volc: f.get(F::Volc, i),
                    strain: f.get(F::Strain, i),
                    // Passes 0.5 at the thickness that counts as continent.
                    cont: f.get(F::Hc, i) / (2.0 * crate::params::CONT),
                    marks: (f.marks[i] & 0xF0 | f.boundary(i)) as u32 | (f.plate[i] as u32) << 8,
                    damage: f.get(F::Imp, i),
                    lake: f.get(F::Lake, i),
                }
            })
            .collect();
        let row = |v: V3| [v.x, v.y, v.z, 0.0];
        let plates = f
            .plates
            .iter()
            .map(|(id, m)| {
                let c = plate_color(self.slots[id]);
                PlateGpu([row(m.0[0]), row(m.0[1]), row(m.0[2]), [c[0], c[1], c[2], 1.0]])
            })
            .collect();
        let lut = (0..256).map(|i| layer.color(i as f32 / 255.0)).map(|c| [c[0], c[1], c[2], 1.0]).collect();
        self.count += 1;
        Scene { grid: g.clone(), cells, plates, lut, kind: layer.kind, o2: f.o2, id: self.count }
    }
}

struct Gpu {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    uniform: wgpu::Buffer,
    lut: wgpu::Buffer,
    plates: wgpu::Buffer,
    /// Buffers that depend on the grid, with the grid they were built for.
    grid: Option<(usize, wgpu::Buffer, wgpu::BindGroup)>,
    scene: u64,
}
const MAX_PLATES: usize = 256;

/// Create the pipeline once at start-up.
pub fn init(rs: &egui_wgpu::RenderState) {
    let gpu = Gpu::new(&rs.device, rs.target_format);
    rs.renderer.write().callback_resources.insert(gpu);
}

impl Gpu {
    fn new(d: &wgpu::Device, format: wgpu::TextureFormat) -> Gpu {
        let module = d.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("planet"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shader.wgsl").into()),
        });
        let entry = |b: u32| wgpu::BindGroupLayoutEntry {
            binding: b,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: if b == 0 { wgpu::BufferBindingType::Uniform } else { wgpu::BufferBindingType::Storage { read_only: true } },
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let entries: Vec<_> = (0..7).map(entry).collect();
        let layout = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("planet"), entries: &entries });
        let pl = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("planet"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("planet"),
            layout: Some(&pl),
            vertex: wgpu::VertexState { module: &module, entry_point: Some("vs"), buffers: &[], compilation_options: Default::default() },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        let buf = |label, size: usize, usage| {
            d.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size: size as u64, usage: usage | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false })
        };
        Gpu {
            pipeline,
            layout,
            uniform: buf("uniform", size_of::<Uniform>(), wgpu::BufferUsages::UNIFORM),
            lut: buf("lut", 256 * 16, wgpu::BufferUsages::STORAGE),
            plates: buf("plates", MAX_PLATES * size_of::<PlateGpu>(), wgpu::BufferUsages::STORAGE),
            grid: None,
            scene: 0,
        }
    }

    fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        if let Some((_, _, bind)) = &self.grid {
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, bind, &[]);
            pass.draw(0..3, 0..1);
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub struct Overlays {
    pub boundaries: bool,
    pub rivers: bool,
    pub graticule: bool,
    pub coast: bool,
    pub detail: bool,
    pub relief: f32,
}

struct Draw {
    scene: Arc<Scene>,
    view: View,
    /// Where the planet is fitted; the whole panel is painted.
    rect: Rect,
    show: Overlays,
    pick: Option<V3>,
}
pub fn paint(ui: &egui::Ui, panel: Rect, rect: Rect, scene: Arc<Scene>, view: View, show: Overlays, pick: Option<V3>) {
    ui.painter().add(egui_wgpu::Callback::new_paint_callback(panel, Draw { scene, view, rect, show, pick }));
}

impl Draw {
    fn upload(&self, gpu: &mut Gpu, dev: &wgpu::Device, queue: &wgpu::Queue, ppp: f32) {
        let s = &*self.scene;
        let g = &*s.grid;
        if gpu.grid.as_ref().is_none_or(|x| x.0 != g.n) {
            let make = |label, bytes: &[u8]| {
                dev.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some(label), contents: bytes, usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST })
            };
            let pos: Vec<[f32; 4]> = g.pos.iter().map(|p| [p.x, p.y, p.z, 0.0]).collect();
            let pos = make("pos", bytemuck::cast_slice(&pos));
            let ring = make("ring", bytemuck::cast_slice(&g.ring));
            let guess = make("guess", bytemuck::cast_slice(&g.table));
            let cells = make("cells", bytemuck::cast_slice(&s.cells));
            let bufs = [&gpu.uniform, &pos, &ring, &guess, &cells, &gpu.plates, &gpu.lut];
            let entries: Vec<_> = bufs.iter().enumerate().map(|(i, b)| wgpu::BindGroupEntry { binding: i as u32, resource: b.as_entire_binding() }).collect();
            let bind = dev.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("planet"), layout: &gpu.layout, entries: &entries });
            gpu.grid = Some((g.n, cells, bind));
            gpu.scene = 0;
        }
        if gpu.scene != s.id {
            gpu.scene = s.id;
            queue.write_buffer(&gpu.grid.as_ref().unwrap().1, 0, bytemuck::cast_slice(&s.cells));
            queue.write_buffer(&gpu.plates, 0, bytemuck::cast_slice(&s.plates[..s.plates.len().min(MAX_PLATES)]));
            queue.write_buffer(&gpu.lut, 0, bytemuck::cast_slice(&s.lut));
        }
        let (e, n, f) = self.view.axes();
        let on = |b: bool| b as u32 as f32;
        let c = self.rect.center();
        let u = Uniform {
            right: [e.x, e.y, e.z, self.view.kind as u32 as f32],
            up: [n.x, n.y, n.z, s.kind as u32 as f32],
            fwd: [f.x, f.y, f.z, s.o2],
            rect: [c.x * ppp, c.y * ppp, self.view.scale(self.rect) * ppp, g.dx / crate::grid::R_EARTH],
            map: [self.view.lon.to_radians(), self.view.lat.to_radians(), self.show.relief, on(self.show.detail)],
            show: [on(self.show.boundaries), on(self.show.rivers), on(self.show.graticule), on(self.show.coast)],
            pick: self.pick.map_or([0.0; 4], |p| [p.x, p.y, p.z, 1.0]),
            size: [g.tab_n as u32, 0, 0, 0],
            back: [0.0; 4],
        };
        queue.write_buffer(&gpu.uniform, 0, bytemuck::bytes_of(&u));
    }
}

impl CallbackTrait for Draw {
    fn prepare(
        &self, dev: &wgpu::Device, queue: &wgpu::Queue, sd: &ScreenDescriptor, _: &mut wgpu::CommandEncoder, res: &mut CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        if let Some(gpu) = res.get_mut::<Gpu>() {
            self.upload(gpu, dev, queue, sd.pixels_per_point);
        }
        vec![]
    }
    fn paint(&self, _: egui::PaintCallbackInfo, pass: &mut wgpu::RenderPass<'static>, res: &CallbackResources) {
        if let Some(gpu) = res.get::<Gpu>() {
            gpu.draw(pass);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn projections_invert() {
        let r = Rect::from_min_size(Pos2::new(40.0, 20.0), egui::vec2(1200.0, 700.0));
        for kind in [Projection::Globe, Projection::Equirect, Projection::Mollweide] {
            let v = View { kind, lon: 40.0, lat: 12.0, zoom: 1.3 };
            for (la, lo) in [(5.0, 30.0), (-20.0, 60.0), (44.0, 10.0), (12.0, 40.0)] {
                let q = V3::from_lat_lon(la, lo);
                let b = v.unproject(r, v.project(r, q).unwrap()).unwrap();
                assert!((b - q).len() < 2e-3, "{kind:?} {la} {lo} {}", (b - q).len());
            }
        }
    }

    /// The shader and `View` both invert the projection. Once they disagreed on where longitude
    /// starts, so maps were mirrored against clicks. Paint each cell with its own coordinates and
    /// check that every pixel shows the place `unproject` says it does.
    #[test]
    fn shader_draws_each_place_where_clicks_land() {
        let Some((dev, queue)) = card() else { return };
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let mut gpu = Gpu::new(dev, format);
        let sim = crate::planet::Sim::new(crate::params::Params { level: 5, ..Default::default() });
        let frame = Frame::of(&sim);
        let (w, h) = (640u32, 400u32);
        let r = Rect::from_min_size(Pos2::ZERO, egui::vec2(w as f32, h as f32));
        let mut painter = Painter::default();
        let gets: [(fn(&Frame, usize) -> f32, fn(V3) -> f32); 3] =
            [(|f, i| f.grid.pos[i].x, |q| q.x), (|f, i| f.grid.pos[i].y, |q| q.y), (|f, i| f.grid.pos[i].z, |q| q.z)];
        for kind in [Projection::Globe, Projection::Equirect, Projection::Mollweide] {
            let view = View { kind, lon: 70.0, lat: if kind == Projection::Globe { 25.0 } else { 8.0 }, zoom: 1.1 };
            for (get, want) in gets {
                let layer = Layer { name: "", group: "", unit: "", about: "", lo: -1.0, hi: 1.0, log: false, ramp: &[[0; 3], [255; 3]], kind: Kind::Scalar, get };
                let show = Overlays { boundaries: false, rivers: false, graticule: false, coast: false, detail: false, relief: 0.0 };
                let d = Draw { scene: Arc::new(painter.scene(&frame, &layer)), view, rect: r, show, pick: None };
                d.upload(&mut gpu, dev, queue, 1.0);
                let px = render(&gpu, dev, queue, format, w, h);
                let mut seen = 0;
                for y in (3..h).step_by(13) {
                    for x in (3..w).step_by(13) {
                        let at = Pos2::new(x as f32 + 0.5, y as f32 + 0.5);
                        let Some(q) = view.unproject(r, at) else { continue };
                        // Skip the darkened rim of the globe.
                        if kind == Projection::Globe && q.dot(view.axes().2) < 0.6 {
                            continue;
                        }
                        let got = px[((y * w + x) * 4) as usize] as f32 / 255.0 * 2.0 - 1.0;
                        assert!((got - want(q)).abs() < 0.03, "{kind:?} at {at:?}: drew {got}, expected {}", want(q));
                        seen += 1;
                    }
                }
                assert!(seen > 200, "{kind:?} only checked {seen}");
            }
        }
    }

    /// Decorative relief of 150 m once drew ponds on every low plain and bare islands in every shallow sea.
    #[test]
    fn decoration_does_not_turn_land_into_water() {
        // One half a plain 60 m high under plants, the other a sea 60 m deep.
        draws_land_and_sea(|p| if p.x > 0.0 { 0.06 } else { -0.06 });
    }

    /// A steep slope once carried on past the next cell. Shelves beside the deep sea grew bare islands and
    /// plains beside mountains filled with water.
    #[test]
    fn slopes_do_not_turn_land_into_water() {
        draws_land_and_sea(|p| match (p.x > 0.0, (p.z * 6.0).sin() > 0.0) {
            (true, true) => 3.0,
            (true, false) => 0.02,
            (false, true) => -4.0,
            (false, false) => -0.02,
        });
    }

    /// Draw a planet with land where x > 0 and sea elsewhere, and check the colour of every pixel off the coast.
    fn draws_land_and_sea(height: impl Fn(V3) -> f32) {
        let frame = simple_planet(height);
        let scene = Painter::default().scene(&frame, &crate::layers::LAYERS[0]);
        let g = &frame.grid;
        let shore = (0..g.n).filter(|&i| g.pos[i].x <= 0.0 && g.nb(i).iter().any(|&j| g.pos[j as usize].x > 0.0));
        assert!(shore.into_iter().all(|i| scene.cells[i].veg > 200.0), "plants stop short of the shore");
        let Some(px) = photo(&frame, false) else { return };
        let off: Vec<_> = px.iter().filter(|(q, _)| q.x.abs() > 0.05).collect();
        let wrong = off.iter().filter(|(q, c)| (c[2] > c[0]) != (q.x < 0.0)).count();
        assert!(off.len() > 50_000 && wrong == 0, "{wrong} of {} pixels show land as water or water as land", off.len());
    }

    /// Rivers were once drawn straight across lakes. They must end at the shore and go on from the outlet.
    #[test]
    fn river_lines_stop_at_lakes() {
        let mut frame = simple_planet(|p| if p.x > 0.9 { 0.1 } else { 0.3 });
        let g = frame.grid.clone();
        frame.f[F::Lake as usize] = g.pos.iter().map(|p| if p.x > 0.9 { 0.1 } else { 0.0 }).collect();
        frame.f[F::River as usize].fill(3.0);
        let (Some(with), Some(without)) = (photo(&frame, true), photo(&frame, false)) else { return };
        let changed = |on: &dyn Fn(f32) -> bool| {
            let here: Vec<bool> = with.iter().zip(&without).filter(|(a, _)| on(a.0.x)).map(|(a, b)| a.1 != b.1).collect();
            here.iter().filter(|&&c| c).count() as f32 / here.len() as f32
        };
        let (lake, land) = (changed(&|x| x > 0.93), changed(&|x| x < 0.87));
        assert!(lake == 0.0 && land > 0.05, "river lines cover {lake} of the lake and {land} of the land");
    }

    /// Mild, green land where x > 0 and nothing else going on.
    fn simple_planet(height: impl Fn(V3) -> f32) -> Frame {
        let sim = crate::planet::Sim::new(crate::params::Params { level: 5, ..Default::default() });
        let mut frame = Frame::of(&sim);
        let g = frame.grid.clone();
        frame.f[F::Z as usize] = g.pos.iter().map(|&p| height(p)).collect();
        for (field, land, water) in [(F::Veg, 1.0, 0.0), (F::Temp, 15.0, 15.0), (F::Precip, 1.0, 1.0)] {
            frame.f[field as usize] = g.pos.iter().map(|p| if p.x > 0.0 { land } else { water }).collect();
        }
        for field in [F::Ice, F::Lake, F::Volc, F::Strain, F::Imp, F::River, F::Wood] {
            frame.f[field as usize].fill(0.0);
        }
        frame.marks.fill(0);
        frame
    }

    /// The colour of each point on a map in natural colours. None without a graphics adapter.
    fn photo(frame: &Frame, rivers: bool) -> Option<Vec<(V3, [u8; 3])>> {
        let scene = Arc::new(Painter::default().scene(frame, &crate::layers::LAYERS[0]));
        let (dev, queue) = card()?;
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let mut gpu = Gpu::new(dev, format);
        let (w, h) = (640u32, 400u32);
        let r = Rect::from_min_size(Pos2::ZERO, egui::vec2(w as f32, h as f32));
        let view = View { kind: Projection::Equirect, lon: 0.0, lat: 0.0, zoom: 1.0 };
        let show = Overlays { boundaries: false, rivers, graticule: false, coast: false, detail: true, relief: 1.0 };
        Draw { scene, view, rect: r, show, pick: None }.upload(&mut gpu, dev, queue, 1.0);
        let px = render(&gpu, dev, queue, format, w, h);
        let at = |k: u32| view.unproject(r, Pos2::new((k % w) as f32 + 0.5, (k / w) as f32 + 0.5));
        Some((0..w * h).filter_map(|k| at(k).map(|q| (q, px[k as usize * 4..][..3].try_into().unwrap()))).collect())
    }

    /// The graphics card, opened once for all tests. Each test once opened it for itself, and a run of all tests hung inside the
    /// driver while four of them did so at the same moment.
    fn card() -> Option<&'static (wgpu::Device, wgpu::Queue)> {
        static CARD: std::sync::OnceLock<Option<(wgpu::Device, wgpu::Queue)>> = std::sync::OnceLock::new();
        CARD.get_or_init(|| {
            let Ok(ad) = pollster(wgpu::Instance::default().request_adapter(&Default::default())) else {
                eprintln!("skipped: no graphics adapter");
                return None;
            };
            Some(pollster(ad.request_device(&Default::default())).unwrap())
        })
        .as_ref()
    }

    /// Wait for a future that resolves without help from another task.
    fn pollster<T>(f: impl std::future::Future<Output = T>) -> T {
        let mut f = std::pin::pin!(f);
        let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
        loop {
            if let std::task::Poll::Ready(v) = f.as_mut().poll(&mut cx) {
                return v;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    }

    fn render(gpu: &Gpu, dev: &wgpu::Device, queue: &wgpu::Queue, format: wgpu::TextureFormat, w: u32, h: u32) -> Vec<u8> {
        let size = wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 };
        let tex = dev.create_texture(&wgpu::TextureDescriptor {
            label: None, size, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC, view_formats: &[],
        });
        let buf = dev.create_buffer(&wgpu::BufferDescriptor {
            label: None, size: (w * h * 4) as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false,
        });
        let view = tex.create_view(&Default::default());
        let mut enc = dev.create_command_encoder(&Default::default());
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view, depth_slice: None, resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                })],
                ..Default::default()
            });
            gpu.draw(&mut pass);
        }
        assert_eq!(w * 4 % 256, 0, "rows must be 256-byte aligned");
        enc.copy_texture_to_buffer(
            tex.as_image_copy(),
            wgpu::TexelCopyBufferInfo { buffer: &buf, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: None } },
            size,
        );
        queue.submit([enc.finish()]);
        // Another test's poll may be the one that finishes this read, a moment after ours returns.
        let (done, ready) = std::sync::mpsc::channel();
        buf.slice(..).map_async(wgpu::MapMode::Read, move |r| done.send(r).unwrap());
        dev.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        ready.recv().unwrap().unwrap();
        let v = buf.slice(..).get_mapped_range().unwrap().to_vec();
        v
    }
}
