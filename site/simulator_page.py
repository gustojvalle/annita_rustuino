"""Turn the desktop simulator page into the website's simulator page.

The page is the same file the desktop simulator serves (simulator/web/
index.html). Here it gets a WebAssembly backend instead of the HTTP one, a
bar explaining what is running, and app-style start/stop buttons that go
through the emulated BLE characteristic like the real app does.
"""
import sys

src, dst = sys.argv[1], sys.argv[2]
html = open(src, encoding="utf-8").read()

HEAD = """<style>
  .webbar { display: flex; flex-wrap: wrap; align-items: center; gap: 10px 18px; padding: 10px 22px;
    background: #2b231d; border-bottom: 1px solid #3a2f27; font-size: 13px; color: #d8cabd; }
  .webbar a { color: #d9a066; }
  .webbar .app { display: flex; align-items: center; gap: 8px; margin-left: auto; }
  .webbar button { background: #3a2f27; color: #f1e7dd; border: 1px solid #4a3d33; border-radius: 6px;
    padding: 5px 12px; font: inherit; cursor: pointer; }
  .webbar button:hover { border-color: #d9a066; }
  .webbar code { color: #a8988a; }
  #loading { padding: 40px; text-align: center; color: #a8988a; }
</style>
"""

BAR = """<div class="webbar">
  <span><a href="/">&larr; Project page</a> &middot; <a href="/docs/simulator/">How the simulator works</a></span>
  <span>Running entirely in your browser: the firmware's control code, compiled to WebAssembly,
    drives a simulated machine. Nothing is sent anywhere.</span>
  <span class="app">As the app: <button id="appStart">Start shot</button><button id="appStop">Stop</button>
    <code id="appReply"></code></span>
</div>
<div id="loading">Loading the simulator…</div>
"""

BOOT = """<script>window.annitaBackendLoading = true;</script>
<script type="module">
import init, { Sim } from '/simulator/pkg/annita_sim_wasm.js';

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

window.annitaBackend = {
  async state() { return JSON.parse(sim.state()); },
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
html = html.replace("<title>Annita simulator</title>", "<title>Annita simulator (in your browser)</title>")
open(dst, "w", encoding="utf-8").write(html)
print(f"wrote {dst}")
