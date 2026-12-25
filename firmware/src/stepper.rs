//! abstraction of a stepper motor

use crate::types::*;
use embassy_rp::pwm::{Pwm, PwmError, SetDutyCycle};
use embassy_time::Timer;

// const STEPPER_ON_PERIOD_MIN_US: u16 = 500;
const STEPPER_ON_PERIOD_MAX_US: u16 = 2500;
const STEPPER_TOTAL_PERIOD_US: u16 = 20_000;

pub const STEPPER_IN_BOX_PERIOD_US: u16 = STEPPER_ON_PERIOD_MAX_US;
pub const STEPPER_TOUCHING_SWITCH_PERIOD_US: u16 = 1310;
pub const STEPPER_SWITCH_OFF_PERIOD_US: u16 = 1180;

const STEPPER_MOVEMENT_MICROSECONDS_PER_NUMERATOR_TICK: u32 = 200;

pub struct Stepper<'d> {
    pwm_out: Pwm<'d>,
    pwm_val: u16,
}

impl<'d> Stepper<'d> {
    pub fn new(pwm: Pwm<'d>) -> Self {
        Self {
            pwm_out: pwm,
            pwm_val: STEPPER_IN_BOX_PERIOD_US,
        }
    }

    pub async fn set(
        &mut self,
        percentage: Percentage,
        wait_for_movement: bool,
    ) -> Result<(), PwmError> {
        const DYNAMIC_RANGE: u32 =
            STEPPER_IN_BOX_PERIOD_US as u32 - STEPPER_SWITCH_OFF_PERIOD_US as u32;
        let num: u16 = (DYNAMIC_RANGE * (100_u8 - percentage.0) as u32 / 100_u32
            + STEPPER_SWITCH_OFF_PERIOD_US as u32) as u16;

        self.pwm_out
            .set_duty_cycle_fraction(num, STEPPER_TOTAL_PERIOD_US)?;

        if wait_for_movement {
            let distance: u32 = num.abs_diff(self.pwm_val).into();
            let delay_us: u64 =
                (STEPPER_MOVEMENT_MICROSECONDS_PER_NUMERATOR_TICK * distance) as u64;
            log::debug!("stepper: waiting for movement, delaying {}us", delay_us);
            Timer::after_micros(delay_us).await;
        }

        self.pwm_val = num;

        Ok(())
    }
}
