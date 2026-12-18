//! Profile persistence in NVS flash, so the active profile survives reboots.

use annita_core::{
    ble_protocol::{parse_profile, MAX_MESSAGE_BYTES},
    profile::Profile,
};
use anyhow::Result;
use esp_idf_svc::nvs::{EspDefaultNvs, EspDefaultNvsPartition};

const NAMESPACE: &str = "annita";
/// NVS keys are at most 15 characters.
const ACTIVE_PROFILE_KEY: &str = "profile";

pub struct ProfileStore {
    nvs: EspDefaultNvs,
}

impl ProfileStore {
    pub fn new(partition: EspDefaultNvsPartition) -> Result<Self> {
        Ok(ProfileStore { nvs: EspDefaultNvs::new(partition, NAMESPACE, true)? })
    }

    /// The saved active profile, if there is a valid one.
    pub fn load_active(&self) -> Option<Profile> {
        let mut buf = vec![0u8; MAX_MESSAGE_BYTES + 1];
        match self.nvs.get_str(ACTIVE_PROFILE_KEY, &mut buf) {
            Ok(Some(json)) => match parse_profile(json.as_bytes()) {
                Ok(profile) => Some(profile),
                Err(e) => {
                    log::warn!("Ignoring saved profile: {e}");
                    None
                }
            },
            Ok(None) => None,
            Err(e) => {
                log::warn!("Failed to read saved profile: {:?}", e);
                None
            }
        }
    }

    pub fn save_active(&mut self, profile: &Profile) -> Result<()> {
        let json = serde_json::to_string(profile)?;
        self.nvs.set_str(ACTIVE_PROFILE_KEY, &json)?;
        Ok(())
    }
}
