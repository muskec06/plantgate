// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! The files of the page, compiled into the binary (D-044). `web/dist` is made by `tsc` from
//! `web/src` and is committed, so that this builds without Node.

macro_rules! scripts {
    ($($name:literal),* $(,)?) => {
        [$(($name, include_str!(concat!("../../../web/dist/", $name)))),*]
    };
}

const SCRIPTS: [(&str, &str); 29] = scripts![
    "alarms.js",
    "api.js",
    "bars.js",
    "cards.js",
    "chart.js",
    "command.js",
    "commandlog.js",
    "dom.js",
    "energy.js",
    "faceplate.js",
    "journal.js",
    "legend.js",
    "link.js",
    "main.js",
    "maintenance.js",
    "mark.js",
    "past.js",
    "patch.js",
    "photo.js",
    "reports.js",
    "revisions.js",
    "route.js",
    "screen.js",
    "session.js",
    "settings.js",
    "text.js",
    "tree.js",
    "trend.js",
    "zoom.js",
];

/// The kind and the content of a file of the page.
pub fn file(path: &str) -> Option<(&'static str, String)> {
    let script = "text/javascript; charset=utf-8";
    let style = "text/css; charset=utf-8";
    match path {
        "/" => Some((
            "text/html; charset=utf-8",
            include_str!("../../../web/index.html").to_string(),
        )),
        "/app/style.css" => Some((style, include_str!("../../../web/style.css").to_string())),
        "/app/screen.css" => Some((style, stationowl_svg::page_style())),
        _ => {
            let name = path.strip_prefix("/app/")?;
            let (_, content) = SCRIPTS.iter().find(|(n, _)| *n == name)?;
            Some((script, content.to_string()))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_compiled_script_is_in_the_binary() {
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../web/dist");
        let all = std::fs::read_dir(folder).unwrap();
        let mut names: Vec<_> = all
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        assert_eq!(names, SCRIPTS.map(|s| s.0));
    }
}
