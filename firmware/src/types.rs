//! common types used across the project

use atomic_enum::atomic_enum;
use embassy_rp::gpio::Level;

#[derive(Debug, Copy, Clone)]
pub struct Percentage(pub u8);

pub const STEPPER_IN_BOX: Percentage = Percentage(0);
pub const STEPPER_PEEK: Percentage = Percentage(18);
pub const STEPPER_TOUCHING: Percentage = Percentage(89);
pub const STEPPER_SWITCH_OFF: Percentage = Percentage(100);

pub const SWITCH_OFF: PinState = PinState::PinLow;
pub const SWITCH_ON: PinState = PinState::PinHigh;

#[derive(Debug, PartialEq, Copy, Clone)]
pub enum StepperSpeed {
    Slow,
    Medium,
    Fast,
}

#[atomic_enum]
#[derive(PartialEq)]
pub enum PinState {
    PinLow,
    PinHigh,
}

impl From<Level> for PinState {
    fn from(value: Level) -> Self {
        match value {
            Level::Low => PinState::PinLow,
            Level::High => PinState::PinHigh,
        }
    }
}
