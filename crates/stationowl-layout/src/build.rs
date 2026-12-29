// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! From the content of a screen to its scene: every part becomes a box, the boxes are placed
//! by [`crate::graph`], and frames are drawn first and then placed like any other box.

use crate::graph::{self, Edge, Node, Side, Span, simple};
use crate::scene::{Box, PageEnd, Pipe, Point, Rect, Role, Scene, Symbol, Text, Value};
use crate::screens::{Content, End, Link, Part, Screen, title};
use crate::text::{LINE, NAME_SIZE, SMALL_SIZE, TITLE_SIZE, width, wrap};
use stationowl_core::model::{Equipment, Hints, Id, Kind, Place, PlantUnit, Tag};
use std::collections::HashMap;
use std::ops::Range;

/// Side of a symbol, and of a tank.
const SYMBOL: i32 = 6;
const TANK: i32 = 10;
/// Shortest header or busbar.
const BAR: i32 = 6;
/// Longest line of a label before it wraps.
const LABEL: i32 = 16;
/// Room inside a frame and around a screen.
const PAD: i32 = 2;
/// Rows between groups that no pipe joins, and units between them side by side.
const APART: i32 = 3;
/// Shape to aim for when groups are put side by side: width to height in tenths.
const SHAPE: i32 = 18;

/// A drawn part that can be placed.
struct Block {
    /// With its size, from 0,0.
    scene: Scene,
    /// Distance of what is connected from the left and right side.
    inset: (i32, i32),
    ports: Ports,
    first: bool,
    /// For a node: height of its texts, above a bar that takes the height it needs.
    head: Option<i32>,
    /// Number of values of a node.
    values: usize,
    /// Pipes of a frame that go on outside it.
    loose: Vec<Pipe>,
    /// What stands for the part at the end of a pipe; `None` for a frame.
    name: Option<String>,
}

enum Ports {
    Any(Span),
    /// The heights by element, for what enters on the left and leaves on the right.
    Of(HashMap<(Side, Id), i32>),
}

pub fn scene(screen: &Screen) -> Scene {
    let mut scene = level(&screen.content, &screen.id, &screen.title, true).scene;
    scene.id.clone_from(&screen.id);
    scene.title.clone_from(&screen.title);
    crate::joints::mark(&mut scene);
    scene
}

fn text(of: &str, role: Role, text: &str, rect: Rect) -> Text {
    Text {
        of: of.to_string(),
        role,
        text: text.to_string(),
        rect,
    }
}

/// Width of a tag's line: its name, a space, and its longest value with the unit.
fn value_width(tag: &Tag) -> i32 {
    let longest = match tag {
        Tag::Measure(m) => {
            let (low, high) = m.range.unwrap_or((-9999.0, 9999.0));
            let shown =
                [low, high].map(|v| width(&format!("{} {}", tag.show(v), m.unit), NAME_SIZE));
            shown[0].max(shown[1])
        }
        Tag::State(s) => s
            .values
            .iter()
            .map(|v| width(v, NAME_SIZE))
            .max()
            .unwrap_or(0),
    };
    width(tag.id().name(), SMALL_SIZE) + 1 + longest + 1
}

fn values_width(tags: &[&Tag]) -> i32 {
    tags.iter().map(|t| value_width(t)).max().unwrap_or(0)
}

/// Lines of values under each other, in the middle of `whole` units. Returns the next free row.
fn values(scene: &mut Scene, tags: &[&Tag], whole: i32, mut y: i32) -> i32 {
    let w = values_width(tags);
    for tag in tags {
        let rect = Rect {
            x: (whole - w) / 2,
            y,
            w,
            h: LINE,
        };
        scene.values.push(Value {
            tag: tag.id().to_string(),
            rect,
        });
        y += LINE;
    }
    y
}

