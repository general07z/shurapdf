use super::as_html::language_tag;
use super::flow::{ListKind, list_marker, number_marker};
use super::layout::{Block, Cell, Image, Item, Page, Run, Table, body_size, line_pitch, page_items, reading_order};
use craft_opc::{PackageOut, RT_BASE, RelOut, RelsOut};
use craft_xml::{Writer, esc, esc_attr};

pub(crate) fn core_properties_xml(title: &str) -> Vec<u8> {
    let mut w = Writer::document();
    w.open(
        "cp:coreProperties",
        &[("xmlns:cp", "http://schemas.openxmlformats.org/package/2006/metadata/core-properties"), ("xmlns:dc", "http://purl.org/dc/elements/1.1/")],
    );
    w.leaf("dc:title", &[], title);
    w.into_bytes()
}

pub(crate) fn image_mime(ext: &str) -> &'static str {
    match ext.to_ascii_lowercase().as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" | "jpe" => "image/jpeg",
        "gif" => "image/gif",
        "bmp" => "image/bmp",
        "tif" | "tiff" => "image/tiff",
        "webp" => "image/webp",
        _ => "application/octet-stream",
    }
}

/// A colour's 8-bit sRGB components (NaN and out-of-range values clamp; NaN reads as 0).
pub(crate) fn rgb8(c: [f64; 3]) -> [u8; 3] {
    // The value is clamped to 0..=255 before the cast, so it cannot truncate.
    c.map(|v| if v.is_finite() { (v.clamp(0.0, 1.0) * 255.0).round() as u8 } else { 0 })
}

/// The colour as `RRGGBB`, or `None` for black (the default every format already uses).
pub(crate) fn hex(c: [f64; 3]) -> Option<String> {
    let [r, g, b] = rgb8(c);
    (r | g | b != 0).then(|| format!("{r:02X}{g:02X}{b:02X}"))
}

/// Arabic and Hebrew letters (and the Arabic presentation forms): right-to-left script.
fn is_rtl_letter(c: char) -> bool {
    matches!(u32::from(c), 0x0591..=0x05F4 | 0x0600..=0x06FF | 0x0750..=0x077F | 0x0870..=0x08FF | 0xFB1D..=0xFDFF | 0xFE70..=0xFEFC)
        && c.is_alphabetic()
}

/// Whether `text` reads right to left: it has more Arabic or Hebrew letters than other letters.
pub(crate) fn reads_rtl(text: &str) -> bool {
    let (rtl, other) =
        text.chars().filter(|c| c.is_alphabetic()).fold((0usize, 0usize), |(r, o), c| if is_rtl_letter(c) { (r + 1, o) } else { (r, o + 1) });
    rtl > other
}

/// The paragraph properties that make Word lay out a right-to-left paragraph (`<w:bidi/>`).
fn bidi_ppr(rtl: bool) -> &'static str {
    if rtl { "<w:bidi/>" } else { "" }
}

/// A formatted text run (shared by paragraphs and table cells). Word applies the complex-script
/// size, bold and italic (`szCs`, `bCs`, `iCs`) to Arabic and Hebrew, not the plain ones, so both
/// are written; a run with right-to-left letters is marked `rtl`. A named `font` is set for every
/// script slot (`ascii`, `hAnsi`, `cs`, `eastAsia`): Word draws Arabic in the `cs` font, so naming
/// only the Latin one would leave Arabic in the default font.
fn run_xml(text: &str, font: &str, size: f64, bold: bool, italic: bool, color: [f64; 3]) -> String {
    let mut rpr = String::new();
    if !font.is_empty() {
        let f = esc_attr(font);
        rpr.push_str(&format!("<w:rFonts w:ascii=\"{f}\" w:hAnsi=\"{f}\" w:cs=\"{f}\" w:eastAsia=\"{f}\"/>"));
    }
    if bold {
        rpr.push_str("<w:b/><w:bCs/>");
    }
    if italic {
        rpr.push_str("<w:i/><w:iCs/>");
    }
    if let Some(h) = hex(color) {
        rpr.push_str(&format!("<w:color w:val=\"{h}\"/>"));
    }
    let half_points = if size.is_finite() { (size * 2.0).round().clamp(2.0, 3276.0) as i64 } else { 24 };
    rpr.push_str(&format!("<w:sz w:val=\"{half_points}\"/><w:szCs w:val=\"{half_points}\"/>"));
    if text.chars().any(is_rtl_letter) {
        rpr.push_str("<w:rtl/>");
    }
    format!("<w:r><w:rPr>{rpr}</w:rPr><w:t xml:space=\"preserve\">{}</w:t></w:r>", esc(text))
}

/// A paragraph's runs in reading order. Runs come in left-to-right page order; in a right-to-left
/// paragraph Word wants them in reading order, so the order is reversed, except that a stretch of
/// left-to-right runs (Latin words, numbers) keeps its own order. The word spaces the page showed
/// between neighbours stay between the same neighbours.
fn runs_in_reading_order<'a>(runs: &'a [Run<'a>], rtl: bool) -> Vec<(String, &'a Block)> {
    if !rtl {
        return runs.iter().map(|r| (r.text.clone(), r.block)).collect();
    }
    // A paragraph joined from several lines is read line by line, top to bottom: only each line's
    // runs are put in right-to-left order. The space that ended a line stays at its end.
    let mut lines: Vec<&'a [Run<'a>]> = Vec::new();
    let mut start = 0;
    for i in 1..=runs.len() {
        let breaks = i == runs.len() || runs.get(i - 1).zip(runs.get(i)).is_some_and(|(a, b)| !super::flow::on_one_line(a.block.rect, b.block.rect));
        if breaks {
            lines.extend(runs.get(start..i));
            start = i;
        }
    }
    if lines.len() > 1 {
        let mut out = Vec::with_capacity(runs.len());
        for (k, line) in lines.iter().enumerate() {
            let mut read = line_in_reading_order(line);
            // The word space between two lines follows the end of the earlier one.
            if k + 1 < lines.len()
                && let Some((text, _)) = read.last_mut()
                && !text.ends_with(char::is_whitespace)
                && line.last().is_some_and(|r| r.text.ends_with(' '))
            {
                text.push(' ');
            }
            out.extend(read);
        }
        return out;
    }
    line_in_reading_order(runs)
}

/// One right-to-left line's runs (left to right on the page) in reading order.
fn line_in_reading_order<'a>(runs: &'a [Run<'a>]) -> Vec<(String, &'a Block)> {
    // Each run's text without the separating space, and whether a space followed it on the page.
    let parts: Vec<(&str, bool, &Block)> = runs.iter().map(|r| (r.text.trim_end_matches(' '), r.text.ends_with(' '), r.block)).collect();
    let ltr = |t: &str| !t.chars().any(is_rtl_letter) && t.chars().any(char::is_alphanumeric);
    // Groups of page-order indices: a right-to-left run alone, consecutive left-to-right runs together.
    let mut groups: Vec<Vec<usize>> = Vec::new();
    for (i, (t, _, _)) in parts.iter().enumerate() {
        let joins = ltr(t) && groups.last().and_then(|g| g.last()).is_some_and(|&j| parts.get(j).is_some_and(|p| ltr(p.0)));
        match groups.last_mut() {
            Some(g) if joins => g.push(i),
            _ => groups.push(vec![i]),
        }
    }
    let spaced_after = |i: usize| parts.get(i).is_some_and(|p| p.1);
    let mut out: Vec<(String, &Block)> = Vec::with_capacity(parts.len());
    // Groups in reading order: right to left. Inside a group runs keep page order, and a space
    // after one of them is the space before its right neighbour, the next run read. Between
    // groups, the next one read is the group to the left: the space between them on the page
    // followed that group's last run.
    for (g, group) in groups.iter().enumerate().rev() {
        for (k, &i) in group.iter().enumerate() {
            let Some(&(text, _, block)) = parts.get(i) else { continue };
            let spaced = if k + 1 < group.len() {
                spaced_after(i)
            } else {
                g.checked_sub(1).and_then(|left| groups.get(left)).and_then(|left| left.last()).is_some_and(|&j| spaced_after(j))
            };
            out.push((if spaced { format!("{text} ") } else { text.to_owned() }, block));
        }
    }
    out
}

