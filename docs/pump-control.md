# Pump control

The pump control follows [Gaggiuino](https://gaggiuino.github.io/): the same
way of switching the pump, the same pump model and the same controller
formulas. Gaggiuino measured them on similar vibratory pumps. They still need
checking on this machine.

## The pump is not a motor

A vibratory pump (Ulka, CEME and similar) is a piston on a spring, pulled by a
coil. A diode in series means it makes **one stroke per mains cycle**: 50
strokes a second on 50 Hz mains. Each stroke pushes a small volume of water,
and the volume falls as the pressure it pushes against rises.

There are two ways to run it at part power:

- **Phase-angle dimming** cuts every half-cycle short. The pump still strokes
  every cycle, but each stroke is weaker by an amount that is hard to predict.
  This is how lamp dimmers, and the `rbd_dimmer` crate, work.
- **Pulse skipping (PSM)** lets whole mains cycles through or blocks them.
  Every stroke is a full stroke, and power is how many strokes happen.

The firmware uses pulse skipping. Every stroke is a full stroke, so the pump
model (volume per stroke at a given pressure) stays valid. And because the
driver knows which cycles it let through, the click rate is measured, not
estimated.

![Pulse skipping at 40 % power](diagrams/psm.svg)

## The PSM driver

[`src/actuators/psm.rs`](../src/actuators/psm.rs) is a port of the PSM
library Gaggiuino uses.

- A GPIO interrupt fires on each falling edge of the zero-cross signal.
  Edges less than 6 ms apart are ignored as noise.
- On each mains cycle the interrupt adds the power setting (0–100) to an
  accumulator. If the total reaches 100, it subtracts 100, fires the triac for
  that cycle and counts a click. Otherwise the cycle is skipped. This spreads
  the strokes as evenly as possible: 40 % fires two cycles in every five.
- If the detector reports both half-cycles (more than 80 edges a second), only
  every second edge is used.
- `calculate_cps()` returns the clicks counted since the previous call,
  divided by the time between the calls.

The interrupt only touches 32-bit atomics and calls `gpio_set_level`, which is
safe in interrupt context. The ESP32 has no 64-bit atomics.

## The pump model

[`core/src/pump.rs`](../core/src/pump.rs). The volume of one stroke, in ml, at
pressure `p` (bar):

```text
fpc(p) = 1.2 × (0.27 − (c5·p + c6·p²) − c0 + c1·p − c2·p² + c3·p³ − c4·p⁴)
c = [0.045, 0.015, 0.0033, 0.000685, 0.000045, 0.009, −0.0018]
```

This is Gaggiuino's curve. It writes the first term as `(c5/p + c6)·(−p²)`,
which is the same value for any `p ≠ 0`. That form divides by `p`, and as the
pressure decays towards zero the division overflows and produces NaN. The
firmware uses the form without the division, and a test compares it with the
original from 0.1 to 15 bar.

From the model:

- **pump flow** (ml/s) = clicks per second × `fpc(pressure)`
- **clicks needed** for a target flow = flow ÷ `fpc(pressure)`, capped at 50 a
  second

## Holding a pressure

`get_pump_pct` gives a power from 0 to 1, from the gap between the target and
the current pressure (`diff = target − pressure`):

| Situation | Power |
|---|---|
| Target is 0 | off |
| More than 2 bar below the target | `0.25 + 0.2·diff` |
| Below the target | power that keeps the current flow × 0.95, plus `0.1 + 0.2·diff` |
| At or above the target, pressure falling | 20 % of the power that keeps the current flow |
| At or above the target, pressure steady or rising | off |

Each result is capped by the phase's flow limit: the power that would give
that flow at the current pressure.

## Holding a flow

`flow_control_power` sets the power for the clicks that give the target flow at
the current pressure. If the phase has a pressure limit and the pressure is
above half of it, it hands over to the pressure controller, aiming at the
limit with the flow target as a cap. The pressure then levels off at the limit
instead of overshooting.

## Timing

The controller runs every 250 ms, which is slower than Gaggiuino. The limit is
the MAX6675 thermocouple chip (see [architecture.md](architecture.md#the-control-loop)).
The PSM driver itself switches the pump on every mains cycle, so only the
power setting changes at 250 ms.
