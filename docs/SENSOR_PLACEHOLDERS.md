# Sensor Placeholder Calibration Guide

**Status**: Phase 1 tasks #3, #4, #5 implemented with placeholder values  
**Date**: 2026-04-23  
**Updated**: When sensor datasheets become available

---

## Overview

Sensor implementations are complete with placeholder calibration values suitable for testing. This document tracks where real sensor data should be integrated once datasheets are available.

---

## Placeholder Sensors

### 1. Temperature Sensor (Task #3)

**File**: `src/sensors/temperature.rs`

**Current (Placeholder)**:
```rust
fn convert_volt_to_temperature(adc_value: u16) -> f32 {
    // Linear mapping: ADC 0 → 20°C, ADC 4095 → 120°C
    let normalized = (adc_value as f32) / 4095.0;
    20.0 + normalized * 100.0
}

pub fn read_temperature() -> Result<f32> {
    let mock_adc = 3000_u16;  // Returns ~100°C
    Ok(convert_volt_to_temperature(mock_adc))
}
```

**Hardware** (to be determined):
- Primary: GPIO 20 (SPI Max6675 sensor - boiler temperature)
- Secondary: GPIO 21 (TBD - group head temperature)

**What To Replace**:
| When | What | How |
|------|------|-----|
| Get datasheet | ADC range mapping | Update min/max values in `convert_volt_to_temperature()` |
| Obtain actual hardware | Mock ADC value | Replace mock `3000_u16` with actual SPI read |
| Calibrate sensor | Temperature offset/scaling | Adjust polynomial/linear coefficients |

