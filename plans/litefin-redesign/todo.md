---
type: planning
entity: todo
plan: "litefin-redesign"
updated: "2026-12-07"
---

# Todo: litefin-redesign

> Tracking [litefin-redesign](plan.md)

## Active Phase: 2 - Home

### Phase Context

- **Scope**: [Phase 2](phases/phase-2.md)
- **Latest Handover**: `/tmp/opencode/handoff-2026-12-06-litefin.md`
- **Relevant Docs**: `docs/DESIGN.md`, `rust-modules/src/ui/CLAUDE.md`,
  `rust-modules/src/screens/CLAUDE.md`

### Pending

- [ ] Library: the row's RIGHT edge no longer exits to the A–Z rail (it grew by two pills, and the
      row's own edge is a Stop); the rail is reached from the grid. Decide whether the rail wants
      its own declared door from the control row before the A–Z phase lands
- [ ] **The A–Z band is still the vertical rail at the right edge**, not the reference's horizontal
      band under the Géneros card: the rail is this screen's `MasterDetail` MASTER (a `MasterSide::
      Right` pane, with its own scroll/fade/overflow). Turning it into a horizontal band means adding
      a `Top` side to the shared master_detail engine (and its SHAPE) or taking the rail out of that
      model; decide before spending the work, and note that the letters themselves (Ñ and `#`
      included) already work
- [ ] Library: the reference's tab band carries FIVE tabs; four are in (`Películas`/`Favoritos`/
      `Colecciones`/`Género`) and **Sugerencias waits for `/Users/{id}/Suggestions`** in the client
      and the mock - a dead tab is worse than a missing one
- [ ] Hero copy: the reference sets the meta row at 24; the app keeps its own rung for the two
      text runs and the shared chip for the other three
- [ ] Hero title: the reference sets it as 64px tracked text; the app keeps the server's clearlogo
      at the compact rung (recorded deviation, see the phase brief)
- [ ] "Mis medios": the reference draws FOUR cards; a server that names two libraries gets two.
      The row is built from the directory, one card per DESTINATION (library kind) - see the
      completed line below for what is in
- [ ] The section headings ("Mis medios", "Continuar viendo") still sit on the 96px content margin
      while their frames are on 72, so they read 24px indented against the comp's shared edge. The
      owner's split keeps TEXT at 96, so this is the price, not a bug to fix by moving them

- [ ] **Series detail** (`reference/project/Serie.dc.html`), a structural change and not a skin.
      What the reference draws, measured against today:
      - Header: poster 300x450 (ours is 440x660 for both kinds), title 72, meta
        `2021-2024 · 3 temporadas · TV-14 · 4K · HDR10 · Drama · Misterio`. We already print
        `year · N capítulos · N temporadas · rating`; the year RANGE needs an end year the wire does
        not carry (`Detail` has one `year`).
      - The primary control reads `Continuar T2:E3`. Ours is a capsule that says the elapsed minutes
        for a film and nothing for a show, and its WIDTH is measured from that same string
        (`hero::hero_widths` takes `resume_ms`), so naming the episode means threading the label (or
        the Detail) through `hero_widths` and its six call sites, plus a new message.
      - **The block is two columns**: a 320px sticky column of season cards (name plus
        `N capítulos · M vistos`, the active one filled with the accent) BESIDE a vertical list of
        episodes (320x180 still, `n. title`, an `EN CURSO` pill, meta, synopsis, a play chevron).
        This app's sections are a VERTICAL flow (`build_layout` stacks Season then Episodes), so the
        pair needs that flow to grow a side-by-side block: `section_top`, `block_h`, the section gaps
        and the spot memory all read it today.
      - Today: seasons are a horizontal `TabStrip` (`season.rs`, `StripLay`) and episodes a
        horizontal strip of 420x236 stills with a caption row (`episodes.rs`, `strip_x`/`still_rect`
        and two `Row`s). Both get REPLACED, not retuned.
      - Order: (1) the side-by-side block in the layout with today's strip and grid inside it, so
        the flow change lands alone and gated; (2) the season column; (3) the episode list. Each with
        its own capture, `make check` and `make check-replay`.

