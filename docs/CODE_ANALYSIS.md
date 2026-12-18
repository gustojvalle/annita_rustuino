# ESP WiFi Standard - Code Analysis & Architecture Map

## Project Overview
Embedded firmware for a Lelit Anitta espresso machine control system. Uses ESP32 with Rust, managing sensors (temperature, pressure, flow), actuators (pump, boiler, three-way valve), and BLE communication. Inspired by Gaggiuino.

---

## Architecture Map

### Directory Structure
```
src/
├── main.rs                           # Entry point, global state, BLE initialization
├── board/
│   └── board.rs                      # Hardware abstraction layer, GPIO/SPI/BLE setup
├── sensors/
│   ├── mod.rs                        # Module exports
│   ├── temperature.rs                # Temperature reading (NOT IMPLEMENTED)
│   ├── pressure.rs                   # Pressure sensor via ADC
│   └── flow.rs                       # Flow sensors (NOT IMPLEMENTED)
├── actuators/
│   ├── boiler.rs                     # Boiler control (STUB)
│   ├── pump.rs                       # Pump control with pressure-based flow calculations
│   ├── psm.rs                        # Zero-crossing detection & click counting
│   └── three_way_valve.rs            # (EMPTY)
├── connectivity/
│   ├── bt.rs                         # BLE server setup (unused in main)
│   └── wifi.rs                       # (NOT INCLUDED)
├── coffee_machine/
│   └── config.rs                     # Machine config & snapshot structures
└── functional/
    ├── espresso.rs                   # Espresso shot execution logic
    └── espresso_state.rs             # State tracking stack & snapshots
```

### Global State (main.rs)
- `BOARD`: OnceCell<Arc<Mutex<Board>>>
- `ESPRESSO_SYSTEM_STACK`: OnceCell<Mutex<Vec<EspressoStateSnapshot>>>
- `MACHINE_CONFIG`: OnceCell<Arc<Mutex<CoffeeMachineConfig>>>
- `ESPRESSO_CONFIG`: OnceCell<Mutex<EspressoConfig>>

---

## Critical Issues

### 🔴 HIGH PRIORITY

#### 1. **Incomplete Sensor Implementations**
- **File**: `src/sensors/temperature.rs`, `src/sensors/flow.rs`
- **Issue**: Functions return hardcoded 0.0, not actually reading sensors
- **Impact**: Temperature and flow data unavailable; espresso control impossible
- **Details**:
  - `temperature.rs`: `convert_volt_to_temperature()` and `read_temperature()` are stubs
  - `flow.rs`: `convert_volt_to_flow()` and `read_flow()` are stubs
  - `espresso_state.rs` tries to use these, getting false data

#### 2. **Unsafe Global State in psm.rs**
- **File**: `src/actuators/psm.rs`
- **Issue**: Uses `unsafe { static mut CPS_STATE }` with mutation patterns
- **Impact**: Data races possible; concurrent access not synchronized
- **Code**:
  ```rust
  static mut CPS_STATE: Option<CPSState> = None;  // line 5
  unsafe { CPS_STATE = Some(...) }  // line 14, 23, 31, etc.
  ```
- **Fix**: Replace with `OnceCell` + `Mutex` like other global state

#### 3. **Unhandled Unwrap() Calls Throughout**
- **Files**: `board.rs`, `main.rs`, `espresso.rs`
- **Issue**: Panics on thread if error occurs; no graceful handling
- **Examples**:
  - `main.rs:205`: `BOARD.get().expect("BOARD not initialized")`
  - `main.rs:220`: `board_clone_main.lock().unwrap()`
  - `espresso_state.rs:116`: `duration_since(...).unwrap()`
  - `board.rs:89`: `temp_1.read_celsius().unwrap()`
- **Impact**: Device resets on any sensor error

#### 4. **Pressure Calibration Issue**
- **File**: `src/sensors/pressure.rs`
- **Issue**: Formula logic appears incorrect
- **Code** (line 13):
  ```rust
  let adc_percentage = ((adc_value as f32) / max_adc_value) - (initial_voltage / 4.5);
  let pressure_bar = adc_percentage * 2.5 * 10.0;
  ```
- **Problem**: 
  - Subtracting voltage from normalized ADC value is mixing units
  - `initial_voltage / 4.5` yields ~0.111, but initial_voltage comment says 0.5V for 5V supply
  - No documentation on sensor specs or expected voltage range
- **Fix Needed**: Requires sensor datasheet and calibration values

---

### 🟠 MEDIUM PRIORITY

#### 5. **Blocking Main Loop**
- **File**: `src/main.rs` line 237-277
- **Issue**: Long-running espresso routine (`do_analog_espresso`) blocks entire main loop
- **Details**:
  - Loop runs every 500ms (line 276)
  - But `do_analog_espresso` (line 263) has internal loop checking button state repeatedly (line 70)
  - Button press prevents all other operations during shot
