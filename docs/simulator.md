# Simulator

The simulator runs the firmware's control code, `annita-core` unchanged,
against a modelled espresso machine. You can pull shots, change the grind and
the profile, and break sensors, all without hardware.

It runs in two places:

- **On your computer** (`simulator/`): a program with a web UI, which also
  stands in for the machine when the app is in dev mode.
- **In the browser** (`simulator/wasm/`): the same simulator compiled to
  WebAssembly, on the project website. Nothing is sent anywhere.

## Running it

```bash
cd simulator
cargo run            # UI at http://localhost:8080 (PORT=9000 cargo run to change the port)
cargo test           # model and controller tests
```

## The UI

- **Brew switch:** stays on until you switch it off, like the machine's.
- **Grind:** sets the puck resistance. Watch the pressure, the flow and the cup
  fill.
- **Profile:** choose a preset, use the simple pressure and flow-limit sliders,
  or paste a profile as JSON. The chart draws the target as a dashed line, and
  the header shows the active phase.
- **Faults:** disconnect the thermocouple or the pressure sensor, or remove
  the zero-cross signal.
- **Firmware log**, and the exact JSON the app would receive over Bluetooth.

## What the model covers

[`simulator/src/machine.rs`](../simulator/src/machine.rs) implements
`MachineIo` (see [architecture.md](architecture.md#the-hardware-boundary-machineio))
on top of a physics model that steps every 10 ms. The controller runs on every
25th step, which is the firmware's 250 ms.

| Part | How it's modelled |
|---|---|
| Pump | One stroke per 50 Hz mains cycle, chosen by the same pulse-skip accumulator as the PSM driver, with the volume per stroke from the [pump model](pump-control.md#the-pump-model) |
| Basket | 20 ml of headspace fills before pressure builds; the system flexes 1 ml per bar |
| Puck | Resistance from 1 (coarse) to 15 (fine) bar per ml/s, falling by up to 35 % as water passes |
| Over-pressure valve | Opens at 11 bar |
| Boiler | 1000 W element switched by the machine's thermostat (92–96 °C), cooled by the incoming water and the room |
| Sensors | Pressure noise of ±0.03 bar, 0.25 °C thermocouple steps, the placeholder pressure calibration |

The numbers are believable, not measured on an Anita. They are constants at
the top of the file, so you can adjust them as you learn the real machine.

The simulator can't check the ESP32 drivers themselves: interrupts, SPI, the
ADC and the Bluetooth stack. Those need the board.

## HTTP API

The UI uses these endpoints, and you can call them too:

| Request | Does |
|---|---|
| `GET /api/state` | Everything the UI draws, as JSON |
| `POST /api/control` | JSON with any of the fields below |

| Field | Effect |
|---|---|
| `brew_switch` | `true` / `false` |
| `grind` | 0 (coarse) to 1 (fine) |
| `fault_thermocouple`, `fault_pressure_sensor`, `fault_no_zero_cross` | `true` breaks that part |
| `boiler_temp` | Sets the boiler temperature, e.g. 22 for a cold start |
| `new_shot` | Empties the cup and clears the chart |
| `target_pressure`, `flow_restriction` | Edit the one-phase "Simple" profile (bar, ml/s; 0 means no limit) |
| `preset` | A preset's name |
| `profile` | A full profile as JSON (see [profiles.md](profiles.md)) |

## The app's dev mode

The simulator also emulates the firmware's Bluetooth characteristics over
HTTP. The names, UUIDs, payloads and chunked uploads are the same as on the
machine (see [ble-protocol.md](ble-protocol.md)). `<id>` is a characteristic's
name or UUID:

| Bluetooth | Simulator |
|---|---|
| List the characteristics | `GET /ble` |
| Read | `GET /ble/<id>` |
| Write (with response, at most 512 bytes) | `POST /ble/<id>`, with the raw bytes as the body |
| Subscribe to notifications | `GET /ble/<id>/notify`: Server-Sent Events, one `data:` line each |

The app ([controls_app](https://github.com/gustojvalle/controls_app)) needs the
simulator's address:

| Where the app runs | Address |
|---|---|
| macOS desktop | `http://localhost:8080` |
| Android emulator | `http://10.0.2.2:8080` |
| A real tablet | Start the simulator with `cargo run -- --lan` and use the computer's IP address |

`--lan` opens the simulator to the whole network with no password, so only use
it on a network you trust.

## The browser build

[`simulator/wasm/`](../simulator/wasm) wraps the simulator's `World` for
JavaScript with `wasm-bindgen`: `advance(ms)`, `state()`, `control(json)`,
`ble_write(name, bytes)` and `ble_read(name)`. The website's simulator page is
the desktop UI with this build in place of the HTTP server. See
[development.md](development.md#the-website) for building it.