**Datasheet Info Needed**:
- ADC voltage output range (V) vs temperature (°C)
- Conversion formula or lookup table
- SPI protocol for Max6675 (if that's the sensor)

**Test Against**:
- Thermometer at various temperatures
- Ice bath (0°C)
- Room temp (~25°C)
- Hot water (80-100°C)
- Boiler (100-120°C)

---

### 2. Pressure Sensor (Task #5)

**File**: `src/sensors/pressure.rs`

**Current (Placeholder)**:
```rust
fn convert_volt_to_pressure(adc_value: u16) -> f32 {
    // Linear mapping: ADC 0 → 0 bar, ADC 4095 → 10 bar
    let normalized = (adc_value as f32) / 4095.0;
    (normalized * 10.0).max(0.0)  // Clamp to non-negative
}

pub fn read_pressure(board: &mut Board) -> Result<f32> {
    // Reads ADC2 channel (GPIO12)
    let adc = AdcDriver::new(&mut board.adc2)?;
    let config = AdcChannelConfig { attenuation: DB_11, calibration: true, ..Default::default() };
    let mut adc_pin = AdcChannelDriver::new(&mut adc, &mut board.pressure_pin, &config)?;
    let pressure = convert_volt_to_pressure(adc_pin.read()?);
    Ok(pressure)
}
```

**Hardware**:
- GPIO 12 (ADC2) - pressure sensor input
- Attenuation: DB_11 (0-3.6V range)

**What To Replace**:
| When | What | How |
|------|------|-----|
| Get datasheet | ADC to bar conversion | Update formula in `convert_volt_to_pressure()` |
| Calibrate | Pressure mapping | Test with manual gauge at 0/3/6/9 bar |
| Check hardware | ADC attenuation | Verify DB_11 is correct for sensor voltage range |

**Datasheet Info Needed**:
- ADC voltage range (typically 0.5V - 4.5V for 0-10 bar sensors)
- Pressure conversion formula
- Sensor offset voltage
- Sensor sensitivity (mV/bar)

**Test Against**:
- Manual pressure gauge
- Espresso machine group head at:
  - 0 bar (no pump)
  - 3 bar (pre-infusion)
  - 6 bar (ramp)
  - 9 bar (pull)

**Formula Template**:
```rust
// Once you have sensor specs, use this pattern:
fn convert_volt_to_pressure(adc_value: u16) -> f32 {
    let voltage = (adc_value as f32 / 4095.0) * 3.3;  // Convert ADC to voltage
    
    // TODO: Use your sensor's actual formula
    // Example: If sensor is 0.5V = 0 bar, 4.5V = 10 bar (linear):
    let pressure = (voltage - 0.5) / (4.5 - 0.5) * 10.0;
    
    pressure.max(0.0)  // Clamp to non-negative
}
```

---

### 3. Flow Sensor (Task #4)

**File**: `src/sensors/flow.rs`

**Current (Placeholder)**:
```rust
fn convert_adc_to_flow(adc_value: u16) -> f32 {
    // Linear mapping: ADC 0 → 0 mL/min, ADC 4095 → 5 mL/min
    (adc_value as f32 / 4095.0) * 5.0
}

pub fn read_flow() -> Result<Flow> {
    let mock_enter_adc = 2048_u16;  // ~2.5 mL/min
    let mock_exit_adc = 1600_u16;   // ~2.0 mL/min
    Ok(Flow {
        enter: convert_adc_to_flow(mock_enter_adc),
        exit: convert_adc_to_flow(mock_exit_adc),
    })
}
```

**Hardware** (to be determined):
- Enter sensor: GPIO TBD (water into group head) 
- Exit sensor: GPIO TBD (espresso exiting group head)
- Type: Frequency-based or voltage-based (unknown until datasheet)

**What To Replace**:
| When | What | How |
|------|------|-----|
| Identify sensors | Hardware pins | Update GPIO in `read_flow()` |
| Get datasheet | Conversion formula | Update `convert_adc_to_flow()` |
| Calibrate | Flow rate mapping | Test with actual pump at various power levels |
| Integration | ADC reading | Replace mock values with actual SPI/ADC reads |

**Datasheet Info Needed**:
- Sensor type: Hall effect (frequency) or voltage-based?
- If frequency: pulses per mL
- If voltage: voltage range vs mL/min
- Response time
- Accuracy

**Test Against**:
- Pump running at known power levels
- Graduated cylinder with timed measurement
- Compare enter vs exit flow (should match during pull)

**Formula Template**:
```rust
fn convert_adc_to_flow(adc_value: u16) -> f32 {
    let voltage = (adc_value as f32 / 4095.0) * 3.3;
    
    // TODO: Use your sensor's actual conversion
    // Example: If sensor is 0V = 0 mL/min, 3.3V = 5 mL/min (linear):
    let flow = (voltage / 3.3) * 5.0;
    
    flow.max(0.0)  // Clamp to non-negative
}
```

---

## Integration Points

Sensors are already integrated into the codebase:

### Boiler Control (Phase 2)
```rust
// src/functional/espresso.rs
let temp = sensors::temperature::read_boiler_temperature()?;
// Uses temperature for heating logic
```

### Pressure Compensation (Phase 2)
```rust
// src/actuators/pump.rs
let pressure = sensors::pressure::read_pressure(board)?;
// Uses pressure for pump flow adjustment
```

### Flow Integration (Phase 2)
```rust
// src/functional/espresso.rs
let flow = sensors::flow::read_flow()?;
// Uses flow for shot profiling
```

---

## Calibration Workflow

### Step 1: Identify Actual Sensors
```
Questions to answer:
- Temperature: Max6675? TMP36? DS18B20?
- Pressure: MPX5050? HV-100? Others?
- Flow: Hall effect? Turbine? Paddle wheel?
```

### Step 2: Get Datasheets
- Datasheet → ADC voltage range
- Datasheet → Conversion formula or lookup table

### Step 3: Update Code
For each sensor:
1. Open `src/sensors/{temperature,pressure,flow}.rs`
2. Find `fn convert_*()` function
3. Replace placeholder formula with real one
4. Remove mock ADC values
5. Wire up actual hardware reads

### Step 4: Test Against Known Values
- Temperature: Use thermometer
- Pressure: Use manual gauge
- Flow: Use graduated cylinder + stopwatch

### Step 5: Adjust if Needed
- If offset is consistent, add constant in formula
- If scaling is wrong, multiply by correction factor
- If non-linear, use polynomial or lookup table

---

## Logging Calibration

During testing, sensor reads are logged at DEBUG level:

```bash
cargo build --release
RUST_LOG=debug cargo run
```

Look for:
```
Temperature sensor (placeholder): ADC=3000, Temp=100°C
Pressure sensors (placeholder): ADC=2500, Pressure=6.1bar
Flow sensors (placeholder): enter=2.5mL/min, exit=2.0mL/min
```

---

## Implementation Checklist

- [x] Temperature sensor placeholder: Returns ~100°C
- [x] Pressure sensor placeholder: Returns ~6 bar
- [x] Flow sensor placeholder: Returns ~0.5 mL/min net
- [ ] Get temperature sensor datasheet
- [ ] Get pressure sensor datasheet
- [ ] Get flow sensor datasheet
- [ ] Wire up temperature sensor to GPIO20 SPI
- [ ] Wire up pressure sensor to GPIO12 ADC
- [ ] Wire up flow sensors to actual GPIO pins
- [ ] Calibrate all three sensors against known values
- [ ] Update conversion formulas with real data
- [ ] Remove placeholder values and mock ADCs
- [ ] Test boiler heating logic with real temperature
- [ ] Test pressure compensation with real pressure
- [ ] Test flow integration for shot profiling

---

## Notes for Future Work

1. **GPIO Pins**: The actual flow sensor pins are unknown. Check hardware schematic.

2. **SPI Bus**: Temperature sensor (Max6675) uses SPI2. Verify:
   - CLK on GPIO5
   - MOSI on GPIO23
   - MISO on GPIO19
   - CS on GPIO4

3. **ADC Calibration**: ESP32 ADC has factory calibration. Current code uses `calibration: true`. This should improve accuracy.

4. **Noise**: Sensor readings may be noisy. Consider:
   - Reading multiple times and averaging
   - Low-pass filtering
   - Kalman filter (if precision matters)

5. **Error Handling**: Current placeholders return `Ok()`. Real sensors might fail. Plan error recovery (use last known good value, default to safe value, etc.)

---

## Questions

When datasheets become available, answer:

1. **Temperature**:
   - What model sensor?
   - Is it actually Max6675?
   - SPI protocol exactly as documented?

2. **Pressure**:
   - What model pressure transducer?
   - Voltage output at 0/5/10 bar?
   - Any offset or non-linearity?

3. **Flow**:
   - What type of flow sensors (Hall/turbine/paddle)?
   - Pulses per mL or voltage per mL/min?
   - Any time lag in response?

---

**Once sensors are finalized**: Update this document with actual formulas and GPIO assignments.
