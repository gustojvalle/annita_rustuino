use annita_core::ble_protocol::{parse_profile, ChunkAssembler, ProfileStatus};
use annita_core::shot::{Controller, EspressoConfig, TICK_PERIOD};
use anyhow::Result;
use esp32_nimble::{uuid128, NimbleProperties};
use esp_idf_hal::gpio::Gpio19;
use esp_idf_hal::gpio::Gpio2;
use esp_idf_hal::gpio::PinDriver;
use esp_idf_sys as _;
use esp_wifi_standard::board::board::Board;
use esp_wifi_standard::board_io::BoardIo;
use esp_wifi_standard::coffee_machine::config::CoffeeMachineConfig;
use esp_wifi_standard::storage::ProfileStore;
use esp_idf_svc::nvs::EspDefaultNvsPartition;
use std::collections::VecDeque;
use serde::Deserialize;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

/// Whole profile uploads (or upload errors) from the BLE thread, handled by
/// the main loop between control ticks.
type ProfileInbox = Arc<Mutex<VecDeque<Result<Vec<u8>, String>>>>;
/// Uploads waiting beyond this are dropped (the app gets no status for them).
const MAX_PENDING_UPLOADS: usize = 4;

#[derive(Deserialize)]
struct Res {
    led: Option<bool>,
}

fn init_bluetooth(
    board: &mut Board,
    onboard_led: &mut Arc<Mutex<PinDriver<'static, Gpio2, esp_idf_hal::gpio::Output>>>,
    three_way_valve:&mut  Arc<Mutex<PinDriver<'static, Gpio19, esp_idf_hal::gpio::Output>>>,
    profile_inbox: ProfileInbox,
    initial_profile_status: &str,
) {
    let snapshot_service =
        board.set_ble_service(uuid128!("02550882-1f94-4b1e-a448-e2f7691ac386"), "snapshot");
    board.set_ble_characteristic(
        snapshot_service,
        uuid128!("799f64c7-362b-44b9-9413-2d2ee8e5a784"),
        "snapshot_state",
        NimbleProperties::READ | NimbleProperties::NOTIFY | NimbleProperties::INDICATE,
        b"initializing snapshot no measures yet",
    );

    let config_service = board.set_ble_service(
        uuid128!("497b30e0-c4be-4bca-8a38-cc74e84cd4ce"),
        "configuration",
    );
    // Profile upload: the app writes a profile in chunks (see
    // annita_core::ble_protocol); the value is a ProfileStatus JSON, notified
    // after every upload. (Was the unused "shot_config" characteristic.)
    let profile_characteristic = board.set_ble_characteristic(
        config_service.clone(),
        uuid128!("e0caff18-2598-4bac-86f7-50b06c3478a6"),
        "shot_profile",
        NimbleProperties::READ
            | NimbleProperties::NOTIFY
            | NimbleProperties::INDICATE
            | NimbleProperties::WRITE,
        initial_profile_status.as_bytes(),
    );
    let mut assembler = ChunkAssembler::new();
    profile_characteristic.lock().on_write(move |args| {
        let message = match assembler.push(args.recv_data()) {
            Ok(None) => return, // more chunks to come
            Ok(Some(bytes)) => Ok(bytes),
            Err(e) => Err(e),
        };
        let mut inbox = match profile_inbox.lock() {
            Ok(q) => q,
            Err(poisoned) => poisoned.into_inner(),
        };
        if inbox.len() < MAX_PENDING_UPLOADS {
            inbox.push_back(message);
        } else {
            log::warn!("Dropping profile upload: too many pending");
        }
    });
    let machine_config_publisher = board.set_ble_characteristic(
        config_service,
        uuid128!("35124b97-6292-4c46-ae49-21171df21527"),
        "machine_configuration",
        NimbleProperties::WRITE
            | NimbleProperties::READ
            | NimbleProperties::NOTIFY
            | NimbleProperties::INDICATE,
        b"initializing configuration",
    );

    let onboard_led_clone = onboard_led.clone();
    let three_way_valve_clone = three_way_valve.clone();
    machine_config_publisher.lock().on_write(move |val| {
        let mut onboard_led = match onboard_led_clone.lock() {
            Ok(led) => led,
            Err(e) => {
                log::error!("Failed to lock onboard_led: {:?}", e);
                return;
            }
        };
        let mut three_way_valve = match three_way_valve_clone.lock() {
            Ok(valve) => valve,
            Err(e) => {
                log::error!("Failed to lock three_way_valve: {:?}", e);
                return;
            }
        };
        log::info!(
            "Configuration recv_data: {:?}, current_data: {:?}",
            std::str::from_utf8(&mut val.recv_data()),
            std::str::from_utf8(&mut val.current_data())
        );

        // Try to parse the JSON data
        let json: Result<Res, serde_json::Error> = serde_json::from_slice(val.recv_data());
        match json {
            Ok(parsed_data) => {
                if let Some(led_enabled) = parsed_data.led {
                    let led_level = if led_enabled {
                        esp_idf_hal::gpio::Level::Low
                    } else {
                        esp_idf_hal::gpio::Level::High
                    };

                    if let Err(e) = onboard_led.set_level(led_level) {
                        log::error!("Failed to set LED level: {:?}", e);
                    }
                    if let Err(e) = three_way_valve.set_level(led_level) {
                        log::error!("Failed to set three way valve level: {:?}", e);
                    }
                }
            }
            Err(e) => {
                log::error!("Failed to deserialize JSON: {:?}", e);
            }
        }
    });

    match board.ble_device.get_advertising().lock().start() {
        Ok(_) => log::info!("Succesful ble init"),
        Err(err) => log::info!("Failed to init ble with error: {:?}", err),
    };
}

