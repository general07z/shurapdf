use std::collections::HashMap;

/// A paragraph of a page.
#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    pub text: String,
    /// [x0, y0, x1, y1] on the displayed page in points (y up).
    pub rect: [f64; 4],
    /// Font size in points.
    pub size: f64,
    pub bold: bool,
    pub italic: bool,
    /// Text fill colour as sRGB components in 0..=1 (black when unknown).
    pub color: [f64; 3],
    /// Counterclockwise baseline angle in user space (degrees).
    pub rotation: f64,
    /// Whether the source had a word space just before (`[0]`) and just after (`[1]`) `text`,
    /// which `text` leaves out. A block that continues this one on its line is a run of the same
    /// paragraph, and these say whether a space separates them (#4158).
    pub space_around: [bool; 2],
    /// The font family the text is set in (`Simplified Arabic` for a subset `/BaseFont` such as
    /// `ABCDEF+SimplifiedArabic`); empty when the PDF names none. Office formats name it on the
    /// text so the reader's copy of the font draws it, not their default font.
    pub font: String,
    /// The distance between the baselines of the block's rows in points: its line spacing; 0 for
    /// one row, or when the rows are too uneven to say.
    pub line_pitch: f64,
}

/// The line spacing of a paragraph whose rows fill `rows` (points, y up): the median distance
/// between the bottoms of neighbouring rows, top to bottom; boxes on one row (within a third of
/// `size`) count once. 0 for one row, and when it is not between half and four times the text
/// `size` (rows set apart by a gap, or overlapping).
pub fn line_pitch(rows: &[[f64; 4]], size: f64) -> f64 {
    if !(size.is_finite() && size > 0.0) {
        return 0.0;
    }
    let mut bottoms: Vec<f64> = rows.iter().map(|r| r[1]).filter(|y| y.is_finite()).collect();
    bottoms.sort_by(|a, b| b.total_cmp(a));
    bottoms.dedup_by(|b, a| (*a - *b).abs() < size / 3.0);
    let mut steps: Vec<f64> = bottoms.windows(2).map(|w| w[0] - w[1]).collect();
    steps.sort_by(f64::total_cmp);
    let Some(&pitch) = steps.get(steps.len() / 2) else { return 0.0 };
    if (size * 0.5..=size * 4.0).contains(&pitch) { pitch } else { 0.0 }
}

/// An image of a page.
#[derive(Clone, Debug, PartialEq)]
pub struct Image {
    /// "png" or "jpg".
    pub ext: &'static str,
    /// Shared: a picture drawn in many places is held once.
    pub bytes: std::sync::Arc<[u8]>,
    pub rect: [f64; 4],
    /// Width and height before rotation, in points.
    pub size: [f64; 2],
    /// Counterclockwise rotation in user space (degrees).
    pub rotation: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Page {
    pub width: f64,
    pub height: f64,
    pub blocks: Vec<Block>,
    pub images: Vec<Image>,
    /// The colour the whole page is painted before its content (a page background), as sRGB
    /// components in 0..=1; `None` for a page with no background of its own.
    pub background: Option<[f64; 3]>,
    /// The ruled lines the page draws (horizontal and vertical strokes, thin filled bars), each
    /// as its box [x0, y0, x1, y1] on the displayed page in points (y up).
    pub rules: Vec<[f64; 4]>,
}

/// One cell of a detected table. `span` is how many grid columns the cell covers (a header
/// row that stretches over sub-columns).
#[derive(Clone, Debug, PartialEq)]
pub struct Cell {
    pub text: String,
    pub size: f64,
    pub bold: bool,
    pub italic: bool,
    /// Text fill colour as sRGB components in 0..=1.
    pub color: [f64; 3],
    /// The cell's font family, as [`Block::font`].
    pub font: String,
    /// The text sits in the middle of its cell (a header, a number column), clear of both sides.
    pub centred: bool,
    /// Points between the top of the cell's row and its text: a block that starts a row below
    /// the others beside it (0 for most cells).
    pub before: f64,
    pub span: usize,
    /// A cell merged with the ones below it, as a word processor merges cells down a column:
    /// `Some(true)` starts the merge (this cell holds the text), `Some(false)` continues it (an empty
    /// cell under it); `None` for a cell of one row.
    pub vmerge: Option<bool>,
}

/// A table detected from the page's text layout: rows of cells, and the left edge of each
/// grid column (user space, y up) so the writers can size the columns.
#[derive(Clone, Debug, PartialEq)]
pub struct Table {
    pub rect: [f64; 4],
    pub cols: Vec<f64>,
    pub rows: Vec<Vec<Cell>>,
    /// `Some` when the page's ruled lines separate every pair of neighbouring cells, so the
    /// writers draw the inside borders; it holds which outer edges (top, left, bottom, right) the
    /// lines also draw, as only those get a border.
    pub ruled: Option<[bool; 4]>,
    /// A right-to-left table (Arabic, Hebrew): its columns were found by the right edges of their
    /// text, and it reads from the right. `cols` and every row stay in page order, left to right,
    /// for the formats that place cells as drawn; Word writes it right to left (`bidiVisual`).
    pub rtl: bool,
    /// The height of each row on the page (points), for the formats that keep it as a row's least
    /// height; empty when the rows take their text's height.
    pub heights: Vec<f64>,
}

/// What goes into the output, in order.
pub(crate) enum Item<'a> {
    /// A paragraph's runs (at least one) and its heading level.
    Para(Vec<Run<'a>>, u8),
    /// Owned: tables are detected per page inside [`items`], so they cannot borrow.
    Table(Table),
    Img(&'a Image),
    PageBreak,
}

#[cfg(test)]
thread_local! {
    /// Entries read to find a font size's or a colour's slot, for the tests that keep it constant.
    pub(crate) static LOOKUP_STEPS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Counts `n` entries read by a lookup (tests only).
#[inline]
pub(crate) fn count_lookup_steps(_n: usize) {
    #[cfg(test)]
    LOOKUP_STEPS.with(|c| c.set(c.get().saturating_add(_n)));
}

/// The body text size: the size most of the document's characters are set in.
pub(crate) fn body_size(pages: &[Page]) -> f64 {
    // Sizes in first-seen order (which breaks ties), and where each one is in it.
    let mut by: Vec<(i64, usize)> = Vec::new();
    let mut slot: HashMap<i64, usize> = HashMap::new();
    for b in pages.iter().flat_map(|p| &p.blocks) {
        let k = (b.size * 2.0).round() as i64;
        count_lookup_steps(1);
        let i = *slot.entry(k).or_insert_with(|| {
            by.push((k, 0));
            by.len() - 1
        });
        if let Some(e) = by.get_mut(i) {
            e.1 = e.1.saturating_add(b.text.len());
        }
    }
    by.into_iter().max_by_key(|e| e.1).map_or(11.0, |e| e.0 as f64 / 2.0)
}

/// Heading level for a block: 1 for ≥ 1.6× the body size, 2 for ≥ 1.25×, 0 for body text.
fn level(b: &Block, body: f64) -> u8 {
    let short = b.text.len() < 200;
    if short && b.size >= body * 1.6 {
        1
    } else if short && (b.size >= body * 1.25 || (b.bold && b.size >= body && b.text.len() < 80 && !b.text.ends_with('.'))) {
        2
    } else {
        0
    }
}

/// How far two cell left edges may drift (points) and still be the same grid column.
const COL_TOL: f64 = 4.0;

/// More grid columns than this isn't a table. It is Word's limit: a .docx whose table has 64 or
/// more columns doesn't open. It also bounds a table's size: every row is materialized to all
/// its columns, so a hostile page laid out as a staircase of blocks would otherwise make
/// (blocks / 2)² cells.
pub(crate) const MAX_COLS: usize = 63;

/// Two blocks in a row this close (as a fraction of their font size) are one line of running
/// text that changed font or colour, such as a link inside a sentence, not two table cells.
const INLINE_GAP: f64 = 0.5;

/// How many blocks ending near a block's start are looked at to find the one it continues; a
/// page laid out so that many end at the same place stays quick.
const CONTINUATION_PROBE: usize = 64;

/// How far (as a fraction of the font size) the block before may end past where a block starts
/// and still be the one it continues: a slanted italic's box leans into the next word by about a
/// quarter of its size.
const OVERHANG: f64 = 0.3;

/// [`OVERHANG`] in points for a block of `size`: at least a point (rounding), at most six.
fn overhang(size: f64) -> f64 {
    if size.is_finite() { (OVERHANG * size).clamp(1.0, 6.0) } else { 1.0 }
}

/// Per block, whether it continues another on the same line: it starts where that one ends (up to
/// [`INLINE_GAP`] later, or up to [`overhang`] earlier, as a slanted italic leans into the word
/// after it), so it is the same line of text running on (a link inside a sentence, a
/// superscript), not a cell of its own.
fn continuations(blocks: &[Block]) -> Vec<bool> {
    continued_from(blocks).into_iter().map(|from| from.is_some()).collect()
}

/// Per block, the block it continues on the same line (see [`continuations`]): of those it could
/// continue, the one that ends nearest to where it starts. A list item's text continues its
/// bullet, a tab stop before it (`flow::bullet_items`).
fn continued_from(blocks: &[Block]) -> Vec<Option<usize>> {
    let mut by_end: Vec<(f64, usize)> = blocks.iter().enumerate().map(|(i, b)| (b.rect[2], i)).collect();
    by_end.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut from: Vec<Option<usize>> = blocks
        .iter()
        .enumerate()
        .map(|(bi, b)| {
            if b.rotation.abs() > 0.1 {
                return None;
            }
            let k = by_end.partition_point(|(end, _)| *end < b.rect[0] - INLINE_GAP * b.size);
            by_end
                .get(k..)
                .unwrap_or_default()
                .iter()
                .take_while(|(end, _)| *end <= b.rect[0] + overhang(b.size))
                .take(CONTINUATION_PROBE)
                .filter_map(|(_, ai)| blocks.get(*ai).filter(|_| *ai != bi).map(|a| (*ai, a)))
                .filter(|(_, a)| {
                    a.rotation.abs() <= 0.1
                        && a.rect[3].min(b.rect[3]) - a.rect[1].max(b.rect[1]) > 0.5 * (a.rect[3] - a.rect[1]).min(b.rect[3] - b.rect[1])
                })
                .min_by(|(_, a), (_, c)| (a.rect[2] - b.rect[0]).abs().total_cmp(&(c.rect[2] - b.rect[0]).abs()))
                .map(|(ai, _)| ai)
        })
        .collect();
    for (bullet, text) in super::flow::bullet_items(blocks) {
        if let Some(slot @ None) = from.get_mut(text) {
            *slot = Some(bullet);
        }
    }
    // A right-to-left item's marker, at the right end of its line, continues the item's text.
    for (text, marker) in super::flow::rtl_marker_items(blocks) {
        if let Some(slot @ None) = from.get_mut(marker) {
            *slot = Some(text);
        }
    }
    from
}

/// Whether the source had a word space between `left` and `right`, two runs side by side in page
/// order. [`Block::space_around`] is in reading order: in right-to-left text the space after a run
/// is on its left, so between them is `right`'s space after and `left`'s space before.
fn spaced_between(left: &Block, right: &Block) -> bool {
    if super::as_docx::reads_rtl(&left.text) && super::as_docx::reads_rtl(&right.text) {
        right.space_around[1] || left.space_around[0]
    } else {
        left.space_around[1] || right.space_around[0]
    }
}

/// A gap between two runs wider than this (as a fraction of the font size) is a word space the
/// text left out. It is the gap the reading-block grouping uses for the same purpose.
const WORD_GAP: f64 = 0.12;

/// One run of a paragraph: a block, and the text it contributes (its own, plus the word space
/// before the next run when the source had one there or the page shows a gap, but the text has
/// none).
pub(crate) struct Run<'a> {
    pub(crate) block: &'a Block,
    pub(crate) text: String,
}

/// A page's paragraphs, each a list of runs from left to right along its line. A block that
/// continues another on the same line ([`continued_from`]: an italic case name, a link, a
/// superscript) is a run in its own style inside that block's paragraph, not a paragraph of its
/// own (#4158). Blocks marked in `skip` (table cells, a slide title) are left out and join
/// nothing. Paragraphs come in the order of their first runs in `blocks`.
pub(crate) fn paragraphs<'a>(blocks: &'a [Block], skip: &[bool]) -> Vec<Vec<Run<'a>>> {
    let skipped = |i: usize| skip.get(i).copied().unwrap_or(false);
    let from = continued_from(blocks);
    // Left to right. A block joins only one that starts strictly further left (in `total_cmp`'s
    // order, NaN included), so that one is visited first and has its paragraph already, and the
    // links cannot form a cycle.
    let mut order: Vec<(f64, usize)> = blocks.iter().enumerate().filter(|(i, _)| !skipped(*i)).map(|(i, b)| (b.rect[0], i)).collect();
    order.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    // Each block's paragraph, named by its first block, and each paragraph's blocks in order.
    let mut head: Vec<usize> = (0..blocks.len()).collect();
    let mut members: Vec<Vec<usize>> = vec![Vec::new(); blocks.len()];
    for &(x0, bi) in &order {
        let Some(b) = blocks.get(bi) else { continue };
        let joined = from
            .get(bi)
            .copied()
            .flatten()
            .filter(|ai| !skipped(*ai))
            .filter(|ai| blocks.get(*ai).is_some_and(|a| a.rect[0].total_cmp(&x0).is_lt() && (a.rotation - b.rotation).abs() <= 0.1))
            .and_then(|ai| head.get(ai).copied());
        let h = joined.unwrap_or(bi);
        if let Some(slot) = head.get_mut(bi) {
            *slot = h;
        }
        if let Some(m) = members.get_mut(h) {
            m.push(bi);
        }
    }
    members
        .into_iter()
        .filter(|m| !m.is_empty())
        .map(|m| {
            let mut runs: Vec<Run<'a>> = Vec::with_capacity(m.len());
            for b in m.into_iter().filter_map(|bi| blocks.get(bi)) {
                if let Some(prev) = runs.last_mut()
                    && !prev.text.ends_with(char::is_whitespace)
                    && !b.text.starts_with(char::is_whitespace)
                    && (spaced_between(prev.block, b) || b.rect[0] - prev.block.rect[2] > b.size * WORD_GAP)
                {
                    prev.text.push(' ');
                }
                runs.push(Run { block: b, text: b.text.clone() });
            }
            runs
        })
        .collect()
}

