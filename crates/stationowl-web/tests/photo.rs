// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Which files are photos of a plant, and which are not.

use stationowl_web::photo::{LARGEST, read};
use std::fs;

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n";

#[test]
fn only_small_pictures_in_the_folder_of_the_plant() {
    let place = std::env::temp_dir().join(format!("stationowl-photo-{}", std::process::id()));
    let _ = fs::remove_dir_all(&place);
    let plant = place.join("plant");
    let photos = plant.join("photos");
    fs::create_dir_all(photos.join("folder.png")).unwrap();
    let put = |name: &str, bytes: &[u8]| fs::write(photos.join(name), bytes).unwrap();
    let largest = |more: u64| {
        let mut bytes = PNG.to_vec();
        bytes.resize((LARGEST + more) as usize, 0);
        bytes
    };
    put("a.png", PNG);
    put("b.jpg", &[0xff, 0xd8, 0xff, 0xe0]);
    put("c.webp", b"RIFF\x04\0\0\0WEBPVP8 ");
    // the content says what it is
    put("d.jpg", PNG);
    put("most.png", &largest(0));
    put("more.png", &largest(1));
    put("text.png", b"<svg onload='x()'/>");
    put("wave.webp", b"RIFF\x04\0\0\0WAVE");
    put("empty.png", b"");
    fs::write(place.join("secret.png"), PNG).unwrap();
    fs::write(plant.join("beside.png"), PNG).unwrap();

    for (name, kind) in [
        ("a.png", "image/png"),
        ("b.jpg", "image/jpeg"),
        ("c.webp", "image/webp"),
        ("d.jpg", "image/png"),
        ("most.png", "image/png"),
    ] {
        assert_eq!(read(&plant, name).unwrap().0, kind, "{name}");
    }
    for (name, why) in [
        ("more.png", "is larger than 2 MB"),
        ("text.png", "is no PNG, JPEG or WebP"),
        ("wave.webp", "is no PNG, JPEG or WebP"),
        ("empty.png", "is no PNG, JPEG or WebP"),
        ("folder.png", "is not a file"),
        ("none.png", "is not in the folder 'photos' beside the plant"),
        (
            "beside.png",
            "is not in the folder 'photos' beside the plant",
        ),
        ("../beside.png", "is not the name of a photo"),
        ("../../secret.png", "is not the name of a photo"),
    ] {
        assert_eq!(read(&plant, name).unwrap_err(), why, "{name}");
    }

    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;
        let elsewhere = "is a link to another folder";
        symlink(place.join("secret.png"), photos.join("out.png")).unwrap();
        symlink(plant.join("beside.png"), photos.join("up.png")).unwrap();
        symlink(photos.join("a.png"), photos.join("in.png")).unwrap();
        assert_eq!(read(&plant, "out.png").unwrap_err(), elsewhere);
        assert_eq!(read(&plant, "up.png").unwrap_err(), elsewhere);
        assert!(read(&plant, "in.png").is_ok());
        // the whole folder as a link, and the plant itself behind one, which is common
        let other = place.join("other");
        fs::create_dir(&other).unwrap();
        symlink(&photos, other.join("photos")).unwrap();
        assert_eq!(read(&other, "a.png").unwrap_err(), elsewhere);
        symlink(&plant, place.join("link")).unwrap();
        assert!(read(&place.join("link"), "a.png").is_ok());
        // nobody writes into it; reading would wait for ever
        let pipe = photos.join("pipe.png");
        let made = std::process::Command::new("mkfifo").arg(&pipe).status();
        assert!(made.unwrap().success());
        assert_eq!(read(&plant, "pipe.png").unwrap_err(), "is not a file");
    }
    fs::remove_dir_all(&place).unwrap();
}
