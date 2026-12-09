//! The owned playlists page: a read-only list of the account's playlists, and — once one is
//! opened — its rows. Two internal views over one store read: OK on a playlist shows its entries,
//! BACK returns to the list, OK on an entry plays it (through `PlaylistsReq`, since a row carries
//! no play fields). The store owns resolution; this screen owns only presentation and the
//! playlist-id → element registry that lets Back restore the exact card.

use std::ffi::CString;

use crate::jellyfin::playlists::{Playlist, PlaylistEntry};
use crate::playlists::PlaylistsStatus;
use crate::screens::registry::{AppFx, CardKeys, ContentArg, ContentReq, PlaylistsArg, PlaylistsLike, PlaylistsReq};
use crate::stores::{StoreCmd, StoreId};
use crate::stores::playlists::PlaylistsCmd;
use crate::ui::card_row::TileLabel;
use crate::ui::consts::*;
use crate::ui::label::{Label, VAlign};
use crate::ui::machine::{Canon, Cx, Effects, EntryId, GroupId, Handled, InputEvent, InputKind, Key,
    LogicalState, Machine};
use crate::ui::present::{PresentEvent, Provenance};
use crate::ui::screen::{Activate, At, AxisMask, Dir, DrawFrame, EdgeRule, ElemKind,
    FocusSource, Focusable, GroupKind, GroupSpec, HitSource, Hover, Placed, RenderStrategy, Screen,
    ScreenEvent, Seat, Step, Stop};
use crate::ui::table::{Row, Section, TableView};
use crate::ui::theme;
use crate::ui::widgets::{Art, StatusKind, StatusOverlay};
use crate::ui::{Env, Painter, Rect, Spring};

const HEADER_ELEM: u32 = 0;
const FIRST_CARD_ELEM: u32 = 0x1000;
const GRID_GROUP: GroupId = GroupId(0);
const ENTRIES_GROUP: GroupId = GroupId(1);

// ── Geometry: the list and the entries page share the page's head (a DISPLAY title), and put
// their content under it. The page is a content page, so it reads inside the same 96 on every side.

const CONTENT_TOP: f32 = MARGIN_X;
/// The first row's poster top: under the page title.
const GRID_TOP: f32 = 200.0;
/// The entries list's top: under the page title (the playlist's name).
const ENTRIES_TOP: f32 = 200.0;
const ART_RES: (std::os::raw::c_int, std::os::raw::c_int) = crate::ui::widgets::POSTER_RES;
/// The read-outs' region, where the grid or the list would be, its copy centred in it.
const STATUS_FRAME: Rect = Rect { x: MARGIN_X, y: 200.0, w: SCR_W - 2.0 * MARGIN_X, h: SCR_H - 200.0 - MARGIN_Y };

/// Which of the page's two views is up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page { List, Entries }

pub(crate) const SHAPE: &'static str = "PlaylistsScreen{entry:u32,page:u32,next_card_elem:u32,card_keys:[{sid:u32,rk:String,elem:u32}],open:Option<(id:String,name:String)>,scroll:{pos:f32,vel:f32,target:f32},table:TableViewMotion}";

pub(crate) struct PlaylistsScreen {
    entry: EntryId,
    page: Page,
    /// `cards[i]` is the element of the synced playlist `items[i]`, interned by id so Back restores
    /// the exact card. Derived, not logical state.
    cards: CardKeys,
    elems: Vec<u32>,
    /// The playlist whose entries are open (id, name) — the entries page's section header.
    open: Option<(String, String)>,
    /// The entries page's table, rebuilt by [`Self::sync`] when the entries land.
    table: TableView,
    /// The list's scroll and caption bands, exactly as the Collection page drives them.
    scroll: Spring,
    scroll_target: f32,
    bands: crate::ui::poster_grid::GridBands,
    /// A deep link (`arg.playlist`) not yet spent: open this playlist once the list lands.
    pending_open: Option<String>,
    teardown_closed: bool,
    /// `(list_len, entries_len)` the last sync saw — derived, not logical state.
    synced: Option<(usize, usize)>,
}

impl LogicalState for PlaylistsScreen {
    fn write(&self, c: &mut Canon) {
        c.u32(self.entry.0).u32(self.page as u32);
        c.u32(self.cards.next).seq(self.cards.len());
        for key in &self.cards.keys { c.u32(key.sid.raw() as u32).str(&key.rk).u32(key.elem); }
        c.option(self.open.as_ref(), |c, (id, name)| { c.str(id).str(name); });
        c.f32(self.scroll.pos).f32(self.scroll.vel).f32(self.scroll_target);
        self.table.write_motion(c);
    }
    fn probe(&self, out: &mut String) {
        out.push_str(&format!("playlists page={:?} playlists={} open={}",
            self.page, self.cards.len(), self.open.is_some()));
    }
}

