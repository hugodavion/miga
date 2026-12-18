//! One cancellation flag per kind of calculation, so stopping one never stops another.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// The flag of the latest calculation of each kind ("analysis", "advice",
/// "potential", "rotation").
#[derive(Default)]
pub struct Cancels(Mutex<HashMap<String, Arc<AtomicBool>>>);

impl Cancels {
    /// A fresh, not-cancelled flag for a calculation that starts now. It replaces the
    /// previous flag of that kind; calculations of other kinds are not touched.
    pub fn begin(&self, kind: &str) -> Arc<AtomicBool> {
        let flag = Arc::new(AtomicBool::new(false));
        if let Ok(mut flags) = self.0.lock() {
            flags.insert(kind.to_string(), flag.clone());
        }
        flag
    }

    /// Cancels the calculation of `kind`, or every running one when `kind` is `None`.
    pub fn cancel(&self, kind: Option<&str>) {
        let Ok(flags) = self.0.lock() else { return };
        for (k, flag) in flags.iter() {
            if kind.is_none_or(|wanted| wanted == k) {
                flag.store(true, Ordering::SeqCst);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stopped(f: &Arc<AtomicBool>) -> bool {
        f.load(Ordering::SeqCst)
    }

    #[test]
    fn cancelling_one_kind_leaves_the_others_running() {
        let c = Cancels::default();
        let analysis = c.begin("analysis");
        let rotation = c.begin("rotation");
        c.cancel(Some("rotation"));
        assert!(stopped(&rotation));
        assert!(!stopped(&analysis));
    }

    #[test]
    fn starting_a_calculation_does_not_clear_another_ones_cancellation() {
        let c = Cancels::default();
        let advice = c.begin("advice");
        c.cancel(Some("advice"));
        // A rotation starting meanwhile must not un-cancel the advice that was stopped.
        let _rotation = c.begin("rotation");
        assert!(stopped(&advice));
        // A new calculation of the same kind starts clean, and the old one stays stopped.
        let again = c.begin("advice");
        assert!(!stopped(&again));
        assert!(stopped(&advice));
    }

    #[test]
    fn cancelling_without_a_kind_stops_everything() {
        let c = Cancels::default();
        let a = c.begin("analysis");
        let b = c.begin("potential");
        c.cancel(None);
        assert!(stopped(&a) && stopped(&b));
    }

    #[test]
    fn an_unknown_kind_cancels_nothing() {
        let c = Cancels::default();
        let a = c.begin("analysis");
        c.cancel(Some("nope"));
        assert!(!stopped(&a));
    }
}
