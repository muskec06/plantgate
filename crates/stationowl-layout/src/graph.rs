// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Layered placement of boxes along the flow and right-angled routes between them, for one
//! connected group (D-030). It knows nothing about plants.
//!
//! Flow runs left to right: boxes stand in columns, a pipe leaves on the right and enters on
//! the left. A pipe that passes a column has a place in it like a box ("pass"), so no pipe can
//! run through a box. In the gap between two columns every pipe has its own upright track.

use crate::scene::Point;
use std::collections::{BTreeMap, HashMap, HashSet};

/// Where pipes can touch one side of a box, counted from its top: one height or any between two.
pub type Span = (i32, i32);

#[derive(Clone, Debug, Default)]
pub struct Node {
    pub w: i32,
    pub h: i32,
    /// Distance of the thing that is connected from the sides of the box.
    pub inset: (i32, i32),
    /// Lines up with the left side (sources outside) or the right side (targets outside).
    pub edge: Option<Side>,
    /// Loops are cut in front of these if possible.
    pub first: bool,
    /// Belongs into the first or the last column.
    pub column: Option<Side>,
    /// Belongs above (-1) or below (1) the others in its column.
    pub rank: i32,
    /// Those of one column that have a number stand in the order of their numbers.
    pub order: Option<u32>,
    /// Takes the height its neighbours need, below a part of this height.
    pub grows: Option<i32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Side {
    Left,
    Right,
}

#[derive(Clone, Debug)]
pub struct Edge {
    pub from: usize,
    pub to: usize,
    /// On the right side of `from` and the left side of `to`.
    pub out: Span,
    pub into: Span,
}

#[derive(Clone, Debug, Default)]
pub struct Drawing {
    pub w: i32,
    pub h: i32,
    /// Top left corner of each node.
    pub places: Vec<Point>,
    /// One line per edge, from the right side of one thing to the left side of the other.
    pub routes: Vec<Vec<Point>>,
}

/// Empty rows between two boxes, and beside a passing pipe.
const SPACE: i32 = 2;
const PASS_SPACE: i32 = 2;
/// Height that a growing node gets on top of what it needs. What no pipe uses is cut off.
const SLACK: i32 = 12;
/// Free units left and right of the tracks of a gap, and between two tracks. The right margin
/// leaves room for an arrow.
const MARGIN: (i32, i32) = (2, 3);
const TRACK: i32 = 2;
const PLAIN_GAP: i32 = 5;

/// A box or a pass in a column.
#[derive(Clone, Debug)]
struct Cell {
    /// `None` for a pass.
    node: Option<usize>,
    column: usize,
    h: i32,
    y: i32,
}

/// A piece of a pipe through one gap. `gap` is the number of the column right of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Piece {
    gap: usize,
    from: Tip,
    to: Tip,
}

/// An end of a piece: a cell, the side it is on and where.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Tip {
    cell: usize,
    side: Side,
    span: Span,
}

pub fn draw(nodes: &[Node], edges: &[Edge]) -> Drawing {
    let (nodes, edges) = &grown(nodes, edges);
    let back = loops(nodes, edges);
    let columns = columns(nodes, edges, &back);
    let mut sheet = Sheet::new(nodes, edges, &back, &columns);
    sheet.order();
    sheet.settle();
    sheet.finish(nodes, edges)
}

/// Gives growing nodes the height that the boxes on their fuller side need. The pipes can use
/// what was added.
fn grown(nodes: &[Node], edges: &[Edge]) -> (Vec<Node>, Vec<Edge>) {
    let (mut out, mut moved) = (nodes.to_vec(), edges.to_vec());
    for (i, node) in out
        .iter_mut()
        .enumerate()
        .filter(|(_, n)| n.grows.is_some())
    {
        let need = |others: &mut dyn Iterator<Item = usize>| {
            let heights: Vec<i32> = others.map(|o| nodes[o].h).collect();
            // from the middle of the first to the middle of the last
            let whole: i32 = heights.iter().map(|h| h + SPACE).sum();
            whole - heights.iter().max().copied().unwrap_or(0) - SPACE
        };
        let after = need(&mut edges.iter().filter(|e| e.from == i).map(|e| e.to));
        let before = need(&mut edges.iter().filter(|e| e.to == i).map(|e| e.from));
        // some room to move, so that the pipes on both sides can be straight
        let more = after.max(before).max(0) + SLACK;
        node.h += more;
        for edge in &mut moved {
            if edge.from == i {
                edge.out.1 += more;
            }
            if edge.to == i {
                edge.into.1 += more;
            }
        }
    }
    (out, moved)
}