impl PlaylistsScreen {
    pub(crate) fn new(entry: EntryId, arg: PlaylistsArg) -> Self {
        Self {
            entry,
            pending_open: arg.playlist.clone(),
            page: Page::List,
            cards: CardKeys::new(FIRST_CARD_ELEM),
            elems: Vec::new(),
            open: None,
            table: TableView::new(),
            scroll: Spring::default(),
            scroll_target: 0.0,
            bands: crate::ui::poster_grid::GridBands::new(),
            teardown_closed: false,
            synced: None,
        }
    }

    fn sid() -> crate::registry::ServerId {
        crate::jellyfin::SERVER_ID
    }

    fn request_open<H: PlaylistsLike>(&self, fx: &mut Effects<'_, H>) {
        fx.push(crate::ui::machine::Fx::App(AppFx::Store(
            StoreId::Playlists,
            StoreCmd::Playlists(PlaylistsCmd::Open { sid: Self::sid() }),
        )));
    }

    fn request_playlist<H: PlaylistsLike>(&self, id: &str, name: &str, fx: &mut Effects<'_, H>) {
        fx.push(crate::ui::machine::Fx::App(AppFx::Store(
            StoreId::Playlists,
            StoreCmd::Playlists(PlaylistsCmd::OpenPlaylist { id: id.to_string(), name: name.to_string() }),
        )));
    }

    /// Rebuild the derived projections (elements, labels, the entries table) from the store view.
    fn sync<H: PlaylistsLike>(&mut self, cx: &Cx<'_, H>) {
        let Some(view) = H::playlists(cx).current().filter(|p| p.sid == Self::sid()) else { return };
        self.synced = Some((view.playlists.len(), view.entries.len()));
        self.elems = self.cards.intern_all(
            view.playlists.iter().map(|p| (Self::sid(), p.id.as_str())), "playlists");
        // Rebuild the entries table whenever the entries (or the open playlist's name) move.
        if self.page == Page::Entries {
            let header = self.open.as_ref().map(|(_, name)| name.as_str()).unwrap_or("");
            let section = view.entries.iter().fold(
                Section::new(header),
                |section, entry| section.row(Row::new(entry.line.clone()).detail(Self::entry_detail(entry))),
            );
            self.table.set_sections(vec![section], self.table.sel, false);
        }
    }

    fn entry_detail(entry: &PlaylistEntry) -> String {
        match (entry.year, entry.runtime_ms) {
            (Some(year), Some(ms)) => format!("{} · {}", year, crate::ui::fmt::dur_short(ms)),
            (Some(year), None) => year.to_string(),
            (None, Some(ms)) => crate::ui::fmt::dur_short(ms),
            (None, None) => String::new(),
        }
    }

