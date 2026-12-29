// Copyright (C) 2026 Xyragen
// Proprietary Software
// All Rights Reserved.
//
// Use of this software is permitted only as authorized
// under an applicable license agreement.
//
// Unauthorized copying, modification, or redistribution
// of the source code is prohibited.

//! Port of src/vs/base/common/cancellation.ts.
//!
//! Tokens are shared handles (`Arc<dyn CancellationToken>`). The abort signal bridge helpers from
//! the TypeScript code (AbortSignal) have no direct Rust equivalent and are not ported.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::Duration;

use crate::common::errors::CancellationError;
use crate::common::event::{Emitter, Event, Listener};
use crate::common::lifecycle::{
    disposable_none, to_disposable, Disposable, DisposableHandle, DisposableStore,
};

/// A token that reports whether cancellation was requested and notifies listeners.
pub trait CancellationToken: Send + Sync {
    /// Returns true when cancellation was requested.
    fn is_cancellation_requested(&self) -> bool;

    /// Subscribes a listener that runs once when cancellation is requested. A listener added after
    /// cancellation runs asynchronously soon after it is added.
    fn on_cancellation_requested(&self, listener: Listener<()>) -> DisposableHandle;
}

struct NoneToken;

impl CancellationToken for NoneToken {
    fn is_cancellation_requested(&self) -> bool {
        false
    }

    fn on_cancellation_requested(&self, _listener: Listener<()>) -> DisposableHandle {
        disposable_none()
    }
}

struct CancelledToken;

impl CancellationToken for CancelledToken {
    fn is_cancellation_requested(&self) -> bool {
        true
    }

    fn on_cancellation_requested(&self, listener: Listener<()>) -> DisposableHandle {
        shortcut_event()(listener)
    }
}

fn shortcut_event() -> Event<()> {
    static SHORTCUT: OnceLock<Event<()>> = OnceLock::new();
    SHORTCUT
        .get_or_init(|| {
            Arc::new(|listener: Listener<()>| {
                let cancelled = Arc::new(AtomicBool::new(false));
                let flag = cancelled.clone();
                thread::spawn(move || {
                    thread::sleep(Duration::from_millis(1));
                    if !flag.load(Ordering::SeqCst) {
                        listener(&());
                    }
                });
                to_disposable(move || cancelled.store(true, Ordering::SeqCst))
            })
        })
        .clone()
}

/// Returns the token that is never cancelled.
pub fn none() -> Arc<dyn CancellationToken> {
    static NONE: OnceLock<Arc<dyn CancellationToken>> = OnceLock::new();
    NONE.get_or_init(|| Arc::new(NoneToken)).clone()
}

/// Returns the token that is already cancelled.
pub fn cancelled() -> Arc<dyn CancellationToken> {
    static CANCELLED: OnceLock<Arc<dyn CancellationToken>> = OnceLock::new();
    CANCELLED.get_or_init(|| Arc::new(CancelledToken)).clone()
}

/// Returns an error when the token is cancelled.
pub fn throw_if_canceled(token: &Arc<dyn CancellationToken>) -> Result<(), CancellationError> {
    if token.is_cancellation_requested() {
        Err(CancellationError::new())
    } else {
        Ok(())
    }
}

struct MutableTokenState {
    is_cancelled: bool,
    emitter: Option<Emitter<()>>,
}

/// Token that can be cancelled once by its owner.
pub struct MutableToken {
    state: Mutex<MutableTokenState>,
}

impl Default for MutableToken {
    fn default() -> Self {
        Self::new()
    }
}

impl MutableToken {
    /// Creates a token that is not cancelled yet.
    pub fn new() -> Self {
        Self {
            state: Mutex::new(MutableTokenState {
                is_cancelled: false,
                emitter: None,
            }),
        }
    }

    /// Requests cancellation and fires all listeners once.
    pub fn cancel(&self) {
        let emitter = {
            let mut state = self.state.lock().unwrap();
            if state.is_cancelled {
                return;
            }
            state.is_cancelled = true;
            state.emitter.take()
        };
        if let Some(emitter) = emitter {
            emitter.fire(());
            self.dispose();
        }
    }

    /// Disposes the emitter without requesting cancellation.
    pub fn dispose(&self) {
        let emitter = {
            let mut state = self.state.lock().unwrap();
            state.emitter.take()
        };
        if let Some(emitter) = emitter {
            emitter.dispose();
        }
    }
}

