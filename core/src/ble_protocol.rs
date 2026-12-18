//! Messages between the app and the machine that don't fit one BLE write.
//!
//! A BLE characteristic value is at most 512 bytes, and a profile can be
//! larger, so the app splits a message into chunks. Each chunk is one write:
//!
//! ```text
//! byte 0     flags: bit 0 = first chunk, bit 1 = last chunk
//! bytes 1..  up to MAX_CHUNK_PAYLOAD bytes of the message
//! ```
//!
//! A message that fits in one write is a single chunk with both bits set
//! (`0x03`). See docs/ble-protocol.md for the full protocol.

use serde::{Deserialize, Serialize};

use crate::{
    io::MachineIo,
    profile::Profile,
    shot::{Controller, ShotCommand, ShotState},
};

pub const CHUNK_FIRST: u8 = 0x01;
pub const CHUNK_LAST: u8 = 0x02;
/// Payload bytes per chunk: 1 header byte + 500 stays under the 512 byte limit.
pub const MAX_CHUNK_PAYLOAD: usize = 500;
/// Largest message accepted. NVS strings are limited to ~4000 bytes, and a
/// 12-phase profile is well under this.
pub const MAX_MESSAGE_BYTES: usize = 3072;

/// Reassembles chunked writes into whole messages.
#[derive(Debug, Default)]
pub struct ChunkAssembler {
    buf: Vec<u8>,
    in_progress: bool,
}

impl ChunkAssembler {
    pub fn new() -> Self {
        Self::default()
    }

    /// Feed one write. Returns the whole message once its last chunk arrives.
    /// On error the partial message is dropped; the sender must start again.
    pub fn push(&mut self, chunk: &[u8]) -> Result<Option<Vec<u8>>, String> {
        let Some((&flags, payload)) = chunk.split_first() else {
            return Err("empty write".into());
        };
        if flags & CHUNK_FIRST != 0 {
            self.buf.clear();
            self.in_progress = true;
        } else if !self.in_progress {
            return Err("chunk without a first chunk".into());
        }
        if self.buf.len() + payload.len() > MAX_MESSAGE_BYTES {
            self.reset();
            return Err(format!("message larger than {MAX_MESSAGE_BYTES} bytes"));
        }
        self.buf.extend_from_slice(payload);
        if flags & CHUNK_LAST != 0 {
            self.in_progress = false;
            return Ok(Some(std::mem::take(&mut self.buf)));
        }
        Ok(None)
    }

    fn reset(&mut self) {
        self.buf.clear();
        self.in_progress = false;
    }
}

/// Split a message into chunks (what the app does; used by tests and the simulator).
pub fn encode_chunks(message: &[u8]) -> Vec<Vec<u8>> {
    let pieces: Vec<&[u8]> = if message.is_empty() {
        vec![&[]]
    } else {
        message.chunks(MAX_CHUNK_PAYLOAD).collect()
    };
    let last = pieces.len() - 1;
    pieces
        .into_iter()
        .enumerate()
        .map(|(i, piece)| {
            let mut flags = 0;
            if i == 0 {
                flags |= CHUNK_FIRST;
            }
            if i == last {
                flags |= CHUNK_LAST;
            }
            let mut chunk = Vec::with_capacity(piece.len() + 1);
            chunk.push(flags);
            chunk.extend_from_slice(piece);
            chunk
        })
        .collect()
}

/// Parse and validate a profile sent by the app.
pub fn parse_profile(json: &[u8]) -> Result<Profile, String> {
    let profile: Profile = serde_json::from_slice(json).map_err(|e| format!("invalid profile JSON: {e}"))?;
    profile.validate()?;
    Ok(profile)
}

/// Value of the profile characteristic, notified after every upload.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ProfileStatus {
    pub ok: bool,
    /// Name of the profile the next shot will run.
    pub active: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

impl ProfileStatus {
    pub fn ok(active: &str) -> Self {
        ProfileStatus { ok: true, active: active.into(), error: None }
    }

