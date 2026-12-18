"""Draws the documentation diagrams: python3 site/art/diagrams.py docs/diagrams"""
import math, sys, os
out = sys.argv[1]

STYLE = """<style>
  .bg{fill:#10131f}
  .box{fill:#1b2136;stroke:#0a0c16;stroke-width:3}
  .core{fill:#163a3a;stroke:#5ce1c3;stroke-width:3}
  .mains{fill:none;stroke:#ef476f;stroke-width:3;stroke-dasharray:9 6}
  .hot{fill:#3a1426;stroke:#ef476f;stroke-width:3}
  .ok{fill:#173326;stroke:#8ce99a;stroke-width:3}
  .t{fill:#eef1ff;font:700 14px ui-monospace,SFMono-Regular,Menlo,Consolas,monospace;text-transform:uppercase}
  .s{fill:#a3acd3;font:12px ui-monospace,SFMono-Regular,Menlo,Consolas,monospace}
  .m{fill:#b8fff0;font:12px ui-monospace,SFMono-Regular,Menlo,Consolas,monospace}
  .r{fill:#ef476f;font:700 13px ui-monospace,SFMono-Regular,Menlo,Consolas,monospace}
  .g{fill:#8ce99a;font:700 13px ui-monospace,SFMono-Regular,Menlo,Consolas,monospace}
  .l{stroke:#a3acd3;stroke-width:2;fill:none}
  .la{stroke:#5ce1c3;stroke-width:3;fill:none}
  .grid{stroke:#252c48;stroke-width:1}
</style>"""
DEFS = """<defs><marker id="a" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="7" markerHeight="7" orient="auto-start-reverse"><path d="M0,0 L10,5 L0,10 z" fill="#a3acd3"/></marker>
<marker id="b" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="7" markerHeight="7" orient="auto-start-reverse"><path d="M0,0 L10,5 L0,10 z" fill="#5ce1c3"/></marker></defs>"""

def svg(name, w, h, title, body):
    s = f'''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" width="{w}" height="{h}" role="img" aria-label="{title}">
<title>{title}</title>
{DEFS}
{STYLE}
<rect class="bg" x="0" y="0" width="{w}" height="{h}"/>\n<rect x="3" y="3" width="{w-6}" height="{h-6}" fill="none" stroke="#252c48" stroke-width="2"/>
{body}
</svg>
'''
    open(os.path.join(out, name), 'w').write(s)

def box(x, y, w, h, title, lines=(), cls="box", tcls="t"):
    o = [f'<rect class="{cls}" x="{x}" y="{y}" width="{w}" height="{h}" shape-rendering="crispEdges"/>']
    n = 1 + len(lines)
    y0 = y + h / 2 - (n - 1) * 10 + 5
    o.append(f'<text class="{tcls}" x="{x+w/2}" y="{y0}" text-anchor="middle">{title}</text>')
    for i, ln in enumerate(lines):
        o.append(f'<text class="s" x="{x+w/2}" y="{y0+20*(i+1)}" text-anchor="middle">{ln}</text>')
    return "\n".join(o)

def text(x, y, t, cls="s", anchor="start"):
    return f'<text class="{cls}" x="{x}" y="{y}" text-anchor="{anchor}">{t}</text>'

def line(d, cls="l", both=False, marker="a"):
    ms = f' marker-end="url(#{marker})"' + (f' marker-start="url(#{marker})"' if both else "")
    return f'<path class="{cls}" d="{d}"{ms}/>'