fn symbol(equipment: &Equipment, tags: &[&Tag]) -> Block {
    let side = if equipment.kind == Kind::Tank {
        TANK
    } else {
        SYMBOL
    };
    let (id, name) = (equipment.id.to_string(), equipment.id.name());
    let label = if equipment.label == name {
        ""
    } else {
        &equipment.label
    };
    let lines = wrap(label, SMALL_SIZE, LABEL);
    let widths = lines.iter().map(|l| width(l, SMALL_SIZE));
    let w = widths
        .chain([side, width(name, NAME_SIZE), values_width(tags)])
        .max()
        .unwrap_or(side);
    // the symbol in the exact middle, so that pipes between equal boxes are straight
    let w = w + w % 2;
    let mut scene = Scene {
        width: w,
        ..Scene::default()
    };
    let row = |y: i32| Rect {
        x: 0,
        y,
        w,
        h: LINE,
    };
    scene.texts.push(text(&id, Role::Name, name, row(0)));
    let rect = Rect {
        x: (w - side) / 2,
        y: LINE,
        w: side,
        h: side,
    };
    scene.symbols.push(Symbol {
        id: id.clone(),
        kind: equipment.kind,
        rect,
    });
    let mut y = rect.bottom();
    for line in &lines {
        scene.texts.push(text(&id, Role::Label, line, row(y)));
        y += LINE;
    }
    scene.height = values(&mut scene, tags, w, y);
    let middle = LINE + side / 2;
    Block {
        scene,
        inset: (rect.x, w - rect.right()),
        ports: Ports::Any(if equipment.kind == Kind::Tank {
            (LINE + 1, LINE + side - 1)
        } else {
            (middle, middle)
        }),
        first: equipment.kind == Kind::Tank,
        head: None,
        values: 0,
        loose: Vec::new(),
        name: Some(id),
    }
}

fn node(id: &Id, label: &str, tags: &[&Tag]) -> Block {
    let shown = if label.is_empty() { id.name() } else { label };
    let lines = wrap(shown, SMALL_SIZE, LABEL);
    let widths = lines.iter().map(|l| width(l, SMALL_SIZE));
    let w = widths.chain([2, values_width(tags)]).max().unwrap_or(2);
    let w = w + 1 - w % 2;
    let mut scene = Scene {
        width: w,
        ..Scene::default()
    };
    let mut y = 0;
    for line in &lines {
        let rect = Rect {
            x: 0,
            y,
            w,
            h: LINE,
        };
        scene.texts.push(text(id.as_str(), Role::Label, line, rect));
        y += LINE;
    }
    let head = values(&mut scene, tags, w, y);
    let rect = Rect {
        x: w / 2,
        y: head,
        w: 1,
        h: BAR,
    };
    scene.bars.push(Box {
        id: id.to_string(),
        rect,
    });
    scene.height = head + BAR;
    Block {
        scene,
        inset: (w / 2, w / 2),
        ports: Ports::Any((head + BAR / 2, head + BAR / 2)),
        first: false,
        head: Some(head),
        values: tags.len(),
        loose: Vec::new(),
        name: Some(id.to_string()),
    }
}

/// A unit as a box with a title and some values.
fn tile(unit: &PlantUnit, heading: &str, tags: &[&Tag], least: i32) -> Block {
    let w = (width(heading, NAME_SIZE).max(values_width(tags)) + PAD).max(least);
    let mut scene = Scene {
        width: w,
        ..Scene::default()
    };
    let id = unit.id.to_string();
    let row = Rect {
        x: 1,
        y: 0,
        w: w - PAD,
        h: LINE,
    };
    scene.texts.push(text(&id, Role::Title, heading, row));
    let h = values(&mut scene, tags, w, LINE) + 1;
    scene.height = h;
    scene.tiles.push(Box {
        id: id.clone(),
        rect: Rect { x: 0, y: 0, w, h },
    });
    Block {
        scene,
        inset: (0, 0),
        ports: Ports::Any((1, h - 1)),
        first: false,
        head: None,
        values: 0,
        loose: Vec::new(),
        name: Some(id),
    }
}

