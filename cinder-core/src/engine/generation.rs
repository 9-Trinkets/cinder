pub mod structured;

use std::{
    cell::RefCell,
    sync::{Arc, Mutex},
    time::Instant,
};

#[derive(Clone, Copy)]
pub enum Operation {
    Campaign,
    Floor,
    Dialogue,
}

impl Operation {
    pub const fn code(self) -> &'static str {
        match self {
            Self::Campaign => "campaign",
            Self::Floor => "floor",
            Self::Dialogue => "dialogue",
        }
    }
}

#[derive(Clone, Copy)]
pub struct Failure {
    pub category: &'static str,
    pub reason: &'static str,
    pub stage: &'static str,
}

impl Failure {
    pub const fn new(category: &'static str, reason: &'static str, stage: &'static str) -> Self {
        Self {
            category,
            reason,
            stage,
        }
    }

    pub fn provider(error: &str, stage: &'static str) -> Self {
        let text = error.to_ascii_lowercase();
        if text.contains("timed out") || text.contains("timeout") {
            Self::new("timeout", "provider_timeout", stage)
        } else {
            Self::new("provider", "provider_error", stage)
        }
    }
}

pub struct Attempt {
    pub operation: Operation,
    pub duration_ms: i64,
    pub failure: Option<Failure>,
}

thread_local! {
    static COLLECTOR: RefCell<Collector> = const { RefCell::new(Collector(None)) };
}

#[derive(Clone)]
pub(crate) struct Collector(Option<Arc<Mutex<Option<Vec<Attempt>>>>>);

impl Collector {
    pub(crate) fn current() -> Self {
        COLLECTOR.with_borrow(Clone::clone)
    }

    pub(crate) fn enter<T>(&self, run: impl FnOnce() -> T) -> T {
        struct Restore(Collector);
        impl Drop for Restore {
            fn drop(&mut self) {
                COLLECTOR.replace(Collector(self.0.0.take()));
            }
        }
        let _restore = Restore(COLLECTOR.replace(self.clone()));
        run()
    }
}

/// Scope collection to one blocking engine execution; no prompts or response text cross this boundary.
pub fn collect<T>(run: impl FnOnce() -> T) -> (T, Vec<Attempt>) {
    let attempts = Arc::new(Mutex::new(Some(Vec::new())));
    let result = Collector(Some(attempts.clone())).enter(run);
    let captured = attempts.lock().unwrap().take().unwrap_or_default();
    (result, captured)
}

pub(crate) fn observe<T>(
    operation: Operation,
    run: impl FnOnce() -> T,
    failure: impl FnOnce(&T) -> Option<Failure>,
) -> T {
    let start = Instant::now();
    let result = run();
    if let Collector(Some(capture)) = Collector::current() {
        let attempt = Attempt {
            operation,
            duration_ms: start.elapsed().as_millis().min(i64::MAX as u128) as i64,
            failure: failure(&result),
        };
        if let Some(attempts) = capture.lock().unwrap().as_mut() {
            attempts.push(attempt);
        }
    }
    result
}