/// One Word table: when the page's rules draw its grid, single inside borders and single outer
/// borders on the edges they rule; explicit absent borders otherwise (alignment alone cannot
/// prove PDF rules), a grid sized from the detected column
/// edges, `gridSpan` for spanning cells, empty cells for holes. A right-to-left table
/// ([`Table::rtl`]) is written as Word keeps one (`bidiVisual`): its first column on the right, and
/// its columns, cells and side borders listed from the right. A centred cell is centred.
#[cfg(test)]
pub(crate) fn docx_table(t: &Table) -> String {
    docx_table_in(t, None)
}

/// [`docx_table`] in a text column (`column`: its left and right edges in points), indented from
/// the column's start edge (the right for a right-to-left table) to where the page draws the table.
fn docx_table_in(t: &Table, column: Option<[f64; 2]>) -> String {
    let mut edges = t.cols.clone();
    edges.push(t.rect[2]);
    let mut widths: Vec<i64> = edges.windows(2).map(|w| ((w[1] - w[0]).max(20.0) * 20.0).round().clamp(60.0, 31680.0) as i64).collect();
    let [top, mut left, bottom, mut right] = t.ruled.unwrap_or_default();
    if t.rtl {
        widths.reverse();
        // A right-to-left table's start border is its right one, as in a right-to-left paragraph.
        std::mem::swap(&mut left, &mut right);
    }
    let mut s = String::from("<w:tbl><w:tblPr>");
    if t.rtl {
        s.push_str("<w:bidiVisual/>");
    }
    s.push_str("<w:tblW w:w=\"0\" w:type=\"auto\"/>");
    let inset = column.map(|[left, right]| if t.rtl { right - t.rect[2] } else { t.rect[0] - left }).filter(|d| d.is_finite() && *d > 1.0);
    if let Some(d) = inset {
        s.push_str(&format!("<w:tblInd w:w=\"{}\" w:type=\"dxa\"/>", (d * 20.0).round().min(31680.0) as i64));
    }
    s.push_str("<w:tblBorders>");
    let layout = "<w:tblLayout w:type=\"fixed\"/>";
    let inside = t.ruled.is_some();
    for (edge, drawn) in [("top", top), ("left", left), ("bottom", bottom), ("right", right), ("insideH", inside), ("insideV", inside)] {
        if drawn {
            s.push_str(&format!("<w:{edge} w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"auto\"/>"));
        } else {
            s.push_str(&format!("<w:{edge} w:val=\"nil\"/>"));
        }
    }
    // Fixed widths: the columns are the page's, not refitted to their text.
    s.push_str(&format!("</w:tblBorders>{layout}</w:tblPr><w:tblGrid>"));
    for w in &widths {
        s.push_str(&format!("<w:gridCol w:w=\"{w}\"/>"));
    }
    s.push_str("</w:tblGrid>");
    for (r, row) in t.rows.iter().enumerate() {
        s.push_str("<w:tr>");
        // The row's height on the page, as its least: a ruled grid keeps its rows' heights.
        if let Some(h) = t.heights.get(r).filter(|h| h.is_finite() && **h > 0.0) {
            s.push_str(&format!("<w:trPr><w:trHeight w:val=\"{}\" w:hRule=\"atLeast\"/></w:trPr>", (h * 20.0).round().min(31680.0) as i64));
        }
        let mut column = 0usize;
        let cells: Vec<&Cell> = if t.rtl { row.iter().rev().collect() } else { row.iter().collect() };
        for c in cells {
            let span = if c.span > 1 { format!("<w:gridSpan w:val=\"{}\"/>", c.span) } else { String::new() };
            // A cell merged down a column: the first holds the text, the rest continue it.
            let span = match c.vmerge {
                Some(true) => format!("{span}<w:vMerge w:val=\"restart\"/>"),
                Some(false) => format!("{span}<w:vMerge/>"),
                None => span,
            };
            let w: i64 = widths.iter().skip(column).take(c.span).sum();
            // A cell that starts a row below the others keeps that space above its text.
            // No space after (the default paragraph style's 6 pt would make every row taller than
            // the page's).
            let before = if c.before.is_finite() && c.before > 0.5 { (c.before * 20.0).round().min(31680.0) as i64 } else { 0 };
            let before = format!("<w:spacing w:before=\"{before}\" w:after=\"0\"/>");
            let ppr = format!("{}{before}{}", bidi_ppr(reads_rtl(&c.text)), if c.centred { "<w:jc w:val=\"center\"/>" } else { "" });
            s.push_str(&format!(
                "<w:tc><w:tcPr><w:tcW w:w=\"{w}\" w:type=\"dxa\"/>{span}</w:tcPr><w:p>{}{}</w:p></w:tc>",
                if ppr.is_empty() { String::new() } else { format!("<w:pPr>{ppr}</w:pPr>") },
                // An empty cell (a gap between side-by-side blocks) is an empty paragraph, without a run.
                if c.text.is_empty() { String::new() } else { run_xml(&c.text, &c.font, c.size, c.bold, c.italic, c.color) }
            ));
            column = column.saturating_add(c.span);
        }
        // Pad the grid so every row covers all columns (Word rejects short rows).
        for _ in column..t.cols.len() {
            s.push_str("<w:tc><w:tcPr><w:tcW w:w=\"0\" w:type=\"auto\"/></w:tcPr><w:p/></w:tc>");
        }
        s.push_str("</w:tr>");
    }
    s.push_str("</w:tbl>");
    s
}

/// Pages with rotated text, or text that actually overlaps an image or an oversized
/// (watermark-like) text block, cannot be put in paragraph flow without changing their layout.
/// Keep those pages as editable, absolutely positioned text boxes. Every other page, including
/// one with a logo or a big title that sits clear of the text, flows as paragraphs and tables.
fn positioned(page: &Page) -> bool {
    if page.blocks.iter().any(|b| b.rotation.abs() > 0.1) {
        return true;
    }
    let body = body_size(std::slice::from_ref(page)).max(1.0);
    let overlays = page
        .images
        .iter()
        .map(|im| (im.rect, None))
        .chain(page.blocks.iter().enumerate().filter(|(_, b)| b.size >= 2.0 * body).map(|(i, b)| (b.rect, Some(i))));
    // Bound the pairwise test on hostile pages (many overlays times many blocks): past the
    // budget, keep the default flowing layout.
    let mut budget: usize = 1_000_000;
    for (r, own) in overlays {
        for (i, b) in page.blocks.iter().enumerate() {
            if budget == 0 {
                return false;
            }
            budget -= 1;
            if Some(i) != own && overlaps(r, b.rect) {
                return true;
            }
        }
    }
    false
}