    fn list_status<'a>(view: Option<&'a crate::playlists::Playlists>) -> PlaylistsStatus {
        view.map(|p| p.status).unwrap_or(PlaylistsStatus::Loading)
    }

    fn entries_status<'a>(view: Option<&'a crate::playlists::Playlists>) -> PlaylistsStatus {
        view.map(|p| p.entries_status).unwrap_or(PlaylistsStatus::Loading)
    }

    /// The page title: "Playlists" on the list, the playlist's name on the entries page.
    fn title(&self) -> CString {
        let text = match self.page {
            Page::List => crate::i18n::msg::browse_playlists_title().to_string(),
            Page::Entries => self.open.as_ref()
                .map(|(_, name)| name.as_str())
                .unwrap_or("")
                .to_string(),
        };
        CString::new(text).unwrap_or_default()
    }

    fn card_rect(&self, index: usize, focused: bool, press: f32) -> Rect {
        let scale = if focused { crate::ui::poster_grid::STYLE.focus_scale * if press > 0.0 { press } else { 1.0 } } else { 1.0 };
        self.cell(index).scaled(scale)
    }

    fn cell(&self, index: usize) -> Rect {
        crate::ui::poster_grid::cell(index, GRID_TOP, self.scroll.pos, &self.bands.geometry())
    }

    fn card_at(&self, index: usize) -> Option<u32> {
        self.elems.get(index).copied()
    }

    fn index_of(&self, elem: u32) -> Option<usize> {
        self.elems.iter().position(|&e| e == elem)
    }

    fn entry_index(&self, elem: u32) -> Option<usize> {
        let index = elem as usize;
        (index < self.table.n_rows() as usize).then_some(index)
    }

    fn playlists_len<'a>(view: Option<&'a crate::playlists::Playlists>) -> usize {
        view.map(|p| p.playlists.len()).unwrap_or(0)
    }

    fn entries_len<'a>(view: Option<&'a crate::playlists::Playlists>) -> usize {
        view.map(|p| p.entries.len()).unwrap_or(0)
    }

    fn status_overlay(status: PlaylistsStatus, tick: u32, empty: &'static std::ffi::CStr) -> StatusOverlay<'static> {
        match status {
            PlaylistsStatus::Loading => StatusOverlay::new(STATUS_FRAME, crate::i18n::msg::browse_playlists_loading_c(), StatusKind::Working).phase(tick),
            PlaylistsStatus::Empty => StatusOverlay::new(STATUS_FRAME, empty, StatusKind::Empty),
            PlaylistsStatus::Failed => StatusOverlay::new(Rect::FULL, crate::i18n::msg::browse_home_failed_c(), StatusKind::Failed)
                .page(crate::ui::icons::Icon::ServerBadgeMinus).action(crate::i18n::msg::browse_action_retry_c()),
            PlaylistsStatus::Ready => StatusOverlay::new(STATUS_FRAME, c"", StatusKind::Empty),
        }
    }

    fn tick<H: PlaylistsLike>(&mut self, t: crate::ui::machine::Tick, cx: &Cx<'_, H>, fx: &mut Effects<'_, H>) {
        let view = H::playlists(cx).current().filter(|p| p.sid == Self::sid());
        if self.synced != Some((Self::playlists_len(view), Self::entries_len(view))) {
            self.sync(cx);
        }
        // A deep link opened the page: once the list lands and names the playlist, open it and
        // fetch its entries (a one-shot, spent here so the fetch has an effect to ride on).
        if let Some(id) = self.pending_open.clone() {
            if let Some(pl) = view.and_then(|v| v.playlists.iter().find(|p| p.id == id)) {
                self.pending_open = None;
                self.open = Some((pl.id.clone(), pl.name.clone()));
                self.page = Page::Entries;
                self.request_playlist(&pl.id, &pl.name, fx);
            }
        }
        match self.page {
            Page::List => {
                if let Some(index) = cx.focus.current.filter(|key| key.entry == self.entry)
                    .and_then(|key| self.index_of(key.elem)) {
                    self.scroll_target = crate::ui::poster_grid::snap_row(self.scroll.pos,
                        index / crate::ui::poster_grid::COLS, Self::playlists_len(view), GRID_TOP, CONTENT_TOP);
                } else { self.scroll_target = 0.0; }
                let focused_row = cx.focus.current.filter(|key| key.entry == self.entry)
                    .and_then(|key| self.index_of(key.elem))
                    .map(|index| index / crate::ui::poster_grid::COLS);
                self.bands.focus(focused_row, false);
                self.bands.tick(crate::ui::poster_grid::STYLE.k_scroll, t.dt());
            }
            Page::Entries => {
                self.table.sel = cx.focus.current.filter(|key| key.entry == self.entry)
                    .map(|key| key.elem as i32)
                    .unwrap_or(-1);
                self.table.update(t.dt(), self.entries_frame().h);
            }
        }
        self.scroll.step(self.scroll_target, K_SCROLL, t.dt());
        if (self.scroll.pos - self.scroll_target).abs() > 0.25 || self.scroll.vel.abs() > 0.5 {
            fx.note(PresentEvent::Motion);
        }
    }

    fn entries_frame(&self) -> Rect {
        Rect::new(MARGIN_X, ENTRIES_TOP, SCR_W - 2.0 * MARGIN_X, SCR_H - MARGIN_Y - ENTRIES_TOP)
    }

    fn draw_title(&self, p: Painter, title: &CString, measure: &dyn crate::ui::machine::Measure) {
        let fit = measure.fit_line(title.to_str().unwrap_or(""), SCR_W - 2.0 * MARGIN_X, theme::size::DISPLAY, true);
        Label::new(fit.as_ptr(), theme::size::DISPLAY, theme::TEXT_PRIMARY).bold()
            .v(VAlign::CapTop).draw(p, Rect::new(MARGIN_X, CONTENT_TOP, SCR_W - 2.0 * MARGIN_X, 0.0));
    }

    fn draw_card(&self, p: Painter, playlist: &Playlist, index: usize, focused: bool, press: f32, measure: &dyn crate::ui::machine::Measure) {
        let rect = self.card_rect(index, focused, press);
        let scale = rect.w / CARD_W;
        if !crate::ui::card_row::paint_visible(p, rect, scale, true) { return; }
        let art = Art::Thumb { sid: Self::sid(), key: &playlist.thumb_tag, res: ART_RES };
        if focused {
            let row = index / crate::ui::poster_grid::COLS;
            let open = self.bands.geometry().iter().find(|band| band.row == row).map_or(0.0, |band| band.expansion);
            let count = playlist.count.map(|n| crate::ui::fmt::item_count(n as i64)).unwrap_or_default();
            let label = TileLabel::titled(&playlist.name, &count).revealed(crate::ui::card_row::band_reveal(open));
            crate::ui::card_row::draw_focused(p, art, rect, scale, &crate::ui::poster_grid::STYLE, None, &label, measure);
        } else {
            crate::ui::card_row::draw_tile(p, art, rect, scale, &crate::ui::poster_grid::STYLE, None);
        }
    }

    fn draw_grid<H: PlaylistsLike>(&self, f: &mut DrawFrame<'_, '_, H>, view: &crate::playlists::Playlists) {
        let focus = f.focus.current.filter(|key| key.entry == self.entry);
        let current = focus.and_then(|key| self.index_of(key.elem));
        let p = f.painter.alpha(f.page_alpha);
        for index in crate::ui::poster_grid::visible(view.playlists.len(), GRID_TOP, self.scroll.pos) {
            if current == Some(index) { continue; }
            if let Some(playlist) = view.playlists.get(index) {
                self.draw_card(p, playlist, index, false, 1.0, f.measure);
            }
        }
        if let Some(index) = current {
            if let Some(playlist) = view.playlists.get(index) {
                self.draw_card(p, playlist, index, true, f.press.scale, f.measure);
            }
        }
        for index in crate::ui::poster_grid::visible(view.playlists.len(), GRID_TOP, self.scroll.pos) {
            let Some(elem) = self.card_at(index) else { continue };
            let focused = current == Some(index);
            let rect = self.card_rect(index, focused, if focused { f.press.scale } else { 1.0 });
            f.stop(f.painter, Stop { key: crate::ui::machine::FocusKey { entry: self.entry, elem },
                rect, rest_rect: self.cell(index), clip: Rect::FULL, hover: Hover::Focus, activate: Activate::Press });
        }
    }
}