impl CancellationToken for MutableToken {
    fn is_cancellation_requested(&self) -> bool {
        self.state.lock().unwrap().is_cancelled
    }

    fn on_cancellation_requested(&self, listener: Listener<()>) -> DisposableHandle {
        let event = {
            let mut state = self.state.lock().unwrap();
            if state.is_cancelled {
                None
            } else {
                if state.emitter.is_none() {
                    state.emitter = Some(Emitter::new());
                }
                Some(state.emitter.as_ref().unwrap().event())
            }
        };
        match event {
            Some(event) => event(listener),
            None => shortcut_event()(listener),
        }
    }
}

enum TokenKind {
    Unset,
    Cancelled,
    NoneToken,
    Mutable(Arc<MutableToken>),
}

struct SourceState {
    kind: TokenKind,
    token: Option<Arc<dyn CancellationToken>>,
    parent_listener: Option<DisposableHandle>,
}

/// Owner of a cancellation token. Cancels the token and forwards parent cancellation.
pub struct CancellationTokenSource {
    state: Arc<Mutex<SourceState>>,
}

impl CancellationTokenSource {
    /// Creates a source. When a parent token is given, cancelling the parent cancels this source.
    pub fn new(parent: Option<Arc<dyn CancellationToken>>) -> Self {
        let state = Arc::new(Mutex::new(SourceState {
            kind: TokenKind::Unset,
            token: None,
            parent_listener: None,
        }));

        if let Some(parent) = parent {
            if parent.is_cancellation_requested() {
                cancel_state(&state);
            } else {
                let weak = Arc::downgrade(&state);
                let listener = parent.on_cancellation_requested(Arc::new(move |_| {
                    if let Some(state) = weak.upgrade() {
                        cancel_state(&state);
                    }
                }));
                state.lock().unwrap().parent_listener = Some(listener);
            }
        }

        Self { state }
    }

    /// Returns the token. The token is created lazily on first access.
    pub fn token(&self) -> Arc<dyn CancellationToken> {
        let mut state = self.state.lock().unwrap();
        if let Some(token) = &state.token {
            return token.clone();
        }

        let token: Arc<dyn CancellationToken> = match &state.kind {
            TokenKind::Cancelled => cancelled(),
            TokenKind::NoneToken => none(),
            TokenKind::Mutable(mutable) => mutable.clone(),
            TokenKind::Unset => {
                let mutable = Arc::new(MutableToken::new());
                state.kind = TokenKind::Mutable(mutable.clone());
                mutable
            }
        };
        state.token = Some(token.clone());
        token
    }

    /// Requests cancellation of the token.
    pub fn cancel(&self) {
        cancel_state(&self.state);
    }

    /// Releases the source. With `cancel` set to true the token is cancelled first. Without a
    /// token created before dispose, later token calls return the never cancelled token.
    pub fn dispose(&self, cancel: bool) {
        if cancel {
            self.cancel();
        }

        let parent_listener = self.state.lock().unwrap().parent_listener.take();
        if let Some(listener) = parent_listener {
            listener.dispose();
        }

        let mut state = self.state.lock().unwrap();
        match &state.kind {
            TokenKind::Unset => {
                state.kind = TokenKind::NoneToken;
                state.token = Some(none());
            }
            TokenKind::Mutable(mutable) => {
                mutable.dispose();
            }
            TokenKind::Cancelled | TokenKind::NoneToken => {}
        }
    }
}

fn cancel_state(state: &Arc<Mutex<SourceState>>) {
    let mutable = {
        let mut state = state.lock().unwrap();
        match &state.kind {
            TokenKind::Unset => {
                state.kind = TokenKind::Cancelled;
                state.token = Some(cancelled());
                None
            }
            TokenKind::Mutable(mutable) => Some(mutable.clone()),
            TokenKind::Cancelled | TokenKind::NoneToken => None,
        }
    };
    if let Some(mutable) = mutable {
        mutable.cancel();
    }
}

