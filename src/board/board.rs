use anyhow::Error;
use core::fmt;
use esp32_nimble::utilities::BleUuid;
use esp32_nimble::BLEService;
use esp32_nimble::{
    utilities::mutex, uuid128, BLEAdvertisementData, BLECharacteristic, BLEDevice, BLEServer,
    NimbleProperties,
};
use esp_idf_hal::adc::ADC2;
use esp_idf_hal::gpio::{
    AnyIOPin, AnyInputPin, AnyOutputPin, Gpio12, Gpio15, Gpio17, Gpio18, Gpio19, Gpio2, Gpio20, Gpio21, Gpio22, Gpio25, Gpio34, Gpio35, Gpio37, Gpio4, Gpio5, Input, Output, OutputPin, Pin, PinDriver, Pull
};
use esp_idf_hal::peripheral::Peripheral;
use esp_idf_hal::spi::config::{Config, MODE_0, MODE_1};
use esp_idf_hal::spi::{
    self, Spi, SpiDeviceDriver, SpiDriver, SpiDriverConfig, SpiError, SPI1, SPI2,
};
use esp_idf_hal::units::Hertz;
use esp_idf_svc::hal::modem::Modem;
use esp_idf_svc::hal::prelude::Peripherals;
use esp_idf_sys::{ble_uuid128_t, ble_uuid_any_t};
use log::info;
use max6675_hal::Max6675;
use serde_json::Map;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use crate::actuators::psm;

/// Name the machine advertises over BLE (kept short: adverts are 31 bytes).
pub const BLE_DEVICE_NAME: &str = "Annita";

#[derive(Debug, PartialEq)]
pub enum BoillerState {
    On,
    Off,
}

type SharedLed<'a> = Arc<Mutex<PinDriver<'a, Gpio2, esp_idf_hal::gpio::Output>>>;

// Initialize the shared LED state. You should initialize this at a place where you can ensure that the board is not borrowed mutably.

pub struct Board<'a> {
    pub modem: Modem,
    pub adc2: ADC2,
    pub pressure_pin: Gpio12,
    pub button_state: bool,
    pub pump: Gpio17,
    pub boiller: PinDriver<'a, Gpio18, Output>,
    pub three_way_valve: Arc<Mutex<PinDriver<'a, Gpio19, esp_idf_hal::gpio::Output>>>,
    pub temperature_sensor_one: Gpio20,
    pub temperature_sensor_two: Gpio21,
    // pub temperature_sensor_three: Gpio22,
    pub boiller_state: BoillerState,
    button: PinDriver<'a, Gpio25, Input>,
    pub ble_device: &'a mut BLEDevice, // pub bluetooth: BLEClient,
    pub ble_services: HashMap<String, Arc<mutex::Mutex<BLEService>>>,
    pub ble_characteristics: HashMap<String, Arc<mutex::Mutex<BLECharacteristic>>>,
    pub onboard_led: Arc<Mutex<PinDriver<'a, Gpio2, esp_idf_hal::gpio::Output>>>,
    pub max6675: Max6675<SpiDeviceDriver<'a, SpiDriver<'a>>, SpiError>,
}
impl<'a> Board<'a> {
    pub fn init() -> Result<Board<'a>, Error> {
        let mut ble_services = HashMap::new();
        let ble_characteristics = HashMap::new();
        let ble_device = setup_ble_server(&mut ble_services);
        thread::sleep(Duration::from_secs(5));
        let p = Peripherals::take()?;
        let adc2 = p.adc2;
        let modem = p.modem;
        let pressure_pin = p.pins.gpio12;
        let button_pin = p.pins.gpio25;
        let pump = p.pins.gpio17;
        let boiller_pin = p.pins.gpio18;
        let three_way_valve_pin = p.pins.gpio19;
        let temperature_sensor_one = p.pins.gpio20;
        let temperature_sensor_two = p.pins.gpio21;
        // let temperature_sensor_three = p.pins.gpio22;

        let mut max6675_sensor = Board::set_max6675(
            p.pins.gpio15,
            p.pins.gpio5,
            p.pins.gpio4,
            p.spi2,
            p.pins.gpio22,
        )?;