/// Whether two [x0, y0, x1, y1] boxes share more than a hairline (0.5 pt each way); boxes that
/// only touch, or hostile non-finite coordinates, do not count.
fn overlaps(a: [f64; 4], b: [f64; 4]) -> bool {
    let w = a[2].min(b[2]) - a[0].max(b[0]);
    let h = a[3].min(b[3]) - a[1].max(b[1]);
    w.is_finite() && h.is_finite() && w > 0.5 && h > 0.5
}

/// Bound every value written into a shape's style, including hostile PDF coordinates.
fn layout_number(n: f64) -> f64 {
    if n.is_finite() { n.clamp(-1584.0, 1584.0) } else { 0.0 }
}

/// Most images a Word export embeds, and most image bytes (the zip writer has 32-bit sizes and
/// a 16-bit entry count; a hostile PDF must not be able to overflow them).
pub(crate) const MAX_MEDIA: usize = 1000;

const MAX_MEDIA_BYTES: usize = 512 << 20;

/// Whether `im` can still be embedded: it has data, and the package stays within its limits.
fn room_for(media: &[(String, &Image)], im: &Image) -> bool {
    !im.bytes.is_empty()
        && media.len() < MAX_MEDIA
        && media.iter().map(|(_, m)| m.bytes.len()).fold(im.bytes.len(), usize::saturating_add) <= MAX_MEDIA_BYTES
}

/// Points as EMU (12700 per point); non-finite values are 0.
fn emu(pt: f64) -> i64 {
    if pt.is_finite() { (pt * 12700.0).round() as i64 } else { 0 }
}

/// The `a:graphic` of one picture (DrawingML), rotated by `rotation` degrees when given.
fn picture_xml(n: usize, name: &str, (cx, cy): (i64, i64), rotation: Option<f64>) -> String {
    let rot = rotation.map_or(String::new(), |r| format!(" rot=\"{}\"", (r * 60000.0).round() as i64));
    format!(
        "<wp:docPr id=\"{n}\" name=\"Picture {n}\"/><wp:cNvGraphicFramePr/>\
<a:graphic xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\"><a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/picture\">\
<pic:pic xmlns:pic=\"http://schemas.openxmlformats.org/drawingml/2006/picture\"><pic:nvPicPr><pic:cNvPr id=\"{n}\" name=\"{name}\"/><pic:cNvPicPr/></pic:nvPicPr>\
<pic:blipFill><a:blip r:embed=\"rIdImg{n}\"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill>\
<pic:spPr><a:xfrm{rot}><a:off x=\"0\" y=\"0\"/><a:ext cx=\"{cx}\" cy=\"{cy}\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></pic:spPr></pic:pic>\
</a:graphicData></a:graphic>"
    )
}

fn positioned_page<'a>(page: &'a Page, media: &mut Vec<(String, &'a Image)>, shape_id: &mut usize) -> String {
    // One 1 pt paragraph anchors the whole page. Shapes never reserve body space, so even a
    // page-sized watermark cannot push the invoice footer onto another page.
    let mut s = String::from("<w:p><w:pPr><w:spacing w:before=\"0\" w:after=\"0\" w:line=\"20\" w:lineRule=\"exact\"/></w:pPr>");
    let body = body_size(std::slice::from_ref(page)).max(1.0);
    // Rotated pages are positioned shapes, so paragraph flow never orders them. Emit the
    // text boxes in reading order; the file's block order is not the reading order.
    let blocks = reading_order(page, page.blocks.iter().map(|b| (b.rect, b.size, b)).collect());
    for b in blocks {
        s.push_str(&positioned_text(page, b, body, shape_id));
    }
    for im in &page.images {
        s.push_str(&anchored_picture(page, im, media, shape_id));
    }
    s.push_str("</w:p>");
    s
}

/// A text box fixed where `page` draws `b` (relative to the page, taking no room in the flow), as a
/// run to put in any paragraph on that page. `body` is the page's body text size: a block twice as
/// large (a watermark) goes behind the text.
fn positioned_text(page: &Page, b: &Block, body: f64, shape_id: &mut usize) -> String {
    *shape_id = shape_id.saturating_add(1);
    let rotation = layout_number(-b.rotation).rem_euclid(360.0);
    let (sin, cos) = rotation.to_radians().sin_cos();
    let (bw, bh) = (layout_number(b.rect[2] - b.rect[0]).max(1.0), layout_number(b.rect[3] - b.rect[1]).max(1.0));
    let h = if b.rotation.abs() > 0.1 { layout_number(b.size).max(1.0) } else { bh };
    // Recover the unrotated width from the axis-aligned box. Use the larger axis so
    // quarter turns and 45-degree watermarks do not divide by (nearly) zero.
    let w = if b.rotation.abs() <= 0.1 {
        bw
    } else if cos.abs() >= sin.abs() {
        (bw - h * sin.abs()) / cos.abs()
    } else {
        (bh - h * cos.abs()) / sin.abs()
    };
    let w = layout_number(w).max(1.0);
    let (x, y) = (layout_number(b.rect[0] + (bw - w) / 2.0), layout_number(page.height - b.rect[3] + (bh - h) / 2.0));
    let z = if b.size >= 2.0 * body { -2 } else { 1 };
    let style = format!(
        "position:absolute;margin-left:{x:.3}pt;margin-top:{y:.3}pt;width:{w:.3}pt;height:{h:.3}pt;rotation:{rotation:.3};z-index:{z};mso-position-horizontal-relative:page;mso-position-vertical-relative:page"
    );
    format!(
        "<w:r><w:pict><v:rect id=\"Text{}\" style=\"{style}\" filled=\"f\" stroked=\"f\"><v:textbox inset=\"0,0,0,0\" style=\"mso-fit-shape-to-text:t\"><w:txbxContent><w:p><w:pPr>{}<w:spacing w:before=\"0\" w:after=\"0\"/></w:pPr>{}</w:p></w:txbxContent></v:textbox><w10:wrap type=\"none\"/></v:rect></w:pict></w:r>",
        shape_id,
        bidi_ppr(reads_rtl(&b.text)),
        run_xml(&b.text, &b.font, b.size, b.bold, b.italic, b.color)
    )
}

