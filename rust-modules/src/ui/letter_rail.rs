// SPDX-License-Identifier: AGPL-3.0-or-later
//! **The A-Z rail's shared face**: its geometry, its letters and the way one is drawn. The Library
//! grid's rail ([`crate::screens::library`]) scrolls and reads the server's letter table; the
//! listing pages (Suggestions, Favorites, a genre, the genre shelves) place a [`LetterRail`], which
//! reads the titles the page already holds.

use crate::ui::consts::{MARGIN_X, MARGIN_Y, SCR_H};
use crate::ui::label::{HAlign, Label};
use crate::ui::machine::{EntryId, FocusKey, GroupId, Host};
use crate::ui::poster_grid::{BAND_W, RAIL_AIR, RAIL_TRACK_W};
use crate::ui::screen::{Activate, AxisMask, Dir, DrawFrame, EdgeRule, ElemKind, GroupKind, GroupSpec, Hover,
    Placed, Seat, Step, Stop};
use crate::ui::{theme, Painter, Rect};

/// The rail's slot height. 27 letters (#, A-Z) at this pitch are 810 px, which fits the band the
/// rail is given on a 1080 screen with no scroll and no fade (owner, 2026-12-15: the whole A-Z has
/// to fit vertically).
pub(crate) const RAIL_PITCH: f32 = 30.0;
pub(crate) const RAIL_CAP_PAD: f32 = 10.0;
/// The letters the rail always shows, in order — the reference's rail without its Ñ (the server
/// folds Ñ and N into one run, so a separate Ñ would be a second N).
pub(crate) const RAIL_ALPHABET: [&str; 27] = [
    "#", "A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M",
    "N", "O", "P", "Q", "R", "S", "T", "U", "V", "W", "X", "Y", "Z",
];
pub(crate) const LETTERS: usize = RAIL_ALPHABET.len();

/// The engine elements of a [`LetterRail`]'s letters: under every page's own card range.
const ELEM_BASE: u32 = 0x400;
pub(crate) const GROUP: GroupId = GroupId(40);

/// A rail of `n` letters hung from `top`: `(top, centre x, visible height, scroll range)`. Its track
/// starts one [`RAIL_AIR`] past the poster band and ends on the safe frame.
pub(crate) fn rail_geom(n: usize, top: f32) -> (f32, f32, f32, f32) {
    let visible = ((SCR_H - MARGIN_Y - top - RAIL_CAP_PAD) / RAIL_PITCH).floor().max(1.0);
    let height = visible.min(n as f32) * RAIL_PITCH;
    let cx = MARGIN_X + BAND_W + RAIL_AIR + RAIL_TRACK_W * 0.5;
    (top, cx, height, (n as f32 * RAIL_PITCH - height).max(0.0))
}

/// One letter in its slot: the focus disc under it when the cursor is there.
pub(crate) fn draw_letter(p: Painter, slot: Rect, label: &std::ffi::CStr, focused: bool, current: bool) {
    let ink = if focused {
        // The focus disc follows the slot: at the rail's 30px pitch a 38px disc would
        // spill over its neighbours.
        let r = (RAIL_PITCH - 2.0) * 0.5;
        let disc = Rect::new(slot.cx() - r, slot.cy() - r, r * 2.0, r * 2.0);
        p.rect(disc, r, theme::focus_plate(), theme::focus_plate(), 0.0);
        p.rring(disc, r, theme::FOCUS_RIM_W, theme::focus_rim());
        theme::TEXT_PRIMARY
    } else if current { theme::TEXT_PRIMARY } else { theme::TEXT_SECONDARY };
    Label::new(label.as_ptr(), theme::size::CAPTION, ink).bold().h(HAlign::Center).draw(p, slot);
}

/// The rail slot a title files under, the way the server sorts it: a leading English article does
/// not count, and accents fold.
fn letter_index(title: &str) -> usize {
    match crate::jellyfin::rail_label(sort_title(title)) {
        c @ 'A'..='Z' => 1 + (c as usize - 'A' as usize),
        _ => 0,
    }
}

/// `title` without the article the server drops from its sort key.
fn sort_title(title: &str) -> &str {
    let title = title.trim_start_matches(|c: char| !c.is_alphanumeric());
    ["the ", "an ", "a "].iter()
        .find_map(|a| title.get(..a.len()).filter(|t| t.eq_ignore_ascii_case(a)).map(|_| &title[a.len()..]))
        .unwrap_or(title)
}

/// The key that puts a list with no order of its own in the rail's.
pub(crate) fn sort_key(title: &str) -> (usize, String) {
    (letter_index(title), sort_title(title).to_lowercase())
}

/// Where a letter leads in a list that may still have pages to load.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Jump {
    To(usize),
    /// The letter is past the rows loaded so far.
    Load,
    Nowhere,
}

/// The letters of one list in title order, by the row each starts at.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct LetterRail {
    starts: [Option<usize>; LETTERS],
    letters: Vec<u8>,
}