# 1. System overview
b = []
b.append(box(20, 115, 170, 90, "Tablet app", ["controls_app (Flutter)"]))
b.append(box(290, 25, 300, 125, "ESP32 firmware", [], ))
b.append(box(330, 70, 220, 60, "annita-core", ["controller · profiles · pump model"], "core"))
b.append(box(290, 175, 300, 125, "Simulator", []))
b.append(box(330, 220, 220, 60, "annita-core", ["the same crate, unchanged"], "core"))
b.append(box(690, 25, 190, 125, "Espresso machine", ["pump · 3-way valve", "pressure · thermocouple", "brew switch"]))
b.append(box(690, 175, 190, 125, "Machine model", ["pump strokes · puck", "boiler · sensor faults"]))
b.append(line("M190,145 C240,145 240,90 288,90", both=True))
b.append(text(105, 95, "↗ Bluetooth LE", anchor="middle"))
b.append(line("M190,175 C240,175 240,240 288,240", both=True))
b.append(text(105, 232, "↘ same protocol over", anchor="middle"))
b.append(text(105, 250, "HTTP (dev mode)", anchor="middle"))
b.append(line("M590,88 L688,88", both=True)); b.append(text(615, 80, "GPIO"))
b.append(line("M590,238 L688,238", both=True)); b.append(text(606, 230, "MachineIo"))
b.append(text(450, 50, "", anchor="middle"))
svg("system.svg", 900, 320, "The tablet app talks Bluetooth to the ESP32 firmware, which runs annita-core and drives the machine. The simulator runs the same annita-core against a model of the machine and serves the same protocol over HTTP.", "\n".join(b))

# 2. Control loop
b = []
b.append(text(30, 40, "Bluetooth thread (NimBLE callbacks)", "t"))
b.append(box(30, 60, 230, 70, "shot_profile write", ["ChunkAssembler joins chunks"]))
b.append(box(30, 160, 230, 70, "shot_control write", ["bytes queued as they are"]))
b.append(box(320, 60, 170, 70, "profile inbox", ["up to 4 uploads"], "core"))
b.append(box(320, 160, 170, 70, "command inbox", ["up to 8 commands"], "core"))
b.append(line("M260,95 L318,95")); b.append(line("M260,195 L318,195"))
b.append(text(560, 40, "Main loop, every 250 ms", "t"))
steps = [("1. Apply uploads", "validate, save to flash, reply"),
         ("2. Apply start / stop", "reply with ControlStatus"),
         ("3. Controller::tick", "read sensors, run profile, set pump"),
         ("4. Notify snapshot", "on snapshot_state"),
         ("5. Sleep 250 ms", "")]
for i, (t, s) in enumerate(steps):
    y = 60 + i * 72
    b.append(box(560, y, 300, 56, t, [s] if s else []))
    if i < len(steps) - 1:
        b.append(line(f"M710,{y+56} L710,{y+70}"))
b.append(line("M860,376 C905,376 905,88 862,88"))
b.append(line("M490,95 L558,88", "la", marker="b"))
b.append(line("M490,195 L558,160", "la", marker="b"))
b.append(text(30, 290, "The callbacks never touch the controller: they queue", "s"))
b.append(text(30, 310, "bytes, and the main loop applies them between ticks.", "s"))
svg("control-loop.svg", 920, 440, "Bluetooth callbacks queue profile uploads and start/stop commands; the main loop applies them, runs Controller::tick, notifies the snapshot and sleeps 250 ms.", "\n".join(b))

# 3. Shot states
b = []
b.append(box(60, 140, 170, 70, "idle", ["snapshot every 1 s"], "ok"))
b.append(box(420, 140, 170, 70, "brewing", ["snapshot every 250 ms"], "core"))
b.append(box(780, 50, 170, 70, "finished", ["waits for switch off"]))
b.append(box(780, 230, 170, 70, "aborted", ["waits for switch off"], "hot"))
b.append(line("M230,160 L418,160", "la", marker="b"))
b.append(text(324, 150, "switch on, or app start", anchor="middle"))
b.append(line("M418,195 L232,195"))
b.append(text(324, 215, "switch off (switch shot)", anchor="middle"))
b.append(text(324, 233, "app stop or switch moved off (app shot)", anchor="middle"))
b.append(line("M590,155 C680,155 690,85 778,85"))
b.append(text(612, 105, "profile done, or stopped", anchor="start"))
b.append(text(612, 123, "while the switch is on", anchor="start"))
b.append(line("M590,195 C680,195 690,265 778,265"))
b.append(text(630, 255, "sensor read fails", anchor="start"))
b.append(line("M865,50 C865,10 145,10 145,138"))
b.append(text(500, 28, "switch off", anchor="middle"))
b.append(line("M865,300 C865,345 145,345 145,212"))
b.append(text(500, 338, "switch off", anchor="middle"))
b.append(text(505, 385, "Every exit from brewing: pump off, valve released (the group vents).", "s", "middle"))
svg("shot-states.svg", 1000, 405, "Shot states: idle goes to brewing on the switch or an app start. Brewing returns to idle when stopped, goes to finished when the profile ends or it is stopped with the switch on, and to aborted when a sensor fails. Finished and aborted return to idle when the switch is turned off.", "\n".join(b))