/// A picture fixed where `page` draws it (a DrawingML anchor, relative to the page, behind the text
/// and taking no room in the flow), as a run to put in any paragraph on that page; empty when the
/// document has no more room for pictures.
fn anchored_picture<'a>(page: &Page, im: &'a Image, media: &mut Vec<(String, &'a Image)>, shape_id: &mut usize) -> String {
    let mut s = String::new();
    {
        if !room_for(media, im) {
            return s;
        }
        *shape_id = shape_id.saturating_add(1);
        let n = media.len().saturating_add(1);
        let (w, h) = (layout_number(im.size[0]).max(1.0), layout_number(im.size[1]).max(1.0));
        let (x, y) = (layout_number((im.rect[0] + im.rect[2] - w) / 2.0), layout_number(page.height - (im.rect[1] + im.rect[3] + h) / 2.0));
        let rotation = layout_number(-im.rotation).rem_euclid(360.0);
        let name = format!("image{n}.{}", im.ext);
        let pic = picture_xml(n, &name, (emu(w), emu(h)), Some(rotation));
        // A DrawingML anchor, the way Word itself stores a picture placed behind text: a VML
        // rectangle with an image does not show the picture.
        s.push_str(&format!(
            "<w:r><w:drawing><wp:anchor distT=\"0\" distB=\"0\" distL=\"0\" distR=\"0\" simplePos=\"0\" relativeHeight=\"{}\" behindDoc=\"1\" locked=\"0\" layoutInCell=\"1\" allowOverlap=\"1\">\
<wp:simplePos x=\"0\" y=\"0\"/><wp:positionH relativeFrom=\"page\"><wp:posOffset>{}</wp:posOffset></wp:positionH><wp:positionV relativeFrom=\"page\"><wp:posOffset>{}</wp:posOffset></wp:positionV>\
<wp:extent cx=\"{}\" cy=\"{}\"/><wp:effectExtent l=\"0\" t=\"0\" r=\"0\" b=\"0\"/><wp:wrapNone/>",
            n.saturating_add(1),
            emu(x),
            emu(y),
            emu(w),
            emu(h),
        ));
        s.push_str(&pic);
        s.push_str("</wp:anchor></w:drawing></w:r>");
        media.push((name, im));
    }
    s
}

/// Which of a flowing page's text blocks are bands of the page rather than of its body: a line in
/// the bottom tenth of the page, no larger than the body text, below all its other text and lines by
/// half a line or more (a page number, "Page 1 of 13"). Word keeps such a line in a footer; here it is
/// a text box fixed where the page draws it, so a few points more body in Word's own line heights
/// cannot push it, and the page break after it, onto a page of its own. None on a page whose text
/// runs past its edges. A title at the top of a page stays in the flow.
fn text_bands(page: &Page) -> Vec<bool> {
    let (w, h) = (page.width, page.height);
    let within =
        |b: &Block| b.rect.iter().all(|v| v.is_finite()) && b.rect[0] >= -1.0 && b.rect[1] >= -1.0 && b.rect[2] <= w + 1.0 && b.rect[3] <= h + 1.0;
    if !(h.is_finite() && h > 0.0) || !page.blocks.iter().all(within) {
        return vec![false; page.blocks.len()];
    }
    let body = body_size(std::slice::from_ref(page));
    let foot = |b: &Block| b.rotation.abs() <= 0.1 && b.rect[3] <= h * 0.1 && b.size <= body * 1.05;
    // The lowest of the rest: text outside the footer zone, and the ruled lines.
    let lowest = page.blocks.iter().filter(|b| !foot(b)).map(|b| b.rect[1]).chain(page.rules.iter().map(|r| r[1])).fold(f64::INFINITY, f64::min);
    page.blocks.iter().map(|b| foot(b) && b.rect[3] <= lowest - b.size * 0.5).collect()
}

/// Which of a flowing page's pictures are bands of the page rather than of its text: wholly above
/// its first row of text (a letterhead) or below its last (a footer band), or any picture of a page
/// without text. Word keeps such a picture in a header or footer; here it is fixed where the page
/// draws it, so it takes no room in the flow and cannot push the text, or itself, onto another page.
fn page_bands(page: &Page) -> Vec<bool> {
    let text = page
        .blocks
        .iter()
        .map(|b| b.rect)
        .filter(|r| r.iter().all(|v| v.is_finite()))
        .reduce(|a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]);
    page.images
        .iter()
        .map(|im| match text {
            Some(t) => im.rect[1] >= t[3] - 1.0 || im.rect[3] <= t[1] + 1.0,
            None => true,
        })
        .collect()
}

fn word_page_size(page: &Page) -> (i64, i64) {
    let twips = |pt: f64| if pt.is_finite() { (pt * 20.0).round().clamp(144.0, 31680.0) as i64 } else { 12240 };
    (twips(page.width), twips(page.height))
}

fn section(page: &Page) -> String {
    let (pw, ph) = word_page_size(page);
    let [top, right, bottom, left] = margins(page);
    format!(
        "<w:sectPr><w:type w:val=\"nextPage\"/><w:pgSz w:w=\"{pw}\" w:h=\"{ph}\"/><w:pgMar w:top=\"{top}\" w:right=\"{right}\" w:bottom=\"{bottom}\" w:left=\"{left}\" w:header=\"{}\" w:footer=\"{}\" w:gutter=\"0\"/></w:sectPr>",
        top / 2,
        bottom / 2
    )
}

/// The box a flowing page's content fills, [x0, y0, x1, y1] in points (y up): across, its text
/// column (a letterhead or a footer band drawn across the page is not the column, so pictures count
/// only on a page without text); down, its text and pictures, which flow together. `None` for a page
/// with neither.
fn content_box(page: &Page) -> Option<[f64; 4]> {
    let union = |rects: &mut dyn Iterator<Item = [f64; 4]>| {
        rects
            .filter(|r| r.iter().all(|v| v.is_finite()) && r[2] > r[0] && r[3] >= r[1])
            .reduce(|a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])])
    };
    // The page's bands are fixed to the page ([`page_bands`], [`text_bands`]): only the text and the
    // pictures in the flow count.
    let text_band = text_bands(page);
    let text = union(&mut page.blocks.iter().zip(&text_band).filter(|(_, band)| !**band).map(|(b, _)| b.rect));
    let bands = page_bands(page);
    let flowing = page.images.iter().zip(&bands).filter(|(_, band)| !**band).map(|(i, _)| i.rect);
    let all = union(&mut page.blocks.iter().zip(&text_band).filter(|(_, band)| !**band).map(|(b, _)| b.rect).chain(flowing));
    // Across: the text's column. Down: everything, as the pictures flow with the text.
    match (text, all) {
        (Some(t), Some(a)) => Some([t[0], a[1], t[2], a[3]]),
        (_, all) => all,
    }
}

/// A page's margins in twips (top, right, bottom, left): where its content starts on the PDF page, so
/// Word wraps the text in the same column, at least a quarter inch and at most a third of the page;
/// an eighth of the page (at most an inch) for a page with no content.
fn margins(page: &Page) -> [i64; 4] {
    let (pw, ph) = word_page_size(page);
    let (mx, my) = ((pw / 8).min(1440), (ph / 8).min(1440));
    // Content past the page's edges says nothing about its margins.
    let Some(c) = content_box(page).filter(|c| c[0] >= -1.0 && c[1] >= -1.0 && c[2] <= page.width + 1.0 && c[3] <= page.height + 1.0) else {
        return [my, mx, my, mx];
    };
    let twips = |pt: f64, page: i64| {
        let (least, most) = (360.min(page / 8), (page / 3).max(1));
        ((pt * 20.0).round().max(0.0) as i64).clamp(least.min(most), most)
    };
    // Below the text, the page is the text's down to its footer band, if one is fixed under it
    // ([`page_bands`]): the room Word's footer area leaves, so a few points more text in Word's own
    // line heights than on the PDF page still fit.
    let foot = page
        .images
        .iter()
        .zip(page_bands(page))
        .filter(|(im, band)| *band && im.rect[3] <= c[1] + 1.0 && im.rect[3].is_finite())
        .map(|(im, _)| im.rect[3])
        .chain(page.blocks.iter().zip(text_bands(page)).filter(|(b, band)| *band && b.rect[3] <= c[1] + 1.0).map(|(b, _)| b.rect[3]))
        .fold(f64::NEG_INFINITY, f64::max);
    let bottom_edge = if foot.is_finite() { foot } else { c[1] };
    let [top, right, bottom, left] = [twips(page.height - c[3], ph), twips(page.width - c[2], pw), twips(bottom_edge, ph), twips(c[0], pw)];
    // Where short content ends says nothing of the page's margin: a memo that ends halfway down,
    // or whose lines all stop short of one side, keeps a margin no wider than the opposite one (or
    // an inch), so text added in Word still has the page.
    [top, right.min(left.max(1440)), bottom.min(top.max(1440)), left.min(right.max(1440))]
}

