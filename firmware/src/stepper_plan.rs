

// servo motor No Load Speed:
// 4.8V - ≤0.15sec/60°
// 6.0V - ≤0.12sec/60°
//
// we'll be operating at ~3.7 - 4.2v (off of the LiPo battery), so lets assume
// it takes about 0.17sec / 60° (very rough linear approximation), so full rotation
// takes about half a second.
// experimentally, at around 5v it takes only like 0.3s for 180°

pub const STEPPER_ON_PERIOD_MIN_US: u16 = 500;
pub const STEPPER_ON_PERIOD_MAX_US: u16 = 2500;
pub const STEPPER_TOTAL_PERIOD_US: u16 = 20_000;

pub const STEPPER_IN_BOX_PERIOD_US: u16 = STEPPER_ON_PERIOD_MAX_US;
pub const STEPPER_TOUCHING_SWITCH_PERIOD_US: u16 = 1310;  // TODO: figure out
pub const STEPPER_SWITCH_OFF_PERIOD_US: u16 = 1180;       // TODO: figure out


#[derive(Debug)]
pub struct StepperFraction {
    num: u16,
    denom: u16,
}

impl StepperFraction {
    pub fn from_percent(percentage: u8) -> StepperFraction {
        StepperFraction { 
            num: (percentage as u16 * (STEPPER_ON_PERIOD_MAX_US - STEPPER_ON_PERIOD_MIN_US)) / 100_u16 + STEPPER_ON_PERIOD_MIN_US, 
            denom: STEPPER_TOTAL_PERIOD_US 
        }
    }
}

#[derive(Debug)]
pub struct StepperStep {
    stepper: StepperFraction,
    pause_us: u32,
}

pub const STEPPER_PLAN_SIMPLE: [StepperStep; 2] = [
    StepperStep { stepper: StepperFraction { num: 5, denom: 3}, pause_us: 4 },
    StepperStep { stepper: StepperFraction { num: 5, denom: 3}, pause_us: 4 },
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
