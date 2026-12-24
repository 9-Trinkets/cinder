use crate::content::types::ItemDefinition;
use std::sync::RwLock;

/// Thread-safe runtime registry for dynamically generated drop items (e.g.
/// catalog-synthesized item variants), holding heap-boxed entries so callers
/// can borrow `&ItemDefinition` for the lifetime of the registry.
#[derive(Debug, Default)]
pub struct DynamicItemRegistry {
    entries: RwLock<Vec<Box<ItemDefinition>>>,
}

impl DynamicItemRegistry {
    pub fn new() -> Self {
        Self {
            entries: RwLock::new(Vec::new()),
        }
    }

    pub fn insert(&self, entry: ItemDefinition) {
        let mut lock = self.entries.write().unwrap();
        if !lock.iter().any(|e| e.id == entry.id) {
            lock.push(Box::new(entry));
        }
    }

    pub fn get(&self, id: &str) -> Option<&ItemDefinition> {
        let lock = self.entries.read().unwrap();
        for entry in lock.iter() {
            if entry.id == id {
                let ptr: *const ItemDefinition = &**entry;
                // SAFETY: Boxed entries are heap-allocated and never moved or
                // deallocated during the lifetime of DynamicItemRegistry.
                return Some(unsafe { &*ptr });
            }
        }
        None
    }

    pub fn all(&self) -> Vec<&ItemDefinition> {
        let lock = self.entries.read().unwrap();
        lock.iter()
            .map(|entry| {
                let ptr: *const ItemDefinition = &**entry;
                // SAFETY: Boxed entries are heap-allocated and never moved or
                // deallocated during the lifetime of DynamicItemRegistry.
                unsafe { &*ptr }
            })
            .collect()
    }
}
