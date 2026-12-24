//! This example shows how to use PWM (Pulse Width Modulation) in the RP2040 chip.
//!
//! We demonstrate two ways of using PWM:
//! 1. Via config
//! 2. Via setting a duty cycle

#![no_std]
#![no_main]

use core::sync::atomic::Ordering;

use embassy_executor::Spawner;
use embassy_rp::Peri;
use embassy_rp::peripherals::{PWM_SLICE5, PWM_SLICE6, USB};
use embassy_rp::pwm::{Config, Pwm, SetDutyCycle};
use embassy_rp::usb;
use embassy_rp::{bind_interrupts, gpio};
use embassy_time::{Duration, Timer};
use embassy_usb_logger;
use gpio::{Input, Pull};
use panic_halt as _;

use useless_box::{stepper_plan as sp, switch};

type SwitchPinIn = embassy_rp::peripherals::PIN_7;
type ServoPinOut = embassy_rp::peripherals::PIN_11;
type RedLEDOut = embassy_rp::peripherals::PIN_13;

bind_interrupts!(struct Irqs {
    USBCTRL_IRQ => usb::InterruptHandler<USB>;
});

static DEBOUNCED_PIN_STATE: switch::AtomicPinState =
    switch::AtomicPinState::new(switch::PinState::PinLow);

#[embassy_executor::main(
    executor = "embassy_rp::executor::Executor",
    entry = "cortex_m_rt::entry"
)]
async fn main(spawner: Spawner) {
    let p = embassy_rp::init(Default::default());

    let driver = usb::Driver::new(p.USB, Irqs);
    spawner.spawn(logger_task(driver).unwrap());

    spawner.spawn(pwm_red_led(p.PWM_SLICE6, p.PIN_13).unwrap());
    spawner.spawn(pwm_servo_motor(p.PWM_SLICE5, p.PIN_11).unwrap());
    spawner.spawn(monitor_switch(p.PIN_7).unwrap());
}

#[embassy_executor::task]
async fn logger_task(driver: usb::Driver<'static, USB>) {
    embassy_usb_logger::run!(1024, log::LevelFilter::Debug, driver);
}

/// ramp the LED in brightness
#[embassy_executor::task]
async fn pwm_red_led(slice6: Peri<'static, PWM_SLICE6>, pin13: Peri<'static, RedLEDOut>) {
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
    let mut incr: i32 = 10;

    // 0 - 100% and back again
    loop {
        // log::info!("red LED duty: {} / {}", duty, pwm.max_duty_cycle());
        pwm.set_duty_cycle(duty as u16).unwrap();
        Timer::after_millis(50).await;

        duty = (duty + incr).clamp(0, pwm.max_duty_cycle() as i32);
        if duty as u16 >= pwm.max_duty_cycle() {
            incr = -10;
        } else if duty <= incr.abs() {
            incr = 10;
        }
    }
}

#[embassy_executor::task]
async fn monitor_switch(switch_pin: Peri<'static, SwitchPinIn>) {
    let switch_input = Input::new(switch_pin, Pull::None);

    let mut switch = switch::DebouncedSwitch::init(
        switch_input,
        Duration::from_millis(20),
        &DEBOUNCED_PIN_STATE,
    );

    switch.monitor().await
}

/// Control a servo motor with PWM
#[embassy_executor::task]
async fn pwm_servo_motor(slice5: Peri<'static, PWM_SLICE5>, pin11: Peri<'static, ServoPinOut>) {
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

    let mut pwm = Pwm::new_output_b(slice5, pin11, c.clone());

    loop {
        //
        if DEBOUNCED_PIN_STATE.load(Ordering::Acquire) == switch::PinState::PinLow {
            pwm.set_duty_cycle_fraction(sp::STEPPER_IN_BOX_PERIOD_US as u16, 20_000_u16)
                .unwrap();
        } else {
            pwm.set_duty_cycle_fraction(sp::STEPPER_SWITCH_OFF_PERIOD_US as u16, 20_000_u16)
                .unwrap();
        }
        Timer::after_millis(100).await;
    }
}
