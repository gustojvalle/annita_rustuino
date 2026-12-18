use anyhow::Result;
use esp32_nimble::{uuid128, NimbleProperties};
use esp_idf_hal::gpio::Gpio19;
use esp_idf_hal::gpio::Gpio2;
use esp_idf_hal::gpio::PinDriver;
use esp_idf_sys as _;
use esp_wifi_standard::board::board::Board;
use esp_wifi_standard::coffee_machine::config::CoffeeMachineConfig;
use esp_wifi_standard::functional::{self, espresso_state::EspressoStateSnapshot};
use esp_wifi_standard::{BOARD, ESPRESSO_SYSTEM_STACK};
use once_cell::sync::OnceCell;
use serde::Deserialize;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

#[derive(Deserialize)]
struct Res {
    led: Option<bool>,
}

static MACHINE_CONFIG: OnceCell<Arc<Mutex<CoffeeMachineConfig>>> = OnceCell::new();

/// How often the idle loop sends a sensor snapshot to the app.
const IDLE_SNAPSHOT_PERIOD: Duration = Duration::from_secs(1);

fn init_board() -> Result<()> {
    let board = Board::<'static>::init()?;
    BOARD
        .set(Arc::new(Mutex::new(board)))
        .map_err(|_| anyhow::anyhow!("BOARD already initialized"))
}

fn init_espresso_memory_stack() -> Result<()> {
    ESPRESSO_SYSTEM_STACK
        .set(Mutex::new(Vec::new()))
        .map_err(|_| anyhow::anyhow!("ESPRESSO_SYSTEM_STACK already initialized"))
}

fn init_machine_config(board: &mut Board) -> Result<()> {
    let machine_configuration = CoffeeMachineConfig::default(board)?;
    MACHINE_CONFIG
        .set(Arc::new(Mutex::new(machine_configuration)))
        .map_err(|_| anyhow::anyhow!("MACHINE_CONFIG already initialized"))
}

fn init_bluetooth(
    board: &mut Board,
    onboard_led: &mut Arc<Mutex<PinDriver<'static, Gpio2, esp_idf_hal::gpio::Output>>>,
    three_way_valve:&mut  Arc<Mutex<PinDriver<'static, Gpio19, esp_idf_hal::gpio::Output>>>,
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
    board.set_ble_characteristic(
        config_service.clone(),
        uuid128!("e0caff18-2598-4bac-86f7-50b06c3478a6"),
        "shot_config",
        NimbleProperties::READ
            | NimbleProperties::NOTIFY
            | NimbleProperties::INDICATE
            | NimbleProperties::WRITE,
        b"initializing configuration",
    );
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
    init_espresso_memory_stack()?;
    init_board()?;
    log::info!("Board initialized");

    let board_clone_main = BOARD
        .get()
        .ok_or_else(|| anyhow::anyhow!("BOARD not initialized"))?
        .clone();

    functional::espresso::init_espresso_config();

    let mut board_main = board_clone_main
        .lock()
        .map_err(|e| anyhow::anyhow!("Failed to lock BOARD: {:?}", e))?;

    init_machine_config(&mut board_main)?;
    let machine_config_string = {
        let machine_config = MACHINE_CONFIG
            .get()
            .ok_or_else(|| anyhow::anyhow!("MACHINE_CONFIG not initialized"))?;
        let machine_lock = machine_config
            .lock()
            .map_err(|e| anyhow::anyhow!("Failed to lock MACHINE_CONFIG: {:?}", e))?;
        serde_json::to_string(&*machine_lock)?
    };

    let mut onboard_led = board_main.onboard_led.clone();
    let mut three_way_valve = board_main.three_way_valve.clone();
    init_bluetooth(&mut board_main, &mut onboard_led, &mut three_way_valve);

    if let Some(config_char) = board_main.ble_characteristics.get("machine_configuration") {
        config_char
            .lock()
            .set_value(machine_config_string.as_bytes())
            .notify();
    } else {
        log::error!("machine_configuration characteristic not found");
    }

    log::info!("Starting main loop");
    let mut last_idle_snapshot = Instant::now() - IDLE_SNAPSHOT_PERIOD;

    loop {
        if board_main.get_button_state() {
            log::info!("Brew button pressed");
            functional::espresso::do_espresso(&mut board_main);
        } else if last_idle_snapshot.elapsed() >= IDLE_SNAPSHOT_PERIOD {
            // Keep the app's dashboard live while idle (temperature, pressure).
            last_idle_snapshot = Instant::now();
            match EspressoStateSnapshot::get_state(&mut board_main) {
                Ok(snapshot) => functional::espresso_state::publish_snapshot(&board_main, &snapshot),
                Err(e) => log::warn!("Failed to read idle snapshot: {:?}", e),
            }
        }

        thread::sleep(Duration::from_millis(100));
    }
}
