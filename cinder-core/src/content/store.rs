use super::types::ItemDefinition;
use std::collections::HashMap;
use std::sync::{Arc, RwLock};

#[derive(Debug, Clone)]
pub enum ContentStoreError {
    NotFound(String),
    Storage(String),
}

impl std::fmt::Display for ContentStoreError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotFound(s) => write!(f, "item not found: {s}"),
            Self::Storage(s) => write!(f, "storage error: {s}"),
        }
    }
}

impl std::error::Error for ContentStoreError {}

/// A database-like interface for managing dynamically generated content.
/// Implementations may be in-memory (for tests and standalone play) or backed
/// by PostgreSQL (for persistent multi-session servers).
pub trait DynamicContentStore: Send + Sync + std::fmt::Debug {
    fn save_item(&self, play_id: &str, item: &ItemDefinition) -> Result<(), ContentStoreError>;
    fn save_items(&self, play_id: &str, items: &[ItemDefinition]) -> Result<(), ContentStoreError>;
    fn get_items(&self, play_id: &str) -> Result<Vec<ItemDefinition>, ContentStoreError>;
    fn get_item(
        &self,
        play_id: &str,
        item_id: &str,
    ) -> Result<Option<ItemDefinition>, ContentStoreError>;
}

/// Thread-safe in-memory implementation of `DynamicContentStore`.
#[derive(Debug, Default, Clone)]
pub struct InMemoryDynamicContentStore {
    items_by_play: Arc<RwLock<HashMap<String, Vec<ItemDefinition>>>>,
}

impl InMemoryDynamicContentStore {
    pub fn new() -> Self {
        Self {
            items_by_play: Arc::new(RwLock::new(HashMap::new())),
        }
    }
}

impl DynamicContentStore for InMemoryDynamicContentStore {
    fn save_item(&self, play_id: &str, item: &ItemDefinition) -> Result<(), ContentStoreError> {
        let mut map = self
            .items_by_play
            .write()
            .map_err(|e| ContentStoreError::Storage(e.to_string()))?;
        let items = map.entry(play_id.to_string()).or_default();
        if let Some(pos) = items.iter().position(|i| i.id == item.id) {
            items[pos] = item.clone();
        } else {
            items.push(item.clone());
        }
        Ok(())
    }

    fn save_items(&self, play_id: &str, items: &[ItemDefinition]) -> Result<(), ContentStoreError> {
        for item in items {
            self.save_item(play_id, item)?;
        }
        Ok(())
    }

    fn get_items(&self, play_id: &str) -> Result<Vec<ItemDefinition>, ContentStoreError> {
        let map = self
            .items_by_play
            .read()
            .map_err(|e| ContentStoreError::Storage(e.to_string()))?;
        Ok(map.get(play_id).cloned().unwrap_or_default())
    }

    fn get_item(
        &self,
        play_id: &str,
        item_id: &str,
    ) -> Result<Option<ItemDefinition>, ContentStoreError> {
        let map = self
            .items_by_play
            .read()
            .map_err(|e| ContentStoreError::Storage(e.to_string()))?;
        Ok(map
            .get(play_id)
            .and_then(|items| items.iter().find(|i| i.id == item_id).cloned()))
    }
}

/// Thread-safe registry that stores dynamic items in heap boxes
/// allowing safe concurrent access and reference retrieval.
#[derive(Debug, Default)]
pub struct DynamicItemRegistry {
    items: RwLock<Vec<Box<ItemDefinition>>>,
}

impl DynamicItemRegistry {
    pub fn new() -> Self {
        Self {
            items: RwLock::new(Vec::new()),
        }
    }

    pub fn insert(&self, item: ItemDefinition) {
        let mut lock = self.items.write().unwrap();
        if !lock.iter().any(|i| i.id == item.id) {
            lock.push(Box::new(item));
        }
    }

    pub fn insert_all(&self, items: impl IntoIterator<Item = ItemDefinition>) {
        for item in items {
            self.insert(item);
        }
    }

    pub fn get(&self, item_id: &str) -> Option<&ItemDefinition> {
        let lock = self.items.read().unwrap();
        for item in lock.iter() {
            if item.id == item_id {
                let ptr: *const ItemDefinition = &**item;
                // SAFETY: Boxed items are heap-allocated and never moved or deallocated
                // during the lifetime of DynamicItemRegistry.
                return Some(unsafe { &*ptr });
            }
        }
        None
    }

    pub fn all(&self) -> Vec<&ItemDefinition> {
        let lock = self.items.read().unwrap();
        lock.iter()
            .map(|item| {
                let ptr: *const ItemDefinition = &**item;
                unsafe { &*ptr }
            })
            .collect()
    }
}
