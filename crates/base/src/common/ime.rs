// Copyright (C) 2026 Xyragen
// Proprietary Software
// All Rights Reserved.
//
// Use of this software is permitted only as authorized
// under an applicable license agreement.
//
// Unauthorized copying, modification, or redistribution
// of the source code is prohibited.

//! Port of src/vs/base/common/ime.ts.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;

use crate::common::event::{Emitter, Event};

/// Input method editor state with a change event.
pub struct IMEImpl {
    on_did_change: Emitter<()>,
    enabled: AtomicBool,
}

impl Default for IMEImpl {
    fn default() -> Self {
        Self::new()
    }
}

impl IMEImpl {
    /// Creates the state with the IME enabled.
    pub fn new() -> Self {
        Self {
            on_did_change: Emitter::new(),
            enabled: AtomicBool::new(true),
        }
    }

    /// Returns the event that fires when the enabled state changes.
    pub fn on_did_change(&self) -> Event<()> {
        self.on_did_change.event()
    }

    /// Returns true when the IME is enabled.
    pub fn enabled(&self) -> bool {
        self.enabled.load(Ordering::SeqCst)
    }

    /// Enables the IME and fires the change event.
    pub fn enable(&self) {
        self.enabled.store(true, Ordering::SeqCst);
        self.on_did_change.fire(());
    }

    /// Disables the IME and fires the change event.
    pub fn disable(&self) {
        self.enabled.store(false, Ordering::SeqCst);
        self.on_did_change.fire(());
    }
}

/// Returns the shared IME state.
pub fn ime() -> &'static IMEImpl {
    static IME: OnceLock<IMEImpl> = OnceLock::new();
    IME.get_or_init(IMEImpl::new)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;
    use std::sync::Arc;

    #[test]
    fn enable_and_disable_fire_change_event() {
        let implementation = IMEImpl::new();
        assert!(implementation.enabled());
        let count = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&count);
        let subscription = implementation.on_did_change()(Arc::new(move |_| {
            counter.fetch_add(1, Ordering::SeqCst);
        }));

        implementation.disable();
        assert!(!implementation.enabled());
        implementation.enable();
        assert!(implementation.enabled());
        implementation.enable();
        assert_eq!(count.load(Ordering::SeqCst), 3);
        subscription.dispose();

        implementation.disable();
        assert_eq!(count.load(Ordering::SeqCst), 3);
        assert!(ime().enabled());
    }
}
