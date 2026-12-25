//! logic tracking the state of the switch

use core::sync::atomic::Ordering;

use embassy_rp::gpio::Input;
use embassy_sync::{blocking_mutex::raw::CriticalSectionRawMutex, signal::Signal};
use embassy_time::{Duration, TimeoutError, WithTimeout};

use crate::types::*;

#[repr(u8)]
#[derive(Debug, PartialEq, Copy, Clone)]
enum DebouncedState {
    Stable,
    Bouncing,
}

static DEBOUNCED_SWITCH_SIGNAL: Signal<CriticalSectionRawMutex, PinState> = Signal::new();

pub async fn wait_switch_for_change() -> PinState {
    DEBOUNCED_SWITCH_SIGNAL.wait().await
}

pub struct DebouncedSwitch<'a> {
    switch: Input<'a>,
    duration: Duration,
    state: DebouncedState, // atomic so we can have shared references
    debounced_level: &'a AtomicPinState,
    pending_level: PinState,
}

impl<'a> DebouncedSwitch<'a> {
    pub fn init(
        switch: Input<'a>,
        duration: Duration,
        pin_state: &'a AtomicPinState,
    ) -> DebouncedSwitch<'a> {
        DebouncedSwitch {
            switch,
            duration,
            state: DebouncedState::Stable,
            debounced_level: pin_state,
            pending_level: PinState::PinLow,
        }
    }

    async fn wait_for_edge(&mut self, timeout: Option<Duration>) -> Result<PinState, TimeoutError> {
        let current_level: PinState = self.switch.get_level().into();
        if current_level != self.pending_level {
            // the pin state has already changed at some point. an "edge" has already occurred
            return Ok(current_level.into());
        } else {
            // wait for an edge, potentially with a timeout (if we're still bouncing),
            // otherwise indefinitely (we're in steady state, waiting for user input).
            if let Some(timeout) = timeout {
                match self.switch.wait_for_any_edge().try_with_timeout(timeout) {
                    Some(fut) => {
                        fut.await?;
                    }

                    None => {
                        // the future failed, be conservative and say we timed out
                        return Err(TimeoutError);
                    }
                };
            } else {
                // wait indefinitely for the next edge
                self.switch.wait_for_any_edge().await;
            }
            return Ok(self.switch.get_level().into());
        }
    }

    pub async fn monitor(&mut self) -> ! {
        loop {
            log::info!(
                "switch debounce: monitor loop (pending_level={:?})",
                self.pending_level
            );
            let mut new_state = self.state;
            match self.state {
                DebouncedState::Stable => {
                    // once we see any edge, we're bouncing and need to wait for it to settle
                    self.pending_level = self.wait_for_edge(None).await.unwrap();
                    new_state = DebouncedState::Bouncing;
                }

                DebouncedState::Bouncing => {
                    match self.wait_for_edge(Some(self.duration)).await {
                        Ok(pin_state) => {
                            // no timeout, so an edge was seen. Still bouncing, keep waiting
                            self.pending_level = pin_state;
                        }

                        Err(_e) => {
                            // timeout, so no new edge was seen. This is the new stable value
                            new_state = DebouncedState::Stable;
                        }
                    };
                }
            }

            if new_state != self.state {
                log::info!(
                    "switch debounce: moving state {:?} -> {:?}",
                    self.state,
                    new_state
                );
                match new_state {
                    DebouncedState::Stable => {
                        // if we're moving into stable, store the new value
                        log::info!(
                            "switch debounce: new debounced state {:?}",
                            self.pending_level
                        );
                        self.debounced_level
                            .store(self.pending_level, Ordering::Release);

                        // let listeners know about the new value
                        DEBOUNCED_SWITCH_SIGNAL.signal(self.pending_level);
                    }
                    _ => {}
                }
                self.state = new_state;
            }
        }
    }
}
