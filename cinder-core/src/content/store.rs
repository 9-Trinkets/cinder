use super::types::{ActorDefinition, ItemDefinition, WaveDefinition};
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
            Self::NotFound(s) => write!(f, "content not found: {s}"),
            Self::Storage(s) => write!(f, "storage error: {s}"),
        }
    }
}

impl std::error::Error for ContentStoreError {}

pub trait HasId {
    fn id(&self) -> &str;
}

impl HasId for ItemDefinition {
    fn id(&self) -> &str {
        &self.id
    }
}

impl HasId for ActorDefinition {
    fn id(&self) -> &str {
        &self.id
    }
}

impl HasId for WaveDefinition {
    fn id(&self) -> &str {
        &self.id
    }
}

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

    fn save_actor(&self, play_id: &str, actor: &ActorDefinition) -> Result<(), ContentStoreError>;
    fn save_actors(
        &self,
        play_id: &str,
        actors: &[ActorDefinition],
    ) -> Result<(), ContentStoreError>;
    fn get_actors(&self, play_id: &str) -> Result<Vec<ActorDefinition>, ContentStoreError>;
    fn get_actor(
        &self,
        play_id: &str,
        actor_id: &str,
    ) -> Result<Option<ActorDefinition>, ContentStoreError>;

    fn save_wave(&self, play_id: &str, wave: &WaveDefinition) -> Result<(), ContentStoreError>;
    fn save_waves(&self, play_id: &str, waves: &[WaveDefinition]) -> Result<(), ContentStoreError>;
    fn get_waves(&self, play_id: &str) -> Result<Vec<WaveDefinition>, ContentStoreError>;
    fn get_wave(
        &self,
        play_id: &str,
        wave_id: &str,
    ) -> Result<Option<WaveDefinition>, ContentStoreError>;
}

/// Thread-safe in-memory implementation of `DynamicContentStore`.
#[derive(Debug, Default, Clone)]
pub struct InMemoryDynamicContentStore {
    items_by_play: Arc<RwLock<HashMap<String, Vec<ItemDefinition>>>>,
    actors_by_play: Arc<RwLock<HashMap<String, Vec<ActorDefinition>>>>,
    waves_by_play: Arc<RwLock<HashMap<String, Vec<WaveDefinition>>>>,
}

impl InMemoryDynamicContentStore {
    pub fn new() -> Self {
        Self {
            items_by_play: Arc::new(RwLock::new(HashMap::new())),
            actors_by_play: Arc::new(RwLock::new(HashMap::new())),
            waves_by_play: Arc::new(RwLock::new(HashMap::new())),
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

    fn save_actor(&self, play_id: &str, actor: &ActorDefinition) -> Result<(), ContentStoreError> {
        let mut map = self
            .actors_by_play
            .write()
            .map_err(|e| ContentStoreError::Storage(e.to_string()))?;
        let actors = map.entry(play_id.to_string()).or_default();
        if let Some(pos) = actors.iter().position(|a| a.id == actor.id) {
            actors[pos] = actor.clone();
        } else {
            actors.push(actor.clone());
        }
        Ok(())
    }

    fn save_actors(
        &self,
        play_id: &str,
        actors: &[ActorDefinition],
    ) -> Result<(), ContentStoreError> {
        for actor in actors {
            self.save_actor(play_id, actor)?;
        }
        Ok(())
    }

    fn get_actors(&self, play_id: &str) -> Result<Vec<ActorDefinition>, ContentStoreError> {
        let map = self
            .actors_by_play
            .read()
            .map_err(|e| ContentStoreError::Storage(e.to_string()))?;
        Ok(map.get(play_id).cloned().unwrap_or_default())
    }

    fn get_actor(
        &self,
        play_id: &str,
        actor_id: &str,
    ) -> Result<Option<ActorDefinition>, ContentStoreError> {
        let map = self
            .actors_by_play
            .read()
            .map_err(|e| ContentStoreError::Storage(e.to_string()))?;
        Ok(map
            .get(play_id)
            .and_then(|actors| actors.iter().find(|a| a.id == actor_id).cloned()))
    }

    fn save_wave(&self, play_id: &str, wave: &WaveDefinition) -> Result<(), ContentStoreError> {
        let mut map = self
            .waves_by_play
            .write()
            .map_err(|e| ContentStoreError::Storage(e.to_string()))?;
        let waves = map.entry(play_id.to_string()).or_default();
        if let Some(pos) = waves.iter().position(|w| w.id == wave.id) {
            waves[pos] = wave.clone();
        } else {
            waves.push(wave.clone());
        }
        Ok(())
    }

    fn save_waves(&self, play_id: &str, waves: &[WaveDefinition]) -> Result<(), ContentStoreError> {
        for wave in waves {
            self.save_wave(play_id, wave)?;
        }
        Ok(())
    }

    fn get_waves(&self, play_id: &str) -> Result<Vec<WaveDefinition>, ContentStoreError> {
        let map = self
            .waves_by_play
            .read()
            .map_err(|e| ContentStoreError::Storage(e.to_string()))?;
        Ok(map.get(play_id).cloned().unwrap_or_default())
    }

    fn get_wave(
        &self,
        play_id: &str,
        wave_id: &str,
    ) -> Result<Option<WaveDefinition>, ContentStoreError> {
        let map = self
            .waves_by_play
            .read()
            .map_err(|e| ContentStoreError::Storage(e.to_string()))?;
        Ok(map
            .get(play_id)
            .and_then(|waves| waves.iter().find(|w| w.id == wave_id).cloned()))
    }
}

/// Generic thread-safe registry that stores dynamic content entities in heap boxes
/// allowing safe concurrent access and reference retrieval.
#[derive(Debug, Default)]
pub struct DynamicRegistry<T: HasId> {
    entries: RwLock<Vec<Box<T>>>,
}

impl<T: HasId> DynamicRegistry<T> {
    pub fn new() -> Self {
        Self {
            entries: RwLock::new(Vec::new()),
        }
    }

    pub fn insert(&self, entry: T) {
        let mut lock = self.entries.write().unwrap();
        if !lock.iter().any(|e| e.id() == entry.id()) {
            lock.push(Box::new(entry));
        }
    }

    pub fn insert_all(&self, entries: impl IntoIterator<Item = T>) {
        for entry in entries {
            self.insert(entry);
        }
    }

    pub fn get(&self, id: &str) -> Option<&T> {
        let lock = self.entries.read().unwrap();
        for entry in lock.iter() {
            if entry.id() == id {
                let ptr: *const T = &**entry;
                // SAFETY: Boxed entries are heap-allocated and never moved or deallocated
                // during the lifetime of DynamicRegistry.
                return Some(unsafe { &*ptr });
            }
        }
        None
    }

    pub fn all(&self) -> Vec<&T> {
        let lock = self.entries.read().unwrap();
        lock.iter()
            .map(|entry| {
                let ptr: *const T = &**entry;
                unsafe { &*ptr }
            })
            .collect()
    }
}

pub type DynamicItemRegistry = DynamicRegistry<ItemDefinition>;
pub type DynamicActorRegistry = DynamicRegistry<ActorDefinition>;
pub type DynamicWaveRegistry = DynamicRegistry<WaveDefinition>;