/// Which edges close a loop; the others have no loops.
fn loops(nodes: &[Node], edges: &[Edge]) -> Vec<bool> {
    let mut next: Vec<Vec<usize>> = vec![Vec::new(); nodes.len()];
    let mut entered = vec![false; nodes.len()];
    for (i, edge) in edges.iter().enumerate() {
        next[edge.from].push(i);
        entered[edge.to] = true;
    }
    let mut starts: Vec<usize> = (0..nodes.len()).collect();
    starts.sort_by_key(|&n| {
        (
            nodes[n].edge != Some(Side::Left),
            !nodes[n].first,
            entered[n],
        )
    });
    // against the flow because the author wants it so
    let mut back: Vec<bool> = edges
        .iter()
        .map(|e| {
            nodes[e.to].column == Some(Side::Left) || nodes[e.from].column == Some(Side::Right)
        })
        .collect();
    // 0 not seen, 1 on the way, 2 done
    let mut state = vec![0; nodes.len()];
    for start in starts {
        if state[start] != 0 {
            continue;
        }
        state[start] = 1;
        let mut way = vec![(start, 0)];
        while let Some((node, tried)) = way.last_mut() {
            let node = *node;
            let Some(&edge) = next[node].get(*tried) else {
                state[node] = 2;
                way.pop();
                continue;
            };
            *tried += 1;
            if back[edge] {
                continue;
            }
            let to = edges[edge].to;
            match state[to] {
                0 => {
                    state[to] = 1;
                    way.push((to, 0));
                }
                1 => back[edge] = true,
                _ => {}
            }
        }
    }
    back
}

/// The column of each node: as far left as the flow allows, then sources next to their target.
fn columns(nodes: &[Node], edges: &[Edge], back: &[bool]) -> Vec<usize> {
    let ahead: Vec<&Edge> = edges
        .iter()
        .zip(back)
        .filter(|(_, b)| !**b)
        .map(|(e, _)| e)
        .collect();
    let mut waiting = vec![0; nodes.len()];
    let mut next: Vec<Vec<usize>> = vec![Vec::new(); nodes.len()];
    let mut before = vec![0; nodes.len()];
    for edge in &ahead {
        waiting[edge.to] += 1;
        before[edge.to] += 1;
        next[edge.from].push(edge.to);
    }
    let mut column = vec![0; nodes.len()];
    let mut sorted: Vec<usize> = (0..nodes.len()).filter(|n| waiting[*n] == 0).collect();
    let mut done = 0;
    while done < sorted.len() {
        let node = sorted[done];
        done += 1;
        for &to in &next[node] {
            column[to] = column[to].max(column[node] + 1);
            waiting[to] -= 1;
            if waiting[to] == 0 {
                sorted.push(to);
            }
        }
    }
    let last = column.iter().max().copied().unwrap_or(0);
    for &node in sorted.iter().rev() {
        match nodes[node].edge.or(nodes[node].column) {
            Some(Side::Left) => {}
            Some(Side::Right) => column[node] = last,
            None if next[node].len() > before[node] => {
                let nearest = next[node].iter().map(|&to| column[to]).min().unwrap_or(1);
                column[node] = nearest - 1;
            }
            None => {}
        }
    }
    // loops run around the outermost columns; what stands at the edge of a frame or screen has
    // to stay outside of them
    let inner = |n: &usize| nodes[*n].edge.is_none();
    let first = (0..nodes.len()).filter(inner).map(|n| column[n]).min();
    let last = (0..nodes.len()).filter(inner).map(|n| column[n]).max();
    let around = |node: fn(&Edge) -> usize, at: Option<usize>| {
        edges
            .iter()
            .zip(back)
            .any(|(e, b)| *b && Some(column[node(e)]) == at)
    };
    let right = around(|e| e.from, last);
    let left = around(|e| e.to, first) && first == Some(0);
    for (node, column) in nodes.iter().zip(&mut column) {
        match node.edge {
            Some(Side::Right) if right => *column = (*column).max(last.unwrap_or(0) + 1),
            _ => {}
        }
        if left && node.edge != Some(Side::Left) {
            *column += 1;
        }
    }
    // nothing may be left of the first column in use
    let least = column.iter().min().copied().unwrap_or(0);
    column.iter().map(|c| c - least).collect()
}

