// The two views of the finished planet, after sphere.wgsl. Both read pictures baked on the faces of a cube, see atlas.rs.
@group(0) @binding(1) var relief: texture_cube<f32>;  // height (km), distance to the nearest shore (km, positive on land)
@group(0) @binding(2) var color: texture_cube<f32>;   // seen from orbit; a = how much the surface shines
@group(0) @binding(3) var wash: texture_cube<f32>;    // the map's watercolours; a = share of the sky under clouds
@group(0) @binding(4) var smp: sampler;
@group(0) @binding(5) var cover: texture_cube<f32>;   // shares of the land under grass, thick forest, sand and ice

// A closer look at a part of the planet: the same as `relief` and `color`, on one flat square that touches the sphere at its middle.
@group(0) @binding(6) var close_relief: texture_2d<f32>;
@group(0) @binding(7) var close_color: texture_2d<f32>;
struct Window {
    mid: vec4f,     // w = half its width, as the tangent of the angle
    east: vec4f,    // w = how far it has faded in, 0 for no window
    north: vec4f,
};
@group(0) @binding(8) var<uniform> window: Window;
// Place on the square, 0 to 1 each way, and how much of the closer look shows there.
fn closer(q: vec3f) -> vec3f {
    let d = dot(q, window.mid.xyz) * window.mid.w;
    if window.east.w <= 0.0 || d <= 0.0 { return vec3f(0.0); }
    let at = vec2f(dot(q, window.east.xyz), -dot(q, window.north.xyz)) / d;
    return vec3f(at * 0.5 + 0.5, window.east.w * smoothstep(0.94, 0.84, max(abs(at.x), abs(at.y))));
}
fn detail_of(near: vec3f, thin: f32) -> f32 { return max(log2(thin * f32(textureDimensions(close_relief).x) / (2.0 * max(window.mid.w, 1e-6))), 0.0); }

fn height(q: vec3f, lod: f32, thin: f32) -> f32 {
    let h = textureSampleLevel(relief, smp, q, lod).x;
    let near = closer(q);
    if near.z <= 0.0 { return h; }
    return mix(h, textureSampleLevel(close_relief, smp, near.xy, detail_of(near, thin)).x, near.z);
}
fn to_light(c: vec3f) -> vec3f { return pow(c, vec3f(2.2)); }
fn to_screen(c: vec3f) -> vec3f { return pow(max(c, vec3f(0.0)), vec3f(1.0 / 2.2)); }
// Fractal noise from features `wide` radians across down to a pixel.
// Each layer is turned against the last, or the lattice of the noise would show as boxes.
const TURN = mat3x3f(0.00, 0.80, 0.60, -0.80, 0.36, -0.48, -0.60, -0.48, 0.64);
fn fractal(q: vec3f, wide: f32, px: f32, most: i32) -> vec4f {
    var sum = vec4f(0.0);
    var f = 1.0 / wide; var amp = 0.5;
    var m = TURN;
    for (var o = 0; o < most; o++) {
        // Fade out what is finer than a pixel, or it would shimmer.
        let seen = smoothstep(1.4, 0.5, f * px);
        if seen <= 0.0 { break; }
        let v = noised(m * q * f + vec3f(f32(o) * 7.3));
        sum += vec4f(v.xyz * m * f, v.w) * amp * seen;
        amp *= 0.5; f *= 2.03;
        m = TURN * m;
    }
    return sum;
}

fn clouds(q: vec3f, thin: f32, cover: f32) -> f32 {
    // Weather in bands drawn out along the parallels and bent by the eddies of the storm belts.
    let c = vec3f(q.x, q.y * 1.9, q.z);
    let bend = vec3f(fractal(c + 41.0, 0.45, thin, 3).w, fractal(c + 51.0, 0.45, thin, 3).w, fractal(c + 61.0, 0.45, thin, 3).w) * 0.22;
    let x = c + bend;
    let weather = fractal(x + 3.0, 0.34, thin, 8).w;
    let ragged = fractal(x + 7.0, 0.050, thin, 7).w;
    let puffs = fractal(q + 19.0, 0.012, thin, 5).w;
    let v = weather * 1.25 + ragged * 0.55 + (cover - 0.60) * 1.25;
    let thick = smoothstep(0.02, 0.75, v + puffs * 0.30);
    // Fields of small clouds around it, and thin veils.
    let field = smoothstep(0.10, 0.45, puffs + ragged * 0.5 + (v - 0.05) * 0.6) * smoothstep(-0.40, 0.10, v) * 0.5;
    let veil = smoothstep(-0.25, 0.50, v) * 0.18;
    return clamp(max(thick, field) + veil * (1.0 - thick), 0.0, 1.0);
}

