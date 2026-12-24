// Draws the planet in one full-screen pass, after sphere.wgsl. Every pixel finds its grid cell and blends the three
// cells around it.
struct Cell {
    g: vec3f, z: f32,
    val: f32, ice: f32, veg: f32, temp: f32,
    precip: f32, river: f32, volc: f32, strain: f32,
    cont: f32, marks: u32, damage: f32, lake: f32,
    sway: vec3f, fill: f32,
};
struct Plate { r0: vec4f, r1: vec4f, r2: vec4f, color: vec4f };
@group(0) @binding(1) var<storage, read> pos: array<vec4f>;
@group(0) @binding(2) var<storage, read> ring: array<u32>;
@group(0) @binding(3) var<storage, read> guess: array<u32>;
@group(0) @binding(4) var<storage, read> cells: array<Cell>;
@group(0) @binding(5) var<storage, read> plates: array<Plate>;
@group(0) @binding(6) var<storage, read> lut: array<vec4f>;

const NONE = 0xffffffffu;

fn nearest(q: vec3f) -> u32 {
    let a = abs(q);
    var face = 0u;
    var uv = vec2f(0.0);
    if a.x >= a.y && a.x >= a.z { face = select(0u, 1u, q.x < 0.0); uv = q.yz / a.x; }
    else if a.y >= a.z { face = select(2u, 3u, q.y < 0.0); uv = q.xz / a.y; }
    else { face = select(4u, 5u, q.z < 0.0); uv = q.xy / a.z; }
    let n = u.size.x;
    let ij = min(vec2u((uv + 1.0) * 0.5 * f32(n)), vec2u(n - 1u));
    return walk(q, guess[(face * n + ij.y) * n + ij.x]);
}
fn walk(q: vec3f, start: u32) -> u32 {
    var c = start;
    var d = dot(q, pos[c].xyz);
    for (var it = 0; it < 24; it++) {
        var best = c;
        for (var k = 0u; k < 6u; k++) {
            let n = ring[c * 6u + k];
            if n == NONE { continue; }
            let e = dot(q, pos[n].xyz);
            if e > d { d = e; best = n; }
        }
        if best == c { break; }
        c = best;
    }
    return c;
}

// Where the grid has the ground that lies at `q`, by the displacements of the cells around it, see coasts.rs.
fn under(q: vec3f, t: Tri) -> vec3f {
    let a = pos[t.id.x].xyz; let b = pos[t.id.y].xyz; let c = pos[t.id.z].xyz;
    let w = vec3f(dot(q, cross(b, c)), dot(q, cross(c, a)), dot(q, cross(a, b)));
    return q + (cells[t.id.x].sway * w.x + cells[t.id.y].sway * w.y + cells[t.id.z].sway * w.z) / (w.x + w.y + w.z);
}
struct Tri { id: vec3u, w: vec3f };
fn bary(q: vec3f, c: u32) -> Tri {
    let pc = pos[c].xyz;
    var out = Tri(vec3u(c), vec3f(1.0, 0.0, 0.0));
    var best = -9.0;
    let m = select(6u, 5u, ring[c * 6u + 5u] == NONE);
    for (var k = 0u; k < m; k++) {
        let i1 = ring[c * 6u + k];
        let i2 = ring[c * 6u + (k + 1u) % m];
        let e1 = pos[i1].xyz - pc;
        let e2 = pos[i2].xyz - pc;
        let n = cross(e1, e2);
        let r = q * (dot(pc, n) / dot(q, n)) - pc;
        let w1 = dot(cross(r, e2), n) / dot(n, n);
        let w2 = dot(cross(e1, r), n) / dot(n, n);
        let s = min(w1, w2);
        if s > best {
            best = s;
            let w = max(vec3f(1.0 - w1 - w2, w1, w2), vec3f(0.0));
            out = Tri(vec3u(c, i1, i2), w / (w.x + w.y + w.z));
        }
    }
    return out;
}

fn plate_of(m: u32) -> u32 { return (m >> 8u) & 255u; }
fn to_local(p: u32, v: vec3f) -> vec3f { return plates[p].r0.xyz * v.x + plates[p].r1.xyz * v.y + plates[p].r2.xyz * v.z; }
fn to_world(p: u32, v: vec3f) -> vec3f { return vec3f(dot(plates[p].r0.xyz, v), dot(plates[p].r1.xyz, v), dot(plates[p].r2.xyz, v)); }

