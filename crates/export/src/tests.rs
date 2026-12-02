use super::*;

/// A page of `n` one-word blocks, each in its own size and colour.
fn varied_page(n: usize) -> Page {
    let blocks = (0..n)
        .map(|i| Block {
            text: "word".into(),
            rect: [72.0, i as f64, 100.0, i as f64 + 1.0],
            size: 4.0 + i as f64 * 0.5,
            bold: false,
            italic: false,
            color: [(i % 256) as f64 / 255.0, (i / 256 % 256) as f64 / 255.0, 0.5],
            rotation: 0.0,
            space_around: [false; 2],
            font: String::new(),
            line_pitch: 0.0,
        })
        .collect();
    Page { width: 612.0, height: 792.0, blocks, images: Vec::new(), background: None, rules: Vec::new() }
}

fn lookup_steps(f: impl FnOnce()) -> usize {
    LOOKUP_STEPS.with(|c| c.set(0));
    f();
    LOOKUP_STEPS.with(|c| c.get())
}

#[test]
fn many_distinct_sizes_are_counted_in_constant_steps_each() {
    let pages = [varied_page(3000)];
    let steps = lookup_steps(|| {
        body_size(&pages);
    });
    assert!(steps <= 2 * 3000, "{steps} steps");
}

/// The step counter measures page-item and body-size lookups in the mapping; the last colour's
/// slot checks the output. craft-rtf separately tests colour-table lookup complexity.
#[test]
fn many_distinct_colours_are_exported_with_bounded_page_mapping() {
    let pages = [varied_page(3000)];
    let mut out = String::new();
    let steps = lookup_steps(|| out = rtf(&pages));
    assert!(steps <= 4 * 3000, "{steps} steps");
    assert!(out.contains("\\cf3000 ") || out.contains("\\cf3000\\"), "the last colour has the last slot");
}

fn page() -> Page {
    let b = |t: &str, y: f64, size: f64, bold: bool| Block {
        text: t.into(),
        rect: [72.0, y, 500.0, y + size],
        size,
        bold,
        italic: false,
        color: [0.0; 3],
        rotation: 0.0,
        space_around: [false; 2],
        font: String::new(),
        line_pitch: 0.0,
    };
    Page {
        width: 612.0,
        height: 792.0,
        blocks: vec![
            b("Body text after the picture, which is long enough to be the main text size of the page.", 400.0, 11.0, false),
            b("Annual Report", 700.0, 24.0, true),
            b("Overview", 650.0, 14.0, true),
            b("Some <body> text & more of it so that eleven points is the body size here.", 620.0, 11.0, false),
        ],
        images: vec![Image {
            ext: "png",
            bytes: b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x02\0\0\0\x03".as_slice().into(),
            rect: [72.0, 450.0, 272.0, 600.0],
            size: [200.0, 150.0],
            rotation: 0.0,
        }],
        background: None,
        rules: Vec::new(),
    }
}

#[test]
fn html_has_headings_paragraphs_and_images_in_order() {
    let h = html(&[page(), page()], "Report");
    let order: Vec<usize> = ["<h1>Annual Report</h1>", "<h2>Overview</h2>", "<p>Some &lt;body&gt; text &amp;", "<img", "<p>Body text after"]
        .iter()
        .map(|x| h.find(x).unwrap_or_else(|| panic!("{x} missing in {h}")))
        .collect();
    assert!(order.windows(2).all(|w| w[0] < w[1]), "{order:?}");
    assert_eq!(h.matches("<hr>").count(), 1);
    assert_eq!(base64(b"Man"), "TWFu");
    assert_eq!(base64(b"Ma"), "TWE=");
}

#[test]
fn simple_html_has_no_css_or_layout_elements() {
    let mut p = page();
    let mut unicode = block("naïve 日本語.", 72.0, 300.0, 300.0, 311.0);
    unicode.bold = true;
    unicode.italic = true;
    p.blocks.push(unicode);
    let source = html_simple(&[p, table_page()], "Simple export");
    for banned in ["<style", "style=", "<div", "<span"] {
        assert!(!source.contains(banned), "{banned} in {source}");
    }
    for wanted in ["<h1", "<p>", "<strong>", "<em>", "<table", "naïve 日本語."] {
        assert!(source.contains(wanted), "no {wanted} in {source}");
    }
    // The rich export of the same pages keeps its stylesheet: only simple mode drops it.
    assert!(html(&[page()], "Rich").contains("<style"));
}

#[test]
fn docx_is_a_word_package() {
    let d = docx(&[page()], "Report");
    assert!(d.starts_with(b"PK"));
    let names: Vec<&str> =
        ["[Content_Types].xml", "word/document.xml", "word/styles.xml", "word/_rels/document.xml.rels", "word/media/image1.png", "_rels/.rels"]
            .to_vec();
    for n in names {
        assert!(d.windows(n.len()).any(|w| w == n.as_bytes()), "{n}");
    }
}

#[test]
fn word_does_not_invent_borders_for_aligned_invoice_fields() {
    let xml = part(&docx(&[table_page()], "Invoice"), "word/document.xml");
    assert!(xml.contains("<w:tbl>"));
    assert!(!xml.contains("w:val=\"single\""), "text alignment is not evidence of a border: {xml}");
    assert!(xml.contains("<w:insideH w:val=\"nil\"/>"));
}

#[test]
fn word_table_cell_widths_follow_the_columns_they_span() {
    let cell = |text: &str, span| Cell {
        text: text.into(),
        size: 11.0,
        bold: false,
        italic: false,
        color: [0.0; 3],
        font: String::new(),
        centred: false,
        before: 0.0,
        vmerge: None,
        span,
    };
    let table = Table {
        rect: [0.0, 0.0, 300.0, 100.0],
        cols: vec![0.0, 50.0, 150.0],
        rows: vec![
            vec![cell("First", 1), cell("Second", 1), cell("Third", 1)],
            vec![cell("First", 1), cell("Last two", 2)],
            vec![cell("First two", 2), cell("Third", 1)],
            vec![cell("All", 3)],
            vec![cell("First", 1)],
        ],
        ruled: None,
        rtl: false,
        heights: Vec::new(),
    };
    let xml = docx_table(&table);
    assert!(xml.contains("<w:gridCol w:w=\"1000\"/><w:gridCol w:w=\"2000\"/><w:gridCol w:w=\"3000\"/>"), "{xml}");
    let widths: Vec<Vec<&str>> =
        xml.split("<w:tr>").skip(1).map(|row| row.split("<w:tcW w:w=\"").skip(1).map(|cell| cell.split('"').next().unwrap()).collect()).collect();
    assert_eq!(widths, vec![vec!["1000", "2000", "3000"], vec!["1000", "5000"], vec!["3000", "3000"], vec!["6000"], vec!["1000", "0", "0"]]);
}

#[test]
fn word_keeps_a_page_with_a_clear_image_and_big_title_in_flow() {
    // page() has a picture between paragraphs and a 24 pt title over 11 pt body text, but
    // nothing overlaps: it must stay flowing paragraphs with the image inline.
    let xml = part(&docx(&[page()], "Report"), "word/document.xml");
    assert!(!xml.contains("position:absolute"), "nothing overlaps, so nothing floats: {xml}");
    assert!(xml.contains("<wp:inline>"), "the picture stays inline: {xml}");
    assert!(xml.contains("<w:pStyle w:val=\"Heading1\"/>"), "the title stays a heading: {xml}");
    let (title, body) = (xml.find(">Annual Report</w:t>"), xml.find(">Body text after the picture"));
    assert!(title.is_some() && body.is_some() && title < body, "reading order kept: {xml}");
    // The same page with the picture moved over the body text floats.
    let mut over = page();
    over.images[0].rect = [72.0, 380.0, 272.0, 530.0];
    let xml = part(&docx(&[over], "Report"), "word/document.xml");
    assert!(xml.contains("position:absolute"), "an image over text floats: {xml}");
}

#[test]
fn word_overlap_does_not_consume_invoice_body_space() {
    let mut p = table_page();
    p.blocks.push(Block {
        text: "DRAFT".into(),
        rect: [100.0, 200.0, 500.0, 700.0],
        size: 100.0,
        bold: false,
        italic: false,
        color: [0.8; 3],
        rotation: 0.0,
        space_around: [false; 2],
        font: String::new(),
        line_pitch: 0.0,
    });
    p.images = page().images;
    let xml = part(&docx(&[p], "Invoice"), "word/document.xml");
    assert!(xml.contains("position:absolute"), "overlapping text must float: {xml}");
    assert!(!xml.contains("<wp:inline>"), "images must not displace invoice text");
    assert!(!xml.contains("<w:tbl>"), "the source text boxes must keep their positions");
    assert_eq!(xml.matches(">DRAFT</w:t>").count(), 1);
    assert_eq!(xml.matches("w:type=\"page\"").count(), 0);
    assert!(xml.contains("margin-left:72.000pt;margin-top:160.000pt"), "Meter field keeps its source position: {xml}");
    let watermark = xml.split(">DRAFT</w:t>").next().unwrap().rsplit("<v:rect ").next().unwrap();
    assert!(watermark.contains("z-index:-2"), "watermark is behind foreground graphics");
    // The picture is a DrawingML anchor behind the text (a VML rectangle shows no picture in Word).
    assert!(!xml.contains("<v:imagedata"), "{xml}");
    assert!(xml.contains("<wp:anchor ") && xml.contains("behindDoc=\"1\"") && xml.contains("<a:blip r:embed=\"rIdImg1\"/>"), "{xml}");
}

#[test]
fn word_rotated_pages_keep_separate_page_sizes_and_unique_shapes() {
    let mut p = table_page();
    p.blocks[0].rotation = 45.0;
    let mut second = p.clone();
    second.width = 400.0;
    second.height = 500.0;
    let xml = part(&docx(&[p, second], "Two invoices"), "word/document.xml");
    assert!(xml.contains("rotation:315.000"), "PDF y-up becomes Word y-down");
    assert_eq!(xml.matches("<w:sectPr>").count(), 2);
    assert!(xml.contains("<w:pgSz w:w=\"8000\" w:h=\"10000\"/>"));
    assert_eq!(xml.matches("id=\"Text1\"").count(), 1);
    assert_eq!(xml.matches(">Meter</w:t>").count(), 2);
}

/// #2992: pages that share a background colour get it as the Word document's page colour
/// (with the setting that makes Word show it); differing or white backgrounds don't.
#[test]
fn docx_keeps_a_shared_page_background() {
    let teal = Page { background: Some([0.0, 0.5, 0.5]), ..page() };
    let zip = docx(&[teal.clone(), teal.clone()], "Teal");
    let xml = part(&zip, "word/document.xml");
    assert!(xml.contains("<w:background w:color=\"008080\"/><w:body>"), "{xml}");
    assert!(part(&zip, "word/settings.xml").contains("<w:displayBackgroundShape/>"));
    assert!(part(&zip, "[Content_Types].xml").contains("/word/settings.xml"));
    assert!(part(&zip, "word/_rels/document.xml.rels").contains("Target=\"settings.xml\""));
    let other = Page { background: Some([1.0, 0.0, 0.0]), ..page() };
    for (pages, why) in [
        (vec![teal.clone(), other], "different colours"),
        (vec![teal.clone(), page()], "a page without one"),
        (vec![Page { background: Some([1.0; 3]), ..page() }], "white"),
        (vec![page()], "none"),
    ] {
        let zip = docx(&pages, "Plain");
        assert!(!part(&zip, "word/document.xml").contains("<w:background"), "{why}");
        assert!(!zip.windows(b"word/settings.xml".len()).any(|w| w == b"word/settings.xml"), "{why}");
    }
}

/// One part of a package written by [`Zip`], inflated.
pub(crate) fn part(zip: &[u8], name: &str) -> String {
    let at = |i: usize, n: usize| zip[i..i + n].iter().rev().fold(0usize, |v, b| v << 8 | *b as usize);
    let mut i = 0;
    while zip[i..].starts_with(b"PK\x03\x04") {
        let (size, name_len) = (at(i + 18, 4), at(i + 26, 2));
        let data = i + 30 + name_len;
        if &zip[i + 30..data] == name.as_bytes() {
            let mut s = String::new();
            std::io::Read::read_to_string(&mut flate2::read::DeflateDecoder::new(&zip[data..data + size]), &mut s).unwrap();
            return s;
        }
        i = data + size;
    }
    panic!("{name} missing")
}

/// The PDF's language (`/Lang`) is the default language of the Word document's text, in the
/// attribute Word keeps for its script, and the HTML page's. No language, or one that is not a
/// well formed tag, leaves both files as they were.
#[test]
fn word_and_html_take_the_documents_language() {
    let pages = [page()];
    let styles = |lang| part(&docx_with_language(&pages, "Report", lang), "word/styles.xml");
    let defaults = |lang: &str| format!("<w:docDefaults><w:rPrDefault><w:rPr>{lang}</w:rPr></w:rPrDefault></w:docDefaults>");
    assert!(styles(Some("bg-BG")).contains(&defaults("<w:lang w:val=\"bg-BG\"/>")), "{}", styles(Some("bg-BG")));
    assert!(styles(Some(" en-GB ")).contains("<w:lang w:val=\"en-GB\"/>"), "the tag is trimmed");
    assert!(styles(Some("zh-Hant-TW")).contains(&defaults("<w:lang w:eastAsia=\"zh-Hant-TW\"/>")), "East Asian text");
    assert!(styles(Some("ja")).contains("<w:lang w:eastAsia=\"ja\"/>"), "East Asian text");
    assert!(styles(Some("ar-EG")).contains(&defaults("<w:lang w:bidi=\"ar-EG\"/>")), "right-to-left text");
    assert!(styles(Some("HE")).contains("<w:lang w:bidi=\"HE\"/>"), "right-to-left text");
    // A script subtag decides over the language; private use names no script.
    assert!(styles(Some("pa-Arab-PK")).contains("<w:lang w:bidi=\"pa-Arab-PK\"/>"), "Punjabi in Arabic script");
    assert!(styles(Some("sr-Latn")).contains("<w:lang w:val=\"sr-Latn\"/>"), "Serbian in Latin script");
    assert!(styles(Some("zh-Latn")).contains("<w:lang w:val=\"zh-Latn\"/>"), "Chinese in Latin script");
    assert!(styles(Some("en-x-arab")).contains("<w:lang w:val=\"en-x-arab\"/>"), "private use");
    assert!(styles(Some("az-Latn-x-arab")).contains("<w:lang w:val=\"az-Latn-x-arab\"/>"), "private use");
    assert!(html_with_language(&pages, "Report", Some("bg-BG")).starts_with("<!DOCTYPE html>\n<html lang=\"bg-BG\">\n"));
    // A tag longer than 35 characters is still a tag.
    let long = "en-US-u-ca-gregory-nu-latn-co-phonebk";
    assert!(styles(Some(long)).contains(&format!("<w:lang w:val=\"{long}\"/>")), "{long}");
    assert!(html_with_language(&pages, "Report", Some(long)).contains(&format!("<html lang=\"{long}\">")), "{long}");
    let too_long = format!("en{}", "-abcdefgh".repeat(29));
    // Private use takes one-character subtags.
    assert!(html_with_language(&pages, "Report", Some("en-x-a-b")).contains("<html lang=\"en-x-a-b\">"));
    for lang in [
        None,
        Some(""),
        Some("  "),
        Some("bg_BG"),
        Some("b"),
        Some("bulg-BG"),
        Some("bg--BG"),
        Some("bg-"),
        Some("en-x"),
        Some("en-a"),
        Some("en-a-x-private"),
        Some("en-US-u-ca-x"),
        Some("en-US-abcdefghi"),
        Some(too_long.as_str()),
        Some("en-\"x\""),
        Some("1a-BG"),
        Some("\u{431}\u{433}-BG"),
    ] {
        assert!(docx_with_language(&pages, "Report", lang) == docx(&pages, "Report"), "{lang:?}");
        assert_eq!(html_with_language(&pages, "Report", lang), html(&pages, "Report"), "{lang:?}");
        assert_eq!(html_simple_with_language(&pages, "Report", lang), html_simple(&pages, "Report"), "{lang:?}");
    }
    // The simple export leaves out styling, not the language.
    assert!(html_simple_with_language(&pages, "Report", Some("bg-BG")).starts_with("<!DOCTYPE html>\n<html lang=\"bg-BG\">\n"));
}

