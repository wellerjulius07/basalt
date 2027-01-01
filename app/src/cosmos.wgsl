// Kosmos: schwarzes Loch (Lichtwege nach Schwarzschild), Himmel, Bahnen, Links, Sterne, Nachleuchten.
struct U {
  cam: vec4f,    // Ort, Zeit
  right: vec4f,  // Achse, Brennweite in Bildpunkten
  up: vec4f,     // Achse, Schritte je Strahl
  fwd: vec4f,    // Achse, Abstand der Kamera zum Loch
  res: vec4f,    // Breite, Hoehe, Bildmitte
  hole: vec4f,   // Loch auf dem Schirm (x, y), Tiefe, sichtbar
  look: vec4f,   // Helligkeit, Verdunklung (Seiten), Punkte je Pixel, Zeit der Scheibe
};
@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var smp: sampler;
@group(1) @binding(0) var tex0: texture_2d<f32>;
@group(1) @binding(1) var tex1: texture_2d<f32>;
@group(2) @binding(0) var<storage, read> data: array<vec4f>;

const RS = 0.58;        // Horizont; der sichtbare Schatten ist 2,6-mal so gross
const FAR = 12.0;       // ausserhalb laeuft Licht gerade
const DIN = 1.86;
const DOUT = 5.0;
const TAU = 6.2831853;

// ---------------------------------------------------------------- Rauschen
fn h33(p: vec3f) -> vec3f {
  var q = vec3u(vec3i(floor(p))) * vec3u(1664525u, 22695477u, 1103515245u) + vec3u(1013904223u);
  q.x += q.y * q.z; q.y += q.z * q.x; q.z += q.x * q.y;
  q ^= q >> vec3u(16u);
  q.x += q.y * q.z; q.y += q.z * q.x; q.z += q.x * q.y;
  return vec3f(q) / 4294967295.0;
}
fn noise(p: vec3f) -> f32 {
  let i = floor(p); let f = p - i; let w = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
  let a = mix(mix(h33(i).x, h33(i + vec3f(1.,0.,0.)).x, w.x), mix(h33(i + vec3f(0.,1.,0.)).x, h33(i + vec3f(1.,1.,0.)).x, w.x), w.y);
  let b = mix(mix(h33(i + vec3f(0.,0.,1.)).x, h33(i + vec3f(1.,0.,1.)).x, w.x), mix(h33(i + vec3f(0.,1.,1.)).x, h33(i + vec3f(1.,1.,1.)).x, w.x), w.y);
  return mix(a, b, w.z);
}
fn fbm(p0: vec3f, n: i32) -> f32 {
  var p = p0; var a = 0.5; var s = 0.0;
  for (var i = 0; i < n; i++) { s += a * noise(p); p = p * 2.03 + vec3f(17.1, 9.2, 5.7); a *= 0.5; }
  return s;
}

// ---------------------------------------------------------------- Vollbild
struct FS { @builtin(position) pos: vec4f, @location(0) uv: vec2f };
@vertex fn vs_full(@builtin(vertex_index) i: u32) -> FS {
  let p = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
  return FS(vec4f(p * vec2f(2., -2.) + vec2f(-1., 1.), 0., 1.), p);
}

