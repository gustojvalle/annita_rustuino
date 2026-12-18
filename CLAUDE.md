# Notes for coding agents

Read [README.md](README.md) and [docs/README.md](docs/README.md) first.
[docs/architecture.md](docs/architecture.md) explains the code layout.

## Build and test

| Folder | Command | Notes |
|---|---|---|
| `core/` | `cargo test` | Control logic; runs on the computer |
| `simulator/` | `cargo test`, `cargo run` | Desktop simulator on :8080 |
| root | `cargo build --release` | ESP32 firmware, `esp` toolchain |
| `site/` | `./build.sh` | Website: wasm simulator + docs; needs wasm-bindgen 0.2.130 |

- **Never run `cargo test` or `cargo run` in the root folder** unless you mean
  to flash a board: the runner is `espflash flash --monitor`.
- Host crates pin `aarch64-apple-darwin` in their `.cargo/config.toml`.

## Rules of the codebase

- Control logic goes in `core` and talks to hardware only through
  `MachineIo`. The firmware and the simulator must behave the same.
- Only the shot controller moves the three-way valve.
- The Bluetooth protocol is shared with the separate
  [controls_app](https://github.com/gustojvalle/controls_app) repository.
  Changing it means updating `docs/ble-protocol.md` and the app.
- Docs live in `docs/` and are rendered onto the website by `site/docgen`.
  After changing docs, run `site/build.sh` and commit `site/public/`.