#[test]
fn word_opens_text_with_control_characters_and_long_pages() {
    // #72: text extracted without a usable /ToUnicode holds C0 controls, which XML forbids;
    // Word then refused the whole file. A till receipt is also taller than Word's 22 in.
    let mut p = page();
    p.height = 2400.0;
    p.blocks.push(Block {
        text: "Total\u{0}\u{3}\u{c} 4.50\u{FFFF}\tGBP".into(),
        rect: [72.0, 100.0, 300.0, 110.0],
        size: f64::NAN,
        bold: false,
        italic: false,
        color: [0.0; 3],
        rotation: 0.0,
        space_around: [false; 2],
        font: String::new(),
        line_pitch: 0.0,
    });
    let xml = part(&docx(&[p.clone()], "Receipt\u{1}"), "word/document.xml");
    assert!(xml.contains(">Total 4.50\tGBP</w:t>"), "{xml}");
    assert!(!xml.chars().any(|c| !allowed(c)));
    assert!(xml.contains("<w:pgSz w:w=\"12240\" w:h=\"31680\"/>"), "clamped to 22 in: {xml}");
    assert!(xml.contains("<w:sz w:val=\"24\"/>"), "a non-finite size falls back to 12 pt");
    assert!(rtf(&[p]).contains("Total 4.50\\tab GBP"));
    // A narrow page keeps room for text: margins shrink.
    let narrow = Page { width: 100.0, height: 200.0, ..page() };
    let xml = part(&docx(&[narrow], "Narrow"), "word/document.xml");
    assert!(xml.contains("<w:pgMar w:top=\"500\" w:right=\"250\" w:bottom=\"500\" w:left=\"250\""), "{xml}");
}

#[test]
fn text_colour_survives_every_format() {
    // #526: a dark green heading (0.05 0.23 0.18 rg) came out black in Word.
    let mut p = page();
    p.blocks[1].color = [0.05, 0.23, 0.18];
    p.blocks[3].color = [f64::NAN, 2.0, -1.0];
    let xml = part(&docx(&[p.clone()], "Colour"), "word/document.xml");
    assert!(xml.contains("<w:color w:val=\"0D3B2E\"/>"), "{xml}");
    assert!(xml.contains("<w:color w:val=\"00FF00\"/>"), "out-of-range values clamp: {xml}");
    // Black text keeps Word's default colour.
    assert_eq!(xml.matches("<w:color ").count(), 2, "{xml}");
    let h = html(&[p.clone()], "Colour");
    assert!(h.contains("<h1 style=\"color:#0D3B2E\">Annual Report</h1>"), "{h}");
    assert!(h.contains("<p style=\"color:#00FF00\">"), "{h}");
    let r = rtf(&[p.clone()]);
    assert!(r.contains("{\\colortbl;\\red13\\green59\\blue46;\\red0\\green255\\blue0;}"), "{r}");
    assert!(r.contains("\\cf1 Annual Report"), "{r}");
    let ppt = pptx(&[p], "Colour");
    let pxml = part(&ppt, "ppt/slides/slide1.xml");
    assert!(pxml.contains("<a:srgbClr val=\"0D3B2E\"/>"), "{pxml}");
    assert!(pxml.contains("<a:srgbClr val=\"00FF00\"/>"), "out-of-range values clamp: {pxml}");
    // A table cell keeps its colour too.
    let mut t = table_page();
    t.blocks[0].color = [1.0, 0.0, 0.0];
    let xml = part(&docx(&[t.clone()], "Grid"), "word/document.xml");
    assert!(xml.contains("<w:color w:val=\"FF0000\"/>"), "{xml}");
    assert!(html(&[t], "Grid").contains("style=\"color:#FF0000\""));
}

/// A run read back from RTF: its text, bold, italic and size in half points.
type RtfRun = (String, bool, bool, Option<u32>);

/// The paragraphs RTF holds, read back, as their runs.
fn rtf_paras(r: &str) -> Vec<Vec<RtfRun>> {
    let doc = craft_rtf::read(r.as_bytes()).unwrap();
    doc.blocks
        .iter()
        .filter_map(|b| if let craft_rtf::Block::Para(p) = b { Some(p) } else { None })
        .map(|p| p.runs.iter().map(|r| (r.text.clone(), r.fmt.bold, r.fmt.italic, r.fmt.half_points)).collect())
        .collect()
}

#[test]
fn rtf_escapes_and_sizes() {
    let mut p = page();
    p.blocks.push(Block {
        text: "Café {x}".into(),
        rect: [72.0, 100.0, 200.0, 110.0],
        size: 10.0,
        bold: false,
        italic: true,
        color: [0.0; 3],
        rotation: 0.0,
        space_around: [false; 2],
        font: String::new(),
        line_pitch: 0.0,
    });
    let r = rtf(&[p]);
    assert!(r.starts_with("{\\rtf1") && r.ends_with('}'));
    assert!(r.contains("Caf\\u233? \\{x\\}"), "escaped: {r}");
    let runs: Vec<_> = rtf_paras(&r).into_iter().flatten().collect();
    assert!(runs.contains(&("Annual Report".into(), true, false, Some(48))), "{runs:?}");
    assert!(runs.contains(&("Café {x}".into(), false, true, Some(20))), "{runs:?}");
}

/// A page break starts the next page's first paragraph, and stands in a paragraph of its own
/// before a table, rather than in the table's first cell.
#[test]
fn rtf_page_breaks_stay_out_of_tables() {
    let r = rtf(&[page(), table_page(), page()]);
    let back = craft_rtf::read(r.as_bytes()).unwrap();
    let first_cell = back.blocks.iter().find_map(|b| match b {
        craft_rtf::Block::Table(t) => t.rows.first().and_then(|row| row.first()).map(|c| c.paras.iter().map(|p| p.text()).collect::<String>()),
        craft_rtf::Block::Para(_) => None,
    });
    assert_eq!(first_cell.as_deref(), Some("Meter"), "{r}");
    let texts: Vec<String> = back.blocks.iter().map(|b| if let craft_rtf::Block::Para(p) = b { p.text() } else { "<table>".into() }).collect();
    let table = texts.iter().position(|t| t == "<table>");
    assert_eq!(table.and_then(|i| i.checked_sub(1)).and_then(|i| texts.get(i)).map(String::as_str), Some("\u{000C}"), "{texts:?}");
    assert_eq!(texts.iter().filter(|t| t.starts_with('\u{000C}')).count(), 2, "one break before each later page: {texts:?}");
}

/// Empty and image-only pages still occupy a page when pictures are omitted from RTF.
#[test]
fn rtf_preserves_breaks_for_pages_without_text() {
    let mut blank = page();
    blank.blocks.clear();
    blank.images.clear();
    blank.rules.clear();
    let mut image_only = page();
    image_only.blocks.clear();
    for pages in [
        vec![blank.clone(), blank.clone(), page()],
        vec![page(), blank.clone(), blank.clone()],
        vec![page(), blank.clone(), blank.clone(), table_page()],
        vec![blank.clone(), blank.clone(), blank],
        vec![page(), image_only.clone(), image_only.clone(), page()],
        vec![page(), image_only],
    ] {
        let r = rtf(&pages);
        let breaks = rtf_paras(&r).iter().flatten().map(|run| run.0.matches(craft_rtf::PAGE_BREAK).count()).sum::<usize>();
        assert_eq!(breaks, pages.len() - 1, "{r}");
    }
}

/// A 3-column table with a spanning header row and a hole in the last row.
fn table_page() -> Page {
    let cell = |t: &str, x: f64, y: f64, w: f64| Block {
        text: t.into(),
        rect: [x, y, x + w, y + 12.0],
        size: 11.0,
        bold: false,
        italic: false,
        color: [0.0; 3],
        rotation: 0.0,
        space_around: [false; 2],
        font: String::new(),
        line_pitch: 0.0,
    };
    Page {
        width: 612.0,
        height: 792.0,
        blocks: vec![
            cell("Meter", 72.0, 620.0, 120.0),
            cell("Unit", 232.0, 620.0, 80.0),
            cell("Reading", 392.0, 620.0, 100.0),
            cell("A1", 72.0, 590.0, 120.0),
            cell("kWh", 232.0, 590.0, 80.0),
            cell("37414.00", 392.0, 590.0, 100.0),
            cell("A2", 72.0, 560.0, 120.0),
            cell("kW", 232.0, 560.0, 80.0),
            // A2's row is missing its third cell (an empty cell in the grid).
            cell("Totals", 72.0, 530.0, 240.0),
            Block {
                text: "Notes follow the table and are long enough to be the body text size of the page here.".into(),
                rect: [72.0, 460.0, 500.0, 471.0],
                size: 11.0,
                bold: false,
                italic: false,
                color: [0.0; 3],
                rotation: 0.0,
                space_around: [false; 2],
                font: String::new(),
                line_pitch: 0.0,
            },
        ],
        images: Vec::new(),
        background: None,
        rules: Vec::new(),
    }
}

#[test]
fn grid_text_becomes_a_real_table_in_every_format() {
    let p = table_page();
    let h = html(std::slice::from_ref(&p), "Bill");
    assert!(h.contains("<table>"), "{h}");
    assert!(h.contains("<td colspan=\"2\">Totals</td>"), "spanning cell: {h}");
    assert_eq!(h.matches("<tr>").count(), 4, "{h}");
    assert!(h.contains("<td></td>"), "the hole is an empty cell: {h}");
    assert!(h.contains("<p>Notes follow"), "the paragraph after the table stays: {h}");

    let d = docx(std::slice::from_ref(&p), "Bill");
    assert!(d.starts_with(b"PK"));
    assert!(d.windows(b"word/document.xml".len()).any(|w| w == b"word/document.xml"));
    let (tables, _) = tables(&p.blocks, &p.rules);
    assert_eq!(tables.len(), 1);
    let table_xml = docx_table(&tables[0]);
    assert!(table_xml.contains("<w:tblGrid>"));
    assert!(table_xml.contains("<w:gridSpan w:val=\"2\"/>"), "{table_xml}");
    assert_eq!(table_xml.matches("<w:tr>").count(), 4);

    let r = rtf(std::slice::from_ref(&p));
    assert!(r.contains("\\trowd"), "{r}");
    assert_eq!(r.matches("\\row").count(), 4);
    // Each cell ends at its last column's right edge; "Totals" spans two columns, so it ends at
    // the second of the three.
    let back = craft_rtf::read(r.as_bytes()).unwrap();
    let rows: Vec<Vec<(i32, String)>> = back
        .blocks
        .iter()
        .filter_map(|b| if let craft_rtf::Block::Table(t) = b { Some(t) } else { None })
        .flat_map(|t| &t.rows)
        .map(|row| row.iter().map(|c| (c.right, c.paras.iter().map(|p| p.text()).collect())).collect())
        .collect();
    assert_eq!(rows.first().map(|r| r.iter().map(|c| c.0).collect::<Vec<_>>()), Some(vec![4640, 7840, 9920]), "{rows:?}");
    assert!(rows.contains(&vec![(7840, "Totals".to_string())]), "{rows:?}");

    let pt = pptx(std::slice::from_ref(&p), "Bill");
    assert!(pt.starts_with(b"PK"));
    assert!(pt.windows(b"ppt/slides/slide1.xml".len()).any(|w| w == b"ppt/slides/slide1.xml"));
    let slide_xml = part(&pt, "ppt/slides/slide1.xml");
    assert!(slide_xml.contains("<a:tbl>"));
    assert!(slide_xml.contains("gridSpan=\"2\""));
    assert_eq!(slide_xml.matches("<a:tr ").count(), 4);
}

#[test]
fn a_staircase_of_blocks_is_not_a_huge_table() {
    // Row k holds blocks in columns k and k + 1: every column has two members and every row
    // two columns, so without a cap this would be one table of (n / 2)² cells.
    let n = 4000;
    let blocks: Vec<Block> = (0..n)
        .map(|i| {
            let (row, col) = (i / 2, i / 2 + i % 2);
            let (x, y) = (10.0 + col as f64 * 20.0, 10_000.0 - row as f64 * 14.0);
            Block {
                text: "x".into(),
                rect: [x, y, x + 8.0, y + 12.0],
                size: 11.0,
                bold: false,
                italic: false,
                color: [0.0; 3],
                rotation: 0.0,
                space_around: [false; 2],
                font: String::new(),
                line_pitch: 0.0,
            }
        })
        .collect();
    let started = std::time::Instant::now();
    let (tables, _) = tables(&blocks, &[]);
    assert!(tables.iter().all(|t| t.cols.len() <= MAX_COLS), "{} columns", tables.iter().map(|t| t.cols.len()).max().unwrap_or(0));
    assert!(started.elapsed() < std::time::Duration::from_secs(5), "took {:?}", started.elapsed());
}

#[test]
fn word_opens_tables_up_to_its_column_limit() {
    // Rows of short numbers on a regular grid, n columns wide.
    let grid = |n: usize| Page {
        width: 1500.0,
        height: 792.0,
        blocks: (0..3)
            .flat_map(|row| {
                (0..n).map(move |col| {
                    let (x, y) = (20.0 + col as f64 * 22.0, 700.0 - row as f64 * 14.0);
                    Block {
                        text: (col + 1).to_string(),
                        rect: [x, y, x + 8.0, y + 8.0],
                        size: 8.0,
                        bold: false,
                        italic: false,
                        color: [0.0; 3],
                        rotation: 0.0,
                        space_around: [false; 2],
                        font: String::new(),
                        line_pitch: 0.0,
                    }
                })
            })
            .collect(),
        images: Vec::new(),
        background: None,
        rules: Vec::new(),
    };
    let grid_cols = |p: &Page| part(&docx(std::slice::from_ref(p), "Grid"), "word/document.xml").matches("<w:gridCol ").count();
    assert_eq!(grid_cols(&grid(63)), 63, "63 columns is still a table");
    // Word refuses to open a document with a 64-column table, so that grid stays text.
    assert_eq!(grid_cols(&grid(64)), 0);
}

fn block(t: &str, x0: f64, y0: f64, x1: f64, y1: f64) -> Block {
    Block {
        text: t.into(),
        rect: [x0, y0, x1, y1],
        size: 12.0,
        bold: false,
        italic: false,
        color: [0.0; 3],
        rotation: 0.0,
        space_around: [false; 2],
        font: String::new(),
        line_pitch: 0.0,
    }
}

/// #2806: a sentence whose link is set in another colour or font runs on as separate blocks
/// on one line. They are not table columns, even when several such lines share left edges.
#[test]
fn a_link_inside_a_sentence_is_not_a_table_column() {
    let blue = |t: &str, x0: f64, y0: f64, x1: f64, y1: f64| Block { color: [0.02, 0.388, 0.757], ..block(t, x0, y0, x1, y1) };
    let p = Page {
        width: 612.0,
        height: 792.0,
        blocks: vec![
            block("6.3. 2. All content shown at", 121.7, 710.3, 272.0, 724.9),
            blue("http", 273.5, 710.3, 294.1, 724.9),
            blue("s", 294.1, 709.8, 298.8, 725.8),
            blue("://women", 298.8, 710.3, 348.0, 724.9),
            blue("g", 348.1, 709.8, 353.7, 725.8),
            blue("randprix.fide.com", 353.7, 710.3, 443.2, 724.9),
            block("shall be reviewed and approved by the Press Officer.", 164.3, 622.5, 533.1, 724.9),
            block("6.3. 3. The Organiser shall warrant that", 121.7, 601.8, 345.1, 616.5),
            blue("https://womengrandprix.fide.com", 350.2, 601.3, 519.9, 617.4),
            block("is managed in a professional way and furthermore that it is capable of", 164.3, 557.9, 533.0, 616.5),
            block("6. 3. 4. The Press Officer shall report to the FIDE Head of PR.", 121.7, 516.6, 530.3, 551.9),
            block("conducted during a WGP tournament.", 164.3, 502.0, 352.5, 516.6),
        ],
        images: Vec::new(),
        background: None,
        rules: Vec::new(),
    };
    let h = html(std::slice::from_ref(&p), "Regulations");
    assert!(!h.contains("<table>"), "running text became a table: {h}");
    // The link is a run of its sentence, in its own colour (#4158).
    assert!(h.contains("<p>6.3. 2. All content shown at <span style=\"color:#0563C1\">http</span>"), "{h}");
    for b in &p.blocks {
        assert!(h.contains(&b.text), "{} was lost: {h}", b.text);
    }
}

/// #2806: lines that each run on into a link starting at the same place are sentences, not a
/// two-column table, even three in a row.
#[test]
fn sentences_that_run_on_into_links_are_not_a_table() {
    let blue = |t: &str, x0: f64, y0: f64, x1: f64, y1: f64| Block { color: [0.02, 0.388, 0.757], ..block(t, x0, y0, x1, y1) };
    let mut blocks = Vec::new();
    for (n, lead) in ["Rules are published at", "Pairings are posted at", "Results are listed at"].iter().enumerate() {
        let y = 700.0 - 16.0 * n as f64;
        blocks.push(block(lead, 72.0, y, 211.0, y + 12.0));
        blocks.push(blue("https://example.org/event", 212.5, y, 360.0, y + 12.0));
    }
    let p = Page { width: 612.0, height: 792.0, blocks, images: Vec::new(), background: None, rules: Vec::new() };
    let h = html(std::slice::from_ref(&p), "Event");
    assert!(!h.contains("<table>"), "sentences became a table: {h}");
    assert_eq!(h.matches("https://example.org/event").count(), 3, "{h}");
}

