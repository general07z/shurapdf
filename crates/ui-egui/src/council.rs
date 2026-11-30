//! The Council's layout of the interface (ShuraPDF): a build under its own name
//! (`PDFCRAFT_PRODUCT_NAME`) keeps the tools the Council uses within reach and leaves the rest to
//! the menus and the command search. Nothing here removes a feature: every tool it moves out of
//! the way stays in View ▸ Tools, View ▸ Side panels and Find tools and commands (Ctrl+K).
//! PdfCraft's own build ([`crate::COMMUNITY_PROMPTS`]) keeps the upstream layout.

/// The Council's layout is on: a build under its own name.
pub(crate) const ON: bool = !crate::COMMUNITY_PROMPTS;

/// All tools groups the Council's sidebar and tools view leave out (print production, measuring,
/// guided actions, a search index, JavaScript and the AI assistant). A search still finds them.
const RARE_TOOLS: &[&str] = &["print_production", "measure", "actions", "search_index", "javascript", "ai"];

/// Whether the All tools sidebar and the tools view list group `id` (with the Council's layout `on`).
pub(crate) fn lists_tool(on: bool, id: &str) -> bool {
    !on || !RARE_TOOLS.contains(&id)
}

/// Whether the navigation rail shows `panel`: with the Council's layout `on`, Layers only for a
/// document that has layers and Tags not at all, unless that panel is the one open.
pub(crate) fn rail_shows(on: bool, panel: crate::RightPanel, has_layers: bool, open: Option<&crate::RightPanel>) -> bool {
    if !on || open == Some(&panel) {
        return true;
    }
    match panel {
        crate::RightPanel::Layers => has_layers,
        crate::RightPanel::Tags => false,
        _ => true,
    }
}

/// The home screen's Recommended tools: the upstream five, or the Council's daily ones.
pub(crate) fn recommended(on: bool) -> &'static [&'static str] {
    if on { &["organize", "comment", "combine", "edit", "compress", "export"] } else { &["organize", "comment", "form", "edit", "protect"] }
}

/// The Edit workspace tab's English label: "Edit PDF" in the Council's layout, so it reads apart
/// from the Edit menu beside it, where the language says it ([`edit_tab_in`]).
pub(crate) fn edit_tab() -> &'static str {
    let lang = crate::i18n::current();
    edit_tab_in(ON, lang.code() == "en" || crate::i18n::has(lang, "Edit PDF"))
}

/// [`edit_tab`] with the layout `on` and whether the language `says` "Edit PDF": a language whose
/// catalog doesn't yet keeps its own word for Edit rather than show English.
fn edit_tab_in(on: bool, says: bool) -> &'static str {
    if on && says { "Edit PDF" } else { "Edit" }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::RightPanel;

    #[test]
    fn the_council_layout_leaves_rare_tools_to_the_search() {
        for id in RARE_TOOLS {
            assert!(pdfcraft_engine::catalog::group(id).is_some(), "{id} is an All tools group");
            assert!(!lists_tool(true, id));
            assert!(lists_tool(false, id), "PdfCraft's own build lists {id}");
        }
        assert!(lists_tool(true, "standards"), "PDF/A stays: the Council archives in it");
        assert!(lists_tool(true, "fill_sign"));
    }

    #[test]
    fn the_council_rail_shows_layers_only_when_there_are_some_and_tags_only_when_open() {
        assert!(!rail_shows(true, RightPanel::Layers, false, None));
        assert!(rail_shows(true, RightPanel::Layers, true, None));
        assert!(!rail_shows(true, RightPanel::Tags, true, None));
        assert!(rail_shows(true, RightPanel::Tags, false, Some(&RightPanel::Tags)), "an open panel keeps its button");
        assert!(rail_shows(true, RightPanel::Comments, false, None));
        assert!(rail_shows(false, RightPanel::Tags, false, None), "PdfCraft's own build keeps Tags");
    }

    #[test]
    fn the_edit_tab_reads_apart_from_the_edit_menu_where_the_language_says_it() {
        assert_eq!(edit_tab_in(true, true), "Edit PDF");
        assert_eq!(edit_tab_in(true, false), "Edit", "no English word in a translated interface");
        assert_eq!(edit_tab_in(false, true), "Edit");
    }

    #[test]
    fn every_recommended_tool_is_an_all_tools_group() {
        for on in [true, false] {
            for id in recommended(on) {
                assert!(pdfcraft_engine::catalog::group(id).is_some(), "{id}");
            }
        }
    }
}
