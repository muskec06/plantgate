// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! What is on which screen (D-030). There are no places here.

use stationowl_core::model::{Equipment, Id, Medium, Node, Plant, PlantUnit, ScreenHint, Tag};
use std::collections::HashMap;
use std::fmt::Write;

/// The id of the screen that shows the top-level units. No unit can have it: a name has no dash.
pub const OVERVIEW: &str = "plant-overview";
/// A unit with more symbols than this, those of nested units included, shows its nested units as
/// tiles instead of drawing what is inside them.
const WHOLE: usize = 25;
/// So many units of one template become one table.
const GROUP: usize = 4;
/// Values on a tile, alone and in a table.
const TILE_VALUES: usize = 5;
const CELL_VALUES: usize = 2;

#[derive(Clone, Debug)]
pub struct Screen<'a> {
    /// The unit's id, or [`OVERVIEW`].
    pub id: String,
    pub title: String,
    pub content: Content<'a>,
}

/// What is inside a screen or a frame.
#[derive(Clone, Debug, Default)]
pub struct Content<'a> {
    /// Values of the unit itself, such as an air temperature.
    pub values: Vec<&'a Tag>,
    pub parts: Vec<Part<'a>>,
    pub links: Vec<Link>,
}

#[derive(Clone, Debug)]
pub enum Part<'a> {
    Equipment(&'a Equipment, Vec<&'a Tag>),
    Node(&'a Node, Vec<&'a Tag>),
    /// A nested unit that is drawn here.
    Frame(&'a PlantUnit, Content<'a>),
    /// A unit with its own screen and its most telling values.
    Tile(&'a PlantUnit, Vec<&'a Tag>),
    /// Equal units side by side.
    Table(String, Vec<(&'a PlantUnit, Vec<&'a Tag>)>),
}

/// An end of a link: a part of the same content, or something outside it.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum End {
    /// The part and the element in it that is connected (the part itself, unless it is a frame).
    Part(usize, Id),
    /// The element outside.
    Outside(Id),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    pub from: End,
    pub to: End,
    pub medium: Option<Medium>,
    pub directed: bool,
}

/// All screens: the overview if there is more than one top-level unit, then the units in the
/// order of the plant. A unit drawn whole inside another has no screen of its own.
pub fn screens(plant: &Plant) -> Vec<Screen<'_>> {
    let index = Index::new(plant);
    let mut out = Vec::new();
    let top = index.children.get("").map_or(&[][..], Vec::as_slice);
    if top.len() > 1 {
        out.push(Screen {
            id: OVERVIEW.to_string(),
            title: plant.label.clone(),
            content: index.content(None, true),
        });
    }
    let mut open: Vec<&PlantUnit> = top.iter().rev().copied().collect();
    while let Some(unit) = open.pop() {
        let tiles = index.symbols(unit) > WHOLE;
        out.push(Screen {
            id: unit.id.to_string(),
            title: title(unit),
            content: index.content(Some(unit), tiles),
        });
        open.extend(index.tiled(unit, tiles).into_iter().rev());
    }
    out
}

/// Whether a nested unit is a tile: as the author says, or like the others around it.
fn is_tile(unit: &PlantUnit, tiles: bool) -> bool {
    match unit.screen {
        Some(ScreenHint::Own) => true,
        Some(ScreenHint::Inline) => false,
        None => tiles,
    }
}

/// The label, or the name when there is none.
pub(crate) fn title(unit: &PlantUnit) -> String {
    match unit.label.as_str() {
        "" => unit.id.name().to_string(),
        label => label.to_string(),
    }
}

/// The plant by parent, so that large plants need no repeated searches.
struct Index<'a> {
    plant: &'a Plant,
    children: HashMap<&'a str, Vec<&'a PlantUnit>>,
    equipment: HashMap<&'a str, Vec<&'a Equipment>>,
    nodes: HashMap<&'a str, Vec<&'a Node>>,
    tags: HashMap<&'a Id, Vec<&'a Tag>>,
    alarmed: HashMap<&'a Id, usize>,
}

fn parent(id: &Id) -> &str {
    id.as_str()
        .rsplit_once('/')
        .map_or("", |(parent, _)| parent)
}