/// A continuation can drift into a grid column covered by the preceding cell's span.
/// It must remain available as paragraph text if that slot never becomes an output cell.
#[test]
fn table_spans_do_not_consume_text_they_do_not_emit() {
    let mut blocks = vec![
        Block { size: 12.0, ..block("ABCDEFGHIJK", 72.1, 697.0, 151.3, 710.8) },
        Block { size: 12.0, color: [0.0, 0.0, 1.0], ..block("LOST", 150.4, 697.0, 179.2, 710.8) },
        Block { size: 12.0, ..block("R0", 250.0, 697.0, 264.4, 710.8) },
    ];
    for row in 1..=4 {
        let y = 697.0 - f64::from(row) * 50.0;
        for (text, left, right) in [(format!("L{row}"), 72.1, 86.5), (format!("M{row}"), 146.4, 160.8), (format!("R{row}"), 250.0, 264.4)] {
            blocks.push(Block { size: 12.0, ..block(&text, left, y, right, y + 13.8) });
        }
    }
    let p = Page { width: 612.0, height: 792.0, blocks, ..Page::default() };
    let (tables, consumed) = tables(&p.blocks, &p.rules);
    assert_eq!(tables.len(), 1);
    assert_eq!(tables[0].rows[0][0].span, 2);
    assert!(!consumed[1], "a covered slot did not emit its text");
    assert!(consumed.iter().enumerate().all(|(index, used)| index == 1 || *used));
    let outputs = [
        html(std::slice::from_ref(&p), "Continuations"),
        part(&docx(std::slice::from_ref(&p), "Continuations"), "word/document.xml"),
        rtf(std::slice::from_ref(&p)),
        part(&pptx(std::slice::from_ref(&p), "Continuations"), "ppt/slides/slide1.xml"),
    ];
    for output in outputs {
        for b in &p.blocks {
            assert_eq!(output.matches(&b.text).count(), 1, "{} must survive exactly once", b.text);
        }
    }
}

/// #2806: a superscript right after a number ("1" "st") continues its cell; the prize table
/// around it stays a table.
#[test]
fn a_superscript_beside_a_number_keeps_its_table() {
    let mut blocks = vec![block("PLACE", 100.0, 700.0, 140.0, 712.0), block("PRIZE (euros)", 300.0, 700.0, 380.0, 712.0)];
    for (n, (row, sup)) in [("1", "st"), ("2", "nd"), ("3", "rd"), ("4", "th")].iter().enumerate() {
        let y = 680.0 - 20.0 * n as f64;
        blocks.push(block(row, 100.0, y, 106.0, y + 12.0));
        blocks.push(Block { size: 8.0, ..block(sup, 106.0, y + 5.0, 113.0, y + 13.0) });
        blocks.push(block(&format!("{},000", 30 - 5 * n), 300.0, y, 340.0, y + 12.0));
    }
    let p = Page { width: 612.0, height: 792.0, blocks, images: Vec::new(), background: None, rules: Vec::new() };
    let h = html(std::slice::from_ref(&p), "Prizes");
    assert!(h.contains("<table>"), "the prize table was lost: {h}");
    assert!(h.contains("30,000") && h.contains("15,000"), "{h}");
    let (tables, consumed) = tables(&p.blocks, &p.rules);
    assert!(consumed.iter().all(|used| *used), "ordinary table continuations stay in their cells");
    let cells: Vec<&str> = tables.iter().flat_map(|t| &t.rows).flatten().map(|c| c.text.as_str()).collect();
    assert!(["st", "nd", "rd", "th"].iter().all(|suffix| cells.contains(suffix)));
}

#[test]
fn two_column_body_text_is_not_mistaken_for_a_table() {
    let para = |t: &str, x: f64, y: f64| Block {
        text: t.into(),
        rect: [x, y, x + 200.0, y + 90.0], // nine lines tall: body text, not a cell
        size: 11.0,
        bold: false,
        italic: false,
        color: [0.0; 3],
        rotation: 0.0,
        space_around: [false; 2],
        font: String::new(),
        line_pitch: 0.0,
    };
    let p = Page {
        width: 612.0,
        height: 792.0,
        blocks: vec![
            para("Left column text of the page, long enough to be a flowing paragraph.", 72.0, 500.0),
            para("Right column text of the page, long enough to be a flowing paragraph.", 320.0, 500.0),
            para("Second left block, still a tall flowing paragraph rather than a cell.", 72.0, 400.0),
            para("Second right block, still a tall flowing paragraph rather than a cell.", 320.0, 400.0),
        ],
        images: Vec::new(),
        background: None,
        rules: Vec::new(),
    };
    let h = html(&[p], "Paper");
    assert!(!h.contains("<table>"), "tall two-column text must stay paragraphs: {h}");
}

/// #1936: every picture Word is told to draw (`r:embed`) names a relationship whose target is a
/// file in the package, with a content type; JPEG pictures too, inline or placed.
#[test]
fn word_pictures_resolve_to_media_in_the_package() {
    let jpeg = Image { ext: "jpg", bytes: [0xFF, 0xD8, 0xFF, 0xD9].as_slice().into(), ..page().images[0].clone() };
    for placed in [false, true] {
        let mut p = page();
        p.images = vec![jpeg.clone()];
        if placed {
            p.images[0].rect = [72.0, 640.0, 272.0, 790.0];
            p.blocks[0].rect = [72.0, 700.0, 300.0, 760.0];
        }
        let zip = docx(&[p], "T");
        let xml = part(&zip, "word/document.xml");
        assert_eq!(xml.contains("<wp:anchor "), placed, "{xml}");
        let rels = part(&zip, "word/_rels/document.xml.rels");
        let embed = xml.split("r:embed=\"").nth(1).and_then(|r| r.split('"').next()).unwrap();
        let rel = rels.split(&format!("Id=\"{embed}\"")).nth(1).unwrap();
        assert!(rel.contains("relationships/image\""), "{rels}");
        let target = rel.split("Target=\"").nth(1).and_then(|t| t.split('"').next()).unwrap();
        assert_eq!(target, "media/image1.jpg");
        assert!(zip.windows(21).any(|w| w == b"word/media/image1.jpg"));
        assert!(part(&zip, "[Content_Types].xml").contains("Extension=\"jpg\" ContentType=\"image/jpeg\""));
        assert!(xml.matches("<wp:docPr ").count() == 1 && !xml.contains("<v:imagedata"));
    }
}

#[test]
fn word_export_bounds_the_number_of_pictures_and_skips_empty_ones() {
    let mut p = page();
    let one = p.images[0].clone();
    p.images = vec![Image { bytes: [].as_slice().into(), ..one.clone() }];
    p.images.extend(std::iter::repeat_n(one, MAX_MEDIA + 10));
    let zip = docx(&[p], "T");
    let rels = part(&zip, "word/_rels/document.xml.rels");
    assert_eq!(rels.matches("relationships/image\"").count(), MAX_MEDIA);
}

/// The flowing paragraphs of a Word document (table cells left out), each as its runs' text
/// and whether the run is italic.
fn word_paragraphs(xml: &str) -> Vec<Vec<(String, bool)>> {
    let body = xml.split("<w:tbl>").map(|s| s.split_once("</w:tbl>").map_or(s, |(_, after)| after)).collect::<String>();
    body.split("<w:p>")
        .skip(1)
        .map(|p| {
            let p = p.split_once("</w:p>").map_or(p, |(inside, _)| inside);
            p.split("<w:r>")
                .skip(1)
                .filter_map(|r| {
                    let text = r.split_once("<w:t xml:space=\"preserve\">")?.1.split_once("</w:t>")?.0;
                    Some((text.to_string(), r.contains("<w:i/>")))
                })
                .collect::<Vec<_>>()
        })
        .filter(|runs| !runs.is_empty())
        .collect()
}

fn runs(r: &[(&str, bool)]) -> Vec<(String, bool)> {
    r.iter().map(|(t, i)| (t.to_string(), *i)).collect()
}

/// "Before *Chevron* after." on one line: the roman text, the italic case name and the roman
/// text after it, the way reading blocks split a sentence at its style changes (#4158). The
/// italic face stands a little taller than the roman one around it.
fn italic_sentence() -> Vec<Block> {
    vec![
        block("Before", 72.0, 700.0, 110.0, 712.0),
        Block { italic: true, ..block("Chevron", 113.0, 700.0, 158.0, 712.6) },
        block("after.", 161.0, 700.0, 190.0, 712.0),
    ]
}

/// #4158: a run in another style inside a sentence stays in that sentence's paragraph, as a
/// run in its own style, in every Office format.
#[test]
fn an_italic_word_stays_in_its_sentence() {
    let mut blocks = italic_sentence();
    blocks.push(block("The next line is a paragraph of its own.", 72.0, 684.0, 300.0, 696.0));
    let p = Page { width: 612.0, height: 792.0, blocks, images: Vec::new(), background: None, rules: Vec::new() };
    let xml = part(&docx(std::slice::from_ref(&p), "Opinion"), "word/document.xml");
    assert_eq!(
        word_paragraphs(&xml),
        vec![runs(&[("Before ", false), ("Chevron ", true), ("after.", false)]), runs(&[("The next line is a paragraph of its own.", false)])],
        "{xml}"
    );
    let h = html(std::slice::from_ref(&p), "Opinion");
    assert!(h.contains("<p>Before <em>Chevron </em>after.</p>"), "{h}");
    let r = rtf(std::slice::from_ref(&p));
    let size = Some(24);
    assert_eq!(
        rtf_paras(&r).first(),
        Some(&vec![("Before ".into(), false, false, size), ("Chevron ".into(), false, true, size), ("after.".into(), false, false, size)]),
        "{r}"
    );
    // The longest line is the slide's title; the sentence is one paragraph of the body.
    let pxml = part(&pptx(std::slice::from_ref(&p), "Opinion"), "ppt/slides/slide1.xml");
    assert!(
        pxml.contains("<a:p><a:r><a:rPr sz=\"1200\"></a:rPr><a:t>Before </a:t></a:r><a:r><a:rPr sz=\"1200\" i=\"1\"></a:rPr><a:t>Chevron </a:t></a:r><a:r><a:rPr sz=\"1200\"></a:rPr><a:t>after.</a:t></a:r></a:p>"),
        "{pxml}"
    );
}

/// #4158: the runs keep their order along the line whatever order the blocks come in, and the
/// paragraph keeps its place on the page, though the italic run stands taller than the first.
#[test]
fn a_sentence_keeps_its_reading_order() {
    let mut blocks = vec![block("Then the next line.", 72.0, 684.0, 200.0, 696.0)];
    blocks.extend(italic_sentence().into_iter().rev());
    let p = Page { width: 612.0, height: 792.0, blocks, images: Vec::new(), background: None, rules: Vec::new() };
    let xml = part(&docx(std::slice::from_ref(&p), "Opinion"), "word/document.xml");
    assert_eq!(
        word_paragraphs(&xml),
        vec![runs(&[("Before ", false), ("Chevron ", true), ("after.", false)]), runs(&[("Then the next line.", false)])],
        "{xml}"
    );
}

/// The text of a block leaves out the spaces at its ends, and the box of a run often takes in
/// its trailing space, so runs can touch. The source's own space still separates them; runs
/// that touch with no space between them (a superscript) stay joined.
#[test]
fn runs_keep_the_spaces_the_source_had_between_them() {
    let blocks = vec![
        Block { space_around: [false, true], ..block("Before", 72.0, 700.0, 113.0, 712.0) },
        Block { italic: true, ..block("Chevron", 113.0, 700.0, 158.0, 712.0) },
        Block { space_around: [true, false], ..block("after.", 158.0, 700.0, 190.0, 712.0) },
        block("E = mc", 72.0, 660.0, 110.0, 672.0),
        Block { size: 8.0, ..block("2", 110.0, 665.0, 115.0, 673.0) },
    ];
    let p = Page { width: 612.0, height: 792.0, blocks, images: Vec::new(), background: None, rules: Vec::new() };
    let xml = part(&docx(std::slice::from_ref(&p), "Spaces"), "word/document.xml");
    assert_eq!(
        word_paragraphs(&xml),
        vec![runs(&[("Before ", false), ("Chevron ", true), ("after.", false)]), runs(&[("E = mc", false), ("2", false)])],
        "{xml}"
    );
}
/// Text turned another way (a label up the margin) is not a run of the line it touches.
#[test]
fn turned_text_is_not_a_run_of_the_line_beside_it() {
    let blocks = vec![block("Before", 72.0, 700.0, 110.0, 712.0), Block { rotation: 90.0, ..block("SIDE", 111.0, 690.0, 123.0, 720.0) }];
    let p = Page { width: 612.0, height: 792.0, blocks, images: Vec::new(), background: None, rules: Vec::new() };
    let h = html(std::slice::from_ref(&p), "Turned");
    assert!(h.contains("<p>Before</p>") && h.contains("<p>SIDE</p>"), "{h}");
}
/// A block that starts where the line above ends is the next line, not a run of it.
#[test]
fn a_block_on_the_next_line_starts_a_paragraph() {
    let blocks = vec![
        block("The first line ends here", 72.0, 700.0, 190.0, 712.0),
        Block { italic: true, ..block("and the next starts there.", 190.5, 690.0, 320.0, 702.0) },
    ];
    let p = Page { width: 612.0, height: 792.0, blocks, images: Vec::new(), background: None, rules: Vec::new() };
    let xml = part(&docx(std::slice::from_ref(&p), "Lines"), "word/document.xml");
    assert_eq!(word_paragraphs(&xml), vec![runs(&[("The first line ends here", false)]), runs(&[("and the next starts there.", true)])], "{xml}");
}

/// A superscript beside a table cell stays in the table: table detection consumes it before
/// paragraphs are formed, and a sentence after the table still keeps its italic run.
#[test]
fn table_cells_are_not_runs_of_a_paragraph() {
    let mut blocks = vec![block("PLACE", 100.0, 700.0, 140.0, 712.0), block("PRIZE (euros)", 300.0, 700.0, 380.0, 712.0)];
    for (n, (row, sup)) in [("1", "st"), ("2", "nd"), ("3", "rd")].iter().enumerate() {
        let y = 680.0 - 20.0 * n as f64;
        blocks.push(block(row, 100.0, y, 106.0, y + 12.0));
        blocks.push(Block { size: 8.0, ..block(sup, 106.0, y + 5.0, 113.0, y + 13.0) });
        blocks.push(block(&format!("{},000", 30 - 5 * n), 300.0, y, 340.0, y + 12.0));
    }
    blocks.extend(italic_sentence().into_iter().map(|b| Block { rect: [b.rect[0], b.rect[1] - 200.0, b.rect[2], b.rect[3] - 200.0], ..b }));
    let p = Page { width: 612.0, height: 792.0, blocks, images: Vec::new(), background: None, rules: Vec::new() };
    let xml = part(&docx(std::slice::from_ref(&p), "Prizes"), "word/document.xml");
    assert_eq!(xml.matches("<w:tbl>").count(), 1, "{xml}");
    for cell in ["st", "nd", "rd", "30,000"] {
        assert_eq!(xml.matches(&format!("preserve\">{cell}</w:t>")).count(), 1, "{cell}: {xml}");
    }
    // The cells are all in the table: the only flowing paragraph is the sentence.
    assert_eq!(word_paragraphs(&xml), vec![runs(&[("Before ", false), ("Chevron ", true), ("after.", false)])], "{xml}");
}

/// A bold lead-in followed by body text on its line is body text, not a heading; a heading
/// with a smaller footnote marker after it stays a heading.
#[test]
fn a_paragraph_is_a_heading_only_when_its_text_is() {
    let blocks = vec![
        Block { size: 24.0, ..block("Annual Report", 72.0, 740.0, 250.0, 764.0) },
        Block { size: 14.0, ..block("1", 251.0, 752.0, 258.0, 766.0) },
        Block { bold: true, ..block("Summary", 72.0, 700.0, 125.0, 712.0) },
        block("the year closed with more members than it opened with, and fewer debts.", 128.0, 700.0, 540.0, 712.0),
    ];
    let p = Page { width: 612.0, height: 792.0, blocks, images: Vec::new(), background: None, rules: Vec::new() };
    let xml = part(&docx(std::slice::from_ref(&p), "Report"), "word/document.xml");
    assert_eq!(xml.matches("<w:pStyle w:val=\"Heading1\"/>").count(), 1, "{xml}");
    assert!(!xml.contains("Heading2"), "the lead-in made its paragraph a heading: {xml}");
    assert_eq!(word_paragraphs(&xml).len(), 2, "{xml}");
}