struct Sheet {
    cells: Vec<Cell>,
    /// Cells of each column from top to bottom.
    columns: Vec<Vec<usize>>,
    pieces: Vec<Piece>,
    /// The pieces of each edge.
    ways: Vec<Vec<usize>>,
    /// The pieces at each cell.
    at: Vec<Vec<usize>>,
    /// Rank and order of each node.
    wishes: Vec<(i32, Option<u32>)>,
}

impl Sheet {
    fn new(nodes: &[Node], edges: &[Edge], back: &[bool], column: &[usize]) -> Sheet {
        let count = column.iter().max().map_or(0, |c| c + 1);
        let mut cells: Vec<Cell> = Vec::new();
        for (i, node) in nodes.iter().enumerate() {
            cells.push(Cell {
                node: Some(i),
                column: column[i],
                h: node.h,
                y: 0,
            });
        }
        let mut pieces: Vec<Piece> = Vec::new();
        let mut known: HashMap<Piece, usize> = HashMap::new();
        // pipes that start at the same height share their passes
        let mut passes: HashMap<(usize, Span, usize, bool), usize> = HashMap::new();
        let mut ways = Vec::new();
        for (edge, back) in edges.iter().zip(back) {
            let (a, b) = (column[edge.from], column[edge.to]);
            let through: Vec<usize> = if *back {
                (b..=a).rev().collect()
            } else {
                (a + 1..b).collect()
            };
            let mut way = Vec::new();
            let mut from = Tip {
                cell: edge.from,
                side: Side::Right,
                span: edge.out,
            };
            let mut join = |from: Tip, to: Tip, gap: usize, way: &mut Vec<usize>| {
                let piece = Piece { gap, from, to };
                let index = *known.entry(piece).or_insert_with(|| {
                    pieces.push(piece);
                    pieces.len() - 1
                });
                way.push(index);
            };
            let (near, far) = if *back {
                (Side::Right, Side::Left)
            } else {
                (Side::Left, Side::Right)
            };
            for c in through {
                let key = (edge.from, edge.out, c, *back);
                let pass = *passes.entry(key).or_insert_with(|| {
                    cells.push(Cell {
                        node: None,
                        column: c,
                        h: 0,
                        y: 0,
                    });
                    cells.len() - 1
                });
                let gap = if *back { c + 1 } else { c };
                join(
                    from,
                    Tip {
                        cell: pass,
                        side: near,
                        span: (0, 0),
                    },
                    gap,
                    &mut way,
                );
                from = Tip {
                    cell: pass,
                    side: far,
                    span: (0, 0),
                };
            }
            join(
                from,
                Tip {
                    cell: edge.to,
                    side: Side::Left,
                    span: edge.into,
                },
                b,
                &mut way,
            );
            ways.push(way);
        }
        let wishes = nodes.iter().map(|n| (n.rank, n.order)).collect();
        let mut columns = vec![Vec::new(); count];
        for (i, cell) in cells.iter().enumerate() {
            columns[cell.column].push(i);
        }
        let mut at = vec![Vec::new(); cells.len()];
        for (i, piece) in pieces.iter().enumerate() {
            at[piece.from.cell].push(i);
            at[piece.to.cell].push(i);
        }
        let mut sheet = Sheet {
            cells,
            columns,
            pieces,
            ways,
            at,
            wishes,
        };
        for column in 0..count {
            sheet.obey(column);
        }
        sheet
    }

    /// The other end of a piece.
    fn other(&self, piece: usize, cell: usize) -> (Tip, Tip) {
        let Piece { from, to, .. } = self.pieces[piece];
        if from.cell == cell {
            (from, to)
        } else {
            (to, from)
        }
    }

    /// Orders the columns so that few pipes cross.
    fn order(&mut self) {
        let mut best = (self.crossings(), self.columns.clone());
        let count = self.columns.len();
        for round in 0..16 {
            let forward = round % 2 == 0;
            for step in 1..count {
                let (column, side) = if forward {
                    (step, Side::Left)
                } else {
                    (count - 1 - step, Side::Right)
                };
                self.sort(column, side);
            }
            self.swap();
            let now = self.crossings();
            if now < best.0 {
                best = (now, self.columns.clone());
            }
            if best.0 == 0 {
                break;
            }
        }
        self.columns = best.1;
    }

    fn wish(&self, cell: usize) -> (i32, Option<u32>) {
        self.cells[cell].node.map_or((0, None), |n| self.wishes[n])
    }

