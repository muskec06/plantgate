// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! The photos of a plant: files in the folder `photos` beside its text (D-106). Their names come
//! from the plant, never from a request.

use stationowl_core::model::is_photo;
use std::fs::File;
use std::io::{ErrorKind, Read};
use std::path::Path;

/// The folder beside the files of a plant.
pub const FOLDER: &str = "photos";
/// Largest file, in bytes.
pub const LARGEST: u64 = 2_000_000;

/// PNG, JPEG or WebP by the first bytes, whatever the name says.
fn kind(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
        Some("image/jpeg")
    } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        Some("image/webp")
    } else {
        None
    }
}

/// The type and the bytes of a photo of the plant whose texts are in this folder, or in a few
/// words why it cannot be shown.
pub fn read(plant: &Path, name: &str) -> Result<(&'static str, Vec<u8>), String> {
    if !is_photo(name) {
        return Err("is not the name of a photo".to_string());
    }
    let fault = |e: std::io::Error| match e.kind() {
        ErrorKind::NotFound => format!("is not in the folder '{FOLDER}' beside the plant"),
        kind => format!("cannot be read: {kind}"),
    };
    let base = if plant.as_os_str().is_empty() {
        Path::new(".")
    } else {
        plant
    };
    let base = base.canonicalize().map_err(fault)?.join(FOLDER);
    let path = base.join(name).canonicalize().map_err(fault)?;
    if !path.starts_with(&base) {
        return Err("is a link to another folder".to_string());
    }
    // before it is opened: a pipe would keep us waiting
    if !path.metadata().map_err(fault)?.is_file() {
        return Err("is not a file".to_string());
    }
    let mut bytes = Vec::new();
    let file = File::open(&path).map_err(fault)?;
    file.take(LARGEST + 1)
        .read_to_end(&mut bytes)
        .map_err(fault)?;
    if bytes.len() as u64 > LARGEST {
        return Err(format!("is larger than {} MB", LARGEST / 1_000_000));
    }
    match kind(&bytes) {
        Some(kind) => Ok((kind, bytes)),
        None => Err("is no PNG, JPEG or WebP".to_string()),
    }
}