/// [`paragraphs`] as the flowing writers lay them out, top to bottom: a paragraph that wraps onto
/// the next line is joined to it (`flow::join_wrapped`). `body` is the body text size.
pub(crate) fn flowing_paragraphs<'a>(blocks: &'a [Block], skip: &[bool], body: f64) -> Vec<Vec<Run<'a>>> {
    super::flow::join_wrapped(lead_ins_joined(paragraphs(blocks, skip)), |runs| para_level(runs, body))
}

/// Paragraphs whose first row opens with a run in another style (a bold lead-in such as "Subject:"),
/// read as a block of its own beside the paragraph's block, joined to that paragraph: the lead-in
/// is one row on the paragraph's first row, at the same start edge (the right in right-to-left
/// text), and the paragraph has more rows. Word set them as one paragraph; as two, each row they
/// share would take two.
fn lead_ins_joined<'a>(paras: Vec<Vec<Run<'a>>>) -> Vec<Vec<Run<'a>>> {
    // Runs on one row only (one style, or a regular word and a bold one running on): a lead-in, if a
    // paragraph starts beside it.
    let lead = |p: &[Run]| {
        let one_row = |r: &Run| r.block.size.is_finite() && r.block.rect[3] - r.block.rect[1] <= r.block.size * 1.6;
        !p.is_empty() && p.iter().all(one_row) && p.windows(2).all(|w| super::flow::on_one_line(w[0].block.rect, w[1].block.rect))
    };
    let rtl = |p: &[Run]| super::as_docx::reads_rtl(&p.iter().map(|r| r.text.as_str()).collect::<String>());
    let mut into: Vec<Option<usize>> = vec![None; paras.len()];
    let mut taken = vec![false; paras.len()];
    for (i, p) in paras.iter().enumerate() {
        if !lead(p) {
            continue;
        }
        // The lead-in's box: its runs together.
        let Some(l) = p.iter().map(|r| r.block.rect).reduce(|a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]) else {
            continue;
        };
        let size = p.first().map_or(12.0, |r| r.block.size);
        let tol = (size * 0.5).max(1.0);
        let host = paras.iter().enumerate().position(|(j, q)| {
            let Some(b) = q.first().map(|r| r.block) else { return false };
            j != i
                && !taken[j]
                && into[j].is_none()
                && b.rect[3] - b.rect[1] > b.size * 1.6
                && (b.rect[3] - l[3]).abs() <= tol
                && rtl(p) == rtl(q)
                // At the lead-in's start edge, or at the edge of one of its runs: a numbered heading's
                // text after its number, which the paragraph's rows hang under.
                && if rtl(q) {
                    (b.rect[2] - l[2]).abs() <= 2.0 || p.iter().any(|r| (b.rect[2] - r.block.rect[2]).abs() <= 2.0)
                } else {
                    (b.rect[0] - l[0]).abs() <= 2.0 || p.iter().any(|r| (b.rect[0] - r.block.rect[0]).abs() <= 2.0)
                }
        });
        if let Some(j) = host {
            into[i] = Some(j);
            taken[j] = true;
        }
    }
    let mut leads: Vec<Option<Vec<Run<'a>>>> = (0..paras.len()).map(|_| None).collect();
    let mut kept: Vec<Option<Vec<Run<'a>>>> = Vec::with_capacity(paras.len());
    for (i, p) in paras.into_iter().enumerate() {
        match into.get(i).copied().flatten() {
            Some(j) => {
                if let Some(slot) = leads.get_mut(j) {
                    *slot = Some(p);
                }
                kept.push(None);
            }
            None => kept.push(Some(p)),
        }
    }
    kept.into_iter()
        .enumerate()
        .filter_map(|(j, p)| {
            let mut p = p?;
            if let Some(mut lead) = leads.get_mut(j).and_then(Option::take) {
                // Page order, left to right, with the word space between them: a right-to-left
                // lead-in is right of its paragraph, a left-to-right one left of it.
                if rtl(&p) {
                    if let Some(last) = p.first_mut().filter(|r| !r.text.ends_with(' ')) {
                        last.text.push(' ');
                    }
                    p.extend(lead);
                } else {
                    if let Some(first) = lead.first_mut().filter(|r| !r.text.ends_with(' ')) {
                        first.text.push(' ');
                    }
                    lead.extend(p);
                    p = lead;
                }
            }
            Some(p)
        })
        .collect()
}

