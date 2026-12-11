//! **The bar's random disc.** Litefin puts a die between the pill group and the profile chip;
//! a press opens one title of what is on screen. Three facts are pinned here because they are the
//! three ways this control can be wrong without looking wrong: where it sits, what a press asks
//! for, and that the title it opens is a REAL item of the current server rather than a
//! placeholder — a bar that opens an empty detail page is a bug nobody sees until it is pressed.

use super::test_support::{frame, tick};
use super::*;
use crate::ui::widgets;

/// **The disc is between the pills and the chip**, one control plus the right group's gap from
/// each — the reference's `justify-content: flex-end; gap: 16px`. Written against the published
/// members rather than the constants so a member placed anywhere else fails here.
#[test]
fn the_random_disc_sits_between_the_pills_and_the_chip() {
    let _guard = crate::testlock::serial();
    let mut d = Dispatcher::<AppHost>::new();
    let mut rig = Bridge::for_test(|| 0);
    rig.stores.hubs.seed_grid_for_test(1, 4);
    frame(&mut d, &mut rig, AppArg::Home, tick(0), vec![]);
    let mut members = Vec::new();
    rig.chrome.members(0, None, rig.strip.scroll_pos(), &mut members);
    let elem = crate::ui::dispatch::STRIP_BASE + 9;
    let random = members.iter().find(|m| m.elem == elem)
        .copied().expect("the random disc is published");
    let chip = members.iter().find(|m| m.elem == crate::ui::dispatch::STRIP_BASE + 4)
        .copied().expect("the profile chip is published");
    assert_eq!(random.target.h, widgets::CHIP_D, "one control height, like the rest of the group");
    assert_eq!(random.target.w, widgets::CHIP_D);
    assert!(random.target.x < chip.target.x, "the disc is left of the chip");
    assert!((chip.target.x - (random.target.x + random.target.w) - widgets::CLOCK_GAP).abs() < 0.01,
        "and exactly one gap away, not merely somewhere to its left: random x {} w {}, chip x {}",
        random.target.x, random.target.w, chip.target.x);
}

/// A press on the disc becomes a request, from a top page and from a bar-wearing surface alike.
#[test]
fn a_press_on_the_disc_asks_the_loop_for_a_random_title() {
    let elem = crate::ui::dispatch::STRIP_BASE + 9;
    assert_eq!(crate::screens::registry::chrome_element_request(elem),
        Some(crate::screens::registry::LoopReq::ChromeRandom),
        "Detail and Settings answer the disc with the loop request");
}

/// **The draw answers with a card the catalog actually holds.** Two bridges over the same seeded
/// catalog and different clocks must both land on real rows — the seed is the only difference, and
/// the point of the control is that two presses need not open the same film.
#[test]
fn the_draw_returns_a_real_card_of_the_catalog() {
    let _guard = crate::testlock::serial();
    let mut picked = Vec::new();
    for now in [|| 0u64, || 1u64, || 2u64, || 3u64] {
        let mut d = Dispatcher::<AppHost>::new();
        let mut rig = Bridge::for_test(now);
        rig.stores.hubs.seed_grid_for_test(2, 4);
        frame(&mut d, &mut rig, AppArg::Home, tick(0), vec![]);
        let (sid, rk) = rig.random_title(false).expect("a seeded catalog answers the disc");
        let found = rig.hubs.view().find(sid, &rk);
        assert!(found.is_some(), "({sid:?}, {rk}) is in the retained publication");
        picked.push(rk);
    }
    assert!(picked.iter().collect::<std::collections::HashSet<_>>().len() > 1,
        "four different clocks must not all open the same film: {picked:?}");
}

/// An empty catalog draws nothing rather than a page for a title that does not exist.
#[test]
fn an_empty_catalog_opens_nothing() {
    let _guard = crate::testlock::serial();
    let mut d = Dispatcher::<AppHost>::new();
    let mut rig = Bridge::for_test(|| 0);
    frame(&mut d, &mut rig, AppArg::Home, tick(0), vec![]);
    assert_eq!(rig.random_title(false), None);
    assert_eq!(rig.random_title(true), None);
}

/// **On the Library the pool is the listing being browsed**, which is what "the active library"
/// means there: the section's own rows, not the Home shelves.
#[test]
fn the_library_listing_is_the_pool_when_it_is_what_the_viewer_sees() {
    let _guard = crate::testlock::serial();
    let mut d = Dispatcher::<AppHost>::new();
    let mut rig = Bridge::for_test(|| 0);
    rig.stores.hubs.seed_grid_for_test(2, 4);
    rig.stores.browse.borrow_mut().seed_registered_table_for_test([
        crate::registry::ServerId::from_raw(1), crate::registry::ServerId::from_raw(2),
    ]);
    rig.refresh_browse_directory();
    rig.browse_run(crate::stores::browse::BrowseCmd::SetCur(0));
    rig.stores.browse.borrow_mut().seed_items_for_test(24);
    frame(&mut d, &mut rig, AppArg::Library, tick(0), vec![]);
    let total = rig.listing.view().total();
    assert!(total > 0, "premise: the Library publishes a listing");
    let (sid, rk) = rig.random_title(true).expect("the session's own listing answers the disc");
    let listed = (0..total as usize)
        .any(|i| rig.listing.view().item(i).is_some_and(|item| item.sid == sid && item.rk == rk));
    assert!(listed, "({sid:?}, {rk}) is one of the browsed section's rows");
}