fn satellite(p: Place) -> vec3f {
    let globe = u32(u.right.w) == 0u;
    let q = p.q;
    let wide = 2.0 / f32(textureDimensions(relief).x);
    let lod = max(log2(p.thin / wide), 0.0);
    var base = textureSampleLevel(color, smp, q, lod);
    var texel = wide;
    let near = closer(q);
    if near.z > 0.0 {
        base = mix(base, textureSampleLevel(close_color, smp, near.xy, detail_of(near, p.thin)), near.z);
        texel = mix(wide, 2.0 * window.mid.w / f32(textureDimensions(close_relief).x), near.z);
    }
    let h = height(q, lod, p.thin);
    let step = max(p.thin, texel) * 0.9;
    var gx = (height(normalize(q + p.lx * step), lod, p.thin) - height(normalize(q - p.lx * step), lod, p.thin)) / (2.0 * step * R);
    var gy = (height(normalize(q + p.ly * step), lod, p.thin) - height(normalize(q - p.ly * step), lod, p.thin)) / (2.0 * step * R);
    var col = to_light(base.rgb);
    let wet = smoothstep(0.75, 0.95, base.a);
    if h > 0.0 && u.map.w > 0.0 {
        // Finer ground than the picture holds, once one is close enough to see it.
        let n = fractal(q, texel * 3.0, p.thin, 6);
        let rough = (0.02 + 0.6 * length(vec2f(gx, gy)) * 6.0) * (1.0 - wet) * 1.4;
        gx += dot(n.xyz, p.lx) / R * rough;
        gy += dot(n.xyz, p.ly) / R * rough;
        col *= 1.0 + n.w * 0.35 * (1.0 - wet);
    }
    // Slopes are steeper than they are, as on any relief map, and those of the sea floor only shimmer through.
    let steep = select(3.0, 13.0 * sqrt(texel / wide), h > 0.0) * u.map.z * mix(1.0, 0.15, wet * f32(h > 0.0));
    let nrm = normalize(q - (p.lx * gx + p.ly * gy) * steep);
    let look = select(q, u.fwd.xyz, globe);
    let sun = normalize(select(q * 0.72 + p.ly * 0.45 - p.lx * 0.55, u.fwd.xyz * 0.80 + u.up.xyz * 0.38 - u.right.xyz * 0.48, globe));
    let day = select(1.0, smoothstep(-0.12, 0.45, dot(q, sun)), globe);
    let direct = max(dot(nrm, sun), 0.0) / select(dot(q, sun), 0.80, globe);
    let sky = vec3f(0.10, 0.13, 0.19);
    col = col * (vec3f(1.04, 1.0, 0.94) * direct * 0.92 + sky * day * 1.2);
    // The sun's reflection on water, broad because waves tilt it.
    if globe {
        let half = normalize(sun + look);
        let spark = pow(max(dot(q, half), 0.0), 260.0) * 0.10 + pow(max(dot(q, half), 0.0), 2500.0) * 0.22;
        col += vec3f(1.0, 0.93, 0.80) * spark * base.a * day;
    }
    if u.back.w > 0.5 {
        let cover = textureSampleLevel(wash, smp, q, max(lod, 3.0)).a;
        let c = clouds(q, p.thin, cover);
        let shadow = clouds(normalize(q + (sun - q * dot(sun, q)) * 0.006), p.thin, cover);
        col *= 1.0 - 0.45 * shadow * (1.0 - c);
        let lit = select(1.0, max(dot(q, sun), 0.0) / 0.80, globe);
        col = mix(col, vec3f(0.90, 0.92, 0.95) * (0.06 + 0.94 * lit) * day, c * 0.93);
    }
    if globe {
        // Air scatters blue light, most where one looks through the most of it.
        let depth = pow(1.0 - p.z, 3.0);
        col = mix(col, vec3f(0.20, 0.42, 0.85) * day, 0.05 + 0.60 * depth);
    } else {
        col = mix(col, vec3f(0.20, 0.42, 0.85), 0.03);
    }
    return to_screen(col * 1.08);
}

// Paper with fibres, blotches and darker edges. `x` in screen points.
fn paper(x: vec2f) -> vec3f {
    let a = fractal(vec3f(x * 0.0035, 1.0), 1.0, 0.0, 5).w;
    let fibre = noised(vec3f(x.x * 0.9, x.y * 0.13, 3.0)).w * 0.5 + noised(vec3f(x.x * 0.16, x.y * 1.1, 7.0)).w * 0.5;
    let grain = noised(vec3f(x * 1.3, 2.0)).w;
    var c = mix(vec3f(0.905, 0.830, 0.665), vec3f(0.820, 0.710, 0.510), clamp(0.42 + a * 0.9, 0.0, 1.0));
    c *= 1.0 + fibre * 0.022 + grain * 0.018;
    // Old stains with a darker rim.
    let s = fractal(vec3f(x * 0.0042, 21.0), 1.0, 0.0, 4).w;
    return c * (1.0 - 0.045 * smoothstep(0.26, 0.30, s) - 0.05 * smoothstep(0.022, 0.0, abs(s - 0.275)));
}