/// #1595: Markdown gets the headings, paragraphs and a rule between pages, in reading order;
/// images are left out.
#[test]
fn markdown_has_headings_paragraphs_and_page_rules_in_order() {
    let md = markdown(&[page(), page()]);
    let order: Vec<usize> = ["# Annual Report\n\n", "## Overview\n\n", "Some \\<body\\> text \\& more", "Body text after the picture", "\n\n---\n\n"]
        .iter()
        .map(|x| md.find(x).unwrap_or_else(|| panic!("{x:?} missing in {md}")))
        .collect();
    assert!(order.windows(2).all(|w| w[0] < w[1]), "{md}");
    assert_eq!(md.matches("\n---\n").count(), 1, "one rule between two pages: {md}");
    assert_eq!(md.matches("# Annual Report").count(), 2, "{md}");
    assert!(!md.contains("PNG") && !md.contains("!["), "images are left out: {md}");
    assert!(md.ends_with(".\n") && !md.ends_with("\n\n"), "{md:?}");
}

/// #1595: text Markdown would read as markup stays text, emphasis wraps a run without its outer
/// spaces, and a detected table becomes a pipe table with its first row as the header.
#[test]
fn markdown_escapes_markup_and_keeps_emphasis_and_tables() {
    let b = |t: &str, y: f64, bold: bool, italic: bool| Block {
        text: t.into(),
        rect: [72.0, y, 500.0, y + 11.0],
        size: 11.0,
        bold,
        italic,
        color: [0.0; 3],
        rotation: 0.0,
        space_around: [false; 2],
        font: String::new(),
        line_pitch: 0.0,
    };
    let p = Page {
        width: 612.0,
        height: 792.0,
        blocks: vec![
            b("- not a list item, and long enough to make eleven points the body size here", 700.0, false, false),
            b("1. not a numbered item either", 650.0, false, false),
            b("*stars* _under_ `tick` [link](x) a|b # #tag\u{1}\nnext", 600.0, false, false),
            b("Strong words in a sentence of their own.", 550.0, true, false),
            b("slanted", 500.0, false, true),
        ],
        images: Vec::new(),
        background: None,
        rules: Vec::new(),
    };
    let md = markdown(&[p]);
    assert!(md.contains("\\- not a list item"), "{md}");
    assert!(md.contains("1\\. not a numbered item"), "{md}");
    assert!(md.contains("\\*stars\\* \\_under\\_ \\`tick\\` \\[link\\](x) a\\|b \\# \\#tag next"), "{md}");
    assert!(md.contains("**Strong words in a sentence of their own.**"), "{md}");
    // Markdown reads no emphasis where a marker sits next to a space: the outer spaces go outside.
    assert_eq!(emphasis(" two words ", true, false, false, false), " **two words** ");
    assert_eq!(emphasis("both", true, true, true, true), "***both***");
    assert_eq!(emphasis("  ", true, true, true, true), "  ", "nothing to mark");
    // Runs in one style are one: two bold runs side by side don't meet as `****`.
    assert_eq!(paragraph(&[("hello", true, false), ("world", true, false)]), "**helloworld**");
    // Markers inside a word would stay literal in CommonMark, so a run there gets HTML tags.
    assert_eq!(paragraph(&[("foo", false, false), (".", true, false), ("bar", false, false)]), "foo<strong>.</strong>bar");
    assert_eq!(paragraph(&[("x", true, false), ("y", false, true)]), "<strong>x</strong>*y*", "two styles side by side");
    // `*` may sit inside a word, and before punctuation that follows a letter.
    assert_eq!(paragraph(&[("foo", false, false), ("bar", true, false), ("baz", false, false)]), "foo**bar**baz");
    assert_eq!(paragraph(&[("a ", false, false), ("b", true, false), (" c", false, false)]), "a **b** c");
    assert_eq!(paragraph(&[("say ", false, false), ("this", false, true), (", then", false, false)]), "say *this*, then");
    assert!(md.contains("*slanted*"), "{md}");
    assert!(!md.chars().any(|c| !allowed(c)), "{md:?}");

    let md = markdown(&[table_page()]);
    let rows: Vec<&str> = md.lines().filter(|l| l.starts_with('|')).collect();
    assert_eq!(rows.first(), Some(&"| Meter | Unit | Reading |"), "{md}");
    assert_eq!(rows.get(1), Some(&"| --- | --- | --- |"), "{md}");
    assert!(rows.contains(&"| A1 | kWh | 37414.00 |"), "{md}");
    assert!(rows.iter().all(|r| r.matches(" | ").count() == 2), "every row has the header's three cells: {md}");
}

/// #3657: two-column text finishes the left column before starting the right column across
/// Word, HTML, RTF, Markdown and PowerPoint, and text turned 90° exports in reading order rather
/// than last line first.
#[test]
fn two_column_and_turned_text_export_in_reading_order() {
    let para = |t: &str, x: f64, y0: f64, y1: f64, size: f64| Block {
        text: t.into(),
        rect: [x, y0, x + 130.0, y1],
        size,
        bold: false,
        italic: false,
        color: [0.0; 3],
        rotation: 0.0,
        space_around: [false; 2],
        font: String::new(),
        line_pitch: 0.0,
    };
    let columns = Page {
        width: 595.0,
        height: 842.0,
        blocks: vec![
            para("Two columns", 50.0, 790.0, 808.0, 18.0),
            para("A1 first paragraph A2 first paragraph A3 first paragraph", 50.0, 720.0, 762.0, 12.0),
            para("B1 second paragraph B2 second paragraph", 50.0, 675.0, 702.0, 12.0),
            para("B3 second paragraph B4 second paragraph", 320.0, 735.0, 762.0, 12.0),
            para("C1 third paragraph C2 third paragraph", 320.0, 695.0, 722.0, 12.0),
        ],
        images: Vec::new(),
        rules: Vec::new(),
        background: None,
    };
    let expected_cols = ["Two columns", "A1 first paragraph", "B1 second paragraph", "B3 second paragraph", "C1 third paragraph"];
    for (fmt, out) in [
        ("html", html(std::slice::from_ref(&columns), "Columns")),
        ("docx", part(&docx(std::slice::from_ref(&columns), "Columns"), "word/document.xml")),
        ("rtf", rtf(std::slice::from_ref(&columns))),
        ("md", markdown(std::slice::from_ref(&columns))),
        ("pptx", part(&pptx(std::slice::from_ref(&columns), "Columns"), "ppt/slides/slide1.xml")),
    ] {
        let positions: Vec<usize> = expected_cols.iter().map(|s| out.find(s).unwrap_or_else(|| panic!("{s} missing in {fmt}: {out}"))).collect();
        assert!(positions.windows(2).all(|w| w[0] < w[1]), "{fmt} out of order: {positions:?}\n{out}");
    }

    // Text turned 90 degrees clockwise (rotation = -90°): lines run top to bottom (y = 540
    // down to 468) and follow each other right to left (x = 676, 654.4, 632.8, 611.2).
    let turned_line = |t: &str, x: f64, size: f64| Block {
        text: t.into(),
        rect: [x - size, 468.0, x, 540.0],
        size,
        bold: false,
        italic: false,
        color: [0.0; 3],
        rotation: -90.0,
        space_around: [false; 2],
        font: String::new(),
        line_pitch: 0.0,
    };
    let rotated = Page {
        width: 792.0,
        height: 612.0,
        blocks: vec![
            turned_line("Line one", 676.0, 20.0),
            turned_line("Line two", 654.4, 18.0),
            turned_line("Line three", 632.8, 18.0),
            turned_line("Line four", 611.2, 18.0),
        ],
        images: Vec::new(),
        rules: Vec::new(),
        background: None,
    };
    let expected_lines = ["Line one", "Line two", "Line three", "Line four"];
    for (fmt, out) in [
        ("html", html(std::slice::from_ref(&rotated), "Rotated")),
        ("docx", part(&docx(std::slice::from_ref(&rotated), "Rotated"), "word/document.xml")),
        ("rtf", rtf(std::slice::from_ref(&rotated))),
        ("md", markdown(std::slice::from_ref(&rotated))),
        ("pptx", part(&pptx(std::slice::from_ref(&rotated), "Rotated"), "ppt/slides/slide1.xml")),
    ] {
        let positions: Vec<usize> = expected_lines.iter().map(|s| out.find(s).unwrap_or_else(|| panic!("{s} missing in {fmt}: {out}"))).collect();
        assert!(positions.windows(2).all(|w| w[0] < w[1]), "{fmt} out of order: {positions:?}\n{out}");
    }

    // The same lines, stored bottom-to-top. Rotated lines do not join one paragraph, and
    // Word's positioned boxes must follow reading order rather than the file's block order.
    let mut shuffled = rotated.clone();
    shuffled.blocks.reverse();
    for (fmt, out) in [
        ("html", html(std::slice::from_ref(&shuffled), "Rotated")),
        ("docx", part(&docx(std::slice::from_ref(&shuffled), "Rotated"), "word/document.xml")),
        ("rtf", rtf(std::slice::from_ref(&shuffled))),
        ("md", markdown(std::slice::from_ref(&shuffled))),
        ("pptx", part(&pptx(std::slice::from_ref(&shuffled), "Rotated"), "ppt/slides/slide1.xml")),
    ] {
        let positions: Vec<usize> = expected_lines.iter().map(|s| out.find(s).unwrap_or_else(|| panic!("{s} missing in {fmt}: {out}"))).collect();
        assert!(positions.windows(2).all(|w| w[0] < w[1]), "{fmt} shuffled out of order: {positions:?}\n{out}");
    }
}

/// #5149: two columns of two rows are a table when ruled lines draw its grid, and the docx keeps
/// its borders; the same text without rules (or with rules that only underline it) stays paragraphs.
#[test]
fn a_ruled_two_by_two_grid_is_a_table() {
    let blocks = vec![
        block("Name", 25.0, 250.0, 55.0, 261.0),
        block("Value", 165.0, 250.0, 195.0, 261.0),
        block("Alpha", 25.0, 225.0, 55.0, 236.0),
        block("One", 165.0, 225.0, 185.0, 236.0),
    ];
    let grid = vec![
        [20.0, 270.0, 300.0, 270.0],
        [20.0, 245.0, 300.0, 245.0],
        [20.0, 220.0, 300.0, 220.0],
        [20.0, 220.0, 20.0, 270.0],
        [160.0, 220.0, 160.0, 270.0],
        [300.0, 220.0, 300.0, 270.0],
    ];
    let (found, consumed) = tables(&blocks, &grid);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].ruled, Some([true; 4]), "the grid's frame is ruled on every side");
    assert_eq!(found[0].rows.len(), 2);
    assert!(consumed.iter().all(|used| *used));
    let p = Page { width: 320.0, height: 300.0, blocks: blocks.clone(), rules: grid, ..Page::default() };
    let xml = part(&docx(std::slice::from_ref(&p), "Grid"), "word/document.xml");
    assert_eq!(xml.matches("<w:tbl>").count(), 1, "{xml}");
    assert!(xml.contains("w:val=\"single\"") && !xml.contains("w:val=\"nil\""), "{xml}");

    assert!(tables(&blocks, &[]).0.is_empty(), "alignment alone does not make two by two a table");
    let underlines = [[20.0, 245.0, 300.0, 245.0]];
    assert!(tables(&blocks, &underlines).0.is_empty(), "a rule between the rows alone is no grid");
}

/// A grid drawn with inside lines only gets inside borders in Word, not a box the page never
/// draws; an outer line far from the table (a page rule) is not its frame.
#[test]
fn a_ruled_table_gets_outer_borders_only_where_the_page_draws_them() {
    let blocks = vec![
        block("Name", 25.0, 250.0, 55.0, 261.0),
        block("Value", 165.0, 250.0, 195.0, 261.0),
        block("Alpha", 25.0, 225.0, 55.0, 236.0),
        block("One", 165.0, 225.0, 185.0, 236.0),
    ];
    let inside = vec![[20.0, 245.0, 300.0, 245.0], [160.0, 220.0, 160.0, 270.0]];
    let (found, _) = tables(&blocks, &inside);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].ruled, Some([false; 4]));
    let xml = docx_table(&found[0]);
    for edge in ["insideH", "insideV"] {
        assert!(xml.contains(&format!("<w:{edge} w:val=\"single\"")), "{xml}");
    }
    for edge in ["top", "left", "bottom", "right"] {
        assert!(xml.contains(&format!("<w:{edge} w:val=\"nil\"/>")), "{xml}");
    }

    let mut ruled_top = inside.clone();
    ruled_top.push([20.0, 270.0, 300.0, 270.0]);
    ruled_top.push([0.0, 500.0, 320.0, 500.0]);
    ruled_top.push([0.0, 0.0, 320.0, 0.0]);
    assert_eq!(tables(&blocks, &ruled_top).0[0].ruled, Some([true, false, false, false]), "only the top line near the table frames it");
}

/// A line of 10 pt text from `x0` to `x1` whose box starts at `y0`: 12 pt tall, so lines 14 pt
/// apart leave 2 pt between their boxes.
fn line(t: &str, x0: f64, x1: f64, y0: f64) -> Block {
    Block { size: 10.0, ..block(t, x0, y0, x1, y0 + 12.0) }
}

/// The text of each flowing paragraph Word gets for a page of `blocks`.
fn word_texts(blocks: Vec<Block>) -> Vec<String> {
    let p = Page { width: 612.0, height: 792.0, blocks, ..Page::default() };
    let xml = part(&docx(&[p], "Lines"), "word/document.xml");
    word_paragraphs(&xml).into_iter().map(|runs| runs.into_iter().map(|(t, _)| t).collect()).collect()
}

/// A sentence over three lines, as the reading blocks give it: split at each style change, a
/// bold name in the first line and a slanted name in the second whose box leans 2.5 pt into the
/// comma after it (#4158). The next paragraph follows after paragraph space.
fn wrapped_sentence() -> Vec<Block> {
    vec![
        line("The parties to this lease are the owner,", 72.0, 262.0, 700.0),
        Block { bold: true, ..line("Harbour Lane Properties", 265.0, 400.0, 700.0) },
        line(", of 4 Quay Street, and the", 400.5, 540.0, 700.0),
        line("tenant named in the schedule,", 72.0, 215.0, 686.0),
        Block { italic: true, ..line("Blue Finch Studio", 218.0, 312.0, 686.0) },
        line(", who agree as follows to rent the upper", 309.5, 538.0, 686.0),
        line("rooms for the whole of the term.", 72.0, 230.0, 672.0),
        line("Rent is paid monthly in advance.", 72.0, 230.0, 640.0),
    ]
}

/// #4158: a sentence that wraps onto the next line after a change of style is one paragraph in
/// every format, its lines joined by a word space.
#[test]
fn a_sentence_that_wraps_after_a_style_change_is_one_paragraph() {
    let sentence = "The parties to this lease are the owner, Harbour Lane Properties, of 4 Quay Street, and the tenant named in the \
schedule, Blue Finch Studio, who agree as follows to rent the upper rooms for the whole of the term.";
    assert_eq!(word_texts(wrapped_sentence()), [sentence, "Rent is paid monthly in advance."]);
    let p = Page { width: 612.0, height: 792.0, blocks: wrapped_sentence(), ..Page::default() };
    let h = html(std::slice::from_ref(&p), "Lease");
    assert_eq!(h.matches("<p>").count(), 2, "{h}");
    assert!(
        h.contains(
            "<p>The parties to this lease are the owner, <strong>Harbour Lane Properties</strong>, of 4 Quay Street, and the tenant \
named in the schedule, <em>Blue Finch Studio</em>, who agree as follows to rent the upper rooms for the whole of the term.</p>"
        ),
        "{h}"
    );
    let r = rtf(std::slice::from_ref(&p));
    assert_eq!(rtf_paras(&r).len(), 2, "{r}");
    let md = markdown(std::slice::from_ref(&p));
    assert_eq!(md.trim().split("\n\n").count(), 2, "{md}");
    assert!(md.contains("of 4 Quay Street, and the tenant named in the schedule, "), "{md}");
    // On a slide the last of the paragraphs set largest is the title; the sentence is one paragraph.
    let s = part(&pptx(std::slice::from_ref(&p), "Lease"), "ppt/slides/slide1.xml");
    let slide: Vec<String> =
        s.split("<a:p>").skip(1).map(|p| p.split("<a:t>").skip(1).filter_map(|t| t.split_once("</a:t>").map(|(t, _)| t)).collect()).collect();
    assert!(slide.iter().any(|p| p == sentence), "{s}");
}

