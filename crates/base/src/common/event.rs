// Copyright (C) 2026 Xyragen
// Proprietary Software
// All Rights Reserved.
//
// Use of this software is permitted only as authorized
// under an applicable license agreement.
//
// Unauthorized copying, modification, or redistribution
// of the source code is prohibited.

//! Port of src/vs/base/common/event.ts.
//!
//! The port keeps the same building blocks as the TypeScript code: an event is a subscription
//! function that returns a disposable, and an emitter owns the listeners and fires values.
//! Timers use background threads because Rust has no event loop. The observable, chain, async
//! emitter and DOM or node bridge helpers from the original file are not ported yet.

use std::collections::VecDeque;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::Duration;

use crate::common::errors::{error_object, on_unexpected_error, panic_message, ErrorObject};
use crate::common::lifecycle::{
    combined_disposable, disposable_none, to_disposable, Disposable, DisposableHandle,
};

/// Listener called for every event value.
pub type Listener<T> = Arc<dyn Fn(&T) + Send + Sync>;

/// An event with one parameter value that can be subscribed to. Calling it adds a listener and
/// returns a disposable that removes the listener.
pub type Event<T> = Arc<dyn Fn(Listener<T>) -> DisposableHandle + Send + Sync>;

/// Convenience helper to build a [`Listener`] from a closure.
pub fn listener<T, F>(callback: F) -> Listener<T>
where
    F: Fn(&T) + Send + Sync + 'static,
{
    Arc::new(callback)
}

/// Callback without parameters used by the emitter options.
pub type EmitterCallback = Arc<dyn Fn() + Send + Sync>;

/// Callback for errors thrown by listeners.
pub type EmitterErrorCallback = Arc<dyn Fn(ErrorObject) + Send + Sync>;

/// Options for an [`Emitter`]. All callbacks are optional.
#[derive(Clone, Default)]
pub struct EmitterOptions {
    /// Called before the first listener is added.
    pub on_will_add_first_listener: Option<EmitterCallback>,
    /// Called after the first listener is added.
    pub on_did_add_first_listener: Option<EmitterCallback>,
    /// Called after every listener is added.
    pub on_did_add_listener: Option<EmitterCallback>,
    /// Called after the last listener is removed.
    pub on_did_remove_last_listener: Option<EmitterCallback>,
    /// Called before a listener is removed.
    pub on_will_remove_listener: Option<EmitterCallback>,
    /// Called when a listener panics. Defaults to the global unexpected error handler.
    pub on_listener_error: Option<EmitterErrorCallback>,
    /// Number of listeners allowed before a leak warning is assumed.
    pub leak_warning_threshold: Option<usize>,
    /// Readable name included in leak warnings.
    pub leak_warning_name: Option<String>,
}

struct EmitterState<T> {
    listeners: Vec<(usize, Listener<T>)>,
}

struct EmitterInner<T> {
    state: Mutex<EmitterState<T>>,
    next_id: AtomicUsize,
    disposed: AtomicBool,
    options: EmitterOptions,
}

/// Owns a set of listeners and fires values to them.
pub struct Emitter<T> {
    inner: Arc<EmitterInner<T>>,
}

impl<T> Clone for Emitter<T> {
    fn clone(&self) -> Self {
        Self {
            inner: self.inner.clone(),
        }
    }
}

impl<T: 'static> Default for Emitter<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: 'static> Emitter<T> {
    /// Creates an emitter without options.
    pub fn new() -> Self {
        Self::with_options(EmitterOptions::default())
    }

    /// Creates an emitter with the given options.
    pub fn with_options(options: EmitterOptions) -> Self {
        Self {
            inner: Arc::new(EmitterInner {
                state: Mutex::new(EmitterState {
                    listeners: Vec::new(),
                }),
                next_id: AtomicUsize::new(0),
                disposed: AtomicBool::new(false),
                options,
            }),
        }
    }

    /// Returns the event that exposes this emitter to subscribers.
    pub fn event(&self) -> Event<T> {
        let inner = self.inner.clone();
        Arc::new(move |listener| add_listener(inner.clone(), listener))
    }

    /// Removes all listeners and marks the emitter as disposed. New listeners are ignored.
    pub fn dispose(&self) {
        if self.inner.disposed.swap(true, Ordering::SeqCst) {
            return;
        }
        {
            let mut state = self.inner.state.lock().unwrap();
            state.listeners.clear();
        }
        if let Some(callback) = &self.inner.options.on_did_remove_last_listener {
            callback();
        }
    }

    /// Fires a value to all current listeners. Listener panics are forwarded to the error handler.
    pub fn fire(&self, event: T) {
        let listeners: Vec<Listener<T>> = {
            let state = self.inner.state.lock().unwrap();
            state
                .listeners
                .iter()
                .map(|(_, listener)| listener.clone())
                .collect()
        };

        for listener in listeners {
            let result = catch_unwind(AssertUnwindSafe(|| listener(&event)));
            if let Err(payload) = result {
                let error = error_object(panic_message(payload));
                match &self.inner.options.on_listener_error {
                    Some(handler) => handler(error),
                    None => on_unexpected_error(error),
                }
            }
        }
    }

    /// Returns true when at least one listener is registered.
    pub fn has_listeners(&self) -> bool {
        !self.inner.state.lock().unwrap().listeners.is_empty()
    }
}

impl<T: 'static> Disposable for Emitter<T> {
    fn dispose(&self) {
        Emitter::dispose(self);
    }
}

