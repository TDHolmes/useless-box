//! another implementation of a "most useless box"

#![no_std]
#![no_main]

use embassy_executor::Spawner;
use embassy_rp::Peri;
use embassy_rp::peripherals::USB;
use embassy_rp::pwm::{Config, Pwm, SetDutyCycle};
use embassy_rp::{bind_interrupts, gpio, usb};
use embassy_time::{Duration, Instant, Timer};
use embassy_usb::class::cdc_acm;
use embassy_usb::class::hid::{
    Config as HidConfig, HidBootProtocol, HidSubclass, HidWriter, State as HidState,
};
use embassy_usb::{Builder, Config as UsbConfig};
use embassy_usb_logger;
use gpio::{Input, Pull};
use panic_halt as _;

use rand::SeedableRng;
use rand::seq::IndexedRandom;
use useless_box::stepper_plan::STEPPER_PLANS;
use useless_box::switch::wait_switch_for_change;
use useless_box::{DEBOUNCED_SWITCH_STATE, stepper::Stepper, stepper_plan as sp, switch, types::*};

type SwitchPinIn = embassy_rp::peripherals::PIN_7;
type ServoPinOut = embassy_rp::peripherals::PIN_11;
type RedLEDOut = embassy_rp::peripherals::PIN_13;

type ServoPWMSlice = embassy_rp::peripherals::PWM_SLICE5;
type RedLEDPWMSlice = embassy_rp::peripherals::PWM_SLICE6;

const BATTERY_REPORT_DESCRIPTOR: &[u8] = &[
    0x05, 0x06, // Usage Page (Generic Device Controls)
    0x09, 0x20, // Usage (Battery Strength)
    0xa1, 0x01, // Collection (Application)
    0x15, 0x00, // Logical Minimum (0)
    0x25, 0x64, // Logical Maximum (100)
    0x75, 0x08, // Report Size (8 bits)
    0x95, 0x01, // Report Count (1)
    0x81, 0x02, // Input (Data, Variable, Absolute)
    0xc0, // End Collection
];

const BATTERY_PERCENT: u8 = 100;

bind_interrupts!(struct Irqs {
    USBCTRL_IRQ => usb::InterruptHandler<USB>;
});

#[embassy_executor::main(
    executor = "embassy_rp::executor::Executor",
    entry = "cortex_m_rt::entry"
)]
async fn main(spawner: Spawner) {
    let p = embassy_rp::init(Default::default());

    let driver = usb::Driver::new(p.USB, Irqs);
    spawner.spawn(usb_task(driver).unwrap());

    spawner.spawn(pwm_red_led(p.PWM_SLICE6, p.PIN_13).unwrap());
    spawner.spawn(pwm_servo_motor(p.PWM_SLICE5, p.PIN_11).unwrap());
    spawner.spawn(monitor_switch(p.PIN_7).unwrap());
}

#[embassy_executor::task]
async fn usb_task(driver: usb::Driver<'static, USB>) {
    let mut config = UsbConfig::new(0xc0de, 0xcafe);
    config.manufacturer = Some("Holmies");
    config.product = Some("Most Useless Box");
    config.max_power = 100;
    config.max_packet_size_0 = 64;

    let mut config_descriptor = [0; 256];
    let mut bos_descriptor = [0; 16];
    let mut control_buf = [0; 64];
    let mut cdc_state = cdc_acm::State::new();
    let mut hid_state = HidState::new();

    let mut builder = Builder::new(
        driver,
        config,
        &mut config_descriptor,
        &mut bos_descriptor,
        &mut [],
        &mut control_buf,
    );

    let cdc_class = cdc_acm::CdcAcmClass::new(&mut builder, &mut cdc_state, 64);
    let mut battery_writer = HidWriter::<_, 1>::new(
        &mut builder,
        &mut hid_state,
        HidConfig {
            report_descriptor: BATTERY_REPORT_DESCRIPTOR,
            request_handler: None,
            poll_ms: 100,
            max_packet_size: 1,
            hid_subclass: HidSubclass::No,
            hid_boot_protocol: HidBootProtocol::None,
        },
    );

    let logger_fut = embassy_usb_logger::with_class!(1024, log::LevelFilter::Debug, cdc_class);
    let mut usb = builder.build();

    let battery_fut = async {
        battery_writer.ready().await;
        loop {
            if let Err(error) = battery_writer.write(&[BATTERY_PERCENT]).await {
                log::warn!("Failed to send battery report: {:?}", error);
                battery_writer.ready().await;
            }
            Timer::after_secs(1).await;
        }
    };

    embassy_futures::join::join(
        usb.run(),
        embassy_futures::join::join(logger_fut, battery_fut),
    )
    .await;
}

