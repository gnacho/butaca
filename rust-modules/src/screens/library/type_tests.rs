use super::*;
use crate::browse::LibraryType;

fn tv_fixture(kind: LibraryType, total: usize) -> Fixture {
    let mut fixture = Fixture::new();
    let sid = crate::registry::ServerId::from_raw(0);
    fixture.listing = fixture.listing.with_library_type(kind).with_total(total);
    fixture.directory = crate::browse::view::DirectorySnapshot::fixture(1, 0, vec![
        crate::browse::view::SectionView { sid: Some(sid), key: 1, kind: SecKind::Show,
            row: crate::browse::SrcRow { section: 0, title: "Television".into(), pinned: true, current: true, ..Default::default() } },
    ]);
    fixture
}

fn tv_page(fixture: &Fixture) -> LibraryScreen {
    let mut page = LibraryScreen::new(ENTRY, InstanceId(19), SecKind::Show);
    page.sync(&fixture.cx(None));
    page
}

/// A movie section listed as its collections: the fixture's Cinema section, 36 slots, the first
/// three of them collection rows.
fn collections_fixture(total: usize) -> Fixture {
    let mut fixture = Fixture::new();
    let sid = crate::registry::ServerId::from_raw(0);
    let rows = (0..total.min(3)).map(|i| crate::catalog::CatalogMovie {
        sid, rk: format!("{}", 50_001 + i), title: format!("Collection {i}"),
        kind: crate::catalog::KIND_COLLECTION, child_count: i as i64 + 1, ..Default::default()
    }).collect();
    fixture.listing = fixture.listing.with_library_type(LibraryType::Collections).with_total(total).with_page(0, rows);
    fixture
}

#[test]
fn every_library_kind_offers_the_type_selector_and_it_opens_its_own_menu() {
    let _guard = crate::testlock::serial();
    let movies = Fixture::new();
    let movie_page = movies.screen();
    assert_eq!(movie_page.toolbar_elems(), [TYPE, SORT, FILTER, ALEATORIO, UNWATCHED],
        "Movies / Collections is a real choice, and the reference's two pills follow the chips");
    assert!(<LibraryScreen as Focusable<HostFixture>>::place(&movie_page, &TYPE, &movies.cx(None), At::Drawn).is_some());
    assert_eq!(movie_page.toolbar_chip(TYPE, &movies.cx(None)).value.to_str().unwrap(), " · Movies");
    let fixture = tv_fixture(LibraryType::Primary, 36);
    let mut page = tv_page(&fixture);
    assert_eq!(page.toolbar_elems(), [TYPE, SORT, FILTER, ALEATORIO, UNWATCHED]);
    let mut right = MARGIN_X;
    for &elem in page.toolbar_elems() {
        let rect = page.toolbar_chip_rect(elem, &fixture.cx(None), At::Drawn);
        assert!(rect.x >= right);
        right = rect.x + rect.w;
    }
    assert!(right < layout::GRID_RIGHT);
    let mut output = Vec::new();
    let mut present = crate::ui::present::Present::new();
    page.activate(TYPE, false, &fixture.cx(Some(page.key(TYPE))),
        &mut Effects::new(&mut output, MachineId::Instance(InstanceId(19)), &mut present));
    assert!(output.iter().any(|effect| matches!(effect.fx,
        Fx::App(AppFx::Library(LibraryReq::Menu { kind: crate::screens::registry::LibraryMenuKind::Type, .. })))));
}

#[test]
fn episode_navigation_and_page_jumps_follow_four_columns() {
    let _guard = crate::testlock::serial();
    let fixture = tv_fixture(LibraryType::Episodes, 36);
    let mut page = tv_page(&fixture);
    page.initial = false;
    assert_eq!(page.layout.cols(), 4);
    let mut engine = FocusEngine::new();
    let first = page.key(page.pair.detail.elems[0]);
    engine.set(OWNER, first, Some(page.pair.groups_config().detail), By::Restore);
    direction(&mut page, &mut engine, &fixture, Dir::Down);
    assert_eq!(page.grid_position(engine.current(OWNER)), Some((1, 0)));
    assert_eq!(engine.current(OWNER).unwrap().elem, page.pair.detail.elems[4]);
    let focused = engine.current(OWNER).unwrap();
    let rect = <LibraryScreen as Focusable<HostFixture>>::place(&page, &focused.elem, &fixture.cx(Some(focused)), At::SpringTarget).unwrap().rect;
    assert!((rect.w / rect.h - 16.0 / 9.0).abs() < 0.01);
    let mut output = Vec::new();
    let mut present = crate::ui::present::Present::new();
    page.command(LibraryCmd::Page(1), &fixture.cx(Some(focused)),
        &mut Effects::new(&mut output, MachineId::Instance(InstanceId(19)), &mut present));
    assert!(output.iter().any(|effect| matches!(&effect.fx,
        Fx::Deliver(_, Delivery::Screen(ScreenEvent::Enter(Enter::Fresh { focus: FocusTarget::Elem(key) })))
            if key.elem == page.pair.detail.elems[12])));
}

