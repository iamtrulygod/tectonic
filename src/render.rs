//! Uploads one frame to the GPU and draws it with `shader.wgsl`.
use crate::atlas::{Atlas, Window};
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
    /// Stereographic around the place in the middle, for a closer look without distortion.
    Region,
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
            // 70 degrees from the middle to the corners.
            Projection::Region => r.size().length() / 2.8,
        };
        fit * self.zoom
    }
    /// How large a piece of ground looks here, compared with one in the middle of the map or globe.
    pub fn stretch(&self, q: V3) -> f32 {
        match self.kind {
            Projection::Globe => q.dot(self.axes().2).max(0.0),
            Projection::Equirect => 1.0 / (1.0 - q.y * q.y).sqrt().max(0.05),
            Projection::Mollweide => 1.0,
            Projection::Region => (2.0 / (1.0 + q.dot(self.axes().2)).max(0.01)).powi(2),
        }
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
            Projection::Region => {
                let m = 1.0 / (1.0 + (x * x + y * y) / 4.0);
                let (e, n, f) = self.axes();
                Some(((e * x + n * y) * m + f * (2.0 * m - 1.0)).norm())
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
        if self.kind == Projection::Region {
            let (e, n, f) = self.axes();
            let m = 2.0 / (1.0 + q.dot(f)).max(1e-3);
            // The far side lies beyond the edges, unless one zooms out.
            return if q.dot(f) > -0.7 { at(q.dot(e) * m, q.dot(n) * m) } else { None };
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
    sway: [f32; 3],
    fill: f32,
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
                    sway: { let s = f.sway(i); [s.x, s.y, s.z] },
                    fill: 0.0,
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
        Scene { grid: g.clone(), cells, plates, lut, kind: if layer.finished() { Kind::Natural } else { layer.kind }, o2: f.o2, id: self.count }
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
    views: Views,
}

/// The satellite view and the fantasy map, with the pictures they are drawn from.
struct Views {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    smp: wgpu::Sampler,
    /// The pictures in use, and the closer look at a part of them if there is one.
    of: Option<(Arc<Pictures>, Option<Arc<Close>>, wgpu::BindGroup)>,
    /// The large pictures, which stay when only the closer look changes.
    wide: Vec<wgpu::TextureView>,
    window: wgpu::Buffer,
    /// The last scene is one of the two.
    on: bool,
}
const MAX_PLATES: usize = 256;

/// Create the pipeline once at start-up.
pub fn init(rs: &egui_wgpu::RenderState) {
    let gpu = Gpu::new(&rs.device, rs.target_format);
    rs.renderer.write().callback_resources.insert(gpu);
}

impl Gpu {
    fn new(d: &wgpu::Device, format: wgpu::TextureFormat) -> Gpu {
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
        let pipeline = pipeline(d, format, &layout, concat!(include_str!("sphere.wgsl"), include_str!("shader.wgsl")));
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
            views: Views::new(d, format),
        }
    }

    fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        if let (true, Some((_, _, bind))) = (self.views.on, &self.views.of) {
            pass.set_pipeline(&self.views.pipeline);
            pass.set_bind_group(0, bind, &[]);
            return pass.draw(0..3, 0..1);
        }
        if let Some((_, _, bind)) = &self.grid {
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, bind, &[]);
            pass.draw(0..3, 0..1);
        }
    }
}

/// A pipeline that covers the panel with one shader.
fn pipeline(d: &wgpu::Device, format: wgpu::TextureFormat, layout: &wgpu::BindGroupLayout, source: &str) -> wgpu::RenderPipeline {
    let module = d.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("planet"), source: wgpu::ShaderSource::Wgsl(source.into()) });
    let pl = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("planet"), bind_group_layouts: &[Some(layout)], immediate_size: 0 });
    d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("planet"),
        layout: Some(&pl),
        vertex: wgpu::VertexState { module: &module, entry_point: Some("vs"), buffers: &[], compilation_options: Default::default() },
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some("fs"),
            targets: &[Some(wgpu::ColorTargetState { format, blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING), write_mask: wgpu::ColorWrites::ALL })],
            compilation_options: Default::default(),
        }),
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    })
}

/// A picture as the graphics card wants it, followed by ever smaller copies.
type Copies = Arc<Vec<Vec<u8>>>;
const PAIR: wgpu::TextureFormat = wgpu::TextureFormat::Rg16Float;
const FOUR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const ONE: wgpu::TextureFormat = wgpu::TextureFormat::R8Unorm;
/// Where views.wgsl looks for each picture of the whole planet: height and distance to the shore, colours, wash, cover, clouds of the day (see sky.rs), sizes of
/// lands, and the usual share of clouds.
const WIDE: [(u32, wgpu::TextureFormat); 7] = [(1, PAIR), (2, FOUR), (3, FOUR), (5, FOUR), (9, FOUR), (10, ONE), (11, ONE)];
/// And those of the closer look: height and distance to the shore, and colours.
const NEAR: [(u32, wgpu::TextureFormat); 2] = [(6, PAIR), (7, FOUR)];

/// The finished planet for the graphics card.
pub struct Pictures {
    all: [Copies; WIDE.len()],
    ease: f32,
}
/// A window's height, distance to the shore and colours, see `Atlas::closer`.
pub struct Close {
    pub window: Window,
    /// Pixels along its edge.
    n: usize,
    all: [Copies; NEAR.len()],
}
impl Close {
    pub fn new(a: &Atlas) -> Option<Close> {
        Some(Close { window: a.cube.window?, n: a.cube.n, all: [reliefs(a), colors(&a.color, 1)] })
    }
    /// Ground that a pixel covers, radians.
    pub fn pixel(&self) -> f32 {
        2.0 * self.window.half / self.n as f32
    }
}
fn bytes<T: bytemuck::Pod>(v: Vec<Vec<T>>) -> Copies {
    Arc::new(v.iter().map(|v| bytemuck::cast_slice(v).to_vec()).collect())
}
fn reliefs(a: &Atlas) -> Copies {
    let relief = a.height.iter().zip(&a.coast).map(|(&h, &c)| [h, c]).collect();
    bytes(halved(a.cube.n, relief, |v| [0, 1].map(|k| v.iter().map(|p| p[k]).sum::<f32>() * 0.25)).into_iter().map(|v| v.into_iter().map(|p| p.map(half)).collect()).collect())
}
fn colors(v: &[[u8; 4]], faces: usize) -> Copies {
    bytes(halved((v.len() / faces).isqrt(), v.to_vec(), |v| std::array::from_fn(|k| (v.iter().map(|p| p[k] as u32).sum::<u32>() / 4) as u8)))
}
fn shares(v: &[u8]) -> Copies {
    bytes(halved((v.len() / 6).isqrt(), v.to_vec(), |v| ((v.iter().map(|&x| x as u32).sum::<u32>() + 2) / 4) as u8))
}
/// Halve square pictures, six or one, until nothing is left to halve. Each result holds one size of all.
fn halved<T: Copy + Send + Sync>(n: usize, first: Vec<T>, mean: impl Fn([T; 4]) -> T + Sync) -> Vec<Vec<T>> {
    let faces = first.len() / (n * n);
    let mut all = vec![first];
    let mut n = n;
    while n > 1 {
        let m = n / 2;
        let last = all.last().unwrap();
        let next = (0..faces * m * m)
            .into_par_iter()
            .map(|i| {
                let (f, y, x) = (i / (m * m), i / m % m, i % m);
                let at = |x: usize, y: usize| last[(f * n + y) * n + x];
                mean([at(2 * x, 2 * y), at(2 * x + 1, 2 * y), at(2 * x, 2 * y + 1), at(2 * x + 1, 2 * y + 1)])
            })
            .collect();
        all.push(next);
        n = m;
    }
    all
}
/// Half precision, enough for a metre of height.
fn half(x: f32) -> u16 {
    let b = x.to_bits();
    let (sign, e, m) = ((b >> 16 & 0x8000) as u16, (b >> 23 & 255) as i32 - 112, b >> 13 & 0x3ff);
    if e <= 0 { sign } else if e >= 31 { sign | 0x7bff } else { sign | (e as u16) << 10 | m as u16 }
}
impl Pictures {
    pub fn new(a: &Atlas) -> Pictures {
        // What has not been worked out is black, a pixel to each face.
        Pictures { all: WIDE.map(|(_, f)| Arc::new(vec![vec![0; 6 * f.block_copy_size(None).unwrap() as usize]])), ease: 1.0 }.and(a)
    }
    /// The same with what `a` has besides.
    pub fn and(&self, a: &Atlas) -> Pictures {
        let new = |k: usize| match k {
            0 => (!a.height.is_empty()).then(|| reliefs(a)),
            5 => (!a.isles.is_empty()).then(|| shares(&a.isles)),
            6 => (!a.cloudy.is_empty()).then(|| shares(&a.cloudy)),
            _ => Some([&a.color, &a.wash, &a.cover, &a.sky.kinds][k - 1]).filter(|v| !v.is_empty()).map(|v| colors(v, 6)),
        };
        Pictures { all: std::array::from_fn(|k| new(k).unwrap_or_else(|| self.all[k].clone())), ease: if a.sky.kinds.is_empty() { self.ease } else { a.sky.ease } }
    }
}

