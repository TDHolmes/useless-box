#![no_std]

pub mod stepper;
pub mod stepper_plan;
pub mod switch;
pub mod types;

pub static DEBOUNCED_SWITCH_STATE: types::AtomicPinState =
    types::AtomicPinState::new(types::PinState::PinLow);
