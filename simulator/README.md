# Annita simulator

Runs the firmware's control logic (`../core`, the same code the ESP32 runs)
against a simulated espresso machine, with a browser UI.

```bash
cd simulator
cargo run            # then open http://localhost:8080  (PORT=9000 cargo run to change)
cargo test           # model + controller tests
```

Core logic tests: `cd core && cargo test`.

## What you can do in the UI

- Flip the **brew switch** (stays on until you switch it off, like the machine).
- Change the **grind** (puck resistance) and watch pressure, flow and the cup fill.
- Pick a **profile** (presets from `core/src/profile.rs`), use the simple
  pressure/flow-cap sliders, or paste a custom profile as JSON. The chart shows
  the target as a dashed line and the header shows the active phase.
- **Inject faults**: thermocouple disconnected, pressure sensor disconnected,
  no zero-cross signal.
- See the **firmware log** and the exact JSON the app would receive over BLE.

## What is simulated, and what isn't

Simulated (rough numbers, see constants at the top of `src/machine.rs`):
pump strokes via the same pulse-skip counter as the PSM driver, flow per stroke
from the Gaggiuino curve in `core/src/pump.rs`, basket fill, puck resistance and
erosion, OPV, boiler heating with the machine's own thermostat, sensor noise.

Not simulated: the ESP32 drivers themselves (interrupts, SPI, ADC, BLE stack).
Those still need testing on the board. Time runs in real time.

The `.cargo/config.toml` here pins the Apple Silicon target
(`aarch64-apple-darwin`); change it on other machines.
