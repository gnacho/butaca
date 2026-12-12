//! One value-chip model supplies both focus geometry and paint runs.
use std::ffi::{CStr, CString};
use super::*;
use crate::ui::value_chip::ValueChip;

/// Air between the count and the row's first control.
pub(super) const COUNT_GAP: f32 = 24.0;

pub(super) struct Chip {
    pub name: &'static CStr,
    pub value: CString,
    pub note: Option<CString>,
}
impl Chip {
    pub fn width(&self, measure: &dyn crate::ui::machine::Measure) -> f32 {
        ValueChip::width(measure, self.name, &self.value, self.note.as_deref())
    }
}

impl LibraryScreen {
    /// Every library lists more than one type ([`crate::browse::LibraryType::offered`]), so TYPE
    /// always leads; the Géneros button and the Favoritos toggle go while the listed type takes
    /// filters (collections take none), the view-mode chip rides last, and the paging chevrons
    /// close the row.
    pub(super) fn toolbar_elems(&self) -> &'static [u32] {
        if self.listed.filters() {
            &[TYPE, SORT, GENRES, FAVORITES, SUGGESTIONS, VIEW_MODE, PAGING_PREV, PAGING_NEXT]
        } else {
            &[TYPE, SORT, SUGGESTIONS, VIEW_MODE, PAGING_PREV, PAGING_NEXT]
        }
    }

    /// The count the reference prints ahead of the row: `13 de 16` — what this page has loaded of
    /// what the listing matches.
    pub(super) fn count_label<H: LibraryLike>(&self, cx: &Cx<'_, H>) -> CString {
        let listing = H::listing(cx);
        let total = listing.total().max(0);
        let mut shown = 0usize;
        while (shown as i64) < total && listing.item(shown).is_some() {
            shown += 1;
        }
        CString::new(format!("{shown} de {total}")).unwrap_or_default()
    }

    /// A label for the Favoritos pill, the Sugerencias button and the paging chevrons.
    pub(super) fn control_label(&self, elem: u32) -> &'static CStr {
        match elem {
            FAVORITES => crate::i18n::msg::browse_kind_favorites_c(),
            SUGGESTIONS => crate::i18n::msg::browse_library_suggestions_c(),
            PAGING_PREV => crate::i18n::msg::browse_library_page_prev_c(),
            PAGING_NEXT => crate::i18n::msg::browse_library_page_next_c(),
            VIEW_MODE => Self::view_mode_label(self.view_mode),
            _ => unreachable!("only the pills and chevrons reach control_label"),
        }
    }

    /// **The view mode as a pill that names the MODE, not the axis.** As a
    /// `Modo de vista · Ilustración` chip it took 400px of a row that already holds six other
    /// controls and the count, and the paging chevrons were pushed off the panel's right edge
    /// (#504's row, seen on the simulator). One word says the same thing inside a pill the size of
    /// its neighbours, and the button still cycles Lista → Ilustración → Miniatura.
    pub(super) fn view_mode_label(mode: crate::screens::library::layout::ViewMode) -> &'static CStr {
        match mode {
            crate::screens::library::layout::ViewMode::List => crate::i18n::msg::browse_library_view_mode_list_c(),
            crate::screens::library::layout::ViewMode::Illustration => crate::i18n::msg::browse_library_view_mode_illustration_c(),
            crate::screens::library::layout::ViewMode::Thumbnail => crate::i18n::msg::browse_library_view_mode_thumbnail_c(),
        }
    }

    /// **Is the Favoritos pill on?** The listing's own filter, so the pill cannot disagree with
    /// what is on screen.
    pub(super) fn favorites_on<H: LibraryLike>(&self, cx: &Cx<'_, H>) -> bool {
        H::listing(cx).favorites()
    }

    /// One control's width: a chip measured by its two runs, a verb pill by its label.
    pub(super) fn control_width<H: LibraryLike>(&self, elem: u32, cx: &Cx<'_, H>) -> f32 {
        if matches!(elem, FAVORITES | SUGGESTIONS | PAGING_PREV | PAGING_NEXT | VIEW_MODE) {
            cx.measure.width(self.control_label(elem), crate::ui::theme::size::CAPTION, false)
                + 2.0 * crate::ui::widgets::STRIP_PAD
        } else {
            self.toolbar_chip(elem, cx).width(cx.measure)
        }
    }

    pub(super) fn view_section<H: LibraryLike>(&self, cx: &Cx<'_, H>) -> Option<usize> {
        let directory = H::directory(cx);
        self.pending.section().filter(|target| Some(target.epoch) == directory.epoch())
            .map(|target| target.index).or_else(|| match self.wanted_kind {
                Some(kind) => directory.preferred(kind), None => directory.current(),
            })
            .filter(|index| *index < directory.sections().len())
    }

    /// **This library's own name**, as the server spells it — the head's title since the reference
    /// puts it there. Falls back to the generic word only when the directory has not landed yet,
    /// which is the one frame where there is no name to print.
    pub(super) fn section_title<H: LibraryLike>(&self, cx: &Cx<'_, H>) -> CString {
        let directory = H::directory(cx);
        let value = self.view_section(cx)
            .and_then(|section| directory.sections().get(section))
            .map(|section| section.row.title.clone())
            .filter(|title| !title.trim().is_empty())
            .unwrap_or_else(|| crate::i18n::msg::browse_library_all().to_string());
        CString::new(value).unwrap_or_default()
    }

    pub(super) fn library_label<H: LibraryLike>(&self, section: usize, cx: &Cx<'_, H>) -> CString {
        let directory = H::directory(cx);
        let value = if let Some(section) = directory.sections().get(section) {
            let owner = section.sid.and_then(|sid| directory.sources().iter().find(|(id, _)| *id == sid))
                .map(|(_, source)| source.handle.as_str()).unwrap_or("");
            if owner.is_empty() { section.row.title.clone() } else { format!("{} {owner}", section.row.title) }
        } else {
            let total = self.view_section(cx).map(|section| directory.favorite_sections_for(section).count()).unwrap_or(0);
            format!("+{}", total.saturating_sub(self.libraries.len().saturating_sub(1)))
        };
        CString::new(value).unwrap_or_default()
    }

    pub(super) fn library_lays<H: LibraryLike>(&self, cx: &Cx<'_, H>) -> Vec<crate::ui::widgets::StripLay> {
        crate::ui::widgets::strip_layout_measured(
            self.libraries.iter().map(|(_, section)| self.library_label(*section, cx).to_string_lossy().into_owned()),
            MARGIN_X + crate::ui::widgets::STRIP_PAD, crate::ui::theme::size::BODY,
            crate::ui::widgets::STRIP_GAP_WIDE, cx.measure)
    }

    pub(super) fn toolbar_chip<H: LibraryLike>(&self, elem: u32, cx: &Cx<'_, H>) -> Chip {
        let listing = H::listing(cx);
        let queued = self.pending.grid().filter(|(target, _)| target.matches(listing)).map(|(_, action)| action);
        let (name, value) = if elem == TYPE {
            let kind = match queued {
                Some(GridAction::LibraryType(kind)) => *kind,
                _ => listing.library_type(),
            };
            (crate::i18n::msg::browse_library_type_c(), kind.title(self.kind).to_owned())
        } else if elem == SORT {
            let sort = match queued {
                Some(GridAction::Sort { key, .. }) => listing.sorts().iter().find(|sort| &sort.key == key),
                _ => listing.sorts().get(listing.sort_index()),
            };
            (crate::i18n::msg::browse_library_sort_c(), sort.map_or(crate::i18n::msg::browse_library_title(), |sort| sort.title.as_str()).to_owned())
        } else {
            // **The Géneros button** carries how many genres are on, and the names of the ones
            // that are, because the set can hold several (the popover's radio narrows it to one).
            let genres: Vec<String> = match queued {
                Some(GridAction::Genre { id }) => id.iter().cloned().collect(),
                _ => listing.genres_on().iter().map(|genre| genre.title.clone()).collect(),
            };
            let value = if genres.is_empty() {
                crate::i18n::msg::browse_library_all().to_owned()
            } else {
                genres.join(", ")
            };
            (crate::i18n::msg::browse_library_genres_c(), value)
        };
        Chip { name, value: CString::new(format!(" · {value}")).unwrap_or_default(), note: None }
    }

    pub(super) fn toolbar_chip_rect<H: LibraryLike>(&self, elem: u32, cx: &Cx<'_, H>, at: At) -> Rect {
        // The count leads the row (the reference's `13 de 16`), so the chips start after it.
        let count = self.count_label(cx);
        let lead = MARGIN_X + cx.measure.width(&count, crate::ui::theme::size::CAPTION, false)
            + COUNT_GAP;
        let x = lead + self.toolbar_elems().iter().take_while(|&&key| key != elem)
            .map(|&key| self.control_width(key, cx) + 16.0).sum::<f32>();
        let (layout, scroll) = match at {
            At::Drawn => (&self.layout, self.scroll.pos),
            At::SpringTarget => (&self.target_layout, self.scroll_target),
        };
        Rect::new(x, CONTENT_TOP + layout.grid_block_top() + super::layout::CHIP_BAND_Y - scroll,
            self.control_width(elem, cx), super::layout::CHIP_H)
    }
}
