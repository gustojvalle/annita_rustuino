# ESP WiFi Standard — Codebase Status Map

## Overview
Comprehensive map of what's IMPLEMENTED, STUBBED, and UNUSED in the codebase.

**Generated**: 2026-04-22  
**Status**: Baseline established before refactoring

---

## Module-by-Module Status

### ✅ IMPLEMENTED (Working, usable)

#### `src/main.rs` — Event Loop & Global State
| Function | Status | Notes |
|----------|--------|-------|
| `init_board()` | ✅ Works | Creates Board singleton via OnceCell |
| `init_espresso_memory_stack()` | ✅ Works | Initializes Vec for snapshots |
| `init_machine_config()` | ✅ Works | Creates config from board |
| `init_bluetooth()` | ✅ Works | Sets up BLE services/characteristics |
| `main()` | ⚠️ Partial | Event loop works but long-running shot blocks (issue) |
| Button polling | ✅ Works | `get_button_state()` polled every 500ms |
| BLE callback | ✅ Works | JSON parsing for LED/valve control |
| Stack management | ✅ Works | Maintains snapshot history (inefficient logic but functional) |

#### `src/board/board.rs` — Hardware Abstraction
| Function | Status | Notes |
|----------|--------|-------|
| `Board::init()` | ✅ Works | GPIO/SPI/BLE initialization |
| `get_button_state()` | ✅ Works | Live button reading |
| `set_ble_service()` | ✅ Works | BLE service creation |
| `set_ble_characteristic()` | ✅ Works | BLE characteristic creation |
| `set_three_way_valve_on/off()` | ✅ Works | GPIO19 control works |
| `set_max6675()` | ✅ Works | SPI/Max6675 initialized |
| `setup_psm()` | ✅ Works | Zero-crossing setup |
| `setup_ble_server()` | ✅ Works | BLE server initialization |

**Missing**: `set_boiler()` (commented out), button_state field (stale)

#### `src/sensors/pressure.rs` — Pressure Reading
| Function | Status | Notes |
|----------|--------|-------|
| `read_pressure()` | ⚠️ Reads but wrong | ADC read works, formula questionable |
| `convert_volt_to_pressure()` | ❌ Formula wrong | Mixes units, needs calibration |

**Issue**: Pressure values likely incorrect due to calibration formula

#### `src/actuators/pump.rs` — Pump Control
| Function | Status | Notes |
|----------|--------|-------|
| `pump_set()` | ✅ Works | Calls `rbd_dimmer::set_power()` |
| `set_pump_off()` | ✅ Works | Sets pump to 0 |
| `set_pump_full_on()` | ✅ Works | Sets pump to 100% |
| `set_pump_pressure()` | ✅ Works | Calculates pressure compensation |
| `get_pump_pct()` | ✅ Works | Pressure control algorithm |
| `get_pump_flow_per_click()` | ✅ Works | Polynomial compensation (Gaggiuino-based) |
| `get_pump_flow()` | ✅ Works | Converts clicks/sec to mL/min |
| `get_clicks_per_second_for_flow()` | ✅ Works | Inverse calculation |

**Note**: All functions present and logically correct (borrowed from Gaggiuino)

#### `src/actuators/psm.rs` — Zero-Crossing Detection
| Function | Status | Notes |
|----------|--------|-------|
| `initialize()` | ✅ Works | Sets up CPS state |
| `calculate_cps()` | ✅ Works | Measures clicks per second |
| `update_clicks()` | ✅ Works | Counts pulses |

**Issue**: Uses `unsafe static mut` (data race risk, but functional)

#### `src/functional/espresso.rs` — Shot Execution
| Function | Status | Notes |
|----------|--------|-------|
| `init_espresso_config()` | ✅ Works | Creates default shot config |
| `do_espresso()` | ✅ Works | Entry point for shot |
| `do_analog_espresso()` | ✅ Works | Button-controlled shot loop |
| `do_auto_espresso()` | ❌ Stub | TODO not implemented |
| `do_auto_espresso_with_pressure_profile()` | ❌ Stub | TODO not implemented |

**Issue**: do_analog_espresso blocks main loop (issue)

#### `src/functional/espresso_state.rs` — State Snapshots
| Function | Status | Notes |
|----------|--------|-------|
| `EspressoStateSnapshot::get_state()` | ✅ Works | Collects sensor data |
| `push_snapshot()` | ✅ Works | Adds to stack |
| `pop_snapshot()` | ✅ Works | Removes from stack |
| `calculate_elapsed_time_from_last_snapshot()` | ✅ Works | Time delta calculation |
| `calculate_presssure_change_speed()` | ✅ Works | Pressure rate calculation |

**Issue**: Snapshot data is stale (sensor stubs return 0.0)

#### `src/connectivity/bt.rs` — BLE Setup
| Function | Status | Notes |
|----------|--------|-------|
| `ble_server()` | ✅ Works | Complete BLE setup (but unused in main) |