fn add_listener<T: 'static>(inner: Arc<EmitterInner<T>>, listener: Listener<T>) -> DisposableHandle {
    if inner.disposed.load(Ordering::SeqCst) {
        return disposable_none();
    }

    let id = inner.next_id.fetch_add(1, Ordering::SeqCst);
    let was_empty = {
        let mut state = inner.state.lock().unwrap();
        if inner.disposed.load(Ordering::SeqCst) {
            return disposable_none();
        }
        let was_empty = state.listeners.is_empty();
        state.listeners.push((id, listener));
        was_empty
    };

    if was_empty {
        if let Some(callback) = &inner.options.on_will_add_first_listener {
            callback();
        }
        if let Some(callback) = &inner.options.on_did_add_first_listener {
            callback();
        }
    }
    if let Some(callback) = &inner.options.on_did_add_listener {
        callback();
    }

    to_disposable(move || remove_listener(&inner, id))
}

fn remove_listener<T>(inner: &Arc<EmitterInner<T>>, id: usize) {
    if let Some(callback) = &inner.options.on_will_remove_listener {
        callback();
    }

    let is_empty = {
        let mut state = inner.state.lock().unwrap();
        if inner.disposed.load(Ordering::SeqCst) {
            return;
        }
        let position = state
            .listeners
            .iter()
            .position(|(listener_id, _)| *listener_id == id);
        let Some(position) = position else {
            return;
        };
        state.listeners.remove(position);
        state.listeners.is_empty()
    };

    if is_empty {
        if let Some(callback) = &inner.options.on_did_remove_last_listener {
            callback();
        }
    }
}

struct TimerHandle(Arc<AtomicBool>);

impl TimerHandle {
    fn cancel(&self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

fn set_timeout<F: FnOnce() + Send + 'static>(delay_ms: u64, callback: F) -> TimerHandle {
    let cancelled = Arc::new(AtomicBool::new(false));
    let flag = cancelled.clone();
    thread::spawn(move || {
        if delay_ms > 0 {
            thread::sleep(Duration::from_millis(delay_ms));
        }
        if !flag.load(Ordering::SeqCst) {
            callback();
        }
    });
    TimerHandle(cancelled)
}

/// Returns an event that never fires.
pub fn none<T>() -> Event<T> {
    Arc::new(|_| disposable_none())
}

/// Returns an event that fires only once.
pub fn once<T: 'static>(event: Event<T>) -> Event<T> {
    Arc::new(move |listener| {
        let did_fire = Arc::new(AtomicBool::new(false));
        let result_slot: Arc<Mutex<Option<DisposableHandle>>> = Arc::new(Mutex::new(None));
        let did_fire_inner = did_fire.clone();
        let result_slot_inner = result_slot.clone();
        let listener_inner = listener.clone();

        let result = event(Arc::new(move |value: &T| {
            if did_fire_inner.swap(true, Ordering::SeqCst) {
                return;
            }
            let previous = result_slot_inner.lock().unwrap().take();
            if let Some(previous) = previous {
                previous.dispose();
            }
            listener_inner(value);
        }));

        if did_fire.load(Ordering::SeqCst) {
            result.dispose();
        } else {
            *result_slot.lock().unwrap() = Some(result.clone());
        }
        result
    })
}

/// Returns an event that fires once when the condition is met.
pub fn once_if<T: 'static, F>(event: Event<T>, condition: F) -> Event<T>
where
    F: Fn(&T) -> bool + Send + Sync + 'static,
{
    once(filter(event, condition))
}

/// Maps every event value with the given function.
pub fn map<I: 'static, O: 'static, M>(event: Event<I>, map_fn: M) -> Event<O>
where
    M: Fn(&I) -> O + Send + Sync + 'static,
{
    let map_fn = Arc::new(map_fn);
    Arc::new(move |listener| {
        let map_fn = map_fn.clone();
        let listener_inner = listener.clone();
        event(Arc::new(move |value: &I| {
            let mapped = map_fn(value);
            listener_inner(&mapped);
        }))
    })
}

/// Calls a function for every event value before forwarding the value unchanged.
pub fn for_each<I: 'static, F>(event: Event<I>, each: F) -> Event<I>
where
    F: Fn(&I) + Send + Sync + 'static,
{
    let each = Arc::new(each);
    Arc::new(move |listener| {
        let each = each.clone();
        let listener_inner = listener.clone();
        event(Arc::new(move |value: &I| {
            each(value);
            listener_inner(value);
        }))
    })
}

/// Forwards only event values that satisfy the predicate.
pub fn filter<T: 'static, F>(event: Event<T>, predicate: F) -> Event<T>
where
    F: Fn(&T) -> bool + Send + Sync + 'static,
{
    let predicate = Arc::new(predicate);
    Arc::new(move |listener| {
        let predicate = predicate.clone();
        let listener_inner = listener.clone();
        event(Arc::new(move |value: &T| {
            if predicate(value) {
                listener_inner(value);
            }
        }))
    })
}

/// Converts an event with a value into an event without a value.
pub fn signal<T: 'static>(event: Event<T>) -> Event<()> {
    map(event, |_| ())
}

/// Combines several events into one event that fires when any of them fires.
pub fn any<T: 'static>(events: Vec<Event<T>>) -> Event<T> {
    Arc::new(move |listener| {
        let mut handles = Vec::with_capacity(events.len());
        for event in &events {
            let listener_inner = listener.clone();
            handles.push(event(Arc::new(move |value: &T| listener_inner(value))));
        }
        combined_disposable(handles)
    })
}

