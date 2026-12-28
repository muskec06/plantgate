// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Every kind of change between two models, and what it means.

use std::fs;
use std::path::Path;
use std::process::Command;

const CHANGES: &[(&str, &str)] = &[
    // renamed: the same place in the device
    ("HPU/PT1, HPU/PT2, HPU/LT1", "HPU/PT1, HPU/PT8, HPU/LT1"),
    ("measure pressure PT2", "measure pressure PT8"),
    ("allow R1004 on PT2", "allow R1004 on PT8"),
    ("range 0..90 C", "range 0..120 C"),
    ("PT1 < 100 bar", "PT1 < 90 bar"),
    (
        "  alarm RUN1..RUN3 == fault priority high \"Pump fault\" tr \"Pompa arızası\"\n",
        "",
    ),
    (
        "TUR/N1 input 4 i16 scale 0.1",
        "TUR/N1 input 5 i16 scale 0.1",
    ),
    ("tr \"Yağ tankı\"", "tr \"Yağ deposu\""),
    ("volume 800 l", "volume 900 l"),
    ("cooler C1 \"Oil cooler\"", "cooler C1 \"Cooler\""),
];

#[test]
fn a_plan_tells_the_consequences_first() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let example = root.join("examples/hydraulic-unit");
    let folder = std::env::temp_dir().join(format!("plantgate-p{}", std::process::id()));
    fs::create_dir_all(&folder).unwrap();
    let text = fs::read_to_string(example.join("plant.plant")).unwrap();
    let plan = |new: &str, requirements: &str| {
        fs::write(folder.join("new.plant"), new).unwrap();
        fs::write(folder.join("new.req"), requirements).unwrap();
        let mut command = Command::new(env!("CARGO_BIN_EXE_plantgate"));
        let out = command
            .args(["plan", "--all"])
            .arg(&example)
            .arg(&folder)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).unwrap()
    };
    assert_eq!(plan(&text, ""), "plan: no difference\n");
    let mut new = text.clone();
    for (old, changed) in CHANGES {
        assert!(new.contains(old), "{old}");
        new = new.replacen(old, changed, 1);
    }
    let required =
        "requirement X_1 \"Urgent below 100 bar\"\n  alarm HPU/PT1 < 100 bar priority urgent\n";
    let actual = plan(&new, required);
    fs::remove_dir_all(&folder).unwrap();
    let expected = root.join("tests/golden/plan.txt");
    if std::env::var_os("UPDATE_GOLDEN").is_some() {
        fs::write(&expected, &actual).unwrap();
    }
    assert_eq!(fs::read_to_string(expected).unwrap(), actual);
}