/// Equal units in a grid that is a little wider than high.
fn table(heading: &str, cells: &[(&PlantUnit, Vec<&Tag>)]) -> Block {
    let heading = format!("{heading} × {}", cells.len());
    let blocks = |least: i32| -> Vec<Block> {
        cells
            .iter()
            .map(|(u, tags)| tile(u, u.id.name(), tags, least))
            .collect()
    };
    let size = |blocks: &[Block]| {
        let w = blocks.iter().map(|b| b.scene.width).max().unwrap_or(1);
        (w, blocks.iter().map(|b| b.scene.height).max().unwrap_or(1))
    };
    let (w, _) = size(&blocks(0));
    let blocks = blocks(w);
    let (w, h) = size(&blocks);
    let count = cells.len() as i32;
    let rows = |columns: i32| (count + columns - 1) / columns;
    let columns = (1..=count)
        .find(|c| c * (w + 1) * 10 >= SHAPE * rows(*c) * (h + 1))
        .unwrap_or(count.max(1));
    let first = cells.first().map_or("", |(u, _)| u.id.as_str());
    let last = cells.last().map_or("", |(u, _)| u.id.as_str());
    let name = format!("{first}..{}", last.rsplit('/').next().unwrap_or(last));
    let mut scene = Scene {
        width: (columns * (w + 1) + 2 * PAD - 1).max(width(&heading, NAME_SIZE) + 2 * PAD),
        height: LINE + rows(columns) * (h + 1) + 1,
        ..Scene::default()
    };
    for (i, block) in (0..).zip(blocks) {
        let (x, y) = (PAD + i % columns * (w + 1), LINE + i / columns * (h + 1));
        scene.absorb(block.scene, x, y);
    }
    let rect = Rect {
        x: 0,
        y: 0,
        w: scene.width,
        h: scene.height,
    };
    scene.frames.push(Box {
        id: name.clone(),
        rect,
    });
    let row = Rect {
        x: PAD,
        y: 0,
        w: scene.width - 2 * PAD,
        h: LINE,
    };
    scene.texts.push(text(&name, Role::Title, &heading, row));
    Block {
        inset: (0, 0),
        ports: Ports::Any((1, scene.height - 1)),
        scene,
        first: false,
        head: None,
        values: 0,
        loose: Vec::new(),
        name: Some(name),
    }
}

/// The arrow at the edge of a screen that names an element of another one.
fn page_end(id: &Id, leaves: bool) -> Block {
    let w = width(id.as_str(), SMALL_SIZE) + 2;
    let mut scene = Scene {
        width: w,
        height: LINE,
        ..Scene::default()
    };
    scene.ends.push(PageEnd {
        id: id.to_string(),
        rect: Rect {
            x: 0,
            y: 0,
            w,
            h: LINE,
        },
        leaves,
    });
    Block {
        scene,
        inset: (0, 0),
        ports: Ports::Any((1, 1)),
        first: false,
        head: None,
        values: 0,
        loose: Vec::new(),
        name: Some(id.to_string()),
    }
}

fn part(part: &Part) -> Block {
    match part {
        Part::Equipment(e, tags) => symbol(e, tags),
        Part::Node(n, tags) => node(&n.id, &n.label, tags),
        Part::Tile(unit, tags) => tile(unit, &title(unit), tags, 0),
        Part::Table(heading, cells) => table(heading, cells),
        Part::Frame(unit, content) => {
            let id = unit.id.to_string();
            let mut block = level(content, &id, &title(unit), false);
            let rect = Rect {
                x: 0,
                y: 0,
                w: block.scene.width,
                h: block.scene.height,
            };
            block.scene.frames.insert(0, Box { id, rect });
            block
        }
    }
}

/// A pipe of a level: which nodes it joins and the two ids that it is known by.
struct Line<'a> {
    link: &'a Link,
    from: usize,
    to: usize,
    ids: (Id, Id),
}