#[test]
fn empty_episode_results_keep_type_selector_available() {
    let _guard = crate::testlock::serial();
    let fixture = tv_fixture(LibraryType::Episodes, 0);
    let mut page = tv_page(&fixture);
    page.grid_fade = Xfade::new();
    page.page_fade = Xfade::new();
    page.relayout(None);
    assert_eq!(page.readout, Readout::Empty);
    assert!(page.layout.grid_head);
    assert!(<LibraryScreen as Focusable<HostFixture>>::place(&page, &TYPE, &fixture.cx(None), At::Drawn).is_some());
    assert_eq!(page.toolbar_chip(TYPE, &fixture.cx(None)).value.to_str().unwrap(), " · Episodes");
}

#[test]
fn type_menu_command_preserves_plaintext_alert_control_keys() {
    let _guard = crate::testlock::serial();
    assert_ne!(TYPE, PLAINTEXT_CANCEL);
    assert_ne!(TYPE, PLAINTEXT_CONNECT);
    let fixture = tv_fixture(LibraryType::Primary, 36);
    let mut page = tv_page(&fixture);
    let mut output = Vec::new();
    let mut present = crate::ui::present::Present::new();
    assert_eq!(page.command(LibraryCmd::OpenMenu(crate::screens::registry::LibraryMenuKind::Type),
        &fixture.cx(None),
        &mut Effects::new(&mut output, MachineId::Instance(InstanceId(19)), &mut present)), Handled::Yes);
    assert!(output.iter().any(|effect| matches!(effect.fx,
        Fx::App(AppFx::Library(LibraryReq::Menu { kind: crate::screens::registry::LibraryMenuKind::Type, .. })))));
}

#[test]
fn empty_tv_library_names_the_selected_listing_type() {
    let _guard = crate::testlock::serial();
    for (kind, expected) in [
        (LibraryType::Primary, "No shows in Television"),
        (LibraryType::Seasons, "No seasons in Television"),
        (LibraryType::Episodes, "No episodes in Television"),
    ] {
        let fixture = tv_fixture(kind, 0);
        let mut page = tv_page(&fixture);
        page.wanted_kind = None;
        page.readout = Readout::Empty;
        let (caption, reason) = page.status_text(&fixture.cx(None));
        assert_eq!(caption.to_str().unwrap(), expected);
        assert!(reason.is_none());
    }
}

/// **Collections take no filters.** The listing carries neither the Unwatched nor the Genre
/// filter, so the heading row drops FILTER rather than offering a control that changes nothing,
/// and the TYPE chip names what is listed.
#[test]
fn a_collections_listing_hides_the_filter_control() {
    let _guard = crate::testlock::serial();
    let fixture = collections_fixture(36);
    let page = fixture.screen();
    assert_eq!(page.listed(), LibraryType::Collections);
    assert_eq!(page.toolbar_elems(), [TYPE, SORT, ALEATORIO],
        "a collections listing takes no filters — and Aleatorio is not one");
    assert!(<LibraryScreen as Focusable<HostFixture>>::place(&page, &FILTER, &fixture.cx(None), At::Drawn).is_none());
    assert_eq!(page.toolbar_chip(TYPE, &fixture.cx(None)).value.to_str().unwrap(), " · Collections");
}

