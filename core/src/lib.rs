//! Espresso control logic with no hardware dependencies.
//!
//! The firmware implements [`io::MachineIo`] for the real board; the simulator
//! implements it for a simulated machine. Everything else here is shared.

pub mod ble_protocol;
pub mod clock;
pub mod conversions;
pub mod io;
pub mod profile;
pub mod pump;
pub mod shot;
pub mod snapshot;