/// The paragraph properties that place a flowing paragraph whose text fills `rect` as the PDF does,
/// within the text column from `column[0]` to `column[1]` (points): `spacing` before it (`before`
/// points), then from its start edge (the right in a right-to-left paragraph) an indent when it
/// starts away from the column's edge, and its alignment: justified when it is several rows that fill
/// the column, centred when it is clear of both edges by about as much, at the end edge when only
/// that one is reached. Word reads `left`/`right` alignment and indents from the start edge in a
/// right-to-left paragraph, as it does `start`/`end`.
/// `pitch` (points, 0 for none) is the distance between its rows' baselines, written as an "at least"
/// line spacing: the rows keep the PDF's spacing, and a taller face on the reader's machine still
/// fits. A list item (`hanging`: its text's indent and its marker's hang, in twips) hangs its
/// marker at that indent instead of taking one from its place.
fn placement(rect: [f64; 4], column: [f64; 2], size: f64, rtl: bool, before: f64, pitch: f64, hanging: Option<(i64, i64)>) -> String {
    let tol = if size.is_finite() { (size * 0.75).clamp(3.0, 12.0) } else { 6.0 };
    let (left_gap, right_gap) = (rect[0] - column[0], column[1] - rect[2]);
    let (start, end) = if rtl { (right_gap, left_gap) } else { (left_gap, right_gap) };
    let rows = size.is_finite() && size > 0.0 && rect[3] - rect[1] > size * 1.6;
    let twips = |pt: f64| if pt.is_finite() { (pt * 20.0).round().clamp(0.0, 31680.0) as i64 } else { 0 };
    let line = if pitch.is_finite() && pitch > 0.0 {
        format!(" w:line=\"{}\" w:lineRule=\"atLeast\"", twips(pitch).clamp(20, 31680))
    } else {
        String::new()
    };
    let mut s = format!("<w:spacing w:before=\"{}\" w:after=\"0\"{line}/>", twips(before));
    if let Some((left, hang)) = hanging {
        s.push_str(&format!("<w:ind w:left=\"{left}\" w:hanging=\"{hang}\"/>"));
    }
    if !(start.is_finite() && end.is_finite()) {
        return s;
    }
    if start <= tol && end <= tol {
        if rows {
            s.push_str("<w:jc w:val=\"both\"/>");
        }
    } else if start > tol && end > tol && (start - end).abs() <= tol {
        // A centred paragraph of several rows keeps its width, so Word breaks its rows where the
        // page does rather than filling the column (a heading over two lines would take one).
        if rows {
            s.push_str(&format!("<w:ind w:left=\"{}\" w:right=\"{}\"/>", twips(start.min(end)), twips(start.min(end))));
        }
        s.push_str("<w:jc w:val=\"center\"/>");
    } else if end <= tol {
        s.push_str("<w:jc w:val=\"right\"/>");
    } else if start > tol && hanging.is_none() {
        s.push_str(&format!("<w:ind w:left=\"{}\"/>", twips(start)));
    }
    s
}

/// What a page's text says about its rows, by text size: the line pitch of its paragraphs of several
/// rows, and the glyph height of its rows.
struct PageRows {
    /// (size, pitch) of each block of several rows.
    pitches: Vec<(f64, f64)>,
    /// (size, height) of each block of one row.
    glyphs: Vec<(f64, f64)>,
}

impl PageRows {
    /// The median of `values` for text of about `size` (within half a point).
    fn median(values: &[(f64, f64)], size: f64) -> Option<f64> {
        let mut near: Vec<f64> = values.iter().filter(|(s, _)| (s - size).abs() <= 0.5).map(|(_, v)| *v).collect();
        near.sort_by(f64::total_cmp);
        near.get(near.len() / 2).copied()
    }

    /// The line pitch of the page's paragraphs of several rows in `size`, 0 when it has none.
    fn pitch(&self, size: f64) -> f64 {
        Self::median(&self.pitches, size).unwrap_or(0.0)
    }

    /// The height of a row's glyphs in `size`: the page's one-row text's, or the size itself.
    fn glyphs(&self, size: f64) -> f64 {
        Self::median(&self.glyphs, size).unwrap_or(size)
    }
}

fn page_rows(page: &Page) -> PageRows {
    let finite = |b: &&Block| b.size.is_finite() && b.size > 0.0 && b.rect.iter().all(|v| v.is_finite());
    PageRows {
        pitches: page.blocks.iter().filter(finite).filter(|b| b.line_pitch > 0.0).map(|b| (b.size, b.line_pitch)).collect(),
        // A row's glyph height: a one-row block's height, or a block of several rows' height less
        // its line steps (its rows are its height over its pitch, about).
        glyphs: page
            .blocks
            .iter()
            .filter(finite)
            .filter_map(|b| {
                let h = b.rect[3] - b.rect[1];
                if b.line_pitch <= 0.0 {
                    return (h <= b.size * 1.6).then_some((b.size, h));
                }
                let rows = (h / b.line_pitch).round().max(1.0);
                let g = h - (rows - 1.0) * b.line_pitch;
                (g >= b.size * 0.5 && g <= b.size * 2.0).then_some((b.size, g))
            })
            .collect(),
    }
}

/// The line spacing of a paragraph: its blocks' own, or that of its runs on different rows (a
/// paragraph joined from wrapped lines).
fn paragraph_pitch(runs: &[Run]) -> f64 {
    if let Some(p) = runs.iter().map(|r| r.block.line_pitch).find(|p| p.is_finite() && *p > 0.0) {
        return p;
    }
    let size = runs.iter().map(|r| r.block.size).find(|s| s.is_finite() && *s > 0.0).unwrap_or(12.0);
    line_pitch(&runs.iter().map(|r| r.block.rect).collect::<Vec<_>>(), size)
}

/// Most list levels Word has (`w:ilvl` 0 to 8).
const LIST_LEVELS: usize = 9;

/// One list of a Word document, as its levels: each the indent its markers start at (points from
/// the column's start edge), the marker kind its numbered or bulleted items have (none until one
/// comes), and the number its first such item has.
#[derive(Default)]
struct List {
    levels: Vec<(f64, Option<ListKind>, u32)>,
}

/// The lists of a Word document. Each list is one numbering instance (`w:num`) with a definition
/// of its own (`w:abstractNum`) that has a level for each indent its items start at: an item set in
/// further than the one before is a sub-item, numbered on a level of its own that Word restarts
/// under each parent item.
#[derive(Default)]
struct Lists {
    lists: Vec<List>,
    /// The list the last paragraph belonged to (an index into `lists`), which the next item continues.
    open: Option<usize>,
}