impl<H: PlaylistsLike> Focusable<H> for PlaylistsScreen {
    fn groups(&self, cx: &Cx<'_, H>, out: &mut Vec<GroupSpec>) {
        let view = H::playlists(cx).current().filter(|p| p.sid == Self::sid());
        match self.page {
            Page::List if Self::playlists_len(view) > 0 => {
                out.push(GroupSpec { id: GRID_GROUP,
                    kind: GroupKind::Grid { cols: crate::ui::poster_grid::COLS, holes: &[] },
                    seat: Seat::Remembered, reachable: AxisMask::BOTH,
                    edge: [EdgeRule::Geometric; 4],
                    extent: Rect::new(MARGIN_X, GRID_TOP - self.scroll.pos,
                        SCR_W - 2.0 * MARGIN_X, CARD_H),
                    len: Self::playlists_len(view), elem: ElemKind::Card });
            }
            Page::Entries if Self::entries_len(view) > 0 => {
                out.push(GroupSpec { id: ENTRIES_GROUP, kind: GroupKind::Column,
                    seat: Seat::Remembered, reachable: AxisMask::BOTH,
                    edge: [EdgeRule::Stop; 4], extent: self.entries_frame(),
                    len: Self::entries_len(view), elem: ElemKind::Bare });
            }
            _ => {}
        }
    }

    fn group_of(&self, key: &u32, cx: &Cx<'_, H>) -> Option<GroupId> {
        let _ = cx;
        match self.page {
            Page::List if self.index_of(*key).is_some() => Some(GRID_GROUP),
            Page::Entries if self.entry_index(*key).is_some() => Some(ENTRIES_GROUP),
            _ => None,
        }
    }