/// Rows of short blocks set apart across the page, one under another, each block centred over the
/// one below (a letter's signatures: a label row over a name row, in three columns), as a borderless
/// table whose cells are centred, so they stay side by side and in their rows. Two rows or more of
/// the same number of blocks, each a line, two sizes or more apart, with no text under them in their
/// columns. They are marked in `consumed`.
pub(crate) fn centred_columns(blocks: &[Block], consumed: &mut [bool]) -> Vec<Table> {
    let one_row = |i: usize, b: &Block| {
        !consumed.get(i).copied().unwrap_or(true)
            && b.rotation.abs() <= 0.1
            && b.size.is_finite()
            && b.size > 0.0
            && !b.text.trim().is_empty()
            && b.rect[3] - b.rect[1] <= b.size * 1.6
    };
    let mut order: Vec<usize> = blocks.iter().enumerate().filter(|(i, b)| one_row(*i, b)).map(|(i, _)| i).collect();
    order.sort_by(|a, b| blocks[*b].rect[3].total_cmp(&blocks[*a].rect[3]).then(blocks[*a].rect[0].total_cmp(&blocks[*b].rect[0])));
    // Rows: blocks on one line, two or more, each two sizes or more from the next.
    let mut rows: Vec<Vec<usize>> = Vec::new();
    for &i in &order {
        let joins = rows.last().and_then(|r| r.first()).is_some_and(|&f| (blocks[f].rect[3] - blocks[i].rect[3]).abs() <= blocks[f].size * 0.5);
        match rows.last_mut() {
            Some(r) if joins => r.push(i),
            _ => rows.push(vec![i]),
        }
    }
    for r in &mut rows {
        r.sort_by(|a, b| blocks[*a].rect[0].total_cmp(&blocks[*b].rect[0]));
    }
    let apart = |r: &[usize]| {
        r.len() >= 2 && r.windows(2).all(|w| blocks[w[1]].rect[0] - blocks[w[0]].rect[2] >= 2.0 * blocks[w[0]].size.max(blocks[w[1]].size))
    };
    let centre = |i: usize| (blocks[i].rect[0] + blocks[i].rect[2]) / 2.0;
    // Two rows go together when the second is the next line down and their blocks stand one over
    // another, centre over centre.
    let follows = |a: &[usize], b: &[usize]| {
        let (Some(&fa), Some(&fb)) = (a.first(), b.first()) else { return false };
        let size = blocks[fa].size.max(blocks[fb].size);
        let gap = blocks[fa].rect[1] - blocks[fb].rect[3];
        a.len() == b.len()
            && (-size * 0.2..=size * 1.6).contains(&gap)
            && a.iter().zip(b).all(|(&x, &y)| (centre(x) - centre(y)).abs() <= size.max(4.0))
    };
    let mut out = Vec::new();
    let mut k = 0;
    while k < rows.len() {
        let mut end = k + 1;
        if apart(&rows[k]) {
            while end < rows.len() && apart(&rows[end]) && follows(&rows[end - 1], &rows[end]) {
                end += 1;
            }
        }
        let run = &rows[k..end];
        // Nothing under the last row in its columns: the foot of a letter, not the top of a page in columns.
        let last = run.last().is_some_and(|r| {
            r.iter().all(|&j| {
                let m = &blocks[j];
                !blocks.iter().enumerate().any(|(q, b)| {
                    !run.iter().flatten().any(|x| *x == q) && b.rect[3] < m.rect[1] && b.rect[2].min(m.rect[2]) > b.rect[0].max(m.rect[0])
                })
            })
        });
        if run.len() >= 2 && last {
            let n = run[0].len();
            // Column edges: halfway between neighbouring columns' text, and a little past the outer ones.
            let span = |c: usize| {
                run.iter()
                    .filter_map(|r| r.get(c))
                    .map(|&j| (blocks[j].rect[0], blocks[j].rect[2]))
                    .fold((f64::MAX, f64::MIN), |a, v| (a.0.min(v.0), a.1.max(v.1)))
            };
            let mut cols = vec![span(0).0 - 12.0];
            for c in 1..n {
                cols.push((span(c - 1).1 + span(c).0) / 2.0);
            }
            let right = span(n - 1).1 + 12.0;
            let table_rows: Vec<Vec<Cell>> = run
                .iter()
                .map(|r| {
                    r.iter()
                        .map(|&j| {
                            let b = &blocks[j];
                            Cell {
                                text: b.text.trim().to_string(),
                                size: b.size,
                                bold: b.bold,
                                italic: b.italic,
                                color: b.color,
                                font: b.font.clone(),
                                centred: true,
                                before: 0.0,
                                span: 1,
                                vmerge: None,
                            }
                        })
                        .collect()
                })
                .collect();
            let rtl = run.iter().flatten().filter(|&&j| super::as_docx::reads_rtl(&blocks[j].text)).count() * 2 > run.iter().flatten().count();
            let top = run.iter().flatten().map(|&j| blocks[j].rect[3]).fold(f64::MIN, f64::max);
            let bottom = run.iter().flatten().map(|&j| blocks[j].rect[1]).fold(f64::MAX, f64::min);
            for &j in run.iter().flatten() {
                if let Some(c) = consumed.get_mut(j) {
                    *c = true;
                }
            }
            out.push(Table { rect: [cols[0], bottom, right, top], cols, rows: table_rows, ruled: None, rtl, heights: Vec::new() });
        }
        k = end;
    }
    out
}

/// Short blocks set side by side on the same rows, apart from each other (the signature blocks at
/// the foot of a letter: a name and a title in each column), as a borderless table of one row, so
/// they stay side by side rather than one under another. At least two blocks, one of them of
/// several rows, each no more than five rows' height, starting on one row (or a row apart), two sizes or more apart,
/// and with no text under them. They are marked in `consumed`.
pub(crate) fn side_by_side(blocks: &[Block], consumed: &mut [bool]) -> Vec<Table> {
    let open = |i: usize, b: &Block| {
        !consumed.get(i).copied().unwrap_or(true) && is_cell_like(b) && b.rotation.abs() <= 0.1 && b.size.is_finite() && b.size > 0.0
    };
    let mut order: Vec<usize> = blocks.iter().enumerate().filter(|(i, b)| open(*i, b)).map(|(i, _)| i).collect();
    order.sort_by(|a, b| blocks[*b].rect[3].total_cmp(&blocks[*a].rect[3]));
    let mut used = vec![false; blocks.len()];
    let mut out = Vec::new();
    for &i in &order {
        if used[i] {
            continue;
        }
        let a = &blocks[i];
        // Starting on the same row, or a row apart: a column whose block opens with a label above
        // its name starts a row higher than the others.
        let mut group: Vec<usize> = order.iter().copied().filter(|&j| !used[j] && (blocks[j].rect[3] - a.rect[3]).abs() <= a.size * 1.6).collect();
        group.sort_by(|x, y| blocks[*x].rect[0].total_cmp(&blocks[*y].rect[0]));
        let apart = group.windows(2).all(|w| blocks[w[1]].rect[0] - blocks[w[0]].rect[2] >= 2.0 * blocks[w[0]].size.max(blocks[w[1]].size));
        let rows = group.iter().any(|&j| blocks[j].rect[3] - blocks[j].rect[1] > blocks[j].size * 1.6);
        // Signature blocks end their columns; the top paragraphs of a page set in two columns have
        // more text under them, and are read column by column instead.
        let last = group.iter().all(|&j| {
            let m = &blocks[j];
            !blocks.iter().enumerate().any(|(k, b)| k != j && b.rect[3] < m.rect[1] && b.rect[2].min(m.rect[2]) > b.rect[0].max(m.rect[0]))
        });
        if group.len() < 2 || group.len() > MAX_COLS || !apart || !rows || !last {
            continue;
        }
        // The row starts with its highest block; one that starts a row lower keeps that space above it.
        let row_top = group.iter().map(|&j| blocks[j].rect[3]).fold(f64::NEG_INFINITY, f64::max);
        let cells: Vec<Cell> = group
            .iter()
            .map(|&j| {
                let b = &blocks[j];
                Cell {
                    text: b.text.trim().to_string(),
                    size: b.size,
                    bold: b.bold,
                    italic: b.italic,
                    color: b.color,
                    font: b.font.clone(),
                    centred: false,
                    before: (row_top - b.rect[3]).max(0.0),
                    vmerge: None,
                    span: 1,
                }
            })
            .collect();
        let rect = group
            .iter()
            .map(|&j| blocks[j].rect)
            .fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |r, b| [r[0].min(b[0]), r[1].min(b[1]), r[2].max(b[2]), r[3].max(b[3])]);
        let rtl = cells.iter().filter(|c| super::as_docx::reads_rtl(&c.text)).count() * 2 > cells.len();
        for &j in &group {
            used[j] = true;
            if let Some(c) = consumed.get_mut(j) {
                *c = true;
            }
        }
        // Each block a cell as wide as the block and the room a word processor keeps inside a cell
        // (about 5.4 pt a side) with as much again for a face that sets a little wider, with an empty cell for the rest of the gap before the next, so every
        // block keeps its place across the row and its rows.
        const CELL_ROOM: f64 = 12.0;
        let mut cols = Vec::with_capacity(group.len() * 2);
        let mut row = Vec::with_capacity(group.len() * 2);
        let rect = [rect[0] - CELL_ROOM, rect[1], rect[2] + CELL_ROOM, rect[3]];
        for (k, (cell, &j)) in cells.into_iter().zip(&group).enumerate() {
            cols.push(blocks[j].rect[0] - CELL_ROOM);
            row.push(cell);
            if group.get(k + 1).is_some() {
                cols.push(blocks[j].rect[2] + CELL_ROOM);
                row.push(Cell {
                    text: String::new(),
                    size: blocks[j].size,
                    bold: false,
                    italic: false,
                    color: [0.0; 3],
                    font: String::new(),
                    centred: false,
                    before: 0.0,
                    vmerge: None,
                    span: 1,
                });
            }
        }
        out.push(Table { rect, cols, rows: vec![row], ruled: None, rtl, heights: Vec::new() });
    }
    out
}

