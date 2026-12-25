// servo motor No Load Speed:
// 4.8V - ≤0.15sec/60°
// 6.0V - ≤0.12sec/60°
//
// we'll be operating at ~3.7 - 4.2v (off of the LiPo battery), so lets assume
// it takes about 0.17sec / 60° (very rough linear approximation), so full rotation
// takes about half a second.
// experimentally, at around 5v it takes only like 0.3s for 180°

use embassy_time::{Duration, Timer};

use crate::{DEBOUNCED_SWITCH_STATE, stepper::Stepper, switch::wait_switch_for_change, types::*};

// we slice waits up into these durations (max) while looking to see if the switch has turned off "on its own"
const WAIT_SLICE: Duration = Duration::from_millis(100);

#[derive(Debug, PartialEq)]
enum WaitMethod {
    Movement,
    SwitchOff,
}

#[derive(Debug)]
pub struct StepperStep {
    stepper: Percentage,
    pause: Duration,
    wait_method: WaitMethod,
    speed: StepperSpeed,
}

pub async fn run_plan(plan: &[StepperStep], stepper: &mut Stepper<'_>) {
    for (step_num, s) in plan.iter().enumerate() {
        // move the stepper as requested, optionally waiting for about how long that movement should take
        log::info!("run_plan: step {} / {}", step_num, plan.len());
        let wait_for_movement = s.wait_method == WaitMethod::Movement;
        stepper
            .set(s.stepper, s.speed, wait_for_movement)
            .await
            .unwrap();

        // if this step is supposed to turn off the switch, wait for that to happen directly
        // instead of guessing at a servo movement time
        if s.wait_method == WaitMethod::SwitchOff {
            if DEBOUNCED_SWITCH_STATE.load(core::sync::atomic::Ordering::Acquire) == SWITCH_ON {
                wait_switch_for_change().await;
            }
        }

        // while we're pausing between steps, check if we should bail early due to the user
        // flipping the switch themselves
        let mut pause_duration = s.pause;
        while pause_duration >= WAIT_SLICE {
            Timer::after(WAIT_SLICE).await;
            pause_duration -= WAIT_SLICE;

            // did the user turn it off early? if so, start to put the servo back in the box and bail early
            if DEBOUNCED_SWITCH_STATE.load(core::sync::atomic::Ordering::Acquire) == SWITCH_OFF {
                stepper
                    .set(STEPPER_IN_BOX, StepperSpeed::Fast, false)
                    .await
                    .unwrap();
                return;
            }
        }
        Timer::after(pause_duration).await;
    }
}

pub const STEPPER_PLAN_SIMPLE_FAST: [StepperStep; 2] = [
    StepperStep {
        stepper: STEPPER_SWITCH_OFF,
        pause: Duration::from_secs(0),
        wait_method: WaitMethod::SwitchOff,
        speed: StepperSpeed::Fast,
    },
    StepperStep {
        stepper: STEPPER_IN_BOX,
        pause: Duration::from_secs(0),
        wait_method: WaitMethod::Movement,
        speed: StepperSpeed::Fast,
    },
];

pub const STEPPER_PLAN_SIMPLE_MEDIUM: [StepperStep; 2] = [
    StepperStep {
        stepper: STEPPER_SWITCH_OFF,
        pause: Duration::from_secs(0),
        wait_method: WaitMethod::SwitchOff,
        speed: StepperSpeed::Medium,
    },
    StepperStep {
        stepper: STEPPER_IN_BOX,
        pause: Duration::from_secs(0),
        wait_method: WaitMethod::Movement,
        speed: StepperSpeed::Medium,
    },
];

pub const STEPPER_PLAN_PEEK: [StepperStep; 3] = [
    StepperStep {
        stepper: STEPPER_PEEK,
        pause: Duration::from_millis(400),
        wait_method: WaitMethod::Movement,
        speed: StepperSpeed::Fast,
    },
    StepperStep {
        stepper: STEPPER_SWITCH_OFF,
        pause: Duration::from_millis(200),
        wait_method: WaitMethod::SwitchOff,
        speed: StepperSpeed::Fast,
    },
    StepperStep {
        stepper: STEPPER_IN_BOX,
        pause: Duration::from_secs(0),
        wait_method: WaitMethod::Movement,
        speed: StepperSpeed::Fast,
    },
];

pub const STEPPER_PLAN_PEEK_A_BOO: [StepperStep; 4] = [
    StepperStep {
        stepper: STEPPER_PEEK,
        pause: Duration::from_millis(500),
        wait_method: WaitMethod::Movement,
        speed: StepperSpeed::Medium,
    },
    StepperStep {
        stepper: STEPPER_IN_BOX,
        pause: Duration::from_secs(1),
        wait_method: WaitMethod::Movement,
        speed: StepperSpeed::Fast,
    },
    StepperStep {
        stepper: STEPPER_SWITCH_OFF,
        pause: Duration::from_millis(0),
        wait_method: WaitMethod::SwitchOff,
        speed: StepperSpeed::Fast,
    },
    StepperStep {
        stepper: STEPPER_IN_BOX,
        pause: Duration::from_secs(0),
        wait_method: WaitMethod::Movement,
        speed: StepperSpeed::Fast,
    },
];

pub const STEPPER_PLAN_SASSY_PAUSE: [StepperStep; 3] = [
    StepperStep {
        stepper: STEPPER_TOUCHING,
        pause: Duration::from_millis(1_500),
        wait_method: WaitMethod::Movement,
        speed: StepperSpeed::Fast,
    },
    StepperStep {
        stepper: STEPPER_SWITCH_OFF,
        pause: Duration::from_millis(200),
        wait_method: WaitMethod::SwitchOff,
        speed: StepperSpeed::Fast,
    },
    StepperStep {
        stepper: STEPPER_IN_BOX,
        pause: Duration::from_secs(0),
        wait_method: WaitMethod::Movement,
        speed: StepperSpeed::Fast,
    },
];

pub const STEPPER_PLANS: [&[StepperStep]; 5] = [
    &STEPPER_PLAN_SIMPLE_FAST,
    &STEPPER_PLAN_SIMPLE_MEDIUM,
    &STEPPER_PLAN_PEEK,
    &STEPPER_PLAN_PEEK_A_BOO,
    &STEPPER_PLAN_SASSY_PAUSE,
];

// TODO: refactor into separate crates
//
// #[cfg(test)]
// mod tests {
//     use super::*;

//     #[test]
//     fn test_add() {
//         assert_eq!(add(2, 3), 5);
//     }

// }
