//! Synthetic fixtures for tests: Word packages built in code, never real documents.

use std::io::Write;

const W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
const R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

/// A minimal synthetic `.docx`: one right-to-left Arabic paragraph and one English paragraph.
pub fn synthetic_docx() -> Vec<u8> {
    docx(
        r#"<w:p><w:pPr><w:bidi/></w:pPr><w:r><w:rPr><w:rtl/></w:rPr><w:t>مجلس الشورى</w:t></w:r></w:p>
<w:p><w:r><w:t>Hello PDF</w:t></w:r></w:p>"#,
        None,
    )
}

/// A two-page synthetic Arabic document with what Council letters carry: a heading (outline
/// level 1, so a bookmark), a line mixing Arabic, Latin, European and Arabic-Indic digits, a
/// right-to-left table, a page break and a header repeated on every page.
pub fn rich_arabic_docx() -> Vec<u8> {
    let rtl_para =
        |text: &str| format!(r#"<w:p><w:pPr><w:bidi/></w:pPr><w:r><w:rPr><w:rtl/></w:rPr><w:t xml:space="preserve">{text}</w:t></w:r></w:p>"#);
    let cell = |text: &str| format!(r#"<w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/></w:tcPr>{}</w:tc>"#, rtl_para(text));
    let body = format!(
        r#"<w:p><w:pPr><w:bidi/><w:outlineLvl w:val="0"/></w:pPr><w:r><w:rPr><w:rtl/><w:sz w:val="36"/></w:rPr><w:t>جدول الأعمال</w:t></w:r></w:p>
{mixed}
<w:tbl><w:tblPr><w:bidiVisual/><w:tblW w:w="8000" w:type="dxa"/><w:tblBorders><w:top w:val="single" w:sz="4"/><w:bottom w:val="single" w:sz="4"/><w:insideH w:val="single" w:sz="4"/><w:insideV w:val="single" w:sz="4"/></w:tblBorders></w:tblPr>
<w:tblGrid><w:gridCol w:w="4000"/><w:gridCol w:w="4000"/></w:tblGrid>
<w:tr>{c1}{c2}</w:tr><w:tr>{c3}{c4}</w:tr></w:tbl>
<w:p><w:r><w:br w:type="page"/></w:r></w:p>
{second}"#,
        mixed = rtl_para("المادة ٣ من القانون رقم 12 لسنة 2026 (Law 12)"),
        c1 = cell("البند"),
        c2 = cell("القرار"),
        c3 = cell("الميزانية"),
        c4 = cell("موافقة"),
        second = rtl_para("الصفحة الثانية"),
    );
    docx(&body, Some(&rtl_para("الأمانة العامة")))
}

/// The synthetic documents the Word-fidelity comparison converts with Microsoft Word and with
/// the built-in engine (`apps/pdfcraft-cli/examples/word_fidelity.rs`), each named, each built
/// around something Council documents do: Arabic labels ending in a colon, justified Arabic, a
/// right-to-left table whose shaded merged column runs across a page break, text in Aptos (the
/// Microsoft 365 default), the mixed Arabic letter of [`rich_arabic_docx`], and the memo, double-bordered
/// table, typed lists and mixed Arabic and English that Export to Word is measured on.
pub fn fidelity_corpus() -> Vec<(&'static str, Vec<u8>)> {
    let run = |text: &str, rtl: bool, size: u32| {
        let rtl = if rtl { "<w:rtl/>" } else { "" };
        format!(r#"<w:r><w:rPr>{rtl}<w:sz w:val="{size}"/><w:szCs w:val="{size}"/></w:rPr><w:t xml:space="preserve">{text}</w:t></w:r>"#)
    };
    let para = |ppr: &str, runs: &str| format!("<w:p><w:pPr>{ppr}</w:pPr>{runs}</w:p>");
    let labels = [
        para("", &run("موقع الحكومة:", true, 24)),
        para("<w:jc w:val=\"center\"/>", &run("موقع البرلمان:", true, 24)),
        para("<w:bidi/>", &run("موقع وكالة الأنباء:", true, 24)),
        para("<w:bidi/>", &format!("{}{}", run("الموقع الرسمي: ", true, 24), run("https://www.example.org/", false, 24))),
        para("", &format!("{}{}", run("Site: ", false, 24), run("موقع الحكومة (الرسمي):", true, 24))),
    ]
    .concat();
    let sentence =
        "تهدف هذه المصادر إلى رصد التطورات التشريعية في الدول الشقيقة، مع إضافة بعض القنوات الإعلامية التي يجب التحقق من مدى صحة ما يرد فيها. ";
    let justified = [
        para("<w:bidi/><w:jc w:val=\"both\"/>", &run(&sentence.repeat(4), true, 28)),
        para("<w:bidi/><w:jc w:val=\"both\"/>", &run(&sentence.repeat(3), true, 24)),
    ]
    .concat();
    let cell = |text: &str, extra: &str| {
        format!(
            r#"<w:tc><w:tcPr><w:tcW w:w="3000" w:type="dxa"/>{extra}</w:tcPr><w:p><w:pPr><w:bidi/><w:jc w:val="center"/></w:pPr>{}</w:p></w:tc>"#,
            run(text, true, 22)
        )
    };
    let shaded = r#"<w:shd w:val="clear" w:color="auto" w:fill="D9D9D9"/>"#;
    let mut rows = String::new();
    for i in 0..40 {
        let merge = if i % 10 == 0 { format!(r#"<w:vMerge w:val="restart"/>{shaded}"#) } else { format!("<w:vMerge/>{shaded}") };
        let country = if i % 10 == 0 {
            ["مملكة البحرين", "المملكة العربية السعودية", "دولة الكويت", "سلطنة عمان"].get(i / 10).copied().unwrap_or("")
        } else {
            ""
        };
        rows.push_str(&format!("<w:tr>{}{}</w:tr>", cell(country, &merge), cell(&format!("موقع رقم {}:", i + 1), "")));
    }
    let table = format!(
        r#"<w:tbl><w:tblPr><w:bidiVisual/><w:tblW w:w="6000" w:type="dxa"/><w:tblBorders><w:top w:val="single" w:sz="4"/><w:left w:val="single" w:sz="4"/><w:bottom w:val="single" w:sz="4"/><w:right w:val="single" w:sz="4"/><w:insideH w:val="single" w:sz="4"/><w:insideV w:val="single" w:sz="4"/></w:tblBorders></w:tblPr><w:tblGrid><w:gridCol w:w="3000"/><w:gridCol w:w="3000"/></w:tblGrid>{rows}</w:tbl><w:p/>"#
    );
    let aptos_run = |text: &str| {
        format!(
            r#"<w:r><w:rPr><w:rFonts w:ascii="Aptos" w:hAnsi="Aptos" w:cs="Arial"/><w:sz w:val="24"/></w:rPr><w:t xml:space="preserve">{text}</w:t></w:r>"#
        )
    };
    let aptos = [
        para("", &aptos_run("Aptos is the default font of Microsoft 365 since 2023.")),
        para("", &aptos_run(&"The quick brown fox jumps over the lazy dog. ".repeat(8))),
    ]
    .concat();
    // Patterns of the Council's own documents that Export to Word had to learn (the export stage
    // round-trips each one through Word): a memo with a bold lead-in, 1.5-line justified text and a
    // row of centred signatures; a table drawn with double borders (cell spacing); typed and nested
    // lists; Arabic mixed with English and numbers, in text and in a table.
    let bold = |text: &str, size: u32| {
        format!(
            r#"<w:r><w:rPr><w:b/><w:bCs/><w:rtl/><w:sz w:val="{size}"/><w:szCs w:val="{size}"/></w:rPr><w:t xml:space="preserve">{text}</w:t></w:r>"#
        )
    };
    let borderless = r#"<w:tblBorders><w:top w:val="nil"/><w:left w:val="nil"/><w:bottom w:val="nil"/><w:right w:val="nil"/><w:insideH w:val="nil"/><w:insideV w:val="nil"/></w:tblBorders>"#;
    let ruled = r#"<w:tblBorders><w:top w:val="single" w:sz="4"/><w:left w:val="single" w:sz="4"/><w:bottom w:val="single" w:sz="4"/><w:right w:val="single" w:sz="4"/><w:insideH w:val="single" w:sz="4"/><w:insideV w:val="single" w:sz="4"/></w:tblBorders>"#;
    let grid_cell = |runs: &str, width: u32| {
        format!(r#"<w:tc><w:tcPr><w:tcW w:w="{width}" w:type="dxa"/></w:tcPr><w:p><w:pPr><w:bidi/><w:jc w:val="center"/></w:pPr>{runs}</w:p></w:tc>"#)
    };
    let grid = |props: &str, cols: usize, width: u32, rows: &[Vec<String>]| {
        let grid_cols = format!(r#"<w:gridCol w:w="{width}"/>"#).repeat(cols);
        let body: String = rows.iter().map(|r| format!("<w:tr>{}</w:tr>", r.iter().map(|c| grid_cell(c, width)).collect::<String>())).collect();
        format!(r#"<w:tbl><w:tblPr><w:bidiVisual/>{props}</w:tblPr><w:tblGrid>{grid_cols}</w:tblGrid>{body}</w:tbl><w:p/>"#)
    };
    let memo = [
        para("<w:bidi/><w:jc w:val=\"center\"/>", &bold("مذكرة داخلية", 32)),
        para("<w:bidi/><w:jc w:val=\"right\"/>", &run("التاريخ: 3 ديسمبر 2026", true, 24)),
        para("<w:bidi/>", &format!("{}{}", bold("الموضوع: ", 24), run("طلب تحديث أجهزة القاعة", true, 24))),
        para(
            r#"<w:bidi/><w:spacing w:line="360" w:lineRule="auto"/><w:jc w:val="both"/>"#,
            &format!("{}{}", bold("بالإشارة إلى الطلب السابق، ", 24), run(&sentence.repeat(3), true, 24)),
        ),
        para(r#"<w:bidi/><w:spacing w:line="360" w:lineRule="auto"/><w:jc w:val="both"/>"#, &run(&sentence.repeat(2), true, 24)),
        grid(
            borderless,
            3,
            2800,
            &[
                vec![bold("أعده", 24), bold("راجعه", 24), bold("اعتمده", 24)],
                vec![run("موظف القسم", true, 24), run("رئيس القسم", true, 24), run("مدير الإدارة", true, 24)],
            ],
        ),
    ]
    .concat();
    let device_rows: Vec<Vec<String>> = std::iter::once(["الجهاز", "الرقم", "الموقع", "الحالة"].iter().map(|h| bold(h, 22)).collect())
        .chain((1..=4).map(|r| (1..=4).map(|c| run(&format!("قيمة {r}-{c}"), true, 22)).collect()))
        .collect();
    let double = [
        para("<w:bidi/><w:jc w:val=\"center\"/>", &bold("بيانات الأجهزة", 28)),
        grid(&format!(r#"<w:tblCellSpacing w:w="40" w:type="dxa"/>{ruled}"#), 4, 2200, &device_rows),
        para("<w:bidi/><w:jc w:val=\"both\"/>", &run(&sentence.repeat(2), true, 24)),
    ]
    .concat();
    let lists = [
        para("<w:bidi/><w:jc w:val=\"center\"/>", &bold("خطة العمل", 28)),
        para("<w:bidi/>", &run("1- المرحلة الأولى: الدراسة وجمع المتطلبات من الإدارات", true, 24)),
        para(r#"<w:bidi/><w:ind w:left="720"/>"#, &run("• تحليل الوضع الحالي", true, 24)),
        para(r#"<w:bidi/><w:ind w:left="720"/>"#, &run("• تحديد الأولويات", true, 24)),
        para("<w:bidi/>", &run("2- المرحلة الثانية: التنفيذ والتركيب والاختبار", true, 24)),
        para("<w:bidi/>", &run("3- المرحلة الثالثة: التسليم", true, 24)),
        para("<w:bidi/>", &bold("ملاحظات:", 24)),
        para("<w:bidi/>", &run("• يتم التنسيق مع الإدارات المعنية", true, 24)),
        para("<w:bidi/>", &run("• تحديث الخطة شهريا", true, 24)),
    ]
    .concat();
    let mixed_rows: Vec<Vec<String>> = [("النظام", "Microsoft Teams"), ("الإصدار", "Version 4.2"), ("المورد", "Vendor Ltd. (2026)")]
        .iter()
        .map(|(a, b)| vec![run(a, true, 22), run(b, false, 22)])
        .collect();
    let mixed = [
        para(
            "<w:bidi/>",
            &format!("{}{}{}", run("نظام ", true, 24), run("Microsoft Teams", false, 24), run(" مستخدم في جميع الاجتماعات منذ 2026.", true, 24)),
        ),
        para("<w:bidi/>", &run("البريد: support@example.org - الهاتف 17000000", true, 24)),
        grid(ruled, 2, 3600, &mixed_rows),
    ]
    .concat();
    vec![
        ("arabic-labels", docx(&labels, None)),
        ("justified-arabic", docx(&justified, None)),
        ("merged-table-page-break", docx(&table, None)),
        ("aptos-text", docx(&aptos, None)),
        ("rich-arabic-letter", rich_arabic_docx()),
        ("memo-signatures", docx(&memo, None)),
        ("double-bordered-table", docx(&double, None)),
        ("typed-lists", docx(&lists, None)),
        ("mixed-arabic-english", docx(&mixed, None)),
    ]
}

/// A `.docx` package around `body` (the children of `w:body`), with `header` (the children of
/// `w:hdr`) as the default header when given.
#[allow(clippy::unwrap_used)] // test fixture over in-memory buffers
pub fn docx(body: &str, header: Option<&str>) -> Vec<u8> {
    let header_ref = if header.is_some() { r#"<w:headerReference w:type="default" r:id="rIdH"/>"# } else { "" };
    let document = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="{W}" xmlns:r="{R}"><w:body>{body}<w:sectPr>{header_ref}<w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" w:header="708" w:footer="708"/><w:bidi/></w:sectPr></w:body></w:document>"#
    );
    let header_override = if header.is_some() {
        r#"<Override PartName="/word/header1.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.header+xml"/>"#
    } else {
        ""
    };
    let content_types = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
<Default Extension="xml" ContentType="application/xml"/>
<Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>
{header_override}</Types>"#
    );
    let package_rels = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/>
</Relationships>"#;
    let mut parts = vec![("[Content_Types].xml", content_types), ("_rels/.rels", package_rels.to_string()), ("word/document.xml", document)];
    if let Some(header) = header {
        parts.push((
            "word/header1.xml",
            format!(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:hdr xmlns:w="{W}" xmlns:r="{R}">{header}</w:hdr>"#),
        ));
        parts.push((
            "word/_rels/document.xml.rels",
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
<Relationship Id="rIdH" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/header" Target="header1.xml"/>
</Relationships>"#
                .to_string(),
        ));
    }
    let mut out = std::io::Cursor::new(Vec::new());
    let mut zip = zip::ZipWriter::new(&mut out);
    for (name, xml) in parts {
        zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(xml.as_bytes()).unwrap();
    }
    zip.finish().unwrap();
    out.into_inner()
}

/// A password-protected `.docx` ([MS-OFFCRYPTO] agile encryption, as Word writes it) around
/// [`synthetic_docx`]. A low spin count keeps tests fast; the reader accepts any.
#[allow(clippy::unwrap_used)] // test fixture over in-memory buffers
pub fn encrypted_docx(password: &str) -> Vec<u8> {
    wordcraft_docx::encrypt_with_spin_count(&synthetic_docx(), password, 1000).unwrap()
}

/// `docx` with the main document part declared as `main` in its content types: a macro-enabled
/// document (`application/vnd.ms-word.document.macroEnabled.main+xml`) or a template.
#[allow(clippy::unwrap_used)] // test fixture over in-memory buffers
pub fn with_main_type(docx: &[u8], main: &str) -> Vec<u8> {
    use std::io::Read;
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(docx)).unwrap();
    let mut out = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for i in 0..zip.len() {
        let mut part = zip.by_index(i).unwrap();
        let name = part.name().unwrap().to_string();
        let mut bytes = Vec::new();
        part.read_to_end(&mut bytes).unwrap();
        if name == "[Content_Types].xml" {
            let plain = "application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml";
            bytes = String::from_utf8(bytes).unwrap().replace(plain, main).into_bytes();
        }
        out.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        out.write_all(&bytes).unwrap();
    }
    out.finish().unwrap().into_inner()
}

/// A minimal Word 97-2003 `.doc` whose main text is `paragraphs`, each ended by a paragraph mark:
/// a compound file with a WordDocument stream (a Word 97 FIB) and a 0Table stream (one piece
/// table, text stored as UTF-16). Built from the [MS-DOC] specification, after WordCraft's own
/// docbin test fixtures (same project family, MIT OR Apache-2.0).
#[allow(clippy::unwrap_used)] // test fixture over in-memory buffers
pub fn synthetic_doc(paragraphs: &[&str]) -> Vec<u8> {
    const TEXT_FC: u32 = 0x600;
    const CLX_AT: u32 = 0x40;
    let text: String = paragraphs.iter().map(|p| format!("{p}\r")).collect();
    let units: Vec<u16> = text.encode_utf16().collect();
    let cp = u32::try_from(units.len()).unwrap();
    // PlcPcd: aCp[2] + one Pcd (2 flag bytes, fc, prm); uncompressed text at TEXT_FC.
    let mut plc = Vec::new();
    plc.extend_from_slice(&0u32.to_le_bytes());
    plc.extend_from_slice(&cp.to_le_bytes());
    plc.extend_from_slice(&[0, 0]);
    plc.extend_from_slice(&TEXT_FC.to_le_bytes());
    plc.extend_from_slice(&0u16.to_le_bytes());
    let mut clx = vec![0x02u8];
    clx.extend_from_slice(&u32::try_from(plc.len()).unwrap().to_le_bytes());
    clx.extend_from_slice(&plc);
    let mut table = vec![0u8; CLX_AT as usize];
    table.extend_from_slice(&clx);
    // FIB: FibBase, csw/rgw, cslw/rglw (ccpText), 0x5D fc/lcb pairs (pair 33 = Clx), cswNew = 0.
    let mut fib = vec![0u8; 0x9A + 0x5D * 8 + 2];
    let put16 = |v: &mut Vec<u8>, at: usize, x: u16| v[at..at + 2].copy_from_slice(&x.to_le_bytes());
    let put32 = |v: &mut Vec<u8>, at: usize, x: u32| v[at..at + 4].copy_from_slice(&x.to_le_bytes());
    put16(&mut fib, 0x00, 0xA5EC);
    put16(&mut fib, 0x02, 0x00C1);
    put16(&mut fib, 0x0A, 0x1000); // fWhichTblStm: the 0Table stream
    put16(&mut fib, 0x0C, 0x00BF);
    put16(&mut fib, 0x20, 0x000E);
    put16(&mut fib, 0x3E, 0x0016);
    put32(&mut fib, 0x40, 0x1000);
    put32(&mut fib, 0x4C, cp);
    put16(&mut fib, 0x98, 0x005D);
    put32(&mut fib, 0x9A + 33 * 8, CLX_AT);
    put32(&mut fib, 0x9A + 33 * 8 + 4, u32::try_from(clx.len()).unwrap());
    let mut word = vec![0u8; TEXT_FC as usize];
    word[..fib.len()].copy_from_slice(&fib);
    word.extend(units.iter().flat_map(|u| u.to_le_bytes()));
    let mut comp = cfb::CompoundFile::create(std::io::Cursor::new(Vec::new())).unwrap();
    for (name, data) in [("WordDocument", &word), ("0Table", &table)] {
        comp.create_stream(format!("/{name}")).unwrap().write_all(data).unwrap();
    }
    comp.into_inner().into_inner()
}