    pub fn error(active: &str, error: impl Into<String>) -> Self {
        ProfileStatus { ok: false, active: active.into(), error: Some(error.into()) }
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_else(|_| r#"{"ok":false}"#.into())
    }
}

/// Handle one reassembled profile upload (or upload error): validate it, make
/// it the profile for the **next** shot, persist it with `save`, and return
/// the status to notify. Shared by the firmware and the simulator.
pub fn apply_profile_upload(
    controller: &mut Controller,
    upload: Result<Vec<u8>, String>,
    save: impl FnOnce(&Profile) -> Result<(), String>,
) -> ProfileStatus {
    let profile = match upload.and_then(|bytes| parse_profile(&bytes)) {
        Ok(p) => p,
        Err(e) => {
            log::warn!("Rejected profile upload: {e}");
            return ProfileStatus::error(&controller.config.profile.name, e);
        }
    };
    let name = profile.name.clone();
    if let Err(e) = controller.set_profile(profile) {
        return ProfileStatus::error(&controller.config.profile.name, e);
    }
    log::info!("Profile '{}' uploaded; used from the next shot", name);
    match save(&controller.config.profile) {
        Ok(()) => ProfileStatus::ok(&name),
        Err(e) => {
            log::error!("Profile active but not saved: {e}");
            ProfileStatus { error: Some(format!("active, but not saved: {e}")), ..ProfileStatus::ok(&name) }
        }
    }
}

/// Largest shot command accepted (`{"command":"start"}` is 19 bytes).
pub const MAX_COMMAND_BYTES: usize = 128;

/// Parse a write to `shot_control`: `{"command":"start"}` or `{"command":"stop"}`.
pub fn parse_shot_command(bytes: &[u8]) -> Result<ShotCommand, String> {
    #[derive(Deserialize)]
    struct Message {
        command: ShotCommand,
    }
    if bytes.len() > MAX_COMMAND_BYTES {
        return Err(format!("command larger than {MAX_COMMAND_BYTES} bytes"));
    }
    serde_json::from_slice::<Message>(bytes)
        .map(|m| m.command)
        .map_err(|e| format!("not a shot command ({e}); send {{\"command\":\"start\"}} or {{\"command\":\"stop\"}}"))
}

/// Value of the `shot_control` characteristic, notified after every command.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ControlStatus {
    pub ok: bool,
    /// Shot state after the command.
    pub state: ShotState,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

impl ControlStatus {
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_else(|_| r#"{"ok":false}"#.into())
    }
}

/// Handle one write to `shot_control` and return the status to notify.
/// Shared by the firmware and the simulator.
pub fn apply_shot_command(controller: &mut Controller, io: &mut impl MachineIo, bytes: &[u8]) -> ControlStatus {
    let result = parse_shot_command(bytes).and_then(|command| controller.command(command, io));
    if let Err(e) = &result {
        log::warn!("Shot command refused: {e}");
    }
    ControlStatus { ok: result.is_ok(), state: controller.state(), error: result.err() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile::presets;

    fn assemble(chunks: &[Vec<u8>]) -> Result<Option<Vec<u8>>, String> {
        let mut a = ChunkAssembler::new();
        let mut out = None;
        for c in chunks {
            out = a.push(c)?;
        }
        Ok(out)
    }

    #[test]
    fn single_chunk_round_trip() {
        let chunks = encode_chunks(b"hello");
        assert_eq!(chunks, vec![[&[CHUNK_FIRST | CHUNK_LAST][..], b"hello"].concat()]);
        assert_eq!(assemble(&chunks).unwrap().unwrap(), b"hello");
    }

    #[test]
    fn multi_chunk_round_trip_fits_ble_limit() {
        let msg: Vec<u8> = (0..1300u32).map(|i| (i % 251) as u8).collect();
        let chunks = encode_chunks(&msg);
        assert_eq!(chunks.len(), 3);
        assert!(chunks.iter().all(|c| c.len() <= 512));
        assert_eq!(chunks[1][0], 0, "middle chunk has no flags");
        assert_eq!(assemble(&chunks).unwrap().unwrap(), msg);
    }

    #[test]
    fn continuation_without_first_is_rejected() {
        let mut a = ChunkAssembler::new();
        assert!(a.push(&[CHUNK_LAST, b'x']).is_err());
        assert!(a.push(&[]).is_err());
    }

    #[test]
    fn new_first_chunk_restarts_message() {
        let mut a = ChunkAssembler::new();
        assert_eq!(a.push(&[CHUNK_FIRST, b'a', b'b']).unwrap(), None);
        // The app gave up and started again.
        assert_eq!(a.push(&[CHUNK_FIRST | CHUNK_LAST, b'c']).unwrap().unwrap(), b"c");
    }

    #[test]
    fn oversized_message_is_rejected_and_reset() {
        let big = vec![b'x'; MAX_MESSAGE_BYTES + 1];
        assert!(assemble(&encode_chunks(&big)).is_err());
        let mut a = ChunkAssembler::new();
        let _ = a.push(&[CHUNK_FIRST]);
        for _ in 0..10 {
            if a.push(&[0; MAX_CHUNK_PAYLOAD + 1]).is_err() {
                break;
            }
        }
        assert!(a.push(&[CHUNK_LAST, b'x']).is_err(), "state was reset after the error");
    }

    #[test]
    fn preset_profiles_survive_chunked_upload() {
        for p in presets() {
            let json = serde_json::to_vec(&p).unwrap();
            let msg = assemble(&encode_chunks(&json)).unwrap().unwrap();
            assert_eq!(parse_profile(&msg).unwrap(), p);
        }
    }

    #[test]
    fn parse_profile_reports_bad_json_and_invalid_profiles() {
        assert!(parse_profile(b"{nope").unwrap_err().contains("invalid profile JSON"));
        let bad = br#"{"name":"x","phases":[{"kind":"pressure","target":{"end":40}}]}"#;
        assert!(parse_profile(bad).unwrap_err().contains("target"));
    }

    #[test]
    fn upload_applies_to_next_shot_and_saves() {
        use crate::shot::EspressoConfig;
        let mut c = Controller::new(EspressoConfig::default());
        let flow = presets().swap_remove(2);
        let json = serde_json::to_vec(&flow).unwrap();
        let mut saved = None;
        let status = apply_profile_upload(&mut c, Ok(json), |p| {
            saved = Some(p.name.clone());
            Ok(())
        });
        assert_eq!(status, ProfileStatus::ok("Flow 2 ml/s"));
        assert_eq!(c.config.profile, flow);
        assert_eq!(saved.as_deref(), Some("Flow 2 ml/s"));
    }

    #[test]
    fn rejected_upload_keeps_profile_and_skips_save() {
        use crate::shot::EspressoConfig;
        let mut c = Controller::new(EspressoConfig::default());
        let status = apply_profile_upload(&mut c, Ok(b"{nope".to_vec()), |_| panic!("must not save"));
        assert!(!status.ok);
        assert_eq!(status.active, "Classic 9 bar");
        let status = apply_profile_upload(&mut c, Err("chunk without a first chunk".into()), |_| panic!());
        assert_eq!(status.error.as_deref(), Some("chunk without a first chunk"));
    }

    #[test]
    fn failed_save_still_activates_and_says_so() {
        use crate::shot::EspressoConfig;
        let mut c = Controller::new(EspressoConfig::default());
        let json = serde_json::to_vec(&presets()[1]).unwrap();
        let status = apply_profile_upload(&mut c, Ok(json), |_| Err("flash full".into()));
        assert!(status.ok);
        assert_eq!(status.error.as_deref(), Some("active, but not saved: flash full"));
    }

    #[test]
    fn shot_commands_parse_and_report_state() {
        use crate::shot::EspressoConfig;
        assert_eq!(parse_shot_command(br#"{"command":"start"}"#), Ok(ShotCommand::Start));
        assert_eq!(parse_shot_command(br#"{"command":"stop"}"#), Ok(ShotCommand::Stop));
        assert!(parse_shot_command(br#"{"command":"explode"}"#).is_err());
        assert!(parse_shot_command(b"start").is_err());
        assert!(parse_shot_command(&[b' '; 200]).unwrap_err().contains("larger"));

        struct Io;
        impl MachineIo for Io {
            fn read_pressure(&mut self) -> anyhow::Result<f32> { Ok(0.0) }
            fn read_boiler_temp(&mut self) -> anyhow::Result<f32> { Ok(93.0) }
            fn read_flow(&mut self) -> anyhow::Result<crate::snapshot::Flow> {
                Ok(crate::snapshot::Flow { enter: 0.0, exit: 0.0 })
            }
            fn brew_switch(&mut self) -> bool { false }
            fn set_pump_power(&mut self, _: u8) {}
            fn set_valve(&mut self, _: bool) {}
            fn pump_clicks_per_second(&mut self) -> i32 { 0 }
        }
        let mut c = Controller::new(EspressoConfig::default());
        let status = apply_shot_command(&mut c, &mut Io, br#"{"command":"start"}"#);
        assert_eq!(status.to_json(), r#"{"ok":true,"state":"brewing"}"#);
        let status = apply_shot_command(&mut c, &mut Io, br#"{"command":"start"}"#);
        assert_eq!(status.to_json(), r#"{"ok":false,"state":"brewing","error":"a shot is already running"}"#);
        let status = apply_shot_command(&mut c, &mut Io, br#"{"command":"stop"}"#);
        assert_eq!(status.to_json(), r#"{"ok":true,"state":"finished"}"#);
    }

    #[test]
    fn status_json_shape() {
        assert_eq!(ProfileStatus::ok("Classic 9 bar").to_json(), r#"{"ok":true,"active":"Classic 9 bar"}"#);
        let e = ProfileStatus::error("Classic 9 bar", "phase 1: bad").to_json();
        assert_eq!(e, r#"{"ok":false,"active":"Classic 9 bar","error":"phase 1: bad"}"#);
    }
}
