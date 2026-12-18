"""Turn the desktop simulator page into the website's simulator page.

The page is the same file the desktop simulator serves (simulator/web/
index.html). Here it gets a WebAssembly backend instead of the HTTP one, a
bar explaining what is running, and app-style start/stop buttons that go
through the emulated BLE characteristic like the real app does.
"""
import sys

src, dst = sys.argv[1], sys.argv[2]
html = open(src, encoding="utf-8").read()

HEAD = """<link rel="icon" href="/assets/icons/logo.svg">
<link rel="stylesheet" href="/assets/pixel.css">
<style>
  /* 16-bit skin over the desktop simulator's own styles */
  :root { --bg: #10131f; --panel: #1b2136; --panel-2: #252c48; --line: #3a4470; --text: #eef1ff;
    --muted: #a3acd3; --accent: #5ce1c3; --green: #8ce99a; --red: #ef476f; --blue: #6aa9ff; --amber: #ffd166; }
  .panel { border-radius: 0; border: var(--u) solid var(--ink);
    box-shadow: inset var(--u) var(--u) 0 var(--hi), inset calc(-1 * var(--u)) calc(-1 * var(--u)) 0 var(--ink); }
  .panel h2 { font: 700 12px var(--mono); color: var(--accent-3); letter-spacing: .1em; }
  .tile, select, textarea, .phases li, .logs, .json, button.small, .chip, .switch span, .switch span::before { border-radius: 0 !important; }
  .tile { border: 2px solid var(--ink); }
  .tile .value, .timer { font-family: var(--mono); }
  .chip { font-family: var(--mono); text-transform: uppercase; border: 2px solid var(--ink); }
  .brew { border-radius: 0; border: var(--u) solid var(--ink); font: 700 15px var(--mono); text-transform: uppercase; letter-spacing: .08em;
    background: var(--panel-2); color: var(--accent);
    box-shadow: inset var(--u) var(--u) 0 var(--hi), inset calc(-1 * var(--u)) calc(-1 * var(--u)) 0 var(--ink); }
  .brew.on { background: var(--accent); color: var(--ink);
    box-shadow: inset var(--u) var(--u) 0 var(--accent-3), inset calc(-1 * var(--u)) calc(-1 * var(--u)) 0 var(--accent-2); }
  button.small { font-family: var(--mono); text-transform: uppercase; font-size: 12px; border: 2px solid var(--ink); background: var(--panel-2); }
  .logs, .json { background: #0b0e1a; border: 2px solid var(--ink); }
  header { border-bottom: var(--u) solid var(--ink); background: #151a2b; }
  header h1 { font-size: 17px; }
  .webbar { display: flex; flex-wrap: wrap; align-items: center; gap: 10px 18px; padding: 8px 22px;
    background: var(--ink); border-bottom: var(--u) solid var(--accent-2); font-size: 13px; color: var(--muted); }
  .webbar .brand { display: flex; align-items: center; gap: 8px; font: 700 14px var(--mono); letter-spacing: .1em;
    text-transform: uppercase; color: var(--text); text-decoration: none; }
  .webbar .brand img { width: 28px; height: 28px; image-rendering: pixelated; }
  .webbar .app { display: flex; align-items: center; gap: 8px; margin-left: auto; font: 700 12px var(--mono); text-transform: uppercase; }
  .webbar .btn { padding: 7px 10px; font-size: 12px; }
  .webbar code { color: var(--accent-3); }
  .vox-panel canvas { display: block; width: 100%; height: auto !important; aspect-ratio: 1; image-rendering: pixelated;
    image-rendering: crisp-edges; cursor: grab; touch-action: none; outline: none; background: #0b0e1a; }
  .vox-panel canvas:active { cursor: grabbing; }
  .vox-panel .hint { margin: 6px 0 0; font: 11px var(--mono); color: var(--muted); text-transform: uppercase; letter-spacing: .06em; }
  #loading { padding: 40px; text-align: center; color: var(--muted); font: 700 14px var(--mono); text-transform: uppercase; letter-spacing: .1em; }
</style>
"""

BAR = """<div class="webbar">
  <a class="brand" href="/"><img src="/assets/icons/logo.svg" alt="">Annita Control</a>
  <span><a href="/docs/simulator/">How the simulator works</a> &middot; runs entirely in your browser: the
    firmware's control code, compiled to WebAssembly. Nothing is sent anywhere.</span>
  <a href="https://buymeacoffee.com/gustojvallt" target="_blank" rel="noopener">&#9749; Buy me a coffee</a>
  <span class="app">As the app: <button class="btn" id="appStart">Start shot</button><button class="btn alt" id="appStop">Stop</button>
    <code id="appReply"></code></span>
</div>
<div id="loading">Loading the simulator<span class="blink">_</span></div>
"""