fn shore(q: vec3f, lod: f32) -> f32 { return textureSampleLevel(relief, smp, normalize(q), max(lod - 0.5, 0.0)).y; }
fn fantasy(p: Place, x: vec2f) -> vec3f {
    let sheet = paper(x);
    // The map ends at its frame, see MARGIN in pen.rs.
    let off = abs(x - u.rect.xy / u.back.z) - (vec2f(u.size.yz) * 0.5 / u.back.z - vec2f(20.0, 48.0));
    if !p.on || max(off.x, off.y) > 0.0 { return sheet; }
    let texel = 2.0 / f32(textureDimensions(relief).x);
    let lod = max(log2(p.thin / texel), 0.0);
    let size = u.back.z; // pixels per point
    // A point on the paper, in radians. Towards the rim of the globe the ground is seen at a slant, but paper, pen and paint are not.
    let dot_ = size / u.rect.z;
    // A hand never draws quite straight.
    let hand = noised(p.q * (0.055 / dot_)).xy * size * 1.1;
    let shake = p.px * hand.x + p.py * hand.y;
    let q = normalize(p.q + shake);
    let far = shore(q, lod);
    // How fast that distance changes from pixel to pixel, and over the ground. The two differ by how the projection stretches the ground there.
    let e = size * 1.5;
    let on_screen = vec2f(shore(q + p.px * e, lod) - shore(q - p.px * e, lod), shore(q + p.py * e, lod) - shore(q - p.py * e, lod)) / (2.0 * e);
    let a = vec2f(dot(p.px, p.lx), dot(p.px, p.ly)); let b = vec2f(dot(p.py, p.lx), dot(p.py, p.ly));
    let area = max(abs(a.x * b.y - a.y * b.x), 1e-14);
    let on_ground = length(vec2f(b.y * on_screen.x - a.y * on_screen.y, a.x * on_screen.y - b.x * on_screen.x)) / area / R;
    let pixel = mix(sqrt(area) * R, length(on_screen) / max(on_ground, 1e-3), smoothstep(0.02, 0.2, on_ground)); // km
    let d = far / pixel / size; // points from the shore
    let tint = textureSampleLevel(wash, smp, normalize(p.q + shake * 6.0), lod + 1.5).rgb;
    let pool = fractal(p.q + 4.0, 55.0 * dot_, p.thin, 4).w;
    let ink = vec3f(0.17, 0.105, 0.06);
    // Ice is painted in body white, so that it is whiter than the paper: one smooth surface with a little blue at its edge.
    let snow = vec3f(0.945, 0.960, 0.965) * (0.97 + 0.03 * sheet / vec3f(0.90, 0.82, 0.66));
    var col: vec3f;
    if d > 0.0 {
        let on = textureSampleLevel(cover, smp, normalize(p.q + shake * 4.0), max(lod - 1.0, 0.0));
        // Watercolour gathers at the edge of a stroke and in the hollows of the paper. Thick forest gets another coat.
        let strength = 0.62 + pool * 0.45 + 0.28 * exp(-d / 5.0) + 0.25 * on.g;
        col = sheet * mix(vec3f(1.0), tint * (1.0 - 0.16 * on.g), clamp(strength, 0.0, 1.0));
        // Grass is easy to cross, so it is only a colour with short strokes of a dry brush in it, and sand is dotted.
        let blades = noised(vec3f(p.q.x, p.q.y * 0.36, p.q.z) / (1.5 * dot_)).w + 0.35 * noised(p.q / (9.0 * dot_)).w;
        col *= mix(vec3f(1.0), vec3f(0.80, 0.84, 0.66), smoothstep(0.12, 0.50, blades) * 0.85 * on.r);
        let grain = noised(p.q / (1.25 * dot_) + 9.0).w;
        col *= mix(vec3f(1.0), vec3f(0.78, 0.66, 0.50), smoothstep(0.42, 0.60, grain) * on.b);
        let icy = on.a + 0.10 * noised(p.q / (7.0 * dot_) + 5.0).w;
        col = mix(col, sheet * vec3f(0.72, 0.84, 0.92), smoothstep(0.22, 0.45, icy));
        col = mix(col, snow, smoothstep(0.36, 0.62, icy) * (1.0 - 0.35 * smoothstep(9.0, 0.0, d)));
    } else {
        let near = exp(d / 26.0);
        // The open sea has the colours of its own biomes.
        let blue = mix(vec3f(0.66, 0.77, 0.76), tint, smoothstep(300.0, 600.0, -far));
        col = sheet * mix(vec3f(1.0), blue, clamp(0.40 + 0.50 * near + pool * 0.30, 0.0, 1.0));
        // Lines that follow the shore, ever fainter. How far off the shore is, is known up to FAR in atlas.rs. Without this limit a line once
        // covered all of the ocean beyond it.
        let known = smoothstep(690.0, 600.0, -far);
        for (var k = 1; k < 6; k++) {
            let at = f32(k) * 4.2 + f32(k * k) * 0.45;
            let broken = smoothstep(-0.75 + 0.22 * f32(k), -0.35 + 0.22 * f32(k), noised(p.q * (0.028 / dot_) + f32(k) * 5.0).w + 0.35);
            let line = clamp(0.95 - abs(-d - at) * size * 0.9, 0.0, 1.0);
            col = over(col, ink, line * broken * known * (0.50 - 0.075 * f32(k)));
        }
        // Water shines and ice does not.
        let floes = 1.0 - textureSampleLevel(color, smp, q, lod + 0.5).a;
        col = mix(col, snow, smoothstep(0.35, 0.65, floes) * 0.80);
    }
    // Where shores crowd together, closer than the pen is wide, the mean distance to them hardly changes from place to place. A thinner line
    // keeps fjords and skerries from running into one blot.
    let clear = smoothstep(0.15, 0.75, on_ground);
    let nib = (1.0 + 0.45 * noised(p.q * (0.045 / dot_) + 15.0).w) * mix(0.30, 1.0, clear);
    col = over(col, ink, clamp((nib - abs(d)) * size * 0.8 + 0.5, 0.0, 1.0) * mix(0.55, 0.92, clear));
    if u.show.z > 0.5 { col = over(col, ink, graticule(p) * 0.30); }
    // On a map of the whole planet the paint runs out before the poles, where the paper goes on.
    if u32(u.right.w) == 1u || u32(u.right.w) == 2u { col = mix(col, sheet, smoothstep(0.975, 0.9995, abs(p.q.y))); }
    return col;
}

