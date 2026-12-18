# Documentation

Annita Control adds pressure and flow profiling to a single-boiler espresso
machine (a Lelit Anita): an ESP32 running Rust firmware drives the pump and the
three-way valve, and a tablet app talks to it over Bluetooth LE. A simulator
runs the same control code against a modelled machine.

| Document | What it covers |
|---|---|
| [Disclaimer](disclaimer.md) | Read this first: everything you do is at your own risk |
| [Architecture](architecture.md) | How the code is organised: the crates, the control loop, the shot states |
| [Hardware](hardware.md) | Wiring, pin map, what each part does, sensor calibration |
| [Bill of materials](bill-of-materials.md) | The parts to buy, and what the machine already has |
| [Pump control](pump-control.md) | Pulse skipping, the pump model, pressure and flow control |
| [Profiles](profiles.md) | Profile format, how phases run, the presets, validation rules |
| [Bluetooth protocol](ble-protocol.md) | Characteristics, chunked profile uploads, start/stop, snapshots |
| [Simulator](simulator.md) | Desktop and browser simulator, its HTTP API, what the model covers |
| [Development](development.md) | Toolchains, building, flashing, tests, the website |

The tablet app is in its own repository,
[controls_app](https://github.com/gustojvalle/controls_app) (Flutter). It
speaks the protocol in [ble-protocol.md](ble-protocol.md), and in dev mode it
connects to the simulator instead of the machine.

![How the parts fit together](diagrams/system.svg)

## Status

The control logic, the protocol and the app have tests and run against the
simulator. The hardware side has not yet run on a machine. Still to do:

- First run on the machine: pump click rate and flow at fixed power.
- Calibrate the pressure sensor ([hardware.md](hardware.md#pressure-sensor)).
- Wire the flow sensors. Until then, weight-based stops never fire on the
  machine.
- Boiler temperature control. For now the machine's own thermostat regulates.
- Check the polarity of the valve driver ([hardware.md](hardware.md#three-way-valve)).
