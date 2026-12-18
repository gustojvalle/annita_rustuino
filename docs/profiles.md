# Profiles

A profile describes a shot as a list of **phases**. Each phase holds either a
pressure or a flow, moves from a start value to a target along a curve, may
limit the other quantity, and ends when one of its stop conditions is met.

The code is in [`core/src/profile.rs`](../core/src/profile.rs): `Profile`
holds the data, `Profile::validate` checks it, and `ProfileRunner` runs it
during a shot.

![The "Preinfusion + decline" preset](diagrams/profile.svg)

## Format

Profiles are JSON. The app sends them to the machine over Bluetooth (see
[ble-protocol.md](ble-protocol.md#uploading-a-profile-shot_profile)), and the
simulator's profile editor accepts the same JSON.

```json
{
  "name": "Preinfusion + decline",
  "phases": [
    { "name": "Fill", "kind": "flow",
      "target": { "start": 4.0, "end": 4.0, "curve": "instant", "time_s": 0.0 },
      "restriction": 2.0,
      "stop": { "time_s": 15.0, "pressure_above": 1.5 } },
    { "name": "Soak", "kind": "pressure",
      "target": { "end": 2.0, "curve": "linear", "time_s": 1.0 },
      "stop": { "time_s": 5.0 } },
    { "name": "Ramp", "kind": "pressure",
      "target": { "end": 9.0, "curve": "ease_out", "time_s": 4.0 },
      "stop": { "time_s": 4.0 } },
    { "name": "Decline", "kind": "pressure",
      "target": { "start": 9.0, "end": 6.0, "curve": "linear", "time_s": 20.0 },
      "restriction": 3.0,
      "stop": { "time_s": 25.0, "weight": 36.0 } }
  ],
  "stop": { "time_s": 60.0, "weight": 40.0 }
}
```

| Field | Meaning |
|---|---|
| `name` | 1–40 characters |
| `phases` | 1–12 phases, run in order |
| `kind` | `"pressure"` (target in bar) or `"flow"` (target in ml/s) |
| `target.start` | Value at the start of the phase. Leave it out to start from the reading when the phase begins |
| `target.end` | Value reached after `time_s`, and held after that |
| `target.curve` | `instant`, `linear` (default), `ease_in`, `ease_out`, `ease_in_out` |
| `target.time_s` | Transition time in seconds; 0 jumps straight to `end` |
| `restriction` | Limit on the other quantity: max ml/s in a pressure phase, max bar in a flow phase. 0 means no limit |
| `stop.time_s` | Phase ends after this many seconds in the phase |
| `stop.pressure_above` / `pressure_below` | Phase ends when the pressure crosses this (bar) |
| `stop.flow_above` / `flow_below` | Phase ends when the pump flow crosses this (ml/s) |
| `stop.weight` | Phase ends when the cup holds this many grams (counted from the start of the shot) |
| `stop.water_pumped_ml` | Phase ends when the pump has moved this much water in the phase |
| `stop` (top level) | The whole shot ends at `time_s` or `weight`, whichever comes first |

Fields left out take their defaults.

## How a profile runs

Every tick, `ProfileRunner::step` gets the time since the shot started and the
latest readings (pressure, pump flow, weight, water pumped). It returns either
a setpoint or "done":

1. If a whole-shot stop is met, the shot is done.
2. If the current phase's stop conditions are met, it moves to the next phase.
   Several phases can end in one tick.
3. Otherwise it interpolates the target:
   `start + (end − start) × curve(elapsed ÷ time_s)`.
4. After the last phase, the shot is done.

"Flow" in a profile means **pump flow**: the water the pump moves, worked out
from the measured click rate and the [pump model](pump-control.md). It is not
the flow out of the basket.

When a profile finishes, the pump stops, the valve vents and the machine shows
`finished` until the brew switch is turned off.

## Presets

| Preset | Phases |
|---|---|
| Classic 9 bar | 9 bar, flow capped at 2 ml/s, until stopped |
| Preinfusion + decline | Fill at 4 ml/s (at most 2 bar) until 1.5 bar; soak at 2 bar for 5 s; ease up to 9 bar over 4 s; decline to 6 bar over 20 s until 36 g |
| Flow 2 ml/s | Fill at 4 ml/s (at most 3 bar) until 2 bar; hold 2 ml/s (at most 9 bar) until 36 g |

The last two stop on weight, so on the machine they run until the whole-shot
60 s limit until the flow sensors are wired (see [hardware.md](hardware.md#flow-sensors)).

## Validation

The firmware checks every profile before using it, and the app runs the same
checks before sending one:

- Pressures 0–12 bar, flows 0–10 ml/s, transitions 0–600 s.
- Every number finite and not negative.
- Every phase except the last has at least one stop condition.

A profile that fails is rejected with a message naming the phase, for example
`phase 2: target must be 0-12 bar`.

## Where the active profile lives

The machine keeps one active profile, used by the next shot. An upload never
changes a shot that is already running. The active profile is saved to flash
and survives a reboot (see [architecture.md](architecture.md#profile-storage)).