fn natural(h: f32, base: f32, t: Tri, n: f32) -> vec3f {
    let c0 = cells[t.id.x]; let c1 = cells[t.id.y]; let c2 = cells[t.id.z];
    let temp = dot(t.w, vec3f(c0.temp, c1.temp, c2.temp)) - 6.0 * (max(h, 0.0) - max(base, 0.0));
    let rain = dot(t.w, vec3f(c0.precip, c1.precip, c2.precip));
    let plants = vec3f(c0.veg, c1.veg, c2.veg);
    let veg = dot(t.w, floor(plants)) / 255.0;
    let wood = dot(t.w, fract(plants)) / 0.99;
    let ice = dot(t.w, vec3f(c0.ice, c1.ice, c2.ice));
    let volc = dot(t.w, vec3f(c0.volc, c1.volc, c2.volc));
    let dmg = dot(t.w, vec3f(c0.damage, c1.damage, c2.damage));
    var col: vec3f;
    if h < 0.0 {
        let d = -h;
        col = mix(vec3f(0.16, 0.44, 0.52), vec3f(0.06, 0.22, 0.38), smoothstep(0.0, 0.8, d));
        col = mix(col, vec3f(0.024, 0.085, 0.20), smoothstep(0.6, 6.0, d));
        col = over(col, vec3f(0.84, 0.90, 0.94), smoothstep(0.0, 0.003, ice) * smoothstep(-0.5, -4.0, temp + n * 2.0) * 0.95);
        return col;
    }
    // Rock turns from grey to rust once the air holds free oxygen.
    let rust = smoothstep(-4.0, -2.0, u.fwd.w);
    let rock = mix(vec3f(0.33, 0.32, 0.31), vec3f(0.47, 0.34, 0.25), rust * 0.85);
    let dust = mix(vec3f(0.50, 0.48, 0.44), vec3f(0.74, 0.60, 0.41), rust);
    col = mix(dust, rock, clamp(smoothstep(0.15, 0.9, rain) * 0.75 + smoothstep(0.8, 2.6, h) * 0.6 + n * 0.25, 0.0, 1.0));
    let green = mix(vec3f(0.45, 0.47, 0.23), vec3f(0.10, 0.24, 0.10), smoothstep(0.1, 0.8, wood + n * 0.1));
    col = over(col, green, smoothstep(0.03, 0.45, veg + n * 0.08));
    col = over(col, vec3f(0.15, 0.13, 0.13), smoothstep(0.15, 3.0, volc) * 0.75 + dmg * 0.5);
    col = over(col, vec3f(0.95, 0.35, 0.08), smoothstep(6.0, 22.0, volc) * smoothstep(0.1, 0.6, n + 0.25));
    // Cold ground is white for most of the year, however little falls, unless plants show through.
    let cold = smoothstep(-6.0, -11.0, temp + n * 3.0) * smoothstep(0.0, 0.03, rain) * (1.0 - 0.85 * smoothstep(0.1, 0.5, veg));
    let snow = max(cold, smoothstep(0.02, 0.3, ice + n * 0.12));
    return over(col, vec3f(0.92, 0.95, 0.98), snow);
}