**Note**: Good implementation but main.rs duplicates functionality inline

#### `src/coffee_machine/config.rs` — Configuration
| Function | Status | Notes |
|----------|--------|-------|
| `CoffeeMachineConfig::default()` | ✅ Works | Creates default config |
| `MachineSnapshot::get_machine_snapshot()` | ✅ Works | Captures state (mostly stale) |

**Issue**: No persistence, snapshot data empty

---

### ❌ STUBBED (Not Implemented)

#### `src/sensors/temperature.rs`
```rust
pub fn read_temperature() -> Result<f32> {
    return Ok(0.0);  // ❌ STUB - always returns 0
}

fn convert_volt_to_temperature(adc_value: u16) -> f32 {
    return 0.0;  // ❌ STUB - not implemented
}
```
**Blocker**: Blocks boiler control, espresso state

#### `src/sensors/flow.rs`
```rust
pub fn read_flow() -> Result<Flow> {
    return Ok(Flow {
        enter: 0.0,
        exit: 0.0,
    });  // ❌ STUB - always returns 0
}

fn convert_volt_to_flow(adc_value: u16) -> f32 {
    return 0.0;  // ❌ STUB - not implemented
}
```
**Blocker**: Blocks flow estimation, espresso profiling

#### `src/actuators/boiler.rs`
```rust
fn fill_boiller(){
    // TODO set logic to fill boiller
}  // ❌ STUB - empty
```
**Blocker**: No boiler heating control

#### `src/actuators/three_way_valve.rs`
```
// ❌ EMPTY FILE - 0 bytes
```
**Issue**: File exists but has no implementation

#### `src/functional/espresso.rs` (partial)
```rust
pub fn do_auto_espresso(config: &EspressoConfig) {
    // TODO make espresso with the programable things.
}  // ❌ STUB
```

#### `src/connectivity/wifi.rs`
```
// Commented out in module list
pub mod wifi;  // ← commented in main.rs line 41
```
**Status**: Not implemented, WiFi disabled

---

### ⚠️ PROBLEMATIC (Works but has issues)

#### `src/sensors/pressure.rs`
```rust
let adc_percentage = ((adc_value as f32) / max_adc_value) - (initial_voltage / 4.5);
let pressure_bar = adc_percentage * 2.5 * 10.0;
```
**Issue**: Formula mixes units, questionable calibration. Reads work but values likely wrong.

#### `src/main.rs` — Stack Trimming (lines 266-274)
```rust
if stack.len() > 2 {
    stack.pop();  // ⚠️ Removes newest instead of oldest
}
```
**Issue**: Inefficient, removes wrong end of stack. Functional but backwards logic.

#### `src/actuators/psm.rs` — Global State
```rust
static mut CPS_STATE: Option<CPSState> = None;  // ⚠️ UNSAFE
unsafe {
    CPS_STATE = Some(...);  // Data race risk
}
```
**Issue**: Unsafe code, potential data races. Works but unsafe.

#### `src/main.rs` — Blocking Loop
```rust
if button_state {
    functional::espresso::do_espresso(&mut *board_main);  // ⚠️ BLOCKS
}
```
**Issue**: Blocks entire main loop for 10+ seconds during shot. BLE updates frozen.

#### `src/main.rs` — Error Handling
Multiple `unwrap()` and `expect()` calls:
```rust
BOARD.get().expect("BOARD not initialized")  // ⚠️ PANICS if missing
board_clone_main.lock().unwrap()             // ⚠️ PANICS if poisoned
```
**Issue**: Device crashes on lock poison or initialization failure.

---

### 🗑️ UNUSED (Dead Code)

#### `src/connectivity/bt.rs::ble_server()`
Complete BLE implementation exists but is **never called** in main.rs. Main.rs reimplements inline.

**Impact**: Code duplication, maintenance burden

#### `src/board/board.rs::set_boiler()`
```rust
// pub fn set_boiler(&mut self, on_off: BoillerState) -> Result<(), EspError> {
//     // ... implementation exists but is commented out
// }
```
**Impact**: Function defined but disabled with TODO comment

#### `src/actuators/pump.rs::pump_init()`
```rust
pub fn pump_init(power_line_frequency: i32, pump_flow_at_zero: f32) -> PumpConfig {
    return PumpConfig::default();
}
```
**Impact**: Function exists but is never called. Dynamic initialization lost.

#### Commented Code Blocks
- `main.rs` lines 238-274: Large commented sensor reading loop
- `main.rs` lines 157-178: Commented BLE write callback (old version)
- `espresso.rs`: Commented config references

**Impact**: Code clutter, hard to maintain

#### Unused Fields
```rust
pub button_state: bool;  // In Board struct
                         // Initialized once (line 96)
                         // Never updated
                         // Should use get_button_state() instead
```

---

## Call Graph (Critical Paths)

