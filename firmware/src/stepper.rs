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
        speed: StepperSpeed,
        wait_for_movement: bool,
    ) -> Result<(), PwmError> {
        const DYNAMIC_RANGE: u32 =
            STEPPER_IN_BOX_PERIOD_US as u32 - STEPPER_SWITCH_OFF_PERIOD_US as u32;
        let num: u16 = (DYNAMIC_RANGE * (100_u8 - percentage.0) as u32 / 100_u32
            + STEPPER_SWITCH_OFF_PERIOD_US as u32) as u16;

        if speed == StepperSpeed::Fast {
            self.pwm_out
                .set_duty_cycle_fraction(num, STEPPER_TOTAL_PERIOD_US)?;

            if wait_for_movement {
                let distance: u32 = num.abs_diff(self.pwm_val).into();
                let delay_us: u64 =
                    (STEPPER_MOVEMENT_MICROSECONDS_PER_NUMERATOR_TICK * distance) as u64;
                log::debug!("stepper: waiting for movement, delaying {}us", delay_us);
                Timer::after_micros(delay_us).await;
            }
        } else {
            let per_step_delay_us = if speed == StepperSpeed::Medium {
                250
            } else {
                1000
            };

            let step_size: i16 = if self.pwm_val < num { 1 } else { -1 };
            let mut num_step = self.pwm_val;
            while num_step != num {
                self.pwm_out
                    .set_duty_cycle_fraction(num_step, STEPPER_TOTAL_PERIOD_US)?;
                Timer::after_micros(per_step_delay_us).await;
                num_step = num_step.checked_add_signed(step_size).unwrap();
            }
        }

        self.pwm_val = num;

        Ok(())
    }
}