/// A slanted word's box leans into the word after it by about a quarter of its size, so that
/// word still runs on from it; text that starts further back is drawn over the text before it,
/// not after it.
#[test]
fn a_slanted_word_that_leans_into_the_next_stays_in_its_line() {
    let leaning = vec![
        line("named in the schedule,", 72.0, 180.0, 700.0),
        Block { italic: true, ..line("Blue Finch Studio", 183.0, 276.0, 700.0) },
        line(", who agree", 273.5, 330.0, 700.0),
    ];
    assert_eq!(word_texts(leaning), ["named in the schedule, Blue Finch Studio, who agree"]);
    let over = vec![line("A label", 72.0, 120.0, 700.0), line("over another", 115.0, 180.0, 700.0)];
    assert_eq!(word_texts(over), ["A label", "over another"]);
}

/// A line runs on into the next only when it reaches the right edge of the text and the next
/// starts just below at the same left edge, in the same size. A line that ends a sentence or ends
/// short, and a next line that is a heading, a list item, indented or after paragraph space, keep
/// their paragraph break. Each case is a page of its own.
#[test]
fn a_paragraph_breaks_where_its_line_does_not_run_on() {
    let full = "The tenant keeps the rooms, the stairs and the shared yard clean and in good repair";
    let next = "throughout the term of the lease";
    let first = |t: &str| line(t, 72.0, 540.0, 700.0);
    let second = |t: &str| line(t, 72.0, 240.0, 686.0);
    assert_eq!(word_texts(vec![first(full), second(next)]), [format!("{full} {next}")]);
    assert_eq!(word_texts(vec![first("Изпълнителят поддържа сървърите и мрежата на"), second("възложителя в работно състояние")]).len(), 1);
    // Chinese and Japanese wrap between characters: their lines join without a space. Korean
    // spaces its words, so its lines join with one.
    let zh = ("本合同自双方签字之日起生效，有效期", "为一年，期满前一个月双方协商续签事宜");
    assert_eq!(word_texts(vec![first(zh.0), second(zh.1)]), [format!("{}{}", zh.0, zh.1)]);
    assert_eq!(
        word_texts(vec![first("この契約は双方が署名した日から"), second("一年間有効とする")]),
        ["この契約は双方が署名した日から一年間有効とする"]
    );
    assert_eq!(word_texts(vec![first("임차인은 방과 계단을 깨끗하게"), second("유지합니다")]), ["임차인은 방과 계단을 깨끗하게 유지합니다"]);
    let heading = |b: Block| Block { bold: true, ..b };
    for (why, blocks) in [
        ("a sentence ends", vec![first(&format!("{full}.")), second(next)]),
        ("a sentence ends in quotes", vec![first("Страните се договориха „за срок от една година.“"), second(next)]),
        ("a Chinese sentence ends", vec![first("本合同自双方签字之日起生效。"), second(zh.1)]),
        ("a Japanese sentence ends in quotes", vec![first("「この契約は一年間有効ですか？」"), second("双方が署名した日から")]),
        ("the line ends short", vec![line(next, 72.0, 240.0, 700.0), line(full, 72.0, 540.0, 686.0)]),
        ("paragraph space", vec![first(full), line(next, 72.0, 240.0, 676.0)]),
        ("an indent", vec![first(full), line(next, 90.0, 258.0, 686.0)]),
        ("a larger size", vec![first(full), Block { size: 12.0, ..second(next) }]),
        ("a numbered item", vec![first(full), second("2. The tenant pays the rent")]),
        ("a lettered item", vec![first(full), second("а) поддръжка на сървърите")]),
        ("a bulleted item", vec![first(full), second("• the stairs")]),
        ("a heading below", vec![first(full), heading(second("Rent and deposit"))]),
        ("a heading above", vec![heading(first("Obligations of the tenant")), second(next)]),
    ] {
        assert_eq!(word_texts(blocks).len(), 2, "{why}");
    }
}

/// Two columns of text, the right one set half a line lower: a full line in one column never runs
/// on into the line of the other just below it, though the right column's lines reach the page's
/// right edge and the left column's start at its left.
#[test]
fn a_line_never_runs_on_into_the_other_column() {
    let left = ["The tenant keeps the rooms and the", "stairs clean and in good repair for", "the whole of the term of the lease"];
    let right = ["The landlord keeps the roof and the", "outer walls sound and dry for the", "whole of the term of the lease too"];
    let mut blocks = Vec::new();
    for (n, (l, r)) in left.iter().zip(right).enumerate() {
        let y = 700.0 - 14.0 * n as f64;
        blocks.push(line(l, 72.0, 290.0, y));
        blocks.push(line(r, 322.0, 540.0, y - 7.0));
    }
    let paragraphs = word_texts(blocks);
    for line in left.iter().chain(&right) {
        assert!(paragraphs.iter().any(|p| p.contains(line)), "{line}: {paragraphs:?}");
    }
    for p in &paragraphs {
        assert!(!(left.iter().any(|l| p.contains(l)) && right.iter().any(|r| p.contains(r))), "{p:?} mixes the columns");
    }
}

/// A poem quoted between paragraphs keeps its lines: they stop well short of the right edge the
/// prose around it reaches, so none of them is a full line that wraps.
#[test]
fn a_poem_keeps_its_lines() {
    let poem = [
        "The kettle sings beside the door",
        "the cat is curled upon the chair",
        "and rain runs down the window glass",
        "while evening settles on the stair",
    ];
    let prose = "The tenant may read aloud in the shared garden on summer evenings, as in the verse below";
    let mut blocks = vec![line(prose, 72.0, 540.0, 720.0)];
    for (n, (t, end)) in poem.iter().zip([236.0, 230.0, 248.0, 232.0]).enumerate() {
        blocks.push(line(t, 90.0, end, 696.0 - 14.0 * n as f64));
    }
    let mut expected = vec![prose];
    expected.extend(poem);
    assert_eq!(word_texts(blocks), expected);
}

#[test]
fn list_items_are_told_from_text() {
    for item in ["• item", "\u{F0B7} item", "- item", "\u{2013} item", "* item", "1. Term", "12) Rent", "3.", "a) rooms", "а) стаи"] {
        assert!(list_item(item), "{item}");
    }
    for text in ["1.5 kg of", "2026. Year", "i.e. this", "т.е. така", "38 rooms", "Rent 12)", "1234) many", ""] {
        assert!(!list_item(text), "{text}");
    }
}

/// Wrapped lines join on hostile boxes and sizes without a panic, and never lose a line's text.
#[test]
fn joining_lines_survives_hostile_boxes() {
    let mut blocks = Vec::new();
    for (i, v) in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -1.0, 0.0, 1e300].into_iter().enumerate() {
        let y = 700.0 - 14.0 * i as f64;
        blocks.push(Block { size: v, ..line(&format!("size {i}"), 72.0, 540.0, y) });
        blocks.push(Block { rect: [v, y, 540.0, y + 12.0], ..line(&format!("left {i}"), 72.0, 540.0, y) });
        blocks.push(Block { rect: [72.0, v, v, y + 12.0], ..line(&format!("box {i}"), 72.0, 540.0, y) });
        blocks.push(Block { rotation: v, ..line(&format!("turn {i}"), 72.0, 540.0, y) });
    }
    let p = Page { width: 612.0, height: 792.0, blocks, ..Page::default() };
    let outputs = [
        html(std::slice::from_ref(&p), "Hostile"),
        rtf(std::slice::from_ref(&p)),
        part(&pptx(std::slice::from_ref(&p), "Hostile"), "ppt/slides/slide1.xml"),
        word_texts(p.blocks.clone()).concat(),
    ];
    for output in outputs {
        for b in &p.blocks {
            assert!(output.contains(&b.text), "{} was lost", b.text);
        }
    }
}

/// A bulleted list as Word and LibreOffice draw one: each bullet a block of its own in a symbol
/// font, a tab stop before its item's text, between a lead-in line and the next paragraph.
fn bulleted_list(bullet: &str) -> Vec<Block> {
    let mut blocks = vec![line("The tenant looks after:", 72.0, 180.0, 700.0)];
    for (n, (text, end)) in
        [("the stairs and the landing;", 230.0), ("the shared yard and its gate;", 240.0), ("the bins, every week.", 200.0)].into_iter().enumerate()
    {
        let y = 686.0 - 14.0 * n as f64;
        blocks.push(line(bullet, 90.0, 94.6, y));
        blocks.push(line(text, 108.0, end, y));
    }
    blocks.push(line("Rent is paid monthly in advance.", 72.0, 230.0, 630.0));
    blocks
}

/// A bulleted list whose bullets are blocks of their own is one paragraph per item, each item's
/// text after its bullet, in every format: not a two-column table of bullets and text. The
/// Symbol and Wingdings bullets Word writes count, and so does a dash that opens its line. Word
/// gets a bulleted list: the bullet is its numbering's (the character the Symbol bullet shows),
/// not typed into the text.
#[test]
fn a_bulleted_list_is_paragraphs_not_a_table() {
    for (bullet, shown) in [("•", "•"), ("\u{F0B7}", "•"), ("\u{F0A7}", "▪"), ("\u{2013}", "\u{2013}")] {
        let p = Page { width: 612.0, height: 792.0, blocks: bulleted_list(bullet), ..Page::default() };
        let (found, _) = tables(&p.blocks, &[]);
        assert!(found.is_empty(), "{bullet}: {found:?}");
        let texts = ["the stairs and the landing;", "the shared yard and its gate;", "the bins, every week."];
        let items = texts.map(|t| format!("{bullet} {t}"));
        let mut expected = vec!["The tenant looks after:".to_string()];
        expected.extend(texts.iter().map(|t| t.to_string()));
        expected.push("Rent is paid monthly in advance.".into());
        assert_eq!(word_texts(p.blocks.clone()), expected, "{bullet}");
        let docx = docx(std::slice::from_ref(&p), "List");
        let xml = part(&docx, "word/document.xml");
        assert_eq!(xml.matches("<w:numPr><w:ilvl w:val=\"0\"/><w:numId w:val=\"1\"/></w:numPr>").count(), 3, "one list of three: {xml}");
        let numbering = part(&docx, "word/numbering.xml");
        assert!(numbering.contains(&format!("<w:numFmt w:val=\"bullet\"/><w:lvlText w:val=\"{shown}\"/>")), "{numbering}");
        let h = html(std::slice::from_ref(&p), "List");
        assert!(!h.contains("<table>") && items.iter().all(|i| h.contains(&format!("<p>{i}</p>"))), "{bullet}: {h}");
        assert!(!rtf(std::slice::from_ref(&p)).contains("\\trowd"), "{bullet}");
        let s = part(&pptx(std::slice::from_ref(&p), "List"), "ppt/slides/slide1.xml");
        assert!(!s.contains("<a:tbl>"), "{bullet}: {s}");
    }
}

/// A dash in a table row stands for "none": it is a cell like the others, not a bullet, so the
/// table keeps all its rows.
#[test]
fn a_dash_in_a_table_row_stays_a_cell() {
    let mut blocks = Vec::new();
    for (n, (name, first, second)) in [("Apples", "\u{2013}", "5"), ("Pears", "3", "4"), ("Plums", "2", "6")].into_iter().enumerate() {
        let y = 700.0 - 14.0 * n as f64;
        blocks.push(line(name, 72.0, 110.0, y));
        blocks.push(line(first, 200.0, 205.0, y));
        blocks.push(line(second, 225.0, 230.0, y));
    }
    let (found, consumed) = tables(&blocks, &[]);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].rows.len(), 3, "{found:?}");
    assert!(consumed.iter().all(|used| *used), "{consumed:?}");
}

/// A bullet is never a table cell, even when its items carry a second column such as an amount:
/// every item keeps its bullet in front of its text.
#[test]
fn a_bullet_is_never_a_table_cell() {
    let mut blocks = Vec::new();
    for (n, (item, amount)) in [("apples", "5 kg"), ("pears", "4 kg"), ("plums", "2 kg")].into_iter().enumerate() {
        let y = 700.0 - 14.0 * n as f64;
        blocks.push(line("•", 90.0, 94.6, y));
        blocks.push(line(item, 108.0, 140.0, y));
        blocks.push(line(amount, 300.0, 325.0, y));
    }
    let (found, _) = tables(&blocks, &[]);
    assert!(found.iter().flat_map(|t| &t.rows).flatten().all(|cell| cell.text != "•"), "{found:?}");
    let paragraphs = word_texts(blocks);
    // Word draws the bullet (its list's numbering), before the item's text.
    for item in ["apples", "pears", "plums"] {
        assert!(paragraphs.iter().any(|p| p.starts_with(item)), "{item}: {paragraphs:?}");
    }
}

/// Every item of a long list keeps its bullet, though all the items' texts start at one tab stop.
#[test]
fn a_long_bulleted_list_keeps_every_bullet_with_its_item() {
    let mut blocks = Vec::new();
    for n in 0..150 {
        let y = 2200.0 - 14.0 * f64::from(n);
        blocks.push(line("\u{F0B7}", 90.0, 94.6, y));
        blocks.push(line(&format!("item {n};"), 108.0, 160.0, y));
    }
    let (found, _) = tables(&blocks, &[]);
    assert!(found.is_empty(), "{found:?}");
    let paragraphs = word_texts(blocks);
    assert_eq!(paragraphs.len(), 150, "{paragraphs:?}");
    assert!(paragraphs.iter().enumerate().all(|(n, p)| *p == format!("item {n};")), "{paragraphs:?}");
}

#[test]
fn shared_base64_keeps_padded_unwrapped_export_bytes() {
    for (input, expected) in
        [("", ""), ("f", "Zg=="), ("fo", "Zm8="), ("foo", "Zm9v"), ("foob", "Zm9vYg=="), ("fooba", "Zm9vYmE="), ("foobar", "Zm9vYmFy")]
    {
        assert_eq!(base64(input.as_bytes()), expected);
    }
    assert_eq!(base64(&[251, 255, 255]), "+///");
    let encoded = base64(&[255; 256]);
    assert_eq!(encoded.len(), 344);
    assert!(!encoded.contains(['\r', '\n']));
    assert!(encoded.ends_with("/w=="));
}

/// An Arabic line drawn as three runs (Arabic, then a number and a Latin word in another font)
/// comes out of Word as one right-to-left paragraph in reading order: the Arabic first, then the
/// number and the word in their own order, with the spaces between the same neighbours; Arabic
/// runs are marked right to left and carry the complex-script size Word uses for them.
#[test]
fn word_writes_arabic_paragraphs_right_to_left_in_reading_order() {
    let block = |text: &str, x0: f64, x1: f64, bold: bool| Block {
        text: text.into(),
        rect: [x0, 700.0, x1, 712.0],
        size: 12.0,
        bold,
        italic: false,
        color: [0.0; 3],
        rotation: 0.0,
        space_around: [false; 2],
        font: String::new(),
        line_pitch: 0.0,
    };
    // On the page, left to right: "2026", "Law", then the Arabic (right-aligned).
    let blocks = vec![block("2026", 300.0, 326.0, false), block("Law", 329.0, 350.0, false), block("مجلس الشورى", 353.0, 420.0, true)];
    let arabic_page = Page { width: 612.0, height: 792.0, blocks, images: Vec::new(), background: None, rules: Vec::new() };
    let xml = part(&docx(&[arabic_page], "Arabic"), "word/document.xml");
    let para = xml.split("<w:p>").find(|p| p.contains("مجلس")).expect("the Arabic paragraph");
    assert!(para.starts_with("<w:pPr><w:bidi/>"), "{para}");
    let texts: Vec<&str> = para.split("<w:t xml:space=\"preserve\">").skip(1).map(|t| t.split("</w:t>").next().unwrap()).collect();
    assert_eq!(texts, ["مجلس الشورى ", "2026 ", "Law"], "reading order: {para}");
    let arabic = para.split("<w:r>").find(|r| r.contains("مجلس")).unwrap();
    assert!(arabic.contains("<w:b/><w:bCs/>") && arabic.contains("<w:szCs w:val=\"24\"/>") && arabic.contains("<w:rtl/>"), "{arabic}");
    let latin = para.split("<w:r>").find(|r| r.contains("Law")).unwrap();
    assert!(!latin.contains("<w:rtl/>"), "{latin}");

    // A Latin paragraph is untouched: no bidi, runs in page order.
    let xml = part(&docx(&[page()], "Report"), "word/document.xml");
    assert!(!xml.contains("<w:bidi/>") && !xml.contains("<w:rtl/>"));
}