    /// Changes the order of a column as little as the wishes of the author allow.
    fn obey(&mut self, column: usize) {
        let mut cells = std::mem::take(&mut self.columns[column]);
        cells.sort_by_key(|&c| self.wish(c).0);
        // the numbered ones change places among themselves
        let at: Vec<usize> = (0..cells.len())
            .filter(|&i| self.wish(cells[i]).1.is_some())
            .collect();
        let mut numbered: Vec<usize> = at.iter().map(|&i| cells[i]).collect();
        numbered.sort_by_key(|&c| self.wish(c));
        for (i, cell) in at.into_iter().zip(numbered) {
            cells[i] = cell;
        }
        self.columns[column] = cells;
    }

    /// Whether two neighbours may change places.
    fn free(&self, above: usize, below: usize) -> bool {
        let (a, b) = (self.wish(above), self.wish(below));
        a.0 == b.0 && (a.1.is_none() || b.1.is_none())
    }

    /// Sorts a column by the average height of what its cells are joined to on one side.
    fn sort(&mut self, column: usize, side: Side) {
        let place = self.ranks();
        let old = self.columns[column].clone();
        let mut keyed: Vec<(i64, usize)> = Vec::new();
        for (i, &cell) in old.iter().enumerate() {
            let mut sum = 0;
            let mut n = 0;
            for &piece in &self.at[cell] {
                let (own, other) = self.other(piece, cell);
                if own.side == side && self.cells[other.cell].column != column {
                    sum += self.rank(&place, other);
                    n += 1;
                }
            }
            // without a neighbour there it stays about where it is
            keyed.push((if n == 0 { (i as i64) << 16 } else { sum / n }, cell));
        }
        keyed.sort_by_key(|(key, _)| *key);
        self.columns[column] = keyed.into_iter().map(|(_, cell)| cell).collect();
        self.obey(column);
    }

    fn ranks(&self) -> Vec<i64> {
        let mut place = vec![0; self.cells.len()];
        for column in &self.columns {
            for (i, &cell) in column.iter().enumerate() {
                place[cell] = i as i64;
            }
        }
        place
    }

    /// The place of a tip in its column: the number of the cell, then the height in it.
    fn rank(&self, place: &[i64], tip: Tip) -> i64 {
        let h = i64::from(self.cells[tip.cell].h.max(1));
        let middle = i64::from(tip.span.0 + tip.span.1) / 2;
        // cells that take pipes anywhere sort them by the other end
        let within = if tip.span.0 == tip.span.1 {
            middle * 0xFFFF / h
        } else {
            0x7FFF
        };
        (place[tip.cell] << 16) + within.clamp(0, 0xFFFF)
    }

    fn crossings(&self) -> usize {
        let place = self.ranks();
        (0..=self.columns.len())
            .map(|gap| self.crossings_in(gap, &place))
            .sum()
    }

    fn crossings_in(&self, gap: usize, place: &[i64]) -> usize {
        let mut across = Vec::new();
        let mut around = Vec::new();
        for piece in self.pieces.iter().filter(|p| p.gap == gap) {
            let (a, b) = (self.rank(place, piece.from), self.rank(place, piece.to));
            // a piece that turns back has both ends on the same side of the gap
            if piece.from.side == piece.to.side {
                around.push((piece.from.side, a.min(b), a.max(b)));
            } else if piece.from.side == Side::Right {
                across.push((a, b));
            } else {
                across.push((b, a));
            }
        }
        let mut sum = 0;
        for (i, (a, b)) in across.iter().enumerate() {
            sum += across[i + 1..]
                .iter()
                .filter(|(c, d)| (a < c && b > d) || (a > c && b < d))
                .count();
            // the right side of a box is the left side of the gap
            sum += around
                .iter()
                .map(|(side, low, high)| (if *side == Side::Right { a } else { b }, low, high))
                .filter(|(end, low, high)| low < end && end < high)
                .count();
        }
        sum
    }

    /// Exchanges neighbours in a column as long as that saves crossings.
    fn swap(&mut self) {
        for _ in 0..4 {
            let mut better = false;
            for column in 0..self.columns.len() {
                for i in 1..self.columns[column].len() {
                    let pair = (self.columns[column][i - 1], self.columns[column][i]);
                    if !self.free(pair.0, pair.1) {
                        continue;
                    }
                    let count = |sheet: &Sheet| {
                        let place = sheet.ranks();
                        sheet.crossings_in(column, &place) + sheet.crossings_in(column + 1, &place)
                    };
                    let before = count(self);
                    if before == 0 {
                        break;
                    }
                    self.columns[column].swap(i - 1, i);
                    if count(self) < before {
                        better = true;
                    } else {
                        self.columns[column].swap(i - 1, i);
                    }
                }
            }
            if !better {
                break;
            }
        }
    }