    fn neighbour(&self, key: crate::ui::machine::FocusKey<u32>, dir: Dir, cx: &Cx<'_, H>) -> Step<u32> {
        let _ = cx;
        match self.page {
            Page::List => {
                let Some(index) = self.index_of(key.elem) else { return Step::Edge };
                let n = self.elems.len();
                let next = crate::ui::poster_grid::neighbour(index, n, crate::ui::poster_grid::COLS, dir);
                next.map(|index| Step::Move(crate::ui::machine::FocusKey { entry: self.entry, elem: self.card_at(index).unwrap_or(HEADER_ELEM) }))
                    .unwrap_or(Step::Edge)
            }
            Page::Entries => {
                let Some(index) = self.entry_index(key.elem) else { return Step::Edge };
                let n = self.table.n_rows() as usize;
                let next = match dir {
                    Dir::Up => index.checked_sub(1),
                    Dir::Down => Some(index + 1),
                    _ => None,
                };
                next.filter(|&i| i < n)
                    .map_or(Step::Edge, |i| Step::Move(crate::ui::machine::FocusKey { entry: self.entry, elem: i as u32 }))
            }
        }
    }

    fn place(&self, key: &u32, cx: &Cx<'_, H>, _at: At) -> Option<Placed> {
        let _ = cx;
        match self.page {
            Page::List => {
                let index = self.index_of(*key)?;
                let rect = self.cell(index);
                Some(Placed { rect: rect.scaled(crate::ui::poster_grid::STYLE.focus_scale),
                    rest_rect: rect, clip: Rect::FULL, index: Some(index as u32) })
            }
            Page::Entries => {
                let index = self.entry_index(*key)?;
                let rect = self.table.row_frame(self.entries_frame(), index as i32)?;
                Some(Placed { rect, rest_rect: rect, clip: self.entries_frame(), index: Some(index as u32) })
            }
        }
    }

    fn reconcile(&self, want: crate::ui::machine::FocusKey<u32>, cx: &Cx<'_, H>) -> crate::ui::machine::FocusKey<u32> {
        let view = H::playlists(cx).current().filter(|p| p.sid == Self::sid());
        match self.page {
            Page::List => {
                if self.index_of(want.elem).is_some() { return want; }
                if Self::playlists_len(view) > 0 {
                    crate::ui::machine::FocusKey { entry: self.entry, elem: self.card_at(0).unwrap_or(HEADER_ELEM) }
                } else { crate::ui::machine::FocusKey { entry: self.entry, elem: HEADER_ELEM } }
            }
            Page::Entries => {
                if self.entry_index(want.elem).is_some() { return want; }
                if Self::entries_len(view) > 0 {
                    crate::ui::machine::FocusKey { entry: self.entry, elem: 0 }
                } else { crate::ui::machine::FocusKey { entry: self.entry, elem: HEADER_ELEM } }
            }
        }
    }

    fn seat(&self, group: GroupId, from: Placed, cx: &Cx<'_, H>) -> crate::ui::machine::FocusKey<u32> {
        let _ = cx;
        if group == GRID_GROUP {
            let col = (0..crate::ui::poster_grid::COLS).min_by(|&a, &b| {
                let d = |c: usize| (self.cell(c).cx() - from.rect.cx()).abs();
                d(a).total_cmp(&d(b))
            }).unwrap_or(0);
            let index = col.min(self.elems.len().saturating_sub(1));
            return crate::ui::machine::FocusKey { entry: self.entry, elem: self.card_at(index).unwrap_or(HEADER_ELEM) };
        }
        crate::ui::machine::FocusKey { entry: self.entry, elem: 0 }
    }
}

impl<H: PlaylistsLike> Machine<H> for PlaylistsScreen {
    type Ev = ScreenEvent<H>;
    fn step(&mut self, ev: &Self::Ev, cx: &Cx<'_, H>, fx: &mut Effects<'_, H>) -> Handled {
        match ev {
            ScreenEvent::Tick(t) => { self.tick(*t, cx, fx); Handled::Yes }
            ScreenEvent::Enter(_) | ScreenEvent::Uncover => {
                self.request_open(fx);
                fx.invalidate(Provenance::Nav);
                Handled::Yes
            }
            ScreenEvent::StoreChanged(ord, _) if *ord == StoreId::Playlists.ord() => {
                self.sync(cx);
                Handled::Yes
            }
            ScreenEvent::Activate(elem) if *elem == crate::screens::registry::HEADER_CRUMB => {
                if self.page == Page::Entries {
                    self.page = Page::List;
                    fx.invalidate(Provenance::Input);
                } else {
                    fx.push(crate::ui::machine::Fx::App(AppFx::Content(crate::screens::registry::ContentReq::Back)));
                }
                Handled::Yes
            }
            ScreenEvent::Activate(elem) => { self.activate(*elem, cx, fx) }
            ScreenEvent::PressCommit(_) => {
                if let Some(key) = cx.focus.current.filter(|key| key.entry == self.entry) {
                    self.activate(key.elem, cx, fx);
                }
                Handled::Yes
            }
            ScreenEvent::Input(InputEvent { kind: InputKind::Key { key: Key::Back, edge, .. }, .. }) if *edge == crate::ui::machine::Edge::Down => {
                if self.page == Page::Entries {
                    self.page = Page::List;
                    fx.invalidate(Provenance::Input);
                } else {
                    fx.push(crate::ui::machine::Fx::App(AppFx::Content(crate::screens::registry::ContentReq::Back)));
                }
                Handled::Yes
            }
            ScreenEvent::WillLeave(crate::ui::machine::Leave::ForGood) | ScreenEvent::Unmount => {
                if !self.teardown_closed {
                    self.teardown_closed = true;
                    fx.push(crate::ui::machine::Fx::App(AppFx::Store(StoreId::Playlists,
                        StoreCmd::Playlists(PlaylistsCmd::Close))));
                }
                Handled::Yes
            }
            _ => Handled::No,
        }
    }
}

