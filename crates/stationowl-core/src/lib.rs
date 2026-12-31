// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! The plant model of stationowl: semantic types, stable ids, queries, and the `.plant` language.

pub mod json;
pub mod lang;
pub mod lists;
pub mod model;

/// Version of the workspace, as `stationowl --version` prints it.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[cfg(test)]
mod tests {
    use super::VERSION;

    #[test]
    fn version_has_three_parts() {
        assert_eq!(VERSION.split('.').count(), 3);
    }
}
