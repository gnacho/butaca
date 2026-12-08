//! **The reference's Géneros panel**: a card under the control row carrying a `GÉNEROS` label
//! over a wrapped field of stadium chips, each filled with the accent while its genre is on.
//!
//! Fed by the list the store publishes for the section (`LibraryWork::Genres`, surfaced as
//! `ListingView::genres`), and wired to the SET of genres the query holds (`QueryEdit::GenreToggle`
//! into the browse state's `genre_filter`), so the panel and the grid cannot disagree.
//!
//! **The set is real, not a skin.** The reference lets several genres be on at once; the browse
//! state holds `Vec<Arc<GenreEntry>>` and the wire joins it into Jellyfin's comma-separated
//! `GenreIds`. A single-value state behind a multi-select UI would have been the lie.
use super::*;

/// Air between the control row and the panel's card (the reference's column gap).
pub(super) const PANEL_GAP: f32 = 24.0;
/// `padding: 24px 32px` inside the card.
pub(super) const PANEL_PAD_X: f32 = 32.0;
pub(super) const PANEL_PAD_Y: f32 = 24.0;
/// The label's line box, and the air under it before the chips.
pub(super) const LABEL_H: f32 = 30.0;
pub(super) const LABEL_GAP: f32 = 16.0;
/// `height: 52px` in the reference; 56 here so the label keeps the couch floor's 24 (`CAPTION`)
/// with the same air above and below it.
pub(super) const CHIP_H: f32 = 56.0;
/// `gap: 12px`, between chips and (the reference wraps) between their rows.
pub(super) const CHIP_GAP: f32 = 12.0;
pub(super) const ROW_GAP: f32 = 12.0;
/// `border-radius: 20px` on the card.
pub(super) const PANEL_RADIUS: f32 = 20.0;