// ---------------------------------------------------------------- Milchstrasse, einmal vorgerechnet
const BN = vec3f(-0.4331, 0.8958, 0.0984);
@fragment fn fs_haze(v: FS) -> @location(0) vec4f {
  let lon = (v.uv.x - 0.5) * TAU; let lat = (0.5 - v.uv.y) * TAU * 0.5;
  let d = vec3f(cos(lat) * cos(lon), sin(lat), cos(lat) * sin(lon));
  let warp = vec3f(fbm(d * 3.0, 4), fbm(d * 3.0 + 31.0, 4), fbm(d * 3.0 + 67.0, 4)) - 0.5;
  let h = dot(d, BN) + warp.x * 0.16;
  let core = pow(max(dot(d, normalize(vec3f(0.62, 0.27, -0.73))), 0.0), 5.0);
  let band = exp(-h * h / (0.022 + core * 0.03));
  let wide = exp(-h * h / 0.17);
  let cl = fbm(d * 5.0 + warp * 2.2, 6);
  let fine = fbm(d * 17.0 + warp * 5.0, 5);
  let lane = smoothstep(0.42, 0.66, fbm(d * 7.0 + warp * 3.4 + 11.0, 6)) * exp(-h * h / 0.007);
  var c = mix(vec3f(0.72, 0.62, 0.50), vec3f(0.50, 0.58, 0.78), smoothstep(0.35, 0.65, fbm(d * 2.4 + 5.0, 3)));
  c = mix(c, vec3f(1.0, 0.78, 0.55), core * 0.7);
  var o = c * (band * (0.020 + 0.075 * cl * cl * (0.6 + core * 2.2)) * (0.55 + 0.9 * fine) + wide * 0.0050);
  o *= 1.0 - 0.88 * lane;
  let rose = smoothstep(0.60, 0.80, fbm(d * 6.0 + warp * 4.0 + 91.0, 5)) * exp(-h * h / 0.05);
  o += vec3f(0.62, 0.13, 0.20) * rose * 0.018;
  let teal = smoothstep(0.56, 0.86, fbm(d * 2.1 + warp * 1.6 + 47.0, 5));
  o += vec3f(0.05, 0.13, 0.20) * teal * 0.030;
  return vec4f(o, 1.0);
}

// ---------------------------------------------------------------- Sterne im Hintergrund
fn temp(x: f32) -> vec3f {
  if (x < 0.25) { return vec3f(0.50, 0.66, 1.0); }
  if (x < 0.55) { return vec3f(0.80, 0.88, 1.0); }
  if (x < 0.78) { return vec3f(1.0, 0.94, 0.84); }
  if (x < 0.92) { return vec3f(1.0, 0.78, 0.52); }
  return vec3f(1.0, 0.56, 0.34);
}
fn layer(d: vec3f, n: f32, dens: f32, px: f32, gain: f32) -> vec3f {
  let a = abs(d); var q: vec2f; var face: f32;
  if (a.x >= a.y && a.x >= a.z) { q = d.yz / a.x; face = select(0., 1., d.x > 0.); }
  else if (a.y >= a.z) { q = d.xz / a.y; face = select(2., 3., d.y > 0.); }
  else { q = d.xy / a.z; face = select(4., 5., d.z > 0.); }
  let g = (q * 0.5 + 0.5) * n; let c = floor(g);
  let h = h33(vec3f(c, face * 7.0 + n)); let k = h33(vec3f(c + 511.0, face * 13.0 + n));
  if (k.x > dens) { return vec3f(0.0); }
  let e = (g - c - 0.22 - 0.56 * h.xy) / n * 2.0;
  // nie kleiner als ein Bildpunkt, dafuer schwaecher: flimmert nicht
  let mag = pow(h.z, 7.0); let s = px * (0.62 + 0.9 * mag);
  let tw = 0.88 + 0.12 * sin(u.cam.w * (0.5 + 2.0 * k.y) + k.z * 40.0);
  let r2 = dot(e, e) / (s * s);
  return temp(k.y) * (0.05 + mag * 1.9) * gain * tw * (exp(-r2) + 0.045 * mag * exp(-r2 * 0.045));
}
/// `calm` 1 = ungestoert, 0 = stark verzerrt: dort wuerden Sterne zu Strichen zerfallen
fn sky(d: vec3f, calm: f32) -> vec3f {
  let uv = vec2f(atan2(d.z, d.x) / TAU + 0.5, 0.5 - asin(clamp(d.y, -1., 1.)) / (TAU * 0.5));
  let haze = textureSampleLevel(tex0, smp, uv, 0.0).rgb;
  let b = exp(-pow(dot(d, BN), 2.0) / 0.05); let px = 1.0 / u.right.w;
  return haze + layer(d, 46.0, 0.30, px, 1.5) * (0.35 + 0.65 * calm) + (layer(d, 120.0, 0.16 + 0.22 * b, px, 0.8) + layer(d, 260.0, 0.07 + 0.42 * b, px, 0.42)) * calm * calm;
}

