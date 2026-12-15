//! Single-threaded reactive state primitives.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::{Rc, Weak};

/// A callback registered to observe changes to a signal.
type Subscriber = Rc<dyn Fn()>;

struct SignalInner<T> {
    value: RefCell<T>,
    subscribers: Rc<RefCell<BTreeMap<u64, Subscriber>>>,
    next_subscriber_id: Cell<u64>,
}

/// A handle that unregisters a signal callback when dropped.
pub struct Subscription {
    cleanup: Option<Box<dyn FnOnce()>>,
}

impl Drop for Subscription {
    fn drop(&mut self) {
        if let Some(cleanup) = self.cleanup.take() {
            cleanup();
        }
    }
}

/// A cloneable, single-threaded reactive value.
///
/// Clones share the same value. Updates notify subscribers synchronously in
/// registration order, after the mutable value borrow has ended. This
/// primitive does not yet schedule component rebuilds or track dependencies.
#[derive(Clone)]
pub struct Signal<T> {
    inner: Rc<SignalInner<T>>,
}

impl<T> Signal<T> {
    /// Creates a signal containing `value`.
    #[must_use]
    pub fn new(value: T) -> Self {
        Self {
            inner: Rc::new(SignalInner {
                value: RefCell::new(value),
                subscribers: Rc::new(RefCell::new(BTreeMap::new())),
                next_subscriber_id: Cell::new(0),
            }),
        }
    }

    /// Updates the value in place and notifies current subscribers.
    pub fn update(&self, update: impl FnOnce(&mut T)) {
        update(&mut self.inner.value.borrow_mut());
        self.notify();
    }

    /// Replaces the current value and notifies current subscribers.
    pub fn set(&self, value: T) {
        *self.inner.value.borrow_mut() = value;
        self.notify();
    }

    /// Registers a callback and returns a handle that unregisters it on drop.
    ///
    /// Notifications are synchronous and ordered by registration. A
    /// subscriber added while notifying starts on the next update. A
    /// subscriber removed while notifying may still run if it was already
    /// included in that notification's callback snapshot.
    pub fn subscribe(&self, callback: impl Fn() + 'static) -> Subscription {
        let id = self.inner.next_subscriber_id.get();
        self.inner.next_subscriber_id.set(
            id.checked_add(1)
                .expect("signal subscriber ID space exhausted"),
        );
        self.inner
            .subscribers
            .borrow_mut()
            .insert(id, Rc::new(callback));

        let weak_subscribers = Rc::downgrade(&self.inner.subscribers);
        Subscription {
            cleanup: Some(Box::new(move || {
                if let Some(subscribers) = weak_subscribers.upgrade() {
                    subscribers.borrow_mut().remove(&id);
                }
            })),
        }
    }

    fn notify(&self) {
        let callbacks: Vec<Subscriber> =
            self.inner.subscribers.borrow().values().cloned().collect();

        for callback in callbacks {
            callback();
        }
    }
}

impl<T: Clone> Signal<T> {
    /// Clones and returns the current value.
    #[must_use]
    pub fn get(&self) -> T {
        self.inner.value.borrow().clone()
    }
}