impl PlaylistsScreen {
    fn activate<H: PlaylistsLike>(&mut self, elem: u32, cx: &Cx<'_, H>, fx: &mut Effects<'_, H>) -> Handled {
        let view = H::playlists(cx).current().filter(|p| p.sid == Self::sid());
        match self.page {
            Page::List => {
                let Some(index) = self.index_of(elem) else { return Handled::No };
                let Some(playlist) = view.and_then(|p| p.playlists.get(index)) else { return Handled::No };
                self.open = Some((playlist.id.clone(), playlist.name.clone()));
                self.page = Page::Entries;
                self.request_playlist(&playlist.id, &playlist.name, fx);
                fx.invalidate(Provenance::Input);
                Handled::Yes
            }
            Page::Entries => {
                let Some(index) = self.entry_index(elem) else { return Handled::No };
                let Some(entry) = view.and_then(|p| p.entries.get(index)) else { return Handled::No };
                let Some(play) = entry.play.clone() else {
                    // The server listed this row with no playable source. Its page is the honest
                    // destination: a press that asks for a stream nobody can name would navigate
                    // into a failure read-out instead.
                    fx.push(crate::ui::machine::Fx::App(AppFx::Content(ContentReq::Push(
                        ContentArg::Detail { sid: Self::sid(), rk: entry.id.clone() }))));
                    return Handled::Yes;
                };
                let context = self.open.as_ref().map(|(_, name)| name.clone()).unwrap_or_default();
                fx.push(crate::ui::machine::Fx::App(AppFx::Playlists(PlaylistsReq::Play {
                    sid: Self::sid(),
                    rk: entry.id.clone(),
                    part: play.part,
                    vcodec: play.vcodec,
                    acodec: play.acodec,
                    resume_ns: 0,
                    title: entry.line.clone(),
                    context,
                })));
                Handled::Yes
            }
        }
    }
}