impl Lists {
    /// The `w:numId` and `w:ilvl` of a list item whose marker starts `indent` points from the
    /// column's start edge: `kind` and `number` for a numbered or bulleted one, `None` for one whose
    /// marker stays typed (it has a level, keeps the list open, and gets no numbering). An item
    /// starting less far in than the list's first level, or whose level already numbers another
    /// kind of marker, starts a new list. `size` is the item's text size (the indent tolerance).
    fn item(&mut self, kind: Option<ListKind>, number: u32, indent: f64, size: f64) -> Option<(usize, usize)> {
        let tol = if size.is_finite() { (size * 0.75).clamp(3.0, 12.0) } else { 6.0 };
        let fits = |list: &List| -> Option<usize> {
            let first = list.levels.first()?.0;
            if indent < first - tol {
                return None;
            }
            match list.levels.iter().position(|(at, _, _)| (at - indent).abs() <= tol) {
                Some(level) => list.levels.get(level).is_some_and(|(_, k, _)| kind.is_none() || k.is_none() || *k == kind).then_some(level),
                // Deeper than its deepest level: a new one, up to Word's nine.
                None => (list.levels.last().is_some_and(|(at, _, _)| indent > *at) && list.levels.len() < LIST_LEVELS).then_some(list.levels.len()),
            }
        };
        let (at, level) = match self.open.and_then(|i| self.lists.get(i).and_then(fits).map(|level| (i, level))) {
            Some(found) => found,
            None => {
                self.lists.push(List::default());
                (self.lists.len() - 1, 0)
            }
        };
        self.open = Some(at);
        let list = self.lists.get_mut(at)?;
        // Deeper levels stay defined for the items already on them; Word restarts their numbers
        // under each item of a shallower level.
        if level == list.levels.len() {
            list.levels.push((indent, None, 1));
        }
        let slot = list.levels.get_mut(level)?;
        if let Some(kind) = kind
            && slot.1.is_none()
        {
            *slot = (slot.0, Some(kind), number.max(1));
        }
        kind.map(|_| (at + 1, level))
    }

    /// `numbering.xml`, or `None` when the document has no numbered or bulleted item.
    fn xml(&self) -> Option<String> {
        if !self.lists.iter().any(|l| l.levels.iter().any(|(_, k, _)| k.is_some())) {
            return None;
        }
        let mut s = String::from(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w:numbering xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">",
        );
        for (i, list) in self.lists.iter().enumerate() {
            let kind = if list.levels.len() > 1 { "multilevel" } else { "singleLevel" };
            s.push_str(&format!("<w:abstractNum w:abstractNumId=\"{i}\"><w:multiLevelType w:val=\"{kind}\"/>"));
            for (level, (_, marker, start)) in list.levels.iter().enumerate() {
                // Each level shows its own number only (`%2.`), as a typed sub-list does.
                let n = level + 1;
                let (format, text) = match marker {
                    Some(ListKind::Bullet(c)) => ("bullet", c.to_string()),
                    Some(ListKind::Number(mark)) => ("decimal", format!("%{n}{mark}")),
                    Some(ListKind::Letter { upper, mark }) => (if *upper { "upperLetter" } else { "lowerLetter" }, format!("%{n}{mark}")),
                    // A level of typed markers only: no item is numbered on it.
                    None => ("none", String::new()),
                };
                s.push_str(&format!(
                    "<w:lvl w:ilvl=\"{level}\"><w:start w:val=\"{start}\"/><w:numFmt w:val=\"{format}\"/><w:lvlText w:val=\"{}\"/><w:lvlJc w:val=\"left\"/></w:lvl>",
                    esc_attr(&text)
                ));
            }
            s.push_str("</w:abstractNum>");
        }
        for i in 0..self.lists.len() {
            s.push_str(&format!("<w:num w:numId=\"{}\"><w:abstractNumId w:val=\"{i}\"/></w:num>", i + 1));
        }
        s.push_str("</w:numbering>");
        Some(s)
    }
}

/// The page colour of a Word document: Word has one background for the whole document, so it
/// is written only when every page has the same, non-white background (#2992).
fn word_background(pages: &[Page]) -> Option<String> {
    let first = rgb8(pages.first()?.background?);
    let same = pages.iter().all(|p| p.background.map(rgb8) == Some(first));
    (same && first != [255, 255, 255]).then(|| format!("{:02X}{:02X}{:02X}", first[0], first[1], first[2]))
}

/// The `w:lang` that makes `tag` the language of a Word document's text. Word keeps one language
/// per script: Chinese, Japanese and Korean are its East Asian text, Arabic, Hebrew, Persian and
/// Urdu its right-to-left text, and any other language its Latin, Greek and Cyrillic text. A
/// script the tag names (`pa-Arab`, `zh-Latn`) decides over its language.
fn word_lang(tag: &str) -> String {
    let mut subtags = tag.split('-');
    let primary = subtags.next().unwrap_or_default().to_ascii_lowercase();
    // The script comes straight after the language and any three-letter extended languages; a
    // singleton before it starts an extension or private use, which names no script.
    let script = subtags
        .find(|s| s.len() != 3 || !s.bytes().all(|b| b.is_ascii_alphabetic()))
        .filter(|s| s.len() == 4 && s.bytes().all(|b| b.is_ascii_alphabetic()))
        .map(str::to_ascii_lowercase);
    let attribute = match (script.as_deref(), primary.as_str()) {
        (Some("arab" | "hebr" | "syrc" | "thaa"), _) => "w:bidi",
        (Some("hans" | "hant" | "hani" | "jpan" | "kore" | "hang" | "hira" | "kana"), _) => "w:eastAsia",
        (Some("latn" | "cyrl" | "grek"), _) => "w:val",
        (_, "zh" | "ja" | "ko") => "w:eastAsia",
        (_, "ar" | "he" | "fa" | "ur") => "w:bidi",
        _ => "w:val",
    };
    format!("<w:lang {attribute}=\"{}\"/>", esc(tag))
}

/// A list item paragraph, as [`list_item`] reads it.
#[derive(Clone, Copy)]
struct ListItem {
    /// The marker's kind, `None` for one kept as typed.
    kind: Option<ListKind>,
    number: u32,
    /// How far the marker starts from the column's start edge (points): the item's level.
    at: f64,
    /// The indent of the text and the hang of the marker (twips).
    hanging: (i64, i64),
}

