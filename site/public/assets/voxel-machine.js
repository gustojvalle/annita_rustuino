// A voxel espresso machine, software-rendered at a fixed low resolution and
// scaled up with crisp pixels: a z-buffered triangle rasteriser with
// ordered-dither shading and a pixel outline, so it reads like late 16-bit-era
// 3D with a bit more detail. No libraries.
//
//   const m = mountVoxelMachine(canvas, { onState });
//   m.pull();      // demo shot: pump on, gauge up, drips, the cup fills
//   m.set({ pressure, pumpOn, cup, flowing, spill });  // drive it from a simulator
//   (spill 0..1: coffee that ran over a full cup, as a puddle on the tray)
//
// Drag (or use the arrow keys) to turn it. It stays where you leave it.

// Colour ramps [dark, mid, light]; expanded to five steps and dithered between.
const MAT = {
  chrome: ['#4e5a61', '#93a0a8', '#e6eef2'],
  steel: ['#2f363b', '#5d6970', '#97a3aa'],
  black: ['#090b14', '#171c2f', '#323b5c'],
  cup: ['#9d8a74', '#e6d9c4', '#fffaf0'],
  coffee: ['#1f0f08', '#3c1d0e', '#5e3418'],
  crema: ['#8a4a1a', '#c47a32', '#f0b56a'],
  face: ['#b8b0a0', '#ece5d6', '#fffaf0'],
  tick: ['#0a0c16', '#1f2436', '#2b3352'],
  needle: ['#8a1e14', '#ef476f', '#ff9a8a'],
  ledOff: ['#14302b', '#1f4a42', '#2a5e54'],
  ledOn: ['#5ce1c3', '#b8fff0', '#ffffff'], // emissive
  rubber: ['#06070d', '#121626', '#1f2538'],
};
const EMISSIVE = new Set(['ledOn']);

const S = 3;                  // voxels per model unit
const W = 16, H = 25, D = 18; // model size in units
const RES = 320;              // internal render resolution (square)

const BAYER = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5].map((v) => (v + 0.5) / 16);

function rgb(c) { const n = parseInt(c.slice(1), 16); return [(n >> 16) & 255, (n >> 8) & 255, n & 255]; }
function pack([r, g, b]) { return (255 << 24) | (b << 16) | (g << 8) | r; } // ABGR for Uint32Array
function hex(c) { return pack(rgb(c)); }
function mix(a, b, t) { return a.map((v, i) => Math.round(v + (b[i] - v) * t)); }
const RAMP = Object.fromEntries(Object.entries(MAT).map(([k, [lo, mid, hi]]) => {
  const [a, b, c] = [rgb(lo), rgb(mid), rgb(hi)];
  return [k, [a, mix(a, b, 0.5), b, mix(b, c, 0.5), c].map(pack)];
}));
const STEPS = 4; // ramp intervals

// ---- the model ----------------------------------------------------------
// Shapes are given in model units; fill() sets every fine voxel whose centre
// is inside. Later shapes overwrite earlier ones; a null material carves.
function voxels() {
  const vox = new Map();
  const key = (x, y, z) => x + y * 256 + z * 65536;
  const fill = (x0, x1, y0, y1, z0, z1, m, inside = () => true) => {
    for (let i = Math.floor(x0 * S); i < Math.ceil(x1 * S); i++)
      for (let j = Math.floor(y0 * S); j < Math.ceil(y1 * S); j++)
        for (let k = Math.floor(z0 * S); k < Math.ceil(z1 * S); k++) {
          const x = (i + 0.5) / S, y = (j + 0.5) / S, z = (k + 0.5) / S;
          if (!inside(x, y, z)) continue;
          if (m) vox.set(key(i, j, k), { x: i, y: j, z: k, m });
          else vox.delete(key(i, j, k));
        }
  };
  const box = (x0, x1, y0, y1, z0, z1, m) => fill(x0, x1, y0, y1, z0, z1, m);
  // box with its vertical edges rounded by radius r (in x/z)
  const rbox = (x0, x1, y0, y1, z0, z1, r, m) => fill(x0, x1, y0, y1, z0, z1, m, (x, y, z) => {
    const dx = Math.max(x0 + r - x, 0, x - (x1 - r)), dz = Math.max(z0 + r - z, 0, z - (z1 - r));
    return dx * dx + dz * dz <= r * r;
  });
  const cylY = (cx, cz, r, y0, y1, m, r0 = 0) => fill(cx - r, cx + r, y0, y1, cz - r, cz + r, m, (x, y, z) => {
    const d = (x - cx) ** 2 + (z - cz) ** 2; return d <= r * r && d >= r0 * r0;
  });
  const cylZ = (cx, cy, r, z0, z1, m, r0 = 0) => fill(cx - r, cx + r, cy - r, cy + r, z0, z1, m, (x, y) => {
    const d = (x - cx) ** 2 + (y - cy) ** 2; return d <= r * r && d >= r0 * r0;
  });

  return { vox, key, fill, box, rbox, cylY, cylZ };
}

