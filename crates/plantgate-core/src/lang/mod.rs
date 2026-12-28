// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! The `.plant` language (docs/LANGUAGE.md): text → AST → model.

pub mod ast;
mod check;
mod codes;
mod diagnostic;
mod files;
mod lexer;
mod parser;
pub mod requirement;
mod resolve;
mod review;
pub mod scenario;

pub use codes::{CODES, Code, explain};
pub use diagnostic::{Diagnostic, Severity, Span, nearest};
pub use files::Files;
pub use resolve::Origins;
pub use review::review;

use crate::model::Plant;

/// What a set of files says.
#[derive(Debug)]
pub struct Outcome {
    /// `None` when there is an error.
    pub plant: Option<Plant>,
    /// Where the elements of the plant were written.
    pub origins: Origins,
    /// Sorted by position.
    pub diagnostics: Vec<Diagnostic>,
}

/// Parses, resolves and checks. Names are resolved only when the syntax is clean and checks run
/// only when every name is known, so that one mistake does not cause a trail of others.
pub fn compile(files: &Files) -> Outcome {
    let (statements, mut diagnostics) = parser::parse(files);
    let mut plant = None;
    let mut origins = Origins::default();
    if !has_errors(&diagnostics) {
        let resolved = resolve::resolve(&statements);
        diagnostics.extend(resolved.diagnostics);
        if !has_errors(&diagnostics) {
            check::check(&resolved.plant, &resolved.origins, &mut diagnostics);
        }
        plant = Some(resolved.plant);
        origins = resolved.origins;
    }
    if has_errors(&diagnostics) {
        plant = None;
    }
    diagnostics.sort_by(|a, b| (a.span, a.code).cmp(&(b.span, b.code)));
    Outcome {
        plant,
        origins,
        diagnostics: merge(diagnostics),
    }
}

/// One place can be wrong in every instance of a template; say it once.
fn merge(diagnostics: Vec<Diagnostic>) -> Vec<Diagnostic> {
    let mut out: Vec<(Diagnostic, usize)> = Vec::new();
    for next in diagnostics {
        match out.last_mut() {
            Some((last, more)) if (last.span, last.code) == (next.span, next.code) => {
                // the same words are the same mistake seen twice, not one more
                *more += usize::from(last.message != next.message);
            }
            _ => out.push((next, 0)),
        }
    }
    out.into_iter()
        .map(|(mut diagnostic, more)| {
            if more > 0 {
                diagnostic.message += &format!(" (and {more} more from this line)");
            }
            diagnostic
        })
        .collect()
}

pub(crate) fn has_errors(diagnostics: &[Diagnostic]) -> bool {
    diagnostics.iter().any(|d| d.severity == Severity::Error)
}
