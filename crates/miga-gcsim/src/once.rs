//! Each keyed job runs once, even when several threads ask for it at the same time.
//!
//! Two published rotations can give the very same gcsim configuration (the fight
//! length is rounded to the second). Simulated twice in parallel, each run draws its
//! own random fights and the two means differ by a fraction of a percent, so the
//! ranking depended on which one finished first. The second asker now waits for the
//! first one and takes its measurement.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

/// Results by key, each computed by the first thread that asked for it.
pub struct Once<T: Clone> {
    slots: Mutex<BTreeMap<String, Arc<Mutex<Option<T>>>>>,
}

impl<T: Clone> Once<T> {
    pub fn new() -> Self {
        Self {
            slots: Mutex::new(BTreeMap::new()),
        }
    }

    /// The result for `key`: `run` is called by the first asker only; the others
    /// wait for it and get a copy. The flag is `true` when the result came from
    /// another asker.
    pub fn get_or_run(&self, key: &str, run: impl FnOnce() -> T) -> (T, bool) {
        let slot = self
            .slots
            .lock()
            .expect("slots")
            .entry(key.to_string())
            .or_default()
            .clone();
        // Held while `run` goes on: the other askers of this key block here, the
        // askers of other keys are not held up.
        let mut done = slot.lock().expect("slot");
        if let Some(v) = &*done {
            return (v.clone(), true);
        }
        let v = run();
        *done = Some(v.clone());
        (v, false)
    }
}

impl<T: Clone> Default for Once<T> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn a_key_asked_by_many_threads_at_once_runs_once() {
        let once: Once<usize> = Once::new();
        let runs = AtomicUsize::new(0);
        let results: Mutex<Vec<(usize, bool)>> = Mutex::new(Vec::new());
        std::thread::scope(|s| {
            for _ in 0..8 {
                s.spawn(|| {
                    let r = once.get_or_run("same", || {
                        // Long enough for every other thread to arrive meanwhile.
                        std::thread::sleep(std::time::Duration::from_millis(50));
                        runs.fetch_add(1, Ordering::SeqCst) + 100
                    });
                    results.lock().unwrap().push(r);
                });
            }
        });
        assert_eq!(runs.load(Ordering::SeqCst), 1);
        let results = results.into_inner().unwrap();
        assert!(results.iter().all(|(v, _)| *v == 100), "{results:?}");
        assert_eq!(results.iter().filter(|(_, shared)| !shared).count(), 1);
    }

    #[test]
    fn different_keys_each_run() {
        let once: Once<u32> = Once::new();
        assert_eq!(once.get_or_run("a", || 1), (1, false));
        assert_eq!(once.get_or_run("b", || 2), (2, false));
        assert_eq!(once.get_or_run("a", || 3), (1, true));
    }
}