// gauge geometry, shared by the static dial and the moving needle
const GX = 8, GY = 18;
const ang = (bar) => Math.PI * (1.25 - 1.5 * Math.min(bar, 12) / 12);

// Everything that never changes, built once.
function buildStatic() {
  const v = voxels();
  const { fill, box, rbox, cylY, cylZ } = v;
  // drip tray: rubber base, steel tray, grille bars
  rbox(1, 15, 0, 0.5, 2, 17.5, 1, 'rubber');
  rbox(1, 15, 0.5, 1.5, 2, 17.5, 1, 'steel');
  for (let x = 2; x < 14; x += 1.5) box(x, x + 0.5, 1.5, 2, 10.5, 17, 'steel');

  // body, with a darker lower band and a seam
  rbox(2, 14, 2, 21, 2, 10, 1, 'chrome');
  rbox(2, 14, 2, 3.5, 2, 10, 1, 'steel');
  box(2, 14, 12, 12.5, 9.5, 10, 'steel');

  // cup rail and a warming cup on top
  for (const [x0, x1, z0, z1] of [[2.5, 13.5, 2.5, 3], [2.5, 13.5, 9, 9.5], [2.5, 3, 2.5, 9.5], [13, 13.5, 2.5, 9.5]]) box(x0, x1, 21, 22, z0, z1, 'steel');
  cylY(5.5, 5.5, 1.1, 21, 22.7, 'cup');
  cylY(5.5, 5.5, 0.75, 21.4, 22.7, null);

  // round pressure gauge: bezel, face, ticks, needle
  const gx = GX, gy = GY;
  cylZ(gx, gy, 2.3, 10, 10.67, 'face');
  cylZ(gx, gy, 2.3, 10, 11, 'steel', 1.9);
  for (let b = 0; b <= 12; b += 3) {
    const a = ang(b);
    fill(gx - 2, gx + 2, gy - 2, gy + 2, 10.67, 11, 'tick', (x, y) => Math.hypot(x - gx - Math.cos(a) * 1.5, y - gy - Math.sin(a) * 1.5) < 0.28);
  }
  // brew lamp bezel and switch
  cylZ(3.8, 18, 0.7, 10, 10.5, 'steel');
  box(3.3, 4.3, 14, 15.5, 10, 11, 'black');

  // group head, portafilter, handle and spouts
  box(5.5, 10.5, 14, 16, 10, 10.5, 'steel');
  cylY(8, 12.5, 2.3, 14, 16, 'steel');
  cylY(8, 12.5, 2.4, 12.5, 14, 'black');
  cylY(8, 12.5, 2.0, 11.5, 12.5, 'steel');
  fill(7.5, 8.5, 12, 13.5, 14.5, 19, 'black', (x, y, z) => Math.hypot(x - 8, y - 12.75 + (z - 14.5) * 0.12) < 0.6);
  for (const sx of [7.25, 8.75]) box(sx - 0.25, sx + 0.25, 10.5, 11.5, 12.25, 12.75, 'steel');

  // steam knob and wand
  cylZ(12.5, 15, 0.8, 10, 10.5, 'black');
  box(12.25, 12.75, 14.5, 15.5, 10.5, 11.5, 'steel');
  cylY(12.5, 11.25, 0.3, 7, 15, 'steel');

  // the cup under the spouts, with a handle and the coffee inside
  const cx = 8, cz = 12.5;
  cylY(cx, cz, 2.0, 2, 2.5, 'cup');
  cylY(cx, cz, 2.0, 2.5, 5.5, 'cup', 1.6);
  fill(10, 11.5, 2.8, 5.2, cz - 0.5, cz + 0.5, 'cup', (x, y) => {
    const d = Math.hypot((x - 10) / 1.3, (y - 4) / 1.2); return d <= 1 && d >= 0.5;
  });

  return v;
}

