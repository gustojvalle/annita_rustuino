# Annita simulator

Runs the firmware's control logic (`../core`, the same code the ESP32 runs)
against a modelled espresso machine, with a web UI. It also stands in for the
machine when the tablet app is in dev mode.

```bash
cargo run            # UI at http://localhost:8080 (PORT=9000 cargo run to change)
cargo run -- --lan   # also reachable from other devices (no password; trusted networks only)
cargo test
```

`wasm/` builds the same simulator for the browser (the project website).

Full documentation: [docs/simulator.md](../docs/simulator.md).