/// An empty Collections answer is the ordinary empty read-out, worded for what was asked for, and
/// it keeps the heading row so TYPE can leave it.
#[test]
fn an_empty_collections_listing_says_so_and_keeps_the_type_selector() {
    let _guard = crate::testlock::serial();
    let fixture = collections_fixture(0);
    let mut page = fixture.screen();
    page.grid_fade = Xfade::new();
    page.page_fade = Xfade::new();
    page.relayout(None);
    assert_eq!(page.readout, Readout::Empty);
    assert!(page.layout.grid_head);
    assert!(<LibraryScreen as Focusable<HostFixture>>::place(&page, &TYPE, &fixture.cx(None), At::Drawn).is_some());
    let (caption, reason) = page.status_text(&fixture.cx(None));
    assert_eq!(caption.to_str().unwrap(), "No collections in Cinema");
    assert!(reason.is_none());
}

/// OK on a collection card asks for its page: the request names the row, and the app's shared
/// `activate_card` routes kind 4 to `ContentArg::Collection` (pinned in `app/input.rs`).
#[test]
fn ok_on_a_collection_card_requests_its_page() {
    let _guard = crate::testlock::serial();
    let fixture = collections_fixture(36);
    let mut page = fixture.screen();
    page.initial = false;
    let elem = page.pair.detail.elems[1];
    let mut output = Vec::new();
    let mut present = crate::ui::present::Present::new();
    assert_eq!(page.activate(elem, false, &fixture.cx(Some(page.key(elem))),
        &mut Effects::new(&mut output, MachineId::Instance(InstanceId(19)), &mut present)), Handled::Yes);
    assert!(output.iter().any(|effect| matches!(&effect.fx,
        Fx::App(AppFx::Library(LibraryReq::Detail { rk, .. })) if rk == "50002")),
        "OK on a collection opens it, never plays it");
}

/// The dev/scenario path to a listing type: `SetType` is the menu row's own edit, addressed to the
/// section on the page.
#[test]
fn the_set_type_command_is_the_menu_rows_edit() {
    let _guard = crate::testlock::serial();
    let fixture = Fixture::new();
    let mut page = fixture.screen();
    let mut output = Vec::new();
    let mut present = crate::ui::present::Present::new();
    assert_eq!(page.command(LibraryCmd::SetType(LibraryType::Collections), &fixture.cx(None),
        &mut Effects::new(&mut output, MachineId::Instance(InstanceId(19)), &mut present)), Handled::Yes);
    assert!(matches!(page.pending.grid(), Some((_, GridAction::LibraryType(LibraryType::Collections)))),
        "the command stages the same grid transaction the TYPE menu's row does");
}

/// **An empty answer under shelves stands below its heading, not on a shelf.** The fixed status
/// region sits a third of the way down the panel, which with shelves above the grid is the middle
/// of a shelf: the read-out drew over the posters. The document reserves one grid pitch under the
/// heading row instead, and the read-out stands in it and scrolls with the page.
#[test]
fn an_empty_answer_under_shelves_stands_below_its_heading() {
    let _guard = crate::testlock::serial();
    let mut fixture = Fixture::shelves(&["Recently Added"], 6);
    fixture.listing = fixture.listing.clone().with_library_type(LibraryType::Collections).with_fetch(SecFetch::Ready, 0);
    let mut page = fixture.screen();
    page.grid_fade = Xfade::new();
    page.page_fade = Xfade::new();
    page.relayout(None);
    assert_eq!(page.readout, Readout::Empty);
    assert_eq!(page.shelves.len(), 1);
    let (top, h) = page.layout.empty_band().expect("an empty answer reserves its band");
    assert_eq!(top, page.layout.grid_top(), "directly under the heading row");
    assert!(page.layout.doc_h() >= top + h, "the band is part of the document, so it can scroll into view");
    let frame = page.status_frame();
    let shelf_bottom = page.layout.shelf_y(0, page.scroll.pos) + page.layout.shelf_pitch(0);
    assert!(frame.y >= shelf_bottom, "the read-out ({}) must not overlap the shelf above ({shelf_bottom})", frame.y);
}

// ---- the reference's tab band (`library/tabs.rs`) ----------------------------------------------

/// **The band names the library and the three destinations that exist.** The first tab wears the
/// section's own title (the reference's `Películas` over `Películas`); Sugerencias is deliberately
/// absent until `/Users/{id}/Suggestions` is in the client and the mock (plan phase 3).
#[test]
fn the_tab_band_names_the_library_and_the_destinations_that_exist() {
    let _guard = crate::testlock::serial();
    let fixture = Fixture::new();
    let page = fixture.screen();
    let cx = fixture.cx(None);
    let labels: Vec<String> = page.tab_elems().iter()
        .map(|&elem| page.tab_label(elem, &cx).to_string_lossy().into_owned())
        .collect();
    assert_eq!(labels[0], "Cinema", "the first tab names the library");
    assert_eq!(labels[1], "Favorites");
    assert_eq!(labels[2], "Collections");
    // Plural, like the reference: the tab names the whole band, not one genre.
    assert_eq!(labels[3], "Genres");
    assert_eq!(page.tab_elems().len(), 4, "four tabs until the Suggestions query exists");
}