/// A paragraph's heading level: the lowest of its runs', so body text that runs on after a bold
/// lead-in on the same line keeps the paragraph body text. A marker set smaller than the first run
/// (a footnote number, "st" in "1st") does not count, so a heading keeps its footnote marker.
fn para_level(runs: &[Run], body: f64) -> u8 {
    let Some(first) = runs.first() else { return 0 };
    let marker = |r: &Run| r.block.size < first.block.size * 0.9 && r.block.text.trim().chars().count() <= 3;
    runs.iter().filter(|r| !marker(r)).map(|r| level(r.block, body)).min().unwrap_or(0)
}

/// A cell is short: taller blocks are body text (or a multi-column layout), not table cells.
fn is_cell_like(b: &Block) -> bool {
    (b.rect[3] - b.rect[1]) <= b.size * 5.0 && !b.text.trim().is_empty()
}

/// A rule at most this thick (points) is a line, not a filled area.
const RULE_THICK: f64 = 3.0;

/// Rule comparisons one page may spend deciding whether its tables are ruled; past it a table
/// counts as unruled, so a hostile page of many rules and cells stays quick.
const RULE_BUDGET: usize = 4_000_000;

/// Whether `rules` separate every pair of neighbouring cells of a table whose rows are `rows`
/// (block indices, top to bottom) and whose columns start at `edges` and end at `right`: between
/// two columns a vertical rule beside each row (unless a cell of that row spans across), and
/// between two rows a horizontal rule under each column. Every check spends `budget`. When they
/// do, says which outer edges (top, left, bottom, right) are ruled too: a rule over every column
/// above the first row or below the last, or beside every row left of the first column or right
/// of the last, no farther from the cells than the next row or column is.
fn ruled(blocks: &[Block], rules: &[[f64; 4]], rows: &[Vec<usize>], edges: &[f64], right: f64, budget: &mut usize) -> Option<[bool; 4]> {
    let vertical: Vec<&[f64; 4]> = rules.iter().filter(|r| r[2] - r[0] <= RULE_THICK && r[3] - r[1] > RULE_THICK).collect();
    let horizontal: Vec<&[f64; 4]> = rules.iter().filter(|r| r[3] - r[1] <= RULE_THICK && r[2] - r[0] > RULE_THICK).collect();
    let mut find = |set: &[&[f64; 4]], hit: &dyn Fn(&[f64; 4]) -> bool| -> bool {
        set.iter().any(|r| {
            *budget = budget.saturating_sub(1);
            *budget > 0 && hit(r)
        })
    };
    // Each row's vertical span.
    let spans: Vec<[f64; 2]> = rows
        .iter()
        .map(|row| {
            let bs = || row.iter().filter_map(|&i| blocks.get(i));
            [bs().map(|b| b.rect[1]).fold(f64::INFINITY, f64::min), bs().map(|b| b.rect[3]).fold(f64::NEG_INFINITY, f64::max)]
        })
        .collect();
    for (row, span) in rows.iter().zip(&spans) {
        let mid = (span[0] + span[1]) / 2.0;
        for pair in edges.windows(2) {
            let (lo, hi) = (pair[0], pair[1]);
            let cells = || row.iter().filter_map(|&i| blocks.get(i));
            if cells().any(|b| b.rect[0] < hi - COL_TOL && b.rect[2] > hi + COL_TOL) {
                continue;
            }
            let clear = |x: f64| !cells().any(|b| b.rect[0] + COL_TOL < x && x < b.rect[2] - COL_TOL);
            if !find(&vertical, &|r| {
                let x = (r[0] + r[2]) / 2.0;
                lo + COL_TOL < x && x <= hi + COL_TOL && r[1] <= mid && mid <= r[3] && clear(x)
            }) {
                return None;
            }
        }
    }
    let mids: Vec<f64> = edges.iter().zip(edges.iter().skip(1).chain(std::iter::once(&right))).map(|(a, b)| (a + b) / 2.0).collect();
    for pair in spans.windows(2) {
        let (below_top, above_bottom) = (pair[1][1], pair[0][0]);
        for &x in &mids {
            if !find(&horizontal, &|r| {
                let y = (r[1] + r[3]) / 2.0;
                below_top - COL_TOL <= y && y <= above_bottom + COL_TOL && r[0] <= x && x <= r[2]
            }) {
                return None;
            }
        }
    }
    let (Some(first), Some(last), Some(&left), Some(&last_col)) = (spans.first(), spans.last(), edges.first(), edges.last()) else {
        return Some([false; 4]);
    };
    // How far the next row or column is: an outer rule farther out than that frames something else.
    let row_gap = |a: Option<&[f64; 2]>, b: Option<&[f64; 2]>, side: usize| a.zip(b).map_or(0.0, |(a, b)| (a[side] - b[side]).abs());
    let top_gap = row_gap(Some(first), spans.get(1), 1);
    let bottom_gap = row_gap(spans.len().checked_sub(2).and_then(|i| spans.get(i)), Some(last), 0);
    let left_gap = edges.get(1).map_or(0.0, |e| e - left);
    let right_gap = edges.len().checked_sub(2).and_then(|i| edges.get(i)).map_or(0.0, |e| last_col - e);
    let mut over_columns = |lo: f64, hi: f64| {
        mids.iter().all(|&x| {
            find(&horizontal, &|r| {
                let y = (r[1] + r[3]) / 2.0;
                lo <= y && y <= hi && r[0] <= x && x <= r[2]
            })
        })
    };
    let top = over_columns(first[1] - COL_TOL, first[1] + top_gap + COL_TOL);
    let bottom = over_columns(last[0] - bottom_gap - COL_TOL, last[0] + COL_TOL);
    let mut beside_rows = |lo: f64, hi: f64| {
        spans.iter().all(|span| {
            let mid = (span[0] + span[1]) / 2.0;
            find(&vertical, &|r| {
                let x = (r[0] + r[2]) / 2.0;
                lo <= x && x <= hi && r[1] <= mid && mid <= r[3]
            })
        })
    };
    let left_ruled = beside_rows(left - left_gap - COL_TOL, left + COL_TOL);
    let right_ruled = beside_rows(right - COL_TOL, right.max(last_col + right_gap) + COL_TOL);
    Some([top, left_ruled, bottom, right_ruled])
}

/// Detect tables in a page's blocks from their text layout: columns are left edges shared by
/// several short blocks, rows are blocks whose vertical spans overlap. Two columns of two rows
/// are a table only when `rules` (the page's ruled lines) draw its grid. Returns the tables and,
/// per block, whether a table consumed it (so `items` can drop it from the paragraph flow).
pub(crate) fn tables(blocks: &[Block], rules: &[[f64; 4]]) -> (Vec<Table>, Vec<bool>) {
    // Tables whose ruled lines draw their grid first (a spreadsheet or a form printed to PDF): their
    // cells are where the lines put them, whatever their text's alignment. The rest of the page's
    // text is read for tables by its alignment.
    let (grids, in_grid) = ruled_grids(blocks, rules);
    let (mut found, mut consumed) = tables_by_alignment(blocks, rules, &in_grid);
    for (c, g) in consumed.iter_mut().zip(&in_grid) {
        *c |= *g;
    }
    found.extend(grids);
    (found, consumed)
}

/// How far apart (points) two lines may be and still be one edge of a ruled grid: a table drawn with
/// double borders, or with cell spacing, draws each cell as a box of its own inside the table's frame
/// and apart from its neighbours' boxes, so each edge is two lines: about 2 pt apart in LibreOffice's
/// PDF of a double border, 4.3 to 4.6 pt in Word's of cell spacing. No row of text is this short.
const GRID_EDGE: f64 = 6.0;

/// Most cells one ruled grid may have; a page of more is read as text.
const MAX_GRID_CELLS: usize = 20_000;

