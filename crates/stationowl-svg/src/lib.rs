// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! A scene as SVG (D-031). Colours are CSS variables with a light and a dark set; grey is
//! normal and colour is left to alarms. Every element carries `data-id` with its model id, so
//! that a page can put live values in without another file.

mod flow;
mod live;
mod peers;
mod symbols;
mod volts;

pub use flow::Flow;
pub use live::{Live, Shown, Status};
pub use symbols::{blade, shapes};
pub use volts::{Voltage, Voltages};

use peers::{Peer, peers};
use stationowl_core::model::{Kind, Medium, Priority};
use stationowl_layout::text::UNIT;
use stationowl_layout::{Pipe, Point, Rect, Role, Scene, Symbol, Value};
use std::collections::BTreeSet;
use std::fmt::Write;

const STYLE: &str = include_str!("style.css");
const MOTION: &str = include_str!("motion.css");
const LIGHT: &str = include_str!("light.css");
const DARK: &str = include_str!("dark.css");
/// Height of the baseline in a line of text.
const BASE: i32 = 12;

/// Text for an element or an attribute.
pub fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            // not allowed in XML at all
            c if c.is_control() => out.push(' '),
            c => out.push(c),
        }
    }
    out
}

fn px(rect: Rect) -> (i32, i32, i32, i32) {
    (rect.x * UNIT, rect.y * UNIT, rect.w * UNIT, rect.h * UNIT)
}

fn rect(class: &str, id: &str, place: Rect) -> String {
    let (x, y, w, h) = px(place);
    let id = escape(id);
    format!(r#"<rect class="{class}" data-id="{id}" x="{x}" y="{y}" width="{w}" height="{h}"/>"#)
}

fn path(points: &[Point]) -> String {
    let mut out = String::new();
    for (i, (x, y)) in points.iter().enumerate() {
        // writing to a string cannot fail
        let _ = match i {
            0 => write!(out, "M{} {}", x * UNIT, y * UNIT),
            _ if points[i - 1].1 == *y => write!(out, "H{}", x * UNIT),
            _ => write!(out, "V{}", y * UNIT),
        };
    }
    out
}

fn medium(pipe: &Pipe) -> &'static str {
    pipe.medium.map_or("", |m| m.word())
}

/// A style file without the note about its owner, which does not belong into every drawing.
fn bare(css: &str) -> &str {
    css.split_once("*/\n").map_or(css, |(_, rest)| rest)
}

/// The styles of a drawing that stands alone: light or dark as the reader's system wants it.
fn style() -> String {
    let (light, dark, rest) = (bare(LIGHT), bare(DARK), bare(STYLE));
    format!(
        "svg{{{light}}}\n@media(prefers-color-scheme:dark){{svg{{{dark}}}}}\n{rest}\n@media(prefers-reduced-motion:no-preference){{\n{}}}\n",
        bare(MOTION)
    )
}

/// The styles for drawings in a shadow tree of a page. Its host says what is
/// wanted: `data-theme="dark"`, `data-motion="on"`.
pub fn page_style() -> String {
    let (light, dark, rest) = (bare(LIGHT), bare(DARK), bare(STYLE));
    let mut motion = String::new();
    for rule in bare(MOTION).lines() {
        if !rule.starts_with('@') {
            motion += ":host([data-motion=on]) ";
        }
        motion += rule;
        motion.push('\n');
    }
    format!("svg{{{light}}}\n:host([data-theme=dark]) svg{{{dark}}}\n{rest}{motion}")
}

/// Draws a scene. Without values, `Live::default()`, the fields are empty and the equipment is
/// neutral.
pub fn svg(scene: &Scene, live: &Live) -> String {
    draw(scene, live, &format!("<style>\n{}</style>", style()))
}

/// The same without styles, for [`page_style`].
pub fn plain_svg(scene: &Scene, live: &Live) -> String {
    draw(scene, live, "")
}