    /// Gives every cell its height on the sheet so that pipes are as straight as possible.
    fn settle(&mut self) {
        for column in self.columns.clone() {
            let mut y = 0;
            for (i, &cell) in column.iter().enumerate() {
                if i > 0 {
                    y += self.space(column[i - 1], cell);
                }
                self.cells[cell].y = y;
                y += self.cells[cell].h;
            }
        }
        let count = self.columns.len();
        for round in 0..24 {
            let before: Vec<i32> = self.cells.iter().map(|c| c.y).collect();
            // first looking back only, so that a whole line can move; then in both directions
            let looks = match round {
                0 | 2 => Some(Side::Left),
                1 | 3 => Some(Side::Right),
                _ => None,
            };
            for step in 0..count {
                let column = if round % 2 == 0 {
                    step
                } else {
                    count - 1 - step
                };
                self.straighten(column, looks);
            }
            if round > 3 && self.cells.iter().map(|c| c.y).eq(before) {
                break;
            }
        }
        let top = self.cells.iter().map(|c| c.y).min().unwrap_or(0);
        for cell in &mut self.cells {
            cell.y -= top;
        }
    }

    fn space(&self, above: usize, below: usize) -> i32 {
        let pass = |c: usize| self.cells[c].node.is_none();
        if pass(above) || pass(below) {
            PASS_SPACE
        } else {
            SPACE
        }
    }

    /// Moves the cells of a column to where the sum of all height differences to their
    /// neighbours is least, in their order and without overlap. This is exact: boxes that push
    /// against each other move as one, and one block's best place is a median.
    fn straighten(&mut self, column: usize, looks: Option<Side>) {
        struct Block {
            cells: Vec<usize>,
            /// The places of the cells relative to the first.
            offsets: Vec<i32>,
            /// Where the slope of the cost changes, and by how much.
            bends: Vec<(i32, i32)>,
            /// Sum and number of the places the cells would like for the first of them.
            wish: (i64, i64),
            y: i32,
        }
        fn best(bends: &mut [(i32, i32)], wish: i32) -> i32 {
            bends.sort_unstable();
            let whole: i32 = bends.iter().map(|b| b.1).sum();
            let mut sum = 0;
            for (i, (y, weight)) in bends.iter().enumerate() {
                sum += weight;
                if sum * 2 == whole {
                    // anything up to the next bend is equally good
                    let next = bends.get(i + 1).map_or(*y, |b| b.0);
                    return wish.clamp(*y, next);
                }
                if sum * 2 > whole {
                    return *y;
                }
            }
            wish
        }
        /// Pipes to a tank or header can be straight at many places, so the middle looks best;
        /// between single ports it is better to have one of them straight.
        fn middle_counts(span: Span) -> bool {
            span.0 < span.1
        }
        let mut blocks: Vec<Block> = Vec::new();
        for &cell in &self.columns[column] {
            let now = self.cells[cell].y;
            let mut bends = Vec::new();
            let mut wishes = (0, 0i64);
            for &piece in &self.at[cell] {
                let (own, other) = self.other(piece, cell);
                let there = &self.cells[other.cell];
                if there.column == column || looks.is_some_and(|side| side != own.side) {
                    continue;
                }
                let pass = |c: usize| usize::from(self.cells[c].node.is_none());
                let weight = [4, 8, 24][pass(cell) + pass(other.cell)];
                bends.push((there.y + other.span.0 - own.span.1, weight));
                bends.push((there.y + other.span.1 - own.span.0, weight));
                let middle = other.span.0 + other.span.1 - own.span.0 - own.span.1;
                if middle_counts(own.span) || middle_counts(other.span) {
                    wishes = (wishes.0 + i64::from(there.y + middle / 2), wishes.1 + 1);
                }
            }
            if looks.is_some() {
                bends.push((now, 1));
                bends.push((now, 1));
            }
            // among equally good places the one in the middle of what it is joined to
            let wish = |sum: (i64, i64), or: i32| sum.0.checked_div(sum.1).map_or(or, |y| y as i32);
            let y = best(&mut bends, wish(wishes, now));
            blocks.push(Block {
                cells: vec![cell],
                offsets: vec![0],
                bends,
                wish: wishes,
                y,
            });
            while blocks.len() > 1 {
                let above = &blocks[blocks.len() - 2];
                let below = &blocks[blocks.len() - 1];
                let (Some(&last), Some(&offset)) = (above.cells.last(), above.offsets.last())
                else {
                    break;
                };
                let reach = offset + self.cells[last].h + self.space(last, below.cells[0]);
                if above.y + reach <= below.y {
                    break;
                }
                let Some(below) = blocks.pop() else { break };
                let Some(above) = blocks.last_mut() else {
                    break;
                };
                above.cells.extend(below.cells);
                above
                    .offsets
                    .extend(below.offsets.iter().map(|o| o + reach));
                above
                    .bends
                    .extend(below.bends.iter().map(|(y, w)| (y - reach, *w)));
                let count = below.wish.1;
                above.wish.0 += below.wish.0 - i64::from(reach) * count;
                above.wish.1 += count;
                above.y = best(&mut above.bends, wish(above.wish, above.y));
            }
        }
        for block in blocks {
            for (cell, offset) in block.cells.iter().zip(block.offsets) {
                self.cells[*cell].y = block.y + offset;
            }
        }
    }

