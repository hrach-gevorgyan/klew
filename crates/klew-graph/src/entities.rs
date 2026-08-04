//! Entity deduplication.
//!
//! Two references to the same dataset must become one node. `SDTM.DM` written
//! by one program and read by four is a single entity with fan-in 4 — get the
//! key wrong and the graph fragments into five nodes that share no edges, and
//! nothing about the output looks broken.

use std::collections::HashMap;

use klew_model::{Entity, EntityId, EntityKind, Resolution, SourceSpan};

/// Ranks resolutions so an entity keeps the best answer any reference gave.
/// The same dataset may be named literally in one program and through a macro
/// variable in another; the entity is as knowable as its clearest mention.
fn confidence(resolution: &Resolution) -> u8 {
    match resolution {
        Resolution::Literal => 3,
        Resolution::ResolvedMacroVar { .. } => 2,
        Resolution::PartiallyResolved { .. } => 1,
        Resolution::Unresolvable { .. } => 0,
    }
}

#[derive(Debug, Default)]
pub struct EntityRegistry {
    entities: Vec<Entity>,
    /// `(kind, normalized name)` — the deduplication key.
    index: HashMap<(EntityKind, String), EntityId>,
}

impl EntityRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the entity for this name, creating it on first sight. A later
    /// reference with a better resolution upgrades the entity; one with a
    /// worse resolution leaves it alone.
    pub fn intern(
        &mut self,
        kind: EntityKind,
        name: &str,
        raw_name: &str,
        resolution: Resolution,
    ) -> EntityId {
        self.intern_as(kind, name, raw_name, resolution, false)
    }

    /// As `intern`, but marks an entity whose identity Klew fabricated.
    pub fn intern_as(
        &mut self,
        kind: EntityKind,
        name: &str,
        raw_name: &str,
        resolution: Resolution,
        is_synthetic: bool,
    ) -> EntityId {
        let key = (kind, name.to_string());

        if let Some(id) = self.index.get(&key) {
            let existing = &mut self.entities[id.0 as usize];
            if confidence(&resolution) > confidence(&existing.resolution) {
                existing.resolution = resolution;
                existing.raw_name = raw_name.to_string();
            }
            return *id;
        }

        let id = EntityId(self.entities.len() as u32);
        self.entities.push(Entity {
            role: None,
            params: Vec::new(),
            value_count: None,
            // Only a dataset has a stage, and it follows from the library
            // name, so it is set once here rather than by every caller.
            stage: if kind == EntityKind::Dataset {
                klew_model::DataStage::from_library(name)
            } else {
                None
            },
            id,
            kind,
            name: name.to_string(),
            raw_name: raw_name.to_string(),
            resolution,
            defined_at: None,
            is_external: false,
            is_synthetic,
            metrics: None,
        });
        self.index.insert(key, id);
        id
    }

    pub fn set_defined_at(&mut self, id: EntityId, at: SourceSpan) {
        if let Some(entity) = self.entities.get_mut(id.0 as usize) {
            entity.defined_at = Some(at);
        }
    }

    /// Records a macro's declared parameters, once, at its definition.
    pub fn set_params(&mut self, id: EntityId, params: Vec<String>) {
        if let Some(entity) = self.entities.get_mut(id.0 as usize) {
            if entity.params.is_empty() {
                entity.params = params;
            }
        }
    }

    /// Records how many values a format maps, at its definition.
    pub fn set_value_count(&mut self, id: EntityId, values: u32) {
        if let Some(entity) = self.entities.get_mut(id.0 as usize) {
            entity.value_count = Some(values);
        }
    }

    pub fn mark_external(&mut self, id: EntityId) {
        if let Some(entity) = self.entities.get_mut(id.0 as usize) {
            entity.is_external = true;
        }
    }

    pub fn get(&self, id: EntityId) -> Option<&Entity> {
        self.entities.get(id.0 as usize)
    }

    /// Read-only view, for passes that decide something about every entity
    /// once all the facts are in.
    pub fn entities(&self) -> &[Entity] {
        &self.entities
    }

    pub fn into_entities(self) -> Vec<Entity> {
        self.entities
    }
}