/// ramp the LED in brightness
#[embassy_executor::task]
async fn pwm_red_led(slice6: Peri<'static, RedLEDPWMSlice>, pin13: Peri<'static, RedLEDOut>) {
    // If we aim for a specific frequency, here is how we can calculate the top value.
    // The top value sets the period of the PWM cycle, so a counter goes from 0 to top and then wraps around to 0.
    // Every such wraparound is one PWM cycle. So here is how we get 20KHz:
    let desired_freq_hz = 20_000;
    let clock_freq_hz = embassy_rp::clocks::clk_sys_freq();
    let divider = 16u8;
    let period = (clock_freq_hz / (desired_freq_hz * divider as u32)) as u16 - 1;

    let mut c = Config::default();
    c.top = period;
    c.divider = divider.into();

    let mut pwm = Pwm::new_output_b(slice6, pin13, c.clone());
    let mut duty: i32 = 0;
    let mut incr: i32 = 25;

    // 0 - 100% and back again
    loop {
        // log::info!("red LED duty: {} / {}", duty, pwm.max_duty_cycle());
        pwm.set_duty_cycle(duty as u16).unwrap();
        Timer::after_millis(50).await;

        duty = (duty + incr).clamp(0, pwm.max_duty_cycle() as i32);
        if duty as u16 >= pwm.max_duty_cycle() {
            incr = -25;
        } else if duty <= incr.abs() {
            incr = 25;
        }
    }
}

#[embassy_executor::task]
async fn monitor_switch(switch_pin: Peri<'static, SwitchPinIn>) {
    let switch_input = Input::new(switch_pin, Pull::None);

    let mut switch = switch::DebouncedSwitch::init(
        switch_input,
        Duration::from_millis(20),
        &DEBOUNCED_SWITCH_STATE,
    );

    switch.monitor().await
}

/// Control a servo motor with PWM
#[embassy_executor::task]
async fn pwm_servo_motor(slice5: Peri<'static, ServoPWMSlice>, pin11: Peri<'static, ServoPinOut>) {
    // If we aim for a specific frequency, here is how we can calculate the top value.
    // The top value sets the period of the PWM cycle, so a counter goes from 0 to top and then wraps around to 0.
    // Every such wraparound is one PWM cycle. So here is how we get 20KHz:
    let desired_freq_hz = 50;
    let clock_freq_hz = embassy_rp::clocks::clk_sys_freq();
    let divider = 64u8;
    let period = (clock_freq_hz / (desired_freq_hz * divider as u32)) as u16 - 1;

    let mut c = Config::default();
    c.top = period;
    c.divider = divider.into();

    let pwm = Pwm::new_output_b(slice5, pin11, c.clone());
    let mut stepper = Stepper::new(pwm);

    loop {
        let new_pin_state = wait_switch_for_change().await;
        if new_pin_state == PinState::PinLow {
            stepper.set(STEPPER_IN_BOX, true).await.unwrap();
        } else {
            let mut rng = rand::rngs::SmallRng::seed_from_u64(Instant::now().as_micros());
            let plan = STEPPER_PLANS.choose(&mut rng).unwrap();
            sp::run_plan(plan, &mut stepper).await;
        }
    }
}