impl Views {
    fn new(d: &wgpu::Device, format: wgpu::TextureFormat) -> Views {
        let entry = |b: u32| wgpu::BindGroupLayoutEntry {
            binding: b,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: match b {
                0 | 8 => wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                4 => wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                _ => wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: if !(6..8).contains(&b) { wgpu::TextureViewDimension::Cube } else { wgpu::TextureViewDimension::D2 },
                    multisampled: false,
                },
            },
            count: None,
        };
        let layout = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("views"), entries: &std::array::from_fn::<_, 12, _>(|b| entry(b as u32)) });
        let code = concat!(include_str!("sphere.wgsl"), include_str!("views.wgsl")).to_string();
        // Tests can try out a changed shader without a new build.
        #[cfg(test)]
        let code = std::env::var("SHADERS").map_or(code, |d| ["sphere.wgsl", "views.wgsl"].map(|f| std::fs::read_to_string(format!("{d}/{f}")).unwrap()).concat());
        let pipeline = pipeline(d, format, &layout, &code);
        let smp = d.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, mipmap_filter: wgpu::MipmapFilterMode::Linear, ..Default::default()
        });
        let window = d.create_buffer(&wgpu::BufferDescriptor { label: Some("window"), size: 48, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        Views { pipeline, layout, smp, of: None, wide: vec![], window, on: false }
    }
    fn load(&mut self, p: &Arc<Pictures>, close: Option<&(Arc<Close>, f32)>, uniform: &wgpu::Buffer, d: &wgpu::Device, queue: &wgpu::Queue) {
        // Where the window lies, and how much of it shows while it fades in.
        let at: [[f32; 4]; 3] = close.map_or([[0.0; 4]; 3], |(c, shows)| {
            let w = &c.window;
            [[w.mid.x, w.mid.y, w.mid.z, w.half], [w.east.x, w.east.y, w.east.z, *shows], [w.north.x, w.north.y, w.north.z, 0.0]]
        });
        queue.write_buffer(&self.window, 0, bytemuck::cast_slice(&at));
        let same = self.of.as_ref().is_some_and(|o| Arc::ptr_eq(&o.0, p));
        let close = close.map(|c| &c.0);
        if same && self.of.as_ref().is_some_and(|o| match (&o.1, close) { (Some(a), Some(b)) => Arc::ptr_eq(a, b), (None, None) => true, _ => false }) {
            return;
        }
        let old = self.of.take().map(|o| o.0);
        let picture = |format: wgpu::TextureFormat, levels: &[Vec<u8>], faces: u32| {
            let bytes = format.block_copy_size(None).unwrap();
            let edge = (levels[0].len() / (bytes * faces) as usize).isqrt() as u32;
            let size = wgpu::Extent3d { width: edge, height: edge, depth_or_array_layers: faces };
            let tex = d.create_texture(&wgpu::TextureDescriptor {
                label: Some("finished planet"), size, mip_level_count: levels.len() as u32, sample_count: 1, dimension: wgpu::TextureDimension::D2, format,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST, view_formats: &[],
            });
            for (k, all) in levels.iter().enumerate() {
                let n = edge >> k;
                // One face at a time keeps each upload small.
                for (f, face) in all.chunks(all.len() / faces as usize).enumerate() {
                    queue.write_texture(
                        wgpu::TexelCopyTextureInfo { texture: &tex, mip_level: k as u32, origin: wgpu::Origin3d { x: 0, y: 0, z: f as u32 }, aspect: wgpu::TextureAspect::All },
                        face,
                        wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(n * bytes), rows_per_image: Some(n) },
                        wgpu::Extent3d { width: n, height: n, depth_or_array_layers: 1 },
                    );
                }
            }
            tex.create_view(&wgpu::TextureViewDescriptor { dimension: Some(if faces == 6 { wgpu::TextureViewDimension::Cube } else { wgpu::TextureViewDimension::D2 }), ..Default::default() })
        };
        for (k, (_, format)) in WIDE.into_iter().enumerate() {
            // Those on the card already stay there.
            if old.as_ref().is_none_or(|o| !Arc::ptr_eq(&o.all[k], &p.all[k])) {
                let view = picture(format, &p.all[k], 6);
                if k < self.wide.len() { self.wide[k] = view } else { self.wide.push(view) }
            }
        }
        let near: Vec<_> = NEAR.into_iter().enumerate().map(|(k, (_, format))| close.map_or_else(|| picture(format, &[vec![0; 4]], 1), |c| picture(format, &c.all[k], 1))).collect();
        let mut entries = vec![wgpu::BindGroupEntry { binding: 0, resource: uniform.as_entire_binding() }, wgpu::BindGroupEntry { binding: 8, resource: self.window.as_entire_binding() }];
        entries.extend(WIDE.iter().chain(&NEAR).zip(self.wide.iter().chain(&near)).map(|(&(binding, _), v)| wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::TextureView(v) }));
        entries.push(wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::Sampler(&self.smp) });
        let bind = d.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("views"), layout: &self.layout, entries: &entries });
        self.of = Some((p.clone(), close.cloned(), bind));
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
    /// In the satellite view: how much of a chart of the sea floor shows, from 0 for a photograph to 1.
    pub floor: f32,
    /// In the satellite view: how much of the usual share of the sky is under clouds, 0 to 1.
    pub clouds: f32,
}