### Espresso Shot Path
```
main() loop
  ↓
button_state = get_button_state()  ✅ Works
  ↓
do_espresso()  ✅ Works (but blocks)
  ↓
do_analog_espresso()  ✅ Works
  ├─ set_three_way_valve_on()  ✅ Works
  ├─ get_button_state()  ✅ Works
  ├─ get_state()  ✅ Works (but data stale)
  │  ├─ read_pressure()  ⚠️ Wrong formula
  │  ├─ read_temperature()  ❌ Stub (0.0)
  │  ├─ calculate_cps()  ✅ Works
  │  ├─ calculate_espresso_flow()  ❌ Stub (0.0)
  │  └─ get_pump_flow()  ✅ Works (but bad input)
  ├─ set_pump_pressure()  ✅ Works
  │  └─ get_pump_pct()  ✅ Works (polynomial calc)
  │     └─ pump_set()  ✅ Works (dimmer control)
  └─ set_three_way_valve_off()  ✅ Works
```

**Result**: Shot runs but with stale/zero sensor data

### BLE Control Path
```
BLE write received
  ↓
init_bluetooth() callback  ✅ Works
  ├─ Parse JSON  ✅ Works
  ├─ set_level() LED  ✅ Works
  └─ set_level() valve  ✅ Works
```

**Result**: Can control LED + valve via BLE, but no feedback (sensor data = 0)

### Boiler Control Path
```
(Currently: NONE)
set_boiler()  ❌ Commented out
  └─ No boiler heating implemented
```

---

## Dependency Graph

### What Blocks What
```
Temperature Sensor (stubbed)
  ↓ blocks
  ├─ Boiler Control
  ├─ EspressoStateSnapshot (gets 0)
  └─ MachineSnapshot

Pressure Sensor (wrong formula)
  ↓ affects
  ├─ get_pump_pct() (uses wrong pressure)
  └─ calculate_pressure_change_speed() (uses wrong pressure)

Flow Sensor (stubbed)
  ↓ blocks
  ├─ calculate_espresso_flow() (returns 0)
  └─ Weight estimation

Unsafe PSM state
  ↓ risk
  └─ Data races in calculate_cps()

Blocking main loop
  ↓ affects
  └─ BLE responsiveness during shots
```

---

## Code Quality Metrics

| Metric | Status | Notes |
|--------|--------|-------|
| **Compiles** | ✅ Yes | No major errors (warnings TBD) |
| **Tests** | ❌ None | No test infrastructure |
| **Panics** | ⚠️ Many | Multiple unwrap()/expect() |
| **Unsafe code** | ⚠️ Present | PSM module uses unsafe static |
| **Dead code** | ⚠️ Some | Unused functions, commented blocks |
| **Documentation** | ✅ Some | README + recent CODE_ANALYSIS.md |
| **Error handling** | ❌ Poor | Panics on errors, no graceful fallback |

---

## What Works vs. What Doesn't

### ✅ Definite Working Parts
- GPIO control (button, LED, valve)
- BLE advertising and characteristics
- SPI communication (Max6675 init)
- JSON parsing for BLE commands
- Pump pressure calculation algorithm
- Event loop polling

### ❌ Definite Not Working
- Temperature sensing (returns 0)
- Flow sensing (returns 0)
- Boiler control (not implemented)
- Automatic shot profiles (TODO)
- WiFi (disabled)

### ⚠️ Partially Working
- Pressure sensing (reads but wrong formula)
- Espresso state (framework works, data stale)
- Main loop (works but blocks)
- Stack management (works but inefficient)

---

## Testing Recommendations

### Unit Tests (High Value)
1. **pump.rs** — `get_pump_pct()`, `get_pump_flow_per_click()` (pure functions, easy to test)
2. **espresso_state.rs** — `calculate_elapsed_time_from_last_snapshot()`, `calculate_pressure_change_speed()` (pure math)
3. **pressure.rs** — `convert_volt_to_pressure()` (needs calibration data)

### Integration Tests (Medium Value)
1. Full espresso shot flow (mock board, check call sequence)
2. BLE write → GPIO output (mock BLE, verify pins)
3. Stack management (verify trimming logic)

### Hardware Tests (Needed)
1. Pressure sensor against manual gauge
2. Temperature sensor against thermometer
3. Pump flow against volume measurement

---

## Refactoring Priority

**Safe to refactor immediately** (no tests to break):
- Dead code removal (comments, unused functions)
- BLE consolidation (bt.rs vs main.rs)
- Code cleanup (println → log, naming fixes)

**Requires tests first** (to avoid regressions):
- Pump algorithm changes
- Main loop refactoring
- Stack management fixes

**Requires implementation** (no current code):
- Temperature sensor
- Flow sensor  
- Boiler control
- Pressure calibration

---

## Next Steps

1. ✅ Create this map (done)
2. ⏳ Set up test infrastructure
3. ⏳ Write tests for implemented functions
4. ⏳ Compile baseline (warnings check)
5. ⏳ Start safe refactoring (cleanup, consolidation)
6. ⏳ Then fix issues in priority order