@fragment fn fs(@builtin(position) frag: vec4f) -> @location(0) vec4f {
    let px = 1.0 / u.rect.z;
    let mode = u32(u.right.w);
    let kind = u32(u.up.w);
    let seen = place(frag.xy);
    if !seen.on {
        if mode != 0u { discard; }
        let glow = select(0.10, 0.35, kind == 0u) * exp(-(seen.r - 1.0) * 38.0) * smoothstep(1.0, 1.0 + 2.0 * px, seen.r);
        return vec4f(vec3f(0.42, 0.62, 0.95) * glow, 0.0);
    }
    let lx = seen.lx; let ly = seen.ly; let alpha = seen.alpha;
    let limb = 0.62 + 0.38 * smoothstep(0.0, 0.55, seen.z);

    // Displace the ground, and with it the way to the next pixel, which sets the width of lines.
    var at = seen;
    let here = bary(seen.q, nearest(seen.q));
    let to = under(seen.q, here);
    at.px = under(seen.q + seen.px, here) - to;
    at.py = under(seen.q + seen.py, here) - to;
    let q = normalize(to);
    let c0 = walk(q, here.id.x);
    let detail = u.map.w;
    let p0 = plate_of(cells[c0].marks);
    // Cosmetic: bend straight cell edges with noise that rides on the plate.
    var qw = q;
    if detail > 0.0 {
        let x = to_local(p0, q) * (0.62 / u.rect.w);
        let a = noised(x); let b = noised(x * 2.1 + 9.7);
        qw = normalize(q + to_world(p0, a.xyz * 0.55 + b.xyz * 0.28) * u.rect.w * 0.16 * detail);
    }
    let c = walk(qw, c0);
    let t = bary(qw, c);

    // Elevation from each cell's height and slope, blended smoothly.
    var w = t.w * t.w * (3.0 - 2.0 * t.w);
    w /= w.x + w.y + w.z;
    var h = 0.0;
    var g = vec3f(0.0);
    var cont = 0.0;
    var strain = 0.0;
    var land = 0.0;
    for (var k = 0; k < 3; k++) {
        let e = cells[t.id[k]];
        land += w[k] * f32(e.z > 0.0);
        // A slope may not carry sea above the waterline or land below it.
        let v = e.z + dot(e.g, qw - pos[t.id[k]].xyz) * R * 0.8;
        h += w[k] * select(min(v, 0.3 * e.z), max(v, 0.3 * e.z), e.z > 0.0);
        g += w[k] * e.g;
        cont += t.w[k] * e.cont;
        strain += t.w[k] * e.strain;
    }
    let smooth_h = h;
    var fine = 0.0;
    if detail > 0.0 && (kind == 0u || u.map.z > 0.0) {
        let p = plate_of(cells[c].marks);
        let x = to_local(p, q) * 24.0;
        var amp = 0.5; var f = 1.0;
        var sum = vec4f(0.0);
        for (var o = 0; o < 6; o++) {
            if 24.0 * f * px > 1.2 { break; }
            let v = noised(x * f + vec3f(f32(o) * 7.3));
            sum += vec4f(v.xyz * f * 24.0, v.w) * amp;
            amp *= 0.52; f *= 2.03;
        }
        let rough = select(0.22 - 0.06 * smoothstep(0.5, 3.0, -h), 0.22 + 0.45 * smoothstep(0.2, 3.5, h), h > 0.0) + 0.35 * strain * smoothstep(-1.0, 0.5, h);
        fine = sum.w;
        // Decoration may roughen a coastline, where land and sea cells meet, but not drown plains or raise
        // islands from shallow seas.
        let most = 0.0001 + 0.85 * abs(smooth_h) + 0.16 * land * (1.0 - land);
        let bump = tanh(rough * detail * sum.w / most);
        h += most * bump;
        g += to_world(p, sum.xyz) * rough * detail * (1.0 - bump * bump) / R;
    }

    // Shaded relief, lit from the upper left.
    let ex = select(18.0, 9.0, h > 0.0) * u.map.z;
    let nrm = normalize(q - (g - q * dot(g, q)) * ex * select(1.0, 1.6, kind != 0u));
    let light = normalize(q * 0.75 + ly * 0.45 - lx * 0.5);
    let shade = clamp(dot(nrm, light) / dot(q, light), 0.35, 1.7);

    var col: vec3f;
    var lake = false;
    if kind == 0u {
        // Lakes flood the terrain up to the level of the nearest lake cell.
        var level = -1e9; var lw = 0.0;
        for (var k = 0; k < 3; k++) {
            let e = cells[t.id[k]];
            if e.lake > 0.004 && t.w[k] > lw { lw = t.w[k]; level = e.z + e.lake; }
        }
        lake = h > 0.0 && smooth_h + 0.12 * (h - smooth_h) < level && lw > 0.33;
        col = natural(select(h, min(smooth_h - level, -0.01), lake), smooth_h, t, fine) * mix(1.0, shade, select(0.75, 1.0, h > 0.0 && !lake) * select(1.0, 0.3, lake));
    } else {
        if kind == 1u {
            var pa = plate_of(cells[c].marks);
            var bw = 0.0;
            for (var k = 0; k < 3; k++) {
                let pk = plate_of(cells[t.id[k]].marks);
                var s2 = 0.0;
                for (var j = 0; j < 3; j++) { if plate_of(cells[t.id[j]].marks) == pk { s2 += t.w[j]; } }
                if s2 > bw { bw = s2; pa = pk; }
            }
            col = plates[pa].color.rgb * select(0.78, 1.28, cont > 0.5);
        } else if kind == 5u {
            // The kind of country with the largest share of this triangle.
            var most = 0.0; var id = 0.0;
            for (var k = 0; k < 3; k++) {
                let e = cells[t.id[k]].val;
                var s = 0.0;
                for (var j = 0; j < 3; j++) { if cells[t.id[j]].val == e { s += t.w[j]; } }
                if s > most { most = s; id = e; }
            }
            col = lut[u32(id * 255.0 + 0.5)].rgb;
        } else {
            // Negative values mark cells where the quantity does not apply.
            var v = 0.0; var ws = 0.0;
            for (var k = 0; k < 3; k++) {
                let e = cells[t.id[k]].val;
                if e >= 0.0 { v += e * t.w[k]; ws += t.w[k]; }
            }
            if ws > 0.5 { col = lut[u32(clamp(v / ws, 0.0, 1.0) * 255.0)].rgb; }
            else { col = vec3f(0.17, 0.18, 0.20); }
        }
        col *= mix(1.0, shade, 0.55);
    }

    // Rivers follow the drainage network from cell to cell. They end where a lake begins and start again
    // at its outlet.
    if u.show.y > 0.5 && h > 0.0 && !lake {
        var ink = 0.0;
        for (var k = 0u; k < 7u; k++) {
            var i = c;
            if k > 0u { i = ring[c * 6u + k - 1u]; }
            if i == NONE { continue; }
            let e = cells[i];
            let to = (e.marks >> 4u) & 15u;
            if to > 5u || e.river < 1.7 || e.ice > 0.1 { continue; }
            let j = ring[i * 6u + to];
            if j == NONE || e.lake > 0.004 && cells[j].lake > 0.004 { continue; }
            let a = pos[i].xyz; let b = pos[j].xyz - a;
            let v = qw - a;
            var off = v - b * clamp(dot(v, b) / dot(b, b), 0.0, 1.0);
            off -= q * dot(off, q);
            let d = length(off);
            let dpx = d / across(at, off / max(d, 1e-9));
            let wide = clamp((e.river - 1.5) * 0.75, 0.25, 2.4);
            ink = max(ink, clamp(wide + 0.5 - dpx, 0.0, 1.0) * min(1.0, wide + 0.35));
        }
        col = over(col, select(vec3f(0.55, 0.78, 1.0), vec3f(0.10, 0.30, 0.52), kind == 0u), ink * 0.9);
    }
    // Coastline. It runs only where land and sea cells meet: over a shallow sea the decorated height comes close to zero in many places.
    if u.show.w > 0.5 && kind != 0u && land > 0.001 && land < 0.999 {
        let d = abs(h) / max(length(g), 2e-4) / R;
        col = over(col, vec3f(0.93, 0.95, 0.97), clamp(1.4 - d / across(at, normalize(g - q * dot(g, q) + ly * 1e-9)), 0.0, 1.0) * 0.75);
    }
    // Plate boundaries: where the two strongest plates in this triangle balance.
    if u.show.x > 0.5 {
        let pl = vec3u(plate_of(cells[t.id.x].marks), plate_of(cells[t.id.y].marks), plate_of(cells[t.id.z].marks));
        if pl.x != pl.y || pl.x != pl.z {
            var m = t.w;
            var slope = 1.732;
            // The way from one plate to the other.
            let a = pos[t.id.x].xyz; let b = pos[t.id.y].xyz; let c = pos[t.id.z].xyz;
            var way: vec3f;
            if pl.x == pl.y { m = vec3f(t.w.x + t.w.y, 0.0, t.w.z); slope = 2.0; way = (a + b) * 0.5 - c; }
            else if pl.x == pl.z { m = vec3f(t.w.x + t.w.z, t.w.y, 0.0); slope = 2.0; way = (a + c) * 0.5 - b; }
            else if pl.y == pl.z { m = vec3f(t.w.x, t.w.y + t.w.z, 0.0); slope = 2.0; way = a - (b + c) * 0.5; }
            else if m.x <= min(m.y, m.z) { way = b - c; }
            else if m.y <= m.z { way = a - c; }
            else { way = a - b; }
            let hi = max(m.x, max(m.y, m.z));
            let lo = min(m.x, min(m.y, m.z));
            let mid = m.x + m.y + m.z - hi - lo;
            let d = (hi - mid) * u.rect.w * 0.866 / slope;
            var ty = 0u; var tw = -1.0;
            for (var k = 0; k < 3; k++) {
                let b = cells[t.id[k]].marks & 15u;
                if b != 0u && t.w[k] > tw { ty = b; tw = t.w[k]; }
            }
            var bc = vec3f(0.62, 0.65, 0.70);
            var wide = 1.0;
            if ty == 1u { bc = vec3f(0.886, 0.302, 0.545); wide = 1.6; }
            else if ty == 2u { bc = vec3f(0.200, 0.549, 0.929); wide = 1.8; }
            else if ty == 4u { bc = vec3f(0.824, 0.557, 0.020); wide = 1.8; }
            let dpx = d / across(at, normalize(way - q * dot(way, q)));
            col = over(col, vec3f(0.03, 0.04, 0.06), clamp(wide + 1.6 - dpx, 0.0, 1.0) * 0.55);
            col = over(col, bc, clamp(wide + 0.5 - dpx, 0.0, 1.0));
        }
    }
    if u.show.z > 0.5 { col = over(col, vec3f(0.85, 0.88, 0.92), graticule(seen) * 0.28); }
    col = over(col, vec3f(1.0), picked(frag.xy));
    col *= limb;
    return vec4f(col * alpha, alpha);
}
