//! another implementation of a "most useless box"

#![no_std]
#![no_main]

use embassy_executor::Spawner;
use embassy_rp::Peri;
use embassy_rp::peripherals::USB;
use embassy_rp::pwm::{Config, Pwm};
use embassy_rp::rom_data::reset_to_usb_boot;
use embassy_rp::usb;
use embassy_rp::{bind_interrupts, gpio};
use embassy_time::{Duration, Instant, Timer};
use embassy_usb::class::cdc_acm::{CdcAcmClass, State};
use embassy_usb_logger;
use embassy_usb_logger::ReceiverHandler;
use gpio::{Input, Pull};
use panic_halt as _;

use rand::SeedableRng;
use rand::seq::IndexedRandom;
use useless_box::stepper_plan::STEPPER_PLANS;
use useless_box::switch::wait_switch_for_change;
use useless_box::{DEBOUNCED_SWITCH_STATE, stepper::Stepper, stepper_plan as sp, switch, types::*};

type SwitchPinIn = embassy_rp::peripherals::PIN_7; // pin 5 on feather silkscreen
type ServoPinOut = embassy_rp::peripherals::PIN_11; // pin 11 on feather silkscreen
type RedLEDOut = embassy_rp::peripherals::PIN_13;

type ServoPWMSlice = embassy_rp::peripherals::PWM_SLICE5;

bind_interrupts!(struct Irqs {
    USBCTRL_IRQ => usb::InterruptHandler<USB>;
});

struct Handler;

impl ReceiverHandler for Handler {
    async fn handle_data(&self, data: &[u8]) {
        if let Ok(data) = str::from_utf8(data) {
            let data = data.trim();

            if data == "q" {
                reset_to_usb_boot(0, 0); // Restart the chip
            }
        }
    }

    fn new() -> Self {
        Self
    }
}

#[embassy_executor::main(
    executor = "embassy_rp::executor::Executor",
    entry = "cortex_m_rt::entry"
)]
async fn main(spawner: Spawner) {
    let p = embassy_rp::init(Default::default());

    let driver = usb::Driver::new(p.USB, Irqs);
    spawner.spawn(logger_task(driver).unwrap());

    spawner.spawn(heartbeat(p.PIN_13).unwrap());
    spawner.spawn(pwm_servo_motor(p.PWM_SLICE5, p.PIN_11).unwrap());
    spawner.spawn(monitor_switch(p.PIN_7).unwrap());
}

#[embassy_executor::task]
async fn logger_task(driver: usb::Driver<'static, USB>) {
    let mut config = embassy_usb::Config::new(0xc0de, 0xcafe); // Keep the current VID/PID
    config.manufacturer = Some("Holmies");
    config.product = Some("Most Useless Box");
    config.serial_number = Some("box-001");
    config.max_power = 100;
    config.max_packet_size_0 = 64;

    let mut config_descriptor = [0; 128];
    let mut bos_descriptor = [0; 16];
    let mut msos_descriptor = [0; 256];
    let mut control_buf = [0; 64];
    let mut cdc_state = State::new();

    let mut builder = embassy_usb::Builder::new(
        driver,
        config,
        &mut config_descriptor,
        &mut bos_descriptor,
        &mut msos_descriptor,
        &mut control_buf,
    );

    let class = CdcAcmClass::new(&mut builder, &mut cdc_state, 64);
    let mut device = builder.build();

    let logger = embassy_usb_logger::with_class!(1024, log::LevelFilter::Debug, class, Handler);
    embassy_futures::join::join(device.run(), logger).await;
}

/// blink a simple heartbeat to show we aren't wedged/panicked
#[embassy_executor::task]
async fn heartbeat(pin13: Peri<'static, RedLEDOut>) {
    let mut red_led = gpio::Output::new(pin13, gpio::Level::Low);
    loop {
        Timer::after_secs(3).await;
        red_led.set_high();
        Timer::after_millis(50).await;
        red_led.set_low();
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

    let mut rng_opt: Option<rand::rngs::SmallRng> = None;
    let pwm = Pwm::new_output_b(slice5, pin11, c.clone());
    let mut stepper = Stepper::new(pwm);

    loop {
        let new_pin_state = wait_switch_for_change().await;
        if new_pin_state == PinState::PinLow {
            stepper
                .set(STEPPER_IN_BOX, StepperSpeed::Fast, true)
                .await
                .unwrap();
        } else {
            let rng = rng_opt.get_or_insert_with(|| {
                let seed = Instant::now().as_micros();
                log::info!("seeding RNG with {}", seed);
                rand::rngs::SmallRng::seed_from_u64(seed)
            });
            let plan = STEPPER_PLANS.choose(rng).unwrap();
            sp::run_plan(plan, &mut stepper).await;
        }
    }
}
