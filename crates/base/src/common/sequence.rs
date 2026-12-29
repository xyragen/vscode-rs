// Copyright (C) 2026 Xyragen
// Proprietary Software
// All Rights Reserved.
//
// Use of this software is permitted only as authorized
// under an applicable license agreement.
//
// Unauthorized copying, modification, or redistribution
// of the source code is prohibited.

//! Port of src/vs/base/common/sequence.ts.

use std::sync::Mutex;

use crate::common::arrays::Splice;
use crate::common::event::{Emitter, Event};

/// Sequence of elements that fires an event for every splice.
pub struct Sequence<T: Clone + 'static> {
    elements: Mutex<Vec<T>>,
    on_did_splice: Emitter<Splice<T>>,
}

impl<T: Clone + 'static> Default for Sequence<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: Clone + 'static> Sequence<T> {
    /// Creates an empty sequence.
    pub fn new() -> Self {
        Self {
            elements: Mutex::new(Vec::new()),
            on_did_splice: Emitter::new(),
        }
    }

    /// Returns a copy of the elements.
    pub fn elements(&self) -> Vec<T> {
        self.elements.lock().unwrap().clone()
    }

    /// Returns the event that fires after every splice.
    pub fn on_did_splice(&self) -> Event<Splice<T>> {
        self.on_did_splice.event()
    }

    /// Replaces `delete_count` elements at `start` with the new items and fires the event.
    pub fn splice(&self, start: usize, delete_count: usize, to_insert: Vec<T>) {
        {
            let mut elements = self.elements.lock().unwrap();
            let start_index = start.min(elements.len());
            let end_index = (start_index + delete_count).min(elements.len());
            elements.splice(start_index..end_index, to_insert.clone());
        }
        self.on_did_splice.fire(Splice {
            start,
            delete_count,
            to_insert,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex as StdMutex};

    #[test]
    fn sequence_splices_and_fires_events() {
        let sequence: Sequence<i32> = Sequence::new();
        let splices = Arc::new(StdMutex::new(Vec::new()));
        let splices_inner = splices.clone();
        let count = Arc::new(AtomicUsize::new(0));
        let count_inner = count.clone();
        let handle = sequence.on_did_splice()(Arc::new(move |splice: &Splice<i32>| {
            count_inner.fetch_add(1, Ordering::SeqCst);
            splices_inner.lock().unwrap().push((
                splice.start,
                splice.delete_count,
                splice.to_insert.clone(),
            ));
        }));

        sequence.splice(0, 0, vec![1, 2, 3]);
        assert_eq!(sequence.elements(), vec![1, 2, 3]);
        sequence.splice(1, 1, vec![9]);
        assert_eq!(sequence.elements(), vec![1, 9, 3]);
        sequence.splice(10, 5, vec![4]);
        assert_eq!(sequence.elements(), vec![1, 9, 3, 4]);

        assert_eq!(count.load(Ordering::SeqCst), 3);
        let recorded = splices.lock().unwrap();
        assert_eq!(recorded[0], (0, 0, vec![1, 2, 3]));
        assert_eq!(recorded[1], (1, 1, vec![9]));
        assert_eq!(recorded[2], (10, 5, vec![4]));
        handle.dispose();
    }
}
