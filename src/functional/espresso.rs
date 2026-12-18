use crate::{
    actuators::pump::{set_pump_off, set_pump_pressure},
    board::board::Board,
    functional::espresso_state::{
        clear_snapshots, publish_snapshot, push_snapshot, EspressoStateSnapshot,
    },
};
use once_cell::sync::OnceCell;
use std::{sync::Mutex, time::Duration};

/// Control loop period during a shot. Kept above the MAX6675's ~220 ms
/// conversion time: reading it faster restarts the conversion and the
/// temperature never updates.
const SHOT_LOOP_PERIOD: Duration = Duration::from_millis(250);

#[derive(Debug, PartialEq)]
pub enum EspressoType {
    Double,
    Lungo,
    Single,
    Ristretto,
}

#[derive(Debug, PartialEq)]
pub enum InitialisationType {
    AnalogButton,
    Program,
}

#[derive(Debug)]
pub struct ShotConfig {
    grains_weight_in: f32,
    espresso_yield: Option<f32>,
    override_final_weight: Option<f32>,
    override_shot_time: Option<u32>,
    pressure: f32,
    flow_restriction: f32,
    // TODO create pressure profile and flow profile for the espresso machine.
    // pressure_profile
}
impl Default for ShotConfig {
    fn default() -> Self {
        ShotConfig {
            grains_weight_in: 16.0,
            espresso_yield: Some(2.0),
            pressure: 9.0,
            override_final_weight: None,
            override_shot_time: None,
            flow_restriction: 2.0,
        }
    }
}

#[derive(Debug)]
pub struct EspressoConfig {
    pub initialisation_type: InitialisationType,
    pub _shot_config: ShotConfig,
}

pub fn init_espresso_config() {
    let config = EspressoConfig {
        initialisation_type: InitialisationType::AnalogButton,
        _shot_config: ShotConfig::default(),
    };

    if ESPRESSO_CONFIG.set(Mutex::new(config)).is_err() {
        log::warn!("Espresso config was already initialized");
    }
}
static ESPRESSO_CONFIG: OnceCell<Mutex<EspressoConfig>> = OnceCell::new();

/// Brew while the brew button is held. The pump and valve are always switched
/// off when this returns, whether the button was released or a sensor failed.
pub fn do_analog_espresso(config: &EspressoConfig, board: &mut Board) {
    log::info!("Starting analog espresso");
    clear_snapshots();
    board.set_three_way_valve_on();

    while board.get_button_state() {
        let snapshot = match EspressoStateSnapshot::get_state(board) {
            Ok(s) => s,
            Err(e) => {
                log::error!("Aborting shot, failed to read sensors: {:?}", e);
                break;
            }
        };
        set_pump_pressure(
            &config._shot_config.pressure,
            &config._shot_config.flow_restriction,
            &snapshot,
        );
        publish_snapshot(board, &snapshot);
        push_snapshot(snapshot);
        std::thread::sleep(SHOT_LOOP_PERIOD);
    }

    set_pump_off();
    board.set_three_way_valve_off();
    log::info!("Espresso finished");
}

pub fn do_auto_espresso(config: &EspressoConfig) {
    // TODO make espresso with the programable things.
}

pub fn do_auto_espresso_with_pressure_profile(config: EspressoConfig) {
    // TODO make espresso with the programable things.
}

pub fn do_espresso(board: &mut Board) {
    if let Some(config_lock) = ESPRESSO_CONFIG.get() {
        let config = match config_lock.lock() {
            Ok(c) => c,
            Err(poisoned) => poisoned.into_inner(),
        };
        log::info!("config {:?}", config);
        match config.initialisation_type {
            InitialisationType::AnalogButton => do_analog_espresso(&config, board),
            InitialisationType::Program => do_auto_espresso(&config),
        }
    } else {
        log::error!("EspressoConfig is not initialized");
    }
}