/// The active tab is the LISTING the page is showing; the two that leave the page never are.
#[test]
fn the_active_tab_is_the_listing_the_page_is_showing() {
    let _guard = crate::testlock::serial();
    let posters = Fixture::new();
    let page = posters.screen();
    assert!(page.tab_active(TAB_ALL, &posters.cx(None)), "posters: the library's own tab");
    assert!(!page.tab_active(TAB_COLLECTIONS, &posters.cx(None)));
    assert!(!page.tab_active(TAB_FAVORITES, &posters.cx(None)));
    assert!(!page.tab_active(TAB_GENRES, &posters.cx(None)));

    let collections = collections_fixture(3);
    let mut page = LibraryScreen::new(ENTRY, InstanceId(19), SecKind::Movie);
    page.sync(&collections.cx(None));
    assert!(page.tab_active(TAB_COLLECTIONS, &collections.cx(None)), "collections marks its own tab");
    assert!(!page.tab_active(TAB_ALL, &collections.cx(None)));
}

/// A tab press asks the loop for its own destination — the same command the TYPE menu delivers.
#[test]
fn a_tab_press_asks_for_its_own_destination() {
    let _guard = crate::testlock::serial();
    let fixture = Fixture::new();
    let mut page = fixture.screen();
    let cx = fixture.cx(None);
    let mut present = crate::ui::present::Present::new();
    let mut out = Vec::new();
    let mut fx = Effects::new(&mut out, crate::ui::machine::MachineId::Instance(InstanceId(19)),
        &mut present);
    let _ = <LibraryScreen as Machine<HostFixture>>::step(&mut page,
        &crate::ui::screen::ScreenEvent::Activate(TAB_COLLECTIONS), &cx, &mut fx);
    let asked = out.iter().any(|stamped| match &stamped.fx {
        Fx::App(AppFx::Library(LibraryReq::Type(kind))) => *kind == LibraryType::Collections,
        _ => false,
    });
    assert!(asked, "Colecciones asks for the Collections listing");
}

/// The band sits where the chips used to, and the chips moved down by exactly the band — the one
/// relationship `GRID_HEAD_H` is built from.
#[test]
fn the_tab_band_sits_between_the_title_and_the_control_chips() {
    let _guard = crate::testlock::serial();
    use crate::screens::library::tabs::{CHIP_BAND_Y, TAB_BAND_GAP, TAB_BAND_Y, TAB_GAP, TAB_H};
    let fixture = Fixture::new();
    let page = fixture.screen();
    let cx = fixture.cx(None);
    let all = page.tab_rect(TAB_ALL, &cx, At::Drawn);
    let favorites = page.tab_rect(TAB_FAVORITES, &cx, At::Drawn);
    assert_eq!(all.h, TAB_H, "the reference's 58px tab");
    assert_eq!(all.x, MARGIN_X, "the band leads from the page's margin");
    assert!((favorites.x - (all.x + all.w + TAB_GAP)).abs() < 0.01, "one gap apart");
    assert_eq!(CHIP_BAND_Y, TAB_BAND_Y + TAB_H + TAB_BAND_GAP);
}

// ---- the reference's Géneros panel (`library/genres.rs`) ---------------------------------------

/// **The panel offers the section's genres, and the listing's own genre is the one filled.**
#[test]
fn the_genre_panel_offers_the_sections_genres_and_marks_the_active_one() {
    let _guard = crate::testlock::serial();
    let mut fixture = Fixture::new();
    let genres = vec![
        crate::browse::GenreEntry { id: "g1".into(), title: "Accion".into() },
        crate::browse::GenreEntry { id: "g2".into(), title: "Animacion".into() },
    ];
    fixture.listing = fixture.listing.with_genres(genres).with_genre(Some("g2"));
    let page = fixture.screen();
    let cx = fixture.cx(None);
    assert!(page.genre_panel_on(&cx), "a filtering listing with genres shows the band");
    assert_eq!(LibraryScreen::genre_elems(&cx), [GENRE_ELEM_BASE, GENRE_ELEM_BASE + 1]);
    assert!(!page.genre_selected(0, &cx));
    assert!(page.genre_selected(1, &cx), "the listing's genre is the filled chip");
    // A collections listing takes no filters, so it has no panel.
    let collections = collections_fixture(3);
    let page = LibraryScreen::new(ENTRY, InstanceId(19), SecKind::Movie);
    assert!(!page.genre_panel_on(&collections.cx(None)));
}