impl<'a> Index<'a> {
    fn new(plant: &'a Plant) -> Index<'a> {
        let mut index = Index {
            plant,
            children: HashMap::new(),
            equipment: HashMap::new(),
            nodes: HashMap::new(),
            tags: HashMap::new(),
            alarmed: HashMap::new(),
        };
        for unit in &plant.units {
            index
                .children
                .entry(parent(&unit.id))
                .or_default()
                .push(unit);
        }
        for equipment in &plant.equipment {
            let of = index.equipment.entry(parent(&equipment.id)).or_default();
            of.push(equipment);
        }
        for node in &plant.nodes {
            index.nodes.entry(parent(&node.id)).or_default().push(node);
        }
        for tag in &plant.tags {
            index.tags.entry(tag.owner()).or_default().push(tag);
        }
        for alarm in &plant.alarms {
            *index.alarmed.entry(&alarm.tag).or_default() += 1;
        }
        index
    }

    fn units_of(&self, unit: &PlantUnit) -> &[&'a PlantUnit] {
        self.children
            .get(unit.id.as_str())
            .map_or(&[], Vec::as_slice)
    }

    fn tags_of(&self, owner: &Id) -> Vec<&'a Tag> {
        self.tags.get(owner).cloned().unwrap_or_default()
    }

    /// Equipment and nodes in a unit and in all units below it.
    fn symbols(&self, unit: &PlantUnit) -> usize {
        let key = unit.id.as_str();
        let own =
            self.equipment.get(key).map_or(0, Vec::len) + self.nodes.get(key).map_or(0, Vec::len);
        own + self
            .units_of(unit)
            .iter()
            .map(|u| self.symbols(u))
            .sum::<usize>()
    }

    /// The units below this one that have a screen of their own, when it is drawn like this.
    fn tiled(&self, unit: &PlantUnit, tiles: bool) -> Vec<&'a PlantUnit> {
        let mut out = Vec::new();
        for &child in self.units_of(unit) {
            if is_tile(child, tiles) {
                out.push(child);
            } else {
                out.extend(self.tiled(child, false));
            }
        }
        out
    }

    /// The values worth a place on a tile: those with the most alarms, in the order of the
    /// plant. Values of nested units count only when the unit has none itself.
    fn telling(&self, unit: &PlantUnit, most: usize) -> Vec<&'a Tag> {
        let depth = |t: &Tag| t.id().as_str().matches('/').count();
        let inside = |(_, t): &(usize, &Tag)| t.id().is_inside(&unit.id);
        let mut tags: Vec<(usize, &Tag)> =
            self.plant.tags.iter().enumerate().filter(inside).collect();
        let least = tags.iter().map(|(_, t)| depth(t)).min();
        tags.retain(|(_, t)| Some(depth(t)) == least);
        let alarms = |t: &Tag| self.alarmed.get(t.id()).copied().unwrap_or(0);
        tags.sort_by_key(|(_, t)| std::cmp::Reverse(alarms(t)));
        tags.truncate(most);
        tags.sort_by_key(|(i, _)| *i);
        tags.into_iter().map(|(_, t)| t).collect()
    }

    /// The first measure and the first state: what a table cell shows.
    fn cell(&self, unit: &PlantUnit) -> Vec<&'a Tag> {
        let inside = |t: &&Tag| t.id().is_inside(&unit.id);
        let tags: Vec<&Tag> = self.plant.tags.iter().filter(inside).collect();
        let measure = tags.iter().find(|t| matches!(t, Tag::Measure(_)));
        let state = tags.iter().find(|t| matches!(t, Tag::State(_)));
        measure
            .into_iter()
            .chain(state)
            .copied()
            .take(CELL_VALUES)
            .collect()
    }

    fn content(&self, unit: Option<&'a PlantUnit>, tiles: bool) -> Content<'a> {
        let key = unit.map_or("", |u| u.id.as_str());
        let mut parts = Vec::new();
        for &node in self.nodes.get(key).into_iter().flatten() {
            parts.push(Part::Node(node, self.tags_of(&node.id)));
        }
        for &equipment in self.equipment.get(key).into_iter().flatten() {
            parts.push(Part::Equipment(equipment, self.tags_of(&equipment.id)));
        }
        let units = self.children.get(key).map_or(&[][..], Vec::as_slice);
        let mut grouped: Vec<&str> = Vec::new();
        for &unit in units {
            if !is_tile(unit, tiles) {
                parts.push(Part::Frame(unit, self.content(Some(unit), false)));
                continue;
            }
            let template = unit.template.as_deref();
            let same = units
                .iter()
                .filter(|u| is_tile(u, tiles) && u.template.as_deref() == template);
            match template {
                Some(name) if same.clone().count() >= GROUP => {
                    if !grouped.contains(&name) {
                        grouped.push(name);
                        let cells = same.map(|u| (*u, self.cell(u))).collect();
                        // "Inverter 1" stands for all of them without its number
                        let title = title(unit);
                        let title = title.trim_end_matches(|c: char| c.is_ascii_digit());
                        parts.push(Part::Table(title.trim_end().to_string(), cells));
                    }
                }
                _ => parts.push(Part::Tile(unit, self.telling(unit, TILE_VALUES))),
            }
        }
        let links = self.links(unit, &parts);
        Content {
            values: unit.map_or(Vec::new(), |u| self.tags_of(&u.id)),
            parts,
            links,
        }
    }

    /// The connections with an end in here, each pair of ends once.
    fn links(&self, unit: Option<&PlantUnit>, parts: &[Part]) -> Vec<Link> {
        // from the name of a direct child to its part
        let mut places: HashMap<&str, (usize, bool)> = HashMap::new();
        for (i, part) in parts.iter().enumerate() {
            match part {
                Part::Equipment(e, _) => drop(places.insert(e.id.as_str(), (i, false))),
                Part::Node(n, _) => drop(places.insert(n.id.as_str(), (i, false))),
                Part::Frame(u, _) => drop(places.insert(u.id.as_str(), (i, true))),
                Part::Tile(u, _) => drop(places.insert(u.id.as_str(), (i, false))),
                Part::Table(_, cells) => {
                    for (u, _) in cells {
                        places.insert(u.id.as_str(), (i, false));
                    }
                }
            }
        }
        let end = |id: &Id| -> End {
            let text = id.as_str();
            let inside = match unit {
                Some(unit) if id.is_inside(&unit.id) => unit.id.as_str().len() + 1,
                None => 0,
                Some(_) => return End::Outside(id.clone()),
            };
            let child = text[inside..]
                .find('/')
                .map_or(text, |n| &text[..inside + n]);
            match places.get(child) {
                Some((i, true)) => End::Part(*i, id.clone()),
                // the tile or cell stands for what is in it
                Some((i, false)) => match Id::parse(child) {
                    Ok(child) => End::Part(*i, child),
                    Err(_) => End::Part(*i, id.clone()),
                },
                None => End::Outside(id.clone()),
            }
        };
        let mut out: Vec<Link> = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for connection in &self.plant.connections {
            let (from, to) = (end(&connection.from), end(&connection.to));
            let drawn = match (&from, &to) {
                (End::Outside(_), End::Outside(_)) => false,
                // inside one part: drawn there
                (End::Part(a, _), End::Part(b, _)) => a != b,
                _ => true,
            };
            if drawn && seen.insert((from.clone(), to.clone())) {
                out.push(Link {
                    from,
                    to,
                    medium: connection.medium,
                    directed: connection.directed,
                });
            }
        }
        out
    }
}