fn draw(scene: &Scene, live: &Live, style: &str) -> String {
    let (w, h) = (scene.width * UNIT, scene.height * UNIT);
    let mut lines = vec![
        format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" width="{w}" height="{h}" role="img" data-screen="{}">"#,
            escape(&scene.id)
        ),
        format!("<title>{}</title>", escape(&scene.title)),
        style.to_string(),
        format!(r#"<rect class="bg" width="{w}" height="{h}"/>"#),
    ];
    lines.extend(scene.frames.iter().map(|f| rect("frame", &f.id, f.rect)));
    lines.extend(scene.tiles.iter().map(|t| rect("tile", &t.id, t.rect)));
    pipes(scene, live, &mut lines);
    lines.extend(scene.bars.iter().map(|b| rect("bar", &b.id, b.rect)));
    lines.extend(busbars(scene).map(|b| busbar(b, live)));
    ends(scene, &mut lines);
    lines.extend(scene.symbols.iter().map(|s| symbol(s, live)));
    for text in &scene.texts {
        let (x, y, w, _) = px(text.rect);
        let (class, x) = match text.role {
            Role::Title if text.of == scene.id => ("page", x),
            Role::Title => ("title", x),
            Role::Name => ("name mid", x + w / 2),
            Role::Label => ("label mid", x + w / 2),
        };
        let (y, shown) = (y + BASE, escape(&text.text));
        lines.push(format!(
            r#"<text class="{class}" x="{x}" y="{y}">{shown}</text>"#
        ));
    }
    let peers = peers(scene, live);
    let peer = |v: &Value| peers.get(v.tag.as_str()).copied();
    lines.extend(scene.values.iter().map(|v| value(v, live, peer(v))));
    lines.push("</svg>\n".to_string());
    lines.join("\n")
}

/// What a pipe is called in the stream: `HPU/P1 HPU/F1 oil`.
fn pipe_id(pipe: &Pipe) -> String {
    format!("{} {} {}", pipe.from, pipe.to, medium(pipe))
        .trim_end()
        .to_string()
}

