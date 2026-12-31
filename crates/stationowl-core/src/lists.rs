// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Tag and alarm lists derived from the model, as tables or CSV.

use crate::model::{Id, Plant, Point, Source, Tag};
use std::collections::HashMap;

/// A header and its rows; every row has a cell for every column.
#[derive(Clone, Debug, PartialEq)]
pub struct Table {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<String>>,
}

pub fn names(columns: &[&str]) -> Vec<String> {
    columns.iter().map(|c| c.to_string()).collect()
}

pub fn tags(plant: &Plant) -> Table {
    let sources: HashMap<&Id, &Source> = plant.sources.iter().map(|s| (&s.tag, s)).collect();
    let row = |tag: &Tag| {
        let (kind, unit, range) = match tag {
            Tag::Measure(m) => (
                m.quantity.to_string(),
                m.unit.to_string(),
                m.range
                    .map_or(String::new(), |(low, high)| format!("{low}..{high}")),
            ),
            Tag::State(s) => ("state".to_string(), String::new(), s.values.join("|")),
        };
        let source = sources.get(tag.id()).map_or(String::new(), |s| {
            let device = format!("{} {}", s.kind, s.device);
            match &s.point {
                Point::Register(r) => {
                    let (address, encoding) = (r.address.place(), r.encoding());
                    format!("{device}/{} {address} {encoding}", r.station)
                }
                Point::Topic(t) => format!("{device} {}", t.place()),
            }
        });
        let (id, owner) = (tag.id().to_string(), tag.owner().to_string());
        vec![
            id,
            kind,
            unit,
            range,
            owner,
            tag.label().to_string(),
            source,
        ]
    };
    Table {
        columns: names(&["tag", "type", "unit", "range", "owner", "label", "source"]),
        rows: plant.tags.iter().map(row).collect(),
    }
}

pub fn alarms(plant: &Plant) -> Table {
    let number = |n: Option<f64>| n.map_or(String::new(), |n| n.to_string());
    let rows = plant.alarms.iter().map(|a| {
        vec![
            a.id.to_string(),
            a.priority.to_string(),
            format!("{} {}", a.op, a.limit),
            number(a.delay),
            number(a.deadband),
            a.text.clone(),
        ]
    });
    Table {
        columns: names(&[
            "alarm",
            "priority",
            "condition",
            "delay_s",
            "deadband",
            "text",
        ]),
        rows: rows.collect(),
    }
}

/// What can be commanded: where it is written, which state shows it and what it needs.
pub fn commands(plant: &Plant) -> Table {
    let rows = plant.commands.iter().map(|c| {
        let shown = plant.effect_of(c).map_or(String::new(), |effect| {
            let values = effect.values.iter().map(|i| &*effect.state.values[*i]);
            format!(
                "{} {}",
                effect.state.id,
                values.collect::<Vec<_>>().join("|")
            )
        });
        let needs = plant.conditions_of(c).map(|c| c.needs());
        vec![
            c.equipment.to_string(),
            c.order.to_string(),
            c.place(),
            shown,
            needs.collect::<Vec<_>>().join("; "),
        ]
    });
    Table {
        columns: names(&["equipment", "command", "writes", "shown_by", "needs"]),
        rows: rows.collect(),
    }
}

impl Table {
    /// RFC 4180: quoted where needed, one header line. Lines end with `\n`.
    pub fn to_csv(&self) -> String {
        let mut out = self.columns.join(",");
        out.push('\n');
        for row in &self.rows {
            let cells: Vec<String> = row.iter().map(|c| csv_cell(c)).collect();
            out.push_str(&cells.join(","));
            out.push('\n');
        }
        out
    }

    /// Aligned columns; at most `limit` rows and a line saying how many are left out.
    /// Columns that are empty in every row are not shown.
    pub fn to_text(&self, limit: usize) -> String {
        let shown = &self.rows[..self.rows.len().min(limit)];
        let columns: Vec<(usize, usize)> = (0..self.columns.len())
            .filter_map(|i| {
                let widest = shown.iter().map(|r| r[i].chars().count()).max()?;
                (widest > 0).then(|| (i, widest.max(self.columns[i].len())))
            })
            .collect();
        let line = |cell: &dyn Fn(usize) -> String| {
            let mut line = String::new();
            for (i, width) in &columns {
                line.push_str(&format!("{:width$}  ", cell(*i)));
            }
            line.truncate(line.trim_end().len());
            line.push('\n');
            line
        };
        if shown.is_empty() {
            return "none\n".to_string();
        }
        let mut out = line(&|i| self.columns[i].clone());
        for row in shown {
            out.push_str(&line(&|i| row[i].clone()));
        }
        if self.rows.len() > shown.len() {
            let more = self.rows.len() - shown.len();
            out.push_str(&format!("… {more} more (--all)\n"));
        }
        out
    }
}

fn csv_cell(cell: &str) -> String {
    if cell.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", cell.replace('"', "\"\""))
    } else {
        cell.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table() -> Table {
        let row = |a: &str, b: &str| vec![a.to_string(), b.to_string(), String::new()];
        Table {
            columns: names(&["a", "b", "c"]),
            rows: vec![row("1", "x, y"), row("22", "ğ")],
        }
    }

    #[test]
    fn csv_quotes_what_needs_it() {
        assert_eq!(table().to_csv(), "a,b,c\n1,\"x, y\",\n22,ğ,\n");
        assert_eq!(csv_cell("say \"hi\""), "\"say \"\"hi\"\"\"");
    }

    #[test]
    fn text_is_aligned_and_cut() {
        assert_eq!(table().to_text(9), "a   b\n1   x, y\n22  ğ\n");
        assert!(table().to_text(1).ends_with("… 1 more (--all)\n"));
    }
}
