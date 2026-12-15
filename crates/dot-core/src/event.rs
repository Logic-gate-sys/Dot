//! Platform-independent input event contracts.

use std::rc::Rc;

use crate::TestId;

/// A press event that bubbles from its target toward the root.
pub struct PressEvent {
    target: TestId,
    propagation_stopped: bool,
}

impl PressEvent {
    pub(crate) fn new(target: TestId) -> Self {
        Self {
            target,
            propagation_stopped: false,
        }
    }

    /// Returns the test ID of the element that received the press.
    #[must_use]
    pub fn target(&self) -> &TestId {
        &self.target
    }

    /// Prevents this event from reaching further ancestors.
    pub fn stop_propagation(&mut self) {
        self.propagation_stopped = true;
    }

    /// Returns whether propagation has been stopped.
    #[must_use]
    pub fn is_propagation_stopped(&self) -> bool {
        self.propagation_stopped
    }
}

/// Callback type used by element press handlers.
pub type PressHandler = Rc<dyn Fn(&mut PressEvent)>;