// ---------------------------------------------------------------- Schwarzes Loch
fn streak(a: f32, r: f32, s: f32) -> f32 {
  let c = vec2f(cos(a), sin(a));
  let w = noise(vec3f(c * 1.4, r * 1.1 + s)) * 1.6;
  let n = noise(vec3f(c * 2.6, r * 7.0 + w + s)) * 0.55 + noise(vec3f(c * 5.5, r * 19.0 + w * 2.0 + s)) * 0.29 + noise(vec3f(c * 11.0, r * 43.0 + s)) * 0.16;
  return n;
}
fn disc(q: vec3f, v: vec3f) -> vec4f {
  let r = length(q.xz);
  if (r < DIN || r > DOUT) { return vec4f(0.0); }
  let x = (r - DIN) / (DOUT - DIN); let a = atan2(q.z, q.x); let om = 1.9 / pow(r, 1.5);
  // zwei versetzte Durchlaeufe ueberblenden, sonst wickelt sich das Muster unendlich auf
  let T = 16.0; var n = 0.0;
  for (var j = 0; j < 2; j++) {
    let ph = fract(u.look.w / T + f32(j) * 0.5);
    n += streak(a - om * (ph - 0.5) * T, r, f32(j) * 23.0) * (1.0 - abs(2.0 * ph - 1.0));
  }
  let gaps = 1.0 - 0.45 * smoothstep(0.55, 1.0, sin(r * 7.5 + 1.0) * 0.5 + 0.5) * smoothstep(0.2, 0.5, x);
  let dens = smoothstep(0.0, 0.07, x) * pow(1.0 - x, 1.35) * (0.10 + 2.5 * n * n) * gaps;
  // auf uns zu heller und weisser, von uns weg dunkler und roeter
  let w = normalize(v); let vel = vec3f(-sin(a), 0.0, cos(a)); let beta = 0.62 / sqrt(r);
  let D = sqrt(1.0 - beta * beta) / (1.0 + beta * dot(vel, w)) * sqrt(max(1.0 - 1.5 * RS / r, 0.05));
  let heat = pow(DIN / r, 1.15) * (0.72 + 0.42 * D);
  var c = mix(vec3f(1.0, 0.16, 0.025), vec3f(1.0, 0.44, 0.12), smoothstep(0.25, 0.62, heat));
  c = mix(c, vec3f(1.0, 0.82, 0.58), smoothstep(0.60, 1.05, heat));
  c = mix(c, vec3f(0.86, 0.93, 1.0), smoothstep(1.02, 1.30, heat) * 0.6);
  return vec4f(c * dens * pow(D, 2.7) * (0.42 + 2.0 * pow(heat, 2.2)), clamp(dens * 1.25, 0.0, 0.94));
}
@fragment fn fs_hole(v: FS) -> @location(0) vec4f {
  let px = v.uv * u.res.xy; let d = distance(px, u.hole.xy); let sh = 2.6 * RS * u.right.w / max(u.hole.z, 0.1);
  // rund um den Schatten sind die Lichtringe duenner als ein Bildpunkt: dort vier Strahlen
  if (u.hole.w > 0.5 && d < sh * 1.25 && d > sh * 0.75) {
    return (light(px + vec2f(-0.375, -0.125)) + light(px + vec2f(0.125, -0.375)) + light(px + vec2f(0.375, 0.125)) + light(px + vec2f(-0.125, 0.375))) * 0.25;
  }
  return light(px);
}
fn light(px: vec2f) -> vec4f {
  let rd = normalize(u.right.xyz * (px.x - u.res.z) + u.up.xyz * (u.res.w - px.y) + u.fwd.xyz * u.right.w);
  let ro = u.cam.xyz;
  let b = dot(ro, rd); let h = b * b - dot(ro, ro) + FAR * FAR;
  if (h <= 0.0 || sqrt(h) < b) { return vec4f(sky(rd, 1.0), 0.0); }
  var p = ro + rd * max(-b - sqrt(h), 0.0); var w = rd; let m = cross(p, w); let L2 = dot(m, m);
  var tr = 1.0; var col = vec3f(0.0); var gone = false;
  for (var i = 0; i < i32(u.up.w); i++) {
    let r2 = dot(p, p); let r = sqrt(r2);
    if (r < RS * 1.01) { gone = true; break; }
    if (r > FAR && dot(p, w) > 0.0) { break; }
    var dt = clamp((r - 0.36) * 0.17, 0.02, 1.1);
    w -= p * (1.5 * RS * L2 / (r2 * r2 * r) * dt);
    let q = p + w * dt;
    if (p.y * q.y < 0.0) {
      let e = disc(mix(p, q, p.y / (p.y - q.y)), w);
      col += tr * e.rgb; tr *= 1.0 - e.a;
      if (tr < 0.02) { break; }
    }
    let k = (p + q) * 0.5; let y = abs(k.y); let rho = length(k.xz);
    // Glut ueber der Scheibe
    col += tr * vec3f(1.0, 0.42, 0.14) * dt * 0.085 * exp(-y * 5.0) * smoothstep(1.5, 2.2, rho) * exp(-max(rho - 2.2, 0.0) * 0.8);
    // Strahlen aus den Polen
    if (rho < 1.7 && y < 11.5 && y > 0.4) {
      let jw = 0.09 + y * 0.060; let jd = exp(-rho * rho / (jw * jw));
      if (jd > 0.003) {
        let sg = sign(k.y); let kn = noise(vec3f(k.xz / jw * 0.5, y * 0.9 - u.look.w * 1.6 + sg * 9.0));
        col += tr * mix(vec3f(0.62, 0.78, 1.0), vec3f(0.26, 0.42, 1.0), clamp(y * 0.16, 0., 1.)) * dt * jd * (0.12 + 1.5 * kn * kn * kn) * exp(-y * 0.30) * smoothstep(0.8, 3.0, y) * smoothstep(11.5, 6.0, y) * 0.55;
      }
    }
    p = q;
  }
  if (gone) { return vec4f(col, 1.0); }
  // im Himmel hinter der Scheibe zaehlt nur, was durchkommt
  let out = normalize(w);
  return vec4f(col + tr * sky(out, 1.0 - smoothstep(0.02, 0.30, 1.0 - dot(out, rd))), 1.0 - tr);
}

