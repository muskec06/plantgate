// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! The source files of one plant.

use std::io;
use std::path::Path;

/// Named texts, in the order they are read.
#[derive(Clone, Debug, Default)]
pub struct Files {
    files: Vec<(String, String)>,
}

impl Files {
    /// One text under a name, for tests and generated plants.
    pub fn single(name: &str, text: &str) -> Files {
        let mut files = Files::default();
        files.add(name, text);
        files
    }

    pub fn add(&mut self, name: &str, text: &str) {
        self.files.push((name.to_string(), text.to_string()));
    }

    /// A `.plant` file, or every `.plant` file directly in a folder, sorted by name.
    pub fn load(path: &Path) -> io::Result<Files> {
        Files::of_kind(path, "plant")
    }

    /// One file, or every file with this ending directly in a folder, sorted by name.
    pub fn of_kind(path: &Path, ending: &str) -> io::Result<Files> {
        let mut paths = Vec::new();
        if path.is_dir() {
            for entry in std::fs::read_dir(path)? {
                let path = entry?.path();
                if path.extension().is_some_and(|e| e == ending) {
                    paths.push(path);
                }
            }
            paths.sort();
            if paths.is_empty() {
                let message = format!("no .{ending} files in this folder");
                return Err(io::Error::new(io::ErrorKind::NotFound, message));
            }
        } else {
            paths.push(path.to_path_buf());
        }
        let mut files = Files::default();
        for path in paths {
            let text = std::fs::read_to_string(&path)
                .map_err(|e| io::Error::new(e.kind(), format!("{}: {e}", path.display())))?;
            files.add(&path.display().to_string().replace('\\', "/"), &text);
        }
        Ok(files)
    }

    /// All files as one text that means the same, each under a comment with its name.
    pub fn joined(&self) -> String {
        let one = |(name, text): &(String, String)| {
            let name = name.rsplit('/').next().unwrap_or(name);
            let text = text.strip_prefix('\u{feff}').unwrap_or(text);
            let end = if text.ends_with('\n') || text.is_empty() {
                ""
            } else {
                "\n"
            };
            format!("# file {name}\n{text}{end}")
        };
        self.files.iter().map(one).collect()
    }

    pub fn name(&self, index: usize) -> &str {
        self.files.get(index).map_or("?", |(name, _)| name)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.files.iter().map(|(n, t)| (n.as_str(), t.as_str()))
    }
}