/// **A chip press edits the listing's genre through the store** — and pressing the ACTIVE chip
/// clears it, so the panel is its own way back to the whole library.
#[test]
fn a_genre_chip_press_commits_the_listing_genre() {
    let _guard = crate::testlock::serial();
    let mut fixture = Fixture::new();
    fixture.listing = fixture.listing.with_genres(vec![
        crate::browse::GenreEntry { id: "g1".into(), title: "Accion".into() },
    ]);
    let mut page = fixture.screen();
    let cx = fixture.cx(None);
    let mut present = crate::ui::present::Present::new();
    let mut out = Vec::new();
    let mut fx = Effects::new(&mut out, crate::ui::machine::MachineId::Instance(InstanceId(19)),
        &mut present);
    let _ = <LibraryScreen as Machine<HostFixture>>::step(&mut page,
        &crate::ui::screen::ScreenEvent::Activate(GENRE_ELEM_BASE), &cx, &mut fx);
    let asked = out.iter().any(|stamped| matches!(&stamped.fx,
        Fx::App(AppFx::Store(StoreId::Browse, StoreCmd::Browse(
            crate::stores::browse::BrowseCmd::Addressed {
                work: crate::stores::browse::LibraryWork::Commit {
                    query: Some(crate::stores::browse::QueryEdit::GenreToggle(id)), ..
                }, ..
            }))) if id == "g1"));
    assert!(asked, "a chip asks the store to toggle that genre");
}

/// **The panel WRAPS**, and the head grows by exactly what the wrapped card needs — the reference
/// is a `flex-wrap` field of chips, not one long run off the right edge of the television.
#[test]
fn the_genre_panel_wraps_and_grows_the_head_by_its_own_height() {
    let _guard = crate::testlock::serial();
    let mut fixture = Fixture::new();
    let many: Vec<crate::browse::GenreEntry> = (0..24).map(|i| crate::browse::GenreEntry {
        id: format!("g{i}"), title: format!("Genero numero {i}"),
    }).collect();
    fixture.listing = fixture.listing.with_genres(many);
    let page = fixture.screen();
    let cx = fixture.cx(None);
    let offsets = LibraryScreen::genre_offsets(&cx);
    assert_eq!(offsets.len(), 24);
    assert!(offsets.iter().any(|(_, y, _)| *y > 0.0), "24 chips cannot fit on one line");
    // Every chip stays inside the card's inner width, and each new line starts at the left edge.
    let inner = LibraryScreen::genre_card_w() - 2.0 * super::genres::PANEL_PAD_X;
    for (x, _, w) in &offsets {
        assert!(*x >= 0.0 && x + w <= inner + 0.01, "chip {w} at {x} overflows {inner}");
    }
    let card = LibraryScreen::genre_card_rect(&page, &cx, At::Drawn);
    let mut lines: Vec<f32> = offsets.iter().map(|(_, y, _)| *y).collect();
    lines.dedup();
    let rows = lines.len();
    let expected = 2.0 * super::genres::PANEL_PAD_Y + super::genres::LABEL_H
        + super::genres::LABEL_GAP + rows as f32 * super::genres::CHIP_H
        + (rows as f32 - 1.0) * super::genres::ROW_GAP;
    assert!((card.h - expected).abs() < 0.01, "card {} != {} for {rows} rows", card.h, expected);
    assert_eq!(page.layout.genre_band, super::genres::PANEL_GAP + card.h);
    // The grid starts below the whole card.
    // `grid_top` is document-relative; the card is in page coordinates.
    assert!(CONTENT_TOP + page.layout.grid_top() >= card.y + card.h,
        "the grid starts under the card, not over it");
    // With no genres the band is zero and the grid closes up.
    let plain = Fixture::new().screen();
    assert_eq!(plain.layout.genre_band, 0.0);
}