// ---------------------------------------------------------------- Lage auf dem Schirm, mit Lichtablenkung hinter dem Loch
struct Pr { p: vec2f, z: f32, behind: f32 };
fn flat_proj(w: vec3f) -> vec2f {
  let d = w - u.cam.xyz;
  return u.res.zw + vec2f(dot(d, u.right.xyz), -dot(d, u.up.xyz)) * u.right.w / max(dot(d, u.fwd.xyz), 0.05);
}
fn proj(w: vec3f) -> Pr {
  let z = dot(w - u.cam.xyz, u.fwd.xyz); let zz = max(z, 0.05);
  var p = flat_proj(w);
  let bz = z - u.hole.z; var beh = 0.0;
  if (u.hole.w > 0.5 && bz > 0.0) {
    beh = smoothstep(0.0, 0.8, bz);
    let e = p - u.hole.xy; let r = max(length(e), 0.001);
    let re = u.right.w * sqrt(2.0 * RS * bz / (u.hole.z * zz) * bz * bz / (bz * bz + 12.0));
    p = u.hole.xy + e / r * (r + sqrt(r * r + 4.0 * re * re)) * 0.5;
  }
  return Pr(p, z, beh);
}
fn clip(p: vec2f) -> vec4f { return vec4f(p / u.res.xy * vec2f(2., -2.) + vec2f(-1., 1.), 0., 1.); }
const OFF = vec4f(3., 3., 0., 1.);
/// was hinter Loch oder Scheibe liegt, wird davon verdeckt
fn veil(pos: vec4f, behind: f32) -> f32 {
  return 1.0 - behind * textureSampleLevel(tex0, smp, pos.xy / u.res.xy, 0.0).a;
}