    /// The heights at which a piece leaves and arrives.
    fn heights(&self, piece: Piece) -> (i32, i32) {
        let reach = |tip: Tip| {
            let y = self.cells[tip.cell].y;
            (y + tip.span.0, y + tip.span.1)
        };
        let ((a, b), (c, d)) = (reach(piece.from), reach(piece.to));
        let (low, high) = (a.max(c), b.min(d));
        if low <= high {
            ((low + high) / 2, (low + high) / 2)
        } else if b < c {
            (b, c)
        } else {
            (a, d)
        }
    }

    fn finish(&self, nodes: &[Node], edges: &[Edge]) -> Drawing {
        let heights: Vec<(i32, i32)> = self.pieces.iter().map(|p| self.heights(*p)).collect();
        let count = self.columns.len();
        let mut gaps = Vec::new();
        for gap in 0..=count {
            let mut ends = Vec::new();
            for (i, piece) in self.pieces.iter().enumerate().filter(|(_, p)| p.gap == gap) {
                ends.push((i, *piece, heights[i]));
            }
            gaps.push(tracks(&ends));
        }
        // columns and gaps from left to right
        let (mut x, mut left, mut right, mut start) = (0, Vec::new(), Vec::new(), Vec::new());
        for (gap, tracks) in gaps.iter().enumerate() {
            start.push(x + MARGIN.0);
            let edge = gap == 0 || gap == count;
            x += match tracks.count {
                0 if edge => 0,
                0 => PLAIN_GAP,
                n => MARGIN.0 + MARGIN.1 + TRACK * (n as i32 - 1),
            };
            if let Some(cells) = self.columns.get(gap) {
                let widths = cells
                    .iter()
                    .filter_map(|c| self.cells[*c].node)
                    .map(|n| nodes[n].w);
                left.push(x);
                x += widths.max().unwrap_or(0);
                right.push(x);
            }
        }
        let mut drawing = Drawing {
            w: x,
            ..Drawing::default()
        };
        for (i, node) in nodes.iter().enumerate() {
            let cell = &self.cells[i];
            let (from, to) = (left[cell.column], right[cell.column]);
            let x = match node.edge {
                Some(Side::Left) => 0,
                Some(Side::Right) => x - node.w,
                None => from + (to - from - node.w) / 2,
            };
            drawing.places.push((x, cell.y));
        }
        for (edge, way) in edges.iter().zip(&self.ways) {
            let mut points = Vec::new();
            let node = &nodes[edge.from];
            let first = way.first().map_or(0, |p| heights[*p].0);
            points.push((drawing.places[edge.from].0 + node.w - node.inset.1, first));
            for &piece in way {
                let (a, b) = heights[piece];
                let gap = self.pieces[piece].gap;
                let x = |track: usize| start[gap] + TRACK * track as i32;
                match gaps[gap].of.get(&piece) {
                    None => {}
                    Some(Track::One(t)) => points.extend([(x(*t), a), (x(*t), b)]),
                    Some(Track::Two(t, row, u)) => {
                        points.extend([(x(*t), a), (x(*t), *row), (x(*u), *row), (x(*u), b)]);
                    }
                }
            }
            let last = way.last().map_or(0, |p| heights[*p].1);
            points.push((drawing.places[edge.to].0 + nodes[edge.to].inset.0, last));
            drawing.routes.push(simple(&points));
        }
        // what is in use, without the spare ends of growing nodes; pipes around the outside can
        // be higher or lower than all boxes
        let mut used: Vec<(i32, i32)> = Vec::new();
        for (i, node) in nodes.iter().enumerate() {
            let y = self.cells[i].y;
            let Some(head) = node.grows else {
                used.push((y, y + node.h));
                continue;
            };
            let starts = edges
                .iter()
                .zip(&drawing.routes)
                .filter(|(e, _)| e.from == i);
            let ends = edges.iter().zip(&drawing.routes).filter(|(e, _)| e.to == i);
            let ys = starts
                .filter_map(|(_, r)| r.first())
                .chain(ends.filter_map(|(_, r)| r.last()));
            let ys: Vec<i32> = ys.map(|p| p.1).collect();
            let (low, high) = (ys.iter().min(), ys.iter().max());
            used.push(match (low, high) {
                (Some(low), Some(high)) => (low - 3 - head, high + 3),
                _ => (y, y + node.h),
            });
        }
        used.extend(drawing.routes.iter().flatten().map(|p| (p.1, p.1)));
        let low = used.iter().map(|u| u.0).min().unwrap_or(0);
        let high = used.iter().map(|u| u.1).max().unwrap_or(0);
        for y in drawing
            .places
            .iter_mut()
            .chain(drawing.routes.iter_mut().flatten())
            .map(|p| &mut p.1)
        {
            *y -= low;
        }
        drawing.h = high - low;
        drawing
    }
}