struct Draw {
    scene: Arc<Scene>,
    view: View,
    /// Where the planet is fitted; the whole panel is painted.
    rect: Rect,
    show: Overlays,
    pick: Option<V3>,
    /// One of the two views in detail, with its pictures, in place of `scene`.
    finished: Option<(Kind, Arc<Pictures>)>,
    /// A closer look at a part of it, and how far it has faded in, 0..1.
    close: Option<(Arc<Close>, f32)>,
    /// Size of the panel in points.
    panel: egui::Vec2,
}
#[allow(clippy::too_many_arguments)]
pub fn paint(
    ui: &egui::Ui, panel: Rect, rect: Rect, scene: Arc<Scene>, finished: Option<(Kind, Arc<Pictures>)>, close: Option<(Arc<Close>, f32)>, view: View, show: Overlays, pick: Option<V3>,
) {
    ui.painter().add(egui_wgpu::Callback::new_paint_callback(panel, Draw { scene, view, rect, show, pick, finished, close, panel: panel.size() }));
}

impl Draw {
    fn upload(&self, gpu: &mut Gpu, dev: &wgpu::Device, queue: &wgpu::Queue, ppp: f32) {
        let s = &*self.scene;
        let g = &*s.grid;
        gpu.views.on = self.finished.is_some();
        if let Some((_, p)) = &self.finished {
            gpu.views.load(p, self.close.as_ref(), &gpu.uniform, dev, queue);
        } else if gpu.grid.as_ref().is_none_or(|x| x.0 != g.n) {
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
        if self.finished.is_none() && gpu.scene != s.id {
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
            up: [n.x, n.y, n.z, self.finished.as_ref().map_or(s.kind, |f| f.0) as u32 as f32],
            fwd: [f.x, f.y, f.z, s.o2],
            rect: [c.x * ppp, c.y * ppp, self.view.scale(self.rect) * ppp, g.dx / crate::grid::R_EARTH],
            map: [self.view.lon.to_radians(), self.view.lat.to_radians(), self.show.relief, on(self.show.detail)],
            show: [on(self.show.boundaries), on(self.show.rivers), on(self.show.graticule), on(self.show.coast)],
            pick: self.pick.and_then(|p| self.view.project(self.rect, p)).map_or([0.0; 4], |p| [p.x * ppp, p.y * ppp, 0.0, 1.0]),
            size: [g.tab_n as u32, (self.panel.x * ppp) as u32, (self.panel.y * ppp) as u32, 0],
            back: [self.finished.as_ref().map_or(1.0, |f| f.1.ease), self.show.floor, ppp, self.show.clouds],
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

/// Drawing without a window.
pub mod offscreen {
    use super::*;

    /// The graphics card, opened once for all tests. Each test once opened it for itself, and a run of all tests hung inside the
    /// driver while four of them did so at the same moment.
    pub fn card() -> Option<&'static (wgpu::Device, wgpu::Queue)> {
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

    /// Milliseconds for one of `n` frames that are drawn but never fetched.
    #[cfg(test)]
    pub(super) fn pace(gpu: &Gpu, dev: &wgpu::Device, queue: &wgpu::Queue, format: wgpu::TextureFormat, w: u32, h: u32, n: u32) -> f32 {
        let tex = dev.create_texture(&wgpu::TextureDescriptor {
            label: None, size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1,
            dimension: wgpu::TextureDimension::D2, format, usage: wgpu::TextureUsages::RENDER_ATTACHMENT, view_formats: &[],
        });
        let view = tex.create_view(&Default::default());
        let start = std::time::Instant::now();
        for _ in 0..n {
            let mut enc = dev.create_command_encoder(&Default::default());
            gpu.draw(&mut pass(&mut enc, &view));
            queue.submit([enc.finish()]);
        }
        dev.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        start.elapsed().as_secs_f32() * 1e3 / n as f32
    }

    pub(super) fn render(gpu: &Gpu, dev: &wgpu::Device, queue: &wgpu::Queue, format: wgpu::TextureFormat, w: u32, h: u32) -> Vec<u8> {
        fetch(dev, queue, format, w, h, |enc, view| {
            gpu.draw(&mut pass(enc, view));
            vec![]
        })
    }
    fn pass<'a>(enc: &'a mut wgpu::CommandEncoder, view: &wgpu::TextureView) -> wgpu::RenderPass<'a> {
        enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view, depth_slice: None, resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
            })],
            ..Default::default()
        })
    }
    /// What a window of so many pixels would show, `ppp` of them to a point. None without a graphics card.
    pub fn window(w: u32, h: u32, ppp: f32, mut ui: impl FnMut(&mut egui::Ui)) -> Option<Vec<u8>> {
        let (dev, queue) = card()?;
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let mut painter = egui_wgpu::Renderer::new(dev, format, Default::default());
        painter.callback_resources.insert(Gpu::new(dev, format));
        let mut input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(w as f32, h as f32) / ppp)), ..Default::default() };
        input.viewports.entry(egui::ViewportId::ROOT).or_default().native_pixels_per_point = Some(ppp);
        let ctx = egui::Context::default();
        let out = ctx.run_ui(input, &mut ui);
        out.textures_delta.set.iter().flat_map(|(id, all)| all.iter().map(move |d| (id, d))).for_each(|(id, d)| painter.update_texture(dev, queue, *id, d));
        let (jobs, screen) = (ctx.tessellate(out.shapes, ppp), egui_wgpu::ScreenDescriptor { size_in_pixels: [w, h], pixels_per_point: ppp });
        Some(fetch(dev, queue, format, w, h, |enc, view| {
            let first = painter.update_buffers(dev, queue, enc, &jobs, &screen);
            painter.render(&mut pass(enc, view).forget_lifetime(), &jobs, &screen);
            first
        }))
    }
    /// Draw a picture and get its pixels. What `draw` returns is sent off first.
    fn fetch(
        dev: &wgpu::Device, queue: &wgpu::Queue, format: wgpu::TextureFormat, w: u32, h: u32,
        draw: impl FnOnce(&mut wgpu::CommandEncoder, &wgpu::TextureView) -> Vec<wgpu::CommandBuffer>,
    ) -> Vec<u8> {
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
        let first = draw(&mut enc, &view);
        assert_eq!(w * 4 % 256, 0, "rows must be 256-byte aligned");
        enc.copy_texture_to_buffer(
            tex.as_image_copy(),
            wgpu::TexelCopyBufferInfo { buffer: &buf, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: None } },
            size,
        );
        queue.submit(first.into_iter().chain([enc.finish()]));
        // Another test's poll may be the one that finishes this read, a moment after ours returns.
        let (done, ready) = std::sync::mpsc::channel();
        buf.slice(..).map_async(wgpu::MapMode::Read, move |r| done.send(r).unwrap());
        dev.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        ready.recv().unwrap().unwrap();
        let v = buf.slice(..).get_mapped_range().unwrap().to_vec();
        v
    }

    /// One of the two views of the finished planet as red, green, blue and coverage of each pixel. None without a graphics card.
    pub fn view(pictures: Arc<Pictures>, kind: Kind, view: View, show: Overlays, w: u32, h: u32) -> Option<Vec<u8>> {
        closer(pictures, None, kind, view, show, w, h)
    }
    /// The same with a closer look at a part of it.
    pub fn closer(pictures: Arc<Pictures>, close: Option<Arc<Close>>, kind: Kind, view: View, show: Overlays, w: u32, h: u32) -> Option<Vec<u8>> {
        let (dev, queue) = card()?;
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let mut gpu = Gpu::new(dev, format);
        let r = Rect::from_min_size(Pos2::ZERO, egui::vec2(w as f32, h as f32));
        let scene = Arc::new(Scene { grid: Arc::new(Grid::new(1)), cells: vec![], plates: vec![], lut: vec![], kind, o2: 0.0, id: 1 });
        Draw { scene, view, rect: r, show, pick: None, finished: Some((kind, pictures)), close: close.map(|c| (c, 1.0)), panel: r.size() }.upload(&mut gpu, dev, queue, 1.0);
        Some(render(&gpu, dev, queue, format, w, h))
    }
}