// ---------------------------------------------------------------- Linien: Bahnen und Links
struct LV { @builtin(position) pos: vec4f, @location(0) col: vec3f, @location(1) q: vec4f, @location(2) k: vec4f };
fn ribbon(a: Pr, b: Pr, side: f32, half: f32) -> vec2f {
  let t = b.p - a.p; let l = length(t); let n = select(vec2f(0., 1.), vec2f(-t.y, t.x) / l, l > 0.0001);
  return a.p + n * side * half;
}
fn on_ring(r: f32, inc: f32, om: f32, a: f32) -> vec3f {
  let x = r * cos(a); let y0 = r * sin(a); let y = y0 * cos(inc); let z = y0 * sin(inc);
  return vec3f(x * cos(om) - z * sin(om), y, x * sin(om) + z * cos(om));
}
// Bahn: [r, Neigung, Drehung, Winkel des Hauptsterns] [Farbe, Deckkraft]
@vertex fn vs_ring(@builtin(vertex_index) i: u32, @builtin(instance_index) n: u32) -> LV {
  let A = data[n * 2u]; let C = data[n * 2u + 1u]; let t = f32(i / 2u) / 200.0; let s = f32(i & 1u) * 2.0 - 1.0;
  let ang = A.w - t * TAU; let a = proj(on_ring(A.x, A.y, A.z, ang)); let b = proj(on_ring(A.x, A.y, A.z, ang - 0.01));
  let ss = u.look.z; var o: LV;
  o.pos = clip(ribbon(a, b, s, 2.2 * ss)); if (a.z < 0.3) { o.pos = OFF; }
  o.col = C.rgb; o.q = vec4f(s, t, a.behind, C.w); o.k = vec4f(smoothstep(0.3, 2.5, a.z), 0., 0., 0.); return o;
}
@fragment fn fs_ring(v: LV) -> @location(0) vec4f {
  let e = exp(-v.q.x * v.q.x * 7.0);
  // hinter dem Hauptstern leuchtet die Bahn nach wie ein Schweif
  let trail = 0.34 + 1.9 * exp(-v.q.y * 7.0) + 0.7 * exp(-(1.0 - v.q.y) * 60.0);
  return vec4f(v.col * e * trail * v.q.w * v.k.x * veil(v.pos, v.q.z), 0.0);
}
// Link: [von, Biegung] [nach, Breite] [Farbe von, Deckkraft] [Farbe nach, Puls] [Startwert]
@vertex fn vs_link(@builtin(vertex_index) i: u32, @builtin(instance_index) n: u32) -> LV {
  let k = n * 5u; let A = data[k]; let B = data[k + 1u]; let C = data[k + 2u]; let D = data[k + 3u];
  let t = f32(i / 2u) / 32.0; let s = f32(i & 1u) * 2.0 - 1.0; let mid = (A.xyz + B.xyz) * 0.5; let l = max(length(mid), 0.01);
  let ctrl = mid + mid / l * A.w; let t2 = t + 0.01;
  let wa = mix(mix(A.xyz, ctrl, t), mix(ctrl, B.xyz, t), t); let wb = mix(mix(A.xyz, ctrl, t2), mix(ctrl, B.xyz, t2), t2);
  // nur die Enden sind abgelenkt, dazwischen gleitend: so trifft der Link beide Sterne, ohne sich zu schlaengeln
  let da = proj(A.xyz).p - flat_proj(A.xyz); let db = proj(B.xyz).p - flat_proj(B.xyz);
  var a = proj(wa); var b = proj(wb); a.p = flat_proj(wa) + mix(da, db, t); b.p = flat_proj(wb) + mix(da, db, t2);
  var o: LV; o.pos = clip(ribbon(a, b, s, B.w * u.look.z)); if (a.z < 0.3) { o.pos = OFF; }
  o.col = mix(C.rgb, D.rgb, t); o.q = vec4f(s, t, a.behind, C.w); o.k = vec4f(D.w, data[k + 4u].x, smoothstep(0.3, 2.0, a.z), data[k + 4u].y); return o;
}
@fragment fn fs_link(v: LV) -> @location(0) vec4f {
  let e = exp(-v.q.x * v.q.x * 6.0); let end = max(smoothstep(0.0, 0.06, v.q.y) * smoothstep(1.0, 0.94, v.q.y), v.k.w);
  let ph = fract(u.cam.w * 0.22 + v.k.y) * 1.3 - 0.15; let d = v.q.y - ph;
  let pulse = v.k.x * (exp(-d * d * 900.0) * 5.0 + select(0.0, exp(d * 9.0), d < 0.0) * 1.1);
  return vec4f(v.col * e * end * v.q.w * (1.0 + pulse) * v.k.z * veil(v.pos, v.q.z), 0.0);
}

