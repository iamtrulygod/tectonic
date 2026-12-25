// Shared by the shaders: every pixel is projected back onto the sphere.
struct U {
    right: vec4f,   // camera axes for the globe; right.w = projection (0 globe, 1 equirect, 2 Mollweide, 3 region)
    up: vec4f,      // up.w = layer kind (0 natural, 1 plates, 2 scalar, 3 satellite, 4 fantasy map)
    fwd: vec4f,     // fwd.w = log10 O2 relative to today
    rect: vec4f,    // centre in pixels, pixels per radian (or per globe radius), cell spacing in radians
    map: vec4f,     // centre lon, lat (radians), relief strength, cosmetic detail
    show: vec4f,    // boundaries, rivers, graticule, coastlines
    pick: vec4f,    // where the marked point is on screen, in pixels, w = visible
    size: vec4u,    // lookup table width, size of the panel in pixels
    back: vec4f,    // x = see `ease` in sky.rs, y = how much of a chart of the sea floor shows, z = pixels per point, w = how much of the usual share of the sky is under clouds, 0 to 1
};
@group(0) @binding(0) var<uniform> u: U;
const PI = 3.14159265;
const R = 6371.0;

@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    return vec4f(f32(i & 1u) * 4.0 - 1.0, f32(i >> 1u) * 4.0 - 1.0, 0.0, 1.0);
}

fn hash(p: vec3i) -> f32 {
    var n = (u32(p.x) * 0x8da6b343u) ^ (u32(p.y) * 0xd8163841u) ^ (u32(p.z) * 0xcb1ab31fu);
    n = (n ^ (n >> 15u)) * 0x2c1b3c6du;
    n = (n ^ (n >> 12u)) * 0x297a2d39u;
    n ^= n >> 15u;
    return f32(n) / 4294967295.0 * 2.0 - 1.0;
}
// Value noise with its gradient: (d/dx, d/dy, d/dz, value).
fn noised(x: vec3f) -> vec4f {
    let i = vec3i(floor(x));
    let f = fract(x);
    let w = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let dw = 30.0 * f * f * (f * (f - 2.0) + 1.0);
    let a = hash(i); let b = hash(i + vec3i(1, 0, 0));
    let c = hash(i + vec3i(0, 1, 0)); let d = hash(i + vec3i(1, 1, 0));
    let e = hash(i + vec3i(0, 0, 1)); let g = hash(i + vec3i(1, 0, 1));
    let h = hash(i + vec3i(0, 1, 1)); let k = hash(i + vec3i(1, 1, 1));
    let k1 = b - a; let k2 = c - a; let k3 = e - a;
    let k4 = a - b - c + d; let k5 = a - c - e + h; let k6 = a - b - e + g;
    let k7 = -a + b + c - d + e - g - h + k;
    let v = a + k1 * w.x + k2 * w.y + k3 * w.z + k4 * w.x * w.y + k5 * w.y * w.z + k6 * w.z * w.x + k7 * w.x * w.y * w.z;
    let dv = dw * vec3f(
        k1 + k4 * w.y + k6 * w.z + k7 * w.y * w.z,
        k2 + k5 * w.z + k4 * w.x + k7 * w.z * w.x,
        k3 + k6 * w.x + k5 * w.y + k7 * w.x * w.y);
    return vec4f(dv, v);
}

fn over(a: vec3f, b: vec3f, t: f32) -> vec3f { return mix(a, b, clamp(t, 0.0, 1.0)); }