/// The report: a Council memo exported to Word came out in Word's default font. Each run names
/// the PDF's font in every script slot (Word sets Arabic in the complex-script one, `cs`), in
/// paragraphs and table cells alike; a block whose PDF names no font leaves the choice to Word,
/// and a name is escaped like any other text.
#[test]
fn word_runs_name_the_pdf_font_for_arabic_and_latin_alike() {
    let named = |text: &str, x0: f64, y0: f64, font: &str| Block { font: font.into(), ..block(text, x0, y0, x0 + 120.0, y0 + 12.0) };
    let blocks =
        vec![named("مجلس الشورى 2026", 300.0, 700.0, "Simplified Arabic"), named("Plain", 72.0, 600.0, ""), named("A&B", 72.0, 500.0, "A\"&<B")];
    let page = Page { width: 612.0, height: 792.0, blocks, images: Vec::new(), background: None, rules: Vec::new() };
    let xml = part(&docx(&[page], "Memo"), "word/document.xml");
    let run = |needle: &str| xml.split("<w:r>").find(|r| r.contains(needle)).unwrap_or_else(|| panic!("{needle}: {xml}")).to_owned();
    let arabic = run("مجلس");
    let fonts = "<w:rFonts w:ascii=\"Simplified Arabic\" w:hAnsi=\"Simplified Arabic\" w:cs=\"Simplified Arabic\" w:eastAsia=\"Simplified Arabic\"/>";
    assert!(arabic.starts_with(&format!("<w:rPr>{fonts}")), "rFonts comes first in rPr: {arabic}");
    assert!(!run("Plain").contains("rFonts"));
    assert!(run("A&amp;B").contains("w:cs=\"A&quot;&amp;&lt;B\""));

    let cell = Cell {
        text: "عدد".into(),
        size: 11.0,
        bold: false,
        italic: false,
        color: [0.0; 3],
        font: "Simplified Arabic".into(),
        centred: false,
        before: 0.0,
        vmerge: None,
        span: 1,
    };
    let table = Table { rect: [0.0, 0.0, 100.0, 20.0], cols: vec![0.0], rows: vec![vec![cell]], ruled: None, rtl: false, heights: Vec::new() };
    assert!(docx_table(&table).contains(fonts));
}

/// The report: a Council memo exported to Word lost its layout. Each paragraph keeps its place in
/// the page's text column, read from its start edge (the right for Arabic): a centred title is
/// centred, a date against the left of an Arabic page is at its end edge, a body of several rows
/// filling the column is justified, a signature line away from the edge is indented, and a line
/// against the right is left to the paragraph's own (right) alignment. The margins are where the
/// content sits on the PDF page, and the space between paragraphs is kept before each.
#[test]
fn word_keeps_where_each_arabic_paragraph_sits() {
    let at = |text: &str, rect: [f64; 4]| Block { font: "Simplified Arabic".into(), rect, size: 12.0, ..block(text, 0.0, 0.0, 0.0, 0.0) };
    // The column runs from 72 to 540 on a 612 pt wide page.
    let blocks = vec![
        at("مذكرة داخلية", [250.0, 720.0, 362.0, 734.0]),                         // centred
        at("التاريخ: 17 سبتمبر 2026", [72.0, 690.0, 200.0, 704.0]),               // left: the end of an Arabic line
        at("الموضوع: طلب", [460.0, 660.0, 540.0, 674.0]),                         // right: the start
        at("نص المذكرة في عدة أسطر يملأ عرض العمود", [72.0, 560.0, 540.0, 640.0]), // justified
        at("أعده", [300.0, 500.0, 400.0, 514.0]),                                 // 140 pt from the right edge
    ];
    let page = Page { width: 612.0, height: 792.0, blocks, images: Vec::new(), background: None, rules: Vec::new() };
    let xml = part(&docx(&[page], "Memo"), "word/document.xml");
    let ppr = |needle: &str| {
        let para = xml.split("<w:p>").find(|p| p.contains(needle)).unwrap_or_else(|| panic!("{needle}: {xml}"));
        para.split("</w:pPr>").next().unwrap_or_default().to_owned()
    };
    assert!(ppr("مذكرة").contains("<w:jc w:val=\"center\"/>"), "{}", ppr("مذكرة"));
    assert!(ppr("التاريخ").contains("<w:jc w:val=\"right\"/>"), "the end edge of a right-to-left line: {}", ppr("التاريخ"));
    assert!(!ppr("الموضوع").contains("<w:jc") && !ppr("الموضوع").contains("<w:ind"), "{}", ppr("الموضوع"));
    assert!(ppr("نص المذكرة").contains("<w:jc w:val=\"both\"/>"), "{}", ppr("نص المذكرة"));
    assert!(ppr("أعده").contains("<w:ind w:left=\"2800\"/>"), "indented from the right, its start: {}", ppr("أعده"));
    // Space before: none for the first paragraph; before the subject, the 30 pt from the bottom of
    // the date's row to the bottom of the subject's, less the height Word gives its line (1.2 × 12 pt).
    assert!(ppr("مذكرة").contains("<w:spacing w:before=\"0\" w:after=\"0\"/>"));
    assert!(ppr("الموضوع").contains("<w:spacing w:before=\"312\" w:after=\"0\"/>"), "{}", ppr("الموضوع"));
    // Margins: 58 pt above the title and 72 pt on each side, as on the page; below, the memo ends
    // 500 pt up, which is no margin: an inch, so text added in Word still has the page.
    assert!(xml.contains("<w:pgMar w:top=\"1160\" w:right=\"1440\" w:bottom=\"1440\" w:left=\"1440\""), "{xml}");
}

/// An Arabic table: each cell's text sits against the right of its column, so the left edges of a
/// column don't line up. Its columns are found by their right edges; Word gets a right-to-left
/// table whose first column is the rightmost, and every format keeps the cells in page order.
#[test]
fn an_arabic_table_is_found_by_its_right_edges_and_written_right_to_left() {
    let cell = |text: &str, x1: f64, width: f64, y: f64| Block {
        font: "Simplified Arabic".into(),
        rect: [x1 - width, y, x1, y + 12.0],
        size: 11.0,
        ..block(text, 0.0, 0.0, 0.0, 0.0)
    };
    // Columns end at 540 (item), 380 (count) and 240 (notes); widths differ row to row.
    let mut blocks = Vec::new();
    for (row, y) in [(["البند", "العدد", "ملاحظات"], 700.0), (["شاشة عرض كبيرة", "2", "بديل"], 680.0), (["كاميرا", "4", "إضافة جديدة للقاعة"], 660.0)]
    {
        for ((text, x1), width) in row.iter().zip([540.0, 380.0, 240.0]).zip([90.0 - y / 20.0, 40.0 + y / 30.0, 70.0 - y / 40.0]) {
            blocks.push(cell(text, x1, if text.chars().count() < 3 { 8.0 } else { width + text.chars().count() as f64 * 2.0 }, y));
        }
    }
    let (found, consumed) = tables(&blocks, &[]);
    assert_eq!(found.len(), 1, "{found:?}");
    let t = &found[0];
    assert!(t.rtl);
    assert!(consumed.iter().all(|c| *c));
    let first_row: Vec<&str> = t.rows[0].iter().map(|c| c.text.as_str()).collect();
    assert_eq!(first_row, ["ملاحظات", "العدد", "البند"], "page order, left to right");
    assert!((t.rect[2] - 540.0).abs() < 4.0, "{:?}", t.rect);
    let xml = docx_table(t);
    assert!(xml.starts_with("<w:tbl><w:tblPr><w:bidiVisual/>"), "{xml}");
    let texts: Vec<&str> = xml.split("<w:t xml:space=\"preserve\">").skip(1).map(|t| t.split("</w:t>").next().unwrap()).take(3).collect();
    assert_eq!(texts, ["البند", "العدد", "ملاحظات"], "read from the right: {xml}");
    assert!(xml.contains("w:cs=\"Simplified Arabic\""));

    // A memo's subject line, flush with the table's right edge and as wide as two columns, then the
    // body, then the table: the body between them keeps the subject a paragraph of its own.
    let mut memo = blocks.clone();
    // The body is seven rows, too tall for a cell: only its place between them can keep the subject out.
    memo.push(cell("الموضوع: طلب استبدال عدد من الشاشات", 540.0, 230.0, 800.0));
    memo.push(Block {
        rect: [72.0, 715.0, 540.0, 790.0], ..cell("نص المذكرة في عدة أسطر يملأ عرض العمود كاملا", 540.0, 468.0, 715.0)
    });
    let (found, consumed) = tables(&memo, &[]);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].rows.len(), 3, "{:?}", found[0].rows);
    assert!(!consumed[blocks.len()], "the subject stays in the flow");
}

/// A memo's head: a centred title, the date alone against the left, then the subject on the right
/// under the title. The date sits between them and is read before the subject, though the subject
/// is what continues straight down from the title.
#[test]
fn a_date_line_between_the_title_and_the_subject_is_read_in_its_place() {
    let at = |text: &str, rect: [f64; 4]| Block { rect, size: 12.0, ..block(text, 0.0, 0.0, 0.0, 0.0) };
    let blocks = vec![
        at("مذكرة داخلية", [200.0, 720.0, 412.0, 734.0]),
        at("التاريخ: 17 سبتمبر 2026", [72.0, 702.0, 200.0, 714.0]),
        at("الموضوع: طلب استبدال عدد من الشاشات", [300.0, 682.0, 540.0, 694.0]),
    ];
    let page = Page { width: 612.0, height: 792.0, blocks, images: Vec::new(), background: None, rules: Vec::new() };
    let xml = part(&docx(&[page], "Memo"), "word/document.xml");
    let at = |needle: &str| xml.find(needle).unwrap_or_else(|| panic!("{needle}: {xml}"));
    assert!(at("مذكرة") < at("التاريخ") && at("التاريخ") < at("الموضوع"), "{xml}");
}

/// Line spacing: a paragraph keeps the distance between its rows' baselines, as an "at least" line
/// spacing (a taller face on the reader's machine still fits): its own (`line_pitch`, a block of
/// several rows), or that of its lines when it was joined from one block per line.
#[test]
fn word_keeps_a_paragraphs_line_spacing() {
    let page = |blocks| Page { width: 612.0, height: 792.0, blocks, ..Page::default() };
    let rows = Block { line_pitch: 18.0, ..line("نص المذكرة في عدة أسطر يملأ عرض العمود", 72.0, 540.0, 640.0) };
    let rows = Block { rect: [72.0, 604.0, 540.0, 652.0], ..rows };
    let xml = part(&docx(&[page(vec![rows])], "Memo"), "word/document.xml");
    assert!(xml.contains("<w:spacing w:before=\"0\" w:after=\"0\" w:line=\"360\" w:lineRule=\"atLeast\"/>"), "{xml}");
    // Three lines 16 pt apart, each a block of its own, that wrap into one paragraph.
    let lines = vec![
        line("The tenant keeps the stairs, the landing and the shared yard clean and", 72.0, 540.0, 700.0),
        line("free of anything that could block the way out, and reports any damage to", 72.0, 540.0, 684.0),
        line("the owner within a week.", 72.0, 200.0, 668.0),
    ];
    let xml = part(&docx(&[page(lines)], "Lease"), "word/document.xml");
    assert_eq!(xml.matches("<w:p>").count(), 1, "{xml}");
    assert!(xml.contains("w:line=\"320\" w:lineRule=\"atLeast\""), "{xml}");
    // One row: no line spacing of its own.
    let xml = part(&docx(&[page(vec![line("One line.", 72.0, 140.0, 700.0)])], "One"), "word/document.xml");
    assert!(!xml.contains("w:line="), "{xml}");
}

/// Lists in Word: an Arabic numbered list ("1- …") is a Word list numbered `%1-`, its items
/// right to left, the marker Word's and hanging before the text; a paragraph between two lists
/// ends the first, and the next starts from its own first number; a bulleted list is another
/// list. Arabic-Indic numbers (١.) are kept as typed, with a tab to the hang, as Word's numbering
/// would not draw them as the PDF does.
#[test]
fn word_writes_arabic_and_bulleted_lists_as_word_lists() {
    let at = |text: &str, y: f64| Block { rect: [200.0, y, 540.0, y + 12.0], ..line(text, 0.0, 0.0, 0.0) };
    let blocks = vec![
        at("1- البند الأول", 700.0),
        at("2- البند الثاني", 684.0),
        at("وعليه نرجو الموافقة.", 650.0),
        at("3- البند الثالث", 620.0),
        at("• شاشة عرض", 590.0),
        at("• كاميرا", 574.0),
        at("١. أولا", 540.0),
    ];
    let p = Page { width: 612.0, height: 792.0, blocks, ..Page::default() };
    let docx = docx(&[p], "Memo");
    let xml = part(&docx, "word/document.xml");
    let para = |needle: &str| xml.split("<w:p>").find(|p| p.contains(needle)).unwrap_or_else(|| panic!("{needle}: {xml}")).to_owned();
    let num = |needle: &str| para(needle).split("<w:numId w:val=\"").nth(1).and_then(|r| r.split('"').next()).map(str::to_owned);
    assert_eq!(num("الأول").as_deref(), Some("1"));
    assert_eq!(num("الثاني").as_deref(), Some("1"), "the list continues");
    assert_eq!(num("نرجو"), None);
    assert_eq!(num("الثالث").as_deref(), Some("2"), "a paragraph between ends the list");
    assert_eq!(num("شاشة").as_deref(), Some("3"));
    assert_eq!(num("كاميرا").as_deref(), Some("3"));
    assert_eq!(num("أولا"), None);
    assert!(!para("الأول").contains("1-") && para("الأول").contains(">البند الأول</w:t>"), "Word draws the number: {}", para("الأول"));
    assert!(para("الأول").contains("<w:bidi/>") && para("الأول").contains("<w:ind w:left=\"360\" w:hanging=\"360\"/>"), "{}", para("الأول"));
    assert!(para("أولا").contains(">١.\tأولا</w:t>"), "{}", para("أولا"));
    let numbering = part(&docx, "word/numbering.xml");
    assert!(numbering.contains("<w:numFmt w:val=\"decimal\"/><w:lvlText w:val=\"%1-\"/>"), "{numbering}");
    // The second list has a definition of its own, starting from its first item's number.
    assert!(
        numbering.contains("<w:abstractNum w:abstractNumId=\"1\"><w:multiLevelType w:val=\"singleLevel\"/><w:lvl w:ilvl=\"0\"><w:start w:val=\"3\"/><w:numFmt w:val=\"decimal\"/><w:lvlText w:val=\"%1-\"/>"),
        "{numbering}"
    );
    assert!(numbering.contains("<w:num w:numId=\"2\"><w:abstractNumId w:val=\"1\"/></w:num>"), "{numbering}");
    assert!(numbering.contains("<w:numFmt w:val=\"bullet\"/><w:lvlText w:val=\"•\"/>"), "{numbering}");
    assert!(part(&docx, "word/_rels/document.xml.rels").contains("Target=\"numbering.xml\""));
    assert!(part(&docx, "[Content_Types].xml").contains("/word/numbering.xml"));
    // A document without a list has no numbering part.
    let plain = docx_page_without_lists();
    assert!(!String::from_utf8_lossy(&plain).contains("word/numbering.xml"));
}

fn docx_page_without_lists() -> Vec<u8> {
    docx(&[page()], "Report")
}

/// What opens a list item, and what only looks like one.
#[test]
fn list_markers_are_told_from_text() {
    let kind = |t: &str| crate::flow::list_marker(t).map(|m| (m.kind, m.number, t.get(m.text_start..).unwrap_or_default().to_owned()));
    assert_eq!(kind("1. Scope"), Some((Some(crate::flow::ListKind::Number('.')), 1, "Scope".into())));
    assert_eq!(kind("12) Fees"), Some((Some(crate::flow::ListKind::Number(')')), 12, "Fees".into())));
    assert_eq!(kind("3- البند"), Some((Some(crate::flow::ListKind::Number('-')), 3, "البند".into())));
    assert_eq!(kind("\u{F0B7}\titem"), Some((Some(crate::flow::ListKind::Bullet('•')), 1, "item".into())));
    assert_eq!(kind("٢. البند"), Some((None, 0, "البند".into())));
    assert_eq!(kind("أ) البند"), Some((None, 0, "البند".into())));
    assert_eq!(kind("c) halls"), Some((Some(crate::flow::ListKind::Letter { upper: false, mark: ')' }), 3, "halls".into())));
    assert_eq!(kind("B) Fees"), Some((Some(crate::flow::ListKind::Letter { upper: true, mark: ')' }), 2, "Fees".into())));
    for text in ["1.5 kg", "2026. Year", "i.e. this", "-5 degrees", "12345. x", "", "   "] {
        assert_eq!(kind(text), None, "{text:?}");
    }
}

/// An Arabic paragraph joined from one block per line is read line by line, top to bottom: only
/// each line's runs are put right to left. Before, the whole paragraph's runs were reversed as if
/// it were one line, so its last line came first in Word.
#[test]
fn a_joined_arabic_paragraph_keeps_its_lines_in_order() {
    let at = |text: &str, x0: f64, y: f64| Block { rect: [x0, y, 540.0, y + 12.0], ..line(text, 0.0, 0.0, 0.0) };
    // Three lines set right to left: two full ones, then a short last one, 14 pt apart.
    let blocks = vec![
        at("السطر الأول من الفقرة يملأ العرض كله حتى نهايته", 72.0, 700.0),
        at("والسطر الثاني يكمله إلى الحافة الأخرى أيضا", 72.0, 686.0),
        at("والأخير.", 470.0, 672.0),
    ];
    let paragraphs = word_texts(blocks);
    assert_eq!(paragraphs, ["السطر الأول من الفقرة يملأ العرض كله حتى نهايته والسطر الثاني يكمله إلى الحافة الأخرى أيضا والأخير."]);
}

