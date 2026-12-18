# Architecture

## Crates

| Folder | Crate | Runs on | What it is |
|---|---|---|---|
| [`core/`](../core) | `annita-core` | ESP32, computer, browser | All the control logic, with no hardware dependencies |
| [`src/`](../src) | `esp-wifi-standard` | ESP32 | The firmware: drivers, Bluetooth, flash storage, main loop |
| [`simulator/`](../simulator) | `annita-sim` | computer | A modelled machine plus an HTTP server and UI |
| [`simulator/wasm/`](../simulator/wasm) | `annita-sim-wasm` | browser | The simulator compiled to WebAssembly for the website |
| [`site/`](../site) | — | — | The website (static files) |

The firmware and the simulator are two different ways of plugging hardware into
the same `annita-core`. Nothing in `core` knows which one it is talking to.
The tablet app is a separate repository,
[controls_app](https://github.com/gustojvalle/controls_app).

![How the parts fit together](diagrams/system.svg)

## The hardware boundary: `MachineIo`

The control logic only reaches the machine through one trait,
[`core/src/io.rs`](../core/src/io.rs):

```rust
pub trait MachineIo {
    fn read_pressure(&mut self) -> Result<f32>;      // bar
    fn read_boiler_temp(&mut self) -> Result<f32>;   // °C
    fn read_flow(&mut self) -> Result<Flow>;         // ml/s in and out
    fn brew_switch(&mut self) -> bool;
    fn set_pump_power(&mut self, power: u8);         // 0..=100
    fn set_valve(&mut self, open: bool);             // true: water to the group
    fn pump_clicks_per_second(&mut self) -> i32;     // measured since last call
}
```

- **Firmware:** `BoardIo` in [`src/board_io.rs`](../src/board_io.rs) maps each
  call to a driver: the sensors in [`src/sensors/`](../src/sensors), the PSM
  pump driver in [`src/actuators/psm.rs`](../src/actuators/psm.rs) and the
  valve pin in [`src/board/board.rs`](../src/board/board.rs).
- **Simulator:** `Machine` in
  [`simulator/src/machine.rs`](../simulator/src/machine.rs) implements the same
  trait on top of a physics model.

## The control loop

The firmware's `main` ([`src/main.rs`](../src/main.rs)) sets up the board, loads
the saved profile from flash and starts Bluetooth. It then loops every
`TICK_PERIOD` (250 ms):

1. Apply any profile upload that arrived over Bluetooth.
2. Apply any start/stop command from the app.
3. `Controller::tick`: read the brew switch, run one control step, and return a
   snapshot when one should be published.
4. Notify the snapshot on the `snapshot_state` characteristic.

![The main loop and the Bluetooth thread](diagrams/control-loop.svg)

The Bluetooth callbacks run on another thread. They never touch the controller;
they only queue the bytes they receive, and the main loop picks them up between
ticks. This keeps the controller single-threaded and keeps Bluetooth responsive
during a shot.

250 ms is the floor because of the MAX6675 thermocouple chip: reading it more
often restarts its conversion, and the temperature stops updating.

## One control step while brewing

`Controller::brew_step` in [`core/src/shot.rs`](../core/src/shot.rs):

1. Read the sensors into an `EspressoStateSnapshot`
   ([`core/src/snapshot.rs`](../core/src/snapshot.rs)). This includes
   pressure, temperature and flow, plus the pump flow worked out from the
   measured click rate and the pump model. A failed sensor read aborts the shot.
2. Add up the weight in the cup (from the exit flow) and the water pumped.
3. Ask the `ProfileRunner` ([`core/src/profile.rs`](../core/src/profile.rs))
   for the current setpoint: a pressure or a flow target, plus a limit on the
   other quantity. When the profile is done, the shot ends.
4. Turn the setpoint into a pump power with the pressure or flow controller
   ([`core/src/pump.rs`](../core/src/pump.rs), see
   [pump-control.md](pump-control.md)).
5. Set the pump, and publish the snapshot.

## Shot states

![Shot states](diagrams/shot-states.svg)

| State | Meaning | Leaves when |
|---|---|---|
| `idle` | Nothing brewing; a snapshot is published every second | The brew switch turns on, or the app sends start |
| `brewing` | The profile is running; a snapshot is published every tick | The shot is stopped, the profile ends, or a sensor fails |
| `finished` | Stopped or done while the brew switch is still on | The switch turns off |
| `aborted` | A sensor failed mid-shot | The switch turns off |

Every way out of `brewing` switches the pump off and releases the three-way
valve, which vents the group to the drip tray. The controller is the only code
that moves the valve.

A shot can start from the brew switch or from the app. The rules for mixing the
two are in [ble-protocol.md](ble-protocol.md#starting-and-stopping-a-shot-shot_control).
In short, a hand on the machine always wins.

## Bluetooth protocol code

[`core/src/ble_protocol.rs`](../core/src/ble_protocol.rs) holds everything
about the protocol that isn't the radio:

- chunk reassembly for profile uploads (`ChunkAssembler`)
- parsing and validating profiles and commands
- the status replies (`ProfileStatus`, `ControlStatus`)

The firmware and the simulator both call the same `apply_profile_upload` and
`apply_shot_command`, so they behave identically.

## Profile storage

[`src/storage.rs`](../src/storage.rs) keeps the active profile in NVS flash,
under the namespace `annita` and the key `profile`. On boot the firmware loads
it, falling back to "Classic 9 bar" if it is missing or no longer valid. If
flash storage fails to start, uploads still work until the next reboot, and the
upload status says the profile wasn't saved.

## Time

[`core/src/clock.rs`](../core/src/clock.rs) re-exports `Instant` and
`SystemTime`: from `std` on the ESP32 and on a computer, and from `web-time` in
the browser, where the `std` clock panics.