/// The tables a page's ruled lines draw as grids ([`tables`]), and which blocks they hold. Lines that
/// touch make one grid: its vertical lines are the column edges and its horizontal lines the row
/// edges. Two neighbouring cells with no line between them are one cell, across (`span`) or down
/// (`vmerge`), as a spreadsheet's merged cells are drawn. A block belongs to the cell its centre is
/// in. A grid of one cell (a box round a paragraph), with no text, or whose merged cells are not
/// rectangles, is not a table.
pub(crate) fn ruled_grids(blocks: &[Block], rules: &[[f64; 4]]) -> (Vec<Table>, Vec<bool>) {
    let mut used = vec![false; blocks.len()];
    let mut out = Vec::new();
    let finite = |r: &&[f64; 4]| r.iter().all(|v| v.is_finite());
    let horizontal: Vec<[f64; 4]> = rules.iter().filter(finite).filter(|r| r[3] - r[1] <= RULE_THICK && r[2] - r[0] > r[3] - r[1]).copied().collect();
    let vertical: Vec<[f64; 4]> = rules.iter().filter(finite).filter(|r| r[2] - r[0] <= RULE_THICK && r[3] - r[1] > r[2] - r[0]).copied().collect();
    if horizontal.len() < 2 || vertical.len() < 2 || horizontal.len().saturating_mul(vertical.len()) > 4_000_000 {
        return (out, used);
    }
    // Lines that touch (within the width of a double border) are one grid.
    let lines: Vec<[f64; 4]> = horizontal.iter().chain(&vertical).copied().collect();
    let gap = GRID_EDGE;
    let touch = |a: &[f64; 4], b: &[f64; 4]| a[0] - gap <= b[2] && b[0] - gap <= a[2] && a[1] - gap <= b[3] && b[1] - gap <= a[3];
    let mut group: Vec<usize> = (0..lines.len()).collect();
    fn root(group: &mut [usize], mut i: usize) -> usize {
        while let Some(&p) = group.get(i) {
            if p == i {
                break;
            }
            let up = group.get(p).copied().unwrap_or(p);
            if let Some(g) = group.get_mut(i) {
                *g = up;
            }
            i = p;
        }
        i
    }
    for i in 0..lines.len() {
        for j in i + 1..lines.len() {
            if touch(&lines[i], &lines[j]) {
                let (a, b) = (root(&mut group, i), root(&mut group, j));
                if a != b {
                    group[a] = b;
                }
            }
        }
    }
    let mut roots: Vec<usize> = (0..lines.len()).map(|i| root(&mut group, i)).collect();
    let members = roots.clone();
    roots.sort_unstable();
    roots.dedup();
    for r in roots {
        let mine: Vec<[f64; 4]> = lines.iter().zip(&members).filter(|(_, m)| **m == r).map(|(l, _)| *l).collect();
        let hs: Vec<[f64; 4]> = mine.iter().filter(|l| l[3] - l[1] <= RULE_THICK && l[2] - l[0] > l[3] - l[1]).copied().collect();
        let vs: Vec<[f64; 4]> = mine.iter().filter(|l| !(l[3] - l[1] <= RULE_THICK && l[2] - l[0] > l[3] - l[1])).copied().collect();
        if let Some(t) = grid_table(blocks, &hs, &vs, &mut used) {
            out.push(t);
        }
    }
    (out, used)
}

/// Positions within `tol` of each other, as one: their mean, sorted ascending.
fn clustered(mut xs: Vec<f64>, tol: f64) -> Vec<f64> {
    xs.sort_by(f64::total_cmp);
    let mut out: Vec<(f64, usize)> = Vec::new();
    for x in xs {
        match out.last_mut() {
            Some((m, n)) if (x - *m).abs() <= tol => {
                *m = (*m * *n as f64 + x) / (*n + 1) as f64;
                *n += 1;
            }
            _ => out.push((x, 1)),
        }
    }
    out.into_iter().map(|(m, _)| m).collect()
}

/// A cell's blocks in reading order: line by line from the top, and along each line from the right
/// in a right-to-left table. Blocks whose middles are within half a line of each other are one line:
/// a run in another font (a digit in a Latin face beside Arabic) sits a little higher or lower, and
/// ordering by its top alone read it before the words on its left (Word's "موقع رقم 1:" came out as
/// "1 موقع رقم :").
fn cell_reading_order(blocks: &[Block], list: &[usize], rtl: bool) -> Vec<usize> {
    let mid = |i: usize| blocks.get(i).map_or(0.0, |b| (b.rect[1] + b.rect[3]) / 2.0);
    let mut by_top: Vec<usize> = list.to_vec();
    by_top.sort_by(|&a, &b| mid(b).total_cmp(&mid(a)));
    let mut lines: Vec<Vec<usize>> = Vec::new();
    for i in by_top {
        let size = blocks.get(i).map_or(0.0, |b| b.size.max(1.0));
        match lines.last_mut() {
            Some(line) if line.first().is_some_and(|&f| (mid(f) - mid(i)).abs() <= size * 0.5) => line.push(i),
            _ => lines.push(vec![i]),
        }
    }
    let edge = |i: usize, k: usize| blocks.get(i).map_or(0.0, |b| b.rect[k]);
    for line in &mut lines {
        if rtl {
            line.sort_by(|&a, &b| edge(b, 2).total_cmp(&edge(a, 2)));
        } else {
            line.sort_by(|&a, &b| edge(a, 0).total_cmp(&edge(b, 0)));
        }
    }
    lines.concat()
}

/// The text of a cell's blocks in reading order ([`cell_reading_order`]). Two blocks on one line are
/// separated by a space where the source had one after the first ([`Block::space_around`]), or where
/// the page leaves a word gap ([`WORD_GAP`]) between two boxes that are not degenerate (Word gives a
/// colon in a Latin face a box 0.2 pt wide, far from the digit it is drawn against); none between a
/// number and its colon. Blocks on different lines are separated by a space.
fn cell_text(blocks: &[Block], list: &[usize]) -> String {
    let mut text = String::new();
    let mut prev: Option<&Block> = None;
    for b in list.iter().filter_map(|&i| blocks.get(i)) {
        let t = b.text.trim();
        if t.is_empty() {
            continue;
        }
        if let Some(p) = prev {
            let same_line = ((p.rect[1] + p.rect[3]) - (b.rect[1] + b.rect[3])).abs() / 2.0 <= p.size.max(b.size).max(1.0) * 0.5;
            let size = p.size.max(b.size);
            let solid = |x: &Block| x.rect[2] - x.rect[0] > size * 0.05;
            let gap = (b.rect[0] - p.rect[2]).max(p.rect[0] - b.rect[2]);
            if !same_line || p.space_around[1] || (solid(p) && solid(b) && gap > size * WORD_GAP) {
                text.push(' ');
            }
        }
        text.push_str(t);
        prev = Some(b);
    }
    text
}