impl LetterRail {
    pub(crate) fn read<'a>(&mut self, titles: impl Iterator<Item = &'a str>) {
        self.starts = [None; LETTERS];
        self.letters.clear();
        for (row, title) in titles.enumerate() {
            let letter = letter_index(title);
            self.starts[letter].get_or_insert(row);
            self.letters.push(letter as u8);
        }
    }

    pub(crate) fn clear(&mut self) { *self = Self::default(); }
    pub(crate) fn shown(&self) -> bool { !self.letters.is_empty() }

    /// The letter `row` files under.
    pub(crate) fn letter_of(&self, row: usize) -> usize {
        self.letters.get(row).copied().unwrap_or(0) as usize
    }

    /// The first row at or after `letter`: an empty letter leads to the next one that has titles.
    pub(crate) fn jump(&self, letter: usize, more: bool) -> Jump {
        match self.starts.iter().skip(letter).flatten().next() {
            Some(row) => Jump::To(*row),
            None if more => Jump::Load,
            None => Jump::Nowhere,
        }
    }

    pub(crate) fn elem(letter: usize) -> u32 { ELEM_BASE + letter as u32 }

    /// The letter an element names, when this list shows a rail.
    pub(crate) fn letter_at(&self, elem: u32) -> Option<usize> {
        elem.checked_sub(ELEM_BASE).map(|i| i as usize).filter(|i| *i < LETTERS && self.shown())
    }

    fn slot(top: f32, letter: usize) -> Rect {
        let (y, cx, _, _) = rail_geom(LETTERS, top);
        Rect::new(cx - RAIL_TRACK_W * 0.5, y + letter as f32 * RAIL_PITCH, RAIL_TRACK_W, RAIL_PITCH)
    }

    fn band(top: f32) -> Rect {
        let first = Self::slot(top, 0);
        Rect::new(first.x, first.y, first.w, LETTERS as f32 * RAIL_PITCH)
    }

    pub(crate) fn group_spec(top: f32) -> GroupSpec {
        GroupSpec { id: GROUP, kind: GroupKind::Column, seat: Seat::Nearest, reachable: AxisMask::HORIZONTAL,
            edge: [EdgeRule::Stop, EdgeRule::Stop, EdgeRule::Geometric, EdgeRule::Stop],
            extent: Self::band(top), len: LETTERS, elem: ElemKind::Bare }
    }

    pub(crate) fn place(top: f32, letter: usize) -> Placed {
        let rect = Self::slot(top, letter);
        Placed { rect, rest_rect: rect, clip: Rect::FULL, index: Some(letter as u32) }
    }

    pub(crate) fn neighbour(entry: EntryId, letter: usize, dir: Dir) -> Step<u32> {
        let next = match dir {
            Dir::Up => letter.checked_sub(1),
            Dir::Down => Some(letter + 1).filter(|n| *n < LETTERS),
            _ => None,
        };
        next.map_or(Step::Edge, |n| Step::Move(FocusKey { entry, elem: Self::elem(n) }))
    }

    /// Draw the rail and publish its stops. `row` is where the page stands, for the lit letter.
    /// Drawn after the page's cards, so a letter over one wins the pointer. `over_art`: the page's
    /// cards run under the track, which then needs a darker ground to stay readable.
    pub(crate) fn draw<H: Host<Elem = u32>>(&self, f: &mut DrawFrame<'_, '_, H>, entry: EntryId, top: f32,
        row: usize, over_art: bool) {
        if !self.shown() { return; }
        let p = f.painter.alpha(f.page_alpha);
        let band = Self::band(top);
        let track = Rect::new(band.x, band.y - RAIL_CAP_PAD, band.w, band.h + 2.0 * RAIL_CAP_PAD);
        let (head, foot) = if over_art { (0.72, 0.80) } else { (0.30, 0.40) };
        p.rect_sheened(track, RAIL_TRACK_W * 0.5, theme::scrim_black(head), theme::scrim_black(foot));
        let current = self.letter_of(row);
        for (letter, label) in RAIL_ALPHABET.iter().enumerate() {
            let slot = Self::slot(top, letter);
            let key = FocusKey { entry, elem: Self::elem(letter) };
            let label = std::ffi::CString::new(*label).unwrap_or_default();
            draw_letter(p, slot, &label, f.focus.current == Some(key), current == letter);
            f.stop(f.painter, Stop { key, rect: slot, rest_rect: slot, clip: Rect::FULL,
                hover: Hover::Focus, activate: Activate::Direct });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rail(titles: &[&str]) -> LetterRail {
        let mut rail = LetterRail::default();
        rail.read(titles.iter().copied());
        rail
    }

    #[test]
    fn titles_file_under_the_letter_the_server_sorts_them_by() {
        for (title, letter) in [("Alien", "A"), ("The Matrix", "M"), ("A todo gas", "T"), ("Ágora", "A"),
            ("¡Átame!", "A"), ("2001", "#"), ("", "#"), ("Them", "T"), ("Ñu", "N")] {
            assert_eq!(RAIL_ALPHABET[letter_index(title)], letter, "{title:?}");
        }
    }

    #[test]
    fn an_empty_letter_leads_to_the_next_one_and_a_letter_past_the_page_loads() {
        let rail = rail(&["2001", "Alien", "Aliens", "Drive"]);
        assert_eq!(rail.jump(0, true), Jump::To(0));
        assert_eq!(rail.jump(1, true), Jump::To(1));
        assert_eq!(rail.jump(2, true), Jump::To(3), "B has no titles, D does");
        assert_eq!(rail.jump(5, true), Jump::Load);
        assert_eq!(rail.jump(5, false), Jump::Nowhere);
        assert_eq!(rail.letter_of(2), 1);
    }

    #[test]
    fn a_list_with_no_rows_shows_no_rail() {
        let rail = rail(&[]);
        assert!(!rail.shown());
        assert_eq!(rail.letter_at(LetterRail::elem(3)), None);
    }

    #[test]
    fn the_whole_alphabet_fits_under_every_page_head() {
        for top in [crate::ui::consts::GRID_TOP_Y, 200.0] {
            let (y, _, h, over) = rail_geom(LETTERS, top);
            assert_eq!(over, 0.0, "no letter is cut at {top}");
            assert!(y + h + RAIL_CAP_PAD <= SCR_H - MARGIN_Y + 0.01);
        }
    }
}