        match max6675_sensor.read_celsius() {
            Ok(temp) => {
                println!("read temp_1: {:}", temp);
            }
            Err(e) => {
                log::warn!("Failed to read temp_1 during init: {:?}", e);
            }
        }

        let onboard_led = Arc::new(Mutex::new(PinDriver::output(p.pins.gpio2)?));

        let mut button = PinDriver::input(button_pin).map_err(|e| {
            log::error!("Failed to init button pin: {:?}", e);
            e
        })?;
        button.set_pull(Pull::Down)?;
        let button_state = button.is_high();
        let mut boiller = PinDriver::output(boiller_pin)?;
        let boiller_state = match boiller.set_high() {
            Ok(()) => BoillerState::On,
            Err(_) => BoillerState::Off,
        };
        let zc_pin = p.pins.gpio33;
        let d0_pin = p.pins.gpio23;

        // Create the zero-crossing pin and control pin
        let zc = unsafe { AnyIOPin::new(zc_pin.pin()) };
        let d0 = unsafe { AnyOutputPin::new(d0_pin.pin()) };

        // Pulse skip modulation on the zero-crossing and triac pins
        // A missing zero-cross signal (e.g. on the bench without mains) disables
        // the pump but must not stop the rest of the board (BLE, sensors).
        if let Err(e) = psm::init(PinDriver::input(zc)?, PinDriver::output(d0)?) {
            log::error!("Pump disabled: {:?}", e);
        }

        let three_way_valve = Arc::new(Mutex::new(PinDriver::output(three_way_valve_pin)?));

        Ok(Board {
            adc2,
            pressure_pin,
            modem,
            button_state,
            button,
            pump,
            boiller,
            boiller_state,
            three_way_valve,
            temperature_sensor_one,
            temperature_sensor_two,
            // temperature_sensor_three,
            ble_device,
            ble_services,
            ble_characteristics,
            onboard_led,
            max6675: max6675_sensor,
        })
    }
    pub fn get_button_state(&self) -> bool {
        return self.button.is_high();
    }
    // TODO figure why the boiler pin is failign
    // pub fn set_boiler(&mut self, on_off: BoillerState) -> Result<(), EspError> {
    //     match on_off {
    //         BoillerState::On => {
    //             let set_high = self.boiller.set_high();
    //             self.boiller_state = BoillerState::On;
    //             return set_high;
    //         }
    //         BoillerState::Off => {
    //             self.boiller.is_set_low();
    //             self.boiller_state = BoillerState::Off;
    //             return Ok(());
    //         }
    //     }
    // }

    pub fn set_ble_service(
        &mut self,
        uuid_service: BleUuid,
        service_name: &str,
    ) -> Arc<mutex::Mutex<BLEService>> {
        let server = self.ble_device.get_server();
        let ble_advertiser = self.ble_device.get_advertising();

        let new_service = server.create_service(uuid_service);

        // Keep one stable device name; the newest service is advertised.
        if let Err(e) = ble_advertiser.lock().set_data(
            BLEAdvertisementData::new()
                .name(BLE_DEVICE_NAME)
                .add_service_uuid(uuid_service),
        ) {
            log::error!("Failed to set BLE advertisement for {}: {:?}", service_name, e);
        }
        self.ble_services
            .insert(String::from(service_name), new_service.clone());
        new_service
    }
    pub fn set_ble_characteristic(
        &mut self,
        service: Arc<mutex::Mutex<BLEService>>,
        uuid_characteristic: BleUuid,
        characteristic_name: &str,
        properties: NimbleProperties,
        initial_value: &[u8],
    ) -> Arc<mutex::Mutex<BLECharacteristic>> {
        let ble_advertiser = self.ble_device.get_advertising();
        // Create a characteristic to associate with created service
        //
        let new_characteristic = service
            .lock()
            .create_characteristic(uuid_characteristic, properties);

        // Modify characteristic value
        new_characteristic.lock().set_value(initial_value).notify();

        self.ble_characteristics.insert(
            String::from(characteristic_name),
            new_characteristic.clone(),
        );
        // Configure Advertiser Data
        new_characteristic
    }
    /// Send a snapshot to the app over the `snapshot_state` characteristic.
    pub fn publish_snapshot(&self, snapshot: &annita_core::snapshot::EspressoStateSnapshot) {
        let json = match serde_json::to_string(snapshot) {
            Ok(j) => j,
            Err(e) => {
                log::error!("Failed to serialize snapshot: {:?}", e);
                return;
            }
        };
        match self.ble_characteristics.get("snapshot_state") {
            Some(characteristic) => {
                characteristic.lock().set_value(json.as_bytes()).notify();
            }
            None => log::warn!("snapshot_state characteristic not registered yet"),
        }
    }

    pub fn set_three_way_valve_on(&mut self) {
        self.set_three_way_valve(true);
    }
    pub fn set_three_way_valve_off(&mut self) {
        self.set_three_way_valve(false);
    }
    fn set_three_way_valve(&mut self, open: bool) {
        let mut valve = match self.three_way_valve.lock() {
            Ok(v) => v,
            Err(poisoned) => poisoned.into_inner(),
        };
        let result = if open { valve.set_high() } else { valve.set_low() };
        if let Err(e) = result {
            log::error!("Failed to switch three-way valve (open={}): {:?}", open, e);
        }
    }

    fn set_max6675(
        so_pin: Gpio15,
        cs_pin: Gpio5,
        sck_pin: Gpio4,
        spi: SPI2,
        dummy_mosi:Gpio22,
    ) -> Result<Max6675<SpiDeviceDriver<'a, SpiDriver<'a>>, SpiError>, Error> {
        let config = Config::new().baudrate(Hertz(4_300_000)).data_mode(MODE_1);
        let sck_output = unsafe { AnyOutputPin::new(sck_pin.pin()) };
        let so_output = unsafe { AnyInputPin::new(so_pin.pin()) };

        let driver = SpiDriver::new::<SPI2>(
            spi,
            sck_output,
            dummy_mosi,
            Some(so_output),
            &SpiDriverConfig::new(),
        )?;

        let device = SpiDeviceDriver::new(driver, Some(cs_pin), &config)?;

        Max6675::new(device).map_err(|e| anyhow::anyhow!("Failed to init MAX6675: {:?}", e))
    }
}