@fragment fn fs(@builtin(position) frag: vec4f) -> @location(0) vec4f {
    let p = place(frag.xy);
    let px = 1.0 / u.rect.z;
    let globe = u32(u.right.w) == 0u;
    if u32(u.up.w) == 4u {
        let x = frag.xy / u.back.z;
        var col = fantasy(p, x);
        if globe {
            // A disc with an inked rim, and a little shade to round it.
            let ink = vec3f(0.17, 0.105, 0.06);
            if p.on { col *= 0.80 + 0.20 * smoothstep(0.0, 0.5, p.z); }
            let rim = abs(p.r - 1.0) * u.rect.z / u.back.z;
            col = over(col, ink, clamp(1.6 - rim, 0.0, 1.0));
            col = over(col, ink, clamp(1.0 - abs(rim - 6.0), 0.0, 1.0) * 0.7 * f32(!p.on));
        }
        // Edges of the sheet, browned by many hands.
        let m = abs((frag.xy - u.rect.xy) / max(vec2f(u.size.yz), vec2f(1.0)) * 2.0);
        let edge = max(m.x, m.y);
        col *= mix(vec3f(1.0), vec3f(0.74, 0.62, 0.45), smoothstep(0.80, 1.06, edge + noised(vec3f(x * 0.02, 33.0)).w * 0.05));
        return vec4f(over(col, vec3f(0.62, 0.10, 0.06), picked(frag.xy) * f32(p.on)), 1.0);
    }
    if !p.on {
        if !globe { discard; }
        // Air beyond the rim, bright on the side of the sun.
        let s = (frag.xy - u.rect.xy) / u.rect.z * vec2f(1.0, -1.0);
        let side = 0.5 + 0.5 * dot(normalize(s), normalize(vec2f(-0.48, 0.38)));
        let glow = (exp(-(p.r - 1.0) * 60.0) * 0.55 + exp(-(p.r - 1.0) * 14.0) * 0.10) * (0.25 + 0.75 * side) * smoothstep(1.0, 1.0 + 2.0 * px, p.r);
        return vec4f(vec3f(0.36, 0.60, 1.0) * glow, 0.0);
    }
    var col = satellite(p);
    if u.show.z > 0.5 { col = over(col, vec3f(0.85, 0.88, 0.92), graticule(p) * 0.28); }
    col = over(col, vec3f(1.0), picked(frag.xy));
    return vec4f(col * p.alpha, p.alpha);
}
