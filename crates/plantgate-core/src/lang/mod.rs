// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! The `.plant` language (docs/LANGUAGE.md): text → AST → model.

pub mod ast;
mod diagnostic;
mod files;
mod lexer;
mod parser;
mod resolve;

pub use diagnostic::{Diagnostic, Severity, Span, nearest};
pub use files::Files;

use crate::model::Plant;

/// What a set of files says.
#[derive(Debug)]
pub struct Outcome {
    /// `None` when there is an error.
    pub plant: Option<Plant>,
    /// Sorted by position.
    pub diagnostics: Vec<Diagnostic>,
}

/// Parses and resolves. Names are resolved only when the syntax is clean, so that one mistake
/// does not cause a trail of others.
pub fn compile(files: &Files) -> Outcome {
    let (statements, mut diagnostics) = parser::parse(files);
    let mut plant = None;
    if !has_errors(&diagnostics) {
        let (resolved, found) = resolve::resolve(&statements);
        diagnostics.extend(found);
        plant = Some(resolved);
    }
    if has_errors(&diagnostics) {
        plant = None;
    }
    diagnostics.sort_by(|a, b| (a.span, a.code, &a.message).cmp(&(b.span, b.code, &b.message)));
    Outcome { plant, diagnostics }
}

fn has_errors(diagnostics: &[Diagnostic]) -> bool {
    diagnostics.iter().any(|d| d.severity == Severity::Error)
}
