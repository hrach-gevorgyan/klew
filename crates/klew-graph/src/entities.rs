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
            id,
            kind,
            name: name.to_string(),
            raw_name: raw_name.to_string(),
            resolution,
            defined_at: None,
            is_external: false,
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

    pub fn mark_external(&mut self, id: EntityId) {
        if let Some(entity) = self.entities.get_mut(id.0 as usize) {
            entity.is_external = true;
        }
    }

    pub fn get(&self, id: EntityId) -> Option<&Entity> {
        self.entities.get(id.0 as usize)
    }

    pub fn into_entities(self) -> Vec<Entity> {
        self.entities
    }
}

/// Normalizes a program path into an entity name: forward slashes, uppercase,
/// no leading `./`. Case-insensitive because Windows and Linux disagree and a
/// study is analysed on both.
pub fn normalize_path(path: &str) -> String {
    path.replace('\\', "/")
        .trim_start_matches("./")
        .to_ascii_uppercase()
}

/// Whether an `%include` target refers to a known program. Includes are
/// written relative to wherever SAS happened to be run from, so matching is by
/// path suffix rather than by exact equality.
pub fn include_matches(program_path: &str, include_target: &str) -> bool {
    let program = normalize_path(program_path);
    let target = normalize_path(include_target);

    if program == target {
        return true;
    }
    match program.len().checked_sub(target.len()) {
        Some(offset) if offset > 0 => {
            program.ends_with(&target) && program.as_bytes().get(offset - 1) == Some(&b'/')
        }
        _ => false,
    }
}
