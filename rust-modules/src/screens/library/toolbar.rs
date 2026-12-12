//! One value-chip model supplies both focus geometry and paint runs.
use std::ffi::{CStr, CString};
use super::*;
use crate::ui::value_chip::ValueChip;

/// Air between the count and the row's first control.
pub(super) const COUNT_GAP: f32 = 24.0;
/// `padding: 0 24px` on the reference's control pills.
pub(super) const CONTROL_PAD_X: f32 = 24.0;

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
    /// always leads; FILTER goes while the listed type takes no filters (collections).
    pub(super) fn toolbar_elems(&self) -> &'static [u32] {
        // The reference's control row: the chips, then the `Solo no vistas` pill. It is a filter,
        // so it goes where filters are supported (a collections listing takes none).
        if self.listed.filters() { &[TYPE, SORT, FILTER, UNWATCHED, VIEW_MODE] } else { &[TYPE, SORT, VIEW_MODE] }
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

    /// A label for the verb pill that states itself when it is ON.
    pub(super) fn control_label(&self, elem: u32) -> &'static CStr {
        match elem {
            UNWATCHED => crate::i18n::msg::browse_library_unwatched_only_c(),
            _ => unreachable!("only the verb pill reaches control_label"),
        }
    }

    /// The view mode's name, for the chip's value.
    pub(super) fn view_mode_title(mode: crate::screens::library::layout::ViewMode) -> &'static str {
        match mode {
            crate::screens::library::layout::ViewMode::List => crate::i18n::msg::browse_library_view_mode_list(),
            crate::screens::library::layout::ViewMode::Illustration => crate::i18n::msg::browse_library_view_mode_illustration(),
            crate::screens::library::layout::ViewMode::Thumbnail => crate::i18n::msg::browse_library_view_mode_thumbnail(),
        }
    }

    /// One control's width: a chip is measured by its two runs, a verb pill by its label alone.
    pub(super) fn control_width<H: LibraryLike>(&self, elem: u32, cx: &Cx<'_, H>) -> f32 {
        if matches!(elem, UNWATCHED) {
            cx.measure.width(self.control_label(elem), crate::ui::theme::size::CAPTION, false)
                + 2.0 * CONTROL_PAD_X
        } else {
            self.toolbar_chip(elem, cx).width(cx.measure)
        }
    }

    /// **Is the `Solo no vistas` pill on?** The listing's own filter, so the pill cannot disagree
    /// with what is on screen.
    pub(super) fn unwatched_on<H: LibraryLike>(&self, cx: &Cx<'_, H>) -> bool {
        H::listing(cx).unwatched()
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
        } else if elem == VIEW_MODE {
            (crate::i18n::msg::browse_library_view_mode_c(), Self::view_mode_title(self.view_mode).to_owned())
        } else {
            // **The reference's `Filtrar (1)`**: the chip carries how many genres are on, and the
            // names of the ones that are, because the set can hold several.
            let genres: Vec<String> = match queued {
                Some(GridAction::Genre { id }) => id.iter().cloned().collect(),
                _ => listing.genres_on().iter().map(|genre| genre.title.clone()).collect(),
            };
            let unwatched = match queued {
                Some(GridAction::Unwatched { desired }) => *desired,
                _ => listing.unwatched(),
            };
            let value = match (genres.is_empty(), unwatched) {
                (true, false) => crate::i18n::msg::browse_library_all().to_owned(),
                (true, true) => crate::i18n::msg::browse_library_unwatched().to_owned(),
                (false, false) => genres.join(", "),
                (false, true) => crate::i18n::msg::browse_library_genre_unwatched(&genres.join(", ")),
            };
            (crate::i18n::msg::browse_library_filter_c(), value)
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
        // Under the reference's tab band — see `tabs::CHIP_BAND_Y`.
        Rect::new(x, CONTENT_TOP + layout.grid_block_top() + super::tabs::CHIP_BAND_Y - scroll,
            self.control_width(elem, cx), super::tabs::CHIP_H)
    }
}