BOOT = """<script>window.annitaBackendLoading = true;</script>
<script type="module">
import init, { Sim } from '/simulator/pkg/annita_sim_wasm.js';
import { mountVoxelMachine } from '/assets/voxel-machine.js';

try {
  await init();
} catch (e) {
  document.getElementById('loading').textContent = 'This browser could not start the simulator: ' + e;
  throw e;
}
const sim = new Sim();
let last = performance.now();
function frame(now) {
  sim.advance(now - last);  // capped inside: a background tab pauses the machine
  last = now;
  requestAnimationFrame(frame);
}
requestAnimationFrame(frame);

// The 3D machine follows the simulated one.
const vox = mountVoxelMachine(document.getElementById('vox'));
window.annitaBackend = {
  async state() {
    const s = JSON.parse(sim.state());
    const p = s.physics;
    vox.set({
      pressure: p.pressure,
      pumpOn: p.pump_power > 0,
      cup: Math.min(p.cup_weight / 50, 1),           // the cup holds 50 g (CUP_G)
      spill: Math.max(0, p.cup_weight - 50) / 30,   // grams over the rim, puddle full at +30 g
      flowing: p.puck_flow > 0.05,
    });
    return s;
  },
  async control(body) {
    try { sim.control(JSON.stringify(body)); return null; }
    catch (e) { return e.message || String(e); }
  },
};
document.getElementById('loading').remove();

// The app's start/stop: a write to the shot_control characteristic, then the
// machine's reply, exactly as the Flutter app does over Bluetooth.
const reply = document.getElementById('appReply');
for (const [id, command] of [['appStart', 'start'], ['appStop', 'stop']]) {
  document.getElementById(id).onclick = () => {
    sim.ble_write('shot_control', new TextEncoder().encode(JSON.stringify({ command })));
    setTimeout(() => { reply.textContent = sim.ble_read('shot_control'); }, 300);
  };
}
</script>
"""

for marker in ("</head>", "<body>", "<script>"):
    if html.count(marker) != 1:
        sys.exit(f"simulator page changed: expected one {marker}")
html = html.replace("</head>", HEAD + "</head>")
html = html.replace("<body>", "<body>\n" + BAR)
html = html.replace("<script>", BOOT + "<script>")
if html.count("<h1>Annita simulator</h1>") != 1:
    sys.exit("simulator page changed: expected the <h1>")
MACHINE = '<div class="panel">\n      <h2>Machine</h2>'
if html.count(MACHINE) != 1:
    sys.exit("simulator page changed: expected the Machine panel")
html = html.replace(MACHINE, '''<div class="panel vox-panel">
      <h2>Machine in 3D</h2>
      <canvas id="vox" tabindex="0" aria-label="A 3D pixel model of the simulated machine. Drag or use the arrow keys to turn it."></canvas>
      <p class="hint">Drag to turn · follows the simulation</p>
    </div>
    ''' + MACHINE, 1)
html = html.replace("<header>", "<header data-pixel-headings>", 1)
html = html.replace("<h1>Annita simulator</h1>", '<h1 data-px="title">Annita simulator</h1>')
html = html.replace("</body>", '<script type="module" src="/assets/pixel-font.js"></script>\n</body>')
html = html.replace("<title>Annita simulator</title>", "<title>Annita simulator (in your browser)</title>")
# The desktop UI's hard-coded warm colours, mapped to the site's navy/mint
# palette (only on the website's copy; the desktop simulator keeps its own).
SITE_COLOURS = {
    "#17120f": "#10131f", "#221b16": "#1b2136", "#2b231d": "#252c48", "#3a2f27": "#2a3150",
    "#4b3d32": "#3a4470", "#5c4a3c": "#4d5a92", "#a8988a": "#a3acd3", "#f1e7dd": "#eef1ff",
    "#d9a066": "#5ce1c3", "#e5b54d": "#ffd166", "#6aa7d8": "#6aa9ff", "#6cc28b": "#8ce99a",
    "#e0675a": "#ef476f", "#120e0b": "#0b0e1a", "#d8cbbd": "#dfe6ff", "#1b130d": "#0a0c16",
    "#ff7a3d": "#ef476f", "#4d2622": "#3a1426",
}
for old, new in SITE_COLOURS.items():
    html = html.replace(old, new).replace(old.upper(), new)
open(dst, "w", encoding="utf-8").write(html)
print(f"wrote {dst}")
