# ESP WiFi Standard — Project Documentation

## Project Context

**Status**: Work in Progress (WIP)  
**Last Updated**: 2026-04-22  
**Lead**: gustojvalle  
**Email**: gustojvalle@gmail.com

### What This Is
Embedded firmware for controlling a **Lelit Anitta espresso machine** via ESP32. Manages:
- Boiler heating (PID controlled)
- Pump pressure/flow regulation
- Three-way solenoid valve
- Temperature sensors (boiler, group head)
- Pressure sensor (group head)
- Flow sensors (group head water in/out)
- BLE communication to mobile app (Android tablet UI)

### Inspiration
Heavily inspired by **Gaggiuino** (https://gaggiuino.github.io/#/) — similar architecture for pump flow calculations.

---

## Key Files & Architecture

| File | Purpose |
|------|---------|
| `src/main.rs` | Entry point: board init, BLE setup, loop calling `Controller::tick` every 250 ms |
| `core/` | `annita-core`: hardware-independent logic (pump curve, shot controller, snapshots, conversions). Tests run on the Mac: `cd core && cargo test` |
| `simulator/` | Desktop simulator + browser UI running `annita-core` against a simulated machine: `cd simulator && cargo run` |
| `src/board_io.rs` | Implements `annita_core::io::MachineIo` for the real board |
| `src/board/board.rs` | Hardware abstraction: GPIO, SPI, BLE initialization |
| `src/sensors/` | Temperature, pressure, flow reading (some unimplemented) |
| `src/actuators/` | Pump, boiler, three-way valve, PSM (zero-crossing) |
| `src/functional/` | Espresso shot logic, state snapshots, pressure profiles |
| `src/connectivity/bt.rs` | BLE GATT server setup |
| `docs/CODE_ANALYSIS.md` | Detailed code review with 20 identified issues |
| `docs/GAMEPLAN.md` | 15-task roadmap organized into 4 phases |
| `docs/INDEX.md` | Documentation index and organization guide |

---

## Global State
All managed via `OnceCell` (or unsafe static in PSM—see issues):
```
BOARD → Hardware abstraction (GPIO, ADC, BLE, etc.)
ESPRESSO_SYSTEM_STACK → Vec of sensor snapshots during shot
MACHINE_CONFIG → User settings (temp setpoint, pump params)
ESPRESSO_CONFIG → Shot profile config
```

---

## Current Issues Summary

### 🔴 Critical (Blocking)
1. **Sensor stubs** return 0.0 (temperature, flow) — espresso impossible
2. **Unsafe global state** in PSM module — data race risk
3. **Unwrap() panics** throughout — device crashes on errors
4. **Pressure calibration** formula wrong — incorrect espresso parameters

### 🟠 Major (Important)
5. **Blocking main loop** during espresso — BLE unresponsive for 10+ seconds
6. **Boiler control incomplete** — commented out, GPIO18 failing
7. **Three-way valve** empty file — no implementation
8. **Stack trimming logic** wrong — removes newest instead of oldest
9. **BLE code duplication** — two implementations, one unused

### 🟡 Minor (Nice to have)
10. Dead code, debug logs, unused imports
11. No config persistence
12. Button state tracking inconsistent

**Full details**: See `docs/CODE_ANALYSIS.md`

---

## Implementation Roadmap

**4 Phases, 40-60 hours, 3-4 weeks estimated**

### Phase 1: Foundation (12-16h) — CURRENT PRIORITY
- [ ] #1: Fix unsafe PSM state (2-3h)
- [ ] #2: Replace unwrap() calls (4-6h)
- [ ] #5: Fix pressure calibration (3-4h) ⚠️ *Needs datasheet*
- [ ] #3: Temperature sensor (3-4h) ⚠️ *Needs datasheet*
- [ ] #4: Flow sensor (2-3h) ⚠️ *Needs datasheet*

**Blocker**: Need sensor datasheets (temperature, pressure, flow)

### Phase 2: Features (10-14h)
- [ ] #6: Boiler heating (blocked by #3)
- [ ] #7: Three-way valve
- [ ] #9: Refactor main loop (blocked by #1, #2)
- [ ] #12: Calibrate pump (blocked by #5)

### Phase 3: Polish (6-10h)
- [ ] #10: Consolidate BLE
- [ ] #13: Code cleanup
- [ ] #11: Config persistence

### Phase 4: Validation (8-12h)
- [ ] #15: Stress testing (blocked by all)

**Full details**: See `docs/GAMEPLAN.md`

---

## Development Setup

### Dependencies
```toml
esp-idf-svc = "0.49.1"          # ESP32 IDF bindings
esp-idf-hal = "0.44.1"          # Hardware abstraction
esp32-nimble = "0.7.0"          # BLE stack
rbd_dimmer = "0.2.0"            # Zero-crossing detection
max6675-hal = "1.0.0"           # Temperature sensor SPI
serde/serde_json = "1.0"        # JSON serialization
```

### Building
```bash
cargo build --release
# Or with ESP-IDF config
cargo build --features="esp-idf-svc/native"
```

### Environment
- Rust 1.77+
- ESP-IDF toolchain configured
- ESP32 board (WROOM or equivalent)

---

## Hardware Mapping

| Function | GPIO | Peripheral | Notes |
|----------|------|-----------|-------|
| Onboard LED | 2 | Output | Status indicator |
| Button (brew) | 25 | Input | Polled, pull-down |
| Pump PSM | 33 | Input (zero-cross) | Dimmer zero-crossing |
| Pump control | 23 | Output (D0) | PSM phase control |
| Boiler | 18 | Output | Relay/SSR (currently broken) |
| Three-way valve | 19 | Output | Solenoid valve |
| Temperature 1 | 20 | Input (ADC?) | SPI via Max6675 |
| Temperature 2 | 21 | Input (ADC?) | Unused currently |
| Pressure | 12 | ADC2 | ADC input |
| SPI (Temp) | 4,5,15 | SPI2 | Max6675 sensor |

---

## Next Steps (Immediate)

1. **Obtain sensor datasheets** for:
   - Temperature sensor on GPIO20/GPIO21
   - Pressure sensor on GPIO12
   - Flow sensors

2. **Start Phase 1 tasks**:
   - #1: Fix PSM unsafe state (no dependencies)
   - #2: Replace unwrap() calls (no dependencies)
   - Then #3, #4, #5 once you have datasheets

3. **Track progress** in task list (15 tasks total)

---

## Quick References

- **Code Analysis**: `./CODE_ANALYSIS.md` — 20 issues detailed
- **Gameplan**: `./GAMEPLAN.md` — execution roadmap
- **Gaggiuino Source**: https://github.com/Zer0-bit/gaggiuino
- **Task Tracker**: Use `/loop` or task list commands

---

## Team Notes

- **Inspired by Gaggiuino**: Many constants/algorithms borrowed; need validation for Anitta hardware
- **Early stage**: README mentions WIP, interface not finalized
- **Android tablet UI**: Planned for separate project (controls_app?)
- **BLE-first**: WiFi commented out; Android requires Bluetooth

---

## Related Projects (annita-control/)

| Directory | Purpose |
|-----------|---------|
| **annitta-firmware** | This firmware |
| controls_app | Flutter tablet UI (BLE client) |
| archive/ | Old experiments (nRF, Pico, esp-rs, old scanner app) |

---

## Contact & Feedback

Issues/Feedback: https://github.com/anthropics/claude-code/issues

For Claude: Use this file as context for all esp-wifi-standard sessions.