#[cfg(test)]
mod tests {
    use super::offscreen::*;
    use super::*;
    use std::time::Instant;
    #[test]
    fn projections_invert() {
        let r = Rect::from_min_size(Pos2::new(40.0, 20.0), egui::vec2(1200.0, 700.0));
        for kind in [Projection::Globe, Projection::Equirect, Projection::Mollweide, Projection::Region] {
            let v = View { kind, lon: 40.0, lat: 12.0, zoom: 1.3 };
            for (la, lo) in [(5.0, 30.0), (-20.0, 60.0), (44.0, 10.0), (12.0, 40.0)] {
                let q = V3::from_lat_lon(la, lo);
                let b = v.unproject(r, v.project(r, q).unwrap()).unwrap();
                assert!((b - q).len() < 2e-3, "{kind:?} {la} {lo} {}", (b - q).len());
            }
        }
    }

    /// cargo test --release --lib how_long_a_frame_takes -- --ignored --nocapture
    #[test]
    #[ignore]
    fn how_long_a_frame_takes() {
        let Some((dev, queue)) = card() else { return };
        let mut sim = crate::planet::Sim::new(crate::params::Params { level: 5, t_start: -100.0, ..Default::default() });
        sim.step();
        let start = Instant::now();
        let atlas = crate::atlas::Atlas::new(&Frame::of(&sim), crate::atlas::QUICK, 1);
        eprintln!("{:.2} s for the rough picture of the planet", start.elapsed().as_secs_f32());
        let pictures = Arc::new(Pictures::new(&atlas));
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let (w, h) = (1920, 1080);
        let r = Rect::from_min_size(Pos2::ZERO, egui::vec2(w as f32, h as f32));
        for (name, kind, zoom, clouds) in [
            ("globe", Kind::Satellite, 1.0, 0.0), ("globe with clouds", Kind::Satellite, 1.0, 1.0), ("globe with half the clouds", Kind::Satellite, 1.0, 0.5),
            ("close up", Kind::Satellite, 6.0, 0.0), ("close up with clouds", Kind::Satellite, 6.0, 1.0), ("close up with half the clouds", Kind::Satellite, 6.0, 0.5),
            ("fantasy globe", Kind::Fantasy, 1.0, 0.0), ("fantasy map close up", Kind::Fantasy, 6.0, 0.0),
        ] {
            let mut gpu = Gpu::new(dev, format);
            let scene = Arc::new(Scene { grid: Arc::new(Grid::new(1)), cells: vec![], plates: vec![], lut: vec![], kind, o2: 0.0, id: 1 });
            let show = Overlays { boundaries: false, rivers: false, graticule: false, coast: false, detail: true, relief: 1.0, floor: 0.0, clouds };
            let view = View { kind: Projection::Globe, lon: 20.0, lat: 20.0, zoom };
            Draw { scene, view, rect: r, show, pick: None, finished: Some((kind, pictures.clone())), close: None, panel: r.size() }.upload(&mut gpu, dev, queue, 1.0);
            let mut ms: Vec<f32> = (0..9).map(|_| pace(&gpu, dev, queue, format, w, h, 10)).collect();
            ms.sort_by(f32::total_cmp);
            eprintln!("{:6.1} ms for a frame of the {name}, {:.1} at best", ms[4], ms[0]);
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
        for (kind, lat) in [(Projection::Globe, 25.0), (Projection::Equirect, 8.0), (Projection::Mollweide, 8.0), (Projection::Region, 25.0), (Projection::Region, -89.0)] {
            let view = View { kind, lon: 70.0, lat, zoom: 1.1 };
            for (get, want) in gets {
                let layer = Layer { name: "", group: "", unit: "", about: "", lo: -1.0, hi: 1.0, log: false, ramp: &[[0; 3], [255; 3]], kind: Kind::Scalar, get };
                let show = Overlays { boundaries: false, rivers: false, graticule: false, coast: false, detail: false, relief: 0.0, floor: 0.0, clouds: 0.0 };
                let d = Draw { scene: Arc::new(painter.scene(&frame, &layer)), view, rect: r, show, pick: None, finished: None, close: None, panel: r.size() };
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

    /// The slider for the sea floor goes from a photograph to a chart. Land stays as in the photograph, and coasts do until the last tenth of the way. Lakes turn blue along with the sea.
    #[test]
    fn a_slider_leads_from_a_photograph_to_a_chart_of_the_sea_floor() {
        if card().is_none() {
            return;
        }
        let sim = crate::planet::Sim::new(crate::params::Params { level: 4, ..Default::default() });
        let mut a = Atlas::new(&Frame::of(&sim), crate::atlas::QUICK, 1);
        // Five strips: a coast 5 m deep, a ridge, a plain, land, and a lake that lies below the level of the sea.
        let strip = |q: V3| ((q.lat_lon().1 + 180.0) / 72.0) as usize % 5;
        let gray = 30u8;
        for i in 0..a.cube.len() {
            let k = strip(a.cube.dir(i));
            (a.height[i], a.color[i]) = ([-0.005, -2.6, -5.5, 0.3, -0.2][k], [gray, gray, gray, [255, 255, 255, 0, 250][k]]);
        }
        let p = Arc::new(Pictures::new(&a));
        let (w, h) = (512u32, 256u32);
        let (r, view) = (Rect::from_min_size(Pos2::ZERO, egui::vec2(w as f32, h as f32)), View { kind: Projection::Equirect, lon: 0.0, lat: 0.0, zoom: 1.0 });
        // The blue in the middle of each strip.
        let blue = |floor: f32| -> [f32; 5] {
            let show = Overlays { boundaries: false, rivers: false, graticule: false, coast: false, detail: false, relief: 1.0, floor, clouds: 0.0 };
            let px = super::offscreen::view(p.clone(), Kind::Satellite, view, show, w, h).unwrap();
            let mut sum = [(0.0, 0.0); 5];
            for (x, y) in (h / 2 - 8..h / 2 + 8).flat_map(|y| (0..w).map(move |x| (x, y))) {
                let Some(q) = view.unproject(r, Pos2::new(x as f32 + 0.5, y as f32 + 0.5)) else { continue };
                let off = (q.lat_lon().1 + 180.0) % 72.0;
                if (24.0..48.0).contains(&off) {
                    let s = &mut sum[strip(q)];
                    (s.0, s.1) = (s.0 + px[((y * w + x) * 4 + 2) as usize] as f32, s.1 + 1.0);
                }
            }
            sum.map(|s| s.0 / s.1)
        };
        let [photo, half, most, chart] = [0.0, 0.5, 0.9, 1.0].map(blue);
        eprintln!("coast, ridge, plain, land and lake: {photo:.0?} in the photograph, {half:.0?} halfway, {most:.0?} at 90%, {chart:.0?} in the chart");
        assert!(photo[..3].iter().all(|x| (x - photo[0]).abs() < 2.0), "a photograph shows no floor");
        assert!([half, most, chart].iter().all(|x| (x[3] - photo[3]).abs() < 1.5), "land must not change");
        assert!((half[0] - photo[0]).abs() < 1.5 && (most[0] - photo[0]).abs() < 1.5 && chart[0] > photo[0] + 20.0, "coasts keep their colours to 90%");
        assert!(half[1] > half[2] + 15.0 && chart[1] > chart[2] + 30.0, "ridges must stand out");
        assert!(half[4] > photo[4] + 20.0 && chart[4] > half[4] + 20.0 && (chart[4] - chart[1]).abs() < 40.0, "lakes must turn blue with the sea");
        assert!((half[2] - 0.5 * (photo[2] + chart[2])).abs() < 8.0, "halfway is not in the middle");
    }

    /// Half on the slider means clouds over half as much of the sky, each as thick as ever, and not a veil over all of them.
    #[test]
    fn a_clearer_day_has_fewer_clouds_but_no_thinner_ones() {
        if card().is_none() {
            return;
        }
        let mut sim = crate::planet::Sim::new(crate::params::Params { level: 5, seed: 3, t_start: -100.0, ..Default::default() });
        (0..3).for_each(|_| sim.step());
        let mut a = Atlas::new(&Frame::of(&sim), crate::atlas::QUICK, 1);
        // Above black ground that does not shine, all light comes from clouds.
        a.color.fill([0; 4]);
        let p = Arc::new(Pictures::new(&a));
        let (w, h) = (1024u32, 512u32);
        let (r, view) = (Rect::from_min_size(Pos2::ZERO, egui::vec2(w as f32, h as f32)), View { kind: Projection::Equirect, lon: 0.0, lat: 0.0, zoom: 1.0 });
        // Share of the sky under clouds, for all and for each of six belts, and how much light those clouds throw back: all of them, and away from their rims.
        // Small clouds have more rim for their size, and rims are thin.
        let look = |clouds: f32| {
            let show = Overlays { boundaries: false, rivers: false, graticule: false, coast: false, detail: false, relief: 1.0, floor: 0.0, clouds };
            let px = super::offscreen::view(p.clone(), Kind::Satellite, view, show, w, h).unwrap();
            let light: Vec<f32> = px.chunks(4).map(|c| (c[0] as f32 / 255.0).powf(2.2)).collect();
            let (mut area, mut under, mut whole, mut inner) = ([0.0f32; 7], [0.0f32; 7], 0.0, (0.0, 1e-9));
            for (x, y) in (1..h - 1).flat_map(|y| (1..w - 1).map(move |x| (x, y))) {
                let Some(q) = view.unproject(r, Pos2::new(x as f32 + 0.5, y as f32 + 0.5)) else { continue };
                let at = |dx: u32, dy: u32| light[((y + dy - 1) * w + x + dx - 1) as usize];
                let (b, a) = (at(1, 1), (1.0 - q.y * q.y).max(0.0).sqrt());
                let cloudy = b > 0.15;
                for k in [6, ((q.y * 0.5 + 0.5) * 5.999) as usize] {
                    area[k] += a;
                    under[k] += if cloudy { a } else { 0.0 };
                }
                if cloudy {
                    whole += a * b;
                    if (0..9).all(|k| at(k % 3, k / 3) > 0.15) {
                        inner = (inner.0 + a * b, inner.1 + a);
                    }
                }
            }
            (std::array::from_fn::<f32, 7, _>(|k| under[k] / area[k]), whole / under[6].max(1e-9), inner.0 / inner.1)
        };
        let (all, bright, inside) = look(1.0);
        eprintln!("clouds over {:.2} of the sky, throwing back {bright:.2} of the light, {inside:.2} away from their rims", all[6]);
        assert!(all[6] > 0.3 && look(0.0).0[6] == 0.0);
        let mut wrong = 0;
        for share in [0.75, 0.5, 0.25, 0.1] {
            let (some, now, within) = look(share);
            let of: Vec<f32> = (0..7).map(|k| some[k] / all[k]).collect();
            eprintln!("at {share}: {:.2} of them left, by belt {:.2?}, throwing back {:.2} as much, {:.2} away from their rims", of[6], &of[..6], now / bright, within / inside);
            wrong += ((of[6] - share).abs() > 0.05 || (within / inside - 1.0).abs() > 0.10) as u32;
        }
        assert_eq!(wrong, 0, "too many or too few clouds, or too thick or thin ones");
    }

    /// The satellite view and the fantasy map read cubes, whose faces are easily turned the wrong way. Give one half of the planet
    /// land and the other sea, for each axis, and look at every pixel.
    #[test]
    fn both_views_draw_each_place_where_it_lies() {
        if card().is_none() {
            return;
        }
        let n = 64;
        let cube = crate::atlas::Cube::new(n);
        let show = Overlays { boundaries: false, rivers: false, graticule: false, coast: false, detail: false, relief: 1.0, floor: 0.0, clouds: 0.0 };
        for along in [|q: V3| q.x, |q: V3| q.y, |q: V3| q.z] {
            let side: Vec<f32> = (0..cube.len()).map(|i| along(cube.dir(i))).collect();
            let small = crate::atlas::Cube::new(n / 4);
            let a = Atlas {
                height: side.clone(), coast: side.iter().map(|x| x * 6371.0).collect(),
                color: side.iter().map(|&x| if x > 0.0 { [180, 90, 20, 0] } else { [10, 40, 120, 255] }).collect(),
                wash: (0..small.len()).map(|i| if along(small.dir(i)) > 0.0 { [250, 120, 40, 0] } else { [168, 196, 194, 0] }).collect(),
                cover: vec![[0; 4]; small.len()], isles: vec![255; small.len()], ..Atlas::empty(0.0, cube)
            };
            let p = Arc::new(Pictures::new(&a));
            for kind in [Kind::Satellite, Kind::Fantasy] {
                for proj in [Projection::Globe, Projection::Equirect, Projection::Mollweide, Projection::Region] {
                    let (w, h) = (640u32, 400u32);
                    let view = View { kind: proj, lon: 40.0, lat: match proj { Projection::Globe => 25.0, Projection::Region => 80.0, _ => 0.0 }, zoom: 1.0 };
                    let px = offscreen::view(p.clone(), kind, view, show, w, h).unwrap();
                    let r = Rect::from_min_size(Pos2::ZERO, egui::vec2(w as f32, h as f32));
                    let (mut seen, mut wrong) = (0, 0);
                    for k in 0..w * h {
                        let (x, y) = ((k % w) as f32 + 0.5, (k / w) as f32 + 0.5);
                        let Some(q) = view.unproject(r, Pos2::new(x, y)) else { continue };
                        // Leave out the shore, the frame of the map and the dark side of the globe.
                        let lit = proj != Projection::Globe || q.dot(view.axes().2) > 0.75;
                        // The paint of a flat fantasy map runs out before the poles.
                        let bare = kind == Kind::Fantasy && matches!(proj, Projection::Equirect | Projection::Mollweide) && q.y.abs() > 0.97;
                        if along(q).abs() < 0.12 || !lit || bare || !(24.0..616.0).contains(&x) || !(52.0..348.0).contains(&y) {
                            continue;
                        }
                        seen += 1;
                        let c = &px[k as usize * 4..];
                        // Land is orange in both. The sea is blue from orbit and greyish on paper.
                        let land = c[0] as i32 - c[2] as i32 > if kind == Kind::Satellite { 0 } else { 110 };
                        wrong += (land != (along(q) > 0.0)) as u32;
                    }
                    assert!(seen > 20_000 && wrong < seen / 100, "{kind:?} {proj:?}: {wrong} of {seen} pixels are wrong");
                }
            }
        }
    }

    /// The closer look is a square laid over the planet. Give one quarter of it land, so that it cannot be mirrored or turned unnoticed.
    #[test]
    fn the_closer_look_lies_where_it_belongs() {
        if card().is_none() {
            return;
        }
        let picture = |cube: crate::atlas::Cube, land: &dyn Fn(V3) -> bool| {
            let on: Vec<bool> = (0..cube.len()).map(|i| land(cube.dir(i))).collect();
            Atlas {
                height: on.iter().map(|&l| if l { 0.3 } else { -3.0 }).collect(), coast: on.iter().map(|&l| if l { 500.0 } else { -500.0 }).collect(),
                color: on.iter().map(|&l| if l { [180, 90, 20, 0] } else { [10, 40, 120, 255] }).collect(), wash: vec![[0; 4]; 6 * 16 * 16], cover: vec![[0; 4]; 6 * 16 * 16], isles: vec![255; 6 * 16 * 16], ..Atlas::empty(0.0, cube)
            }
        };
        let wide = Arc::new(Pictures::new(&picture(crate::atlas::Cube::new(64), &|_| false)));
        let show = Overlays { boundaries: false, rivers: false, graticule: false, coast: false, detail: false, relief: 1.0, floor: 0.0, clouds: 0.0 };
        for (lat, lon, turned) in [(0.0, 10.0, 0.0f32), (52.0, -120.0, 0.6), (-86.0, 75.0, 2.5)] {
            let mid = V3::from_lat_lon(lat, lon);
            let (e, n) = mid.east_north();
            let (east, north) = (e * turned.cos() + n * turned.sin(), n * turned.cos() - e * turned.sin());
            let w = Window { mid, east, north, half: 0.15 };
            let quarter = |q: V3| q.dot(east) > 0.0 && q.dot(north) > 0.0;
            let close = Arc::new(Close::new(&picture(crate::atlas::Cube { n: 128, window: Some(w) }, &quarter)).unwrap());
            for kind in [Projection::Region, Projection::Globe, Projection::Equirect] {
                let (wide_px, high) = (640u32, 400u32);
                let view = View { kind, lon, lat, zoom: 4.0 };
                let px = offscreen::closer(wide.clone(), Some(close.clone()), Kind::Satellite, view, show, wide_px, high).unwrap();
                let r = Rect::from_min_size(Pos2::ZERO, egui::vec2(wide_px as f32, high as f32));
                let (mut land, mut sea, mut wrong) = (0, 0, 0);
                for k in 0..wide_px * high {
                    let Some(q) = view.unproject(r, Pos2::new((k % wide_px) as f32 + 0.5, (k / wide_px) as f32 + 0.5)) else { continue };
                    // Leave out the shore and the rim, where the closer look fades out.
                    if q.dot(east).abs().min(q.dot(north).abs()) < 0.01 || w.has(q, 0.0) && !w.has(q, 0.1) {
                        continue;
                    }
                    let is = w.has(q, 0.1) && quarter(q);
                    let c = &px[k as usize * 4..];
                    (land, sea) = (land + is as u32, sea + !is as u32);
                    wrong += ((c[0] > c[2]) != is) as u32;
                }
                assert!(land > 500 && sea > 5000 && wrong < land / 50, "{kind:?} at {lat}: {wrong} pixels are wrong, {land} should be land");
            }
        }
    }

    fn layer_picture(frame: &Frame, layer: usize, view: View, show: Overlays, w: u32, h: u32) -> Option<Vec<u8>> {
        let scene = Arc::new(Painter::default().scene(frame, &crate::layers::LAYERS[layer]));
        let (dev, queue) = card()?;
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let mut gpu = Gpu::new(dev, format);
        let r = Rect::from_min_size(Pos2::ZERO, egui::vec2(w as f32, h as f32));
        Draw { scene, view, rect: r, show, pick: None, finished: None, close: None, panel: r.size() }.upload(&mut gpu, dev, queue, 1.0);
        Some(render(&gpu, dev, queue, format, w, h))
    }

    /// Lines were once wider wherever the projection stretches the ground, such as shores towards the poles of the rectangular map.
    #[test]
    fn lines_are_as_wide_in_every_projection() {
        if card().is_none() {
            return;
        }
        let (w, h) = (1280u32, 720u32);
        let r = Rect::from_min_size(Pos2::ZERO, egui::vec2(w as f32, h as f32));
        // Mean width of a line in pixels, from how much of each pixel near it is covered.
        let width = |view: &View, line: &[V3], ink: &dyn Fn(usize) -> f32| {
            let at: Vec<Pos2> = line.iter().map(|&q| view.project(r, q).unwrap()).collect();
            // The painted frame at the edges of a sheet does not count.
            let inner = r.shrink(60.0);
            let long: f32 = at.windows(2).filter(|p| inner.contains(p[0])).map(|p| p[0].distance(p[1])).sum();
            let mut near = std::collections::HashSet::new();
            for p in at.into_iter().filter(|&p| inner.contains(p)) {
                for (dx, dy) in (-4..5).flat_map(|x| (-4..5).map(move |y| (x, y))) {
                    let (x, y) = (p.x as i32 + dx, p.y as i32 + dy);
                    if p.distance(Pos2::new(x as f32 + 0.5, y as f32 + 0.5)) < 3.5 && (0..w as i32).contains(&x) && (0..h as i32).contains(&y) {
                        near.insert(y as usize * w as usize + x as usize);
                    }
                }
            }
            near.iter().map(|&k| ink(k)).sum::<f32>() / long
        };
        let views = [(Projection::Globe, 25.0, 1.0), (Projection::Equirect, 0.0, 1.0), (Projection::Mollweide, 0.0, 1.0), (Projection::Region, 45.0, 0.8)].map(|(kind, lat, zoom)| View { kind, lon: 0.0, lat, zoom });
        let bright = |px: &[u8], k: usize| (0.30 * px[k * 4] as f32 + 0.59 * px[k * 4 + 1] as f32 + 0.11 * px[k * 4 + 2] as f32) / 255.0;
        let even = |what: &str, all: &[(String, f32)]| {
            let mean = all.iter().map(|x| x.1).sum::<f32>() / all.len() as f32;
            assert!(mean > 0.5 && all.iter().all(|x| (x.1 / mean - 1.0).abs() < 0.2), "{what} differ in width: {all:.2?}");
        };

        // Shores of round islands on the fantasy map.
        let isles = [(0.0, 0.0), (58.0, 0.0), (-20.0, 35.0), (52.0, 100.0), (-55.0, -110.0)].map(|(a, b)| V3::from_lat_lon(a, b));
        let radius = 0.2f32;
        let cube = crate::atlas::Cube::new(512);
        let coast: Vec<f32> = (0..cube.len()).map(|i| isles.iter().map(|m| radius - m.dot(cube.dir(i)).clamp(-1.0, 1.0).acos()).fold(-0.11, f32::max) * 6371.0).collect();
        let a = Atlas {
            height: coast.iter().map(|d| d * 1e-3).collect(), color: vec![[90; 4]; cube.len()],
            wash: vec![[250, 245, 235, 0]; crate::atlas::Cube::new(128).len()], cover: vec![[0; 4]; crate::atlas::Cube::new(128).len()], isles: vec![255; 6 * 128 * 128], coast, ..Atlas::empty(0.0, cube)
        };
        let p = Arc::new(Pictures::new(&a));
        let show = Overlays { boundaries: false, rivers: false, graticule: false, coast: false, detail: false, relief: 1.0, floor: 0.0, clouds: 0.0 };
        let mut all = vec![];
        for view in views {
            let px = offscreen::view(p.clone(), Kind::Fantasy, view, show, w, h).unwrap();
            for (i, m) in isles.iter().enumerate().filter(|m| !matches!(view.kind, Projection::Globe | Projection::Region) || m.1.dot(view.axes().2) > 0.6) {
                let (e, n) = m.east_north();
                let shore: Vec<V3> = (0..=900).map(|k| (k as f32 * 0.4).to_radians()).map(|t| *m * radius.cos() + (e * t.cos() + n * t.sin()) * radius.sin()).collect();
                all.push((format!("{:?} {i}", view.kind), width(&view, &shore, &|k| ((0.62 - bright(&px, k)) / 0.45).clamp(0.0, 1.0))));
            }
        }
        even("shores", &all);

        // Lines of latitude and longitude on a layer.
        let frame = simple_planet(|_| -3.0);
        let mut all = vec![];
        for view in views {
            let [with, without] = [true, false].map(|graticule| layer_picture(&frame, 0, view, Overlays { graticule, ..show }, w, h).unwrap());
            let ink = |k: usize| (bright(&with, k) - bright(&without, k)).abs() / (0.28 * (0.875 - bright(&without, k)));
            let line = |f: &dyn Fn(f32) -> (f32, f32)| (0..=600).map(|k| f(k as f32 / 600.0)).map(|(a, b)| V3::from_lat_lon(a, b)).collect::<Vec<_>>();
            for (name, l) in [
                ("30 E near the equator", line(&|x| (3.0 + 24.0 * x, 30.0))),
                ("30 E farther north", line(&|x| (33.0 + 24.0 * x, 30.0))),
                ("30 N", line(&|x| (30.0, 3.0 + 24.0 * x))),
                ("60 N", line(&|x| (60.0, 3.0 + 24.0 * x))),
            ] {
                all.push((format!("{:?} {name}", view.kind), width(&view, &l, &ink)));
            }
        }
        even("lines of latitude and longitude", &all);
    }

    /// A speck of land in the ocean once had as many lines around it as a continent, thirty times as wide as itself.
    #[test]
    fn small_islands_have_fewer_lines_around_them() {
        if card().is_none() {
            return;
        }
        let (w, h) = (1280u32, 1200u32);
        let r = Rect::from_min_size(Pos2::ZERO, egui::vec2(w as f32, h as f32));
        let view = View { kind: Projection::Region, lon: 0.0, lat: 0.0, zoom: 1.0 };
        let k = view.scale(r);
        // Radius in points, and where.
        let isles = [(1.5f32, -20.0, -20.0), (6.0, -20.0, 20.0), (14.0, 20.0, -20.0), (60.0, 20.0, 20.0)].map(|(p, a, b)| (p, V3::from_lat_lon(a, b)));
        let cube = crate::atlas::Cube::new(768);
        let off = |q: V3, i: usize| q.dot(isles[i].1).clamp(-1.0, 1.0).acos() - isles[i].0 / k;
        let near = |q: V3| (0..4).map(|i| off(q, i)).fold(9.0, f32::min);
        let coast: Vec<f32> = (0..cube.len()).map(|i| -near(cube.dir(i)).min(0.108) * 6371.0).collect();
        let water: Vec<crate::atlas::Water> = coast.iter().map(|&d| if d > 0.0 { crate::atlas::Water::Land } else { crate::atlas::Water::Sea }).collect();
        let sizes = crate::atlas::lands(cube, &water);
        let picture = |isles: Vec<u8>| {
            let a = Atlas {
                height: coast.iter().map(|d| d * 1e-3).collect(), color: vec![[255; 4]; cube.len()],
                wash: vec![[250, 245, 235, 0]; crate::atlas::Cube::new(192).len()], cover: vec![[0; 4]; crate::atlas::Cube::new(192).len()], isles, coast: coast.clone(), ..Atlas::empty(0.0, cube)
            };
            let show = Overlays { boundaries: false, rivers: false, graticule: false, coast: false, detail: false, relief: 1.0, floor: 0.0, clouds: 0.0 };
            offscreen::view(Arc::new(Pictures::new(&a)), Kind::Fantasy, view, show, w, h).unwrap()
        };
        let (some, none) = (picture(sizes.clone()), picture(vec![0; sizes.len()]));
        // How far out there is ink, in points.
        let mut far = [0f32; 4];
        for j in 0..w * h {
            let Some(q) = view.unproject(r, Pos2::new((j % w) as f32 + 0.5, (j / w) as f32 + 0.5)) else { continue };
            let i = (0..4).min_by(|&a, &b| off(q, a).total_cmp(&off(q, b))).unwrap();
            if none[j as usize * 4] as i32 - some[j as usize * 4] as i32 > 14 {
                far[i] = far[i].max(off(q, i) * k);
            }
        }
        assert!(far[0] < 6.0 && far[1] > 3.0 && far[1] < 14.0 && far[2] > far[1] && far[2] < 24.0 && far[3] > 28.0, "lines reach {far:.0?} points out from islands of 1.5, 6, 14 and 60");
    }

    /// How far off the shore is, is known up to 700 km. Farther out all water once was "at" that distance, and a line along the shore covered the ocean
    /// with brown patches wherever the map was small enough for it to lie there.
    #[test]
    fn no_shore_line_lies_on_the_open_sea() {
        if card().is_none() {
            return;
        }
        let cube = crate::atlas::Cube::new(384);
        let off = |q: V3| (V3::from_lat_lon(0.0, 0.0).dot(q).clamp(-1.0, 1.0).acos() - 0.5) * 6371.0;
        let coast: Vec<f32> = (0..cube.len()).map(|i| (-off(cube.dir(i))).clamp(-crate::atlas::FAR, crate::atlas::FAR)).collect();
        let water: Vec<crate::atlas::Water> = coast.iter().map(|&d| if d > 0.0 { crate::atlas::Water::Land } else { crate::atlas::Water::Sea }).collect();
        let sizes = crate::atlas::lands(cube, &water);
        // At these widths 700 km are as far on the map as the second to fifth line are from the shore.
        for w in [576u32, 960, 1408, 1920] {
            let h = w / 2;
            let r = Rect::from_min_size(Pos2::ZERO, egui::vec2(w as f32, h as f32));
            let view = View { kind: Projection::Equirect, lon: 0.0, lat: 0.0, zoom: 1.0 };
            let picture = |isles: Vec<u8>| {
                let small = crate::atlas::Cube::new(96).len();
                let a = Atlas {
                    height: coast.iter().map(|d| d * 1e-3).collect(), color: vec![[255; 4]; cube.len()],
                    wash: vec![[250, 245, 235, 0]; small], cover: vec![[0; 4]; small], isles, coast: coast.clone(), ..Atlas::empty(0.0, cube)
                };
                let show = Overlays { boundaries: false, rivers: false, graticule: false, coast: false, detail: false, relief: 1.0, floor: 0.0, clouds: 0.0 };
                offscreen::view(Arc::new(Pictures::new(&a)), Kind::Fantasy, view, show, w, h).unwrap()
            };
            let (some, none) = (picture(sizes.clone()), picture(vec![0; sizes.len()]));
            // The hand that draws them shakes by a point or two.
            let known = 700.0 + 3.0 * 6371.0 / view.scale(r);
            let (mut near, mut open) = (0, 0);
            for j in 0..w * h {
                let Some(q) = view.unproject(r, Pos2::new((j % w) as f32 + 0.5, (j / w) as f32 + 0.5)) else { continue };
                if none[j as usize * 4] as i32 - some[j as usize * 4] as i32 > 6 {
                    if off(q) > known { open += 1 } else { near += 1 }
                }
            }
            assert!(near > 100, "a map {w} wide has no lines along its shore, so this shows nothing");
            assert_eq!(open, 0, "on a map {w} wide {open} pixels of the open sea lie under a shore line");
        }
    }

    /// The sea of the fantasy globe was once painted in rings around its middle: brush strokes took their size from the ground under one pixel, which
    /// grows towards the rim.
    #[test]
    fn brush_strokes_do_not_follow_the_rim_of_the_globe() {
        if card().is_none() {
            return;
        }
        let (n, cube, small) = (640u32, crate::atlas::Cube::new(384), crate::atlas::Cube::new(96).len());
        let r = Rect::from_min_size(Pos2::ZERO, egui::vec2(n as f32, n as f32));
        let a = Atlas {
            height: vec![-4.0; cube.len()], color: vec![[255; 4]; cube.len()],
            wash: vec![[90, 140, 165, 0]; small], cover: vec![[0; 4]; small], isles: vec![0; crate::atlas::lands(cube, &vec![crate::atlas::Water::Sea; cube.len()]).len()],
            coast: vec![-crate::atlas::FAR; cube.len()], ..Atlas::empty(0.0, cube)
        };
        let pictures = Arc::new(Pictures::new(&a));
        let show = Overlays { boundaries: false, rivers: false, graticule: false, coast: false, detail: false, relief: 1.0, floor: 0.0, clouds: 0.0 };
        // How much rings differ from the next one, and how much spokes do. The paper changes, too, but more slowly.
        const PARTS: usize = 24;
        let (mut rings, mut spokes) = (0.0, 0.0);
        for lon in [0.0, 60.0, 120.0, 180.0, 240.0, 300.0] {
            let view = View { kind: Projection::Globe, lon, lat: 20.0, zoom: 1.0 };
            let p = offscreen::view(pictures.clone(), Kind::Fantasy, view, show, n, n).unwrap();
            let rim = view.scale(r);
            let mut sums = [[(0f32, 0f32); PARTS]; 2];
            for j in 0..n * n {
                let (x, y) = ((j % n) as f32 + 0.5 - n as f32 / 2.0, (j / n) as f32 + 0.5 - n as f32 / 2.0);
                let far = (x.hypot(y) / rim).powi(2);
                if (0.3..0.92).contains(&far) {
                    let around = (y.atan2(x) / std::f32::consts::TAU + 0.5).min(0.9999);
                    for (sum, k) in sums.iter_mut().zip([(far - 0.3) / 0.62, around]) {
                        let s = &mut sum[(k * PARTS as f32) as usize];
                        *s = (s.0 + p[j as usize * 4] as f32, s.1 + 1.0);
                    }
                }
            }
            let spread = |s: &[(f32, f32); PARTS]| {
                let m = s.map(|x| x.0 / x.1);
                m.windows(2).map(|w| (w[1] - w[0]).powi(2)).sum::<f32>()
            };
            (rings, spokes) = (rings + spread(&sums[0]), spokes + spread(&sums[1]));
        }
        // 0.17 now, 0.57 with the rings.
        let more = (rings / spokes).sqrt();
        println!("rings differ {more:.2} times as much as spokes");
        assert!(more < 0.35, "rings differ {more:.2} times as much as spokes");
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
        let Some(px) = photo(&frame, 0, false, false) else { return };
        let off: Vec<_> = px.iter().filter(|(q, _)| q.x.abs() > 0.05).collect();
        let wrong = off.iter().filter(|(q, c)| (c[2] > c[0]) != (q.x < 0.0)).count();
        assert!(off.len() > 50_000 && wrong == 0, "{wrong} of {} pixels show land as water or water as land", off.len());
    }

    /// Wherever the decorated height of a shallow sea came close to zero, a coastline was drawn.
    #[test]
    fn shallow_seas_have_no_coastlines_of_their_own() {
        let frame = simple_planet(|p| if p.x > 0.0 { 0.3 } else { -0.004 });
        let layer = crate::layers::LAYERS.iter().position(|l| l.name == "Precipitation").unwrap();
        let (Some(with), Some(without)) = (photo(&frame, layer, false, true), photo(&frame, layer, false, false)) else { return };
        let drawn = |on: &dyn Fn(f32) -> bool| with.iter().zip(&without).filter(|(a, b)| on(a.0.x) && a.1 != b.1).count();
        let (sea, shore) = (drawn(&|x| x < -0.06), drawn(&|x| x.abs() < 0.06));
        assert!(sea == 0 && shore > 200, "{sea} pixels of coastline far out at sea, {shore} on the coast");
    }

    /// Rivers were once drawn straight across lakes. They must end at the shore and go on from the outlet.
    #[test]
    fn river_lines_stop_at_lakes() {
        let mut frame = simple_planet(|p| if p.x > 0.9 { 0.1 } else { 0.3 });
        let g = frame.grid.clone();
        frame.f[F::Lake as usize] = g.pos.iter().map(|p| if p.x > 0.9 { 0.1 } else { 0.0 }).collect();
        frame.f[F::River as usize].fill(3.0);
        let (Some(with), Some(without)) = (photo(&frame, 0, true, false), photo(&frame, 0, false, false)) else { return };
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
    /// A map in the colours of a layer.
    fn photo(frame: &Frame, layer: usize, rivers: bool, coast: bool) -> Option<Vec<(V3, [u8; 3])>> {
        let (w, h) = (640u32, 400u32);
        let r = Rect::from_min_size(Pos2::ZERO, egui::vec2(w as f32, h as f32));
        let view = View { kind: Projection::Equirect, lon: 0.0, lat: 0.0, zoom: 1.0 };
        let show = Overlays { boundaries: false, rivers, graticule: false, coast, detail: true, relief: 1.0, floor: 0.0, clouds: 0.0 };
        let px = layer_picture(frame, layer, view, show, w, h)?;
        let at = |k: u32| view.unproject(r, Pos2::new((k % w) as f32 + 0.5, (k / w) as f32 + 0.5));
        Some((0..w * h).filter_map(|k| at(k).map(|q| (q, px[k as usize * 4..][..3].try_into().unwrap()))).collect())
    }
}
