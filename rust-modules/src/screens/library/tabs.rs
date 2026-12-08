//! **The reference's tab band** — the row of destinations above the Library's control chips.
//!
//! Litefin draws `Películas · Sugerencias · Favoritos · Colecciones · Géneros` as 58px tabs with
//! `gap: 12`, `border-radius: 16` and `padding: 0 26`, the active one filled with the accent and
//! set in dark ink (`#mainnav button.current`'s own face, which `TabPill::selected` already is).
//!
//! **Sugerencias is absent on purpose.** Its destination is Jellyfin's `GET /Users/{id}/Suggestions`,
//! which neither `jellyfin/client.rs` nor `tests/mock_jf.py` speaks yet: a tab drawn now would be a
//! control that does nothing. The row is built for five (one `elems` list, one label per element,
//! widths summed) so the fifth lands as one more arm rather than a re-layout — see the plan's phase 3.
use std::ffi::{CStr, CString};
use super::*;

/// `height: 58px` — the comp's tab.
pub(super) const TAB_H: f32 = 58.0;
/// `gap: 12px` between tabs.
pub(super) const TAB_GAP: f32 = 12.0;
/// `padding: 0 26px` around the label.
const TAB_PAD_X: f32 = 26.0;
/// Air between the tab band and the control chips under it.
pub(super) const TAB_BAND_GAP: f32 = 20.0;
/// The control row's own height (the chips' 52).
pub(super) const CHIP_H: f32 = 52.0;
/// **Where the band sits inside the head**: exactly where the chips used to, one `CARD_DY` under
/// the title line — so the head grows by the band (`58 + 20`) and nothing else moves.
pub(super) const TAB_BAND_Y: f32 = crate::ui::consts::TITLE_DY + crate::ui::consts::CARD_DY;
/// …and where the chips sit now: under the tabs.
pub(super) const CHIP_BAND_Y: f32 = TAB_BAND_Y + TAB_H + TAB_BAND_GAP;

impl LibraryScreen {
    /// The band's elements, left to right. See the module doc for the fifth.
    pub(super) fn tab_elems(&self) -> &'static [u32] {
        &[TAB_ALL, TAB_FAVORITES, TAB_COLLECTIONS, TAB_GENRES]
    }

    /// One tab's label. The first tab wears the LIBRARY's name (the comp's `Películas` over
    /// `Películas`), which is also the head's title.
    pub(super) fn tab_label<H: LibraryLike>(&self, elem: u32, cx: &Cx<'_, H>) -> CString {
        let text: &CStr = match elem {
            TAB_FAVORITES => crate::i18n::msg::browse_kind_favorites_c(),
            TAB_COLLECTIONS => crate::i18n::msg::browse_kind_collections_c(),
            // **Plural, like the reference's `Géneros`**: the tab names the BAND (every genre the
            // library carries), while the Filter menu's singular names the one-genre field.
            TAB_GENRES => crate::i18n::msg::browse_library_genres_c(),
            _ => return self.section_title(cx),
        };
        CString::new(text.to_bytes()).unwrap_or_default()
    }

    fn tab_width<H: LibraryLike>(&self, elem: u32, cx: &Cx<'_, H>) -> f32 {
        let label = self.tab_label(elem, cx);
        cx.measure.width(&label, crate::ui::theme::size::CAPTION, false) + 2.0 * TAB_PAD_X
    }

    /// **Is this tab the view the page is showing?** Only the two that ARE listings can be: the
    /// others leave the page (Favoritos) or open a panel over it (Géneros).
    pub(super) fn tab_active<H: LibraryLike>(&self, elem: u32, cx: &Cx<'_, H>) -> bool {
        let listed = H::listing(cx).library_type();
        match elem {
            TAB_COLLECTIONS => listed == crate::browse::LibraryType::Collections,
            TAB_ALL => listed != crate::browse::LibraryType::Collections,
            _ => false,
        }
    }

    /// The tab's frame: the summed widths to its left, on the band's own line.
    pub(super) fn tab_rect<H: LibraryLike>(&self, elem: u32, cx: &Cx<'_, H>, at: At) -> Rect {
        let (layout, scroll) = match at {
            At::Drawn => (&self.layout, self.scroll.pos),
            At::SpringTarget => (&self.target_layout, self.scroll_target),
        };
        // The first tab starts on the page's margin; each one after it is one gap further.
        let mut x = MARGIN_X;
        for &key in self.tab_elems() {
            if key == elem {
                break;
            }
            x += self.tab_width(key, cx) + TAB_GAP;
        }
        Rect::new(x, CONTENT_TOP + layout.grid_block_top() + TAB_BAND_Y - scroll,
            self.tab_width(elem, cx), TAB_H)
    }
}
