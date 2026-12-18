# ESP WiFi Standard — Build Baseline

**Generated**: 2026-04-22  
**Status**: ✅ Builds successfully (with warnings)  
**Build Time**: ~3 minutes (release mode)

---

## Compilation Status

### ✅ Successful Build
```
cargo build --release → Finished (exit code 0)
Total Warnings: 54
Total Errors: 0
```

### Build Command
```bash
cd esp-wifi-standard
cargo build --release
```

---

## Warnings Breakdown

### Unused Imports (18 warnings)
These can be safely removed:

| Import | File | Action |
|--------|------|--------|
| `bail` | src/main.rs:1 | Remove (never used) |
| `EspressoStateSnapshot` | src/main.rs:10 | Remove (commented code) |
| `sensors::temperature` | src/main.rs:11 | Remove (stubbed sensor) |
| `BLEServer` | src/board/board.rs:6 | Remove |
| `AnyIOPin`, `Gpio34`, `Gpio35`, `Gpio37`, `OutputPin` | src/board/board.rs:11 | Remove unused pins |
| `Peripheral` | src/board/board.rs:13 | Remove |
| `MODE_0` | src/board/board.rs:14 | Remove |
| `self`, `Spi`, `SPI1` | src/board/board.rs:16 | Remove |
| `ble_uuid128_t`, `ble_uuid_any_t` | src/board/board.rs:21 | Remove |
| `log::info` | src/board/board.rs:22 | Remove (uses ::log) |
| `serde_json::Map` | src/board/board.rs:25 | Remove |
| `ble_server` | src/board/board.rs:32 | Remove (unused function) |
| `std::format` | src/connectivity/bt.rs:2 | Remove |
| `espresso`, `BOARD`, `ESPRESSO_SYSTEM_STACK`, `MutexGuard`, `thread` | src/functional/espresso.rs | Remove unused |

**Action**: Run `cargo fix --bin esp-wifi-standard` to auto-remove safe ones

### Unused Functions (8 warnings)
These are intentionally defined but not called:

| Function | File | Purpose | Status |
|----------|------|---------|--------|
| `initialize()` | src/actuators/psm.rs:12 | PSM state init | ❌ Never called—should be called in Board::init() |
| `pump_init()` | src/actuators/pump.rs:36 | Dynamic pump config | ❌ Never called—would allow runtime tuning |
| `set_pump_full_on()` | src/actuators/pump.rs:88 | Emergency pump | ❌ Could be useful, keep |
| `set_pump_flow()` | src/actuators/pump.rs:124 | Flow-based control | ❌ Alternative pump control, unused |

**Action**: Document why each exists, call `initialize()` in Board::init()

### Unused Struct Fields (1 warning)
```
src/actuators/pump.rs:19
struct PumpConfig {
    flow_per_click_at_zero_bar: f32,     // ⚠️ Never read
    max_pump_clicks_per_second: i32,     // ⚠️ Never read
    fpc_multiplier: f32,                 // ⚠️ Never read
}
```

**Issue**: Config is created but fields are never accessed. Constants are used instead (lines 6-12).

**Action**: Either:
1. Use PumpConfig fields instead of module constants (better)
2. Remove fields and use constants only (current approach)

### Unused Struct (1 warning)
```
src/actuators/pump.rs:14
struct PumpState {
    clicks: u16,
}
```

**Status**: Defined but never constructed. Part of abandoned state tracking?

**Action**: Remove if not needed, or document intent

### Unused Constant (1 warning)
```
src/actuators/pump.rs:148
const TIM9: u32 = 9;
```

**Status**: Placeholder for timer register, never used

**Action**: Remove or document STM32 legacy code

### Unused Imports (Generic category - 25 more)
Various files have generic imports that aren't used. Safe to remove.

---

## Warning Summary by File

| File | Warning Count | Priority |
|------|---|----------|
| src/main.rs | 3 unused imports | Low |
| src/board/board.rs | 12 unused imports | Low |
| src/sensors/ | 0 warnings | ✅ Clean |
| src/actuators/pump.rs | 7 (functions + fields + const) | Medium |
| src/actuators/psm.rs | 1 (function) | Medium |
| src/functional/ | 5 unused imports | Low |
| src/connectivity/ | 1 unused import | Low |