- **Impact**: BLE updates, other sensor reads blocked during espresso

#### 6. **Inefficient Stack Trimming Logic**
- **File**: `src/main.rs` line 266-274
- **Issue**: Stack trimming is slow and removes wrong end
- **Details**:
  ```rust
  if stack.len() > 2 {
      stack.pop();  // Removes from END (newest), not beginning (oldest)!
  }
  ```
- **Problem**:
  - `Vec::pop()` removes the most recent snapshot, keeping older ones
  - Should use `stack.remove(0)` to discard oldest
  - Trimming only happens after espresso finishes (blocking call), so during 10s shot, 10 snapshots accumulate
  - Takes 8+ main loop iterations (4+ seconds) to trim from 10 back down to 2
- **Impact**: Inefficient memory use; reversed logic removes newest instead of oldest
- **Note**: Stack IS bounded (max ~10 during shot, trims to 2-3 after), not unbounded—previous analysis was incorrect

#### 7. **Unused/Incomplete Button State Management**
- **File**: `src/board/board.rs`
- **Issue**: `button_state` initialized once (line 48, 96) but marked `pub` and never updated
- **Code**:
  ```rust
  pub button_state: bool,  // line 48
  let button_state = button.is_high();  // line 96, NEVER UPDATED
  ```
- **Impact**: `board.button_state` always stale; `get_button_state()` (line 136) is the correct method

#### 8. **Boiler Control Incomplete**
- **File**: `src/actuators/boiler.rs`, `src/board/board.rs`
- **Issue**: 
  - `boiler.rs` is just a TODO stub
  - `Board::set_boiler()` is commented out (line 139-153) with "TODO figure why the boiler pin is failing"
  - Boiler initialized but never controlled
- **Impact**: No boiler heating control

#### 9. **Three-Way Valve Empty**
- **File**: `src/actuators/three_way_valve.rs`
- **Issue**: File is empty (0 bytes)
- **Impact**: Despite being used in logic, no implementation exists

#### 10. **Inconsistent Error Handling**
- **File**: `src/main.rs` line 132-154
- **Issue**: BLE write callback swallows errors silently
- **Code**:
  ```rust
  Err(e) => {
      log::error!("Failed to deserialize JSON: {:?}", e);  // logs but continues
  }
  ```
- **Impact**: Bad JSON silently ignored; machine state may not match mobile app intent

---

### 🟡 LOW PRIORITY

#### 11. **Commented Code Clutter**
- **Files**: `main.rs` (lines 238-274, 157-178), `espresso.rs` (commented block)
- **Issue**: Large blocks of commented-out code
- **Fix**: Delete or move to git history

#### 12. **Unused Imports**
- **File**: `main.rs` line 14: `// use functional::espresso::EspressoConfig;`
- **File**: `board.rs` line 87: Imports `Gpio22` but used indirectly via `dummy_mosi`

#### 13. **Type Naming Issues**
- **File**: `board.rs` line 35
  ```rust
  pub enum BoillerState {  // Should be "BoilerState" (one 'l')
      On,
      Off,
  }
  ```
- **File**: `pump.rs` line 97: Function `get_pump_flow_per_click` has complex polynomial—no explanation of coefficient source

#### 14. **Missing WiFi Implementation**
- **File**: Main manifest shows `mod connectivity { pub mod bt; // pub mod wifi; }`
- **Issue**: WiFi commented out, only BLE active
- **Impact**: No WiFi fallback, Android app requires BLE only

#### 15. **No Persistence**
- **File**: `coffee_machine/config.rs`
- **Issue**: Config loaded at startup from `Board::default()`, never saved/loaded from storage
- **Impact**: Settings lost on power cycle

#### 16. **Sleep Timing**
- **File**: `main.rs` line 190
  ```rust
  thread::sleep(Duration::from_secs(5));  // Hardcoded before board init
  ```
- **Impact**: 5-second startup delay every boot, no reason documented

#### 17. **SPI Loopback Test Left In**
- **File**: `board.rs` line 216: `println!("Starting SPI loopback test");`
- **Issue**: Debug output in production code
- **Also**: `println!` in multiple places instead of `log::info!`

#### 18. **BLE Service Registration Mismatch**
- **File**: `main.rs` line 87-118 vs `connectivity/bt.rs`
- **Issue**: Two different BLE server implementations—main.rs creates services inline, bt.rs has complete setup but unused
- **Impact**: Code duplication; unclear which one runs

#### 19. **Pump Flow Calculation Without Initialization**
- **File**: `pump.rs` line 36: `pump_init()` function defined but never called
- **Impact**: Pump uses hardcoded constants; dynamic initialization lost
- **Note**: Pump constants derived from Gaggiuino project (see line 33-34 comment)
  - Source: https://github.com/Zer0-bit/gaggiuino/blob/release/stm32-blackpill/src/peripherals/pump.cpp
  - Constants tuned for that hardware; applicability to this pump needs verification

