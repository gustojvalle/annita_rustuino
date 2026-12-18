# Hardware

> **Mains voltage.** The pump, valve, boiler and the dimmer module all switch
> mains power. Work on the machine unplugged, and only if you know what you
> are doing.

## Wiring overview

![Wiring overview](diagrams/wiring.svg)

## Pin map

From [`src/board/board.rs`](../src/board/board.rs) and the PSM driver:

| Part | ESP32 pin | Direction | Notes |
|---|---|---|---|
| Mains zero-cross detector | GPIO33 | in | Falling edge, internal pull-up |
| Pump triac gate | GPIO23 | out | High fires the triac for that mains cycle |
| Three-way solenoid valve | GPIO19 | out | High energises the valve (see below) |
| Boiler relay | GPIO18 | out | Set high at boot, nothing switches it yet |
| Brew switch | GPIO25 | in | Read every tick |
| Pressure transducer | GPIO12 | analog (ADC2) | 11 dB attenuation, read in millivolts |
| MAX6675 thermocouple: data / chip select / clock | GPIO15 / GPIO5 / GPIO4 | SPI | GPIO22 is claimed as a dummy MOSI |
| Status LED | GPIO2 | out | Switched by the app's `{"led": …}` message |

GPIO17, GPIO20 and GPIO21 are reserved in the code (for the pump and two more
temperature probes) but not used.

**GPIO12 is a strapping pin.** If the pressure sensor pulls it high while the
ESP32 boots, the flash voltage is set wrong and the board may not start. If
that happens, move the sensor to an ADC1 pin (GPIO32–39). ADC1 also keeps
working while the radio is on; ADC2 shares hardware with Wi-Fi.

## Pump

A vibratory pump (Ulka/CEME type), driven through a triac on a RobotDyn-style
dimmer module that also provides the zero-cross signal. The firmware uses
pulse skipping, not phase-angle dimming. See [pump-control.md](pump-control.md).

At boot the PSM driver counts zero-cross edges for one second:

- Fewer than 20 a second: no signal. The driver logs an error and the pump
  won't run.
- More than 80 a second: the detector reports both half-cycles, so the driver
  only uses every second edge.

## Three-way valve

The valve is energised for the whole shot, so water goes from the pump to the
group. At the end of every shot it is released, which vents the pressure above
the puck to the drip tray. While the machine is idle the valve is released. It
is not energised just because the machine is on.

The firmware assumes a **high** pin energises the valve. Many relay boards are
active-low. Check yours: with the machine idle (GPIO19 low), the valve should
be at rest and the group open to the drip tray. If it is energised instead,
flip the levels in `Board::set_three_way_valve`.

## Boiler

The firmware switches the boiler relay on at boot and leaves it on. The
machine's own thermostat, in series, regulates the temperature. Temperature
control by the firmware is not written yet. `src/actuators/boiler.rs` is an
empty placeholder.

## Pressure sensor

The ESP32 reads the transducer in millivolts. Those are converted to bar by
`pressure_mv_to_bar` in [`core/src/conversions.rs`](../core/src/conversions.rs),
a straight line between two calibration points:

| Constant | Placeholder value |
|---|---|
| `PRESSURE_SENSOR_ZERO_MV` | 0 mV at 0 bar |
| `PRESSURE_SENSOR_FULL_SCALE_MV` | 3100 mV |
| `PRESSURE_SENSOR_FULL_SCALE_BAR` | 10 bar |

These values are guesses. To calibrate:

1. Fit a manual gauge, or use a portafilter gauge.
2. Log the millivolt reading at 0 bar, and at a few pressures up to about 10 bar.
3. Set the zero point and the full-scale point from the readings. If the sensor
   isn't linear, replace the function with a lookup table.

Most 0–12 bar transducers output 0.5–4.5 V, so they need a voltage divider to
stay inside the ESP32's input range. Calibrate after the divider. With the
placeholder mapping, readings saturate at 10 bar, so a target above that is
never seen as reached.

## Temperature

A K-type thermocouple on a MAX6675 (0.25 °C resolution, about 220 ms per
conversion), read over SPI. A read error aborts a running shot.

## Flow sensors

Not wired yet. `read_flow` in [`src/sensors/flow.rs`](../src/sensors/flow.rs)
returns zero for both sensors. Because the weight in the cup is added up from
the exit flow, weight-based stops never fire on the machine for now. Time and
pressure stops work.