/// Removes points on a straight line.
pub fn simple(points: &[Point]) -> Vec<Point> {
    let mut out: Vec<Point> = Vec::new();
    for &point in points {
        if out.last() == Some(&point) {
            continue;
        }
        if let [.., a, b] = out[..]
            && ((a.0 == b.0 && b.0 == point.0) || (a.1 == b.1 && b.1 == point.1))
        {
            out.pop();
        }
        out.push(point);
    }
    out
}

#[derive(Clone, Copy, Debug)]
enum Track {
    One(usize),
    /// Two tracks and the free row between them.
    Two(usize, i32, usize),
}

#[derive(Default)]
struct Tracks {
    count: usize,
    /// Pieces that go straight have none.
    of: HashMap<usize, Track>,
}

/// Pieces that share an upright line, with the heights of their ends on both sides of the gap.
#[derive(Clone, Debug, Default)]
struct Net {
    left: Vec<i32>,
    right: Vec<i32>,
    /// The row on which a divided net changes from one line to the other. Only it uses the row.
    row: Option<i32>,
}

impl Net {
    fn reach(&self) -> (i32, i32) {
        let ys = || self.left.iter().chain(&self.right).copied();
        (ys().min().unwrap_or(0), ys().max().unwrap_or(0))
    }

    /// What it costs when this one stands left of the other: a crossing 1, two pipes on top of
    /// each other so much that it never pays.
    fn before(&self, other: &Net) -> usize {
        let ((a, b), (c, d)) = (self.reach(), other.reach());
        let crossed = |ys: &[i32], low, high| ys.iter().filter(|y| low < **y && **y < high).count();
        let covers = |y: &&i32| other.left.contains(y) && self.row != Some(**y);
        let covered = self.right.iter().filter(covers).count();
        crossed(&self.right, c, d) + crossed(&other.left, a, b) + COVERED * covered
    }
}

const COVERED: usize = 100_000;