// The parts that move: needle, lamp, coffee. Rebuilt when they change.
function buildDynamic(s) {
  const v = voxels();
  const { fill, cylY, cylZ } = v;
  const gx = GX, gy = GY;
  const a = ang(s.pressure);
  fill(gx - 2, gx + 2, gy - 2, gy + 2, 10.67, 11.34, 'needle', (x, y) => {
    const t = Math.max(0, Math.min(1.5, (x - gx) * Math.cos(a) + (y - gy) * Math.sin(a)));
    return Math.hypot(x - gx - Math.cos(a) * t, y - gy - Math.sin(a) * t) < 0.34;
  });

  cylZ(3.8, 18, 0.5, 10, 11, s.pumpOn ? 'ledOn' : 'ledOff');
  const cx = 8, cz = 12.5;
  const level = 2.5 + s.cup * 2.7;
  if (s.cup > 0.03) {
    cylY(cx, cz, 1.6, 2.5, level - 0.34, 'coffee');
    cylY(cx, cz, 1.6, level - 0.34, level, 'crema');
  }
  if (s.spill > 0) {
    // brimming: a dome of crema over the rim
    cylY(cx, cz, 1.95, 5.2, 5.84, 'crema');
    // a puddle on the drip tray, between the grille bars
    const r = 2.4 + s.spill * 3.6;
    const bar = (x, z) => z > 10.5 && z < 17 && x > 2 && x < 14 && ((x - 2) % 1.5) < 0.5;
    fill(cx - r, cx + r, 1.5, 1.84, cz - r, cz + r, 'coffee', (x, y, z) =>
      Math.hypot(x - cx, (z - cz) * 1.15) <= r && x > 1.3 && x < 14.7 && z > 2.3 && z < 17.2 && !bar(x, z));
  }
  return v;
}

// exposed faces as quads in model units
const DIRS = [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]];
// (a face against a voxel in `other` is hidden too)
function facesOf({ vox, key }, other) {
  const faces = [];
  for (const v of vox.values()) {
    for (const [dx, dy, dz] of DIRS) {
      const k = key(v.x + dx, v.y + dy, v.z + dz);
      if (vox.has(k) || (other && other.vox.has(k))) continue;
      faces.push({ c: quad(v.x, v.y, v.z, dx, dy, dz), n: [dx, dy, dz], m: v.m });
    }
  }
  return faces;
}
function quad(x, y, z, dx, dy, dz) {
  const u = 1 / S;
  const [X, Y, Z] = [x * u, y * u, z * u];
  if (dx) { const P = dx > 0 ? X + u : X; return [[P, Y, Z], [P, Y + u, Z], [P, Y + u, Z + u], [P, Y, Z + u]]; }
  if (dy) { const P = dy > 0 ? Y + u : Y; return [[X, P, Z], [X + u, P, Z], [X + u, P, Z + u], [X, P, Z + u]]; }
  const P = dz > 0 ? Z + u : Z; return [[X, Y, P], [X + u, Y, P], [X + u, Y + u, P], [X, Y + u, P]];
}