impl Part<'_> {
    pub fn describe(&self) -> String {
        match self {
            Part::Equipment(e, _) => format!("{} {}", e.kind, e.id),
            Part::Node(n, _) => format!("node {}", n.id),
            Part::Frame(u, _) => format!("frame {}", u.id),
            Part::Tile(u, _) => format!("tile {}", u.id),
            Part::Table(title, cells) => format!("table \"{title}\" of {}", cells.len()),
        }
    }
}

impl Screen<'_> {
    /// The content as an indented outline.
    pub fn outline(&self) -> String {
        let mut out = format!("screen {} \"{}\"\n", self.id, self.title);
        outline(&self.content, "  ", &mut out);
        out
    }
}

fn values(tags: &[&Tag]) -> String {
    tags.iter().map(|t| format!(" {}", t.id().name())).collect()
}

fn outline(content: &Content, indent: &str, out: &mut String) {
    let mut line = |text: String| {
        // writing to a string cannot fail
        let _ = writeln!(out, "{indent}{text}");
    };
    if !content.values.is_empty() {
        line(format!("values{}", values(&content.values)));
    }
    for part in &content.parts {
        match part {
            Part::Equipment(_, tags) | Part::Node(_, tags) | Part::Tile(_, tags) => {
                line(part.describe() + &values(tags));
            }
            Part::Frame(_, inner) => {
                let mut text = String::new();
                outline(inner, &format!("{indent}  "), &mut text);
                line(part.describe());
                for inner in text.lines() {
                    line(inner.strip_prefix(indent).unwrap_or(inner).to_string());
                }
            }
            Part::Table(_, cells) => {
                line(part.describe());
                for (unit, tags) in cells {
                    line(format!("  {}{}", unit.id, values(tags)));
                }
            }
        }
    }
    for link in &content.links {
        let name = |end: &End| match end {
            End::Part(_, id) => id.to_string(),
            End::Outside(id) => format!("({id})"),
        };
        let arrow = if link.directed { "->" } else { "--" };
        let medium = link.medium.map_or(String::new(), |m| format!(" {m}"));
        line(format!(
            "{} {arrow} {}{medium}",
            name(&link.from),
            name(&link.to)
        ));
    }
}