/// The table one grid of lines draws ([`ruled_grids`]), marking the blocks it takes in `used`.
fn grid_table(blocks: &[Block], hs: &[[f64; 4]], vs: &[[f64; 4]], used: &mut [bool]) -> Option<Table> {
    let xs = clustered(vs.iter().map(|l| (l[0] + l[2]) / 2.0).collect(), GRID_EDGE);
    let mut ys = clustered(hs.iter().map(|l| (l[1] + l[3]) / 2.0).collect(), GRID_EDGE);
    ys.reverse(); // top first
    let (cols, rows) = (xs.len().checked_sub(1)?, ys.len().checked_sub(1)?);
    if cols == 0 || rows == 0 || cols > MAX_COLS || cols * rows > MAX_GRID_CELLS || cols * rows < 2 {
        return None;
    }
    // A line at `x` (or `y`) that runs across the middle of a row band (or a column).
    let v_at = |x: f64, top: f64, bottom: f64| {
        let mid = (top + bottom) / 2.0;
        vs.iter().any(|l| ((l[0] + l[2]) / 2.0 - x).abs() <= GRID_EDGE && l[1] - 1.0 <= mid && l[3] + 1.0 >= mid)
    };
    let h_at = |y: f64, left: f64, right: f64| {
        let mid = (left + right) / 2.0;
        hs.iter().any(|l| ((l[1] + l[3]) / 2.0 - y).abs() <= GRID_EDGE && l[0] - 1.0 <= mid && l[2] + 1.0 >= mid)
    };
    // Cells with no line between them merge: each grid cell's region, as its top-left cell.
    let mut region: Vec<usize> = (0..rows * cols).collect();
    fn find(region: &mut [usize], mut i: usize) -> usize {
        while let Some(&p) = region.get(i) {
            if p == i {
                break;
            }
            i = p;
        }
        i
    }
    for r in 0..rows {
        for c in 0..cols {
            let (top, bottom, left, right) = (ys[r], ys[r + 1], xs[c], xs[c + 1]);
            if c + 1 < cols && !v_at(xs[c + 1], top, bottom) {
                let (a, b) = (find(&mut region, r * cols + c), find(&mut region, r * cols + c + 1));
                let (lo, hi) = (a.min(b), a.max(b));
                region[hi] = lo;
            }
            if r + 1 < rows && !h_at(ys[r + 1], left, right) {
                let (a, b) = (find(&mut region, r * cols + c), find(&mut region, (r + 1) * cols + c));
                let (lo, hi) = (a.min(b), a.max(b));
                region[hi] = lo;
            }
        }
    }
    let owner: Vec<usize> = (0..rows * cols).map(|i| find(&mut region, i)).collect();
    // Each region's extent in cells: rows r0..=r1, columns c0..=c1. A region that is not a
    // rectangle means the lines are not a table's.
    let mut extent: std::collections::HashMap<usize, [usize; 4]> = std::collections::HashMap::new();
    for (i, &o) in owner.iter().enumerate() {
        let (r, c) = (i / cols, i % cols);
        let e = extent.entry(o).or_insert([r, c, r, c]);
        *e = [e[0].min(r), e[1].min(c), e[2].max(r), e[3].max(c)];
    }
    for (o, e) in &extent {
        let area = (e[2] - e[0] + 1) * (e[3] - e[1] + 1);
        if owner.iter().filter(|x| *x == o).count() != area {
            return None;
        }
    }
    if extent.len() < 2 {
        return None;
    }
    // The blocks in each region, by their centres.
    let (left, right, top, bottom) = (xs[0], xs[cols], ys[0], ys[rows]);
    let mut held: std::collections::HashMap<usize, Vec<usize>> = std::collections::HashMap::new();
    for (i, b) in blocks.iter().enumerate() {
        if used.get(i).copied().unwrap_or(true) || b.text.trim().is_empty() || b.rotation.abs() > 0.1 {
            continue;
        }
        let (cx, cy) = ((b.rect[0] + b.rect[2]) / 2.0, (b.rect[1] + b.rect[3]) / 2.0);
        if !(cx > left && cx < right && cy < top && cy > bottom) {
            continue;
        }
        let c = xs.partition_point(|x| *x < cx).saturating_sub(1).min(cols - 1);
        let r = ys.partition_point(|y| *y > cy).saturating_sub(1).min(rows - 1);
        if let Some(&o) = owner.get(r * cols + c) {
            held.entry(o).or_default().push(i);
        }
    }
    if held.is_empty() {
        return None;
    }
    let rtl_cells = held.values().filter(|v| v.iter().any(|&i| super::as_docx::reads_rtl(&blocks[i].text))).count();
    let rtl = rtl_cells * 2 > held.len();
    let mut table_rows = Vec::with_capacity(rows);
    for r in 0..rows {
        let mut row = Vec::new();
        let mut c = 0;
        while c < cols {
            let o = owner[r * cols + c];
            let e = extent.get(&o).copied().unwrap_or([r, c, r, c]);
            let span = e[3] - e[1] + 1;
            let merged = e[2] > e[0];
            let first = e[0] == r;
            let mut cell = Cell {
                text: String::new(),
                size: 11.0,
                bold: false,
                italic: false,
                color: [0.0; 3],
                font: String::new(),
                centred: false,
                before: 0.0,
                span,
                vmerge: merged.then_some(first),
            };
            if first && let Some(list) = held.get(&o) {
                let list = cell_reading_order(blocks, list, rtl);
                let text = cell_text(blocks, &list);
                if let Some(&lead) = list.first() {
                    let b = &blocks[lead];
                    let (x0, x1) =
                        list.iter().map(|&i| (blocks[i].rect[0], blocks[i].rect[2])).fold((f64::MAX, f64::MIN), |a, v| (a.0.min(v.0), a.1.max(v.1)));
                    let (cell_left, cell_right) = (xs[e[1]], xs[e[3] + 1]);
                    let tol = (b.size * 0.75).clamp(3.0, 12.0);
                    let (gl, gr) = (x0 - cell_left, cell_right - x1);
                    cell = Cell {
                        text,
                        size: b.size,
                        bold: b.bold,
                        italic: b.italic,
                        color: b.color,
                        font: b.font.clone(),
                        centred: gl > tol && gr > tol && (gl - gr).abs() <= tol * 2.0,
                        ..cell
                    };
                }
                for &i in &list {
                    if let Some(u) = used.get_mut(i) {
                        *u = true;
                    }
                }
            }
            row.push(cell);
            c += span;
        }
        table_rows.push(row);
    }
    let heights = (0..rows).map(|r| ys[r] - ys[r + 1]).collect();
    Some(Table { rect: [left, bottom, right, top], cols: xs[..cols].to_vec(), rows: table_rows, ruled: Some([true; 4]), rtl, heights })
}

/// [`tables`] found by the alignment of the text, leaving out the blocks `skip` marks (a ruled
/// grid's).
fn tables_by_alignment(blocks: &[Block], rules: &[[f64; 4]], skip: &[bool]) -> (Vec<Table>, Vec<bool>) {
    // Right-to-left cells sit against the right of their column, so their left edges don't line up:
    // where most cell text reads right to left, the columns are found on the page mirrored, by the
    // right edges, and the tables turned back to page order. Left edges are the fallback.
    let (rtl, ltr) = blocks
        .iter()
        .enumerate()
        .filter(|(i, b)| is_cell_like(b) && !skip.get(*i).copied().unwrap_or(false))
        .map(|(_, b)| b)
        .fold((0usize, 0usize), |(r, l), b| if super::as_docx::reads_rtl(&b.text) { (r + 1, l) } else { (r, l + 1) });
    if rtl > ltr {
        let mirror = |r: &[f64; 4]| [-r[2], r[1], -r[0], r[3]];
        let mirrored: Vec<Block> = blocks.iter().map(|b| Block { rect: mirror(&b.rect), ..b.clone() }).collect();
        let mirrored_rules: Vec<[f64; 4]> = rules.iter().map(mirror).collect();
        let (found, consumed) = tables_by_left_edges(&mirrored, &mirrored_rules, skip);
        if !found.is_empty() {
            return (found.into_iter().map(unmirrored).collect(), consumed);
        }
    }
    tables_by_left_edges(blocks, rules, skip)
}

/// A table found on the mirrored page ([`tables`]) in page order: columns and cells left to right,
/// a short row padded on its left (the end it reads to), left and right borders swapped.
fn unmirrored(t: Table) -> Table {
    let mut bounds = t.cols.clone();
    bounds.push(t.rect[2]);
    let n = t.cols.len();
    // Mirrored column i spans [bounds[i], bounds[i + 1]]; on the page, column j from the left is
    // mirrored column n - 1 - j, whose left edge is -bounds[n - j].
    let cols: Vec<f64> = (0..n).filter_map(|j| bounds.get(n - j).map(|b| -b)).collect();
    let rows = t
        .rows
        .into_iter()
        .map(|mut row| {
            let used: usize = row.iter().map(|c| c.span).sum();
            row.reverse();
            let pad = n.saturating_sub(used);
            let empty = Cell {
                text: String::new(),
                size: 11.0,
                bold: false,
                italic: false,
                color: [0.0; 3],
                font: String::new(),
                centred: false,
                before: 0.0,
                vmerge: None,
                span: 1,
            };
            std::iter::repeat_n(empty, pad).chain(row).collect()
        })
        .collect();
    let ruled = t.ruled.map(|[top, left, bottom, right]| [top, right, bottom, left]);
    Table { rect: [-t.rect[2], t.rect[1], -t.rect[0], t.rect[3]], cols, rows, ruled, rtl: true, heights: Vec::new() }
}

