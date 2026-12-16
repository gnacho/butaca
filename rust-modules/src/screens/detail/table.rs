//! **The reference's details table**: under the hero, one row per fact whose value is a field of
//! chips — `Géneros`, `Estudios`.
//!
//! It is the FIRST time these values are reachable with the remote. Until now they were drawn
//! inside the identity line as pointer-only stops: registered as hit rects, in no focus group, so a
//! viewer with a D-pad could see the genre chips and never reach one. A row per fact gives each its
//! own group, and a group is what the engine needs to walk them.
//!
//! **Where the third row went.** The reference also prints `Etiquetas`, and this app has no tags on
//! the wire: `Detail` carries `genres` and `studios`, and Jellyfin's `Tags` field is not requested
//! by the detail fetch. A row with nothing in it would be a heading claiming a fact the server never
//! sent, so the table draws the rows it HAS data for and the module doc says why.
use std::ffi::{CStr, CString};
use super::*;

/// `flex: 0 0 160px` — the key column.
pub(super) const KEY_W: f32 = 160.0;
/// `gap: 40px` between the key and its field of chips.
pub(super) const KEY_GAP: f32 = 40.0;
/// `padding: 14px 0` on the reference's row, plus the rule's own weight.
pub(super) const ROW_PAD_Y: f32 = 16.0;
/// A chip's height: the couch floor's 24 (`CAPTION`) with `padding: 8px` above and below.
pub(super) const CHIP_H: f32 = 42.0;
/// `padding: 0 18px` inside a chip.
const CHIP_PAD_X: f32 = 18.0;
/// `gap: 12px` between chips.
pub(super) const CHIP_GAP: f32 = 12.0;
/// `border-radius: 12px` on a chip.
pub(super) const CHIP_RAD: f32 = 12.0;
/// The rule under each row (`border-bottom: 1px solid rgba(255,255,255,0.1)`).
const RULE_W: f32 = 1.0;
/// Air between rows.
pub(super) const ROW_GAP: f32 = 8.0;
/// How many genres the row carries. The chips are ways INTO the catalogue, and the reference's own
/// field is a short one; three names is what a film's first genre line fits without wrapping.
pub(super) const GENRES_MAX: usize = 3;
/// Studios, capped so a co-production list cannot turn the row into a paragraph.
pub(super) const STUDIOS_MAX: usize = 2;
/// **The genre row's focus group.** Only the genres get one: a chip is a focus stop because it
/// GOES somewhere, and a genre goes to the Library filtered by it (`LibraryReq::OpenGenre`). The
/// studios row is information — the app has no studio destination — so it is drawn and not walked,
/// which is the same rule the menu's non-verb rows follow.
pub(super) const GENRES_GROUP: GroupId = GroupId(8);

/// One row of the table: its key, the group its chips walk in, and the chips themselves, already
/// placed. `y` is the row's top in PAGE coordinates (the caller adds the scroll).
pub(super) struct TableRow {
    pub(super) key: &'static CStr,
    pub(super) y: f32,
    pub(super) chips: Vec<Chip>,
    /// The rule under the row.
    pub(super) rule_y: f32,
}

pub(super) struct Chip {
    /// The focus/hit element, for a chip that GOES somewhere. The studios' chips carry `None`:
    /// they are read, not pressed, so they take no stop in any group.
    pub(super) elem: Option<u32>,
    pub(super) label: CString,
    pub(super) rect: Rect,
}

/// The rows this item earns, laid out from `top`. Empty when the item has neither genres nor
/// studios, in which case the table draws nothing and takes no height.
pub(super) fn rows(
    d: &Detail,
    top: f32,
    measure: &dyn crate::ui::machine::Measure,
) -> Vec<TableRow> {
    let mut out = Vec::new();
    let mut y = top;
    let field_x = crate::ui::consts::MARGIN_X + KEY_W + KEY_GAP;
    let field_right = crate::ui::consts::SCR_W - crate::ui::consts::MARGIN_X;
    let mut push = |key: &'static CStr, chips: Vec<(Option<u32>, CString)>, y: &mut f32| {
        if chips.is_empty() {
            return;
        }
        let mut x = field_x;
        let mut placed = Vec::new();
        for (elem, label) in chips {
            let w = measure.width(&label, theme::size::CAPTION, false) + 2.0 * CHIP_PAD_X;
            if x + w > field_right {
                // One line per row: a chip that does not fit is a genre the page does not draw.
                break;
            }
            placed.push(Chip {
                elem,
                rect: Rect::new(x, *y + ROW_PAD_Y, w, CHIP_H),
                label,
            });
            x += w + CHIP_GAP;
        }
        if placed.is_empty() {
            return;
        }
        out.push(TableRow {
            key,
            y: *y,
            chips: placed,
            rule_y: *y + ROW_PAD_Y * 2.0 + CHIP_H,
        });
        *y += ROW_PAD_Y * 2.0 + CHIP_H + RULE_W + ROW_GAP;
    };
    let genres = d
        .genres
        .iter()
        .take(GENRES_MAX)
        .enumerate()
        .filter_map(|(i, genre)| {
            let label = crate::metadata::localized_genre(genre);
            CString::new(label).ok().map(|label| (Some(genre_elem(i)), label))
        })
        .collect::<Vec<_>>();
    push(crate::i18n::msg::browse_library_genres_c(), genres, &mut y);
    let studios = d
        .studios
        .iter()
        .take(STUDIOS_MAX)
        .filter_map(|studio| {
            CString::new(studio.as_str()).ok().map(|label| (None::<u32>, label))
        })
        .collect::<Vec<_>>();
    push(crate::i18n::msg::browse_detail_studios_c(), studios, &mut y);
    out
}