/// Reduces event values with a merge function. The result is emitted for every input event.
pub fn reduce<I: 'static, O: 'static, M>(event: Event<I>, merge: M, initial: Option<O>) -> Event<O>
where
    O: Clone + Send,
    M: Fn(Option<&O>, &I) -> O + Send + Sync + 'static,
{
    let output = Arc::new(Mutex::new(initial));
    map(event, move |value: &I| {
        let mut output = output.lock().unwrap();
        let next = merge(output.as_ref(), value);
        *output = Some(next.clone());
        next
    })
}

/// Fires only when the value differs from the previously fired value.
pub fn latch<T: 'static + Clone + Send, E>(event: Event<T>, equals: E) -> Event<T>
where
    E: Fn(&T, &T) -> bool + Send + Sync + 'static,
{
    let first_call = Arc::new(AtomicBool::new(true));
    let cache: Arc<Mutex<Option<T>>> = Arc::new(Mutex::new(None));
    let equals = Arc::new(equals);
    filter(event, move |value: &T| {
        let mut cache = cache.lock().unwrap();
        let should_emit = if first_call.swap(false, Ordering::SeqCst) {
            true
        } else {
            match cache.as_ref() {
                Some(previous) => !equals(value, previous),
                None => true,
            }
        };
        *cache = Some(value.clone());
        should_emit
    })
}

/// Forwards an event to another emitter. Returns the subscription handle.
pub fn forward<T: 'static + Clone>(from: Event<T>, to: Emitter<T>) -> DisposableHandle {
    from(Arc::new(move |value: &T| to.fire(value.clone())))
}

/// Calls the handler with the initial value, then subscribes it to the event.
pub fn run_and_subscribe<T: 'static>(
    event: Event<T>,
    handler: Listener<T>,
    initial: &T,
) -> DisposableHandle {
    handler(initial);
    event(handler)
}

struct DebounceState<O> {
    output: Option<O>,
    handle: Option<TimerHandle>,
    num_calls: usize,
}

fn timeout_callback<F: FnOnce() + Send + 'static>(delay_ms: u64, f: F) -> TimerHandle {
    set_timeout(delay_ms, f)
}

/// Debounces an event. The merge function combines the pending value with the new input value.
/// The event fires after `delay_ms` milliseconds without another input. With `leading` the first
/// call fires immediately. With `flush_on_listener_remove` pending values are fired when the
/// subscription is disposed.
pub fn debounce<I: 'static, O, M>(
    event: Event<I>,
    merge: M,
    delay_ms: u64,
    leading: bool,
    flush_on_listener_remove: bool,
) -> Event<O>
where
    O: Clone + Send + 'static,
    M: Fn(Option<&O>, &I) -> O + Send + Sync + 'static,
{
    let merge = Arc::new(merge);
    Arc::new(move |listener| {
        let state = Arc::new(Mutex::new(DebounceState::<O> {
            output: None,
            handle: None,
            num_calls: 0,
        }));

        let do_fire: Arc<dyn Fn() + Send + Sync> = {
            let state = state.clone();
            let listener = listener.clone();
            Arc::new(move || {
                let (output, num_calls) = {
                    let mut state = state.lock().unwrap();
                    let output = state.output.take();
                    state.handle = None;
                    let num_calls = state.num_calls;
                    state.num_calls = 0;
                    (output, num_calls)
                };
                if let Some(output) = output {
                    if !leading || num_calls > 1 {
                        listener(&output);
                    }
                }
            })
        };

        let subscription = {
            let state = state.clone();
            let merge = merge.clone();
            let listener = listener.clone();
            let do_fire = do_fire.clone();
            event(Arc::new(move |value: &I| {
                let leading_value = {
                    let mut state = state.lock().unwrap();
                    state.num_calls += 1;
                    let next = merge(state.output.as_ref(), value);
                    state.output = Some(next.clone());
                    let mut leading_value = None;
                    if leading && state.handle.is_none() {
                        leading_value = state.output.take();
                    }
                    if let Some(previous) = state.handle.take() {
                        previous.cancel();
                    }
                    let timeout_fire = do_fire.clone();
                    state.handle = Some(timeout_callback(delay_ms, move || timeout_fire()));
                    leading_value
                };
                if let Some(value) = leading_value {
                    listener(&value);
                }
            }))
        };

        to_disposable(move || {
            if flush_on_listener_remove {
                let pending = state.lock().unwrap().num_calls > 0;
                if pending {
                    do_fire();
                }
            } else {
                let mut state = state.lock().unwrap();
                if let Some(handle) = state.handle.take() {
                    handle.cancel();
                }
                state.output = None;
                state.num_calls = 0;
            }
            subscription.dispose();
        })
    })
}

/// Accumulates event values and fires them as a vector after the delay.
pub fn accumulate<T: Clone + Send + 'static>(
    event: Event<T>,
    delay_ms: u64,
    flush_on_listener_remove: bool,
) -> Event<Vec<T>> {
    debounce(
        event,
        |last: Option<&Vec<T>>, value: &T| {
            let mut items = last.cloned().unwrap_or_default();
            items.push(value.clone());
            items
        },
        delay_ms,
        false,
        flush_on_listener_remove,
    )
}

