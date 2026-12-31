// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Passwords, sessions and the file, with a clock of its own.

#![expect(clippy::disallowed_methods, reason = "tests wait and measure")]

use stationowl_users::{Denied, FILE, IDLE, LONGEST, Role, Users, add, read, remove};
use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};

const GOOD: &str = "correct horse";

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Folder {
        let folder =
            std::env::temp_dir().join(format!("stationowl-u{}-{name}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        Folder(folder)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn sessions_end_by_time_by_word_and_with_the_user() {
    let folder = Folder::new("sessions");
    let users = Users::open(&folder.0).unwrap();
    assert!(!users.required());
    add(&folder.0, "ada", Role::Operate, GOOD).unwrap();
    // noticed without a new start
    assert!(users.required());
    let start = Instant::now();
    let sign_in = || users.sign_in("ada", GOOD, start).unwrap();
    let (idle, long, out, gone) = (sign_in(), sign_in(), sign_in(), sign_in());
    assert_eq!(idle.len(), 64);
    assert_ne!(idle, long);
    let user = users.who(&idle, start).unwrap();
    assert_eq!((user.name.as_str(), user.role), ("ada", Role::Operate));
    assert!(users.who("", start).is_none() && users.who(&idle[1..], start).is_none());
    assert!(users.who(&idle, start + IDLE).is_none());
    // it does not come back
    assert!(users.who(&idle, start).is_none());
    let mut now = start;
    while now + IDLE / 2 < start + LONGEST {
        assert!(users.who(&long, now).is_some());
        now += IDLE / 2;
    }
    assert!(users.who(&long, start + LONGEST).is_none());
    assert_eq!(users.sign_out(&out).as_deref(), Some("ada"));
    assert!(users.who(&out, start).is_none() && users.sign_out(&out).is_none());
    assert_eq!(remove(&folder.0, "ada").unwrap(), 0);
    add(&folder.0, "ada", Role::Admin, "another secret").unwrap();
    // the next one of that name does not inherit the session
    assert!(users.who(&gone, start).is_none());
    // a lost file does not open the doors
    fs::remove_file(folder.0.join(FILE)).unwrap();
    assert!(users.required() && users.sign_in("ada", GOOD, start).is_err());
}

#[test]
fn wrong_passwords_cost_time() {
    let folder = Folder::new("wrong");
    add(&folder.0, "ada", Role::View, GOOD).unwrap();
    let users = Users::open(&folder.0).unwrap();
    let start = Instant::now();
    for _ in 0..3 {
        let denied = users.sign_in("ada", "wrong", start);
        assert_eq!(denied, Err(Denied::Wrong { known: true }));
        let denied = users.sign_in("bob", GOOD, start);
        assert_eq!(denied, Err(Denied::Wrong { known: false }));
    }
    let second = Duration::from_secs(1);
    // now even the right one waits
    assert_eq!(users.sign_in("ada", GOOD, start), Err(Denied::Wait(second)));
    let later = start + second;
    assert!(matches!(
        users.sign_in("ada", "wrong", later),
        Err(Denied::Wrong { .. })
    ));
    assert_eq!(
        users.sign_in("ada", GOOD, later),
        Err(Denied::Wait(second * 2))
    );
    assert!(users.sign_in("ada", GOOD, later + second * 2).is_ok());
    // forgotten after the right one
    assert!(matches!(
        users.sign_in("ada", "", later),
        Err(Denied::Wrong { .. })
    ));
    assert!(users.sign_in("ada", GOOD, later).is_ok());
}

#[test]
fn the_file_holds_no_password_and_no_nonsense() {
    let folder = Folder::new("file");
    add(&folder.0, "ada", Role::Admin, GOOD).unwrap();
    add(&folder.0, "bob", Role::View, GOOD).unwrap();
    let path = folder.0.join(FILE);
    let text = fs::read_to_string(&path).unwrap();
    assert!(text.contains("ada admin $argon2id$") && !text.contains(GOOD));
    let hashes: Vec<_> = text.lines().skip(1).map(|l| l.split(' ').nth(2)).collect();
    // salted
    assert_ne!(hashes[0], hashes[1]);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
    }
    for (name, password) in [
        ("ada", GOOD),
        ("a b", GOOD),
        ("", GOOD),
        ("=x", GOOD),
        ("eve", "short"),
    ] {
        assert!(
            add(&folder.0, name, Role::View, password).is_err(),
            "{name}"
        );
    }
    assert!(remove(&folder.0, "eve").is_err());
    let users = Users::open(&folder.0).unwrap();
    let token = users.sign_in("ada", GOOD, Instant::now()).unwrap();
    for wrong in [
        "ada king x\n".to_string(),
        text.replace("bob", "ada"),
        "ada\n".into(),
    ] {
        fs::write(&path, wrong).unwrap();
        assert!(
            read(&folder.0)
                .unwrap_err()
                .to_string()
                .contains("not a user line")
        );
        assert!(Users::open(&folder.0).is_err());
        assert!(users.required() && users.who(&token, Instant::now()).is_none());
    }
}