// ---------------------------------------------------------------- Notizen als Sterne
struct SV { @builtin(position) pos: vec4f, @location(0) q: vec2f, @location(1) col: vec3f, @location(2) k: vec4f, @location(3) m: vec4f };
const KH = 11.0;
// [Ort, Radius] [Farbe, Helligkeit] [Startwert, Hauptstern, offene Aufgaben, Aufblitzen]
@vertex fn vs_star(@builtin(vertex_index) i: u32, @builtin(instance_index) n: u32) -> SV {
  let A = data[n * 3u]; let C = data[n * 3u + 1u]; let M = data[n * 3u + 2u]; let a = proj(A.xyz);
  let c = vec2f(f32(i & 1u), f32(i >> 1u)) * 2.0 - 1.0; let ss = u.look.z;
  let R = clamp(A.w * u.right.w / max(a.z, 0.3), 1.35 * ss, 190.0 * ss);
  var o: SV; o.q = c * KH; o.pos = clip(a.p + c * R * KH); if (a.z < 0.35 || C.w <= 0.0) { o.pos = OFF; }
  o.col = C.rgb; o.k = vec4f(R, C.w, a.behind, smoothstep(0.35, 1.2, a.z)); o.m = M; return o;
}
@fragment fn fs_star(v: SV) -> @location(0) vec4f {
  let r = length(v.q); let R = v.k.x; let seed = v.m.x; let t = u.cam.w;
  if (r > KH) { discard; }
  let aa = 1.0 / R; let inside = 1.0 - smoothstep(1.0 - aa, 1.0 + aa, r);
  let big = smoothstep(5.0, 16.0, R / u.look.z);
  var c = vec3f(0.0);
  // aus der Naehe eine brodelnde Oberflaeche, aus der Ferne ein heller Punkt
  if (inside > 0.0) {
    let z = sqrt(max(1.0 - r * r, 0.0)); var s = vec3f(v.q.x, -v.q.y, z); let a = t * 0.12 + seed * 9.0;
    s = vec3f(s.x * cos(a) - s.z * sin(a), s.y, s.x * sin(a) + s.z * cos(a));
    var g = 0.55; if (big > 0.0) { g = fbm(s * 5.0 + vec3f(seed * 50.0, t * 0.05, 0.0) + noise(s * 3.0 + t * 0.07) * 1.4, 4); }
    let limb = pow(z, 0.55);
    let sun = mix(v.col * v.col * 0.55, mix(v.col, vec3f(1.0), 0.26) * 1.02, smoothstep(0.30, 0.72, g)) * (0.22 + 0.85 * limb) + v.col * pow(1.0 - z, 3.0) * 0.9;
    c += mix(mix(v.col, vec3f(1.0), 0.30 * (1.0 - r * r)) * 1.7, sun, big) * inside;
  }
  let w = pow(max(1.0 - r / KH, 0.0), 2.6);
  let fl = 1.0 + 0.10 * sin(t * 1.7 + seed * 30.0);
  let ang = atan2(v.q.y, v.q.x);
  let ray = 1.0 + big * 0.55 * (noise(vec3f(cos(ang) * 3.0, sin(ang) * 3.0, t * 0.16 + seed * 9.0)) - 0.5);
  c += v.col * w * (0.60 / (0.35 + r * r)) * (1.0 - inside * big) * (1.0 - 0.45 * big) * fl * ray;
  let hub = v.m.y;
  if (hub > 0.0) {
    let x = abs(v.q); let sp = (exp(-x.y * 5.5) * exp(-x.x * 0.46) + exp(-x.x * 5.5) * exp(-x.y * 0.46)) * smoothstep(KH, KH * 0.6, r);
    c += mix(v.col, vec3f(1.0), 0.35) * sp * 0.60 * hub * (1.0 - inside * big) * (1.0 - 0.88 * big);
  }
  // offene Aufgaben: ein Glutring mit Mond
  if (v.m.z > 0.0) {
    let e = vec2f(v.q.x, v.q.y * 2.6 + v.q.x * 0.5); let er = length(e); let ew = max(0.10, 1.1 * aa);
    let rg = exp(-pow((er - 3.0) / ew, 2.0)); let ma = t * 0.7 + seed * 20.0; let mp = vec2f(cos(ma), sin(ma)) * 3.0;
    let md = length(e - mp); let front = select(1.0, smoothstep(0.9, 1.2, r), sin(ma) < 0.0);
    c += vec3f(1.0, 0.50, 0.17) * v.m.z * (rg * 0.42 * select(1.0, smoothstep(0.95, 1.1, r), e.y < 0.0) + exp(-pow(md / max(0.28, 1.6 * aa), 2.0)) * 2.4 * front);
  }
  if (v.m.w > 0.0) { let f = v.m.w; c += mix(v.col, vec3f(1.0), 0.6) * (exp(-pow((r - (1.0 - f) * 9.0) / 0.5, 2.0)) * f * 1.4 + exp(-r * 0.5) * f * f * 3.0); }
  return vec4f(c * v.k.y * v.k.w * veil(v.pos, v.k.z), 0.0);
}

