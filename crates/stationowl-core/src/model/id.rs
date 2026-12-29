// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Stable ids (D-011): the path of names from the plant down to an element, `GEN/HPU/PT1`.

use std::fmt;

/// A model path. It is the tag name everywhere, so it only holds names joined by `/`.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Id(String);

/// Why a text is not an id.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BadId(pub String);

impl fmt::Display for BadId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "'{}' is not a valid id", self.0)
    }
}

impl std::error::Error for BadId {}

/// A name is an ASCII letter followed by letters, digits and `_`.
pub fn is_name(text: &str) -> bool {
    text.starts_with(|c: char| c.is_ascii_alphabetic())
        && text.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

impl Id {
    /// Parses `HPU/PT1`; printing it (`Display`) gives the same text back.
    pub fn parse(text: &str) -> Result<Id, BadId> {
        if text.split('/').all(is_name) {
            Ok(Id(text.to_string()))
        } else {
            Err(BadId(text.to_string()))
        }
    }

    /// The id of `path` (a name or a relative path) inside `scope`; no scope means the plant.
    pub fn join(scope: Option<&Id>, path: &str) -> Result<Id, BadId> {
        match scope {
            Some(scope) => Id::parse(&format!("{scope}/{path}")),
            None => Id::parse(path),
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The last name of the path.
    pub fn name(&self) -> &str {
        self.0.rsplit('/').next().unwrap_or(&self.0)
    }

    /// The path without its last name; `None` for a top-level element.
    pub fn parent(&self) -> Option<Id> {
        self.0.rsplit_once('/').map(|(p, _)| Id(p.to_string()))
    }

    /// True when `self` lies anywhere below `other`.
    pub fn is_inside(&self, other: &Id) -> bool {
        self.0
            .strip_prefix(other.as_str())
            .is_some_and(|rest| rest.starts_with('/'))
    }
}

impl fmt::Display for Id {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_round_trip() {
        for text in ["HPU", "HPU/P1", "GEN/HPU/P1", "a_b/c9"] {
            assert_eq!(Id::parse(text).unwrap().to_string(), text);
        }
    }

    #[test]
    fn bad_ids_are_refused() {
        for text in ["", "/", "HPU/", "/P1", "HPU//P1", "1P", "P 1", "P-1", "PÜ"] {
            assert!(Id::parse(text).is_err(), "{text}");
        }
    }

    #[test]
    fn paths_nest() {
        let gen_unit = Id::parse("GEN").unwrap();
        let id = Id::join(Some(&gen_unit), "HPU/P1").unwrap();
        assert_eq!(id.name(), "P1");
        assert_eq!(id.parent().unwrap().as_str(), "GEN/HPU");
        assert!(id.is_inside(&gen_unit));
        assert!(!Id::parse("GEN2/P1").unwrap().is_inside(&gen_unit));
        assert!(!gen_unit.is_inside(&gen_unit));
        assert_eq!(gen_unit.parent(), None);
    }
}