/// [`tables`] by the left edges of the cells' text.
fn tables_by_left_edges(blocks: &[Block], rules: &[[f64; 4]], skip: &[bool]) -> (Vec<Table>, Vec<bool>) {
    let mut budget = RULE_BUDGET;
    let mut consumed = vec![false; blocks.len()];
    // A list's bullets are not cells: beside their items' text they read as a two-column table.
    let mut bullet = vec![false; blocks.len()];
    let rtl_markers = super::flow::rtl_marker_items(blocks).into_iter().map(|(_, marker)| marker);
    for i in super::flow::bullet_items(blocks).into_iter().map(|(bullet, _)| bullet).chain(rtl_markers) {
        if let Some(b) = bullet.get_mut(i) {
            *b = true;
        }
    }
    let cell_like = |i: usize, b: &Block| is_cell_like(b) && !bullet.get(i).copied().unwrap_or(false) && !skip.get(i).copied().unwrap_or(false);
    // Candidate columns: cluster the left edges of cell-like blocks.
    let mut xs: Vec<(f64, usize)> = blocks.iter().enumerate().filter(|(i, b)| cell_like(*i, b)).map(|(i, b)| (b.rect[0], i)).collect();
    xs.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut cols: Vec<(f64, Vec<usize>)> = Vec::new(); // (left edge, member block indices)
    for (x, i) in xs {
        match cols.last_mut() {
            Some((e, m)) if (x - *e).abs() <= COL_TOL => {
                *e = (*e * m.len() as f64 + x) / (m.len() + 1) as f64;
                m.push(i);
            }
            _ => cols.push((x, vec![i])),
        }
    }
    let cols: Vec<(f64, Vec<usize>)> = cols.into_iter().filter(|(_, m)| m.len() >= 2).collect();
    if cols.len() < 2 {
        return (Vec::new(), consumed);
    }
    // Each block's column (an index into `cols`), so lookups stay linear on pages with many blocks.
    let mut col_of: Vec<Option<usize>> = vec![None; blocks.len()];
    for (ci, (_, members)) in cols.iter().enumerate() {
        for &i in members {
            if let Some(c) = col_of.get_mut(i) {
                *c = Some(ci);
            }
        }
    }
    // The column whose edge is within tolerance of `x` (edges are in ascending order).
    let column_at = |x: f64| -> Option<usize> {
        let k = cols.partition_point(|(e, _)| *e < x - COL_TOL);
        cols.get(k).filter(|(e, _)| (*e - x).abs() <= COL_TOL).map(|_| k)
    };
    // Assign every cell-like block to its nearest column (within tolerance).
    let mut rows: Vec<Vec<(usize, usize)>> = Vec::new(); // (column index, block index), top to bottom
    let mut order: Vec<usize> = (0..blocks.len()).collect();
    order.sort_by(|a, b| blocks[*b].rect[3].total_cmp(&blocks[*a].rect[3]).then(blocks[*a].rect[0].total_cmp(&blocks[*b].rect[0])));
    for &bi in &order {
        let b = &blocks[bi];
        if !cell_like(bi, b) {
            continue;
        }
        let Some(ci) = column_at(b.rect[0]) else { continue };
        let joins = rows
            .last()
            .and_then(|row| row.first())
            .map(|(_, fi)| {
                let rb = &blocks[*fi];
                let overlap = rb.rect[3].min(b.rect[3]) - rb.rect[1].max(b.rect[1]);
                overlap > 0.5 * (rb.rect[3] - rb.rect[1]).min(b.rect[3] - b.rect[1])
            })
            .unwrap_or(false);
        if joins {
            if let Some(row) = rows.last_mut() {
                row.push((ci, bi));
            }
        } else {
            rows.push(vec![(ci, bi)]);
        }
    }
    // Runs of consecutive rows that have two or more distinct columns are tables.
    let mut out = Vec::new();
    let flush = |run: &mut Vec<Vec<(usize, usize)>>, out: &mut Vec<Table>, consumed: &mut Vec<bool>, budget: &mut usize| {
        if run.len() < 2 {
            run.clear();
            return;
        }
        let mut used: Vec<usize> = run.iter().flatten().map(|(_, i)| *i).collect();
        used.sort_unstable();
        used.dedup();
        let mut edges: Vec<f64> = used.iter().filter_map(|&i| col_of.get(i).copied().flatten()).filter_map(|ci| cols.get(ci)).map(|c| c.0).collect();
        edges.sort_by(f64::total_cmp);
        edges.dedup_by(|a, b| (*a - *b).abs() <= COL_TOL);
        let ncols = edges.len();
        let right = used.iter().map(|&i| blocks[i].rect[2]).fold(f64::MIN, f64::max) + COL_TOL;
        let frame = if (2..=MAX_COLS).contains(&ncols) && !rules.is_empty() {
            let row_blocks: Vec<Vec<usize>> = run.iter().map(|row| row.iter().map(|(_, i)| *i).collect()).collect();
            ruled(blocks, rules, &row_blocks, &edges, right, budget)
        } else {
            None
        };
        let ok = (ncols >= 3 || (ncols == 2 && (run.len() >= 3 || frame.is_some()))) && ncols <= MAX_COLS;
        if !ok {
            run.clear();
            return;
        }
        let mut rows_out = Vec::new();
        let mut row_sources: Vec<Vec<Vec<usize>>> = Vec::new();
        let mut slots: Vec<Option<(Cell, Vec<usize>)>> = vec![None; ncols];
        for row in run.drain(..) {
            for slot in slots.iter_mut() {
                *slot = None;
            }
            for (_ci, bi) in row {
                let b = &blocks[bi];
                let Some(slot) = edges.iter().position(|e| (*e - b.rect[0]).abs() <= COL_TOL) else { continue };
                let span = edges[slot + 1..].iter().filter(|e| **e > b.rect[0] + COL_TOL && **e < b.rect[2] - COL_TOL).count() + 1;
                let cell = Cell {
                    text: b.text.trim().to_string(),
                    size: b.size,
                    bold: b.bold,
                    italic: b.italic,
                    color: b.color,
                    font: b.font.clone(),
                    centred: false,
                    before: 0.0,
                    vmerge: None,
                    span,
                };
                match slots.get_mut(slot) {
                    Some(Some((c, sources))) => {
                        c.text.push(' ');
                        c.text.push_str(&cell.text);
                        sources.push(bi);
                    }
                    Some(empty @ None) => *empty = Some((cell, vec![bi])),
                    None => continue,
                }
            }
            let mut materialized = Vec::with_capacity(ncols);
            // The blocks each emitted cell holds, for its alignment below.
            let mut held: Vec<Vec<usize>> = Vec::with_capacity(ncols);
            let mut column = 0;
            while column < ncols {
                match slots.get_mut(column).and_then(Option::take) {
                    Some((mut cell, sources)) => {
                        // A spanning cell can skip later slots. Only consume source blocks
                        // when their text is emitted, leaving covered text in paragraph flow.
                        for &bi in &sources {
                            if let Some(taken) = consumed.get_mut(bi) {
                                *taken = true;
                            }
                        }
                        cell.span = cell.span.min(ncols - column).max(1);
                        column += cell.span;
                        materialized.push(cell);
                        held.push(sources);
                    }
                    None => {
                        column += 1;
                        materialized.push(Cell {
                            text: String::new(),
                            size: 11.0,
                            bold: false,
                            italic: false,
                            color: [0.0; 3],
                            font: String::new(),
                            centred: false,
                            before: 0.0,
                            vmerge: None,
                            span: 1,
                        });
                        held.push(Vec::new());
                    }
                }
            }
            while materialized.last().is_some_and(|cell| cell.text.is_empty()) && materialized.iter().any(|cell| cell.span > 1) {
                materialized.pop();
                held.pop();
            }
            rows_out.push(materialized);
            row_sources.push(held);
        }
        let rect = [
            edges[0],
            used.iter().map(|&i| blocks[i].rect[1]).fold(f64::MAX, f64::min),
            right,
            used.iter().map(|&i| blocks[i].rect[3]).fold(f64::MIN, f64::max),
        ];
        // A cell's text clear of both sides of its column span, by about as much on each, is centred.
        let mut bounds = edges.clone();
        bounds.push(right);
        for (row, sources) in rows_out.iter_mut().zip(&row_sources) {
            let mut column = 0usize;
            for (cell, src) in row.iter_mut().zip(sources) {
                let (Some(&x0), Some(&x1)) = (bounds.get(column), bounds.get(column.saturating_add(cell.span))) else { break };
                column = column.saturating_add(cell.span);
                let Some(text) =
                    src.iter().filter_map(|&i| blocks.get(i)).map(|b| [b.rect[0], b.rect[2]]).reduce(|a, b| [a[0].min(b[0]), a[1].max(b[1])])
                else {
                    continue;
                };
                let (before, after) = (text[0] - x0, x1 - COL_TOL - text[1]);
                let tol = (cell.size * 0.75).clamp(3.0, 12.0);
                cell.centred = before > tol && after > tol && (before - after).abs() <= tol;
            }
        }
        out.push(Table { rect, cols: edges, rows: rows_out, ruled: frame, rtl: false, heights: Vec::new() });
    };
    // Runs of consecutive multi-column rows are tables. Rows on either side of a run that
    // hold a single cell wide enough to span two columns (a header band, a totals row) join
    // the table; other single-column rows (captions, following text) stay paragraphs.
    // A band is one line: a paragraph of several rows above a table is its text, not its header.
    let spans_run = |edges: &[f64], bi: usize| -> bool {
        let b = &blocks[bi];
        b.rect[3] - b.rect[1] <= b.size * 2.0
            && edges.iter().any(|e| (*e - b.rect[0]).abs() <= COL_TOL)
            && edges.iter().any(|e| *e > b.rect[0] + COL_TOL && *e < b.rect[2] - COL_TOL)
    };
    let run_edges = |run: &[Vec<(usize, usize)>]| -> Vec<f64> {
        let mut es: Vec<f64> =
            run.iter().flatten().filter_map(|(_, i)| col_of.get(*i).copied().flatten()).filter_map(|ci| cols.get(ci)).map(|c| c.0).collect();
        es.sort_by(f64::total_cmp);
        es.dedup_by(|a, b| (*a - *b).abs() <= COL_TOL);
        es
    };
    let cont = continuations(blocks);
    let qual: Vec<bool> = rows
        .iter()
        .map(|row| {
            // A block that continues another adds no column of its own, and the cells of a table row
            // sit side by side: blocks that overlap are a paragraph's lines, not cells (#2806).
            let cells: Vec<(usize, usize)> = row.iter().copied().filter(|(_, bi)| !cont.get(*bi).copied().unwrap_or(false)).collect();
            let mut spans: Vec<[f64; 2]> = cells.iter().filter_map(|(_, bi)| blocks.get(*bi)).map(|b| [b.rect[0], b.rect[2]]).collect();
            spans.sort_by(|a, b| a[0].total_cmp(&b[0]));
            let apart = spans.windows(2).all(|w| w[1][0] >= w[0][1] - COL_TOL);
            let mut cs: Vec<usize> = cells.iter().map(|(c, _)| *c).collect();
            cs.sort_unstable();
            cs.dedup();
            apart && cs.len() >= 2
        })
        .collect();
    let mut i = 0;
    while i < rows.len() {
        if !qual[i] {
            i += 1;
            continue;
        }
        let start = i;
        while i < rows.len() && qual[i] {
            i += 1;
        }
        let end = i; // run = rows[start..end]
        let mut pieces: Vec<Vec<(usize, usize)>> = Vec::new();
        // A band joins only the row next to it on the page: a paragraph between them (the body
        // between a memo's subject line and its table) keeps the band out.
        let next_to = |above: Option<&Vec<(usize, usize)>>, below: Option<&Vec<(usize, usize)>>| {
            let edge = |row: Option<&Vec<(usize, usize)>>, f: fn(&Block) -> f64, pick: fn(f64, f64) -> f64, from: f64| {
                row.map(|r| r.iter().filter_map(|(_, i)| blocks.get(*i)).map(f).fold(from, pick))
            };
            let (Some(top), Some(bottom)) = (edge(above, |b| b.rect[1], f64::min, f64::MAX), edge(below, |b| b.rect[3], f64::max, f64::MIN)) else {
                return false;
            };
            !blocks.iter().any(|b| {
                let middle = (b.rect[1] + b.rect[3]) / 2.0;
                middle < top && middle > bottom
            })
        };
        if start > 0
            && rows[start - 1].len() == 1
            && spans_run(&run_edges(&rows[start..end]), rows[start - 1][0].1)
            && next_to(rows.get(start - 1), rows.get(start))
        {
            pieces.push(rows[start - 1].clone());
        }
        pieces.extend(rows[start..end].iter().cloned());
        if end < rows.len()
            && rows[end].len() == 1
            && spans_run(&run_edges(&rows[start..end]), rows[end][0].1)
            && next_to(end.checked_sub(1).and_then(|i| rows.get(i)), rows.get(end))
        {
            pieces.push(rows[end].clone());
        }
        flush(&mut pieces, &mut out, &mut consumed, &mut budget);
    }
    (out, consumed)
}