/// Gives the pieces of a gap their upright tracks from left to right.
fn tracks(pieces: &[(usize, Piece, (i32, i32))]) -> Tracks {
    // the right side of a box is on the left of the gap
    type Port = (Side, i32);
    let ports = |(_, piece, (a, b)): &(usize, Piece, (i32, i32))| -> (Port, Port) {
        ((piece.from.side, *a), (piece.to.side, *b))
    };
    let mut starts: HashMap<Port, usize> = HashMap::new();
    for piece in pieces {
        *starts.entry(ports(piece).0).or_default() += 1;
    }
    // pipes from one place share a line; else pipes to one place do
    let mut nets: BTreeMap<(bool, Port), (Net, Vec<usize>)> = BTreeMap::new();
    for piece in pieces {
        let (from, to) = ports(piece);
        let key = if starts[&from] > 1 {
            (true, from)
        } else {
            (false, to)
        };
        let (net, members) = nets.entry(key).or_default();
        for (side, y) in [from, to] {
            let ys = if side == Side::Right {
                &mut net.left
            } else {
                &mut net.right
            };
            if !ys.contains(&y) {
                ys.push(y);
            }
        }
        members.push(piece.0);
    }
    let mut nets: Vec<(Net, Vec<usize>)> = nets.into_values().collect();
    // a net at one height goes straight across
    nets.retain(|(net, _)| net.reach().0 != net.reach().1);
    let mut used: HashSet<i32> = HashSet::new();
    for (_, piece, (a, b)) in pieces {
        let _ = piece;
        used.extend([*a, *b]);
    }
    let mut lines: Vec<Net> = nets.iter().map(|(net, _)| net.clone()).collect();
    // for each net: the line it starts on, and the row and line it changes to
    let mut second: Vec<Option<(i32, usize)>> = vec![None; nets.len()];
    let mut order = arrange(&lines);
    // two nets that each want to be left of the other: one of them changes the line half way
    while let Some(net) = stuck(&lines, &order, &second) {
        let (low, high) = lines[net].reach();
        let middle = (low + high) / 2;
        let row = (0..)
            .flat_map(|d| [middle + d, middle - d])
            .find(|y| !used.contains(y));
        let Some(row) = row else { break };
        used.insert(row);
        let right = std::mem::replace(&mut lines[net].right, vec![row]);
        lines[net].row = Some(row);
        second[net] = Some((row, lines.len()));
        lines.push(Net {
            left: vec![row],
            right,
            row: Some(row),
        });
        order = arrange(&lines);
    }
    let mut place = vec![0; lines.len()];
    for (i, &line) in order.iter().enumerate() {
        place[line] = i;
    }
    let mut out = Tracks {
        count: lines.len(),
        of: HashMap::new(),
    };
    let known: HashMap<usize, (Port, Port)> = pieces.iter().map(|p| (p.0, ports(p))).collect();
    for (net, (_, members)) in nets.iter().enumerate() {
        for &member in members {
            let (from, to) = known[&member];
            let track = match second[net] {
                None => Track::One(place[net]),
                Some((row, other)) => match (from.0, to.0) {
                    (Side::Right, Side::Left) => Track::Two(place[net], row, place[other]),
                    (Side::Left, Side::Right) => Track::Two(place[other], row, place[net]),
                    (Side::Right, Side::Right) => Track::One(place[net]),
                    (Side::Left, Side::Left) => Track::One(place[other]),
                },
            };
            out.of.insert(member, track);
        }
    }
    out
}

/// The order of the lines with the least cost that moving single lines can find.
fn arrange(lines: &[Net]) -> Vec<usize> {
    let n = lines.len();
    let cost: Vec<Vec<usize>> = lines
        .iter()
        .map(|a| lines.iter().map(|b| a.before(b)).collect())
        .collect();
    // start with an order in which nothing is covered, if there is one: always take a line that
    // covers none of the remaining ones. Moving single lines never makes that worse.
    let mut rest: Vec<usize> = (0..n).collect();
    rest.sort_by_key(|&i| (lines[i].reach(), i));
    let covers = |a: usize, b: usize| usize::from(cost[a][b] >= COVERED);
    let mut covered: Vec<usize> = (0..n)
        .map(|a| (0..n).filter(|b| *b != a).map(|b| covers(a, b)).sum())
        .collect();
    let mut order: Vec<usize> = Vec::new();
    while let Some(at) = (0..rest.len()).min_by_key(|&i| (covered[rest[i]], i)) {
        let line = rest.remove(at);
        for &other in &rest {
            covered[other] -= covers(other, line);
        }
        order.push(line);
    }
    for _ in 0..n.max(4) {
        let mut better = false;
        for line in 0..n {
            let Some(now) = order.iter().position(|o| *o == line) else {
                continue;
            };
            order.remove(now);
            // the cost at the far left, then the change at each place further right
            let mut sum: usize = order.iter().map(|&o| cost[line][o]).sum();
            let mut sums = vec![sum];
            for &o in &order {
                sum = sum - cost[line][o] + cost[o][line];
                sums.push(sum);
            }
            let least = (0..n)
                .min_by_key(|&i| (sums[i], i.abs_diff(now)))
                .unwrap_or(now);
            better |= sums[least] < sums[now];
            order.insert(least, line);
        }
        if !better {
            break;
        }
    }
    order
}

/// A net that lies on another in this order and has not been divided yet.
fn stuck(lines: &[Net], order: &[usize], second: &[Option<(i32, usize)>]) -> Option<usize> {
    let whole = |i: usize| second.get(i).is_some_and(Option::is_none);
    for (i, &a) in order.iter().enumerate() {
        for &b in &order[i + 1..] {
            if lines[a].before(&lines[b]) >= COVERED {
                // either way one of the two is free after it is divided
                if whole(b) {
                    return Some(b);
                }
                if whole(a) {
                    return Some(a);
                }
            }
        }
    }
    None
}
