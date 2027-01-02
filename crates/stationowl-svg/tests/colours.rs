// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Texts and alarm frames can be told from what is behind them, in light and in dark.

use std::collections::HashMap;

/// Relative luminance of `#rrggbb` as WCAG defines it.
fn luminance(colour: &str) -> f64 {
    let part = |at: usize| {
        let value = u8::from_str_radix(&colour[at..at + 2], 16).unwrap();
        let value = f64::from(value) / 255.0;
        if value <= 0.04045 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * part(1) + 0.7152 * part(3) + 0.0722 * part(5)
}

fn contrast(a: &str, b: &str) -> f64 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

#[test]
fn colours_have_enough_contrast() {
    let (light, dark) = (
        include_str!("../src/light.css"),
        include_str!("../src/dark.css"),
    );
    let mut theme: HashMap<&str, &str> = HashMap::new();
    for part in [light, dark] {
        // the dark set changes some of the light one
        for piece in part.split("--").skip(1) {
            if let Some((name, value)) = piece.split_once(':')
                && value.starts_with('#')
            {
                theme.insert(name, &value[..7]);
            }
        }
        let enough = |front: &str, back: &str, least: f64| {
            let ratio = contrast(theme[front], theme[back]);
            assert!(ratio >= least, "{front} on {back}: {ratio:.2}");
        };
        for (front, back) in [
            ("ink", "bg"),
            ("ink", "panel"),
            ("soft", "bg"),
            ("soft", "panel"),
            ("soft", "field"),
            ("value", "field"),
        ] {
            enough(front, back, 4.5);
        }
        // shapes and lines
        for front in [
            "line", "ink", "oil", "water", "air", "power", "signal", "urgent", "high", "low",
        ] {
            enough(front, "bg", 2.5);
        }
        for (front, back) in [
            ("ink", "plain"),
            ("ink", "off"),
            ("mark", "on"),
            ("urgent", "field"),
            ("high", "field"),
            ("medium", "field"),
        ] {
            enough(front, back, 2.5);
        }
    }
}

#[test]
fn the_page_has_enough_contrast_too() {
    let css = include_str!("../../../web/style.css");
    let (light, dark) = css.split_once(":root[data-theme").unwrap();
    let (dark, paper) = dark.split_once("@media print").unwrap();
    let mut theme: HashMap<&str, &str> = HashMap::new();
    for part in [light, dark, paper] {
        for piece in part.split("--").skip(1) {
            if let Some((name, value)) = piece.split_once(": ")
                && value.starts_with('#')
            {
                theme.insert(name, &value[..7]);
            }
        }
        for front in [
            "ink", "soft", "link", "urgent", "high", "medium", "low", "good",
        ] {
            for back in ["panel", "bg"] {
                let ratio = contrast(theme[front], theme[back]);
                assert!(ratio >= 4.5, "{front} on {back}: {ratio:.2}");
            }
        }
        assert!(contrast(theme["ink"], theme["here"]) >= 4.5);
    }
}