/// A right-to-left list as Word lays one out (boxes from a converted synthetic memo): each item's
/// marker, a number drawn mark first (`.1`) or a bullet, ends its line on the right, a tab before
/// the item's text. Word gets each item as one paragraph of a Word list, the number Word's own.
#[test]
fn a_right_to_left_list_keeps_each_marker_with_its_item() {
    let at = |text: &str, x0: f64, x1: f64, top: f64, size: f64| Block {
        rect: [x0, 792.0 - top - size, x1, 792.0 - top],
        size,
        ..line(text, 0.0, 0.0, 0.0)
    };
    let blocks = vec![
        at("وتشمل المتطلبات ما يلي:", 371.9, 522.0, 157.7, 14.0),
        at(".1", 515.8, 522.0, 187.2, 11.0),
        at("شاشتان بديلتان للقاعة", 373.9, 504.0, 186.4, 14.0),
        at(".2", 514.5, 522.0, 205.9, 11.0),
        at("كاميرا إضافية", 426.8, 504.0, 205.2, 14.0),
        at("•", 515.5, 522.0, 341.2, 11.0),
        at("التركيب خارج أوقات الجلسات", 330.6, 504.0, 338.9, 14.0),
    ];
    let p = Page { width: 612.0, height: 792.0, blocks, ..Page::default() };
    let docx = docx(&[p], "Memo");
    let xml = part(&docx, "word/document.xml");
    let texts: Vec<String> = word_paragraphs(&xml).into_iter().map(|runs| runs.into_iter().map(|(t, _)| t).collect()).collect();
    assert_eq!(texts, ["وتشمل المتطلبات ما يلي:", "شاشتان بديلتان للقاعة", "كاميرا إضافية", "التركيب خارج أوقات الجلسات"], "{xml}");
    assert_eq!(xml.matches("<w:numId w:val=\"1\"/>").count(), 2, "{xml}");
    assert_eq!(xml.matches("<w:numId w:val=\"2\"/>").count(), 1, "{xml}");
    let numbering = part(&docx, "word/numbering.xml");
    assert!(numbering.contains("<w:lvlText w:val=\"%1.\"/>") && numbering.contains("<w:lvlText w:val=\"•\"/>"), "{numbering}");
}

/// Nested lists: an item set further in than the one before is a sub-item, on a level of its own
/// in the same Word list (`w:ilvl`), lettered or bulleted as the page has it; an item back at the
/// first indent is the parent list's next. A sub-item kept as typed (an Arabic letter) has its
/// level's indent and no numbering, and the parent list goes on after it, in Arabic as in English.
#[test]
fn word_writes_nested_lists_on_their_levels() {
    let at = |text: &str, x0: f64, y: f64| Block { rect: [x0, y, 400.0, y + 12.0], ..line(text, 0.0, 0.0, 0.0) };
    let blocks = vec![
        at("1. Scope", 72.0, 700.0),
        at("a) rooms", 90.0, 684.0),
        at("b) halls", 90.0, 668.0),
        at("• screens", 108.0, 652.0),
        at("2. Fees", 72.0, 636.0),
        at("a) yearly", 90.0, 620.0),
    ];
    let p = Page { width: 612.0, height: 792.0, blocks, ..Page::default() };
    let file = docx(&[p], "Nested");
    let xml = part(&file, "word/document.xml");
    let level = |needle: &str| {
        let para = xml.split("<w:p>").find(|p| p.contains(needle)).unwrap_or_else(|| panic!("{needle}: {xml}"));
        let n = |key: &str| para.split(key).nth(1).and_then(|r| r.split('"').next()).map(str::to_owned);
        (n("<w:numId w:val=\""), n("<w:ilvl w:val=\""))
    };
    let one = |l: &str| (Some("1".to_string()), Some(l.to_string()));
    assert_eq!(level("Scope"), one("0"));
    assert_eq!(level("rooms"), one("1"));
    assert_eq!(level("halls"), one("1"));
    assert_eq!(level("screens"), one("2"));
    assert_eq!(level("Fees"), one("0"), "back at the first indent: the parent list's next item");
    assert_eq!(level("yearly"), one("1"));
    let numbering = part(&file, "word/numbering.xml");
    assert!(numbering.contains("<w:multiLevelType w:val=\"multilevel\"/>"), "{numbering}");
    assert!(numbering.contains("<w:lvl w:ilvl=\"0\"><w:start w:val=\"1\"/><w:numFmt w:val=\"decimal\"/><w:lvlText w:val=\"%1.\"/>"), "{numbering}");
    assert!(
        numbering.contains("<w:lvl w:ilvl=\"1\"><w:start w:val=\"1\"/><w:numFmt w:val=\"lowerLetter\"/><w:lvlText w:val=\"%2)\"/>"),
        "{numbering}"
    );
    assert!(numbering.contains("<w:lvl w:ilvl=\"2\"><w:start w:val=\"1\"/><w:numFmt w:val=\"bullet\"/><w:lvlText w:val=\"•\"/>"), "{numbering}");
    assert_eq!(numbering.matches("<w:num ").count(), 1, "one list: {numbering}");

    // Arabic, right to left: indents from the right; the Arabic letters stay typed.
    let at = |text: &str, x1: f64, y: f64| Block { rect: [200.0, y, x1, y + 12.0], ..line(text, 0.0, 0.0, 0.0) };
    let blocks = vec![
        at("1- البند الأول", 540.0, 700.0),
        at("أ) الفرع الأول", 522.0, 684.0),
        at("ب) الفرع الثاني", 522.0, 668.0),
        at("2- البند الثاني", 540.0, 652.0),
    ];
    let p = Page { width: 612.0, height: 792.0, blocks, ..Page::default() };
    let xml = part(&docx(&[p], "Arabic"), "word/document.xml");
    let para = |needle: &str| xml.split("<w:p>").find(|p| p.contains(needle)).unwrap_or_else(|| panic!("{needle}: {xml}")).to_owned();
    assert!(para("البند الأول").contains("<w:numId w:val=\"1\"/>"));
    assert!(!para("الفرع الأول").contains("<w:numPr>") && para("الفرع الأول").contains(">أ)\tالفرع الأول<"), "{}", para("الفرع الأول"));
    assert!(
        para("البند الثاني").contains("<w:ilvl w:val=\"0\"/><w:numId w:val=\"1\"/>"),
        "the list goes on after typed sub-items: {}",
        para("البند الثاني")
    );
}

/// The report: a memo with a letterhead and a footer band drawn across the page came out with a
/// quarter-inch margin all round, so its justified paragraphs read as centred and its lines as
/// indented. The side margins are the text's column. A letterhead above all the text is a band of
/// the page, as Word keeps it in a header: fixed where the page draws it, at its own size, taking no
/// room in the flow, so the top margin is where the text starts.
#[test]
fn word_takes_its_margins_from_the_text_and_lets_a_letterhead_reach_past_them() {
    let png = Image {
        ext: "png",
        bytes: std::sync::Arc::from(&[0x89u8, b'P', b'N', b'G'][..]),
        rect: [10.0, 700.0, 602.0, 780.0],
        size: [592.0, 80.0],
        rotation: 0.0,
    };
    let body = Block {
        rect: [69.3, 560.0, 540.2, 620.0],
        line_pitch: 25.0,
        ..line("نص المذكرة في عدة أسطر يملأ عرض العمود كاملا من الجانبين", 0.0, 0.0, 0.0)
    };
    let p = Page { width: 612.0, height: 792.0, blocks: vec![body], images: vec![png], ..Page::default() };
    let xml = part(&docx(&[p], "Memo"), "word/document.xml");
    // Sides: 69.3 and 71.8 pt; top: the text's, 172 pt down; bottom no wider than the top.
    assert!(xml.contains("<w:pgMar w:top=\"3440\" w:right=\"1436\" w:bottom=\"3440\" w:left=\"1386\""), "{xml}");
    // The letterhead: 10 pt from the left and 12 pt from the top of the page, 592 by 80 pt, behind the text.
    assert!(
        xml.contains("<wp:positionH relativeFrom=\"page\"><wp:posOffset>127000</wp:posOffset></wp:positionH><wp:positionV relativeFrom=\"page\"><wp:posOffset>152400</wp:posOffset></wp:positionV><wp:extent cx=\"7518400\" cy=\"1016000\"/>"),
        "{xml}"
    );
    assert!(!xml.contains("<wp:inline>"), "not in the flow: {xml}");
    assert!(xml.contains("<w:jc w:val=\"both\"/>"), "the body fills the column: justified: {xml}");
}

/// The report: a memo's paragraphs of one line, 25 pt apart on the page as Word sets Tajawal at
/// 12 pt, each came out of Export to Word with 10.7 pt of space before it, the gap between their
/// glyphs: every paragraph moved down, and the page ran over. The space before is the step from row
/// to row less the line height Word gives it, the pitch of the page's paragraphs of several rows in
/// that size, which a paragraph of one row takes as its own line spacing too. A footer band below
/// all the text is fixed at the foot of the page, where the page draws it, and the text may run
/// down to it.
#[test]
fn word_stacks_one_line_paragraphs_as_the_page_does() {
    let at = |text: &str, top: f64, rows: usize| Block {
        rect: [69.3, 792.0 - top - 12.0 - 25.0 * (rows - 1) as f64, 540.0, 792.0 - top],
        line_pitch: if rows > 1 { 25.0 } else { 0.0 },
        ..line(text, 0.0, 0.0, 0.0)
    };
    let blocks = vec![at("نص المذكرة في عدة أسطر يملأ عرض العمود كاملا", 235.8, 3), at("السطر التالي", 310.8, 1), at("وسطر آخر", 335.8, 1)];
    let footer = Image {
        ext: "png",
        bytes: std::sync::Arc::from(&[0x89u8, b'P', b'N', b'G'][..]),
        rect: [10.0, 10.0, 602.0, 82.0],
        size: [592.0, 72.0],
        rotation: 0.0,
    };
    let p = Page { width: 612.0, height: 792.0, blocks, images: vec![footer], ..Page::default() };
    let xml = part(&docx(&[p], "Memo"), "word/document.xml");
    let ppr = |needle: &str| {
        xml.split("<w:p>")
            .find(|p| p.contains(needle))
            .unwrap_or_else(|| panic!("{needle}: {xml}"))
            .split("</w:pPr>")
            .next()
            .unwrap_or_default()
            .to_owned()
    };
    for needle in ["السطر التالي", "وسطر آخر"] {
        assert!(ppr(needle).contains("<w:spacing w:before=\"0\" w:after=\"0\" w:line=\"500\" w:lineRule=\"atLeast\"/>"), "{needle}: {}", ppr(needle));
    }
    // The footer: its top 710 pt down the page; the bottom margin reaches down to it (82 pt).
    assert!(xml.contains("<wp:positionV relativeFrom=\"page\"><wp:posOffset>9017000</wp:posOffset></wp:positionV>"), "{xml}");
    assert!(xml.contains("w:bottom=\"1640\""), "{xml}");
}

/// The report (the owner's memo, by its boxes): a paragraph whose first row opens with a regular
/// word and a bold phrase, read as blocks of their own beside the paragraph's, came out of Word as
/// two paragraphs, the shared row taking two; three signature blocks side by side came out one
/// under another, three times their height. The lead-in joins its paragraph, first in reading
/// order; the signature blocks are a borderless table of one row, right to left.
#[test]
fn a_lead_in_joins_its_paragraph_and_signature_blocks_stay_side_by_side() {
    let at = |text: &str, x0: f64, x1: f64, top: f64, bottom: f64, size: f64, bold: bool| Block {
        rect: [x0, 792.0 - bottom, x1, 792.0 - top],
        size,
        bold,
        line_pitch: if bottom - top > size * 1.6 { 25.0 } else { 0.0 },
        ..line(text, 0.0, 0.0, 0.0)
    };
    let blocks = vec![
        // The space after "وعليه" is in the source, beside it: the reader marks it (`space_around`).
        Block { space_around: [false, true], ..at("وعليه", 372.7, 540.1, 396.0, 408.0, 12.0, false) },
        at("يرجى التكرم بالموافقة", 123.5, 372.4, 396.0, 408.0, 12.0, true),
        at("على ما ورد أعلاه وذلك وفق الإجراءات المعتمدة لدى المجلس في هذا الشأن", 69.3, 540.2, 396.0, 458.1, 12.0, false),
        at("أعده موظف القسم", 416.6, 507.9, 646.2, 675.7, 13.0, false),
        at("راجعه رئيس القسم", 282.0, 330.3, 661.2, 690.5, 13.0, false),
        at("اعتمده مدير الإدارة", 122.8, 177.4, 661.2, 690.5, 13.0, false),
    ];
    let p = Page { width: 612.0, height: 792.0, blocks, ..Page::default() };
    let xml = part(&docx(&[p], "Memo"), "word/document.xml");
    let texts: Vec<String> = word_paragraphs(&xml).into_iter().map(|runs| runs.into_iter().map(|(t, _)| t).collect()).collect();
    let lead = texts.iter().find(|t| t.contains("وعليه")).unwrap_or_else(|| panic!("{texts:?}"));
    assert!(lead.starts_with("وعليه يرجى التكرم بالموافقة على ما ورد"), "one paragraph, the lead-in first: {texts:?}");
    let table = xml.split("<w:tbl>").nth(1).unwrap_or_else(|| panic!("the signature blocks are a table: {xml}"));
    assert!(table.starts_with("<w:tblPr><w:bidiVisual/>"), "{table}");
    let cells: Vec<&str> = table.split("<w:t xml:space=\"preserve\">").skip(1).map(|t| t.split("</w:t>").next().unwrap()).collect();
    assert_eq!(cells, ["أعده موظف القسم", "راجعه رئيس القسم", "اعتمده مدير الإدارة"], "read from the right");
    assert!(!texts.iter().any(|t| t.contains("أعده") || t.contains("اعتمده")), "not paragraphs too: {texts:?}");
}

/// The owner's memo again, laid out by Word's own line heights (its export rendered by LibreOffice
/// and by WordCraft with the memo's font): it ran onto a third page. A paragraph set at 1.5 lines
/// whose rows mix bold and regular runs was three paragraphs, each full row wrapping on its own; a
/// centred heading over two rows filled the column on one; a signature column that starts a row
/// below the others started level with them. Rows one line pitch apart join (the page's paragraphs
/// of that size give the pitch; right-to-left rows are read from their right); a centred paragraph
/// of several rows keeps its width; a lower cell keeps the space above it.
#[test]
fn rows_at_one_and_a_half_lines_join_and_centred_headings_keep_their_width() {
    let at = |text: &str, x0: f64, x1: f64, top: f64, rows: usize, bold: bool| Block {
        rect: [x0, 792.0 - top - 12.0 - 25.0 * (rows - 1) as f64, x1, 792.0 - top],
        bold,
        line_pitch: if rows > 1 { 25.0 } else { 0.0 },
        ..line(text, 0.0, 0.0, 0.0)
    };
    let blocks = vec![
        // A centred heading over two rows 16.7 pt apart.
        Block {
            rect: [181.0, 792.0 - 214.4, 431.1, 792.0 - 185.7],
            bold: true,
            line_pitch: 16.7,
            ..line("مذكرة بشأن طلب استبدال الشاشات في القاعة الرئيسية للمجلس", 0.0, 0.0, 0.0)
        },
        // Paragraph of three rows, 25 pt apart, the bold and regular runs of each row apart.
        Block { space_around: [false, true], ..at("بخصوص الطلب", 388.9, 540.1, 310.9, 1, false) },
        at("المقدم من قسم الدعم التقني بشأن شاشات القاعة", 69.3, 388.8, 310.9, 1, true),
        Block { space_around: [false, true], ..at("وبعد مراجعة الاحتياج", 299.9, 540.0, 335.9, 1, true) },
        at("تبين أن الشاشات الحالية لا تناسب", 69.3, 299.8, 335.9, 1, false),
        at("القاعة ومتطلباتها.", 205.6, 540.0, 361.0, 1, false),
        // Another paragraph of several rows at the same pitch: the page's pitch for 12 pt.
        at("نص فقرة أخرى من عدة أسطر يملأ عرض العمود كاملا", 69.3, 540.2, 396.0, 3, false),
    ];
    let p = Page { width: 612.0, height: 792.0, blocks, ..Page::default() };
    let xml = part(&docx(&[p], "Memo"), "word/document.xml");
    let texts: Vec<String> = word_paragraphs(&xml).into_iter().map(|runs| runs.into_iter().map(|(t, _)| t).collect()).collect();
    assert_eq!(texts.len(), 3, "{texts:?}");
    assert!(texts[1].starts_with("بخصوص الطلب المقدم من قسم الدعم") && texts[1].ends_with("القاعة ومتطلباتها."), "{texts:?}");
    let heading = xml.split("<w:p>").find(|p| p.contains("مذكرة بشأن")).unwrap_or_default();
    assert!(heading.contains("<w:ind w:left=\"") && heading.contains("<w:jc w:val=\"center\"/>"), "{heading}");

    // Signature blocks: the first opens a row higher; the others keep that row above them.
    let sig = |text: &str, x0: f64, x1: f64, top: f64| Block {
        rect: [x0, 792.0 - top - 29.5, x1, 792.0 - top],
        size: 13.0,
        line_pitch: 15.0,
        ..line(text, 0.0, 0.0, 0.0)
    };
    let blocks = vec![
        sig("أعده موظف القسم", 416.6, 507.9, 646.2),
        sig("راجعه رئيس القسم", 282.0, 330.3, 661.2),
        sig("اعتمده مدير الإدارة", 122.8, 177.4, 661.2),
    ];
    let p = Page { width: 612.0, height: 792.0, blocks, ..Page::default() };
    let xml = part(&docx(&[p], "Memo"), "word/document.xml");
    let cell = |needle: &str| xml.split("<w:tc>").find(|c| c.contains(needle)).unwrap_or_else(|| panic!("{needle}: {xml}")).to_owned();
    assert!(cell("أعده").contains("<w:spacing w:before=\"0\" w:after=\"0\"/>"), "{}", cell("أعده"));
    let lower = "<w:spacing w:before=\"300\" w:after=\"0\"/>";
    assert!(cell("راجعه").contains(lower) && cell("اعتمده").contains(lower), "{}", cell("راجعه"));
    assert!(xml.contains("<w:tblLayout w:type=\"fixed\"/>"), "the page's widths, not refitted: {xml}");
}

