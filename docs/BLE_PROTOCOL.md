# BLE protocol (firmware ↔ controls_app)

The machine advertises as **`Annita`**. Connect, request an MTU of 517, then use
the characteristics below. All payloads are UTF-8 JSON.

| Service | Characteristic | Name | Access | Payload |
|---|---|---|---|---|
| `02550882-1f94-4b1e-a448-e2f7691ac386` | `799f64c7-362b-44b9-9413-2d2ee8e5a784` | `snapshot_state` | read, notify | Snapshot |
| `497b30e0-c4be-4bca-8a38-cc74e84cd4ce` | `e0caff18-2598-4bac-86f7-50b06c3478a6` | `shot_profile` | write, read, notify | write: profile in chunks; read/notify: ProfileStatus |
| `497b30e0-c4be-4bca-8a38-cc74e84cd4ce` | `c43b872a-86ad-49c4-b0e1-f13b0a5e77a5` | `shot_control` | write, read, notify | write: `{"command":"start"}` or `{"command":"stop"}`; read/notify: ControlStatus |
| `497b30e0-c4be-4bca-8a38-cc74e84cd4ce` | `35124b97-6292-4c46-ae49-21171df21527` | `machine_configuration` | read, write, notify | read: machine config; write: `{"led": bool}` switches the onboard LED |

## Snapshot (`snapshot_state`)

Notified every 250 ms while brewing and every second while idle.

```json
{
  "pressure": 8.7, "boiler_temp": 93.25,
  "estimated_espresso_flow": 0.0, "estimated_weight": 12.4,
  "time": { "secs_since_epoch": 1766050000, "nanos_since_epoch": 0 },
  "elapsed_time_from_last_read": { "secs": 0, "nanos": 250000000 },
  "measured_flow": { "enter": 0.0, "exit": 0.0 },
  "espresso_flow": 0.0, "pressure_change_speed": 0.1, "pump_flow": 1.6,
  "shot_state": "brewing", "shot_time_s": 12.5
}
```

`shot_state` is `idle`, `brewing`, `finished` (profile done or stopped; waiting
for the brew switch to be off) or `aborted` (a sensor failed mid-shot; also
waits for the switch). `shot_time_s` is only present while brewing. A reading
that is NaN (e.g. a failed sensor) is sent as `null`.

`estimated_weight` (g) is integrated from the exit flow sensor since the shot
started. Until the flow sensors are wired it stays 0 on the real machine.

## Uploading a profile (`shot_profile`)

A characteristic value is at most 512 bytes and profiles are often bigger
(the "Preinfusion + decline" preset is 644 bytes), so the app sends the
compact profile JSON in **chunks**, one write (with response) per chunk:

```text
byte 0     flags: 0x01 = first chunk, 0x02 = last chunk
bytes 1..  up to 500 bytes of the JSON
```

- A profile that fits in 500 bytes is one write with flags `0x03`.
- Otherwise: first chunk `0x01`, middle chunks `0x00`, last chunk `0x02`.
- A new first chunk discards any half-received upload.
- Maximum message size: 3072 bytes.

Reference implementation: `encode_chunks` / `ChunkAssembler` in
`core/src/ble_protocol.rs`.

After the last chunk the firmware validates the profile, makes it the profile
for the **next** shot (never the running one), saves it to flash, and notifies
a **ProfileStatus**:

```json
{"ok": true, "active": "Preinfusion + decline"}
{"ok": false, "active": "Classic 9 bar", "error": "phase 2: target must be 0-12 bar"}
{"ok": true, "active": "My profile", "error": "active, but not saved: ..."}
```

`active` is always the profile the next shot will run. Reading the
characteristic returns the latest status.

## Starting and stopping a shot (`shot_control`)

Write `{"command":"start"}` or `{"command":"stop"}` (one write, with
response). The machine applies it before its next control tick (within
250 ms) and notifies a **ControlStatus**:

```json
{"ok": true, "state": "brewing"}
{"ok": false, "state": "brewing", "error": "a shot is already running"}
{"ok": false, "state": "finished", "error": "the brew switch is still on: turn it off before starting from the app"}
```

The app and the brew switch work together:

| Situation | Result |
|---|---|
| Idle, app **start** | shot runs with the active profile; the switch can stay off |
| Shot started by the switch, app **stop** | stops; waits for the switch to be turned off before another shot |
| Shot started by the app, switch moved either way | stops (the hand on the machine wins) |
| Shot started by the app, app **stop** | stops; ready again at once |
| App **start** while brewing, or while the switch is still on after a shot | refused, with the reason |
| App **stop** when nothing is brewing | `ok`, nothing happens |

Every stop (and the profile ending) switches the pump off and releases the
three-way valve, venting the group.

## Profile JSON

Defined in `core/src/profile.rs` (`Profile`). Omitted optional fields take
their defaults.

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
| `target.start` | start value; omit to continue from the reading when the phase starts |
| `target.end` | value reached after `time_s` and held afterwards |
| `target.curve` | `instant`, `linear` (default), `ease_in`, `ease_out`, `ease_in_out` |
| `target.time_s` | transition time, s (0 = jump to `end`) |
| `restriction` | cap on the other quantity: max ml/s in a pressure phase, max bar in a flow phase; 0 = none |
| `stop.*` | phase ends when **any** is met: `time_s` (in phase), `pressure_above`, `pressure_below`, `flow_above`, `flow_below`, `weight` (g since shot start), `water_pumped_ml` (in phase) |
| `stop` (top level) | whole shot ends at `time_s` or `weight`, whichever first |

Limits checked by the firmware: pressure 0–12 bar, flow 0–10 ml/s,
transition 0–600 s, all numbers finite and non-negative. Every phase except
the last needs at least one stop condition.

The brew switch still starts and stops the shot. When the profile finishes the
pump switches off, the three-way valve is released (venting the group to the
drip tray) and the machine waits for the switch to be turned off. Only the shot
controller moves the valve; no BLE message can.
