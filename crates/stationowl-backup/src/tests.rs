// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.

use super::*;

/// A folder that is gone after the test.
struct Place(PathBuf);

impl Place {
    fn new(name: &str) -> Place {
        let path =
            std::env::temp_dir().join(format!("stationowl-backup-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(path.join("data/revisions")).unwrap();
        for (file, text) in FILES {
            fs::write(path.join(file), text).unwrap();
        }
        Place(path)
    }

    fn at(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

const FILES: [(&str, &str); 8] = [
    ("data/2026-12-27.log", "one day"),
    ("data/2026-12-28.2.log", ""),
    ("data/lock", ""),
    ("data/notes.txt", "mine"),
    ("data/users.txt", "ada admin x\n"),
    ("data/revisions/0001.plant", "plant \"x\"\n"),
    ("data/revisions/draft", "half"),
    ("plant.plant", "plant \"y\"\n"),
];

#[test]
fn everything_comes_back() {
    let place = Place::new("back");
    let file = place.at("b.tar");
    let packed = pack(
        &place.at("data"),
        Some(&place.at("plant.plant")),
        &BTreeSet::new(),
        &file,
    )
    .unwrap();
    assert_eq!(packed.left_out, ["notes.txt"]);
    let names = [
        "data/2026-12-27.log",
        "data/2026-12-28.2.log",
        "data/users.txt",
        "data/revisions/0001.plant",
        "plant/plant.plant",
    ];
    assert!(packed.files.iter().map(|(name, _)| name).eq(names));
    assert_eq!(packed.bytes(), 39);
    assert_eq!(look(&file).unwrap(), packed.files);
    assert!(
        pack(&place.at("data"), None, &BTreeSet::new(), &file).is_err(),
        "written over"
    );

    // an empty folder is as good as none; one with something in it is left alone
    fs::create_dir(place.at("new")).unwrap();
    assert_eq!(unpack(&file, &place.at("new")).unwrap(), packed.files);
    for name in &names[..4] {
        assert_eq!(
            fs::read(place.at(name)).unwrap(),
            fs::read(place.at("new").join(name)).unwrap()
        );
    }
    assert!(place.at("new/plant/plant.plant").exists());
    assert!(!place.at("new.part").exists());
    assert!(unpack(&file, &place.at("new")).is_err());
    assert!(
        pack(&place.at("new"), None, &BTreeSet::new(), &place.at("c.tar")).is_err(),
        "not a data folder"
    );
    assert!(!place.at("c.tar").exists() && !place.at("c.tar.part").exists());
    #[cfg(unix)]
    for name in ["b.tar", "new/data/users.txt"] {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(place.at(name)).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600, "{name}");
    }
}

#[test]
fn a_damaged_backup_is_refused_wherever_it_is_damaged() {
    let place = Place::new("damaged");
    let file = place.at("b.tar");
    pack(&place.at("data"), None, &BTreeSet::new(), &file).unwrap();
    let good = fs::read(&file).unwrap();
    // the last block is empty and only tells a second time that this is the end
    for at in (0..good.len() - 512).step_by(7) {
        fs::write(&file, &good[..at]).unwrap();
        assert!(look(&file).is_err(), "cut at {at}");
    }
    let mut unnoticed = Vec::new();
    for at in 0..good.len() - 512 {
        let mut bad = good.clone();
        bad[at] ^= 1;
        fs::write(&file, &bad).unwrap();
        if look(&file).is_ok() {
            unnoticed.push(at);
        }
    }
    // but for the space behind the sum of a head, which no reader looks at
    unnoticed.retain(|at| at % 512 != 155);
    unnoticed.truncate(9);
    assert_eq!(unnoticed, []);
    let mut bad = good;
    bad[512] ^= 1;
    fs::write(&file, &bad).unwrap();
    let error = unpack(&file, &place.at("new")).unwrap_err().to_string();
    assert!(
        error.ends_with("data/2026-12-27.log is not what was saved"),
        "{error}"
    );
    assert!(!place.at("new").exists() && !place.at("new.part").exists());
}

#[test]
fn nothing_is_written_outside_of_the_folder() {
    let place = Place::new("outside");
    let file = place.at("b.tar");
    let strange = [
        "../x.plant",
        "/etc/x",
        "data/../../x.log",
        "plant/.x.plant",
        "data/x.sh",
        "plant/a/b.plant",
    ];
    for name in strange {
        let mut all = tar::head(name, 0, 0).unwrap().to_vec();
        let contents = format!("{}  {name}\n", Hasher::default().finish());
        all.extend(tar::head(CONTENTS, contents.len() as u64, 0).unwrap());
        all.extend(contents.as_bytes());
        all.extend(tar::filling(contents.len() as u64));
        all.extend(tar::END);
        fs::write(&file, all).unwrap();
        let error = unpack(&file, &place.at("new")).unwrap_err().to_string();
        assert!(error.contains("does not belong"), "{error}");
    }
}