---

## Breaking These Down

### 🟢 Safe to Remove (No Impact)
- Unused imports (18)
- Unused struct `PumpState` (1)
- Unused constant `TIM9` (1)

**Action**: Run `cargo fix` or manually delete

### 🟡 Should Address (Low Priority)
- `initialize()` not called → Should be integrated into Board::init()
- `pump_init()` not called → Document why it exists
- `PumpConfig` fields never read → Use them or remove them

**Action**: Add 20 min cleanup task

### 🔴 Requires Investigation
None—all warnings are benign (unused code, not logic errors)

---

## Test Infrastructure

### Current Status
❌ **No tests exist** for any module

### Recommended Test Setup

#### 1. Add Test Module Structure
```rust
// In src/lib.rs (need to create) or in each module

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pump_pressure_calculation() {
        // Test get_pump_pct()
    }
}
```

#### 2. Create Test Files
```
src/
├── lib.rs              (NEW) - Library version of code
└── tests/              (NEW) - Integration tests
    ├── pump_tests.rs
    ├── espresso_state_tests.rs
    └── pressure_tests.rs
```

#### 3. Test Framework
Use Rust's built-in `#[test]` macro (no external deps needed for basics)

#### 4. Priority Test Coverage

**High Value (Pure Functions)**:
- `pump.rs::get_pump_pct()` — test pressure control algorithm
- `pump.rs::get_pump_flow_per_click()` — test polynomial compensation
- `pump.rs::get_pump_flow()` — test CPS to mL/min conversion
- `espresso_state.rs::calculate_elapsed_time_from_last_snapshot()` — time math
- `espresso_state.rs::calculate_pressure_change_speed()` — pressure derivative

**Medium Value (Testable with Mocks)**:
- `board.rs::Board::init()` — verify initialization (mock GPIO)
- `psm.rs::calculate_cps()` — verify pulse counting
- `pressure.rs::convert_volt_to_pressure()` — verify formula

**Low Value (Requires Hardware)**:
- Sensor reads (need real ADC)
- GPIO control (need real pins)
- BLE initialization (need BLE stack)

---

## Continuous Integration

### Manual Testing Commands

```bash
# Build all
cargo build --release

# Run tests (when added)
cargo test

# Check for warnings
cargo clippy

# Fix auto-fixable warnings
cargo fix --bin esp-wifi-standard --allow-dirty

# Format code
cargo fmt
```

### Recommended CI Chain
1. `cargo build --release` — must pass
2. `cargo test` — once tests added
3. `cargo clippy` — warn on issues (but don't fail)
4. Size check — ensure binary < flash limit

---

## Known Issues to Ignore

These warnings are expected and don't indicate bugs:

1. **Unused `initialize()` in psm.rs** — Part of API, should be called
2. **PumpConfig fields** — Constants used instead (design choice)
3. **Commented code** — Temporary development remnants
4. **Dead imports** — Easy to clean up

---

## Before/After Metric

### Current Baseline
```
Warnings: 54
Errors: 0
Build time: 3m 10s
Lines of warnings: ~100
```

### Target After Cleanup
```
Warnings: 0
Errors: 0
Build time: ~3m (same)
Lines of warnings: 0
```

---

## Action Items

| Priority | Task | Est. Time |
|----------|------|-----------|
| Low | Remove unused imports | 10 min |
| Low | Remove PumpState struct | 5 min |
| Low | Remove TIM9 constant | 5 min |
| Medium | Document pump_init() | 10 min |
| Medium | Document set_pump_full_on() | 5 min |
| Medium | Call initialize() in Board::init() | 15 min |
| High | Set up test infrastructure | 30 min |
| High | Write first unit tests | 1-2 hours |

---

## Files to Reference

- **CODEBASE_MAP.md** — What code is implemented, stubbed, unused
- **CODE_ANALYSIS.md** — 20 identified issues
- **GAMEPLAN.md** — Fix roadmap with 15 tasks