/// The dominant text rotation on `page` (in degrees, counterclockwise), weighted by character
/// count, or `0.0` when the page's text is upright.
fn page_rotation(page: &Page) -> f64 {
    let mut by: Vec<(i64, f64, usize)> = Vec::new();
    for b in &page.blocks {
        if !b.rotation.is_finite() {
            continue;
        }
        let k = b.rotation.round() as i64;
        if let Some(e) = by.iter_mut().find(|e| e.0 == k) {
            e.2 = e.2.saturating_add(b.text.len());
        } else {
            by.push((k, b.rotation, b.text.len()));
        }
    }
    by.into_iter().max_by_key(|e| e.2).filter(|e| e.1.abs() > 0.1).map_or(0.0, |e| e.1)
}

/// Transform `rect` (`[x0, y0, x1, y1]`, `y` up) into the reading frame of text turned by
/// `rotation` degrees counterclockwise (`[along0, across0, along1, across1]`). For upright text
/// (`0°`), this is `rect` itself; for text turned 90° clockwise (`-90°`), `across` decreases from
/// right to left so lines read in their natural order (#3657).
fn in_reading_frame(rect: [f64; 4], rotation: f64) -> [f64; 4] {
    if rotation.abs() <= 0.1 || !rotation.is_finite() {
        return rect;
    }
    let (sin, cos) = rotation.to_radians().sin_cos();
    let corners = [(rect[0], rect[1]), (rect[2], rect[1]), (rect[0], rect[3]), (rect[2], rect[3])];
    let mut out = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    for (x, y) in corners {
        let along = x * cos + y * sin;
        let across = y * cos - x * sin;
        out = [out[0].min(along), out[1].min(across), out[2].max(along), out[3].max(across)];
    }
    out
}

/// Put a page's items (`(rect, line_height, item)`) into reading order (#3657):
/// - coordinates are projected into the page's reading frame so turned text reads from first line
///   to last line rather than left-to-right across vertical lines;
/// - a column continues across a paragraph gap (up to 3.5 line heights below the previous item)
///   before jumping to the top of the next column on its right, unless an unread item sits above
///   the continuation in its own horizontal span, sits to its left, or continues the previous
///   item on the same line.
pub(crate) fn reading_order<T>(page: &Page, parts: Vec<([f64; 4], f64, T)>) -> Vec<T> {
    let rot = page_rotation(page);
    let mut parts: Vec<([f64; 4], f64, T)> = parts.into_iter().map(|(r, h, item)| (in_reading_frame(r, rot), h.clamp(1.0, 200.0), item)).collect();
    if parts.len() <= 1 {
        return parts.into_iter().map(|x| x.2).collect();
    }
    const MAX_COLUMN_ORDER: usize = 2000;
    if parts.len() > MAX_COLUMN_ORDER {
        parts.sort_by(|a, b| b.0[3].total_cmp(&a.0[3]).then(a.0[0].total_cmp(&b.0[0])));
        return parts.into_iter().map(|x| x.2).collect();
    }
    let beside_left = |cb: &[f64; 4], lb: &[f64; 4]| {
        let v = lb[3].min(cb[3]) - lb[1].max(cb[1]);
        lb[2] <= cb[0] + COL_TOL && v > 0.5 * (lb[3] - lb[1]).min(cb[3] - cb[1])
    };
    let inline_after = |pb: &[f64; 4], ph: f64, rb: &[f64; 4]| {
        let v = rb[3].min(pb[3]) - rb[1].max(pb[1]);
        rb[0] >= pb[2] - 1.0 && rb[0] <= pb[2] + INLINE_GAP * ph && v > 0.5 * (rb[3] - rb[1]).min(pb[3] - pb[1])
    };
    let mut remaining: Vec<usize> = (0..parts.len()).collect();
    let mut order: Vec<usize> = Vec::with_capacity(parts.len());
    while let Some(&top) = remaining.iter().max_by(|&&a, &&b| parts[a].0[3].total_cmp(&parts[b].0[3]).then(parts[b].0[0].total_cmp(&parts[a].0[0]))) {
        let next_in_column = order.last().and_then(|&prev| {
            let (pb, ph) = (parts[prev].0, parts[prev].1);
            if remaining.iter().any(|&r| inline_after(&pb, ph, &parts[r].0)) {
                return None;
            }
            let tol = ph * 0.5;
            let c = remaining
                .iter()
                .copied()
                .filter(|&c| {
                    let cb = parts[c].0;
                    let overlap = cb[2].min(pb[2]) - cb[0].max(pb[0]);
                    let minw = (cb[2] - cb[0]).min(pb[2] - pb[0]).max(1.0);
                    cb[3] <= pb[1] + tol && pb[1] - cb[3] <= ph * 3.5 && overlap > minw * 0.3
                })
                .max_by(|&a, &b| parts[a].0[3].total_cmp(&parts[b].0[3]).then(parts[b].0[0].total_cmp(&parts[a].0[0])))?;
            let cb = parts[c].0;
            let blocked = remaining.iter().any(|&r| {
                if r == c {
                    return false;
                }
                let rb = parts[r].0;
                // A line of its own in the gap between the previous item and the continuation (a
                // memo's date against the far side, under a centred title) is read before it.
                let in_gap = rb[1] >= cb[3] - tol && rb[3] <= pb[1] + tol && rb[3] - rb[1] <= parts[r].1 * 2.0;
                (rb[3] > cb[3] + tol && rb[2].min(cb[2]) > rb[0].max(cb[0])) || beside_left(&cb, &rb) || in_gap
            });
            (!blocked).then_some(c)
        });
        let pick = next_in_column.unwrap_or_else(|| {
            let tb = parts[top].0;
            remaining
                .iter()
                .copied()
                .filter(|&c| beside_left(&tb, &parts[c].0))
                .min_by(|&a, &b| parts[a].0[0].total_cmp(&parts[b].0[0]).then(parts[b].0[3].total_cmp(&parts[a].0[3])))
                .unwrap_or(top)
        });
        remaining.retain(|&r| r != pick);
        order.push(pick);
    }
    let mut slots: Vec<Option<T>> = parts.into_iter().map(|(_, _, item)| Some(item)).collect();
    order.into_iter().filter_map(|i| slots.get_mut(i).and_then(Option::take)).collect()
}

pub(crate) fn items(pages: &[Page]) -> Vec<Item<'_>> {
    let body = body_size(pages);
    let mut out = Vec::new();
    for (i, p) in pages.iter().enumerate() {
        if i > 0 {
            out.push(Item::PageBreak);
        }
        out.extend(page_items(p, body, &[]));
    }
    out
}

/// One page's [`items`], leaving out the blocks `skip` marks (a page's header and footer lines,
/// which a writer places on the page itself). `body` is the document's body text size.
pub(crate) fn page_items<'a>(p: &'a Page, body: f64, skip: &[bool]) -> Vec<Item<'a>> {
    let (mut tables, mut consumed) = tables(&p.blocks, &p.rules);
    for (c, s) in consumed.iter_mut().zip(skip) {
        *c |= *s;
    }
    tables.extend(centred_columns(&p.blocks, &mut consumed));
    tables.extend(side_by_side(&p.blocks, &mut consumed));
    // A paragraph sits where its first run does: its other runs follow along its line and the
    // lines it wraps onto.
    let mut parts: Vec<([f64; 4], f64, Item)> = flowing_paragraphs(&p.blocks, &consumed, body)
        .into_iter()
        .filter_map(|runs| {
            let first = runs.first()?.block;
            let x1 = runs.iter().map(|r| r.block.rect[2]).fold(first.rect[2], f64::max);
            let lvl = para_level(&runs, body);
            Some(([first.rect[0], first.rect[1], x1, first.rect[3]], first.size, Item::Para(runs, lvl)))
        })
        .collect();
    parts.extend(tables.into_iter().map(|t| (t.rect, body, Item::Table(t))));
    parts.extend(p.images.iter().map(|im| (im.rect, (im.rect[3] - im.rect[1]).max(body), Item::Img(im))));
    reading_order(p, parts)
}