/// Throttles an event so it fires at most once per delay period. With `leading` the first value
/// fires immediately. With `trailing` the last value of the period fires after the delay.
pub fn throttle<I: 'static, O, M>(
    event: Event<I>,
    merge: M,
    delay_ms: u64,
    leading: bool,
    trailing: bool,
) -> Event<O>
where
    O: Clone + Send + 'static,
    M: Fn(Option<&O>, &I) -> O + Send + Sync + 'static,
{
    let merge = Arc::new(merge);
    Arc::new(move |listener| {
        let state = Arc::new(Mutex::new(DebounceState::<O> {
            output: None,
            handle: None,
            num_calls: 0,
        }));

        let subscription = {
            let shared_state = state.clone();
            let merge = merge.clone();
            let listener = listener.clone();
            event(Arc::new(move |value: &I| {
                let immediate = {
                    let mut state = shared_state.lock().unwrap();
                    state.num_calls += 1;
                    let next = merge(state.output.as_ref(), value);
                    state.output = Some(next.clone());
                    let mut immediate = None;
                    if state.handle.is_none() {
                        if leading {
                            immediate = Some(next);
                            state.output = None;
                            state.num_calls = 0;
                        }
                        let timeout_state = shared_state.clone();
                        let timeout_listener = listener.clone();
                        state.handle = Some(timeout_callback(delay_ms, move || {
                            let (output, num_calls) = {
                                let mut state = timeout_state.lock().unwrap();
                                let output = state.output.take();
                                let num_calls = state.num_calls;
                                state.handle = None;
                                state.num_calls = 0;
                                (output, num_calls)
                            };
                            if trailing && num_calls > 0 {
                                if let Some(output) = output {
                                    timeout_listener(&output);
                                }
                            }
                        }));
                    }
                    immediate
                };
                if let Some(value) = immediate {
                    listener(&value);
                }
            }))
        };

        to_disposable(move || {
            let mut state = state.lock().unwrap();
            if let Some(handle) = state.handle.take() {
                handle.cancel();
            }
            state.output = None;
            state.num_calls = 0;
            drop(state);
            subscription.dispose();
        })
    })
}

/// Buffers event values until a listener is attached, then flushes the buffer. With
/// `flush_after_timeout` the flush is deferred to a zero millisecond timer.
pub fn buffer<T: Clone + Send + 'static>(event: Event<T>, flush_after_timeout: bool) -> Event<T> {
    let emitter: Emitter<T> = Emitter::new();
    let buffer: Arc<Mutex<Option<Vec<T>>>> = Arc::new(Mutex::new(Some(Vec::new())));

    let flush: Arc<dyn Fn() + Send + Sync> = {
        let buffer = buffer.clone();
        let emitter = emitter.clone();
        Arc::new(move || {
            let items = buffer.lock().unwrap().take();
            if let Some(items) = items {
                for item in items {
                    emitter.fire(item);
                }
            }
        })
    };

    // Subscribe to the source right away so values fired before the first subscriber are kept.
    let _source_subscription = {
        let buffer = buffer.clone();
        let emitter = emitter.clone();
        event(Arc::new(move |value: &T| {
            let mut buffer = buffer.lock().unwrap();
            if let Some(items) = buffer.as_mut() {
                items.push(value.clone());
                return;
            }
            drop(buffer);
            emitter.fire(value.clone());
        }))
    };

    let flush_for_subscribe = flush.clone();
    Arc::new(move |listener| {
        let should_flush = buffer.lock().unwrap().is_some();
        let handle = emitter.event()(listener);
        if should_flush {
            if flush_after_timeout {
                let flush = flush_for_subscribe.clone();
                set_timeout(0, move || flush());
            } else {
                flush_for_subscribe();
            }
        }
        handle
    })
}

struct RelayState<T> {
    input_event: Option<Event<T>>,
    listener: Option<DisposableHandle>,
    listening: bool,
}

/// Replugable event pipe. Forwards the input event through its own event while it has listeners.
pub struct Relay<T: Clone + Send + Sync + 'static> {
    emitter: Arc<OnceLock<Emitter<T>>>,
    state: Arc<Mutex<RelayState<T>>>,
}

impl<T: Clone + Send + Sync + 'static> Default for Relay<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: Clone + Send + Sync + 'static> Relay<T> {
    /// Creates a relay without an input event.
    pub fn new() -> Self {
        let state = Arc::new(Mutex::new(RelayState {
            input_event: None,
            listener: None,
            listening: false,
        }));
        let emitter_cell: Arc<OnceLock<Emitter<T>>> = Arc::new(OnceLock::new());

        let on_did_add_first_listener: EmitterCallback = {
            let state = state.clone();
            let emitter_cell = emitter_cell.clone();
            Arc::new(move || {
                let input_event = {
                    let mut state = state.lock().unwrap();
                    state.listening = true;
                    state.input_event.clone()
                };
                if let Some(input_event) = input_event {
                    let emitter = emitter_cell.get().unwrap().clone();
                    let listener = input_event(Arc::new(move |value: &T| emitter.fire(value.clone())));
                    state.lock().unwrap().listener = Some(listener);
                }
            })
        };

        let on_did_remove_last_listener: EmitterCallback = {
            let state = state.clone();
            Arc::new(move || {
                let listener = {
                    let mut state = state.lock().unwrap();
                    state.listening = false;
                    state.listener.take()
                };
                if let Some(listener) = listener {
                    listener.dispose();
                }
            })
        };

        let emitter = Emitter::with_options(EmitterOptions {
            on_did_add_first_listener: Some(on_did_add_first_listener),
            on_did_remove_last_listener: Some(on_did_remove_last_listener),
            ..Default::default()
        });
        let _ = emitter_cell.set(emitter);

        Self {
            emitter: emitter_cell,
            state,
        }
    }

