//! Simulator of the Lelit Anita running the firmware's control logic
//! (annita-core). Used by the desktop binary (HTTP server + UI) and by the
//! WebAssembly build that runs the same simulator on the website.

pub mod ble;
pub mod logs;
pub mod machine;
pub mod world;