/// Places the content of a frame or of a screen. On a screen, pipes to the outside end in page
/// ends; in a frame they end at its border, for the level above to go on with.
fn level(content: &Content, id: &str, heading: &str, page: bool) -> Block {
    let mut blocks: Vec<Block> = content.parts.iter().map(part).collect();
    let mut outside: HashMap<(Side, Id), usize> = HashMap::new();
    let mut edges_of: Vec<Option<Side>> = vec![None; blocks.len()];
    let mut lines: Vec<Line> = Vec::new();
    let mut known: HashMap<(usize, Option<Id>, usize, Option<Id>), usize> = HashMap::new();
    for link in &content.links {
        // what hangs on something is drawn after it
        let (from, to) = if link.directed {
            (&link.from, &link.to)
        } else {
            (&link.to, &link.from)
        };
        let mut place = |end: &End, other: &End, side: Side| match end {
            End::Part(i, _) => *i,
            End::Outside(there) => {
                // a screen has one end for each element outside, a frame one for each inside
                let key = match other {
                    End::Part(_, here) if !page => here,
                    _ => there,
                };
                *outside.entry((side, key.clone())).or_insert_with(|| {
                    blocks.push(if page {
                        page_end(there, side == Side::Right)
                    } else {
                        Block {
                            ports: Ports::Any((0, 0)),
                            ..page_end(there, true)
                        }
                    });
                    if let (false, Some(block)) = (page, blocks.last_mut()) {
                        block.scene = Scene::default();
                    }
                    edges_of.push(Some(side));
                    blocks.len() - 1
                })
            }
        };
        let (a, b) = (place(from, to, Side::Left), place(to, from, Side::Right));
        let ids = (end_id(from).clone(), end_id(to).clone());
        // a tile, a table and a page end take all pipes to one place as one
        let key = |i: usize, end: &End| match end {
            End::Part(_, id) if blocks[i].name.is_none() => Some(id.clone()),
            End::Outside(id) if !page => Some(id.clone()),
            _ => None,
        };
        let key = (a, key(a, from), b, key(b, to));
        if known.insert(key, lines.len()).is_none() {
            lines.push(Line {
                link,
                from: a,
                to: b,
                ids,
            });
        }
    }

    let hints = content.parts.iter().map(|part| match part {
        Part::Equipment(e, _) => e.hints,
        Part::Node(n, _) => n.hints,
        _ => Hints::default(),
    });
    let hints = hints.chain(std::iter::repeat(Hints::default()));
    let nodes: Vec<Node> = blocks
        .iter()
        .zip(&edges_of)
        .zip(hints)
        .map(|((b, edge), hints)| Node {
            w: b.scene.width,
            h: b.scene.height,
            inset: b.inset,
            edge: *edge,
            first: b.first,
            column: match hints.place {
                Some(Place::Left) => Some(Side::Left),
                Some(Place::Right) => Some(Side::Right),
                _ => None,
            },
            rank: match hints.place {
                Some(Place::Top) => -1,
                Some(Place::Bottom) => 1,
                _ => 0,
            },
            order: hints.order,
            grows: b.head,
        })
        .collect();
    let port = |i: usize, side: Side, id: &Id| match &blocks[i].ports {
        Ports::Any(span) => *span,
        Ports::Of(heights) => {
            let y = heights.get(&(side, id.clone())).copied().unwrap_or(0);
            (y, y)
        }
    };
    let edges: Vec<Edge> = lines
        .iter()
        .map(|l| Edge {
            from: l.from,
            to: l.to,
            out: port(l.from, Side::Right, &l.ids.0),
            into: port(l.to, Side::Left, &l.ids.1),
        })
        .collect();

    // title and own values above everything
    let mut out = Scene::default();
    let size = if page { TITLE_SIZE } else { NAME_SIZE };
    let mut top = if page { PAD + LINE + 1 } else { LINE };
    let mut least = width(heading, size) + 2 * PAD;
    let strip = values_width(&content.values);
    if !content.values.is_empty() {
        let mut own = Scene::default();
        let bottom = values(&mut own, &content.values, strip, 0);
        out.absorb(own, PAD, top);
        least = least.max(strip + 2 * PAD);
        top += bottom + 1;
    }
    let groups = Groups::draw(&nodes, &edges, least);
    let w = groups.w.max(least);
    let mut heads = Vec::new();
    for (i, block) in blocks.iter_mut().enumerate() {
        let (x, y) = groups.places[i];
        let x = match edges_of[i] {
            None => x,
            Some(Side::Left) => {
                if page {
                    PAD
                } else {
                    0
                }
            }
            Some(Side::Right) => w - block.scene.width - if page { PAD } else { 0 },
        };
        let y = y + top;
        if block.head.is_some() {
            heads.push((i, x, y, out.values.len()));
        }
        out.absorb(std::mem::take(&mut block.scene), x, y);
        for pipe in &mut block.loose {
            for point in &mut pipe.points {
                *point = (point.0 + x, point.1 + y);
            }
        }
    }

    // pipes, with the pieces inside frames joined to them
    let mut loose = Vec::new();
    let mut heights = HashMap::new();
    for (line, route) in lines.iter().zip(&groups.routes) {
        let mut points: Vec<Point> = route.iter().map(|(x, y)| (*x, y + top)).collect();
        // the ends at the sides move out to the edge
        let ends = [
            (line.from, Side::Left, 0),
            (line.to, Side::Right, points.len() - 1),
        ];
        for (i, side, at) in ends {
            if edges_of[i] == Some(side) {
                let own = if page { nodes[i].w + PAD } else { 0 };
                points[at].0 = if side == Side::Left { own } else { w - own };
            }
        }
        let mut inner = |i: usize| {
            let known = |p: &Pipe| p.from == line.ids.0.as_str() && p.to == line.ids.1.as_str();
            let at = blocks[i].loose.iter().position(known);
            at.map_or(Vec::new(), |at| blocks[i].loose.swap_remove(at).points)
        };
        let (mut all, after) = (inner(line.from), inner(line.to));
        all.extend(points);
        all.extend(after);
        let name = |i: usize, id: &Id| blocks[i].name.clone().unwrap_or_else(|| id.to_string());
        let pipe = Pipe {
            from: name(line.from, &line.ids.0),
            to: name(line.to, &line.ids.1),
            medium: line.link.medium,
            directed: line.link.directed,
            points: simple(&all),
        };
        let (enters, leaves) = (edges_of[line.from].is_some(), edges_of[line.to].is_some());
        if page || !(enters || leaves) {
            out.pipes.push(pipe);
            continue;
        }
        if let (true, Some(first)) = (enters, pipe.points.first()) {
            heights.insert((Side::Left, line.ids.1.clone()), first.1);
        }
        if let (true, Some(last)) = (leaves, pipe.points.last()) {
            heights.insert((Side::Right, line.ids.0.clone()), last.1);
        }
        loose.push(Pipe {
            from: line.ids.0.to_string(),
            to: line.ids.1.to_string(),
            ..pipe
        });
    }
    for (i, x, y, first) in heads {
        let count = blocks[i].values;
        fit_bar(&mut out, &blocks[i], (x, y), first..first + count, &loose);
    }
    out.width = w;
    out.height = top + groups.h + if page { PAD } else { 1 };
    let row = Rect {
        x: PAD,
        y: if page { 1 } else { 0 },
        w: w - 2 * PAD,
        h: LINE,
    };
    out.texts.push(text(id, Role::Title, heading, row));
    Block {
        scene: out,
        inset: (0, 0),
        ports: Ports::Of(heights),
        first: false,
        head: None,
        values: 0,
        loose,
        name: None,
    }
}