# 4. PSM
b = []
x0, w_c, n = 95, 78, 10
mid = 120
pts = []
for i in range(n * 40 + 1):
    x = x0 + i * w_c / 40
    pts.append(f"{x:.1f},{mid - 45*math.sin(2*math.pi*i/40):.1f}")
b.append(f'<polyline class="l" points="{" ".join(pts)}"/>')
b.append(text(x0, 48, "Mains (50 Hz): one possible pump stroke per cycle", "t"))
acc = 0; fires = []
for i in range(n):
    acc += 40
    fire = acc >= 100
    if fire: acc -= 100
    fires.append((fire, acc))
for i, (fire, acc) in enumerate(fires):
    x = x0 + i * w_c
    b.append(f'<line class="grid" x1="{x}" y1="70" x2="{x}" y2="330"/>')
    if fire:
        b.append(f'<rect x="{x+6}" y="{mid-50}" width="{w_c-12}" height="100" fill="#5ce1c3" fill-opacity="0.18"/>')
    b.append(f'<rect class="{"core" if fire else "box"}" x="{x+8}" y="200" width="{w_c-16}" height="40"/>')
    b.append(text(x + w_c/2, 225, "stroke" if fire else "skip", "g" if fire else "s", "middle"))
    b.append(text(x + w_c/2, 275, str(acc + (100 if fire else 0)), "m", "middle"))
    b.append(text(x + w_c/2, 300, f"→ {acc}", "m", "middle"))
b.append(text(x0 - 10, 225, "triac", "s", "end"))
b.append(text(x0 - 10, 275, "acc + 40", "s", "end"))
b.append(text(x0 - 10, 300, "kept", "s", "end"))
b.append(text(x0, 360, "Power 40 %: each cycle adds 40 to the accumulator; at 100 or more the triac fires and 100 is taken off.", "s"))
b.append(text(x0, 380, "4 strokes in 10 cycles, spread evenly, and every stroke is a full stroke.", "s"))
svg("psm.svg", 900, 400, "Pulse skipping at 40 percent power: over ten mains cycles an accumulator adds 40 each cycle and fires the triac when it reaches 100, giving four full strokes spread evenly.", "\n".join(b))

# 5. Profile chart
b = []
L, T, W, H = 80, 50, 760, 280
tmax, pmax = 40, 12
X = lambda t: L + t / tmax * W
Y = lambda p: T + H - p / pmax * H
for p in range(0, 13, 2):
    b.append(f'<line class="grid" x1="{L}" y1="{Y(p)}" x2="{L+W}" y2="{Y(p)}"/>')
    b.append(text(L - 10, Y(p) + 4, str(p), "s", "end"))
for t in range(0, 41, 5):
    b.append(text(X(t), T + H + 20, f"{t} s", "s", "middle"))
b.append(text(L - 50, T - 18, "bar", "s"))
phases = [(0, 8, "Fill", "4 ml/s, max 2 bar", "until 1.5 bar"), (8, 13, "Soak", "2 bar", "5 s"),
          (13, 17, "Ramp", "ease out to 9", "4 s"), (17, 37, "Decline", "9 → 6 bar", "until 36 g")]