/// A paragraph that is a list item: its marker's kind (`None` for one kept as typed), number, how
/// far its marker starts from the column's start edge (points: its level), and the indent of its
/// text and the hang of its marker (twips). A numbered or bulleted item loses its
/// marker from `ordered` (Word draws it); one kept as typed has a tab after it, to the hang. The
/// hang is how far the text starts after the marker on the page when they are runs of their own,
/// a quarter inch otherwise.
fn list_item(ordered: &mut Vec<(String, &Block)>, rect: [f64; 4], column: [f64; 2], rtl: bool) -> Option<ListItem> {
    let (first, first_block) = ordered.first().map(|(t, b)| (t.clone(), *b))?;
    // A number marker drawn alone in a right-to-left line shows its mark first (`.1`): read it as typed.
    let first = match number_marker(first_block) {
        Some(typed) if rtl && first.trim() == first_block.text.trim() && ordered.len() > 1 => format!("{typed} "),
        _ => first,
    };
    let marker = list_marker(&first)?;
    // How far a box's start edge (its right in a right-to-left paragraph) is from the column's.
    let from_start = |r: [f64; 4]| if rtl { column[1] - r[2] } else { r[0] - column[0] };
    let twips = |pt: f64| if pt.is_finite() { (pt * 20.0).round().clamp(0.0, 31680.0) as i64 } else { 0 };
    let rest = first.get(marker.text_start..).unwrap_or_default().to_owned();
    let marker_at = from_start(first_block.rect).min(from_start(rect)).max(0.0);
    // The marker alone in its run: the text's run says where the text starts.
    let text_at = rest.trim().is_empty().then(|| ordered.get(1).map(|(_, b)| from_start(b.rect))).flatten();
    let hang = text_at.map(|t| twips(t - marker_at)).filter(|h| (60..=2880).contains(h)).unwrap_or(360);
    let indent = twips(marker_at).saturating_add(hang);
    match marker.kind {
        Some(_) => {
            if rest.trim().is_empty() {
                ordered.remove(0);
                if let Some((text, _)) = ordered.first_mut() {
                    *text = text.trim_start().to_owned();
                }
            } else if let Some((text, _)) = ordered.first_mut() {
                *text = rest;
            }
        }
        None => {
            if let Some((text, _)) = ordered.first_mut() {
                *text = format!("{}\t{}", first.get(..marker.marker_end).unwrap_or_default().trim_start(), rest);
            }
        }
    }
    Some(ListItem { kind: marker.kind, number: marker.number, at: marker_at, hanging: (indent, hang) })
}

/// A Word document (.docx, Office Open XML). Ordinary pages flow as paragraphs and tables;
/// pages with rotated text, or text that overlaps artwork, use floating shapes to retain their layout.
pub fn docx(pages: &[Page], title: &str) -> Vec<u8> {
    docx_with_language(pages, title, None)
}

/// [`docx`] for a document in `language` (a BCP 47 tag such as `bg-BG`, as a PDF's `/Lang` gives
/// it): the default language of its text, so Word checks the spelling in that language rather
/// than in its own. A language that is not a well formed tag is left out.
pub fn docx_with_language(pages: &[Page], title: &str, language: Option<&str>) -> Vec<u8> {
    let mut body = String::new();
    let mut media: Vec<(String, &Image)> = Vec::new();
    // Word needs a paragraph between adjacent tables and after the last one in the body.
    let mut after_table = false;
    let mut shape_id = 0usize;
    let mut lists = Lists::default();
    for (page_index, page) in pages.iter().enumerate() {
        let (pw, _) = word_page_size(page);
        let [_, right_margin, _, left_margin] = margins(page);
        let text_w = (pw - left_margin - right_margin) as f64 / 20.0;
        // The text column on the PDF page, in points, and the bottom of what was placed last (y up),
        // which the gap before the next paragraph is measured from.
        let column = [left_margin as f64 / 20.0, page.width - right_margin as f64 / 20.0];
        let mut last_bottom: Option<f64> = None;
        // Space before a picture or a table: the page's gap above it.
        let mut gap_before = |top: f64, bottom: f64, line: Option<(f64, f64)>| {
            // Before a line of text, from the bottom of what came last to the bottom of its first
            // row (its top less a row's glyph height), less the height Word gives the line: Word
            // stacks line boxes, which are taller than the glyphs they hold.
            let gap = last_bottom.map_or(0.0, |b| match line {
                Some((glyphs, line)) => b - (top - glyphs) - line,
                None => b - top,
            });
            last_bottom = Some(bottom);
            if gap.is_finite() { gap.max(0.0) } else { 0.0 }
        };
        let rows = page_rows(page);
        if positioned(page) {
            body.push_str(&positioned_page(page, &mut media, &mut shape_id));
            after_table = false;
        } else {
            // The page's bands, fixed where it draws them, in a 1 pt paragraph that opens the page.
            let bands = page_bands(page);
            let text_band = text_bands(page);
            let band_of = |im: &Image| page.images.iter().zip(&bands).any(|(i, band)| *band && std::ptr::eq(i, im));
            if bands.iter().chain(&text_band).any(|b| *b) {
                body.push_str("<w:p><w:pPr><w:spacing w:before=\"0\" w:after=\"0\" w:line=\"20\" w:lineRule=\"exact\"/></w:pPr>");
                for im in page.images.iter().zip(&bands).filter(|(_, band)| **band).map(|(i, _)| i) {
                    body.push_str(&anchored_picture(page, im, &mut media, &mut shape_id));
                }
                let page_body = body_size(std::slice::from_ref(page)).max(1.0);
                for b in page.blocks.iter().zip(&text_band).filter(|(_, band)| **band).map(|(b, _)| b) {
                    body.push_str(&positioned_text(page, b, page_body, &mut shape_id));
                }
                body.push_str("</w:p>");
            }
            for it in page_items(page, body_size(pages), &text_band) {
                match &it {
                    Item::Para(runs, lvl) => {
                        let style = match lvl {
                            1 => "<w:pStyle w:val=\"Heading1\"/>",
                            2 => "<w:pStyle w:val=\"Heading2\"/>",
                            _ => "",
                        };
                        let rtl = reads_rtl(&runs.iter().map(|r| r.text.as_str()).collect::<String>());
                        let rect = runs
                            .iter()
                            .map(|r| r.block.rect)
                            .reduce(|a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])])
                            .unwrap_or_default();
                        let size = runs.iter().map(|r| r.block.size).find(|s| s.is_finite()).unwrap_or(12.0);
                        // The paragraph's line height: its own rows' pitch, or that of the page's
                        // paragraphs in its size; a row's glyph height, from the page's one-row text.
                        let own = paragraph_pitch(runs);
                        let pitch = if own > 0.0 { own } else { rows.pitch(size) };
                        let line = if pitch > 0.0 { pitch } else { size * 1.2 };
                        let before = gap_before(rect[3], rect[1], Some((rows.glyphs(size), line)));
                        let mut ordered = runs_in_reading_order(runs, rtl);
                        let item = if *lvl == 0 { list_item(&mut ordered, rect, column, rtl) } else { None };
                        let numbering = match item {
                            Some(ListItem { kind, number, at, .. }) => match lists.item(kind, number, at, size) {
                                Some((id, level)) => format!("<w:numPr><w:ilvl w:val=\"{level}\"/><w:numId w:val=\"{id}\"/></w:numPr>"),
                                // A sub-item whose marker stays typed: the list goes on after it.
                                None => String::new(),
                            },
                            None => {
                                lists.open = None;
                                String::new()
                            }
                        };
                        let hanging = item.map(|i| i.hanging);
                        body.push_str(&format!(
                            "<w:p><w:pPr>{style}{numbering}{}{}</w:pPr>",
                            bidi_ppr(rtl),
                            placement(rect, column, size, rtl, before, pitch, hanging)
                        ));
                        for (text, block) in ordered {
                            body.push_str(&run_xml(&text, &block.font, block.size, block.bold, block.italic, block.color));
                        }
                        body.push_str("</w:p>");
                    }
                    Item::Table(t) => {
                        // A table has no space before of its own: the page's gap above it is an empty
                        // paragraph exactly that tall (which also parts two tables in a row, as Word needs).
                        let gap = gap_before(t.rect[3], t.rect[1], None);
                        if gap >= 1.0 {
                            let twips = (gap * 20.0).round().min(31680.0) as i64;
                            body.push_str(&format!(
                                "<w:p><w:pPr><w:spacing w:before=\"0\" w:after=\"0\" w:line=\"{twips}\" w:lineRule=\"exact\"/></w:pPr></w:p>"
                            ));
                        } else if after_table {
                            body.push_str("<w:p/>");
                        }
                        // It ends a list.
                        lists.open = None;
                        body.push_str(&docx_table_in(t, Some(column)));
                    }
                    Item::Img(im) => {
                        if !band_of(im) && room_for(&media, im) {
                            let n = media.len() + 1;
                            let name = format!("image{n}.{}", im.ext);
                            // Size on the page, at most the page's width less a quarter inch a side.
                            let (w, h) = ((im.rect[2] - im.rect[0]).max(1.0), (im.rect[3] - im.rect[1]).max(1.0));
                            let room = (page.width - 36.0).max(text_w);
                            let k = if room.is_finite() && room > 0.0 { (room / w).min(1.0) } else { (text_w / w).min(1.0) };
                            let (cx, cy) = (emu(w * k), emu(h * k));
                            // A picture keeps its place across the column, as a paragraph does; one
                            // that reaches past the column (a letterhead) reaches past the margins
                            // as far, through negative indents.
                            let before = gap_before(im.rect[3], im.rect[1], None);
                            let past = [column[0] - im.rect[0], im.rect[2] - column[1]];
                            let ppr = if past.iter().any(|p| p.is_finite() && *p > 1.0) {
                                let out = |p: f64| if p.is_finite() { (p.max(0.0) * 20.0).round().min(31680.0) as i64 } else { 0 };
                                format!(
                                    "<w:spacing w:before=\"{}\" w:after=\"0\"/><w:ind w:left=\"{}\" w:right=\"{}\"/>",
                                    out(before),
                                    -out(past[0]),
                                    -out(past[1])
                                )
                            } else {
                                placement(im.rect, column, 12.0, false, before, 0.0, None)
                            };
                            lists.open = None;
                            body.push_str(&format!("<w:p><w:pPr>{ppr}</w:pPr><w:r><w:drawing><wp:inline><wp:extent cx=\"{cx}\" cy=\"{cy}\"/>"));
                            body.push_str(&picture_xml(n, &name, (cx, cy), None));
                            body.push_str("</wp:inline></w:drawing></w:r></w:p>");
                            media.push((name, im));
                        }
                    }
                    Item::PageBreak => body.push_str("<w:p><w:r><w:br w:type=\"page\"/></w:r></w:p>"),
                }
                after_table = matches!(it, Item::Table(_));
            }
        }
        // Section breaks carry this source page's size and create exactly one next page.
        // The last section must be a direct child of the body (OOXML 17.6.17).
        if page_index + 1 < pages.len() {
            body.push_str(&format!(
                "<w:p><w:pPr><w:spacing w:before=\"0\" w:after=\"0\" w:line=\"20\" w:lineRule=\"exact\"/>{}</w:pPr></w:p>",
                section(page)
            ));
        } else {
            if after_table || page.blocks.is_empty() && page.images.is_empty() {
                body.push_str("<w:p><w:pPr><w:spacing w:after=\"0\" w:line=\"20\" w:lineRule=\"exact\"/></w:pPr></w:p>");
            }
            body.push_str(&section(page));
        }
        after_table = false;
    }
    // Word shows a document background only when its settings say so (`settings.xml` below).
    let page_colour = word_background(pages);
    let background = page_colour.as_deref().map(|c| format!("<w:background w:color=\"{c}\"/>")).unwrap_or_default();
    let doc = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