// ---------------------------------------------------------------- Staub, gibt beim Drehen Tiefe
@vertex fn vs_dust(@builtin(vertex_index) i: u32, @builtin(instance_index) n: u32) -> SV {
  let h = h33(vec3f(f32(n), 5.0, 1.0)); let g = h33(vec3f(f32(n), 9.0, 2.0)); let r = 5.0 + 27.0 * sqrt(h.x);
  let an = h.y * TAU + u.cam.w * (0.003 + 0.01 * g.x); let y = (h.z + g.y + g.z - 1.5) * 13.0;
  let a = proj(vec3f(cos(an) * r, y, sin(an) * r)); let c = vec2f(f32(i & 1u), f32(i >> 1u)) * 2.0 - 1.0; let ss = u.look.z;
  let want = 0.020 * u.right.w / max(a.z, 0.3); let R = clamp(want, 0.8 * ss, 9.0 * ss);
  var o: SV; o.q = c * 2.0; o.pos = clip(a.p + c * R * 2.0); if (a.z < 0.6) { o.pos = OFF; }
  o.col = mix(vec3f(0.55, 0.62, 0.80), vec3f(1.0, 0.72, 0.46), step(0.7, g.x));
  o.k = vec4f(R, 0.10 * smoothstep(0.6, 3.0, a.z) * min(1.0, want / R * 1.4) / (1.0 + R / ss * 0.45), a.behind, 0.); o.m = vec4f(0.0); return o;
}
@fragment fn fs_dust(v: SV) -> @location(0) vec4f { return vec4f(v.col * exp(-dot(v.q, v.q) * 1.4) * v.k.y * veil(v.pos, v.k.z), 0.0); }