export function mountVoxelMachine(canvas, { onState } = {}) {
  canvas.width = RES;
  canvas.height = RES;
  const ctx = canvas.getContext('2d');
  const img = ctx.createImageData(RES, RES);
  const px = new Uint32Array(img.data.buffer);
  const zb = new Float32Array(RES * RES);
  const BG = hex('#0b0e1a'), BG2 = hex('#0e1222'), SHADOW = hex('#070912'), INK = hex('#05060c');

  const state = { pressure: 0, pumpOn: false, cup: 0, flowing: false, spill: 0, shotT: -1 };
  const base = buildStatic();
  const baseFaces = facesOf(base);
  let faces = baseFaces, modelKey = '';
  let yaw = -0.6, pitch = 0.42;
  const particles = [];
  const reduce = matchMedia('(prefers-reduced-motion: reduce)').matches;

  function rebuildIfNeeded() {
    const k = `${Math.round(state.pressure * 4)}|${state.pumpOn}|${Math.round(state.cup * 14)}|${state.spill > 0 ? Math.round(state.spill * 12) + 1 : 0}`;
    if (k === modelKey) return;
    modelKey = k;
    faces = baseFaces.concat(facesOf(buildDynamic(state), base));
  }

  const scale = RES / 27;
  const cx = W / 2, cy = 11.5, cz = D / 2;
  function project(p, cyaw, syaw, cp, sp) {
    const x = p[0] - cx, y = p[1] - cy, z = p[2] - cz;
    const x1 = x * cyaw + z * syaw;
    const z1 = -x * syaw + z * cyaw;
    const y2 = y * cp - z1 * sp;
    const z2 = y * sp + z1 * cp;
    return [RES / 2 + x1 * scale, RES / 2 - y2 * scale, z2];
  }

  function tri(a, b, c, ramp, shade, emissive) {
    const minX = Math.max(0, Math.floor(Math.min(a[0], b[0], c[0])));
    const maxX = Math.min(RES - 1, Math.ceil(Math.max(a[0], b[0], c[0])));
    const minY = Math.max(0, Math.floor(Math.min(a[1], b[1], c[1])));
    const maxY = Math.min(RES - 1, Math.ceil(Math.max(a[1], b[1], c[1])));
    const area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
    if (Math.abs(area) < 1e-6) return;
    const t = (emissive ? 0.999 : shade) * STEPS;
    const lo = Math.min(STEPS - 1, Math.floor(t));
    const f = Math.min(1, Math.max(0, (t - lo - 0.5) * 2.2 + 0.5));
    for (let y = minY; y <= maxY; y++) {
      const py = y + 0.5;
      for (let x = minX; x <= maxX; x++) {
        const pxx = x + 0.5;
        const w0 = ((b[0] - pxx) * (c[1] - py) - (b[1] - py) * (c[0] - pxx)) / area;
        const w1 = ((c[0] - pxx) * (a[1] - py) - (c[1] - py) * (a[0] - pxx)) / area;
        const w2 = 1 - w0 - w1;
        if (w0 < 0 || w1 < 0 || w2 < 0) continue;
        const z = w0 * a[2] + w1 * b[2] + w2 * c[2];
        const i = y * RES + x;
        if (z <= zb[i]) continue;
        zb[i] = z;
        px[i] = f > BAYER[(y & 3) * 4 + (x & 3)] ? ramp[lo + 1] : ramp[lo];
      }
    }
  }

  function point(p, color, size, cyaw, syaw, cp, sp) {
    const [sx, sy, sz] = project(p, cyaw, syaw, cp, sp);
    for (let dy = 0; dy < size; dy++) for (let dx = 0; dx < size; dx++) {
      const x = Math.round(sx) + dx, y = Math.round(sy) + dy;
      if (x < 0 || y < 0 || x >= RES || y >= RES) continue;
      const i = y * RES + x;
      if (sz + 0.4 < zb[i]) continue;
      px[i] = color;
    }
  }

  const LIGHT = (() => { const l = [-0.45, 0.75, 0.5]; const m = Math.hypot(...l); return l.map((v) => v / m); })();
  const STEAM = [hex('#eef1ff'), hex('#a3acd3')];
  const DRIP = hex('#5e3418');

  function draw() {
    rebuildIfNeeded();
    for (let y = 0; y < RES; y++) {
      const c = y & 1 ? BG : BG2;
      for (let x = 0; x < RES; x++) px[y * RES + x] = (x + y) & 1 ? BG : c;
    }
    zb.fill(-1e9);
    const cyaw = Math.cos(yaw), syaw = Math.sin(yaw), cp = Math.cos(pitch), sp = Math.sin(pitch);
    // floor shadow: a dithered ellipse under the machine
    for (let gx = -2; gx <= W + 2; gx += 0.25) for (let gz = 0; gz <= D + 2; gz += 0.25) {
      const dx = (gx - cx) / (W / 2 + 2), dz = (gz - cz) / (D / 2 + 1.5);
      if (dx * dx + dz * dz > 1) continue;
      const [sx, sy] = project([gx, -0.01, gz], cyaw, syaw, cp, sp);
      const x = Math.round(sx), y = Math.round(sy);
      if (x >= 0 && y >= 0 && x < RES && y < RES && (x + y) % 2 === 0) px[y * RES + x] = SHADOW;
    }
    for (const f of faces) {
      const [nx, ny, nz] = f.n;
      const vx = nx * cyaw + nz * syaw;
      const rz1 = -nx * syaw + nz * cyaw;
      const vy = ny * cp - rz1 * sp;
      const vz = ny * sp + rz1 * cp;
      if (vz <= 0) continue;
      // light fixed to the camera (upper left, in front), so shading reads at any angle
      const lit = Math.max(0, vx * LIGHT[0] + vy * LIGHT[1] + vz * LIGHT[2]);
      const shade = Math.min(0.999, 0.15 + 0.85 * lit);
      const p = f.c.map((q) => project(q, cyaw, syaw, cp, sp));
      const ramp = RAMP[f.m];
      const em = EMISSIVE.has(f.m);
      tri(p[0], p[1], p[2], ramp, shade, em);
      tri(p[0], p[2], p[3], ramp, shade, em);
    }
    // pixel outline around the silhouette
    for (let y = 1; y < RES - 1; y++) for (let x = 1; x < RES - 1; x++) {
      const i = y * RES + x;
      if (zb[i] > -1e8) continue;
      if (zb[i - 1] > -1e8 || zb[i + 1] > -1e8 || zb[i - RES] > -1e8 || zb[i + RES] > -1e8) px[i] = INK;
    }
    for (const q of particles) {
      const wet = q.kind !== 'steam';
      point([q.x, q.y, q.z], wet ? DRIP : STEAM[q.life > 0.5 ? 0 : 1], wet ? 2 : (q.life > 0.6 ? 3 : 2), cyaw, syaw, cp, sp);
    }
    ctx.putImageData(img, 0, 0);
  }

  const cupTop = () => 2.5 + state.cup * 2.7;
  function step(dt) {
    // the built-in demo shot (pull())
    if (state.shotT >= 0) {
      const t = (state.shotT += dt);
      state.pumpOn = t < 9;
      state.pressure = t < 1.5 ? t * 1.2 : t < 3 ? 1.8 + (t - 1.5) * 4.8 : t < 9 ? 9 : Math.max(0, 9 - (t - 9) * 12);
      state.flowing = t > 2.5 && t < 9;
      if (state.flowing) state.cup = Math.min(1, state.cup + dt / 6.5);
      if (t > 10) { state.shotT = -1; state.pumpOn = false; state.pressure = 0; state.flowing = false; }
      onState?.({ pressure: state.pressure, pumpOn: state.pumpOn, cup: state.cup, brewing: state.pumpOn, t });
    }
    if (state.flowing && Math.random() < dt * 16) {
      for (const sx of [7.25, 8.75]) particles.push({ kind: 'drip', x: sx, y: 10.4, z: 12.5, vy: 0, life: 1 });
    }
    // overflowing: coffee spills over the rim and runs down the outside of the cup
    if (state.flowing && state.spill > 0 && Math.random() < dt * 22) {
      const a = Math.random() * Math.PI * 2;
      particles.push({ kind: 'spill', a, x: 8 + Math.cos(a) * 2.1, y: 5.7, z: 12.5 + Math.sin(a) * 2.1, vy: -1, life: 1 });
    }
    // steam off a full cup, and a wisp from the wand now and then
    const steamRate = (state.cup > 0.2 ? 7 : 0) + 1.2;
    if (!reduce && Math.random() < dt * steamRate) {
      const fromCup = state.cup > 0.2 && Math.random() < 0.85;
      particles.push(fromCup
        ? { kind: 'steam', x: 7 + Math.random() * 2, y: cupTop() + 0.3, z: 11.5 + Math.random() * 2, vy: 1.6, life: 1 }
        : { kind: 'steam', x: 12.5, y: 6.8, z: 11.25, vy: -0.6, life: 0.7 });
    }
    for (const q of particles) {
      if (q.kind === 'drip') { q.vy -= 30 * dt; q.y += q.vy * dt; if (q.y < cupTop()) q.life = 0; }
      else if (q.kind === 'spill') {
        // clings to the wall: slow at first, a bit faster lower down
        q.vy -= 6 * dt; q.y += q.vy * dt;
        q.x = 8 + Math.cos(q.a) * 2.1; q.z = 12.5 + Math.sin(q.a) * 2.1;
        if (q.y < 1.9) q.life = 0;
      }
      else { q.y += Math.abs(q.vy) * dt; q.x += (Math.random() - 0.5) * dt * 2; q.life -= dt * 0.45; }
    }
    for (let i = particles.length - 1; i >= 0; i--) if (particles[i].life <= 0) particles.splice(i, 1);
  }

  // drag to turn (and tilt a little); it stays where you leave it
  let dragging = null;
  canvas.addEventListener('pointerdown', (e) => { dragging = { x: e.clientX, y: e.clientY, yaw, pitch }; canvas.setPointerCapture(e.pointerId); });
  canvas.addEventListener('pointermove', (e) => {
    if (!dragging) return;
    yaw = dragging.yaw + (e.clientX - dragging.x) * 0.012;
    pitch = Math.max(0.12, Math.min(0.95, dragging.pitch + (e.clientY - dragging.y) * 0.006));
  });
  const end = () => { dragging = null; };
  canvas.addEventListener('pointerup', end);
  canvas.addEventListener('pointercancel', end);
  canvas.addEventListener('keydown', (e) => {
    if (e.key === 'ArrowLeft') yaw -= 0.2;
    else if (e.key === 'ArrowRight') yaw += 0.2;
    else if (e.key === 'ArrowUp') pitch = Math.max(0.12, pitch - 0.1);
    else if (e.key === 'ArrowDown') pitch = Math.min(0.95, pitch + 0.1);
    else return;
    e.preventDefault();
  });

  // only animate while on screen
  let visible = true, last = performance.now(), raf = 0;
  new IntersectionObserver(([en]) => { visible = en.isIntersecting; if (visible) loop(); }).observe(canvas);
  function loop() {
    cancelAnimationFrame(raf);
    raf = requestAnimationFrame((now) => {
      const dt = Math.min(0.05, (now - last) / 1000);
      last = now;
      step(dt);
      draw();
      if (visible) loop();
    });
  }
  draw();
  loop();

  return {
    // a scripted demo shot, for pages without a simulator
    pull() {
      if (state.shotT >= 0) return false;
      state.cup = 0;
      state.spill = 0;
      state.shotT = 0;
      return true;
    },
    // drive the model from real state: pressure (bar), pumpOn, cup (0..1), flowing
    set(next) {
      state.shotT = -1;
      if (next.pressure != null) state.pressure = Math.max(0, next.pressure);
      if (next.pumpOn != null) state.pumpOn = !!next.pumpOn;
      if (next.cup != null) state.cup = Math.max(0, Math.min(1, next.cup));
      if (next.flowing != null) state.flowing = !!next.flowing;
      if (next.spill != null) state.spill = Math.max(0, Math.min(1, next.spill));
    },
  };
}