impl<H: PlaylistsLike> Screen<H> for PlaylistsScreen {
    fn name(&self) -> &'static str { crate::screens::registry::word::PLAYLISTS }
    fn state(&self) -> &dyn LogicalState { self }
    fn crumb(&self, _cx: &Cx<'_, H>) -> Option<std::borrow::Cow<'_, str>> { None }
    fn back_control(&self, _cx: &Cx<'_, H>) -> Option<Rect> { Some(crate::ui::widgets::back_control_frame()) }
    fn prepare(&mut self, _budget: &mut crate::ui::frame::Budget, _cx: &Cx<'_, H>) {}
    fn draw(&mut self, f: &mut DrawFrame<'_, '_, H>) {
        let p = f.painter.alpha(f.page_alpha);
        let view = H::playlists(f.cx).current().filter(|p| p.sid == Self::sid());
        let title = self.title();
        self.draw_title(p, &title, f.measure);
        match self.page {
            Page::List => {
                match Self::list_status(view) {
                    PlaylistsStatus::Ready => {
                        if let Some(v) = view { self.draw_grid(f, v); }
                    }
                    status => {
                        let overlay = Self::status_overlay(status, f.cx.tick.ms, crate::i18n::msg::browse_playlists_empty_c());
                        overlay.draw_measured(&Env::inert(), p, f.measure);
                    }
                }
            }
            Page::Entries => {
                match Self::entries_status(view) {
                    PlaylistsStatus::Ready => {
                        self.table.draw(p, self.entries_frame(), f.measure);
                        for i in 0..self.table.n_rows() {
                            if self.table.next_selectable(i, 0) != Some(i) { continue; }
                            if let Some(r) = self.table.row_frame(self.entries_frame(), i) {
                                f.stop(p, Stop { key: crate::ui::machine::FocusKey { entry: self.entry, elem: i as u32 },
                                    rect: r, rest_rect: r, clip: self.entries_frame(), hover: Hover::Focus, activate: Activate::Press });
                            }
                        }
                    }
                    status => {
                        let overlay = Self::status_overlay(status, f.cx.tick.ms, crate::i18n::msg::browse_playlists_entries_empty_c());
                        overlay.draw_measured(&Env::inert(), p, f.measure);
                    }
                }
            }
        }
        crate::ui::widgets::draw_back_control(p, crate::ui::widgets::back_control_focused(f));
        crate::ui::widgets::back_control_stop(f, self.entry, crate::screens::registry::HEADER_CRUMB);
    }
    fn render(&self) -> RenderStrategy { RenderStrategy::Page }
    fn focus_source(&self) -> FocusSource { FocusSource::Engine }
    fn hit_source(&self) -> HitSource { HitSource::Engine }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::fixture::FixtureMeasure;
    use crate::ui::machine::{FocusRead, Host, InputOwner, PressRead, Tick};

    struct PlaylistsHost;
    impl Host for PlaylistsHost {
        // The host fixture is the shared one (`ui::fixture`), never a sibling screen's argument
        // types: `screens/<a>.rs` may not name `screens/<b>` (`ci/check-deps.sh`'s sibling gate).
        type Arg = crate::ui::fixture::FixtureArg;
        type Fx = AppFx;
        type Msg = crate::screens::registry::AppMsg;
        type Elem = u32;
        type Views<'a> = crate::playlists::PlaylistsView<'a>;
        type Init = crate::ui::fixture::FixtureInit;
        type Memory = crate::screens::registry::PageMemory;
    }
    impl PlaylistsLike for PlaylistsHost {
        fn playlists<'a>(cx: &Cx<'a, Self>) -> crate::playlists::PlaylistsView<'a> { cx.views }
    }

    fn playlist(id: &str, name: &str, count: Option<u32>) -> Playlist {
        Playlist { id: id.into(), name: name.into(), count, ..Default::default() }
    }
    fn entry(id: &str, line: &str, year: Option<i32>, runtime_ms: Option<i64>) -> PlaylistEntry {
        PlaylistEntry {
            id: id.into(),
            line: line.into(),
            year,
            runtime_ms,
            // A row the worker resolved a source for: the shape every row of a playable playlist
            // has. `entry_without_source` is the other one.
            play: Some(crate::jellyfin::playlists::PlayTarget {
                part: format!("src-{id}"),
                vcodec: "h264".into(),
                acodec: "eac3".into(),
            }),
            ..Default::default()
        }
    }

    fn entry_without_source(id: &str, line: &str) -> PlaylistEntry {
        PlaylistEntry { id: id.into(), line: line.into(), play: None, ..Default::default() }
    }

    fn cx<'a>(view: crate::playlists::PlaylistsView<'a>, focus: Option<crate::ui::machine::FocusKey<u32>>) -> Cx<'a, PlaylistsHost> {
        Cx { views: view, tick: Tick::default(), measure: &FixtureMeasure,
            press: PressRead::default(), focus: FocusRead { current: focus, ..Default::default() },
            owner: InputOwner::Entry(EntryId(9)) }
    }