/// The flow in a pipe, drawn over it: wider and dotted, so that it is seen without motion too.
fn flow(pipe: &Pipe, live: &Live) -> String {
    let id = escape(&pipe_id(pipe));
    let on = |f: &Flow| f.is_in(&pipe.from, &pipe.to, pipe.medium);
    if !live.flows.iter().any(on) {
        let seen = line_voltage(pipe, live).map_or(String::new(), |v| without(v, &pipe.points));
        return format!(r#"<g class="flow" data-id="{id}">{seen}</g>"#);
    }
    let (d, medium) = (path(&pipe.points), medium(pipe));
    format!(
        r#"<g class="flow" data-id="{id}"><path class="pipe {medium}" d="{d}"/><path class="run" d="{d}"/></g>"#
    )
}

/// Every pipe that can have a flow or a voltage, once.
fn flowing(scene: &Scene) -> impl Iterator<Item = &Pipe> {
    let mut seen = BTreeSet::new();
    (scene.pipes.iter())
        .filter(|p| {
            p.medium == Some(Medium::Power) || p.directed && p.medium != Some(Medium::Signal)
        })
        .filter(move |p| seen.insert(pipe_id(p)))
}

/// What a line has, where that is not a voltage: then it is drawn as every line is.
fn line_voltage(pipe: &Pipe, live: &Live) -> Option<Voltage> {
    let voltage = live.voltages.line(&pipe.from, &pipe.to, pipe.medium);
    voltage.filter(|v| *v != Voltage::Live)
}

/// A line that is not live, over the plain one: thin and dashed, and marked where it is longest.
fn without(voltage: Voltage, points: &[Point]) -> String {
    let (d, word) = (path(points), voltage.word());
    let mut out = format!(r#"<path class="none" d="{d}"/><path class="volt {word}" d="{d}"/>"#);
    let long = |s: &&[Point]| (s[0].0 - s[1].0).abs() + (s[0].1 - s[1].1).abs();
    // the first of equal ones
    if let Some(s) = points.windows(2).rev().max_by_key(long)
        && long(&s) >= 4
    {
        let (x, y) = ((s[0].0 + s[1].0) * UNIT / 2, (s[0].1 + s[1].1) * UNIT / 2);
        out += &mark(voltage, x, y, s[0].1 == s[1].1);
    }
    out
}

/// The sign of earth, away from a line, or a question mark on it.
fn mark(voltage: Voltage, x: i32, y: i32, level: bool) -> String {
    match voltage {
        Voltage::Earthed => {
            let d = match level {
                true => format!(
                    "M{x} {y}v8M{} {}h14M{} {}h8M{} {}h2",
                    x - 7,
                    y + 8,
                    x - 4,
                    y + 12,
                    x - 1,
                    y + 16
                ),
                false => format!(
                    "M{x} {y}h8M{} {}v14M{} {}v8M{} {}v2",
                    x + 8,
                    y - 7,
                    x + 12,
                    y - 4,
                    x + 16,
                    y - 1
                ),
            };
            format!(r#"<path class="earth" d="{d}"/>"#)
        }
        Voltage::Unknown => format!(
            r#"<circle class="ask" cx="{x}" cy="{y}" r="8"/><text class="mid" x="{x}" y="{}">?</text>"#,
            y + 4
        ),
        Voltage::Dead | Voltage::Live => String::new(),
    }
}

/// Where two lines cross, with the level one of them, in pixels.
fn crossings(scene: &Scene) -> impl Iterator<Item = (&Pipe, i32, i32)> {
    scene.crossings.iter().filter_map(|&(x, y)| {
        let level = |p: &&Pipe| {
            let mut pairs = p.points.windows(2);
            pairs.any(|s| {
                s[0].1 == y && s[1].1 == y && s[0].0.min(s[1].0) < x && x < s[0].0.max(s[1].0)
            })
        };
        let pipe = scene.pipes.iter().find(level)?;
        Some((pipe, x * UNIT, y * UNIT))
    })
}

/// Where two lines cross, the level one is whole.
fn crossing(pipe: &Pipe, x: i32, y: i32, live: &Live) -> String {
    let (d, medium) = (format!("M{} {y}H{}", x - 6, x + 6), medium(pipe));
    let over = format!(r#"<path class="over" d="{d}"/>"#);
    if pipe.medium != Some(Medium::Power) {
        return format!("{over}\n<path class=\"pipe {medium}\" d=\"{d}\"/>");
    }
    let class = line_voltage(pipe, live).map_or_else(
        || format!("pipe {medium}"),
        |v| format!("volt {}", v.word()),
    );
    let id = escape(&crossing_id(pipe, x, y));
    format!(r#"<g class="flow" data-id="{id}">{over}<path class="{class}" d="{d}"/></g>"#)
}

fn crossing_id(pipe: &Pipe, x: i32, y: i32) -> String {
    format!("{} {x},{y}", pipe_id(pipe))
}

/// The busbars that carry power, as the lines at them say.
fn busbars(scene: &Scene) -> impl Iterator<Item = &stationowl_layout::Box> {
    scene.bars.iter().filter(|bar| {
        let mut lines = (scene.pipes.iter()).filter(|p| p.from == bar.id || p.to == bar.id);
        lines.any(|p| p.medium == Some(Medium::Power))
    })
}

fn busbar(bar: &stationowl_layout::Box, live: &Live) -> String {
    let (x, y, w, h) = px(bar.rect);
    let voltage = live.voltages.place(&bar.id);
    let shown = voltage.filter(|v| *v != Voltage::Live).map(|v| {
        let (word, mark) = (v.word(), mark(v, x + w / 2, y + h, true));
        format!(r#"<rect class="hollow {word}" x="{x}" y="{y}" width="{w}" height="{h}"/>{mark}"#)
    });
    let id = escape(&busbar_id(bar));
    format!(
        r#"<g class="flow" data-id="{id}">{}</g>"#,
        shown.unwrap_or_default()
    )
}

/// The bar itself has the id of the node.
fn busbar_id(bar: &stationowl_layout::Box) -> String {
    format!("{} busbar", bar.id)
}

/// What the lines and busbars of a screen have, for whoever reads and sees nothing.
pub fn voltage_text(scene: &Scene, live: &Live) -> String {
    let lines = flowing(scene).filter_map(|p| {
        let voltage = live.voltages.line(&p.from, &p.to, p.medium)?;
        let arrow = if p.directed { "->" } else { "--" };
        Some((voltage, format!("{} {arrow} {}", p.from, p.to)))
    });
    let bars = busbars(scene).filter_map(|b| Some((live.voltages.place(&b.id)?, b.id.clone())));
    let all: Vec<_> = bars.chain(lines).collect();
    let mut out = String::new();
    for (voltage, name) in &all {
        out += &format!("{} {name}\n", voltage.word());
    }
    if !all.is_empty() {
        out += "# from positions and measures: no proof that something is dead\n";
    }
    out
}

fn pipes(scene: &Scene, live: &Live, lines: &mut Vec<String>) {
    for pipe in &scene.pipes {
        lines.push(format!(
            r#"<path class="pipe {}" data-from="{}" data-to="{}" d="{}"/>"#,
            medium(pipe),
            escape(&pipe.from),
            escape(&pipe.to),
            path(&pipe.points)
        ));
    }
    lines.extend(flowing(scene).map(|p| flow(p, live)));
    // where two pipes only cross, the level one runs over the upright one
    lines.extend(crossings(scene).map(|(pipe, x, y)| crossing(pipe, x, y, live)));
    let arrows: BTreeSet<Point> = (scene.pipes.iter().filter(|p| p.directed))
        .filter_map(|p| p.points.last().copied())
        .collect();
    for (x, y) in arrows {
        // all pipes arrive from the left
        let (x, y) = (x * UNIT, y * UNIT);
        let d = format!("M{x} {y}L{} {}V{}Z", x - 10, y - 5, y + 5);
        lines.push(format!(r#"<path class="arrow" d="{d}"/>"#));
    }
    for (x, y) in &scene.dots {
        lines.push(format!(
            r#"<circle class="dot" cx="{}" cy="{}" r="4"/>"#,
            x * UNIT,
            y * UNIT
        ));
    }
}

fn ends(scene: &Scene, lines: &mut Vec<String>) {
    for end in &scene.ends {
        let (x, y, w, h) = px(end.rect);
        // an arrow in the direction of the flow
        let d = format!(
            "M{x} {y}H{}L{} {}L{} {}H{x}Z",
            x + w - 6,
            x + w,
            y + h / 2,
            x + w - 6,
            y + h
        );
        let id = escape(&end.id);
        lines.push(format!(r#"<path class="end" data-id="{id}" d="{d}"/>"#));
        let (x, y) = (x + (w - 6) / 2, y + BASE);
        lines.push(format!(
            r#"<text class="label mid" x="{x}" y="{y}">{id}</text>"#
        ));
    }
}

/// The shape of a priority around a point, so that nobody needs to tell colours apart.
fn sign(priority: Priority, x: i32, y: i32) -> String {
    let d = match priority {
        Priority::Urgent => format!("M{x} {}l7 7l-7 7l-7 -7Z", y - 7),
        Priority::High => format!("M{x} {}l7 12h-14Z", y - 7),
        Priority::Medium => format!("M{} {}h11v11h-11Z", x - 5, y - 5),
        Priority::Low => format!("M{} {y}a6 6 0 1 0 12 0a6 6 0 1 0 -12 0Z", x - 6),
    };
    format!(r#"<path class="sign {priority}" d="{d}"/>"#)
}

fn symbol(symbol: &Symbol, live: &Live) -> String {
    let (x, y, w, _) = px(symbol.rect);
    let status = live.status.get(&symbol.id).copied();
    let class = match status {
        Some(Status::On) => " on",
        Some(Status::Off) => " off",
        None => "",
    };
    let mut shapes = shapes(symbol.kind).to_string();
    shapes += blade(symbol.kind, status);
    if let (Kind::Tank, Some(level)) = (symbol.kind, live.levels.get(&symbol.id)) {
        // the straight part of the wall
        let high = (68.0 * level.clamp(0.0, 1.0)).round() as i32;
        let top = 74 - high;
        shapes += &format!(r#"<path class="level" d="M0 {top}H80V74Q40 86 0 74Z"/>"#);
    }
    let turns = matches!(symbol.kind, Kind::Pump | Kind::Motor | Kind::Generator);
    if turns && status == Some(Status::On) {
        shapes += r#"<path class="rot" d="M24 4A20 20 0 0 1 44 24M24 44A20 20 0 0 1 4 24"/>"#;
    }
    let mut alarm = String::new();
    if let Some(&(priority, new)) = live.alarms.get(&symbol.id) {
        alarm = format!(" in-{priority}{}", if new { " new" } else { "" });
        // the corner that no pipe and no name needs
        shapes += &sign(priority, w - 4, 4);
    }
    format!(
        r#"<g class="symbol {}{class}{alarm}" data-id="{}" transform="translate({x} {y})">{shapes}</g>"#,
        symbol.kind,
        escape(&symbol.id)
    )
}

fn value(value: &Value, live: &Live, peer: Option<Peer>) -> String {
    let mut lines = Vec::new();
    let (x, y, w, h) = px(value.rect);
    let id = escape(&value.tag);
    let name = id.rsplit('/').next().unwrap_or(&id);
    let shown = live.values.get(&value.tag);
    let class = match (shown.is_some_and(|s| s.new), peer.is_some_and(|p| p.odd)) {
        (true, true) => r#" class="new odd""#,
        (true, false) => r#" class="new""#,
        (false, true) => r#" class="odd""#,
        (false, false) => "",
    };
    lines.push(format!(r#"<g{class} data-id="{id}">"#));
    lines.push(format!(
        r#"<rect class="field" x="{x}" y="{y}" width="{w}" height="{h}"/>"#
    ));
    if let Some(part) = peer.and_then(|p| p.filled) {
        // the short one among many is seen without reading a number
        let long = (f64::from(w) * part).round() as i32;
        lines.push(format!(
            r#"<rect class="fill" x="{x}" y="{y}" width="{long}" height="{h}"/>"#
        ));
    }
    if let Some(priority) = shown.and_then(|s| s.alarm) {
        let (x, y, w, h) = (x + 1, y + 1, w - 2, h - 2);
        lines.push(format!(
            r#"<rect class="alarm {priority}" x="{x}" y="{y}" width="{w}" height="{h}"/>"#
        ));
    }
    if let Some(priority) = shown.and_then(|s| s.alarm) {
        lines.push(sign(priority, x - 4, y + h / 2));
    }
    let (left, right, base) = (x + 4, x + w - 4, y + BASE);
    lines.push(format!(
        r#"<text class="tag" x="{left}" y="{base}">{name}</text>"#
    ));
    let text = shown.map_or("—".to_string(), |s| escape(&s.text));
    lines.push(format!(
        r#"<text class="value" x="{right}" y="{base}">{text}</text></g>"#
    ));
    lines.join("\n")
}

/// The groups of a drawing that change with the values, by the `data-id` they carry: equipment
/// first, then values, then the flow or the voltage in the pipes and busbars. A page replaces a group by its new text and needs to know no rules.
pub fn parts(scene: &Scene, live: &Live) -> Vec<(String, String)> {
    let peers = peers(scene, live);
    let symbols = scene
        .symbols
        .iter()
        .map(|s| (s.id.clone(), symbol(s, live)));
    let values = scene.values.iter().map(|v| {
        (
            v.tag.clone(),
            value(v, live, peers.get(v.tag.as_str()).copied()),
        )
    });
    let flows = flowing(scene).map(|p| (pipe_id(p), flow(p, live)));
    let bars = busbars(scene).map(|b| (busbar_id(b), busbar(b, live)));
    let crossings = crossings(scene)
        .filter(|(pipe, ..)| pipe.medium == Some(Medium::Power))
        .map(|(pipe, x, y)| (crossing_id(pipe, x, y), crossing(pipe, x, y, live)));
    let lines = flows.chain(bars).chain(crossings);
    symbols.chain(values).chain(lines).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_priority_has_a_shape_of_its_own() {
        let all = [
            Priority::Urgent,
            Priority::High,
            Priority::Medium,
            Priority::Low,
        ];
        let shapes: BTreeSet<String> = (all.iter())
            .map(|p| sign(*p, 8, 8).replace(&p.to_string(), ""))
            .collect();
        assert_eq!(shapes.len(), all.len());
    }
}