<w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" \
xmlns:wp=\"http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing\" xmlns:v=\"urn:schemas-microsoft-com:vml\" xmlns:w10=\"urn:schemas-microsoft-com:office:word\">{background}<w:body>{body}\
</w:body></w:document>"
    );
    let mut pkg = PackageOut::default();
    let mut root_rels = RelsOut::default();
    root_rels.add("officeDocument", "word/document.xml", false);
    root_rels.add("metadata/core-properties", "docProps/core.xml", false);
    pkg.rels("", &root_rels);

    let mut doc_rels = RelsOut::default();
    doc_rels.items.push(RelOut { id: "rIdStyles".into(), ty: format!("{RT_BASE}styles"), target: "styles.xml".into(), external: false });
    for (i, (name, im)) in media.iter().enumerate() {
        doc_rels.items.push(RelOut {
            id: format!("rIdImg{}", i + 1),
            ty: format!("{RT_BASE}image"),
            target: format!("media/{name}"),
            external: false,
        });
        pkg.binary(&format!("word/media/{name}"), image_mime(im.ext), im.bytes.to_vec());
    }
    let numbering = lists.xml();
    if numbering.is_some() {
        doc_rels.items.push(RelOut { id: "rIdNumbering".into(), ty: format!("{RT_BASE}numbering"), target: "numbering.xml".into(), external: false });
    }
    if page_colour.is_some() {
        doc_rels.items.push(RelOut { id: "rIdSettings".into(), ty: format!("{RT_BASE}settings"), target: "settings.xml".into(), external: false });
    }
    pkg.rels("word/document.xml", &doc_rels);
    let defaults = language_tag(language)
        .map(|tag| format!("<w:docDefaults><w:rPrDefault><w:rPr>{}</w:rPr></w:rPrDefault></w:docDefaults>", word_lang(tag)))
        .unwrap_or_default();
    let styles = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w:styles xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">{defaults}\
<w:style w:type=\"paragraph\" w:default=\"1\" w:styleId=\"Normal\"><w:name w:val=\"Normal\"/><w:pPr><w:spacing w:after=\"120\"/></w:pPr></w:style>\
<w:style w:type=\"paragraph\" w:styleId=\"Heading1\"><w:name w:val=\"heading 1\"/><w:basedOn w:val=\"Normal\"/><w:next w:val=\"Normal\"/><w:pPr><w:keepNext/><w:spacing w:before=\"240\"/><w:outlineLvl w:val=\"0\"/></w:pPr><w:rPr><w:b/></w:rPr></w:style>\
<w:style w:type=\"paragraph\" w:styleId=\"Heading2\"><w:name w:val=\"heading 2\"/><w:basedOn w:val=\"Normal\"/><w:next w:val=\"Normal\"/><w:pPr><w:keepNext/><w:spacing w:before=\"200\"/><w:outlineLvl w:val=\"1\"/></w:pPr><w:rPr><w:b/></w:rPr></w:style>\
</w:styles>"
    );
    pkg.xml_part("docProps/core.xml", "application/vnd.openxmlformats-package.core-properties+xml", core_properties_xml(title));
    pkg.xml_part("word/document.xml", "application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml", doc.into_bytes());
    pkg.xml_part("word/styles.xml", "application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml", styles.into_bytes());
    if let Some(numbering) = numbering {
        pkg.xml_part("word/numbering.xml", "application/vnd.openxmlformats-officedocument.wordprocessingml.numbering+xml", numbering.into_bytes());
    }
    if page_colour.is_some() {
        let mut settings = Writer::document();
        settings.open("w:settings", &[("xmlns:w", "http://schemas.openxmlformats.org/wordprocessingml/2006/main")]);
        settings.empty("w:displayBackgroundShape", &[]);
        pkg.xml_part("word/settings.xml", "application/vnd.openxmlformats-officedocument.wordprocessingml.settings+xml", settings.into_bytes());
    }
    pkg.finish().unwrap_or_default()
}