fn end_id(end: &End) -> &Id {
    match end {
        End::Part(_, id) | End::Outside(id) => id,
    }
}

/// Makes a bar as long as its pipes need and moves its texts down to it.
fn fit_bar(scene: &mut Scene, block: &Block, (x, y): Point, values: Range<usize>, loose: &[Pipe]) {
    let (Some(head), Some(id)) = (block.head, &block.name) else {
        return;
    };
    let at = x + block.inset.0;
    let ends = scene.pipes.iter().chain(loose).flat_map(|p| {
        let from = (p.from == *id).then(|| p.points.first()).flatten();
        let to = (p.to == *id).then(|| p.points.last()).flatten();
        from.into_iter().chain(to).map(|p| p.1)
    });
    let ys: Vec<i32> = ends.collect();
    let (Some(low), Some(high)) = (ys.iter().min(), ys.iter().max()) else {
        return;
    };
    let from = (low - 1).min((low + high - BAR) / 2);
    let to = (high + 1).max(from + BAR);
    for bar in scene.bars.iter_mut().filter(|b| b.id == *id) {
        bar.rect = Rect {
            x: at,
            y: from,
            w: 1,
            h: to - from,
        };
    }
    let down = from - y - head;
    let texts = scene
        .texts
        .iter_mut()
        .filter(|t| t.of == *id)
        .map(|t| &mut t.rect);
    let values = scene.values[values].iter_mut().map(|v| &mut v.rect);
    for rect in texts.chain(values) {
        rect.y += down;
    }
}

