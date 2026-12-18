# Annita Control

Pressure and flow profiling for a single-boiler espresso machine (a Lelit
Anita). An ESP32 running Rust firmware drives the vibratory pump and the
three-way valve, and a tablet app talks to it over Bluetooth LE. The pump
control follows [Gaggiuino](https://gaggiuino.github.io/).

> **Everything you do with this project is at your own risk.** It modifies a
> mains-powered machine that holds pressurised hot water. It is a hobby
> project, not a certified product, and the authors accept no liability for
> any damage or injury. Read the [disclaimer](docs/disclaimer.md) first.

- Shot profiles of up to 12 phases, each holding a pressure or a flow, with
  ramps, limits and stop conditions.
- Pulse-skipping pump control with a pump model that turns clicks into flow.
- Profiles uploaded from the app and kept in flash; start and stop from the
  app, with the machine's brew switch always in charge.
- A simulator that runs the same control code against a modelled machine, on
  a computer or in the browser.

## Repositories

| Repository | Contents |
|---|---|
| This one | Firmware, the shared control crate `annita-core`, the simulator, the docs and the website |
| [controls_app](https://github.com/gustojvalle/controls_app) | The tablet app (Flutter) |

## Documentation

Start at [docs/README.md](docs/README.md). The same pages are on the
project website, with the simulator.

| | |
|---|---|
| [Architecture](docs/architecture.md) | How the code is organised |
| [Hardware](docs/hardware.md) | Wiring, pins, calibration |
| [Bill of materials](docs/bill-of-materials.md) | The parts |
| [Pump control](docs/pump-control.md) | Pulse skipping and the pump model |
| [Profiles](docs/profiles.md) | The profile format |
| [Bluetooth protocol](docs/ble-protocol.md) | What the app and the firmware send |
| [Simulator](docs/simulator.md) | Testing without hardware |
| [Development](docs/development.md) | Building, flashing, tests |

## Quick start

```bash
cd core && cargo test          # control logic tests, on your computer
cd simulator && cargo run      # simulator at http://localhost:8080
cargo build --release          # firmware (needs the esp toolchain, see docs/development.md)
```

## Status

The control logic, the protocol and the app are tested in software and
against the simulator. The firmware hasn't run on the machine yet. Sensor
calibration, the flow sensors and boiler temperature control are still to do.
See [docs/README.md](docs/README.md#status).

## Credits

The pump driver, the pump model and the pressure and flow controllers follow
[Gaggiuino](https://github.com/Zer0-bit/gaggiuino) and the
[PSM library](https://github.com/banoz/PSM.Library) it uses.

Not affiliated with or endorsed by Lelit.

## Support

Annita Control is free and open source. If it's useful to you, you can
[buy me a coffee](https://buymeacoffee.com/gustojvallt).

## License

[MIT](LICENSE). The license's "as is" terms and the
[disclaimer](docs/disclaimer.md) both apply: you use this project at your own
risk.