/// Cancels when any input token is cancelled. The lifetime store owns the forwarding
/// subscriptions. A single active input token is returned directly.
pub fn any(
    tokens: &[Arc<dyn CancellationToken>],
    lifetime: &DisposableStore,
) -> Arc<dyn CancellationToken> {
    if tokens.iter().any(|token| token.is_cancellation_requested()) {
        return cancelled();
    }

    let none_token = none();
    let mut active: Vec<Arc<dyn CancellationToken>> = Vec::new();
    for token in tokens {
        if Arc::ptr_eq(token, &none_token) {
            continue;
        }
        if !active.iter().any(|existing| Arc::ptr_eq(existing, token)) {
            active.push(token.clone());
        }
    }
    if active.len() < 2 {
        return active.into_iter().next().unwrap_or_else(none);
    }

    let source = Arc::new(CancellationTokenSource::new(None));
    let source_for_dispose = source.clone();
    lifetime.add(to_disposable(move || {
        if !source_for_dispose.token().is_cancellation_requested() {
            source_for_dispose.dispose(false);
        }
    }));

    let listeners: Arc<DisposableStore> = Arc::new(DisposableStore::new());
    lifetime.add(listeners.clone());
    for token in active {
        let source = source.clone();
        let listeners_ref = listeners.clone();
        let handle = token.on_cancellation_requested(Arc::new(move |_| {
            listeners_ref.clear();
            source.cancel();
        }));
        listeners.add(handle);
    }
    source.token()
}

/// Creates a token that is cancelled when the store is disposed.
pub fn cancel_on_dispose(store: &DisposableStore) -> Arc<dyn CancellationToken> {
    let source = CancellationTokenSource::new(None);
    let token = source.token();
    let state = source.state.clone();
    store.add(to_disposable(move || cancel_state(&state)));
    token
}

struct PoolState {
    total: usize,
    cancelled: usize,
    is_done: bool,
}

struct PoolInner {
    source: CancellationTokenSource,
    listeners: Arc<DisposableStore>,
    state: Mutex<PoolState>,
}

/// Aggregates several tokens. The pool token is cancelled only after every added token was
/// cancelled.
#[derive(Clone)]
pub struct CancellationTokenPool {
    inner: Arc<PoolInner>,
}

impl Default for CancellationTokenPool {
    fn default() -> Self {
        Self::new()
    }
}

impl CancellationTokenPool {
    /// Creates an empty pool.
    pub fn new() -> Self {
        Self {
            inner: Arc::new(PoolInner {
                source: CancellationTokenSource::new(None),
                listeners: Arc::new(DisposableStore::new()),
                state: Mutex::new(PoolState {
                    total: 0,
                    cancelled: 0,
                    is_done: false,
                }),
            }),
        }
    }

    /// Returns the token of the pool.
    pub fn token(&self) -> Arc<dyn CancellationToken> {
        self.inner.source.token()
    }

    /// Adds a token. A token that is already cancelled is counted at once. Tokens added after the
    /// pool is done are ignored.
    pub fn add(&self, token: Arc<dyn CancellationToken>) {
        {
            let mut state = self.inner.state.lock().unwrap();
            if state.is_done {
                return;
            }
            state.total += 1;
            if token.is_cancellation_requested() {
                state.cancelled += 1;
                drop(state);
                self.inner.check();
                return;
            }
        }

        let inner = self.inner.clone();
        let slot: Arc<Mutex<Option<DisposableHandle>>> = Arc::new(Mutex::new(None));
        let slot_inner = slot.clone();
        let inner_for_listener = inner.clone();
        let handle = token.on_cancellation_requested(Arc::new(move |_| {
            let previous = slot_inner.lock().unwrap().take();
            if let Some(previous) = &previous {
                previous.dispose();
                inner_for_listener.listeners.delete_and_leak(previous);
            }
            {
                let mut state = inner_for_listener.state.lock().unwrap();
                state.cancelled += 1;
            }
            inner_for_listener.check();
        }));

        let is_done = {
            let mut slot_guard = slot.lock().unwrap();
            *slot_guard = Some(handle.clone());
            inner.state.lock().unwrap().is_done
        };
        if is_done {
            handle.dispose();
        } else {
            self.inner.listeners.add(handle);
        }
    }

    /// Releases listeners and the source.
    pub fn dispose(&self) {
        self.inner.listeners.dispose();
        self.inner.source.dispose(false);
    }
}

impl PoolInner {
    fn check(&self) {
        let done = {
            let mut state = self.state.lock().unwrap();
            if !state.is_done && state.total > 0 && state.total == state.cancelled {
                state.is_done = true;
                true
            } else {
                false
            }
        };
        if done {
            self.listeners.dispose();
            self.source.cancel();
        }
    }
}

