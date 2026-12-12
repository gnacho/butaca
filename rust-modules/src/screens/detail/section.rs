//! Section identity versus visual order.
//!
//! Lookups and saved-column memory index by [`SectionId`]. Visual order is a separate list.
//! The compact title no longer has named hide ANCHORS — it fades out as whatever section is first
//! in visual order begins to travel (`super::compact_title_alpha`), so adding a section cannot
//! leave a 72px wordmark drawn over it. A section without a
//! slot cannot be stored by accident: the slot index is this enum's discriminant, and
//! [`crate::metadata::SPOT_SECTION_SLOTS`] is that count.

use crate::metadata::SPOT_SECTION_SLOTS;

pub(crate) const SLOTS: usize = SPOT_SECTION_SLOTS;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub(crate) enum SectionId {
    Hero = 0,
    Season = 1,
    Episode = 2,
    Related = 3,
    Cast = 4,
    /// Guest stars, the row under the cast (the owner's #500 pass). Slot 5 is the number the
    /// retired About footer held; it is reused rather than re-numbered, so `saved_col` and every
    /// saved `Spot` keep their 7-slot layout.
    GuestStars = 5,
    Extras = 6,
    /// "More from season X" — an episode's sibling rail (the owner's #499 pass). Only an episode
    /// detail draws it; a show never has a leaf's season, so the slot never collides with another
    /// section on the same page.
    SeasonRail = 7,
}

const _: () = assert!(SLOTS == (SectionId::SeasonRail as usize) + 1);
/// The hero is slot 0, which is what `DetailScreen::sections` and every `Spot` walk assume.
const _: () = assert!(SectionId::Hero.raw() == 0);

impl SectionId {
    pub(crate) const fn raw(self) -> i32 {
        self as i32
    }

}