- [ ] **Player (`reference/project/Reproductor.dc.html`)**, measured against `ui/player_hud.rs` today:
      - Top row: DONE. Back disc at the top-LEFT (`back_disc_rect()`, `MARGIN_X`/`MARGIN_Y`, 64) —
        its pointer stop moved with it (`back_control_stop_at`) — the title as `Name (year)` at 36
        right of it, and the wall clock at 28 on the right from `ui::fmt::wall_clock`. The kicker
        keeps its line above the title for an episode.
      - Transport row: DONE (widths 76/108/76/76/76 + 72px tools, cluster at `SB_X` because the
        5% overscan frame is 96, not the mock's 56/64 — recorded deviation). What landed:
        `Icon::SeekBack/SeekForward/ChapterBack/ChapterNext` (four new assets, the "no rewind
        button" rule reversed where it was written), `DiscAction::{SeekBack,SeekForward,
        PrevChapter,NextChapter}`, `disc_rect(idx, next)` as the one geometry, `tool_count`,
        `chapter_target` (pure, tested), the two catalog keys in es/en/be, and the seek dispatch
        through `player::request_seek` + `scrub_clamp_target`. `Stop` and `Next` stay as tool
        discs so no capability was lost. The title block moved to the TOP (36px) with a 220px top
        ramp, because a bottom-left title and a bottom-left transport cannot coexist.
        STILL OWED: back disc at the top LEFT, the wall clock at the top right, and the year in
        the title (`Name (year)`).
      - The reference's own numbers, for the record, LEFT-aligned at x 56, over a 360px bottom gradient: rewind-10 (76), play
        (108, accent disc), forward-10 (76), previous chapter (76), next chapter (76), then
        `Termina a las HH:MM` (26) and the chapter name (24), a spacer, and four tool discs (72) on
        the right. Today the row is 64px discs pinned to the RIGHT edge (`CTRL_Y = SCR_H - 288`,
        `CTRL_RIGHT = SCR_W - MARGIN_X`) with no times and no chapter discs.
        **What this row needs, in order, so it is not re-derived:**
        1. Four marks that do not exist: rewind-10, forward-10, previous chapter, next chapter.
           `ui/icons.rs` has `Rewind`/`FastForward` as a double triangle and the design system
           FORBIDS them as buttons ("there is no rewind BUTTON in this app", written where they are
           declared). The reference draws a circular arrow with a 10 and a bar+triangle pair for the
           chapters, so the marks are new `path` data, and the rule must be reversed with its
           reason the way the rail's "no marks" call was.
        2. `DiscAction` gains `SeekBack10`, `SeekFwd10`, `PrevChapter`, `NextChapter`, and the row
           table grows to 9 items (10 with next episode). `Stop` and `Next` have nowhere in the
           reference: keep them as tool discs at the right (`Next`, `Stop`, `Subtitles`, `Audio`,
           `More`) so no capability is lost, and record that deviation.
        3. `btn_x`/`disc_hit_rect`/`icon_hit`/`item_rect` must move to one `disc_rect(idx, next)`
           that knows a per-action WIDTH (76 / 108 / 72) and a shared vertical centre, because the
           row is no longer uniform. `CTRL_RIGHT`, `CTRL_ROW_W` and the menus that align to them do
           not move: the tool cluster keeps that edge.
        4. `app/playback.rs` dispatches the four new actions through `crate::player::request_seek`
           (10s each way, clamped to `[0, duration]`, and the chapter index from
           `playing_chapters()` + the playhead via `marker_at`-style lookup).
        5. Two new catalog keys (`widgets.player.ends_at`, `widgets.player.chapter_now`) in es/en/be,
           and the two texts are drawn between the transport cluster and the tools, never focusable.
        6. Vertical placement stays where it is: the reference stacks transport over progress and
           nothing else, but the app keeps its Info/Capítulos tabs under the bar, so `SB_Y` and
           `BTN_Y` do not move (recorded deviation).
      - Progress row UNDER the transport: DONE. Elapsed (26, 110 wide) at the left, the bar (8
        tall, radius 4) with ACCENT progress, chapter TICKS (3x20, white 70%) at every chapter start
        (`chapter_tick_x`, first chapter skipped) and a 28px white KNOB at the playhead, then the
        duration (26, 110, right). `SB_BAR_X`/`sb_w()` leave room for the two clocks and the grab
        band and `scrub_frac_x` moved with them. The old remaining-time label and its collision
        guard are gone. NOTE the chapter ticks reverse the old "the rail carries NO marks" call,
        on the reference's own authority (the reason is written where that call lived).
      - The scrubber's grab band (`SCRUB_BAND`, `SCRUB_HOT`) and `sb_fraction` are computed from
        `SB_X`/`sb_w()`, so narrowing the bar for the two clocks moves the hit math with it.
      - Skip pill (right 64, bottom 300, 72 tall) and the up-next card (right 64, bottom 300, 520
        wide, 20 pad, accent border, 200x112 still) already exist as `skip_pill`/`up_next`.

### In Progress

- None

### Completed

- [x] **The Detail has no bar**: its own back disc at the header's corner (the reference's 64px
      circle, drawn by the page and turned into a real Back group by the dispatcher, so it is both
      walkable and clickable) and **the clock**, which is the APP's: a new `Chrome::Clock` gives a
      page the clock and nothing else, drawn by the bridge's own `localtime_r` at the reference's
      28px near-white (at the bar's 17px `--muted` it vanished into the poster). The dispatcher now
      draws chrome for any argument that asks for one, not only for the bar. The strip's links are
      gone: UP from the hero has nothing to reach and BACK is the way out. `Settings` keeps its bar
      <!-- completed: 2026-12-08 -->
- [x] Capture: `evidence/phase-4-barless-header.png` <!-- completed: 2026-12-08 -->

- [x] **The details table**: the reference's key-plus-chips rows under the hero (`screens/detail/
      table.rs`), a 160px key at the page margin and a field of 24px chips after it, with the rule
      under each row. The genres left the identity line for it. The genre range moved from `0x2000`
      to 1792, because anything at or above `FIRST_ITEM_ELEM` is read as a PROJECTED key and
      resolved to nothing, and with it the chips now PLACE and can be pressed with the pointer. The
      studios row is drawn and not walked: the app has no studio destination, so a stop there would
      be a control that does nothing. New message `browse.detail.studios`, and `theme::CHIP_FILL`
      <!-- completed: 2026-12-07 -->
- [x] **The replay tool now knows how to adopt an input-only divergence** (`tools/butaca-rec`,
      `tests/test_harness.py`): a resolution that moved with a control is adoptable when `diverged`,
      `present_diffs`, `land_diffs`, `result_diffs` and `effect_diffs` are all 0, with the written
      reason stored and `first_frame: null` in the record. 352 harness tests green. It is what makes
      a moved control on a screen whose canon carries no focus adoptable at all <!-- completed: 2026-12-07 -->
- [x] Capture: `evidence/phase-4-details-table.png` <!-- completed: 2026-12-07 -->

- [x] **Phase 4, the Detail frame**: the reference's poster (440x660, gap 64), the copy column solved
      from it (1224 wide), and the reference's ORDER — title, meta, rating row, **the action row,
      then the prose**. The actions used to sit under the cast line at the far right of the column;
      they now hang under the rating line, left-aligned with the title they act on. `HeroChain::foot`
      is the hero's own foot (poster, prose or cast line, whichever is lowest) and the below-hero
      flow anchors there. Deliberate deviations kept: the cast line stays in the hero (it is the only
      place a director is named), the title keeps the 72 rung (the ladder has no 80) and the page
      margin stays 96 <!-- completed: 2026-12-07 -->
- [x] Capture: `evidence/phase-4-detail-frame.png` <!-- completed: 2026-12-07 -->

- [x] **Every card is named, always** (the owner's call on 2026-12-07): `card_row::LABEL_BAND_COLLAPSED`
      is now the whole block, so the band no longer travels, `BAND_OPEN` is 0 and `band_reveal`
      answers 1 at every expansion. Every row of Home, the Library grid, Search and Detail reserves
      its title + caption line whether or not the cursor is on it, which is what the reference
      draws. The travel machinery stays because it is one expression every screen reads
      <!-- completed: 2026-12-07 -->
- [x] Capture: `evidence/phase-2-shelf-captions.png` <!-- completed: 2026-12-07 -->
- [x] `make check` EXIT 0: 4006 lib, 4047 hostsim, 102 storage. `make check-replay` needed
      `tests/replay_fixtures.py --fill` first (drawing every caption measures strings the recordings
      never learned) and then a re-record of all three fixtures: their initial hashes had moved, so
      `tools/butaca-rec rerecord` accepted them without a judgement call. **3 fixtures / 6 replays /
      0 failures, all `verdict=SAME`** <!-- completed: 2026-12-07 -->

- [x] **The six-column grid and the watched disc**: the Library's lattice is now the reference's
      (`cols()` is 6, and the card's width is what the band leaves after the shared 36 gap, so the
      last column's right edge IS the content edge and a poster keeps its 2:3). The `300x450`
      five-column grid was the older lattice, and it left a column's width unused. A watched poster
      wears the reference's accent disc (`widgets::draw_watched_disc`, 40px, dark tick, top-right),
      decided by `poster_mark` so a show three episodes in still wears nothing
      <!-- completed: 2026-12-07 -->
- [x] Capture: `evidence/phase-3-six-column-grid.png` <!-- completed: 2026-12-07 -->

- [x] **The Géneros panel**: the reference's card (fill .05, 1px hairline, radius 20, padding 24/32)
      with a caps label over a wrapped field of stadium chips 56 high - a chip fills with the accent
      while its genre is on, and a focus ring rather than a fill keeps that state readable under the
      cursor. Fed by the list the store publishes; **the genre filter is now a SET** (the browse
      state's `genre_filter`, `QueryEdit::GenreToggle`), and the wire joins it into Jellyfin's
      comma-separated `GenreIds`, so the panel is genuinely combinable. The Filter menu stays the
      one-genre radio (choosing a row replaces the set) and its value line shows the whole set.
      New message `browse.library.genres` (plural) for the tab and the panel's label
      <!-- completed: 2026-12-07 -->
- [x] `make check` EXIT 0: 4006 lib, 4047 hostsim, 102 storage; `make check-replay` 3 fixtures /
      6 replays / 0 failures after `tools/butaca-rec rerecord` of all three (the `LibraryLayout`
      SHAPE gained `genre_band:f32`, so the old artifacts could not be loaded) <!-- completed: 2026-12-07 -->
- [x] Capture: `evidence/phase-3-genres-panel.png` <!-- completed: 2026-12-07 -->

- [x] **The Library's control row** under the band: the reference's `13 de 16` count (`loaded of
      matching`, from the listing itself), the two verb pills `Aleatorio` (one title of this
      listing, seeded by the frame's ms, opening its Detail) and `Solo no vistas` (the listing's
      own filter flipped through `LibraryWork::Commit`, and the pill states itself when ON), in the
      same focus row as the chips. New message `browse.library.random` in the three catalogs <!-- completed: 2026-12-07 -->
- [x] `make check` EXIT 0: 4002 lib, 4043 hostsim, 102 storage; `make check-replay` 3 fixtures /
      6 replays / 0 failures, all `verdict=SAME` <!-- completed: 2026-12-07 -->
- [x] Capture: `evidence/phase-3-control-row.png` <!-- completed: 2026-12-07 -->

- [x] **The Library's tab band**: `screens/library/tabs.rs` (58px tabs, `gap` 12, radius 16 via
      `TabPill::selected`, `padding 0 26`), `GRID_HEAD_H` + 78, its own focus row with
      `STRIP.Down → band → chips → grid`, and activation: Películas → `LibraryType::Primary`,
      Colecciones → `LibraryType::Collections` (only where the section offers it), Favoritos →
      `LibraryReq::Tab`, Género → the genre panel. `LibraryReq::Type` is the new request the loop
      turns into the same `LibraryCmd::SetType` the TYPE menu delivers <!-- completed: 2026-12-07 -->
- [x] `make check` EXIT 0: 4002 lib, 4043 hostsim, 102 storage; `make check-replay` 3 fixtures /
      6 replays / 0 failures, all `verdict=SAME` (the Library is not on a fixture's route, so no
      re-record was needed) <!-- completed: 2026-12-07 -->
- [x] Capture: `evidence/phase-3-tab-band.png` <!-- completed: 2026-12-07 -->

- [x] **The frame on the reference's 72px margin, the text on the safe 96** (`consts::MARGIN_ART_X`):
      the hero card (and its 80px copy inset → x 152), the `Mis medios` row and every shelf's cards
      moved; headings, captions and controls keep `MARGIN_X`, and `card_row::place_label` floors a
      label block at the safe line whatever its card's margin is. The split is the OWNER's decision
      (2026-12-07) because `MARGIN_X` is LG's 5% overscan evidence - a page-wide 72 would put text
      24px inside the zone the 90→96 fix was made to leave, and `docs/lg-self-checklist.md` would
      have been declaring a guarantee it no longer kept <!-- completed: 2026-12-07 -->
- [x] `make check` EXIT 0 after the margin: 3998 lib, 4039 hostsim, 102 storage; `make check-replay`
      3 fixtures / 6 replays / 0 failures, all `verdict=SAME` (all three re-recorded) <!-- completed: 2026-12-07 -->
- [x] Capture: `evidence/phase-2-page-margin.png` <!-- completed: 2026-12-07 -->
- [x] **The shelves are the reference's cards**: `RowStyle::HOME_CONTINUE` (400x225, radius 14,
      gap 36) for "Continuar viendo" with its own bar - 8px, ACCENT, NO track, exactly the comp's
      `width: {{pct}}` div - and `RowStyle::HOME_POSTER` (240x360, radius 14, gap 32) for the rest.
      Each row takes its own slot (`slot_fixed`/`shelf_top`), so the short deck leaves no hole, and
      every shelf starts at its band's top. The deck draws `Art::Still` (its own 16:9 picture) <!-- completed: 2026-12-07 -->
- [x] **A bar key carried onto a page without the bar is repaired before the press**
      (`Dispatch::repair_owner_focus`), which is what let fixture 12 be re-recorded at all: it
      refused every attempt with `impossible focus resolution`. Host test:
      `a_strip_key_carried_onto_a_page_without_the_bar_is_repaired`; the repair touches ONLY the
      bar's namespace, so a page's own mid-landing spot key is untouched (three detail/BACK tests
      proved that the first, broader version was wrong) <!-- completed: 2026-12-07 -->
- [x] `make check` EXIT 0: 3998 lib, 4039 hostsim, 102 storage. `make check-replay`: 3 fixtures /
      6 replays / 0 failures, all `verdict=SAME` <!-- completed: 2026-12-07 -->
- [x] Capture: `evidence/phase-2-shelves.png` <!-- completed: 2026-12-07 -->
- [x] Hero as the reference's inset CARD: 1776x470 at (72, 152), radius 22, the art cropped inside a
      4px accent ring, the billboard's wedge clipped to the plate, the dots inside its bottom right,
      `PEEK_Y` moved so the first section starts under the card, and headings drawn at rest <!-- completed: 2026-12-07 -->
- [x] Hero actions: the accent primary pill (64 high) that turns white under focus, and the 64px
      info disc under a 2px white .25 rim; the bare chevron mark retired with the comp <!-- completed: 2026-12-07 -->
- [x] The blurb capped at the reference's 1180 and the card's own ramp expressed against its foot <!-- completed: 2026-12-07 -->
- [x] `make check` EXIT 0 after the card: 3993 lib, 4034 hostsim, 102 storage <!-- completed: 2026-12-07 -->
- [x] `make check` EXIT 0 after "Mis medios": 3996 lib, 4037 hostsim, 102 storage <!-- completed: 2026-12-07 -->
- [x] `make check-replay` 3 fixtures / 6 replays / 0 failures, every mode `verdict=SAME`, through
      the headless wrapper and with the shape bumped by the new row state <!-- completed: 2026-12-07 -->
- [x] `tools/butaca-rec` counts every printed input divergence, not only those naming a
      resolution (the harness test's third case) <!-- completed: 2026-12-07 -->
- [x] **The meta row as the reference draws it**: `CatalogMovie` carries the item's `genres` and
      the selected file's `width`/`height` (from `MediaSources`, `Genres` added to the listing's
      `Fields`), and the hero draws year and runtime as text plus three chips - age rating, quality
      (`ui::fmt::resolution`, the picker's own vocabulary) and the genres joined. Optional on the
      wire and OMITTED when empty, so an older recording still re-encodes canonically <!-- completed: 2026-12-07 -->
- [x] `make check` EXIT 0 after the chips: 3997 lib, 4038 hostsim, 102 storage. `make check-replay`
      3 fixtures / 6 replays / 0 failures, every mode `verdict=SAME` (all three re-recorded: the
      row's new fields move the recording's INITIAL) <!-- completed: 2026-12-07 -->
- [x] "Mis medios": a 40/600 heading and the reference's four-column grid of 16:9 cards (radius 14,
      a two-stop wash keyed on the library KIND, a centred 40/600 label and a 24/500 caption), built
      from the retained directory one card per destination, with its own focus group (`Library(0)`
      in `Located`), the 4px accent focus ring at 4px offset, `HomeReq::Tab` on OK, and links
      hero → row → first shelf. Driven on the simulator: DOWN focused the first card, RIGHT the
      second, OK opened the Series library <!-- completed: 2026-12-07 -->
- [x] `tools/sim-headless.sh`: `xvfb-run` alone was NOT enough - SDL preferred the session's
      Wayland socket and opened a real window that stole focus. The wrapper unsets it and forces
      SDL's X11 driver; every simulator job goes through it, and the log's `video driver: x11` is
      the proof it landed in the virtual display <!-- completed: 2026-12-07 -->
- [x] The row is part of the page's HEAD: it fades with the hero and stops being a focus stop once
      the grid owns the panel, and `PEEK_Y` is now DERIVED from its foot <!-- completed: 2026-12-07 -->

- [x] Version the Litefin reference in `plans/litefin-redesign/reference/` <!-- completed: 2026-12-06 -->
- [x] Render the nine pages at 1920x1080 with sample data <!-- completed: 2026-12-06 -->
- [x] Confirm the scope decisions with the owner (accent, navigation, plan replacement) <!-- completed: 2026-12-06 -->
- [x] Rewrite issue #449 against the new reference <!-- completed: 2026-12-06 -->
- [x] Cut the five Poppins faces plus the prescaled subtitle cut (`tools/cut-poppins.py`) <!-- completed: 2026-12-06 -->
- [x] Point every `FontRole` at Poppins and ship the cuts in `APP_FILES` <!-- completed: 2026-12-06 -->
- [x] Bar geometry to Litefin: 112 / 72 / 60 / track 6 / gap 6 / radius 16 / 24px labels / 26px icons <!-- completed: 2026-12-06 -->
- [x] Centre the pill group and move the profile, gear and clock to the right group <!-- completed: 2026-12-06 -->
- [x] Rewrite the bar's geometry pin and the chip test; 13 strip tests green <!-- completed: 2026-12-06 -->
- [x] Flat bar material: the track never takes glass again, with the reason in `tab_glass_on` <!-- completed: 2026-12-06 -->
- [x] Poppins metrics: `kern` pins rewritten (no pairs), pill face moved to Poppins 500 <!-- completed: 2026-12-06 -->
- [x] Retire the server badge the mockup does not draw, with its `STRIP_BASE + 8` stop <!-- completed: 2026-12-06 -->
- [x] Wordmark on the left, decoded once from `pkg/butaca-name.png` at 40 high <!-- completed: 2026-12-06 -->
- [x] Active tab in the accent; the focus capsule stays white so the two states differ <!-- completed: 2026-12-06 -->
- [x] Every destination carries a mark AND its word; a marked pill is glyph + 12px air + label <!-- completed: 2026-12-06 -->
- [x] The random disc: `dice.svg`, `RANDOM_FRAME` at x 1546, focus, dispatch from every bar-wearing
      screen, and `Bridge::random_title` picking a real card (listing on the Library, catalog
      elsewhere). Driven on the simulator: UP onto the strip, RIGHT to the disc, OK opened a real
      series' detail page <!-- completed: 2026-12-07 -->
- [x] Both bar discs share the reference's `rgba(255,255,255,.08)` ground; the violet plate was a
      colour story the comp does not tell <!-- completed: 2026-12-07 -->
- [x] `make check` EXIT 0: 3993 lib, 4034 hostsim, 102 storage, lint and the C gates <!-- completed: 2026-12-07 -->
- [x] Re-recorded and rebaselined `12-filmography-detail-return` and `6-settings-family`, which
      the redrawn bar moves (state-only divergence, `divergence.json` carries the reason) <!-- completed: 2026-12-07 -->
- [x] `tools/butaca-rec rebaseline --adopt-inputs`: the record a shared-control redesign needs, bound
      to the replay's own `input diverge` lines (one per counted difference), a written `--reason`,
      and still refused for any result or effect divergence <!-- completed: 2026-12-07 -->
- [x] `1-boot-home-chip-grid` re-recorded and rebaselined with that record: the same UP press seats
      on Inicio instead of Peliculas because the pills moved, with everything else unchanged <!-- completed: 2026-12-07 -->
- [x] `make check-replay`: 3 fixtures, 6 replays, 0 failures, every mode `verdict=SAME` <!-- completed: 2026-12-07 -->
- [x] Captures: `evidence/phase-1-bar-progress.png`, `phase-1-bar-wordmark.png`,
      `phase-1-bar-random-disc.png`, `phase-1-bar-final.png` <!-- completed: 2026-12-07 -->

- **Buscar's two-column layout needs an ASYMMETRIC shelf viewport, and the shared one is
  symmetric.** `ui/card_row.rs:321` sizes a row's viewport as `SCR_W - 2 * margin_x`, so a row can
  only be centred; the reference puts the results column between x 656 (600-wide aside + 56) and
  the right margin, which no `margin_x` can express. What the screen needs, in order:
  1. A per-style viewport: `RowStyle::viewport_w: f32` (0 = the symmetric default), read by the two
     places `vw` is computed (`card_row.rs:321` and `:352`). This is the ONLY shared-engine change;
     Home/Library keep 0 and their current behaviour.
  2. `screens/search/layout.rs`: `ASIDE_W = 600`, `MAIN_X = 656`, `MAIN_W = SCR_W - MAIN_X - 72`,
     `FIELD` at (72, `TOP_BAR_H + 32`, 488, 76), `CONTENT_TOP` = the aside's RECENTES top,
     `RESULTS_TOP` = the main column's summary line, `top()`/`reveal()` from `RESULTS_TOP`,
     `recent()` at `FIELD.x`, and `style()` setting `margin_x: MAIN_X` + `viewport_w: MAIN_W`.
  3. `screens/search/render.rs`: the group headings and tiles move from `MARGIN_X` to `MAIN_X`, the
     RECENTES label and chips to `FIELD.x`; the summary line (`{n} resultados para «q» en todas las
     bibliotecas`, 26px secondary) is new and needs one catalog key in es/en/be — `browse.search.count`
     already gives the count, no new plural rule.
  4. NOT an in-app keyboard: **the owner's decision of 2026-12-08 is "system keyboard always"**, so
     the reference's 36-key grid is deliberately not implemented and the aside holds the field and
     the recents only. `Delivery::Keyboard { up }` (the platform IME) stays the only text entry.
  5. Rejected along the way: keeping the shelves full-width and only moving the field into a 600
     column (that loses the two-column structure the reference draws), and faking the left edge with
     `margin_x` (the viewport would still be symmetric).

- **Ajustes (`reference/project/Ajustes.dc.html`) — the owner's decision of 2026-12-08 is the FULL
  screen, themes included.** Facts measured before starting:
  - `locales/en/settings.json` holds 389 keys and **none** about theme/accent/appearance; the accent
    is `theme::ACCENT` / `theme::CHROME_ACCENT`, both compile-time constants (`ui/theme.rs:316` and
    `:391`), so the mock's six accent discs and four theme cards are new FUNCTIONALITY, not layout.
  - The reference is a 460px rail of seven sections (Cuenta, Apariencia, Pantalla de inicio,
    Reproducción, Subtítulos, Servidor, Acerca de) plus a panel; today's page is a two-column table
    of groups on one screen (`screens/settings/page.rs`), with no rail and no sections model.
  - Order that keeps every step shippable: (1) the `Appearance { theme, accent }` setting persisted
    like every other preference, with `theme::accent()` returning today's violet when unset and
    `make check-replay` proving `SAME` — no pixels move; (2) the four backgrounds as theme tokens
    behind the same setting, again with the default identical to today; (3) the rail + sections
    model over the EXISTING settings rows; (4) the theme cards, accent discs and segmented/toggle
    controls drawn from the mock, wired to (1) and (2).
  - Not to be confused with the Library's A-Z rail: this one is a section list, not a `MasterDetail`
    pane, so it needs no `MasterSide::Top`.

- **Ajustes step 3, DECIDED (2026-12-09): the rail is a focus group with the table shifted, not
  a section→panel model.** Evidence behind the call:
  - `screens/settings/page.rs:1041` delegates `groups`/`place`/`neighbour` to the page's `Table`
    (`InnerHost`), and `page.rs:283` takes ALL page geometry from `RouteLayout::settings()`
    (`ui/route_screen.rs:799`: content = `(56, 230, 1808, 770)`). A section→panel model would
    replace that one table with seven screens' worth of state, pickers and anchoring
    (`picker_frame` hangs off `layout().content`).
  - The reference itself tolerates empty sections ("Esta sección no se ha maquetado en el mockup"),
    so a rail whose five un-modelled sections are honest empty states is faithful, while the three
    the app HAS (Servidores, Reproducción, Audio) keep every row reachable.
  - What it costs: `content.x` moves 460 + 72 and `content.w` shrinks to the right margin; a new
    `GroupId` for the seven rail stops in `groups()`/`place()`; OK or RIGHT on a rail stop focuses
    that section's first row in the existing table; the seven section labels need catalog keys (the
    page has only three today: `settings.servers_group`, `settings.playback_section`,
    `settings.audio_title`).
  - The rail's labels go at `MARGIN_X` (not the reference's 72) for the same 5% overscan reason the
    Buscar field did — `ui::consts`' safe-area audit is what catches it.

- **Ajustes step 3, AS BUILT (2026-12-09): four sections, not the reference's seven.** Supersedes the
  "five un-modelled sections are honest empty states" line above, which was the wrong call once the
  page's real content was read closely:
  - The rail lists the sections this page HAS, in the reference's own look (460px panel, 72px
    plates, 8px apart): **Cuenta** (the server account: current, add, disconnect), **Reproducción**
    (the transport knobs), **Pantalla de inicio** (show recently added, whose own detail line says
    it leads the Home screen) and **Subtítulos** (three subtitle rows). **Home comes AFTER Playback
    here, and that is not the reference's order**: moving that switch out of the playback block is
    what carved its section, and the flat row index is part of the recorded anchor's state hash.
    Re-ordering it needs a re-recording, the same one step 4 needs for its new rows (see Blocked).
    `Apariencia` arrives with step 4, where the theme cards and accent discs it names exist;
    `Servidor` is `Cuenta` in this app (the account IS the server), and `Acerca de` lives in the
    account menu. A stop a viewer can press and get nothing from would be worse than a shorter rail.
  - **The rail carries no state**: the stop it lights is derived from the table's own selection
    (`RootPage::row_groups`), and a stop's job is to move the cursor to that section's first row
    (OK and RIGHT), while LEFT out of a row comes back to its section and LEFT on the rail still
    leaves the page. `State::write` is untouched, which is what keeps the recorded settings anchor's
    state hashes valid.
  - **The rows went to ONE column.** Two columns in a 1268px pane elide the server line and the
    Home-screen line in English (`387px in a 380px column`, `511px in a 469px column`), and a
    settings row that ends in an ellipsis on the television is the one thing the fit tests exist to
    forbid. The reference's `main` is one column of groups anyway.
  - `RouteLayout::settings()` now gives `content = (556, 230, 1268, 770)`: the rail's 460 plus
    `MARGIN_X`, with the same margin on the right. Rail plates start at `MARGIN_ART_X` (72) and their
    LABELS at `MARGIN_X` (96), so every read run keeps the 5% overscan clearance while the panel
    still reaches the frame's own edge.
  - Four catalog keys (`settings.rail.*`) in es/en/be, which are at once the rail's labels and the
    table's section headers: one string, two places, so they cannot drift.
  - Tests: the rail's group and plates, the arrows' walk and their ends, OK/RIGHT seating the
    section's first row, and LEFT returning to the section (all in `settings/page.rs`'s module).
  - **The first cut filed rows into buckets by the enum's VARIANT ORDER while drawing sections in
    `Group::ALL`'s order**, so the playback section was drawn with the Home row on top and the
    recorded anchor diverged on 527 frames while every unit test stayed green (they only counted
    rows). `index()` now answers from `ALL`, which is the one list the rail, the sections and the
    flat walk all read. `make check-replay` is what caught it, and it is the reason the anchor is
    re-graded on every PR that touches this page.

### The recipe to re-record a Settings anchor (step 4 and the rail's order)

`tests/record_fixture.py` is the working driver: it reads the committed fixture for its world and
its flow, boots the simulator in the recorder's controlled mode against `tests/mock_jf.py`, drives
the recorded presses through the remote FIFO and leaves a recording that passes
`tools/butaca-rec check`. `python3 tests/record_fixture.py --fixture 6-settings-family` for this
one. What it never does is decide: after reading the divergence, the replacement is
`tools/butaca-rec rebaseline <dir> 6-settings-family --log <events.log> --reason <token>` (an anchor
needs the record and the written reason), or `rerecord` when the state SHAPE moved. Both preserve
the anchor flag. So step 4's new rows and the rail's reference order are a re-record, not a
blocker: the flow is unchanged, only what it draws.

### Blocked

- **The genre row of the details table is reachable with the remote, and NOT the way it reads**
  (2026-12-13, #445). The row is a focus group: UP from the first shelf lands on it and LEFT/RIGHT
  walk the chips, which is what makes them reachable with a D-pad at all. It is deliberately NOT in
  the DOWN walk (`groups` marks it `AxisMask::HORIZONTAL`), so DOWN off the action row still goes
  straight to the shelves, as the reference's page and its recording have it.
  What is still missing is the natural order - DOWN through the table, one extra move on the way to
  the shelves - because that shifts every press of `12-filmography-detail-return`, and re-recording
  it is refused: measured 2026-12-07 and again 2026-12-13, the shifted flow's single OK lands on a
  control the controlled recorder will not run (`ContentReq::Play` then, the Library's genre filter
  now). The tool HAS an input-only adoption path (see Completed), so the missing piece is a
  recording of the new flow, not a permission: a BACK-only walk, or a controlled `ContentReq::Play`
  so a flow may legitimately end on a film. When that lands, drop the `HORIZONTAL` mask, delete the
  UP step in `DetailScreen::neighbour` and let the arrows walk the page in the order it is drawn.

## Changelog

### 2026-12-07

- Phase 4 opened: the Detail frame (poster 440x660, actions above the prose, `HeroChain::foot`) and
  the details table with its genre row reachable. `make check` 4008/4049/102 green; the replay gate
  is red on one fixture, see Blocked.

- Phase 1 closed except `1-boot-home-chip-grid`, blocked on the replay tool's missing input
  adoption path.
- Phase 2 opened on the hero card.

### 2026-12-06

- Plan and reference created.
- Phase 1: Poppins, bar geometry, flat material, wordmark, accent selection, mark+word pills, the
  random disc and both discs' ground are in and gated.