#### 20. **EspressoStateSnapshot Data Always Stale**
- **File**: `espresso_state.rs` line 71-88
- **Issue**: Many fields hardcoded to 0.0 or false since sensors aren't implemented
  ```rust
  estimated_espresso_flow: 0.0,   // line 74
  estimated_weight: 0.0,          // line 75
  measured_flow: Flow { enter: 0.0, exit: 0.0 },  // line 76-79
  ```
- **Impact**: Espresso shot control based on phantom data

---

## Data Flow Issues

### Sensor Path (Broken)
```
Physical Sensors 
  → pressure.rs:read_pressure() ✓ (ADC reads, but calibration wrong)
  → temperature.rs:read_temperature() ✗ (returns 0.0)
  → flow.rs:read_flow() ✗ (returns 0.0)
    → espresso_state.rs:get_state() (collects all)
      → pump.rs:set_pump_pressure() (uses stale data)
      → BLE notification (sends stale values)
```

### Control Path (Partially Working)
```
Mobile App (BLE Write)
  → main.rs:init_bluetooth() on_write callback
    → Parses JSON for LED/valve
    → Sets GPIO outputs (works)
      BUT: Only LED + three-way valve, no pump/boiler
```

### Button Path (Works)
```
Button Press (GPIO25)
  → main.rs:get_button_state() (polled every 500ms)
    → Calls espresso.rs:do_espresso()
      → do_analog_espresso() (runs while button held)
        → Uses stale sensor data (all 0.0)
        → Sets pump via psm.rs:pump_set()
```

---

## Risk Summary

| Risk | Severity | Scope |
|------|----------|-------|
| Sensor stubs return 0.0 | HIGH | Core feature broken |
| Unsafe global state (PSM) | HIGH | Potential data race |
| Unwrap() panics | HIGH | Device instability |
| Pressure calibration wrong | HIGH | Wrong espresso parameters |
| Blocking main loop | MEDIUM | Responsiveness |
| Stack trimming inefficient | LOW | Performance (not memory leak) |
| Boiler/valve incomplete | MEDIUM | Feature incomplete |
| Code duplication (BLE) | LOW | Maintainability |

---

## Pump Control Details

### Flow Calculation (Gaggiuino-Based)
The pump flow model is adapted from the **Gaggiuino project** (https://github.com/Zer0-bit/gaggiuino).

**Key Constants** (`pump.rs` lines 6-12):
```rust
PRESSURE_INEFFICIENCY_COEFFICIENT: [f32; 7] = 
    [0.045, 0.015, 0.0033, 0.000685, 0.000045, 0.009, -0.0018];
FLOW_PER_CLICK_AT_ZERO_BAR: f32 = 0.27;        // mL per pump click at 0 bar
MAX_PUMP_CLICKS_PER_SECOND: i32 = 50;           // Max pump frequency
FPC_MULTIPLIER: f32 = 1.2;                       // Flow calibration factor
PUMP_RANGE: u8 = 100;                           // 0-100% control range
```

**Flow Calculation** (`pump.rs` lines 96-109):
The `get_pump_flow_per_click()` function applies polynomial pressure compensation:
```rust
fpc = (coeff[5] / pressure + coeff[6]) * (-pressure²) 
    + (base - coeff[0]) 
    - (coeff[1] + (coeff[2] - (coeff[3] - coeff[4] * pressure) * pressure) * pressure) * pressure
    * FPC_MULTIPLIER
```

**Purpose**: Accounts for pump flow degradation under espresso pressure (9 bar vs. atmospheric)

**Important Notes**:
- Constants tuned for Gaggiuino's pump hardware; may not match Anitta's pump exactly
- Requires calibration testing against actual measured flow rates
- `pump_init()` function exists (line 36) but is never called—could allow runtime tuning
- No data sheet reference for these coefficients; trust Gaggiuino's work or re-calibrate

---

## Recommended Next Steps

1. **Implement sensors** (temperature, flow) — currently blocked
2. **Fix pressure calibration** — requires sensor datasheet
3. **Replace unsafe PSM state** with `Mutex<OnceCell>` pattern
4. **Add error handling** — replace unwrap() with Result propagation
5. **Refactor main loop** — separate button handler into thread/callback
6. **Fix stack trimming** — use `remove(0)` to remove oldest (not `pop()` for newest)
7. **Implement boiler control** — uncomment and fix set_boiler()
8. **Complete three-way valve** — move logic from board.rs
9. **Clean up code** — remove comments, consolidate BLE setup
10. **Add persistence** — save/load config from flash
11. **Stress test** — verify no panics under sensor errors

