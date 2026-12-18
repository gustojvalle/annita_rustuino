# Bill of materials

The parts the firmware is written for. The machine is a Lelit Anita: a
single-boiler espresso machine with a vibratory pump, a three-way solenoid
valve and a brew switch. Other machines built the same way should work with
the same parts.

> Part choices marked *to confirm* aren't fixed by the code yet. Check the
> ratings against your machine before buying, and read the
> [disclaimer](disclaimer.md).

## Electronics

| Qty | Part | Used for | Notes |
|---|---|---|---|
| 1 | ESP32 dev board (ESP32-WROOM-32 module) | Runs the firmware and Bluetooth | Any classic ESP32 board with GPIO2–33 broken out. Not the S2, S3 or C3: the firmware targets `xtensa-esp32-espidf` |
| 1 | Zero-cross and triac dimmer module, RobotDyn type | Pump power (pulse skipping) and the mains zero-cross signal | Needs a zero-cross output and a triac gate input. Only the gate input is driven; the module's dimming chip isn't used |
| 1 | Relay or SSR module, 3.3 V logic | Three-way solenoid valve | Rated for the valve coil's mains current. Check whether it is active-low (see [hardware.md](hardware.md#three-way-valve)) |
| 1 | Relay or SSR module, 3.3 V logic | Boiler element | Rated for the element's current, with margin (about 1 kW at mains voltage). *To confirm* |
| 1 | MAX6675 module with K-type thermocouple | Boiler temperature | Thermocouple mounted on the boiler |
| 1 | Pressure transducer, 0–12 bar (or more) | Pressure at the pump outlet or the group | Analog output. Most are 0.5–4.5 V, so add a divider for the ESP32's 3.3 V input. Fitting and thread *to confirm* for your machine |
| 2 | Resistors for the pressure divider | Bring the sensor's output under 3.3 V | Values depend on the sensor |
| 1 | 5 V power supply, mains input | Powers the ESP32 and the modules | Enclosed, rated for the machine's internal temperature |
| — | Wire, connectors, heat-resistant sleeving, an enclosure | | Mains wiring rated for the machine's current and heat |

## Already in the machine

| Part | Notes |
|---|---|
| Vibratory pump (Ulka/CEME type) | Driven through the dimmer module's triac |
| Three-way solenoid valve | Driven through its relay |
| Brew switch | Wired to GPIO25 as a logic input. Keep mains off this line |
| Boiler thermostat | Stays in series with the boiler relay, as a safety limit and as the temperature control for now |
| Over-pressure valve (OPV) | Mechanical pressure limit; leave it in place |

## Not wired yet

| Part | Notes |
|---|---|
| Flow sensors (in and out) | The code reads none yet (see [hardware.md](hardware.md#flow-sensors)) |
| A second thermocouple | GPIO20 and GPIO21 are reserved for more probes |

## The tablet

Any Android tablet with Bluetooth LE that runs the
[controls_app](https://github.com/gustojvalle/controls_app). An old tablet
works.