// ---------------------------------------------------------------- Nachleuchten
fn tap(o: vec2f, uv: vec2f) -> vec3f { return textureSampleLevel(tex0, smp, uv + o, 0.0).rgb; }
@fragment fn fs_sum(v: FS) -> @location(0) vec4f {
  // Loch und Sterne zusammen, einzelne grelle Punkte gebremst
  let c = textureSampleLevel(tex0, smp, v.uv, 0.0).rgb + textureSampleLevel(tex1, smp, v.uv, 0.0).rgb;
  return vec4f(c / (1.0 + max(c.r, max(c.g, c.b)) * 0.12), 1.0);
}
@fragment fn fs_down(v: FS) -> @location(0) vec4f {
  let t = 1.0 / vec2f(textureDimensions(tex0));
  let a = tap(vec2f(-2., -2.) * t, v.uv) + tap(vec2f(2., -2.) * t, v.uv) + tap(vec2f(-2., 2.) * t, v.uv) + tap(vec2f(2., 2.) * t, v.uv);
  let b = tap(vec2f(0., -2.) * t, v.uv) + tap(vec2f(0., 2.) * t, v.uv) + tap(vec2f(-2., 0.) * t, v.uv) + tap(vec2f(2., 0.) * t, v.uv);
  let c = tap(vec2f(-1., -1.) * t, v.uv) + tap(vec2f(1., -1.) * t, v.uv) + tap(vec2f(-1., 1.) * t, v.uv) + tap(vec2f(1., 1.) * t, v.uv);
  return vec4f(a * 0.03125 + b * 0.0625 + tap(vec2f(0.), v.uv) * 0.125 + c * 0.125, 1.0);
}
@fragment fn fs_up(v: FS) -> @location(0) vec4f {
  let t = 1.0 / vec2f(textureDimensions(tex0));
  var c = tap(vec2f(0.), v.uv) * 4.0;
  c += (tap(vec2f(-1., 0.) * t, v.uv) + tap(vec2f(1., 0.) * t, v.uv) + tap(vec2f(0., -1.) * t, v.uv) + tap(vec2f(0., 1.) * t, v.uv)) * 2.0;
  c += tap(vec2f(-1., -1.) * t, v.uv) + tap(vec2f(1., -1.) * t, v.uv) + tap(vec2f(-1., 1.) * t, v.uv) + tap(vec2f(1., 1.) * t, v.uv);
  return vec4f(c / 16.0, 1.0);
}

// ---------------------------------------------------------------- Endbild
@group(1) @binding(2) var tex2: texture_2d<f32>;
fn film(x: vec3f) -> vec3f { return clamp((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14), vec3f(0.), vec3f(1.)); }
fn grade(uv: vec2f, pos: vec2f) -> vec3f {
  let q = uv - 0.5;
  var c = textureSampleLevel(tex0, smp, uv, 0.0).rgb + textureSampleLevel(tex1, smp, uv, 0.0).rgb + textureSampleLevel(tex2, smp, uv, 0.0).rgb * 0.075;
  c *= u.look.x * (1.0 - 0.62 * smoothstep(0.25, 1.05, length(q * vec2f(1.15, 1.35)) * 1.35));
  // hinter den Seiten nur noch ein weicher, dunkler Schein
  c = mix(c, textureSampleLevel(tex2, smp, uv, 0.0).rgb * vec3f(0.030, 0.031, 0.036), u.look.y);
  // Grundton der Buehne (#010206) und feines Korn gegen Farbstufen
  let g = pow(film(c), vec3f(1.0 / 2.2)) + vec3f(1., 2., 6.) / 255.0;
  return g + (h33(vec3f(pos, floor(u.cam.w * 24.0))).x - 0.5) / 255.0 * 1.6;
}
@fragment fn fs_final(v: FS) -> @location(0) vec4f { return vec4f(grade(v.uv, v.pos.xy), 1.0); }
@fragment fn fs_final_srgb(v: FS) -> @location(0) vec4f { return vec4f(pow(max(grade(v.uv, v.pos.xy), vec3f(0.)), vec3f(2.2)), 1.0); }