/// The table's whole height, air included: what the hero's chain reserves for it. `0` when the
/// item has no rows, and then nothing moves.
pub(super) fn height(d: &Detail, top: f32, measure: &dyn crate::ui::machine::Measure) -> f32 {
    let rows = rows(d, top, measure);
    rows.last().map_or(0.0, |last| last.rule_y - top + ROW_GAP)
}

/// **The genre row as one rectangle, and how many chips it really holds** — what the row's focus
/// group is made of. The field, not the whole row: the key column is a label, not a control.
///
/// `None` when the first row the table drew is not the genres' (an item with studios and no
/// genres), when the row overflowed into nothing, or when the item carries no genres at all. The
/// count is the chips that were PLACED, which is the count the cursor may walk (`GENRES_MAX` is
/// only the cap: a long genre name can cost the row its last chip) — and it is why the group's
/// `len` and the chips' indices come from one place.
pub(super) fn genre_field(
    d: &Detail,
    top: f32,
    measure: &dyn crate::ui::machine::Measure,
) -> Option<(Rect, usize)> {
    let rows = rows(d, top, measure);
    let row = rows.first()?;
    let first = row.chips.first()?;
    // A studio chip carries no element, and the studios row is the one that must stay unwalked.
    if first.elem.is_none() {
        return None;
    }
    let last = row.chips.last()?;
    let n = row.chips.iter().take_while(|c| c.elem.is_some()).count();
    Some((
        Rect::new(
            first.rect.x,
            first.rect.y,
            last.rect.x + last.rect.w - first.rect.x,
            first.rect.h,
        ),
        n,
    ))
}

/// Paint the table: each key on the page's margin, its chips after it, and the rule under the row.
pub(super) fn draw(
    p: Painter,
    rows: &[TableRow],
    scrolled: f32,
    focus: Option<u32>,
    measure: &dyn crate::ui::machine::Measure,
) {
    for row in rows {
        let key = Rect::new(
            crate::ui::consts::MARGIN_X,
            row.y + ROW_PAD_Y - scrolled,
            KEY_W,
            CHIP_H,
        );
        crate::ui::label::Label::new(row.key.as_ptr(), theme::size::CAPTION, theme::TEXT_SECONDARY)
            .v(crate::ui::label::VAlign::Middle)
            .draw(p, key);
        for chip in &row.chips {
            let base = Rect::new(chip.rect.x, chip.rect.y - scrolled, chip.rect.w, chip.rect.h);
            let focused = chip.elem.is_some_and(|elem| focus == Some(elem));
            // A chip is a LINK, and the reference draws it as a `.cb`: `outline: 3px solid #fff;
            // outline-offset: 3px; transform: scale(1.06)` — the small zoom is the hover effect.
            let r = if focused { base.scaled(theme::DISC_FOCUS_SCALE) } else { base };
            p.rrect(r, CHIP_RAD, CHIP_RAD, theme::CHIP_FILL);
            if focused {
                let out = theme::DISC_FOCUS_OFFSET + theme::DISC_FOCUS_W * 0.5;
                p.rring(
                    r.inset(-out),
                    CHIP_RAD + out,
                    theme::DISC_FOCUS_W,
                    theme::CONTROL_FOCUS_OUTLINE,
                );
            }
            crate::ui::label::Label::new(chip.label.as_ptr(), theme::size::CAPTION, theme::TEXT_PRIMARY)
                .h(crate::ui::label::HAlign::Center)
                .v(crate::ui::label::VAlign::Middle)
                .draw(p, r);
        }
        p.rect(
            Rect::new(
                crate::ui::consts::MARGIN_X,
                row.rule_y - scrolled,
                crate::ui::consts::SCR_W - 2.0 * crate::ui::consts::MARGIN_X,
                RULE_W,
            ),
            0.0,
            theme::HAIRLINE,
            theme::HAIRLINE,
            0.0,
        );
    }
    let _ = measure;
}