/// The report: a spreadsheet printed to PDF by Excel (13 pages, each a ruled grid of two columns:
/// labels on the right, values centred on the left) came out of Word as 354 paragraphs and no table,
/// and each page's "Page 1 of 13" line at its foot ran on to a page of its own. The grid's lines make
/// the table: its vertical lines the columns, its horizontal lines the rows, two cells with no line
/// between them one cell down (`vMerge`); each row keeps its height; a short line under a value (an
/// underline) is not part of the grid. The page number at the foot is fixed where the page draws it.
#[test]
fn a_ruled_grid_is_a_table_with_its_merged_cells_and_the_page_number_stays_at_the_foot() {
    let h = |x0: f64, x1: f64, y: f64| [x0, y - 0.25, x1, y + 0.25];
    let v = |x: f64, y0: f64, y1: f64| [x - 0.25, y0, x + 0.25, y1];
    // Columns 72–423 (values) and 423–540 (labels); rows at 513, 476, 374, 130 and 72. The value
    // column has no line at 374: its second and third rows are one cell.
    let mut rules = vec![
        h(72.0, 423.0, 513.0),
        h(423.0, 540.0, 513.0),
        h(72.0, 423.0, 476.0),
        h(423.0, 540.0, 476.0),
        h(423.0, 540.0, 374.0),
        h(72.0, 423.0, 130.0),
        h(423.0, 540.0, 130.0),
        h(72.0, 423.0, 72.0),
        h(423.0, 540.0, 72.0),
    ];
    for x in [72.0, 423.0, 540.0] {
        rules.extend([v(x, 476.0, 513.0), v(x, 374.0, 476.0), v(x, 130.0, 374.0), v(x, 72.0, 130.0)]);
    }
    // An underline under the first value: alone, touching no other line.
    rules.push(h(200.0, 290.0, 492.0));
    let at = |text: &str, x0: f64, x1: f64, y: f64| Block { rect: [x0, y, x1, y + 12.0], ..line(text, 0.0, 0.0, 0.0) };
    let blocks = vec![
        at("الاسم", 470.0, 516.0, 488.0),
        at("فريق الدعم التقني", 200.0, 290.0, 493.0),
        at("المهام", 470.0, 516.0, 420.0),
        at("تركيب الشاشات وصيانتها", 180.0, 310.0, 300.0),
        at("المدة", 470.0, 516.0, 250.0),
        at("الملاحظات", 460.0, 516.0, 95.0),
        at("لا يوجد", 225.0, 270.0, 95.0),
        // The page number, at the foot under the grid.
        at("صفحة 1 من 13", 272.0, 340.0, 49.8),
    ];
    let p = Page { width: 612.0, height: 792.0, blocks, rules, ..Page::default() };
    let (found, consumed) = tables(&p.blocks, &p.rules);
    assert_eq!(found.len(), 1, "{found:?}");
    let t = &found[0];
    assert!(t.rtl);
    assert_eq!(t.rows.len(), 4);
    assert_eq!(t.heights.iter().map(|h| h.round()).collect::<Vec<_>>(), [37.0, 102.0, 244.0, 58.0]);
    assert_eq!(t.rows[1][0].vmerge, Some(true), "{:?}", t.rows[1]);
    assert_eq!(t.rows[1][0].text, "تركيب الشاشات وصيانتها");
    assert_eq!(t.rows[2][0].vmerge, Some(false), "{:?}", t.rows[2]);
    assert_eq!(t.rows[0][0].text, "فريق الدعم التقني");
    assert!(t.rows[0][0].centred);
    assert!(!consumed[7], "the page number is not a cell");

    let xml = part(&docx(&[p], "Sheet"), "word/document.xml");
    assert!(xml.contains("<w:vMerge w:val=\"restart\"/>") && xml.contains("<w:vMerge/>"), "{xml}");
    assert!(xml.contains("<w:trHeight w:val=\"4880\" w:hRule=\"atLeast\"/>"), "{xml}");
    // The page number: a text box fixed at the foot of the page, not a paragraph of the flow.
    let page_number = xml.split("<w:txbxContent>").nth(1).unwrap_or_default();
    assert!(page_number.contains("صفحة 1 من 13"), "{xml}");
    assert_eq!(xml.matches("صفحة 1 من 13").count(), 1);
}

/// The report: a Word table drawn with double borders (each cell a box of its own, a point or two
/// inside the table's frame and its neighbours' boxes) came out of Word as a table of nine narrow
/// columns, its text wrapping letter by letter, and the page ran on to a second. Lines within the
/// width of a double border are one edge: the grid is its four columns and its rows.
#[test]
fn a_double_bordered_table_is_one_grid_of_its_cells() {
    let h = |x0: f64, x1: f64, y: f64| [x0, y - 0.25, x1, y + 0.25];
    let v = |x: f64, y0: f64, y1: f64| [x - 0.25, y0, x + 0.25, y1];
    // The frame, 298.6–539.6 wide; inside it, each cell's own box 2 pt in; three rows of 29 pt.
    let cells = [(300.6, 360.9), (363.4, 419.4), (421.9, 484.2), (486.8, 537.6)];
    let rows = [(426.0, 397.0), (397.0, 368.0), (368.0, 339.0)];
    let mut rules = vec![h(298.6, 539.6, 427.0), h(298.6, 539.6, 338.0), v(298.6, 338.0, 427.0), v(539.6, 338.0, 427.0)];
    for (top, bottom) in rows {
        for (x0, x1) in cells {
            rules.extend([h(x0, x1, top - 1.0), h(x0, x1, bottom + 1.0), v(x0, bottom + 1.0, top - 1.0), v(x1, bottom + 1.0, top - 1.0)]);
        }
    }
    let mut blocks = Vec::new();
    for (r, (top, _)) in rows.iter().enumerate() {
        for (c, (x0, x1)) in cells.iter().enumerate() {
            blocks.push(Block { rect: [x0 + 4.0, top - 20.0, x1 - 4.0, top - 8.0], ..line(&format!("خلية {r}{c}"), 0.0, 0.0, 0.0) });
        }
    }
    let (found, consumed) = tables(&blocks, &rules);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].cols.len(), 4, "{:?}", found[0].cols);
    assert_eq!(found[0].rows.len(), 3);
    assert!(found[0].rows.iter().all(|r| r.len() == 4 && r.iter().all(|c| c.text.starts_with("خلية"))), "{:?}", found[0].rows);
    assert!(consumed.iter().all(|c| *c));
}

/// Found by the Council runner's export stage: Microsoft Word draws a table with cell spacing as its
/// frame and, about 4.3 pt inside it, a box per cell, 4.56 pt from its neighbours' boxes, every edge
/// a 0.48 pt filled bar cut into short pieces. Read with lines joined only 3 pt apart, each cell was a
/// grid of its own and the table came out as fourteen narrow borderless columns.
#[test]
fn a_cell_spaced_table_from_word_is_one_grid_of_its_cells() {
    let h = |x0: f64, x1: f64, y: f64| [x0, y, x1, y + 0.48];
    let v = |x: f64, y0: f64, y1: f64| [x, y0, x + 0.48, y1];
    let cells = [(73.1, 181.1), (185.69, 293.69), (298.25, 406.15), (410.71, 518.86)];
    let rows = [(738.22, 715.18), (710.62, 686.62), (682.06, 658.06)];
    // The frame, its sides cut at each row as Word cuts them.
    let mut rules = vec![h(68.78, 523.66, 742.78), h(68.78, 523.66, 653.5)];
    let mut y = 653.98;
    for (top, bottom) in rows {
        for (y0, y1) in [(y, bottom), (bottom, top + 0.48)] {
            rules.extend([v(68.78, y0, y1), v(523.18, y0, y1)]);
        }
        y = top + 0.48;
    }
    rules.extend([v(68.78, y, 742.78), v(523.18, y, 742.78)]);
    for (top, bottom) in rows {
        for (x0, x1) in cells {
            rules.extend([h(x0, x1 + 0.48, top), h(x0, x1 + 0.48, bottom), v(x0, bottom + 0.48, top), v(x1, bottom + 0.48, top)]);
            // The corner squares Word draws where two bars meet: neither line is longer.
            rules.push([x0, top, x0 + 0.48, top + 0.48]);
        }
    }
    let mut blocks = Vec::new();
    for (r, (top, _)) in rows.iter().enumerate() {
        for (c, (x0, x1)) in cells.iter().enumerate() {
            blocks.push(Block { rect: [x0 + 30.0, top - 16.0, x1 - 30.0, top - 4.0], ..line(&format!("قيمة {r}-{c}"), 0.0, 0.0, 0.0) });
        }
    }
    let (found, consumed) = tables(&blocks, &rules);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].cols.len(), 4, "{:?}", found[0].cols);
    assert_eq!(found[0].rows.len(), 3);
    assert!(found[0].rows.iter().all(|r| r.len() == 4 && r.iter().all(|c| c.text.starts_with("قيمة"))), "{:?}", found[0].rows);
    // The ruled grid, its row heights from the lines: not text that merely lines up.
    assert_eq!(found[0].heights.len(), 3, "{:?}", found[0]);
    assert!(found[0].ruled.is_some());
    assert!(consumed.iter().all(|c| *c));
}

/// Found by the Council runner's export stage: Word draws "موقع رقم 1:" in a table cell as three
/// pieces, the digit and colon in a Latin face, the digit's top 0.5 pt above the words'. Read by
/// their tops first, the cell came out as "1 موقع رقم :"; it reads as typed, with the word space the
/// page recorded after the words and none before the colon drawn against the digit (whose box Word
/// makes 0.2 pt wide, 3 pt from the digit's).
#[test]
fn a_cell_of_arabic_words_a_digit_and_a_colon_reads_as_typed() {
    let rules = vec![
        [200.0, 780.0, 480.0, 780.5],
        [200.0, 750.0, 480.0, 750.5],
        [200.0, 750.0, 200.5, 780.5],
        [340.0, 750.0, 340.5, 780.5],
        [480.0, 750.0, 480.5, 780.5],
    ];
    let piece = |text: &str, x0: f64, x1: f64, y0: f64, y1: f64| Block { rect: [x0, y0, x1, y1], size: 11.0, ..line(text, 0.0, 0.0, 0.0) };
    let blocks = vec![
        piece("مملكة البحرين", 383.8, 433.2, 756.7, 769.0),
        Block { space_around: [false, true], ..piece("موقع رقم", 285.3, 320.6, 756.8, 769.1) },
        piece("1", 279.5, 285.4, 756.0, 769.5),
        Block { space_around: [true, false], ..piece(":", 276.3, 276.5, 756.8, 769.1) },
    ];
    let (found, _) = tables(&blocks, &rules);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].rtl);
    let texts: Vec<&str> = found[0].rows[0].iter().map(|c| c.text.as_str()).collect();
    assert!(texts.contains(&"موقع رقم 1:"), "{texts:?}");
    assert!(texts.contains(&"مملكة البحرين"), "{texts:?}");
}

/// Found by the round-trip corpus (synthetic documents through LibreOffice, the export and back):
/// - a table sat as far above its place as the page's gap over it, which a table has no space before
///   to keep: an empty paragraph of exactly that height now stands before it;
/// - a page whose paragraphs all have several rows measured its rows' glyph height as the text size,
///   not the rows' own, so every paragraph's space before was off by the difference;
/// - signatures set as a label row over a name row in three centred columns came out as six
///   paragraphs one under another: they are a borderless table of two rows, centred.
#[test]
fn round_trip_corpus_table_gap_row_glyphs_and_centred_signature_rows() {
    let page = |blocks: Vec<Block>, rules: Vec<[f64; 4]>| Page { width: 612.0, height: 792.0, blocks, rules, ..Page::default() };
    // A paragraph, then 15.6 pt lower a ruled table of two cells.
    let rules = vec![
        [72.0, 659.75, 300.0, 660.25],
        [72.0, 619.75, 300.0, 620.25],
        [71.75, 620.0, 72.25, 660.0],
        [185.75, 620.0, 186.25, 660.0],
        [299.75, 620.0, 300.25, 660.0],
    ];
    let blocks = vec![line("Before the table.", 72.0, 300.0, 675.6), line("one", 80.0, 120.0, 640.0), line("two", 190.0, 230.0, 640.0)];
    let xml = part(&docx(&[page(blocks, rules)], "Gap"), "word/document.xml");
    let before_table = xml.split("<w:tbl>").next().unwrap_or_default();
    assert!(
        before_table.ends_with("<w:p><w:pPr><w:spacing w:before=\"0\" w:after=\"0\" w:line=\"312\" w:lineRule=\"exact\"/></w:pPr></w:p>"),
        "{xml}"
    );

    // Two paragraphs of three rows, 20 pt apart, rows 18 pt tall (12 pt text): 30 pt between them.
    let para = |text: &str, top: f64| Block { rect: [72.0, top - 58.0, 540.0, top], line_pitch: 20.0, ..line(text, 0.0, 0.0, 0.0) };
    let xml = part(
        &docx(&[page(vec![para("First paragraph over three rows.", 700.0), para("Second paragraph over three rows.", 612.0)], Vec::new())], "Rows"),
        "word/document.xml",
    );
    // Step from the first's last row (bottom 642) to the second's first (612 - 18 = 594): 48, less the 20 pt line.
    assert!(xml.contains("<w:spacing w:before=\"560\" w:after=\"0\" w:line=\"400\" w:lineRule=\"atLeast\"/>"), "{xml}");

    // Label row over name row, three centred columns, at the foot of the page.
    let cell = |text: &str, x: f64, w: f64, top: f64| line(text, x - w / 2.0, x + w / 2.0, top);
    let blocks = vec![
        cell("أعده", 450.0, 30.0, 200.0),
        cell("راجعه", 306.0, 36.0, 200.0),
        cell("اعتمده", 160.0, 40.0, 200.0),
        cell("موظف القسم", 450.0, 70.0, 182.0),
        cell("رئيس القسم", 306.0, 66.0, 182.0),
        cell("مدير الإدارة", 160.0, 74.0, 182.0),
    ];
    let xml = part(&docx(&[page(blocks, Vec::new())], "Sign"), "word/document.xml");
    assert_eq!(xml.matches("<w:tbl>").count(), 1, "{xml}");
    assert_eq!(xml.matches("<w:tr>").count(), 2, "{xml}");
    let texts: Vec<&str> = xml.split("<w:t xml:space=\"preserve\">").skip(1).map(|t| t.split("</w:t>").next().unwrap()).collect();
    assert_eq!(texts, ["أعده", "راجعه", "اعتمده", "موظف القسم", "رئيس القسم", "مدير الإدارة"], "read from the right, row by row");
    assert_eq!(xml.matches("<w:jc w:val=\"center\"/>").count(), 6, "{xml}");
}
