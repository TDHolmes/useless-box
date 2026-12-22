//! This example shows how to use PWM (Pulse Width Modulation) in the RP2040 chip.
//!
//! We demonstrate two ways of using PWM:
//! 1. Via config
//! 2. Via setting a duty cycle

#![no_std]
#![no_main]

use embassy_executor::Spawner;
use embassy_rp::Peri;
use embassy_rp::bind_interrupts;
use embassy_rp::peripherals::{USB, PIN_11, PIN_13, PWM_SLICE5, PWM_SLICE6};
use embassy_rp::usb::{Driver, InterruptHandler};
use embassy_rp::pwm::{Config, Pwm, SetDutyCycle};
use embassy_time::Timer;
use panic_halt as _;
use embassy_usb_logger;

bind_interrupts!(struct Irqs {
    USBCTRL_IRQ => InterruptHandler<USB>;
});

#[embassy_executor::main(executor = "embassy_rp::executor::Executor", entry = "cortex_m_rt::entry")]
async fn main(spawner: Spawner) {
    let p = embassy_rp::init(Default::default());
    spawner.spawn(pwm_red_led(p.PWM_SLICE6, p.PIN_13).unwrap());
    spawner.spawn(pwm_servo_motor(p.PWM_SLICE5, p.PIN_11).unwrap());

    let driver = Driver::new(p.USB, Irqs);
    spawner.spawn(logger_task(driver).unwrap());
}

#[embassy_executor::task]
async fn logger_task(driver: Driver<'static, USB>) {
   embassy_usb_logger::run!(1024, log::LevelFilter::Info, driver);
}

/// ramp the LED in brightness
#[embassy_executor::task]
async fn pwm_red_led(slice6: Peri<'static, PWM_SLICE6>, pin13: Peri<'static, PIN_13>) {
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
        log::info!("red LED duty: {} / {}", duty, pwm.max_duty_cycle());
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


/// Control a servo motor with PWM
#[embassy_executor::task]
async fn pwm_servo_motor(slice5: Peri<'static, PWM_SLICE5>, pin11: Peri<'static, PIN_11>) {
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

    const MIN_PERIOD_US: u32 = 500;
    const MAX_PERIOD_US: u32 = 2500;

    let mut period_us: u32 = MIN_PERIOD_US;
    let mut increment_us: i32 = 10;

    loop {
        // 500µs to 2500µs for -90 to 90 degree operation, 20ms period
        log::info!("servo duty: {} / 20_000", period_us);

        pwm.set_duty_cycle_fraction(period_us as u16, 20_000_u16).unwrap();
        Timer::after_millis(50).await;

        // at the limits, send it back the other way
        period_us = ((period_us as i32 + increment_us) as u32).clamp(MIN_PERIOD_US, MAX_PERIOD_US);
        if period_us >= MAX_PERIOD_US {
            increment_us = -10;
        }
        if period_us <= MIN_PERIOD_US {
            increment_us = 10;
        }
    }
}