    /// Returns the output event of this relay.
    pub fn event(&self) -> Event<T> {
        self.emitter.get().unwrap().event()
    }

    /// Replaces the input event. The old input subscription is disposed.
    pub fn set_input(&self, event: Event<T>) {
        let (listening, old_listener) = {
            let mut state = self.state.lock().unwrap();
            state.input_event = Some(event.clone());
            (state.listening, state.listener.take())
        };
        if let Some(old_listener) = old_listener {
            old_listener.dispose();
        }
        if listening {
            let emitter = self.emitter.get().unwrap().clone();
            let listener = event(Arc::new(move |value: &T| emitter.fire(value.clone())));
            self.state.lock().unwrap().listener = Some(listener);
        }
    }
}

impl<T: Clone + Send + Sync + 'static> Disposable for Relay<T> {
    fn dispose(&self) {
        let listener = self.state.lock().unwrap().listener.take();
        if let Some(listener) = listener {
            listener.dispose();
        }
        if let Some(emitter) = self.emitter.get() {
            emitter.dispose();
        }
    }
}

/// Emitter that can be paused. Values fired while paused are queued and delivered on resume.
pub struct PauseableEmitter<T> {
    emitter: Emitter<T>,
    paused: AtomicUsize,
    queue: Mutex<VecDeque<T>>,
    merge_fn: Option<Arc<dyn Fn(Vec<T>) -> T + Send + Sync>>,
}

impl<T: 'static> PauseableEmitter<T> {
    /// Creates a pauseable emitter with an optional merge function for queued values.
    pub fn new(merge_fn: Option<Arc<dyn Fn(Vec<T>) -> T + Send + Sync>>) -> Self {
        Self {
            emitter: Emitter::new(),
            paused: AtomicUsize::new(0),
            queue: Mutex::new(VecDeque::new()),
            merge_fn,
        }
    }

    /// Returns the event that exposes this emitter.
    pub fn event(&self) -> Event<T> {
        self.emitter.event()
    }

    /// Returns true while paused.
    pub fn is_paused(&self) -> bool {
        self.paused.load(Ordering::SeqCst) != 0
    }

    /// Pauses delivery. Can be nested.
    pub fn pause(&self) {
        self.paused.fetch_add(1, Ordering::SeqCst);
    }

    /// Resumes delivery. When the outermost pause ends, queued values are fired.
    pub fn resume(&self) {
        let was_paused = self.paused.load(Ordering::SeqCst);
        if was_paused == 0 {
            return;
        }
        if self.paused.fetch_sub(1, Ordering::SeqCst) != 1 {
            return;
        }

        if let Some(merge_fn) = &self.merge_fn {
            let events: Vec<T> = {
                let mut queue = self.queue.lock().unwrap();
                queue.drain(..).collect()
            };
            if !events.is_empty() {
                self.emitter.fire(merge_fn(events));
            }
        } else {
            loop {
                if self.is_paused() {
                    break;
                }
                let next = self.queue.lock().unwrap().pop_front();
                match next {
                    Some(value) => self.emitter.fire(value),
                    None => break,
                }
            }
        }
    }

    /// Fires a value. While paused and when listeners exist, the value is queued.
    pub fn fire(&self, event: T) {
        if !self.emitter.has_listeners() {
            return;
        }
        if self.is_paused() {
            self.queue.lock().unwrap().push_back(event);
        } else {
            self.emitter.fire(event);
        }
    }

    /// Disposes the inner emitter.
    pub fn dispose(&self) {
        self.emitter.dispose();
    }
}

impl<T: 'static + Send> Disposable for PauseableEmitter<T> {
    fn dispose(&self) {
        self.emitter.dispose();
    }
}

struct MultiplexerEntry<T> {
    id: usize,
    event: Event<T>,
    listener: Option<DisposableHandle>,
}

struct MultiplexerState<T> {
    has_listeners: bool,
    events: Vec<MultiplexerEntry<T>>,
    next_id: usize,
}

/// Multiplexes many events into one event. Input events are only subscribed while there is at
/// least one listener on the multiplexer.
pub struct EventMultiplexer<T> {
    emitter: Arc<OnceLock<Emitter<T>>>,
    state: Arc<Mutex<MultiplexerState<T>>>,
}