impl LibraryScreen {
    /// The section's genres, in the store's order — empty until they have landed.
    pub(super) fn genre_entries<'a, H: LibraryLike>(cx: &Cx<'a, H>)
        -> &'a [crate::browse::GenreEntry] {
        H::listing(cx).genres()
    }

    /// The panel is on screen while the listing takes filters (a collections listing takes none)
    /// and the section has genres to offer.
    pub(super) fn genre_panel_on<H: LibraryLike>(&self, cx: &Cx<'_, H>) -> bool {
        self.listed.filters() && !Self::genre_entries(cx).is_empty()
    }

    /// **Is the panel drawn, and does it therefore hold focus stops?** It lives INSIDE the head
    /// band, so it shares the head's own condition: a page with no grid head (an empty listing that
    /// has nothing to filter) has no panel either.
    pub(super) fn genre_panel_drawn<H: LibraryLike>(&self, cx: &Cx<'_, H>) -> bool {
        self.layout.grid_head && self.genre_panel_on(cx)
    }

    /// A chip's element. A range of its own, far below every other stop on this screen (the grid's
    /// `0x2300_0000` space, the rail's, the libraries'), so no other stop can collide with it.
    pub(super) fn genre_elem(index: usize) -> u32 {
        GENRE_ELEM_BASE + index as u32
    }

    /// The chip an element names, if it names one. **Bounded**: every other stop lives ABOVE this
    /// range, so a bare subtraction would read all of them as a genre.
    pub(super) fn genre_at(elem: u32) -> Option<usize> {
        elem.checked_sub(GENRE_ELEM_BASE)
            .filter(|index| *index < GENRE_ELEM_CAP as u32)
            .map(|index| index as usize)
    }

    pub(super) fn genre_elems<H: LibraryLike>(cx: &Cx<'_, H>) -> Vec<u32> {
        (0..Self::genre_entries(cx).len()).map(Self::genre_elem).collect()
    }

    fn genre_width<H: LibraryLike>(title: &str, cx: &Cx<'_, H>) -> f32 {
        cx.measure.width_str(title, crate::ui::theme::size::CAPTION, false) + 2.0 * GENRE_CHIP_PAD
    }

    /// The card's outer frame width: the page's content column.
    pub(super) fn genre_card_w() -> f32 {
        layout::GRID_RIGHT - MARGIN_X
    }

    /// The width a chip's row has to fill inside the card's padding.
    fn genre_inner_w() -> f32 {
        Self::genre_card_w() - 2.0 * PANEL_PAD_X
    }

    /// Where each chip sits, RELATIVE to the card's inner origin — the one wrap the draw, the focus
    /// geometry and the card's height all read, so they cannot disagree about it.
    pub(super) fn genre_offsets<H: LibraryLike>(cx: &Cx<'_, H>) -> Vec<(f32, f32, f32)> {
        let inner = Self::genre_inner_w();
        let mut out = Vec::with_capacity(Self::genre_entries(cx).len());
        let (mut x, mut y) = (0.0f32, 0.0f32);
        for genre in Self::genre_entries(cx) {
            let w = Self::genre_width(&genre.title, cx);
            if x > 0.0 && x + w > inner {
                x = 0.0;
                y += CHIP_H + ROW_GAP;
            }
            out.push((x, y, w));
            x += w + CHIP_GAP;
        }
        out
    }

    /// **The card's own height**, which is what the head grows by when the panel is on screen.
    pub(super) fn genre_card_h<H: LibraryLike>(cx: &Cx<'_, H>) -> f32 {
        let offsets = Self::genre_offsets(cx);
        let Some(last) = offsets.last() else { return 0.0 };
        PANEL_PAD_Y * 2.0 + LABEL_H + LABEL_GAP + last.1 + CHIP_H
    }

    /// The panel's band inside the head: the card plus the air above it. `0` = no panel, and then
    /// the grid closes up to the control row.
    pub(super) fn genre_band<H: LibraryLike>(&self, cx: &Cx<'_, H>) -> f32 {
        if self.genre_panel_on(cx) { PANEL_GAP + Self::genre_card_h(cx) } else { 0.0 }
    }

    /// The card's top edge, in page coordinates — the control row's own line plus the air.
    fn genre_card_top<H: LibraryLike>(&self, _cx: &Cx<'_, H>, at: At) -> f32 {
        let (layout, scroll) = match at {
            At::Drawn => (&self.layout, self.scroll.pos),
            At::SpringTarget => (&self.target_layout, self.scroll_target),
        };
        CONTENT_TOP + layout.grid_block_top() + super::tabs::CHIP_BAND_Y
            + super::tabs::CHIP_H + PANEL_GAP - scroll
    }

    pub(super) fn genre_card_rect<H: LibraryLike>(&self, cx: &Cx<'_, H>, at: At) -> Rect {
        Rect::new(MARGIN_X, self.genre_card_top(cx, at), Self::genre_card_w(),
            Self::genre_card_h(cx))
    }

    /// The chip's frame: after the ones the wrap put on its line.
    pub(super) fn genre_rect<H: LibraryLike>(&self, index: usize, cx: &Cx<'_, H>, at: At) -> Rect {
        let Some((x, y, w)) = Self::genre_offsets(cx).get(index).copied() else {
            return Rect::new(0.0, 0.0, 0.0, CHIP_H);
        };
        Rect::new(MARGIN_X + PANEL_PAD_X + x,
            self.genre_card_top(cx, at) + PANEL_PAD_Y + LABEL_H + LABEL_GAP + y, w, CHIP_H)
    }

    /// Is this chip's genre one the listing is filtered by? A set, so several can be on.
    pub(super) fn genre_selected<H: LibraryLike>(&self, index: usize, cx: &Cx<'_, H>) -> bool {
        let Some(genre) = Self::genre_entries(cx).get(index) else { return false };
        H::listing(cx).genres_on().iter().any(|on| on.id == genre.id)
    }

}

/// `padding: 0 22px` inside a chip.
const GENRE_CHIP_PAD: f32 = 22.0;