impl<'a> fmt::Debug for Board<'a> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Board")
            .field("modem", &"Modem") // Assuming Modem doesn't implement Debug
            .field("adc2", &"ADC2") // Assuming ADC2 doesn't implement Debug
            .field("gpio2", &"self.gpio2")
            .field("button_state", &self.button_state)
            .finish()
    }
}

fn setup_ble_server(
    ble_services: &mut HashMap<String, Arc<mutex::Mutex<BLEService>>>,
) -> &'static mut BLEDevice {
    // Take ownership of device
    let ble_device = BLEDevice::take();

    // Obtain handle for peripheral advertiser
    let ble_advertiser = ble_device.get_advertising();

    // Obtain handle for server
    let server = ble_device.get_server();

    // Define server connect behaviour
    server.on_connect(|server, clntdesc| {
        // Print connected client data
        println!("{:?}", clntdesc);
        // Update connection parameters
        if let Err(e) = server.update_conn_params(clntdesc.conn_handle(), 24, 48, 0, 60) {
            log::error!("Failed to update BLE connection params: {:?}", e);
        }
    });

    // Define server disconnect behaviour
    server.on_disconnect(|_desc, _reason| {
        println!("Disconnected, back to advertising");
    });

    let heartbeat_uuid = uuid128!("9b574847-f706-436c-bed7-fc01eb0965c1");
    let heartbeat_service = server.create_service(heartbeat_uuid);
    ble_services.insert(String::from("heartbeat"), heartbeat_service.clone());

    if let Err(e) = ble_advertiser.lock().set_data(
        BLEAdvertisementData::new()
            .name(BLE_DEVICE_NAME)
            .add_service_uuid(heartbeat_uuid),
    ) {
        log::error!("Failed to set BLE advertisement: {:?}", e);
    }

    ble_device
}
