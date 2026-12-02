# ShuraPDF log

What this fork added, what it fixed, and what it knows is still wrong. Every fork PR updates this
file (see `CLAUDE.md`, "After every item"). Read it before an upstream merge; run the checklist at
the end after one. Real Council documents never appear here: they are named only as their
numbered fidelity scores (`private-1`, `private-pdf-1`, …).

PR numbers are `general07z/shurapdf` pull requests.

## Features

### Word to PDF
- Create ▸ PDF from Word with the built-in engine (WordCraft through `crates/word-import`) (#1, #2).
- `.doc` files, and a password prompt for protected Word files (#8).
- Word files in Combine, Create multiple and the automation tools (`doc_create from: "word"`,
  `doc_create_multiple`, batch convert) (#3).
- "Convert Word documents with": Automatic (Microsoft Word when it works, else the built-in
  engine), Microsoft Word, or Built-in. Word runs as a separate hidden copy, macros off, one
  conversion at a time, stopped when it hangs; every case is in `docs/shura-setup.md`, "How
  Convert Word documents with behaves" (#18, #21, #25, #29).

### Arabic text
- Bold and italic Arabic in added text; Arabic default language for Council builds (#4).
- Shaped Arabic in form fields and Fill & Sign (#9).
- Edit existing Arabic paragraphs: retyped and shaped in place (#11), in Word-made PDFs (reading
  order, row grouping, editor, installed fonts) (#26, #32), keeping the document's font when it is
  installed (#30), mixed bold/regular rows, justification and one-row growth (#34).
- Add Text offers installed fonts, shaped and embedded (#31).
- The open paragraph can be moved and resized, with width handles and a live preview; one font
  list with a scroll bar (#37–#42, #47).
- Bold toggles keep the selection and the paragraph open (#45, #46).
- Arabic paragraphs read right to left in Word exports (#15).

### Other
- ShuraPDF name, original icon, installer identity, updates from this repository's releases, a
  branded Help menu (#7, #12, #13, #17).
- The branded build leaves out the upstream's home tagline ("An open-source PDF workbench…"),
  its privacy note ("PdfCraft works offline…") and the title bar's Discord button, at the
  owner's request (#77). The constant meant to hide that button (`COMMUNITY_PROMPTS`) was
  never checked there.
- The Council's layout (owner's choice from a review of the interface, #88), in the branded
  build only (`crates/ui-egui/src/council.rs`); nothing is removed, every tool stays in the menus
  and in Find tools and commands (Ctrl+K):
  - All tools leaves out print production, measuring, guided actions, a search index, JavaScript
    and the AI assistant (a search in the tools view still finds them); PDF standards stay, for
    PDF/A archiving.
  - The navigation rail shows Layers only for a document with layers, and Tags only while open.
  - The quick toolbar has Edit text & images where Crop was (Crop stays in Edit ▸ Pages).
  - The title bar leaves the theme to View ▸ Display theme and Preferences.
  - Home recommends Organize, Comments, Combine, Edit, Compress and Export, without the Open
    file tile (the title bar's + Open stays).
  - The Edit workspace tab reads "Edit PDF", apart from the Edit menu, where the language says it.
  - Every interface sentence that named PdfCraft names ShuraPDF, and so does the window title
    (`i18n::branded`).
- Fill & Sign keeps a second saved signature beside the first and the initials: three saved in
  all (owner's request, #89). Add another signature makes it; a click on either places it (the
  one placed lists first); Remove on the first brings the other up. It is kept in the settings
  as `more_signatures`. The automation tools don't reach saved signatures (they never did).
- High compression preset for Compress a PDF (#16).
- A signature image loses its paper background whatever its colour (#33).
- Windows build on GitHub Actions, English by default, release checksums (#6, #14, #19, #20, #27).
- Code signing: an internal certificate through the `WINDOWS_CERTIFICATE` secrets
  (`docs/code-signing.md`). SignPath Foundation signing is wired but inactive: SignPath declined
  the application (#49).

### Windows builds
- A test build's artifact holds the MSI and the signing certificate only; the portable zip comes
  with tagged builds and their releases (owner's request, #86).
- The setup's first page starts on "Everyone on this computer" (owner's request, 2026-12-02, #92),
  except on an account that already has its own copy: that one starts on "Only for me", the only
  choice its update is allowed in (moving it to Everyone means uninstalling it first).
  `check-install-policy.ps1` checks both first choices at every package build.

### Word documents in File Explorer
- Right-click a Word document (`.docx`, `.doc`, `.docm`) ▸ "Convert to PDF with ShuraPDF": the PDF
  is written beside it (same name; `Name (2).pdf` when taken, never overwritten) and opened, in the
  running app when there is one. Microsoft Word converts when it is installed, else the built-in
  engine. A file that can't be converted there (a password, an error) opens as it would on a
  double-click. On the installer's PDF context-menu switch (`apps/pdfcraft/src/convert.rs`,
  `--convert-to-pdf`, #79). On Windows 11 it is under "Show more options".
- Windows 11's first-level menu has the same entry (#82): a COM server (`IExplorerCommand`,
  `crates/shell-menu`) in a DLL beside `pdfcraft.exe`, and a sparse package (`shell-menu.msix`,
  manifest from `pdfcraft-cli shell-menu-manifest`, signed with the Council's certificate, whose
  subject is its publisher) that names it for `.docx`, `.doc` and `.docm`. Packages are per user:
  the installer registers it as the installing user (`pdfcraft.exe --register-shell-menu`,
  deferred and impersonated, a failure ignored) and removes it on uninstall; each other user of a
  per-machine install gets it the first time they start ShuraPDF. Built only for x64 and arm64,
  and only with `WINDOWS_CERTIFICATE`: Windows registers a package only when it trusts its signer
  (the Council's certificate installed, docs/code-signing.md). Not before Windows 11.
  - `unsafe` exception: the owner approved `unsafe` in `crates/shell-menu` alone (2026-11-24),
    which a COM server needs for its exports (`DllGetClassObject`) and shell calls; the crate
    sets `unsafe_code = "deny"` and allows it only in `src/server.rs`, each block with a SAFETY
    comment. Registration uses safe WinRT calls. The rest of the workspace keeps `forbid`.

### Word's PDF tab
- The template is copied into each user's own Word startup folder (`%APPDATA%\Microsoft\Word\STARTUP`),
  which Word trusts by default: the installer puts it beside `pdfcraft.exe` and copies it for the
  user who installs (`--register-user`), every start copies it for a user who lacks it or has an
  older one, and uninstall removes it for the user who uninstalls (other users' copies stay until
  removed by hand). A per-user install also puts it there itself (#80, #81, #85). Office's own
  startup folder is not trusted by default, so a template there kept its macro disabled.
  Word shows a tab named after the product with two buttons:
  - "تحويل إلى PDF": a small VBA macro, written from the specification ([MS-OVBA],
    `crates/word-import/src/vba.rs`), saves `Name.pdf` beside the document with Word's own
    `ExportAsFixedFormat` (`Name (2).pdf` … when taken) and opens it in ShuraPDF. Runs from
    Word's trusted startup folder unless a policy forbids macros there.
    Its module is `ShuraPDFMacros`, not the project's name `ShuraPDF`, which VBA refuses (#85).
    It references the VBA library, OLE Automation and Word's object library, and `ThisDocument`'s
    base is Word's Document class (#87). The runner's
    connection stage loads the template in real Word and runs its export on a synthetic document
    (`word_tab` check), so a macro that doesn't compile shows there first.
  - "حفظ PDF…": Word's own Save as PDF or XPS command, no macro, as the fallback.

### Diagnostic log
- Preferences ▸ General ▸ Diagnostic log: Off (default), Without document text, With document
  text, kept in the settings (`diagnostic_log`, also a `set_option`). It writes to the app's log
  file (`<data dir>/logs/pdfcraft.log`; "Show the log file" opens its folder): every command with
  its result and time, each press on a page with what lay under it and what took it, a paragraph
  opened for editing (rows, font, size, box, text), each edit with the page's paragraphs before
  and after it, its result, time and notices, opens, saves and every notice shown. Without
  document text, text and file names become counts by kind of character. Never: passwords,
  certificate data, the control token, font or image bytes (`crates/ui-egui/src/diag.rs`, #69).
  Testers send the file in the conversation; it never goes into the repository.
- The log also records, in the paragraph editor, every caret move and selection (characters,
  text, press position), what typing removed and inserted, and Format text choices (font, look
  against the paragraph's own, font shown); fonts by name, family and size, never their bytes,
  and any long list of numbers by its count (#73).

### Fidelity measurement (Council runner)
- `shura-word-fidelity.yml` scores the built-in engine against Microsoft Word, edits every Arabic
  paragraph (twice, move, widen, bold) and drives the real interface; four stages, one job each
  (#22–#24, #35, #41, #43, #48, #51, #53, #55).
- A fifth stage, export (owner's request, 2026-12-03, #100): Word's PDF of each document is exported
  to Word by the engine, Word converts that file again, and the two PDFs are scored page by page,
  with their page counts and their letters lost or added, in Word with the machine's own fonts
  (Dubai, Aptos), which this repository's checks can't have. Synthetic documents keep the exported
  file, the round trip's PDF and a picture per page; real documents in the private folder give
  numbers only. The synthetic corpus gains the memo with signatures, a double-bordered table,
  typed lists, and mixed Arabic and English. A self-check without Word
  (`WORD_FIDELITY_REFERENCE=builtin`) already shows that PDFs made by the built-in engine lose
  their justified paragraphs on the way back (lines read apart, full stops on lines of their own).
- The export stage's first run with Word (2026-12-03, run 46981170348): all letters kept in every
  synthetic document but one; page counts kept in all of them; one private document 15 pages for 13.
  The pixel scores are strict (a few points' shift scores low): the gaps it showed are fixed in #101
  or listed under Known problems.

### Dropped
- Mirrored right-to-left interface (#5, #10): removed with the upstream merge (#50) at the
  owner's request. Arabic typing in text boxes stays.

## Fixes

| PR | Problem | Cause | Test |
|---|---|---|---|
| #44 | Lines in different table cells joined into one paragraph | grouping ignored cell clips | `crates/edit` grouping tests |
| #52 | An Arabic paragraph split where a bracket wrapped | a row closing a bracket counted as a list item | `a_row_closing_a_bracket_from_the_row_above_is_not_a_list_item` |
| #54 | Right-aligned rows at a wide leading split into paragraphs | the repeated-leading check compared left edges only | `right_aligned_rows_at_a_wide_leading_are_one_paragraph` |
| #56 | Bold off a bold Arabic paragraph changed its font and leading | it fell back to the standard font, not the installed regular face | `bold_off_uses_the_installed_regular_face_of_the_paragraph_font` |
| #57 | A paragraph edited twice read back as its first row (justified-arabic) | the paragraph marker opened inside the first row's `/ActualText` span | `an_arabic_paragraph_edited_twice_reads_back_whole` |
| #58 | Digits typed into a table cell drawn on top of each other (merged-table-page-break) | typed text inherited Word's negative character spacing | `text_typed_into_a_squeezed_run_is_not_squeezed` |
| #61 | `1:` in a Word table cell opened for editing as `1 :`, and after an edit the colon was drawn over the number, so search failed (merged-table-page-break) | the space and colon Word draws left of the number, in visual order and squeezed, were read as drawn and kept their squeeze | `a_punctuation_run_in_an_arabic_row_reads_right_to_left`, `a_squeezed_colon_is_drawn_left_of_its_number_after_an_edit` |
| #64 | Searching after an edit in an installed face failed in paragraphs with an email or web address (private-1: 21 of its 22 search failures) | Word draws the space after a paragraph as a run of its own, which belonged to no paragraph: the rewrite kept it, the wider row was drawn over it, and the page reader read it inside a word (`20 26`) | `a_rewritten_row_takes_its_trailing_space_run_with_it` |
| #66 | A blank run on a rewritten row's baseline but more than one em away, or at another size, stayed under the wider row | #64 took only a blank within one em and at the same size; now any blank on the row's baseline goes with it unless other text lies between. It did not reach private-1's 7 failures it was aimed at (run 44682679636: unchanged) | `a_rewritten_row_takes_a_far_trailing_space_run_with_it`, `a_space_run_beside_other_text_stays_when_a_row_is_rewritten` |
| #67 | Search after an edit in Arial or Tahoma failed in two private-1 paragraphs (7 of its 9 search failures): a blank glyph lay inside the typed words (`2026` read as `2 026`) | Found with this PR's new fidelity detail (run 44688480324): the blank was on the page before the edit, in no paragraph, at the middle of the row the edit added. The paragraph grew a row over the line below, where Word draws an empty paragraph's mark as a blank at its alignment point, and the rewrite kept it. Now the styled rewrite drops every blank-only run its drawn rows cover | `a_new_row_takes_the_blank_it_is_drawn_over` |
| #70 | Bold in a chain of edits "did not load" its Bold face (justified-arabic in Tahoma on the runner; locally in FreeSerif) | every shaped edit adds a font resource for its own glyph map, sharing the face's program; the editor's font list decoded and counted that program once per resource against its 32 MiB allowance, so after a few edits in a large face the Bold no longer fit and was left out of the list. Now a `PCFull` resource sharing a program already listed reuses its bytes, uncounted | `a_face_loaded_after_many_edits_is_listed` |
| #72 | Selecting a word in an Arabic paragraph opened for editing selected another word (owner's report, from the diagnostic log) | the unseen editor text that takes clicks was laid over the page's words in typing order, left to right, so a right-to-left row was mirrored: a click on the first word, at the right, landed on the last. Now words and characters are paired with the page's boxes in the order the layout shows them | `a_click_on_an_arabic_word_lands_on_that_word` |
| #72 | Bold changed the font list's name from Arial to `Arial-BoldMT`, as if another font had been chosen (owner's report) | the list showed the embedded bold face's PostScript name; now it shows the family, and the Bold button the weight | `the_font_list_names_the_family_whatever_its_weight` |
| #73 | "Show the log file" (and Reveal in File Explorer) said it could not show the file on Windows | Explorer exits with status 1 even when it opens the folder with the file selected; a started Explorer now counts as shown | `a_started_explorer_reveals_whatever_its_exit_status` |
| #74 | Bold on a Tajawal paragraph, with no Tajawal Bold installed, failed: "the BIZ UDPGothic fallback font has no glyph for ا" (owner's report) | with no installed bold face the editor asked for a standard bold font; its fallback faces have a bold Japanese face but no bold Arabic one. Now the paragraph keeps its own font and is drawn bold by stroking each glyph in its colour, 3% of the size (`BlockStyle::synthetic_bold`, `text_edit` `synthetic_bold`), as Word does. Bold on part of a paragraph still asked for a standard bold (fixed in the row below) | `synthetic_bold_keeps_the_paragraphs_face_and_strokes_its_glyphs`, `bold_without_a_bold_face_keeps_the_font_and_is_synthetic`, `text_edit_draws_a_paragraph_in_synthetic_bold` |
| #75 | Bold on a selected word of a Tajawal paragraph failed the same way (owner's report, from the diagnostic log: the second row selected, then Bold) | a selection's Bold went into a range style as a standard bold family. Now, with no bold face installed, the range keeps its run's font and is drawn in synthetic bold (`RangeStyle::synthetic_bold`; `text_edit` ranges take `synthetic_bold`) | `synthetic_bold_on_a_selection_strokes_only_that_word`, `bold_without_a_bold_face_keeps_the_font_and_is_synthetic` |
| #76 | The first signed build failed once the pilot certificate's secrets were set: `signtool verify` stopped at the certificate's untrusted root | a self-signed certificate is trusted only where its `.cer` is installed, which the build machine is not. `sign.ps1` now checks each file is signed by exactly that certificate, unchanged and timestamped, and accepts only an untrusted root; other certificates are verified by `signtool` as before | Windows build run 44920221661 |
| #78 | Every PR's gate failed on `cargo deny`: RUSTSEC-2026-0592, a stack overflow in `url` 2.5.8's `Url::origin()` on nested `blob:` URLs | the advisory was published against the locked `url`; the lock now takes 2.5.9, as upstream did (storytold/pdfcraft#8093) | `cargo deny check` in the gate |
| #83 | While typing in an Arabic paragraph, the typing box drew words cut or jumbled ("المطل وب"); the saved edit was right (owner's diagnostic log, Dubai) | each font resource had its own joining family, so a word typed across two of a face's subsets (Word splits a face; letters typed into a word take the piece they replace) was two sections, which egui shapes apart. Subsets of one face now share one family | `subsets_of_one_face_share_a_joining_family`, `pieces_in_one_format_are_one_section` |
| #84 | An Arabic paragraph in Arial came back in Noto Sans Arabic after an edit (owner's diagnostic log; Arial installed) | a regression from #83: only a face's first subset got the face's installed copy, so a paragraph in another subset of Arial was retyped in the fallback face. Every subset now gets it (looked up once per face). And a paragraph whose font nobody changed that comes back in another family now shows a notice (and a `font changed` line in the diagnostic log), whatever the cause | `every_subset_of_a_face_gets_its_installed_copy`, `a_paragraph_that_lost_its_font_is_announced` |
| #85 | Word's "تحويل إلى PDF" button: "The macro can't be found or has been disabled" (owner's Word; the VBA editor listed no ShuraPDF project) | the macro module had the project's own name (`ShuraPDF`), which VBA refuses, so Word dropped the project; and a per-machine install put the template in Office's own startup folder, which Word does not trust by default (the owner's Trusted Locations list it nowhere). The module is now `ShuraPDFMacros` (the writer refuses a module named as its project), the project a version 3 compound file as Office writes, and the template goes to each user's own trusted startup folder | `non_ascii_source_and_bad_names_are_refused`, `the_project_holds_the_module_source`, `the_template_is_copied_to_the_user_folder_and_kept_current`, test-msi (template beside the app, no Office folder, the per-user actions) |
| #87 | Word's button, after #85: "Can't find project or library" (owner's Word; the project now loaded) | two causes, found on the Council runner's real Word by loading layouts that differ in one thing each: the project referenced no type library (`MsgBox`, `Chr$`, `CreateObject` are the VBA library's), and `ThisDocument` named `1Normal.ThisDocument` as its base, a document's base, which a template can't resolve. The project now references VBA, OLE Automation and Word's object library, and `ThisDocument`'s base is Word's Document class (`0{00020906-…}`). The runner's `word_tab` check now passes: real Word compiles the macro and writes the PDF beside the document | `the_project_holds_the_module_source`; the runner's `word_tab` check (run 45450339727) |
| #90 | Every PR's gate failed on `cargo deny`: RUSTSEC-2026-0620, wrong scalar multiplication in `curve25519-dalek` 5.0.0's AVX-512 backend (reached through `ed25519-dalek` in `craft-pkcs7`) | the advisory was published against the locked version; the lock now takes 5.1.0, as upstream did (storytold/pdfcraft#8671) | `cargo deny check` in the gate |
| #91 | Export to Word wrote every Arabic line backwards, letters, words and lam-alef alike, with numbers kept left to right among them (owner's report, 2026-11-30, a memo exported to Word; the document is not committed) | export, rich copy and the other readers take their text from `reading_blocks`, which joined the glyphs in the order the page draws them and, unlike the editor, never turned a right-to-left line into reading order (upstream reads the same way). It now reads as the editor does: a lam-alef's letters join the line in drawn order, and every line not already in typing order (right-to-left ActualText is) is read back through the same bidi step | `reading_blocks_read_arabic_in_typing_order_like_the_editor` (save and reopen too) |
| #93 | Export to Word set the text in Word's default font, every paragraph at the start edge with fixed one-inch margins and the default 6 pt after it, and Arabic tables as plain paragraphs; checked end to end on a synthetic memo (Word → PDF → Word) it also read a memo's subject line into the table below it and the date after the subject (owner's report, 2026-12-02: "font, alignment, all formatting and tables"; the memo is not committed) | the export carried no font name, no position across the column and no gaps, and found table columns only by the left edges of their text, which don't line up in an Arabic table (its text sits against the right of each cell); a one-line band above a table joined it with a paragraph between them, and the column order read on to the paragraph under a centred title before the date line beside it. Margins now follow the content (the bottom and a short side no wider than their opposite), a band is one line next to the table, and a line alone in the gap is read first | `word_runs_name_the_pdf_font_for_arabic_and_latin_alike`, `exporting_word_names_the_pdf_font_family`, `word_keeps_where_each_arabic_paragraph_sits`, `an_arabic_table_is_found_by_its_right_edges_and_written_right_to_left`, `a_date_line_between_the_title_and_the_subject_is_read_in_its_place` |
| #94 | Export to Word set every line in Word's single spacing and wrote lists as paragraphs with the marker typed in; an Arabic list's markers (drawn right of the text) came out as paragraphs of their own (".1"), several list items and the line after them were one paragraph, and a paragraph joined from lines of Arabic came out last line first (owner's request, 2026-12-02; found end to end on synthetic memos) | no line spacing reached the export; lists were never written as Word lists; marker pairing knew only a bullet left of its text; the reading grouped aligned, evenly spaced rows into one paragraph; the writer reversed all of a right-to-left paragraph's runs as one line, and the line joining assumed left-to-right edges. Now each paragraph keeps its line pitch ("at least"); bullets and `1.`/`1)`/`1-` items are Word lists (`numbering.xml`), each list numbered from its own first item; a marker at the right end of an Arabic line is its item's; a grouped paragraph splits at list items and at a sentence-ending short last line; lines keep their order | `word_keeps_a_paragraphs_line_spacing`, `exporting_measures_a_paragraphs_line_spacing`, `word_writes_arabic_and_bulleted_lists_as_word_lists`, `a_right_to_left_list_keeps_each_marker_with_its_item`, `exporting_splits_a_paragraph_at_its_list_items`, `a_joined_arabic_paragraph_keeps_its_lines_in_order`, `list_markers_are_told_from_text` |
| #95 | Export to Word, the owner's memo against its PDF (2026-12-02; compared by numbers, nothing of it committed): bold text came out regular, and the margins were a quarter inch all round, so the justified paragraphs read as centred and lines at the margin as indented. Owner's request too: nested lists came out flat | Word draws bold in a face installed in regular only (Tajawal) by filling and stroking each glyph in its colour (`2 Tr`), and the reading took bold from the font's name alone; the margins counted the letterhead and footer pictures drawn across the page; every list item was on level 0 and each marker kind a separate list. Now synthetic bold reads as bold (reading path only: the editor is unchanged); the side margins are the text's column, the top and bottom the text and pictures together, and a picture wider than the column reaches past the margins through negative indents; an item set further in is a sub-item on its own level of the same Word list (numbers, bullets, a) and A)), and a sub-item kept as typed (أ)) keeps the list going | `reading_takes_words_synthetic_bold_for_bold`, `word_takes_its_margins_from_the_text_and_lets_a_letterhead_reach_past_them`, `word_writes_nested_lists_on_their_levels`, `list_markers_are_told_from_text` |
| #96 | The owner's memo again, exported with #95 (2026-12-02; compared by numbers, nothing of it committed): text, alignment, bold and side margins matched, but every one-line paragraph had 10.7 pt more space before it than the page, a bold run opening a paragraph's first line was a paragraph of its own (that row taking two), the three signature blocks side by side came out one under another, and a footer far down the page was held two inches below the text: page 1 ran on past its foot | space before was the gap between glyph boxes, and Word stacks line boxes, taller than their glyphs (25 pt for Tajawal at 12 pt); the reading keeps a style change apart, and only a run that starts where another ends joined it; side-by-side blocks had no table of one row; space before was capped at 2880 twips; and `space_around` (reading order) was read in page order, so a right-to-left lead-in lost its word space. Now space before is the row-to-row step less the paragraph's line height (its pitch, or the page's for its size, which a one-row paragraph takes as its line spacing too); a one-row lead-in at a paragraph's start edge on its first row joins it; short blocks side by side at the foot of their columns are a borderless one-row table; space before may reach the page's height; the word space between right-to-left runs is read in reading order | `word_stacks_one_line_paragraphs_as_the_page_does`, `a_lead_in_joins_its_paragraph_and_signature_blocks_stay_side_by_side` |
| #97 | The owner's memo, exported with #96, laid out by Word's own line heights (the export rendered here by LibreOffice and by WordCraft with the memo's font, Tajawal, OFL, fetched at test time and never committed; compared by numbers): three pages for two, the footer of page 1 alone on page 2, page 2's letterhead and footer on pages 3 and 4, and lines up to 81 pt from their place | the letterhead and footer bands were pictures in the flow, so they took room and moved with the text; the margins ran to the last row of text, leaving no room above the footer band; a paragraph at 1.5 lines whose rows mix bold and regular was three paragraphs (rows 25 pt apart read as paragraph spacing, and right-to-left rows were checked from the wrong run), so each full row wrapped on its own; a centred heading over two rows filled the column on one; the signature columns' table took autofit widths and the default 6 pt after, and the columns that start a row lower started level | bands above or below all the text, or on a page without text, are fixed where the page draws them (DrawingML anchors behind the text, as `positioned_page` does) and take no room; the bottom margin reaches down to the footer band; rows one line pitch apart join, right-to-left rows read from their right; a centred paragraph of several rows keeps its width through indents; signature blocks are cells their own width plus room, empty cells for the gaps, `tblInd` from the column's start edge, fixed layout, no space after, the space above a lower column kept. Rendered again (both renderers): two pages, every line and picture on its page, the median line 2–3 pt from the original, the signatures within 6.5 pt | `word_takes_its_margins_from_the_text_and_lets_a_letterhead_reach_past_them`, `word_stacks_one_line_paragraphs_as_the_page_does`, `rows_at_one_and_a_half_lines_join_and_centred_headings_keep_their_width` |
| #98 | The owner's 13-page spreadsheet, printed to PDF by Excel (each page a ruled grid of two columns: labels right, values centred left), exported with #97 (2026-12-03; compared by numbers, nothing of it committed): 354 paragraphs and no table, and each page ran on to a second (26–27 pages when rendered) | tables were found only by their text's alignment, and centred values and one-cell rows don't align; each page's "Page 1 of 13" line sat in the flow just above the bottom margin, so a few points more pushed it, and the section break after it, onto a page of its own; a numbered heading's paragraph, whose rows hang under the heading's text rather than its number, was not joined to it. Now the lines of a ruled grid make its table (vertical lines the columns, horizontal the rows, cells with no line between them merged across or down, each row its page height at least, text by its centre, values' centring kept); a short line touching no other (an underline) is no part of it; a line at the foot of the page below everything else is a text box fixed there; a lead-in joins a paragraph that shares the edge of any of its runs. Rendered here: 13 pages' text in 15 tables, letters and digits all kept (6972); 16–18 pages, against 26–27 for the file the owner sent, the rest from Dubai not being here (its stand-ins set the Arabic 18–32% wider, so the densest cells wrap more) | `a_ruled_grid_is_a_table_with_its_merged_cells_and_the_page_number_stays_at_the_foot` |
| #99 | The owner's one-page Word document with a double-bordered table (each cell a box of its own inside the table's frame), exported with #98 (2026-12-03; compared by numbers, nothing of it committed): the table came out as nine narrow columns, its text wrapping letter by letter, 140 pt taller, and the page ran on to a second | the two lines of each double border, about 2 pt apart, were two column edges to the grid, its merged cells no longer rectangles, so the grid was dropped and the alignment detection took the cells' text for a table of nine columns. Lines within 3 pt (a double border's width, as thick as a rule may be) are now one edge. Rendered here: one page, as the original; its 4 × 4 grid with its rows' heights | `a_double_bordered_table_is_one_grid_of_its_cells` |
| #99 | A round-trip corpus (10 synthetic documents of the layouts Council documents use: memo, merged and double-bordered tables, lists, long text with page numbers, mixed Arabic and English, a sheet over two pages, a form, two columns; through LibreOffice, the export and back, compared by numbers; the corpus and its scripts stay local) found three more | a table sat as far above its place as the page's gap over it (a table has no space before of its own); a page whose paragraphs all have several rows took its rows' glyph height to be the text size, so each paragraph's space before was off by the difference; signatures set as a label row over a name row in centred columns came out as paragraphs one under another. Now an empty paragraph of exactly the gap stands before a table; the glyph height is also measured from paragraphs of several rows (height less line steps); rows of short, centred blocks one over another are a borderless table. 7 of the 9 meaningful corpus documents now land within 6 pt of the original (the two left: two columns, not kept as columns; a sheet's second page) | `round_trip_corpus_table_gap_row_glyphs_and_centred_signature_rows` |
| #101 | The export stage's first run on the Council runner (2026-12-03, Word and the machine's fonts): the synthetic double-bordered table came back as fourteen narrow borderless columns (score 14%), and every cell of the merged table read "1 موقع رقم :" for "موقع رقم 1:" | Word draws a table with cell spacing as its frame and, about 4.3 pt inside, a box per cell 4.56 pt from its neighbours', each edge a 0.48 pt filled bar cut into pieces; lines were joined into one grid only within 3 pt, so each cell was a grid of its own and the alignment detection took over. Lines within 6 pt are now one edge. A cell's pieces (Arabic words, then a digit and a colon in a Latin face) were ordered by their tops, and the digit's sits 0.5 pt higher; they are now grouped into lines first, ordered along each line, and spaced where the page recorded a word space (or a real gap), so none goes before the colon. Exported again here from the runner's PDFs: a 4 × 4 ruled grid with its rows' heights, and "موقع رقم 1:" in every cell | `a_cell_spaced_table_from_word_is_one_grid_of_its_cells`, `a_cell_of_arabic_words_a_digit_and_a_colon_reads_as_typed` |

## Known problems

- Export to Word: a font whose PostScript name runs words together oddly is named as spaced
  (`DejaVuSans` → `Deja Vu Sans`); the Council's fonts (Simplified Arabic, Traditional Arabic, Sakkal Majalla,
  Arial, Times New Roman) read right (#93). Arabic-Indic list numbers (١.) and lettered items (أ)) stay typed,
  with a tab and a hanging indent, not Word numbering (#94).
- Export to Word: a page's line height is the pitch of its paragraphs of several rows, so a page with
  none uses 1.2 times the size, which may not be Word's for that font (#96). Signature text sits at
  the start of its cell, a little wider than the block, where the page may centre it (#97).
- Export to Word of the owner's spreadsheet still renders 16 pages for 13 here: Dubai (a Windows font)
  isn't available, and its stand-ins are wider. Word on a Council PC has Dubai; to confirm there (#98).
- Export to Word of PDFs made by the built-in Word engine: justified Arabic paragraphs come back as
  short paragraphs, their full stops on lines of their own (the export stage's self-check, #100).
- Export to Word, found by the export stage (#101): two short lines one under the other, set to one
  side at a line's pitch (labels such as "موقع وكالة الأنباء:" over "الموقع الرسمي: https://…"), are
  read as one paragraph, the second line's Latin part left as a paragraph of its own; the reading
  grouping is shared with editing, so it is fixed separately. A ruled table's rows come back about
  0.7 pt taller each (17 pt over 28 rows) and the table about 10 pt to the side. Justified Arabic
  wraps one line differently from the original. The real-document editing check failed 5 of 532
  edits on one private document (2 paragraphs lost, 2 not found by search, 1 second edit).
- Export to Word: text set in two columns comes out as one column (Word section columns not yet
  written); a sheet's second page is up to 23 pt off (#99). The owner's documents set in Microsoft fonts
  (Dubai, Aptos) can't be checked here for page breaks: their stand-ins are wider (#99).
- Checking an export's layout here: LibreOffice and WordCraft render the .docx with the document's font
  fetched at test time (an OFL face from the npm registry); Microsoft Word itself is only on the Council
  runner, which takes synthetic documents only (#97).
- Arabic OCR: the built-in engine reads Latin only. Recommended: Windows OCR.
- Fidelity runner, editing stage (run 44543440607, `main` after #57–#59, compared with run
  44509927620 before them):
  - merged-table-page-break: 78 → 20 failures, all "add a word at the start" (`1 :`); 0 after
    #61 (run 44566311034).
  - justified-arabic: the widen failure is gone; the chain now reaches bold and fails there in
    Tahoma ("the bold face was not loaded"): the font list's allowance, fixed in #70; 0 failures
    after it (run 44729956957).
  - arabic-labels: still 1 (paragraph 4, Arial, chain): lost after the second edit, which
    leaves the paragraph without its leading Latin label "Site:" (run 44714354245). Passes
    locally with DejaVu Sans and other open faces, so it depends on Arial's metrics.
  - private-1: 25 before #64; 12 after it (run 44642509383); 5 after #67 (run 44700360978:
    search 2, lost paragraph 2, second edit 1). The 7 search failures #67 aimed at are gone.
    private-pdf-1: still 2 (lost paragraph). Remaining search failures: page 2, paragraph 4,
    Tahoma, punctuation (the typed characters read in another order); page 2, paragraph 10, own
    font (glyphs out of reading order; the unedited document has the same text unfindable).
    Lost paragraphs (page 1, paragraph 4, Arial and Sakkal Majalla, chain, in both private-1 and
    private-pdf-1): lost after widening, the paragraph (185 characters) then holding its first
    words' characters, not in a row (run 44714354245); not reproduced with open faces. The second
    edit (same paragraph, own font) not yet diagnosed.
- After an edit that fails, each later press on the page sends the same failing edit again (owner's diagnostic log, #75): the paragraph editor keeps the edit it could not apply. Not yet fixed.
- Windows 11 menu, to check on a Council PC: the entry in the first-level menu, the entry not
  shown twice under "Show more options" (packaged entries can appear there beside the classic one),
  and a second user's entry after their first start. Not yet observed on a real machine.
- The runner lacks Simplified Arabic and Traditional Arabic, so they are not measured.
- Not yet: kashida justification, joining across a style change inside a word, reflow of the
  paragraphs below an edit.

## After an upstream merge

1. Build, then `cargo test -p pdfcraft-edit` with `PDFCRAFT_TEST_ARABIC_FONT` set, and the
   fork's crates (`word-import`, `engine`, `automation`, `ui-egui`).
2. Every test named under Fixes still exists and passes.
3. Word to PDF: both engines, `.doc`, a protected file, Combine with a `.docx`.
4. Branding: no PdfCraft name in the UI, installer or update source.
5. `deny.toml` ignores and `xtask/baselines` still match.
6. Dispatch `shura-word-fidelity.yml` on `main` and compare with the last scores here.