for i, (a, z, name, d1, d2) in enumerate(phases):
    if i % 2 == 0:
        b.append(f'<rect x="{X(a)}" y="{T}" width="{X(z)-X(a)}" height="{H}" fill="#151a2b"/>')
    b.append(text((X(a)+X(z))/2, T + 18, name, "t", "middle"))
pts = []
for i in range(0, 81):
    t = i / 10
    pts.append((t, 1.5 * (t / 8) ** 2))
pts.append((9, 2.0)); pts.append((13, 2.0))
for i in range(1, 41):
    u = i / 40; e = 1 - (1 - u) ** 2
    pts.append((13 + 4 * u, 2 + 7 * e))
pts.append((37, 6.0))
d = "M" + " L".join(f"{X(t):.1f},{Y(p):.1f}" for t, p in pts)
b.append(f'<path d="{d}" fill="none" stroke="#5ce1c3" stroke-width="4"/>')
for (a, z, name, d1, d2) in phases:
    cx = (X(a)+X(z))/2
    b.append(text(cx, T + 40, d1, "s", "middle"))
    b.append(text(cx, T + 58, d2, "s", "middle"))
b.append(text(L, T + H + 50, "Pressure target of the “Preinfusion + decline” preset (the fill phase holds a flow, so pressure there is illustrative).", "s"))
svg("profile.svg", 880, 400, "Target pressure over a Preinfusion plus decline shot: fill at 4 ml/s until 1.5 bar, soak at 2 bar, ramp to 9 bar, then decline to 6 bar until 36 grams.", "\n".join(b))

# 6. Wiring
b = []
b.append(f'<rect class="mains" x="610" y="20" width="380" height="520"/>')
b.append(text(978, 44, "Mains side: dangerous voltage", "r", "end"))
b.append(box(300, 170, 200, 260, "ESP32", ["ESP32-WROOM-32"], "core"))
b.append(box(40, 40, 180, 60, "5 V supply", ["powers ESP32 + modules"]))
b.append(line("M220,70 C270,70 300,120 330,168"))
rows = [
    (70, "GPIO33 / 23", "Dimmer module", "zero-cross out, triac in", "Pump", "vibratory"),
    (210, "GPIO19", "Relay", "valve coil", "3-way valve", "solenoid"),
    (330, "GPIO18", "Relay / SSR", "boiler element", "Boiler element", "via thermostat"),
]
for i, (y, pin, mod, mods, load, loads) in enumerate(rows):
    b.append(box(630, y, 190, 70, mod, [mods]))
    b.append(box(840, y, 135, 70, load, [loads], "hot"))
    b.append(line(f"M500,{y+35} L628,{y+35}", "la", both=(i == 0), marker="b"))
    b.append(line(f"M820,{y+35} L838,{y+35}"))
    b.append(text(512, y + 27, pin, "m"))
b.append(box(40, 170, 180, 60, "Brew switch", ["logic level only"]))
b.append(line("M220,200 L298,200", "la", marker="b")); b.append(text(228, 192, "GPIO25", "m"))
b.append(box(40, 260, 180, 70, "Pressure sensor", ["through a divider"]))
b.append(line("M220,295 L298,295", "la", marker="b")); b.append(text(228, 287, "GPIO12", "m"))
b.append(box(40, 360, 180, 70, "MAX6675", ["K thermocouple"]))
b.append(line("M220,395 L298,395", "la", both=True, marker="b")); b.append(text(228, 387, "GPIO15/5/4", "m"))
b.append(box(300, 460, 200, 56, "Status LED", ["GPIO2 (on board)"]))
b.append(text(40, 562, "Block diagram, not a schematic. See the pin table in hardware.md and the parts in the bill of materials.", "s"))
svg("wiring.svg", 1000, 580, "Wiring overview: the ESP32 reads the zero-cross signal, brew switch, pressure sensor and MAX6675 thermocouple, and drives the pump triac and the valve and boiler relays on the mains side.", "\n".join(b))
print("ok")
