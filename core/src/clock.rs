//! Clocks for the control logic: the standard ones on the ESP32 and the Mac,
//! the browser's on WebAssembly (where `std::time::Instant::now()` and
//! `SystemTime::now()` panic). Same API either way.

#[cfg(not(target_arch = "wasm32"))]
pub use std::time::{Instant, SystemTime, UNIX_EPOCH};
#[cfg(target_arch = "wasm32")]
pub use web_time::{Instant, SystemTime, UNIX_EPOCH};

/// Serialize a `SystemTime` the way serde serializes `std::time::SystemTime`
/// (`{"secs_since_epoch":..,"nanos_since_epoch":..}`), for either clock.
pub fn serialize_system_time<S: serde::Serializer>(time: &SystemTime, serializer: S) -> Result<S::Ok, S::Error> {
    use serde::ser::{Error, SerializeStruct};
    let since = time.duration_since(UNIX_EPOCH).map_err(|_| S::Error::custom("time before 1970"))?;
    let mut s = serializer.serialize_struct("SystemTime", 2)?;
    s.serialize_field("secs_since_epoch", &since.as_secs())?;
    s.serialize_field("nanos_since_epoch", &since.subsec_nanos())?;
    s.end()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn system_time_json_matches_serde_std() {
        #[derive(serde::Serialize)]
        struct Ours {
            #[serde(serialize_with = "serialize_system_time")]
            t: SystemTime,
        }
        #[derive(serde::Serialize)]
        struct Std {
            t: std::time::SystemTime,
        }
        let t = SystemTime::now();
        assert_eq!(serde_json::to_string(&Ours { t }).unwrap(), serde_json::to_string(&Std { t }).unwrap());
    }
}