/// Groups that no pipe joins, each drawn alone and then put together.
struct Groups {
    w: i32,
    h: i32,
    places: Vec<Point>,
    routes: Vec<Vec<Point>>,
}

impl Groups {
    fn draw(nodes: &[Node], edges: &[Edge], least: i32) -> Groups {
        let mut group: Vec<usize> = (0..nodes.len()).collect();
        fn root(group: &mut [usize], mut i: usize) -> usize {
            while group[i] != i {
                group[i] = group[group[i]];
                i = group[i];
            }
            i
        }
        for edge in edges {
            let (a, b) = (root(&mut group, edge.from), root(&mut group, edge.to));
            // the first one stays the root, so groups keep the order of the plant
            group[a.max(b)] = a.min(b);
        }
        let mut members: Vec<Vec<usize>> = vec![Vec::new(); nodes.len()];
        for i in 0..nodes.len() {
            members[root(&mut group, i)].push(i);
        }
        members.retain(|m| !m.is_empty());

        let mut out = Groups {
            w: 0,
            h: 0,
            places: vec![(0, 0); nodes.len()],
            routes: vec![Vec::new(); edges.len()],
        };
        let mut drawn = Vec::new();
        for own in &members {
            let place: HashMap<usize, usize> = own.iter().zip(0..).map(|(n, i)| (*n, i)).collect();
            let inside: Vec<usize> = (0..edges.len())
                .filter(|e| place.contains_key(&edges[*e].from))
                .collect();
            let local: Vec<Edge> = inside
                .iter()
                .map(|&e| Edge {
                    from: place[&edges[e].from],
                    to: place[&edges[e].to],
                    ..edges[e].clone()
                })
                .collect();
            let own_nodes: Vec<Node> = own.iter().map(|&n| nodes[n].clone()).collect();
            let drawing = graph::draw(&own_nodes, &local);
            let reaches_out = own.iter().any(|&n| nodes[n].edge.is_some());
            drawn.push((own, inside, drawing, reaches_out));
        }
        // what reaches the edge has whole rows for itself; the rest stands side by side
        let area: i32 = drawn
            .iter()
            .map(|(_, _, d, _)| (d.w + APART) * (d.h + APART))
            .sum();
        let widest = drawn.iter().map(|(_, _, d, _)| d.w).max().unwrap_or(0);
        let row = widest.max((area * SHAPE / 10).isqrt()).max(least - 2 * PAD);
        let (mut x, mut y, mut deep) = (0, 0, 0);
        for (own, inside, drawing, reaches_out) in &drawn {
            if x > 0 && (*reaches_out || x + drawing.w > row) {
                y += deep + APART;
                (x, deep) = (0, 0);
            }
            for (&n, (px, py)) in own.iter().zip(&drawing.places) {
                out.places[n] = (PAD + x + px, y + py);
            }
            for (&e, route) in inside.iter().zip(&drawing.routes) {
                out.routes[e] = route
                    .iter()
                    .map(|(px, py)| (PAD + x + px, y + py))
                    .collect();
            }
            out.w = out.w.max(x + drawing.w);
            deep = deep.max(drawing.h);
            x += drawing.w + APART;
            if *reaches_out {
                y += deep + APART;
                (x, deep) = (0, 0);
            }
            out.h = out.h.max(if deep > 0 { y + deep } else { y - APART });
        }
        out.w += 2 * PAD;
        out
    }
}
