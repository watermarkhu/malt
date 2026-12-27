//! The class hierarchy: the method resolution order of a classdef, and the members a
//! class inherits from its bases.
//!
//! A base is resolved as MATLAB resolves a name in the class file: from the class
//! file's own folder first, then the search path (see [`Index::get_from`]). A base that
//! is not on the path is kept by name only and has no bases of its own. The order is
//! C3 linearisation, as Python uses. MATLAB does not define one, so an inconsistent
//! hierarchy takes the first base that is left instead of failing.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::error::IndexError;
use crate::index::Index;
use crate::model::{Detail, Entity, Kind};

/// A class in a hierarchy: its name as written, and the class when it resolves.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ancestor {
    /// The class's name as written in the classdef (the file's name for the class itself).
    pub name: String,
    /// The class, when the name resolves on the path to a classdef.
    pub entity: Option<Entity>,
}

/// A member a class inherits from one of its bases.
#[derive(Debug, Clone, PartialEq)]
pub struct Inherited {
    /// The base the member comes from, as written in the classdef.
    pub from: String,
    /// The member's name.
    pub name: String,
    /// The member, as the base declares it.
    pub entity: Entity,
}

impl Index {
    /// The classes of `class` in method resolution order. The first entry is `class`
    /// itself, then its bases, each before its own bases. A class without a classdef (a
    /// function, or a class folder without one) has no bases and its order is itself alone.
    pub fn mro(&self, class: &Entity) -> Result<Vec<Ancestor>, IndexError> {
        let start = Ancestor {
            name: class.name.clone(),
            entity: Some(class.clone()),
        };
        let dir = folder_of(class);
        self.linearize(start, dir, &mut Vec::new())
    }

    /// The members that `class` inherits: the members of each base in method resolution
    /// order, skipping names the class declares itself and names an earlier base gave.
    pub fn inherited_members(&self, class: &Entity) -> Result<Vec<Inherited>, IndexError> {
        let mut seen: BTreeSet<String> = class.members.keys().cloned().collect();
        let mut out = Vec::new();
        for ancestor in self.mro(class)?.iter().skip(1) {
            let Some(entity) = &ancestor.entity else {
                continue;
            };
            for (name, member) in &entity.members {
                if seen.insert(name.clone()) {
                    out.push(Inherited {
                        from: ancestor.name.clone(),
                        name: name.clone(),
                        entity: member.clone(),
                    });
                }
            }
        }
        Ok(out)
    }

    /// The linearisation of `node`, whose bases are resolved from `dir`. `stack` holds
    /// the names being linearised: a base already on it is a cycle, an error.
    fn linearize(
        &self,
        node: Ancestor,
        dir: Option<PathBuf>,
        stack: &mut Vec<String>,
    ) -> Result<Vec<Ancestor>, IndexError> {
        let Some(entity) = node.entity.clone() else {
            return Ok(vec![node]);
        };
        let mut bases = Vec::new();
        for name in entity.bases() {
            bases.push(self.resolve_base(name, dir.as_deref())?);
        }
        stack.push(node.name.clone());
        let mut sequences = Vec::new();
        for base in &bases {
            if let Some(at) = stack.iter().position(|name| *name == base.name) {
                let mut chain: Vec<&str> = stack[at..].iter().map(String::as_str).collect();
                chain.push(&base.name);
                return Err(IndexError::CyclicBase(chain.join(" -> ")));
            }
            let base_dir = base.entity.as_ref().and_then(folder_of);
            sequences.push(self.linearize(base.clone(), base_dir, stack)?);
        }
        stack.pop();
        sequences.push(bases);

        let mut out = vec![node];
        out.extend(c3_merge(sequences));
        Ok(out)
    }

    /// A base as written, resolved to its classdef (a file or a class folder) when it is
    /// on the path. A file next to the class that is not a classdef, such as a method in
    /// its class folder, does not hide a class on the path.
    fn resolve_base(&self, name: &str, dir: Option<&Path>) -> Result<Ancestor, IndexError> {
        let mut found = match dir {
            Some(dir) => self.get_from(name, dir)?.filter(is_classdef),
            None => None,
        };
        if found.is_none() {
            found = self.get(name)?.filter(is_classdef);
        }
        Ok(Ancestor {
            name: name.to_string(),
            entity: found,
        })
    }
}

/// Whether `entity` is a class with a classdef: a class file, or a class folder that has one.
fn is_classdef(entity: &Entity) -> bool {
    matches!(entity.detail, Detail::Class { .. })
}

/// The folder that holds the class file of `entity`, where its bases are looked up. The
/// path of a class folder is that folder already.
fn folder_of(entity: &Entity) -> Option<PathBuf> {
    if entity.kind == Kind::ClassFolder {
        return entity.path.clone();
    }
    entity
        .path
        .as_deref()
        .and_then(Path::parent)
        .map(Path::to_path_buf)
}

/// C3 merge: the next class is the first head of a sequence that is in no sequence's
/// tail. When none is, the first head is taken, so an inconsistent hierarchy still ends.
fn c3_merge(mut sequences: Vec<Vec<Ancestor>>) -> Vec<Ancestor> {
    let mut out: Vec<Ancestor> = Vec::new();
    sequences.retain(|s| !s.is_empty());
    while !sequences.is_empty() {
        let next = sequences
            .iter()
            .map(|s| &s[0])
            .find(|head| {
                !sequences
                    .iter()
                    .any(|s| s[1..].iter().any(|other| other.name == head.name))
            })
            .unwrap_or(&sequences[0][0])
            .clone();
        for sequence in &mut sequences {
            if sequence[0].name == next.name {
                sequence.remove(0);
            }
        }
        sequences.retain(|s| !s.is_empty());
        if !out.iter().any(|a| a.name == next.name) {
            out.push(next);
        }
    }
    out
}