impl<T: Clone + Send + Sync + 'static> Default for EventMultiplexer<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: Clone + Send + Sync + 'static> EventMultiplexer<T> {
    /// Creates an empty multiplexer.
    pub fn new() -> Self {
        let state = Arc::new(Mutex::new(MultiplexerState {
            has_listeners: false,
            events: Vec::new(),
            next_id: 0,
        }));
        let emitter_cell: Arc<OnceLock<Emitter<T>>> = Arc::new(OnceLock::new());

        let on_did_add_first_listener: EmitterCallback = {
            let state = state.clone();
            let emitter_cell = emitter_cell.clone();
            Arc::new(move || {
                let events: Vec<(usize, Event<T>)> = {
                    let mut state = state.lock().unwrap();
                    state.has_listeners = true;
                    state
                        .events
                        .iter()
                        .map(|entry| (entry.id, entry.event.clone()))
                        .collect()
                };
                let emitter = emitter_cell.get().unwrap().clone();
                for (id, event) in events {
                    let listener = event(Arc::new({
                        let emitter = emitter.clone();
                        move |value: &T| emitter.fire(value.clone())
                    }));
                    let mut state = state.lock().unwrap();
                    if let Some(entry) = state.events.iter_mut().find(|entry| entry.id == id) {
                        entry.listener = Some(listener);
                    } else {
                        listener.dispose();
                    }
                }
            })
        };

        let on_did_remove_last_listener: EmitterCallback = {
            let state = state.clone();
            Arc::new(move || {
                let listeners = {
                    let mut state = state.lock().unwrap();
                    state.has_listeners = false;
                    state
                        .events
                        .iter_mut()
                        .filter_map(|entry| entry.listener.take())
                        .collect::<Vec<_>>()
                };
                for listener in listeners {
                    listener.dispose();
                }
            })
        };

        let emitter = Emitter::with_options(EmitterOptions {
            on_did_add_first_listener: Some(on_did_add_first_listener),
            on_did_remove_last_listener: Some(on_did_remove_last_listener),
            ..Default::default()
        });
        let _ = emitter_cell.set(emitter);

        Self {
            emitter: emitter_cell,
            state,
        }
    }

    /// Returns the multiplexed event.
    pub fn event(&self) -> Event<T> {
        self.emitter.get().unwrap().event()
    }

    /// Adds an input event. Returns a disposable that removes the input event again.
    pub fn add(&self, event: Event<T>) -> DisposableHandle {
        let (id, has_listeners) = {
            let mut state = self.state.lock().unwrap();
            let id = state.next_id;
            state.next_id += 1;
            state.events.push(MultiplexerEntry {
                id,
                event: event.clone(),
                listener: None,
            });
            (id, state.has_listeners)
        };

        if has_listeners {
            let emitter = self.emitter.get().unwrap().clone();
            let listener = event(Arc::new(move |value: &T| emitter.fire(value.clone())));
            let mut state = self.state.lock().unwrap();
            if let Some(entry) = state.events.iter_mut().find(|entry| entry.id == id) {
                entry.listener = Some(listener);
            } else {
                drop(state);
                listener.dispose();
            }
        }

        let state = self.state.clone();
        to_disposable(move || {
            let (has_listeners, listener) = {
                let mut state = state.lock().unwrap();
                let has_listeners = state.has_listeners;
                let position = state.events.iter().position(|entry| entry.id == id);
                match position {
                    Some(position) => {
                        let entry = state.events.remove(position);
                        (has_listeners, entry.listener)
                    }
                    None => (has_listeners, None),
                }
            };
            if has_listeners {
                if let Some(listener) = listener {
                    listener.dispose();
                }
            }
        })
    }
}

impl<T: Clone + Send + Sync + 'static> Disposable for EventMultiplexer<T> {
    fn dispose(&self) {
        let listeners: Vec<DisposableHandle> = {
            let mut state = self.state.lock().unwrap();
            state
                .events
                .iter_mut()
                .filter_map(|entry| entry.listener.take())
                .collect()
        };
        for listener in listeners {
            listener.dispose();
        }
        if let Some(emitter) = self.emitter.get() {
            emitter.dispose();
        }
        self.state.lock().unwrap().events.clear();
    }
}

/// Holds a value and fires `on_did_change` when the value is replaced by a different value.
pub struct ValueWithChangeEvent<T> {
    value: Mutex<T>,
    emitter: Emitter<()>,
}

