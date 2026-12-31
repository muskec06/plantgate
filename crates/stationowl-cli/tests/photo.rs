// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! A photo is looked at by `review` and goes along with a backup.

use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::process::{Command, Stdio};

fn told(args: &[&str]) -> (bool, String) {
    let mut program = Command::new(env!("CARGO_BIN_EXE_stationowl"));
    let done = program.args(args).output().unwrap();
    let text = [done.stdout, done.stderr].concat();
    (done.status.success(), String::from_utf8(text).unwrap())
}

#[test]
fn review_looks_at_photos_and_a_backup_takes_them_along() {
    let folder = std::env::temp_dir().join(format!("stationowl-ph{}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    let at = |name: &str| folder.join(name).to_str().unwrap().to_string();
    fs::create_dir_all(at("plant/photos")).unwrap();
    fs::create_dir_all(at("data")).unwrap();
    fs::write(at("data/users.txt"), "").unwrap();
    let text = "plant \"P\"\nunit A\n  tank T photo \"t.png\"\n  tank U photo \"u.png\"\n";
    fs::write(at("plant/a.plant"), text).unwrap();
    fs::write(at("plant/photos/t.png"), b"\x89PNG\r\n\x1a\n").unwrap();
    // of nobody: a folder may hold more than what belongs to the plant
    fs::write(at("plant/photos/mine.png"), b"\x89PNG\r\n\x1a\n").unwrap();
    // the same by the folder and by the file
    for path in [at("plant"), at("plant/a.plant")] {
        let (_, text) = told(&["review", &path]);
        assert!(
            text.contains("R1014 the photo 'u.png' of A/U is not"),
            "{text}"
        );
        assert_eq!(text.matches("R1014").count(), 1, "{text}");
        assert!(told(&["check", &path]).0, "a missing photo is no error");
    }
    for (n, path) in [at("plant"), at("plant/a.plant")].iter().enumerate() {
        let (file, new) = (at(&format!("{n}.tar")), at(&format!("new{n}")));
        let (good, text) = told(&["backup", &at("data"), &file, "--plant", path]);
        assert!(
            good && text.contains("not in it: the photos u.png\n"),
            "{text}"
        );
        assert!(told(&["restore", &file, &new]).0);
        assert!(folder.join(&new).join("plant/photos/t.png").is_file());
        assert!(!folder.join(&new).join("plant/photos/mine.png").exists());
    }
    // the plant that runs names one that the text beside it does not name any more
    fs::create_dir(at("data/revisions")).unwrap();
    let head = "# stationowl revision 1\n# time t\n# by \n# reason r\n# before \n# model\n";
    fs::write(at("data/revisions/0001.plant"), format!("{head}{text}")).unwrap();
    fs::write(at("plant/a.plant"), "plant \"P\"\nunit A\n  tank T\n").unwrap();
    let (_, text) = told(&["backup", &at("data"), &at("c.tar"), "--plant", &at("plant")]);
    assert!(text.contains("not in it: the photos u.png\n"), "{text}");
    let (_, text) = told(&["backup", &at("data"), &at("d.tar")]);
    let hint = "the photos t.png, u.png (--plant <path> takes them along)";
    assert!(text.contains(hint), "{text}");
    // pictures from elsewhere are not taken along through a link
    #[cfg(unix)]
    {
        fs::create_dir(at("other")).unwrap();
        fs::copy(at("plant/a.plant"), at("other/a.plant")).unwrap();
        std::os::unix::fs::symlink(at("plant/photos"), at("other/photos")).unwrap();
        let (_, text) = told(&["backup", &at("data"), &at("e.tar"), "--plant", &at("other")]);
        assert!(
            text.contains("not in it: the photos t.png, u.png\n"),
            "{text}"
        );
    }
    fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_server_finds_the_photos_beside_a_folder_and_beside_a_file() {
    let folder = std::env::temp_dir().join(format!("stationowl-ps{}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(folder.join("photos")).unwrap();
    let text = "unit A\n  tank T photo \"t.webp\"\n  measure level LT on T range 0..100 %\n  \
                source modbus tcp \"10.0.0.5:502\"\n    LT input 0 u16\n";
    fs::write(folder.join("a.plant"), text).unwrap();
    fs::write(folder.join("photos/t.webp"), "RIFF0000WEBP").unwrap();
    for path in [folder.clone(), folder.join("a.plant")] {
        let mut server = Command::new(env!("CARGO_BIN_EXE_stationowl"))
            .args(["serve", "--simulate", "--port", "0"])
            .arg(&path)
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut line = String::new();
        let mut out = BufReader::new(server.stdout.take().unwrap());
        out.read_line(&mut line).unwrap();
        let address = line.trim_start_matches("http://").split(' ').next();
        let answer = TcpStream::connect(address.unwrap()).and_then(|mut stream| {
            write!(
                stream,
                "GET /api/photo?of=A/T HTTP/1.1\r\nHost: localhost\r\n\r\n"
            )?;
            let mut answer = String::new();
            stream.read_to_string(&mut answer).map(|_| answer)
        });
        let _ = server.kill();
        let _ = server.wait();
        let answer = answer.unwrap();
        assert!(
            answer.ends_with("\r\n\r\nRIFF0000WEBP"),
            "{path:?}: {answer}"
        );
    }
    fs::remove_dir_all(folder).unwrap();
}
