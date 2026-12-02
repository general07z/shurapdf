//! The export stage: how faithfully Export to Word turns a PDF made by Microsoft Word back into a
//! Word document. Word's PDF of each document is exported to `.docx` by the engine, Word converts
//! that `.docx` to PDF again, and the two PDFs are compared page by page with the documents stage's
//! score ([`super::score`]), with their page counts and their letters. Both PDFs are Word's, laid out
//! with the machine's own fonts (Dubai, Aptos, Simplified Arabic…), so what differs is the export.
//!
//! A synthetic document keeps its exported `.docx`, Word's PDF of it and a picture per page
//! (original | round trip | difference) in `OUT_DIR/<name>/export/`. A real document (`private-…`)
//! gets its numbers only.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use pdfcraft_engine::Session;
use pdfcraft_engine::compare::OfficeFormat;

/// One document's round trip.
#[derive(Default)]
pub struct Outcome {
    pub name: String,
    /// Pages of Word's PDF of the document, and of Word's PDF of its export.
    pub pages: (usize, usize),
    /// Each page's score (the shorter document's pages).
    pub scores: Vec<f64>,
    /// Letters and digits in the original missing from the round trip, and in the round trip not in
    /// the original.
    pub lost: usize,
    pub extra: usize,
    pub error: Option<String>,
}

/// The letters and digits of a PDF's text, counted, as the export reads them.
fn letters(pdf: &[u8]) -> Result<HashMap<char, usize>, String> {
    let mut session = Session::new();
    let id = session.open("letters.pdf", None, Arc::new(pdf.to_vec()), None).map_err(|e| format!("open: {e:?}"))?;
    let doc = session.get(id).ok_or("open: no document")?;
    let mut count = HashMap::new();
    for page in doc.export_pages() {
        for c in page.blocks.iter().flat_map(|b| b.text.chars()).filter(|c| c.is_alphanumeric()) {
            *count.entry(c).or_insert(0usize) += 1;
        }
    }
    Ok(count)
}

/// Export Word's PDF `word` of document `name` and convert the result with the reference engine.
pub fn run(name: &str, word: &[u8], out: Option<&Path>) -> Outcome {
    let mut outcome = Outcome { name: name.to_owned(), ..Outcome::default() };
    let result = (|| -> Result<(), String> {
        let mut session = Session::new();
        let id = session.open(format!("{name}.pdf"), None, Arc::new(word.to_vec()), None).map_err(|e| format!("open: {e:?}"))?;
        let docx = session.get(id).ok_or("open: no document")?.export_office(OfficeFormat::Docx);
        if docx.is_empty() {
            return Err("export: empty".into());
        }
        let back = super::convert(&docx, super::reference()).map_err(|e| format!("Microsoft Word, exported file: {e}"))?;
        let (a, b) = (super::render(word)?, super::render(&back)?);
        outcome.pages = (a.len(), b.len());
        outcome.scores = a.iter().zip(&b).map(|(x, y)| super::score(x, y)).collect();
        let (before, after) = (letters(word)?, letters(&back)?);
        outcome.lost = before.iter().map(|(c, n)| n.saturating_sub(after.get(c).copied().unwrap_or(0))).sum();
        outcome.extra = after.iter().map(|(c, n)| n.saturating_sub(before.get(c).copied().unwrap_or(0))).sum();
        if let Some(dir) = out {
            let dir = dir.join("export");
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            std::fs::write(dir.join("exported.docx"), &docx).map_err(|e| e.to_string())?;
            std::fs::write(dir.join("round-trip.pdf"), &back).map_err(|e| e.to_string())?;
            for (i, (x, y)) in a.iter().zip(&b).enumerate() {
                super::picture(x, y, &dir.join(format!("page-{:02}.png", i + 1)))?;
            }
        }
        Ok(())
    })();
    outcome.error = result.err();
    outcome
}

/// The round trip of every document that Word converted, when the stage is `wanted`: a synthetic
/// one keeps its files in `out/<name>/export/`, a real one (`private-…`) its numbers only.
pub fn all(rows: &[super::Row], out: &Path, wanted: bool) -> Vec<Outcome> {
    if !wanted {
        return Vec::new();
    }
    rows.iter()
        .filter_map(|r| {
            let keep = (!r.name.starts_with("private-")).then(|| out.join(&r.name));
            Some(run(&r.name, r.word.as_deref()?, keep.as_deref()))
        })
        .collect()
}

/// The stage's table, in the summary; nothing when the stage did not run.
pub fn table(outcomes: &[Outcome]) -> String {
    if outcomes.is_empty() {
        return String::new();
    }
    let mut md = String::from(
        "\n### Export to Word: Word's PDF → export → Word → PDF\n\n| Document | Pages (original / round trip) | Average | Lowest page | Letters lost / extra | Per page |\n|---|---|---|---|---|---|\n",
    );
    for o in outcomes {
        if let Some(e) = &o.error {
            md.push_str(&format!("| {} | – | – | – | – | error: {} |\n", o.name, e.replace('|', "/")));
            continue;
        }
        let avg = if o.scores.is_empty() { 0.0 } else { o.scores.iter().sum::<f64>() / o.scores.len() as f64 };
        let (low_i, low) = o.scores.iter().copied().enumerate().fold((0, 1.0f64), |m, (i, s)| if s < m.1 { (i, s) } else { m });
        let pages: Vec<String> = o.scores.iter().map(|s| format!("{:.0}", s * 100.0)).collect();
        let mark = if o.pages.0 == o.pages.1 { "" } else { " ⚠" };
        md.push_str(&format!(
            "| {} | {} / {}{mark} | {:.1}% | {:.1}% (p. {}) | {} / {} | {} |\n",
            o.name,
            o.pages.0,
            o.pages.1,
            avg * 100.0,
            low * 100.0,
            low_i + 1,
            o.lost,
            o.extra,
            pages.join(" ")
        ));
    }
    md
}