    fn step(screen: &mut PlaylistsScreen, ev: ScreenEvent<PlaylistsHost>, cx: &Cx<'_, PlaylistsHost>)
        -> Vec<crate::ui::machine::Stamped<PlaylistsHost>> {
        let mut present = crate::ui::present::Present::new();
        let mut out = Vec::new();
        let mut fx = Effects::new(&mut out,
            crate::ui::machine::MachineId::Instance(crate::ui::machine::InstanceId(9)), &mut present);
        Machine::<PlaylistsHost>::step(screen, &ev, cx, &mut fx);
        drop(fx);
        out
    }

    fn seeded() -> (crate::stores::playlists::PlaylistsStore, PlaylistsScreen) {
        let mut store = crate::stores::playlists::PlaylistsStore::default();
        store.run(PlaylistsCmd::Open { sid: crate::jellyfin::SERVER_ID });
        store.install_for_test(vec![playlist("a", "A", Some(3)), playlist("b", "B", None)]);
        let mut screen = PlaylistsScreen::new(EntryId(9), PlaylistsArg { playlist: None });
        screen.sync(&cx(store.view(), None));
        (store, screen)
    }

    /// The entries page's row detail: the year and the runtime joined, omitting whichever the
    /// server did not send.
    #[test]
    fn entry_detail_joins_year_and_runtime() {
        assert_eq!(PlaylistsScreen::entry_detail(&entry("1", "Dusk", Some(2024), Some(5_400_000))), "2024 · 1h 30m");
        assert_eq!(PlaylistsScreen::entry_detail(&entry("2", "Dusk", Some(2024), None)), "2024");
        assert_eq!(PlaylistsScreen::entry_detail(&entry("3", "Dusk", None, Some(5_400_000))), "1h 30m");
        assert_eq!(PlaylistsScreen::entry_detail(&entry("4", "Dusk", None, None)), "");
    }

    /// OK on a playlist switches to its entries and asks the store for them.
    #[test]
    fn ok_on_a_playlist_opens_its_entries() {
        let (store, mut screen) = seeded();
        let elem = screen.card_at(0).expect("the first playlist is interned");
        let out = step(&mut screen, ScreenEvent::Activate(elem), &cx(store.view(), None));
        assert_eq!(screen.page, Page::Entries);
        assert_eq!(screen.open.as_ref().map(|(id, _)| id.as_str()), Some("a"));
        assert!(out.iter().any(|e| matches!(&e.fx,
            crate::ui::machine::Fx::App(AppFx::Store(StoreId::Playlists,
                StoreCmd::Playlists(PlaylistsCmd::OpenPlaylist { id, name })))
                if id == "a" && name == "A")));
    }

    /// BACK from the entries view returns to the list (an internal switch, not a pop).
    #[test]
    fn back_from_entries_returns_to_the_list() {
        let (store, mut screen) = seeded();
        let elem = screen.card_at(0).unwrap();
        step(&mut screen, ScreenEvent::Activate(elem), &cx(store.view(), None));
        assert_eq!(screen.page, Page::Entries);
        let out = step(&mut screen,
            ScreenEvent::Input(crate::ui::machine::InputEvent {
                at: Tick::default(), source: crate::ui::machine::Source::Script,
                kind: InputKind::Key { key: Key::Back, sym: 0, wcode: 0,
                    edge: crate::ui::machine::Edge::Down, at_edge: false } }),
            &cx(store.view(), None));
        assert_eq!(screen.page, Page::List);
        assert!(!out.iter().any(|e| matches!(e.fx, crate::ui::machine::Fx::App(AppFx::Content(_)))));
    }

    /// OK on an entry emits the play request, and **every field the play needs travels with it**:
    /// the row's own primary source, resolved by the worker, so the loop performs the play without
    /// a network read on the frame thread.
    #[test]
    fn ok_on_an_entry_emits_the_play_request_with_its_own_source() {
        let (mut store, mut screen) = seeded();
        store.install_entries_for_test(vec![entry("10", "Pilot", Some(2024), Some(5_400_000))]);
        let elem = screen.card_at(0).unwrap();
        step(&mut screen, ScreenEvent::Activate(elem), &cx(store.view(), None));
        screen.sync(&cx(store.view(), None));
        let out = step(&mut screen, ScreenEvent::Activate(0), &cx(store.view(), None));
        assert!(out.iter().any(|e| matches!(&e.fx,
            crate::ui::machine::Fx::App(AppFx::Playlists(PlaylistsReq::Play {
                sid, rk, part, vcodec, acodec, title, context, ..
            })) if rk == "10" && part == "src-10" && vcodec == "h264" && acodec == "eac3"
                && title == "Pilot" && context == "A")));
    }

    /// A row the server gave no source for opens its PAGE instead of asking for a stream nobody
    /// can name: a play with an empty `part` would navigate into a failure read-out.
    #[test]
    fn a_row_without_a_source_opens_its_page_instead_of_playing() {
        let (mut store, mut screen) = seeded();
        store.install_entries_for_test(vec![entry_without_source("11", "Dusk")]);
        let elem = screen.card_at(0).unwrap();
        step(&mut screen, ScreenEvent::Activate(elem), &cx(store.view(), None));
        screen.sync(&cx(store.view(), None));
        let out = step(&mut screen, ScreenEvent::Activate(0), &cx(store.view(), None));
        assert!(out.iter().any(|e| matches!(&e.fx,
            crate::ui::machine::Fx::App(AppFx::Content(ContentReq::Push(
                ContentArg::Detail { rk, .. }))) if rk == "11")));
        assert!(!out.iter().any(|e| matches!(&e.fx,
            crate::ui::machine::Fx::App(AppFx::Playlists(_)))),
            "no play request for a row with no source");
    }
}