fn main() -> Result<()> {
    // Link patches and logging first, so nothing logged during init is lost.
    esp_idf_svc::sys::link_patches();
    esp_idf_svc::log::EspLogger::initialize_default();

    thread::sleep(Duration::from_secs(5));
    let mut board = Board::<'static>::init()?;
    log::info!("Board initialized");

    let machine_config = CoffeeMachineConfig::default(&mut board)?;
    let machine_config_string = serde_json::to_string(&machine_config)?;

    // Saved profile from flash, if any; otherwise the default ("Classic 9 bar").
    let mut store = match EspDefaultNvsPartition::take()
        .map_err(anyhow::Error::from)
        .and_then(ProfileStore::new)
    {
        Ok(store) => Some(store),
        Err(e) => {
            log::error!("Profile storage unavailable, uploads won't survive a reboot: {:?}", e);
            None
        }
    };
    let mut espresso_config = EspressoConfig::default();
    if let Some(profile) = store.as_ref().and_then(|s| s.load_active()) {
        log::info!("Loaded saved profile '{}'", profile.name);
        espresso_config.profile = profile;
    }
    // Shot control lives in annita-core; the same Controller runs in the simulator.
    let mut controller = Controller::new(espresso_config);

    let profile_inbox: ProfileInbox = Arc::new(Mutex::new(VecDeque::new()));
    let initial_status = ProfileStatus::ok(&controller.config.profile.name).to_json();
    let mut onboard_led = board.onboard_led.clone();
    let mut three_way_valve = board.three_way_valve.clone();
    init_bluetooth(
        &mut board,
        &mut onboard_led,
        &mut three_way_valve,
        profile_inbox.clone(),
        &initial_status,
    );

    if let Some(config_char) = board.ble_characteristics.get("machine_configuration") {
        config_char
            .lock()
            .set_value(machine_config_string.as_bytes())
            .notify();
    } else {
        log::error!("machine_configuration characteristic not found");
    }

    log::info!("Starting main loop");

    loop {
        handle_profile_uploads(&profile_inbox, &mut controller, store.as_mut(), &board);
        if let Some(snapshot) = controller.tick(&mut BoardIo(&mut board)) {
            board.publish_snapshot(&snapshot);
        }
        thread::sleep(TICK_PERIOD);
    }
}

/// Apply profiles uploaded over BLE: validate, use for the next shot, save to
/// flash, and notify the app with a ProfileStatus.
fn handle_profile_uploads(
    inbox: &ProfileInbox,
    controller: &mut Controller,
    mut store: Option<&mut ProfileStore>,
    board: &Board,
) {
    let uploads: Vec<_> = match inbox.lock() {
        Ok(mut q) => q.drain(..).collect(),
        Err(poisoned) => poisoned.into_inner().drain(..).collect(),
    };
    for upload in uploads {
        let status = match upload.and_then(|bytes| parse_profile(&bytes)) {
            Ok(profile) => {
                let name = profile.name.clone();
                match controller.set_profile(profile) {
                    Ok(()) => {
                        log::info!("Profile '{}' uploaded; used from the next shot", name);
                        let saved = match store.as_deref_mut() {
                            Some(s) => s.save_active(&controller.config.profile).map_err(|e| format!("{e:?}")),
                            None => Err("no flash storage".into()),
                        };
                        match saved {
                            Ok(()) => ProfileStatus::ok(&name),
                            Err(e) => {
                                log::error!("Profile active but not saved: {e}");
                                ProfileStatus {
                                    error: Some(format!("active, but not saved: {e}")),
                                    ..ProfileStatus::ok(&name)
                                }
                            }
                        }
                    }
                    Err(e) => ProfileStatus::error(&controller.config.profile.name, e),
                }
            }
            Err(e) => {
                log::warn!("Rejected profile upload: {e}");
                ProfileStatus::error(&controller.config.profile.name, e)
            }
        };
        match board.ble_characteristics.get("shot_profile") {
            Some(c) => {
                c.lock().set_value(status.to_json().as_bytes()).notify();
            }
            None => log::error!("shot_profile characteristic not registered"),
        }
    }
}
