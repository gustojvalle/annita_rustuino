# Development

## Repositories

| Repository | Contents |
|---|---|
| This one | The firmware, `annita-core`, the simulator, the docs and the website |
| [controls_app](https://github.com/gustojvalle/controls_app) | The tablet app (Flutter) |

The two are kept separate. They share the Bluetooth protocol
([ble-protocol.md](ble-protocol.md)), and the app's tests check its profile
handling against presets exported from `annita-core`.

## Layout

```text
core/             annita-core: control logic, pump model, profiles, protocol (tested on a computer)
src/              firmware for the ESP32
  main.rs           start-up, Bluetooth, main loop
  board/board.rs    pins, SPI, ADC, Bluetooth helpers
  board_io.rs       MachineIo for the real board
  actuators/psm.rs  pulse-skipping pump driver
  sensors/          pressure, temperature, flow
  storage.rs        active profile in NVS flash
simulator/        desktop simulator and its web UI
  wasm/             the simulator for the browser
site/             the website (generated pages are committed)
  docgen/           turns docs/*.md into website pages
docs/             these documents
```

## Toolchains

The crates don't all build with the same Rust:

| Crate | Toolchain | Target |
|---|---|---|
| Firmware (root) | `esp` (Espressif's Rust fork) | `xtensa-esp32-espidf` |
| `core`, `simulator`, `site/docgen` | stable | Your computer |
| `simulator/wasm` | stable | `wasm32-unknown-unknown` |

Each folder has a `rust-toolchain.toml` and a `.cargo/config.toml`, so plain
`cargo` commands pick the right toolchain and target.

The host crates name the Apple Silicon target (`aarch64-apple-darwin`),
because Cargo's config can't say "this computer". On another machine, change
`target` in that folder's `.cargo/config.toml`, or pass `--target`.

### Firmware setup

1. Install Espressif's toolchain with [espup](https://github.com/esp-rs/espup):
   `cargo install espup && espup install`, then load the environment file it
   writes.
2. Install the build helper and the flasher:
   `cargo install ldproxy espflash`.
3. The first build downloads and builds ESP-IDF v5.2.2 into `.embuild/`, which
   takes a while.

## Building and flashing the firmware

```bash
cargo build --release        # build
cargo run --release          # build, flash over USB and open the serial monitor
```

The runner is `espflash flash --monitor`. **Running `cargo test` in the root
folder also tries to flash the board.** The tests live in `core` and
`simulator`.

## Tests

```bash
cd core && cargo test         # controller, pump model, profiles, protocol
cd simulator && cargo test    # the model, and the controller against it
```

The app's tests are in its own repository. One of them runs against a live
simulator:
`flutter test --dart-define=LIVE_SIMULATOR=http://localhost:8080`.

## The website

`site/public/` is the website. Everything in it is generated and committed,
so the host only serves files.

| Page | Made from |
|---|---|
| `/` | `site/public/index.html`, written by hand |
| `/docs/…` | `docs/*.md` and `docs/diagrams/*.svg`, by `site/docgen` |
| `/simulator` | The desktop UI and the browser build, by `site/build.sh` |

To rebuild after changing the docs, the simulator or `core`:

```bash
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.130   # must match simulator/wasm/Cargo.toml
site/build.sh
```

To try it locally: `cd site/public && python3 -m http.server 8091`.

To deploy on Vercel, import the repository with the default settings and
skip any suggestion to set it up as multiple services. The `vercel.json` in
the repository root serves `site/public/` as a static site, with no install
or build step. (Setting **Root Directory** to `site` also works:
`site/vercel.json` does the same from there.) Rebuild the site and commit
`site/public/` before pushing: Vercel deploys what is committed.

## Writing docs

- One topic per file in `docs/`, with lowercase names joined by hyphens.
- Link other docs by their file name (`profiles.md#format`), and source files
  by their path from `docs/` (`../core/src/pump.rs`). Both work on GitHub and
  on the website.
- Diagrams are SVG files in `docs/diagrams/`, embedded as images. They are
  drawn by `site/art/diagrams.py`: edit it, then run
  `python3 site/art/diagrams.py docs/diagrams`.
- Re-run `site/build.sh` and commit `site/public/` with the change.
- The website's look lives in `site/public/assets/`: `pixel.css` (the
  theme), `pixel-font.js` (pixel headings) and `voxel-machine.js` (the 3D
  model on the home page). Pixel icons are drawn by `site/art/icons.py`:
  `python3 site/art/icons.py site/public/assets/icons`.