impl Disposable for CancellationTokenPool {
    fn dispose(&self) {
        CancellationTokenPool::dispose(self);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    #[test]
    fn source_cancel_and_dispose() {
        let source = CancellationTokenSource::new(None);
        let token = source.token();
        assert!(!token.is_cancellation_requested());
        let count = Arc::new(AtomicUsize::new(0));
        let count_inner = count.clone();
        let handle = token.on_cancellation_requested(Arc::new(move |_| {
            count_inner.fetch_add(1, Ordering::SeqCst);
        }));

        source.cancel();
        source.cancel();
        assert!(token.is_cancellation_requested());
        assert_eq!(count.load(Ordering::SeqCst), 1);
        assert!(throw_if_canceled(&token).is_err());
        handle.dispose();

        let disposed = CancellationTokenSource::new(None);
        disposed.dispose(false);
        assert!(!disposed.token().is_cancellation_requested());
        assert!(Arc::ptr_eq(&disposed.token(), &none()));

        let disposed_and_cancelled = CancellationTokenSource::new(None);
        disposed_and_cancelled.dispose(true);
        assert!(disposed_and_cancelled.token().is_cancellation_requested());
    }

    #[test]
    fn cancel_before_token_access_returns_cancelled_token() {
        let source = CancellationTokenSource::new(None);
        source.cancel();
        assert!(source.token().is_cancellation_requested());
        source.dispose(false);
        assert!(source.token().is_cancellation_requested());
    }

    #[test]
    fn parent_cancellation_propagates() {
        let parent = CancellationTokenSource::new(None);
        let child = CancellationTokenSource::new(Some(parent.token()));
        assert!(!child.token().is_cancellation_requested());
        parent.cancel();
        assert!(child.token().is_cancellation_requested());
    }

    #[test]
    fn cancelled_token_notifies_late_listeners() {
        let count = Arc::new(AtomicUsize::new(0));
        let count_inner = count.clone();
        cancelled().on_cancellation_requested(Arc::new(move |_| {
            count_inner.fetch_add(1, Ordering::SeqCst);
        }));
        assert_eq!(count.load(Ordering::SeqCst), 0);
        thread::sleep(Duration::from_millis(20));
        assert_eq!(count.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn mutable_token_cancels_once() {
        let token = MutableToken::new();
        let count = Arc::new(AtomicUsize::new(0));
        let count_inner = count.clone();
        token.on_cancellation_requested(Arc::new(move |_| {
            count_inner.fetch_add(1, Ordering::SeqCst);
        }));
        token.cancel();
        token.cancel();
        assert_eq!(count.load(Ordering::SeqCst), 1);
        assert!(token.is_cancellation_requested());
    }

    #[test]
    fn any_returns_single_token_or_combined() {
        let lifetime = DisposableStore::new();
        let single = CancellationTokenSource::new(None);
        let combined = any(&[single.token(), none()], &lifetime);
        assert!(Arc::ptr_eq(&single.token(), &combined));
        assert!(!combined.is_cancellation_requested());
        lifetime.dispose();

        let lifetime = DisposableStore::new();
        let first = CancellationTokenSource::new(None);
        let second = CancellationTokenSource::new(None);
        let combined = any(&[first.token(), second.token()], &lifetime);
        assert!(!combined.is_cancellation_requested());
        first.cancel();
        assert!(combined.is_cancellation_requested());
        lifetime.dispose();

        let lifetime = DisposableStore::new();
        let already = CancellationTokenSource::new(None);
        already.cancel();
        let combined = any(&[already.token(), none()], &lifetime);
        assert!(combined.is_cancellation_requested());
        lifetime.dispose();
    }

    #[test]
    fn cancel_on_dispose_cancels_token() {
        let store = DisposableStore::new();
        let token = cancel_on_dispose(&store);
        assert!(!token.is_cancellation_requested());
        store.dispose();
        assert!(token.is_cancellation_requested());
    }

    #[test]
    fn pool_cancels_after_all_tokens() {
        let pool = CancellationTokenPool::new();
        let first = CancellationTokenSource::new(None);
        let second = CancellationTokenSource::new(None);

        pool.add(first.token());
        pool.add(second.token());
        assert!(!pool.token().is_cancellation_requested());

        first.cancel();
        assert!(!pool.token().is_cancellation_requested());

        second.cancel();
        assert!(pool.token().is_cancellation_requested());

        let late = CancellationTokenSource::new(None);
        pool.add(late.token());
        assert!(pool.token().is_cancellation_requested());
        pool.dispose();
    }
}