// The point of the sphere behind a pixel.
struct Place {
    on: bool,       // the pixel shows the planet
    q: vec3f,
    lx: vec3f,      // east and north there, or right and up on the globe
    ly: vec3f,
    thin: f32,      // ground that a pixel covers, about, allowing for foreshortening
    alpha: f32,
    r: f32,         // distance from the middle of the globe, 1 at its rim
    z: f32,         // how squarely the globe faces the viewer there
    px: vec3f,      // way over the ground to the next pixel on the right
    py: vec3f,      // and to the next one up
};
// Projections stretch the ground, and each way by a different amount. A line has to be equally wide on screen all the same. If the distance
// to it grows along `n` on the ground, this much of it lies between one pixel and the next.
fn across(p: Place, n: vec3f) -> f32 { return max(length(vec2f(dot(n, p.px), dot(n, p.py))), 1e-7); }
fn place(frag: vec2f) -> Place {
    let s = (frag - u.rect.xy) / u.rect.z * vec2f(1.0, -1.0);
    let px = 1.0 / u.rect.z;
    var p = Place(true, vec3f(0.0), vec3f(0.0), vec3f(0.0), px, 1.0, 0.0, 1.0, vec3f(0.0), vec3f(0.0));
    if u32(u.right.w) == 0u {
        p.r = length(s);
        if p.r >= 1.0 { p.on = false; return p; }
        p.z = sqrt(1.0 - p.r * p.r);
        p.alpha = smoothstep(1.0, 1.0 - 1.5 * px, p.r);
        p.q = normalize(u.right.xyz * s.x + u.up.xyz * s.y + u.fwd.xyz * p.z);
        p.thin = px * mix(1.0, 1.0 / max(p.z, 0.12), 0.7);
        p.ly = normalize(u.up.xyz - p.q * dot(u.up.xyz, p.q));
        p.lx = cross(p.ly, p.q);
        let z = max(p.z, 0.05);
        p.px = (u.right.xyz - u.fwd.xyz * s.x / z) * px;
        p.py = (u.up.xyz - u.fwd.xyz * s.y / z) * px;
        return p;
    }
    if u32(u.right.w) == 3u {
        // Stereographic: seen from the far side of the globe through its middle. It keeps every shape as it is, at the poles as anywhere.
        let m = 1.0 / (1.0 + dot(s, s) / 4.0);
        let v = u.right.xyz * s.x + u.up.xyz * s.y;
        p.q = normalize(v * m + u.fwd.xyz * (2.0 * m - 1.0));
        p.thin = px * m;
        p.px = (u.right.xyz * m - (v * 0.5 + u.fwd.xyz) * m * m * s.x) * px;
        p.py = (u.up.xyz * m - (v * 0.5 + u.fwd.xyz) * m * m * s.y) * px;
        p.lx = normalize(p.px);
        p.ly = normalize(p.py);
        return p;
    }
    var lon: f32; var lat: f32;
    // Ground to the east for a step right and for a step up, and to the north for a step up.
    var ex: f32; var ey = 0.0; var ny = 1.0;
    if u32(u.right.w) == 1u {
        lon = s.x; lat = s.y + u.map.y;
        if abs(lon) > PI || abs(lat) > PI * 0.5 { p.on = false; }
        ex = cos(lat);
    } else {
        let y = (s.y + 1.41421356 * sin(u.map.y)) / 1.41421356;
        if abs(y) > 1.0 { p.on = false; return p; }
        let th = asin(y);
        lon = PI * s.x / (2.0 * 1.41421356 * max(cos(th), 1e-4));
        lat = asin(clamp((2.0 * th + sin(2.0 * th)) / PI, -1.0, 1.0));
        if abs(lon) > PI { p.on = false; }
        let c = max(cos(th), 1e-3); let cl = max(cos(lat), 1e-3);
        ex = cl * PI / (2.0 * 1.41421356 * c);
        ey = cl * lon * sin(th) / (1.41421356 * c * c);
        ny = 4.0 * c / (1.41421356 * PI * cl);
    }
    let lo = lon + u.map.x;
    p.q = vec3f(cos(lat) * sin(lo), sin(lat), cos(lat) * cos(lo));
    p.ly = normalize(vec3f(0.0, 1.0, 0.0) - p.q * p.q.y);
    p.lx = cross(p.ly, p.q);
    p.px = p.lx * ex * px;
    p.py = (p.lx * ey + p.ly * ny) * px;
    return p;
}
// Lines every 30 degrees.
fn graticule(p: Place) -> f32 {
    var d = 9.0;
    for (var k = 0; k < 6; k++) {
        let a = f32(k) * PI / 6.0;
        let n = vec3f(sin(a), 0.0, cos(a));
        d = min(d, abs(dot(p.q, n)) / across(p, n));
    }
    let n = vec3f(0.0, 1.0, 0.0);
    for (var k = -2; k <= 2; k++) { d = min(d, abs(p.q.y - sin(f32(k) * PI / 6.0)) / across(p, n)); }
    return clamp(1.0 - d, 0.0, 1.0) * smoothstep(0.03, 0.2, max(sqrt(1.0 - p.q.y * p.q.y), 0.02));
}
fn picked(frag: vec2f) -> f32 {
    if u.pick.w < 0.5 { return 0.0; }
    return clamp(1.6 - abs(distance(frag, u.pick.xy) - 7.0), 0.0, 1.0);
}