impl<T: PartialEq + 'static> ValueWithChangeEvent<T> {
    /// Creates a holder with an initial value.
    pub fn new(value: T) -> Self {
        Self {
            value: Mutex::new(value),
            emitter: Emitter::new(),
        }
    }

    /// Returns the current value.
    pub fn value(&self) -> T
    where
        T: Clone,
    {
        self.value.lock().unwrap().clone()
    }

    /// Replaces the value and fires the change event when the value changed.
    pub fn set_value(&self, value: T) {
        let changed = {
            let mut current = self.value.lock().unwrap();
            if *current == value {
                false
            } else {
                *current = value;
                true
            }
        };
        if changed {
            self.emitter.fire(());
        }
    }

    /// Returns the change event.
    pub fn on_did_change(&self) -> Event<()> {
        self.emitter.event()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    #[test]
    fn emitter_fires_to_all_listeners_and_removes_them() {
        let emitter: Emitter<u32> = Emitter::new();
        let sum = Arc::new(AtomicUsize::new(0));

        let sum_one = sum.clone();
        let first = emitter.event()(listener(move |value: &u32| {
            sum_one.fetch_add(*value as usize, Ordering::SeqCst);
        }));
        let sum_two = sum.clone();
        let second = emitter.event()(listener(move |value: &u32| {
            sum_two.fetch_add((*value * 10) as usize, Ordering::SeqCst);
        }));

        assert!(emitter.has_listeners());
        emitter.fire(2);
        assert_eq!(sum.load(Ordering::SeqCst), 22);

        first.dispose();
        emitter.fire(3);
        assert_eq!(sum.load(Ordering::SeqCst), 52);

        second.dispose();
        assert!(!emitter.has_listeners());
        emitter.fire(4);
        assert_eq!(sum.load(Ordering::SeqCst), 52);
    }

    #[test]
    fn disposed_emitter_ignores_new_listeners() {
        let emitter: Emitter<u32> = Emitter::new();
        emitter.dispose();
        let counter = Arc::new(AtomicUsize::new(0));
        let counter_inner = counter.clone();
        emitter.event()(listener(move |_: &u32| {
            counter_inner.fetch_add(1, Ordering::SeqCst);
        }));
        emitter.fire(1);
        assert_eq!(counter.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn once_only_fires_first_value() {
        let emitter: Emitter<u32> = Emitter::new();
        let values = Arc::new(Mutex::new(Vec::new()));
        let values_inner = values.clone();
        let handle = once(emitter.event())(listener(move |value: &u32| {
            values_inner.lock().unwrap().push(*value);
        }));

        emitter.fire(1);
        emitter.fire(2);
        assert_eq!(*values.lock().unwrap(), vec![1]);
        handle.dispose();
    }

    #[test]
    fn map_filter_for_each_reduce_and_any() {
        let first: Emitter<u32> = Emitter::new();
        let second: Emitter<u32> = Emitter::new();

        let mapped = map(filter(first.event(), |value| value % 2 == 0), |value| value * 2);
        let doubled = Arc::new(Mutex::new(Vec::new()));
        let doubled_inner = doubled.clone();
        let mapped_handle = mapped(listener(move |value: &u32| {
            doubled_inner.lock().unwrap().push(*value);
        }));
        first.fire(1);
        first.fire(2);
        assert_eq!(*doubled.lock().unwrap(), vec![4]);

        let for_each_count = Arc::new(AtomicUsize::new(0));
        let for_each_counter = for_each_count.clone();
        let for_each_handle = for_each(first.event(), move |_| {
            for_each_counter.fetch_add(1, Ordering::SeqCst);
        })(listener(|_: &u32| {}));
        first.fire(3);
        assert_eq!(for_each_count.load(Ordering::SeqCst), 1);

        let reduced: Event<u32> = reduce(
            first.event(),
            |last: Option<&u32>, value: &u32| last.map(|v| *v).unwrap_or(0) + value,
            Some(0),
        );
        let sum = Arc::new(Mutex::new(Vec::new()));
        let sum_inner = sum.clone();
        let reduced_handle = reduced(listener(move |value: &u32| {
            sum_inner.lock().unwrap().push(*value);
        }));
        first.fire(1);
        first.fire(4);
        assert_eq!(*sum.lock().unwrap(), vec![1, 5]);

        let any_values = Arc::new(Mutex::new(Vec::new()));
        let any_values_inner = any_values.clone();
        let any_handle = any(vec![first.event(), second.event()])(listener(move |value: &u32| {
            any_values_inner.lock().unwrap().push(*value);
        }));
        first.fire(7);
        second.fire(8);
        assert_eq!(*any_values.lock().unwrap(), vec![7, 8]);

        mapped_handle.dispose();
        for_each_handle.dispose();
        reduced_handle.dispose();
        any_handle.dispose();
    }

    #[test]
    fn latch_skips_duplicate_values() {
        let emitter: Emitter<u32> = Emitter::new();
        let values = Arc::new(Mutex::new(Vec::new()));
        let values_inner = values.clone();
        let handle = latch(emitter.event(), |a, b| a == b)(listener(move |value: &u32| {
            values_inner.lock().unwrap().push(*value);
        }));
        emitter.fire(1);
        emitter.fire(1);
        emitter.fire(2);
        emitter.fire(2);
        emitter.fire(1);
        assert_eq!(*values.lock().unwrap(), vec![1, 2, 1]);
        handle.dispose();
    }

    #[test]
    fn debounce_fires_merged_value_after_delay() {
        let emitter: Emitter<u32> = Emitter::new();
        let values = Arc::new(Mutex::new(Vec::new()));
        let values_inner = values.clone();
        let debounced = debounce(
            emitter.event(),
            |last: Option<&u32>, value: &u32| last.map(|v| *v).unwrap_or(0) + value,
            20,
            false,
            false,
        );
        let handle = debounced(listener(move |value: &u32| {
            values_inner.lock().unwrap().push(*value);
        }));

        emitter.fire(1);
        emitter.fire(2);
        emitter.fire(3);
        assert!(values.lock().unwrap().is_empty());

        thread::sleep(Duration::from_millis(60));
        assert_eq!(*values.lock().unwrap(), vec![6]);
        handle.dispose();
    }

    #[test]
    fn debounce_flushes_on_listener_remove() {
        let emitter: Emitter<u32> = Emitter::new();
        let values = Arc::new(Mutex::new(Vec::new()));
        let values_inner = values.clone();
        let debounced = debounce(
            emitter.event(),
            |last: Option<&u32>, value: &u32| last.map(|v| *v).unwrap_or(0) + value,
            500,
            false,
            true,
        );
        let handle = debounced(listener(move |value: &u32| {
            values_inner.lock().unwrap().push(*value);
        }));
        emitter.fire(5);
        handle.dispose();
        assert_eq!(*values.lock().unwrap(), vec![5]);
    }

    #[test]
    fn accumulate_collects_values() {
        let emitter: Emitter<u32> = Emitter::new();
        let values: Arc<Mutex<Vec<Vec<u32>>>> = Arc::new(Mutex::new(Vec::new()));
        let values_inner = values.clone();
        let accumulated = accumulate(emitter.event(), 20, false);
        let handle = accumulated(listener(move |value: &Vec<u32>| {
            values_inner.lock().unwrap().push(value.clone());
        }));
        emitter.fire(1);
        emitter.fire(2);
        thread::sleep(Duration::from_millis(60));
        assert_eq!(*values.lock().unwrap(), vec![vec![1, 2]]);
        handle.dispose();
    }

    #[test]
    fn throttle_leading_and_trailing() {
        let emitter: Emitter<u32> = Emitter::new();
        let values = Arc::new(Mutex::new(Vec::new()));
        let values_inner = values.clone();
        let throttled = throttle(emitter.event(), |_: Option<&u32>, value: &u32| *value, 30, true, true);
        let handle = throttled(listener(move |value: &u32| {
            values_inner.lock().unwrap().push(*value);
        }));

        emitter.fire(1);
        emitter.fire(2);
        emitter.fire(3);
        assert_eq!(*values.lock().unwrap(), vec![1]);
        thread::sleep(Duration::from_millis(70));
        assert_eq!(*values.lock().unwrap(), vec![1, 3]);
        handle.dispose();
    }

    #[test]
    fn buffer_flushes_on_first_listener() {
        let emitter: Emitter<u32> = Emitter::new();
        let buffered = buffer(emitter.event(), false);
        emitter.fire(1);
        emitter.fire(2);

        let values = Arc::new(Mutex::new(Vec::new()));
        let values_inner = values.clone();
        let handle = buffered(listener(move |value: &u32| {
            values_inner.lock().unwrap().push(*value);
        }));
        emitter.fire(3);
        assert_eq!(*values.lock().unwrap(), vec![1, 2, 3]);
        handle.dispose();
    }

    #[test]
    fn relay_forwards_and_replaces_input() {
        let first: Emitter<u32> = Emitter::new();
        let second: Emitter<u32> = Emitter::new();
        let relay: Relay<u32> = Relay::new();
        relay.set_input(first.event());

        let values = Arc::new(Mutex::new(Vec::new()));
        let values_inner = values.clone();
        let handle = relay.event()(listener(move |value: &u32| {
            values_inner.lock().unwrap().push(*value);
        }));

        first.fire(1);
        relay.set_input(second.event());
        first.fire(2);
        second.fire(3);
        assert_eq!(*values.lock().unwrap(), vec![1, 3]);

        handle.dispose();
        second.fire(4);
        assert_eq!(*values.lock().unwrap(), vec![1, 3]);
    }

    #[test]
    fn pauseable_emitter_queues_and_merges() {
        let merged: PauseableEmitter<u32> = PauseableEmitter::new(Some(Arc::new(|values: Vec<u32>| values.iter().sum())));
        let values = Arc::new(Mutex::new(Vec::new()));
        let values_inner = values.clone();
        let handle = merged.event()(listener(move |value: &u32| {
            values_inner.lock().unwrap().push(*value);
        }));

        merged.pause();
        merged.fire(1);
        merged.fire(2);
        assert!(merged.is_paused());
        assert!(values.lock().unwrap().is_empty());

        merged.resume();
        assert_eq!(*values.lock().unwrap(), vec![3]);
        handle.dispose();

        let plain: PauseableEmitter<u32> = PauseableEmitter::new(None);
        let plain_values = Arc::new(Mutex::new(Vec::new()));
        let plain_inner = plain_values.clone();
        let plain_handle = plain.event()(listener(move |value: &u32| {
            plain_inner.lock().unwrap().push(*value);
        }));
        plain.pause();
        plain.fire(1);
        plain.fire(2);
        plain.resume();
        assert_eq!(*plain_values.lock().unwrap(), vec![1, 2]);
        plain_handle.dispose();
    }

    #[test]
    fn multiplexer_hooks_and_unhooks_inputs() {
        let first: Emitter<u32> = Emitter::new();
        let second: Emitter<u32> = Emitter::new();
        let multiplexer: EventMultiplexer<u32> = EventMultiplexer::new();
        let first_handle = multiplexer.add(first.event());
        multiplexer.add(second.event());

        let values = Arc::new(Mutex::new(Vec::new()));
        let values_inner = values.clone();
        let handle = multiplexer.event()(listener(move |value: &u32| {
            values_inner.lock().unwrap().push(*value);
        }));

        first.fire(1);
        second.fire(2);
        first_handle.dispose();
        first.fire(3);
        second.fire(4);
        assert_eq!(*values.lock().unwrap(), vec![1, 2, 4]);
        handle.dispose();
        second.fire(5);
        assert_eq!(*values.lock().unwrap(), vec![1, 2, 4]);
    }

    #[test]
    fn value_with_change_event_fires_on_change() {
        let holder = ValueWithChangeEvent::new(1);
        let count = Arc::new(AtomicUsize::new(0));
        let count_inner = count.clone();
        let handle = holder.on_did_change()(listener(move |_: &()| {
            count_inner.fetch_add(1, Ordering::SeqCst);
        }));
        holder.set_value(1);
        holder.set_value(2);
        assert_eq!(holder.value(), 2);
        assert_eq!(count.load(Ordering::SeqCst), 1);
        handle.dispose();
    }

    #[test]
    fn forward_and_run_and_subscribe() {
        let source: Emitter<u32> = Emitter::new();
        let target: Emitter<u32> = Emitter::new();
        let forward_handle = forward(source.event(), target.clone());

        let values = Arc::new(Mutex::new(Vec::new()));
        let values_inner = values.clone();
        let subscribed = run_and_subscribe(
            target.event(),
            listener(move |value: &u32| values_inner.lock().unwrap().push(*value)),
            &0,
        );
        source.fire(1);
        source.fire(2);
        assert_eq!(*values.lock().unwrap(), vec![0, 1, 2]);

        forward_handle.dispose();
        subscribed.dispose();
    }
}
