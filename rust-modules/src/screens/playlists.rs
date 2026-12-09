//! The owned playlists page: a read-only list of the account's playlists, and — once one is
//! opened — its rows. Two internal views over one store read: OK on a playlist shows its entries,
//! BACK returns to the list, OK on an entry plays it (through `PlaylistsReq`, since a row carries
//! no play fields). The store owns resolution; this screen owns only presentation and the
//! playlist-id → element registry that lets Back restore the exact card.

use std::ffi::CString;

use crate::jellyfin::playlists::{Playlist, PlaylistEntry};
use crate::playlists::{PlaylistsStatus, WritePhase};
use crate::screens::registry::{AppFx, CardKeys, ContentArg, ContentReq, PlaylistsArg, PlaylistsLike, PlaylistsReq};
use crate::stores::{StoreCmd, StoreId};
use crate::stores::playlists::PlaylistsCmd;
use crate::ui::card_row::TileLabel;
use crate::ui::consts::*;
use crate::ui::decision_alert::{Choice, DecisionAlert, Tone};
use crate::ui::label::{Label, VAlign};
use crate::ui::machine::{Canon, Cx, Delivery, Effects, EntryId, FocusKey, Fx, GroupId, Handled,
    InputEvent, InputKind, Key, LogicalState, Machine};
use crate::ui::popover::Popover;
use crate::ui::present::{PresentEvent, Provenance};
use crate::ui::screen::{Activate, At, AxisMask, Dir, DrawFrame, EdgeRule, ElemKind, Enter,
    FocusSource, FocusTarget, Focusable, GroupKind, GroupSpec, HitSource, Hover, Placed,
    RenderStrategy, Screen, ScreenEvent, Seat, Step, Stop};
use crate::ui::table::{Row, Section, TableView};
use crate::ui::theme;
use crate::ui::widgets::{Art, StatusKind, StatusOverlay};
use crate::ui::{Env, Painter, Rect, Spring};

const HEADER_ELEM: u32 = 0;
const FIRST_CARD_ELEM: u32 = 0x1000;
const GRID_GROUP: GroupId = GroupId(0);
const ENTRIES_GROUP: GroupId = GroupId(1);
/// The entries page's context menu (Mover arriba / Mover abajo / Quitar), and the confirmation
/// sheet "Quitar" opens. Their element ids live in their own bands so they never collide with the
/// entries list's row-index elements.
const MENU_GROUP: GroupId = GroupId(2);
const CONFIRM_GROUP: GroupId = GroupId(3);
const MENU_ELEM_BASE: u32 = 0x2000;
const CONFIRM_CANCEL_ELEM: u32 = 0x3000;
const CONFIRM_CONFIRM_ELEM: u32 = 0x3001;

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
/// The entries menu's panel corner — the same compact anchored-menu radius the item menu and the
/// Library's sort/filter menus wear.
const MENU_PANEL_RAD: f32 = 20.0;
/// The entries menu's minimum panel width, the compact-menu floor.
const MENU_MIN_W: f32 = 460.0;
/// The rejected-write read-out's band, at the bottom of the entries list so the list stays on
/// screen under it.
const WRITE_READOUT_FRAME: Rect = Rect { x: MARGIN_X, y: SCR_H - MARGIN_Y - 130.0, w: SCR_W - 2.0 * MARGIN_X, h: 110.0 };

/// Which of the page's two views is up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page { List, Entries }

/// What a row of the entries context menu does. The rows are fixed ("Mover arriba", "Mover abajo",
/// "Quitar"); `None` marks a row that is dim and inert (the first row on the first entry, the
/// second row on the last).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MenuAction { MoveUp, MoveDown, Remove }

pub(crate) const SHAPE: &'static str = "PlaylistsScreen{entry:u32,page:u32,next_card_elem:u32,card_keys:[{sid:u32,rk:String,elem:u32}],open:Option<(id:String,name:String)>,scroll:{pos:f32,vel:f32,target:f32},table:TableViewMotion,menu:{open:bool,subject:Option<(index:u32,occurrence:String)>,table:TableViewMotion},confirm:{open:bool,confirm:bool}}";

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
    /// The entries context menu (PressHold on a row), and the rows/actions it was built from.
    menu_pop: Popover,
    menu_table: TableView,
    menu_actions: Vec<Option<MenuAction>>,
    /// The entry the menu — and any write it submits — is about: its row index and its occurrence.
    /// Kept through a write so focus follows the row after the reload; cleared when the menu is
    /// cancelled or the follow has been done.
    menu_subject: Option<(usize, String)>,
    /// The confirmation sheet "Quitar" opens.
    confirm: DecisionAlert,
}

impl LogicalState for PlaylistsScreen {
    fn write(&self, c: &mut Canon) {
        c.u32(self.entry.0).u32(self.page as u32);
        c.u32(self.cards.next).seq(self.cards.len());
        for key in &self.cards.keys { c.u32(key.sid.raw() as u32).str(&key.rk).u32(key.elem); }
        c.option(self.open.as_ref(), |c, (id, name)| { c.str(id).str(name); });
        c.f32(self.scroll.pos).f32(self.scroll.vel).f32(self.scroll_target);
        self.table.write_motion(c);
        c.bool(self.menu_pop.is_open());
        c.option(self.menu_subject.as_ref(), |c, (index, occurrence)| {
            c.u32(*index as u32).str(occurrence);
        });
        self.menu_table.write_motion(c);
        c.bool(self.confirm.is_open()).bool(self.confirm.choice() == Choice::Destructive);
    }
    fn probe(&self, out: &mut String) {
        out.push_str(&format!("playlists page={:?} playlists={} open={} menu={} confirm={}",
            self.page, self.cards.len(), self.open.is_some(),
            self.menu_pop.is_open(), self.confirm.is_open()));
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
            menu_pop: Popover::new(),
            menu_table: TableView::new(),
            menu_actions: Vec::new(),
            menu_subject: None,
            confirm: DecisionAlert::new(),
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

    /// Seat focus on a group (used when the menu or the confirmation opens and closes).
    fn seat_group<H: PlaylistsLike>(&self, fx: &mut Effects<'_, H>, group: GroupId) {
        fx.push(Fx::Deliver(
            fx.from(),
            Delivery::Screen(ScreenEvent::Enter(Enter::Fresh { focus: FocusTarget::ContainerGroup(group) })),
        ));
    }

    /// Seat focus on a specific element (used to follow a row after a write reloads the entries).
    fn seat_elem<H: PlaylistsLike>(&self, fx: &mut Effects<'_, H>, elem: u32) {
        fx.push(Fx::Deliver(
            fx.from(),
            Delivery::Screen(ScreenEvent::Enter(Enter::Fresh { focus: FocusTarget::Elem(FocusKey { entry: self.entry, elem }) })),
        ));
    }

    /// The entry the engine's focus is on, if it is one of the entries rows.
    fn focused_entry<'a>(
        &self,
        view: Option<&'a crate::playlists::Playlists>,
        cx: &Cx<'_, impl PlaylistsLike>,
    ) -> Option<(usize, &'a PlaylistEntry)> {
        let key = cx.focus.current.filter(|key| key.entry == self.entry)?;
        let index = self.entry_index(key.elem)?;
        let entry = view?.entries.get(index)?;
        Some((index, entry))
    }

    /// Open the entries context menu on the focused row. A write still in flight, or a menu /
    /// confirmation already up, makes the hold a no-op.
    fn open_menu<H: PlaylistsLike>(&mut self, cx: &Cx<'_, H>, fx: &mut Effects<'_, H>) -> Handled {
        let view = H::playlists(cx).current().filter(|p| p.sid == Self::sid());
        if self.menu_pop.is_open() || self.confirm.is_open()
            || view.is_some_and(|v| v.write_phase == WritePhase::Busy)
        {
            return Handled::Yes;
        }
        let Some((index, entry)) = self.focused_entry(view, cx) else { return Handled::No };
        self.build_menu(index, entry, view);
        self.menu_pop.open();
        self.seat_group(fx, MENU_GROUP);
        fx.invalidate(Provenance::Input);
        Handled::Yes
    }

    /// Build the three-row menu for the entry at `index`: Mover arriba / Mover abajo / Quitar.
    /// The first row on the first entry and the second on the last are dim and inert (`None`).
    fn build_menu(
        &mut self,
        index: usize,
        entry: &PlaylistEntry,
        view: Option<&crate::playlists::Playlists>,
    ) {
        let n = Self::entries_len(view);
        self.menu_actions = vec![
            (index > 0).then_some(MenuAction::MoveUp),
            (index + 1 < n).then_some(MenuAction::MoveDown),
            Some(MenuAction::Remove),
        ];
        let section = Section::new("")
            .row(Row::new(crate::i18n::msg::browse_playlists_move_up()).dim(index == 0))
            .row(Row::new(crate::i18n::msg::browse_playlists_move_down()).dim(index + 1 >= n))
            .row(Row::new(crate::i18n::msg::browse_playlists_remove()).destructive(true));
        self.menu_table.compact = true;
        let opening = self.menu_actions.iter().position(|a| a.is_some()).unwrap_or(0) as i32;
        self.menu_table.set_sections(vec![section], opening, false);
        self.menu_subject = Some((index, entry.occurrence.clone()));
    }

    /// The menu panel, anchored beside the entry it is about, clamped to the screen.
    fn menu_frame(&self, measure: &dyn crate::ui::machine::Measure) -> Rect {
        let anchor = self.menu_subject.as_ref()
            .and_then(|(index, _)| self.table.row_frame(self.entries_frame(), *index as i32))
            .unwrap_or_else(|| Rect::new(MARGIN_X, ENTRIES_TOP, SCR_W - 2.0 * MARGIN_X, crate::ui::table::ROW_H));
        let w = self.menu_table.measured_width(measure).clamp(MENU_MIN_W, SCR_W - 2.0 * MARGIN_X);
        let h = self.menu_table.measured_height().clamp(120.0, SCR_H - 2.0 * MARGIN_Y);
        let gap = theme::space::MD;
        let right = anchor.x + anchor.w + gap;
        let x = if right + w <= SCR_W - MARGIN_X { right } else { anchor.x - gap - w };
        let x = x.clamp(MARGIN_X, (SCR_W - MARGIN_X - w).max(MARGIN_X));
        let y = anchor.y.clamp(MARGIN_Y, (SCR_H - MARGIN_Y - h).max(MARGIN_Y));
        Rect::new(x, y, w, h)
    }

    /// A row of the open menu was activated. A `None` action is a dim row: inert.
    fn menu_activate<H: PlaylistsLike>(&mut self, elem: u32, fx: &mut Effects<'_, H>) {
        let row = (elem.saturating_sub(MENU_ELEM_BASE)) as usize;
        let Some(action) = self.menu_actions.get(row).copied().flatten() else { return };
        match action {
            MenuAction::MoveUp => self.submit_move(fx, -1),
            MenuAction::MoveDown => self.submit_move(fx, 1),
            MenuAction::Remove => self.open_confirm(fx),
        }
    }

    /// Commit a move: close the menu, hand the write to the store, and seat focus back on the
    /// entry (which has not moved yet; the reload follows it afterward).
    fn submit_move<H: PlaylistsLike>(&mut self, fx: &mut Effects<'_, H>, delta: i32) {
        let Some((index, occurrence)) = self.menu_subject.clone() else { return };
        let Some((playlist, _)) = self.open.clone() else { return };
        self.menu_pop.dismiss();
        let destination = (index as i32 + delta).max(0) as usize;
        fx.push(Fx::App(AppFx::Store(
            StoreId::Playlists,
            StoreCmd::Playlists(PlaylistsCmd::Move { playlist, occurrence, index: destination }),
        )));
        self.seat_group(fx, ENTRIES_GROUP);
        fx.invalidate(Provenance::Input);
    }

    /// "Quitar" was picked: close the menu and ask for confirmation before any write.
    fn open_confirm<H: PlaylistsLike>(&mut self, fx: &mut Effects<'_, H>) {
        self.menu_pop.dismiss();
        self.confirm.set_tone(Tone::Destructive);
        self.confirm.open(crate::i18n::msg::browse_playlists_remove_question_c());
        self.seat_group(fx, CONFIRM_GROUP);
        fx.invalidate(Provenance::Input);
    }

    /// The confirmation answered. Cancel clears the subject; confirm hands the remove to the
    /// store and keeps the subject so focus can follow the row after the reload.
    fn confirm_answer<H: PlaylistsLike>(&mut self, confirm: bool, fx: &mut Effects<'_, H>) {
        if !self.confirm.is_open() {
            return;
        }
        self.confirm.dismiss();
        if confirm {
            let Some((_, occurrence)) = self.menu_subject.clone() else { return };
            let Some((playlist, _)) = self.open.clone() else { return };
            fx.push(Fx::App(AppFx::Store(
                StoreId::Playlists,
                StoreCmd::Playlists(PlaylistsCmd::Remove { playlist, occurrence }),
            )));
        } else {
            self.menu_subject = None;
        }
        self.seat_group(fx, ENTRIES_GROUP);
        fx.invalidate(Provenance::Input);
    }

    /// After a write, follow the entry the write was about once the entries have reloaded: back
    /// onto that row, or onto its neighbour if it is gone. A rejection leaves the list unchanged
    /// and simply stops following.
    fn follow_write<H: PlaylistsLike>(&mut self, cx: &Cx<'_, H>, fx: &mut Effects<'_, H>) {
        let Some((index, occurrence)) = self.menu_subject.clone() else { return };
        let view = H::playlists(cx).current().filter(|p| p.sid == Self::sid());
        match view.map(|v| (v.write_phase, v.entries_status)) {
            None | Some((WritePhase::Busy, _)) | Some((_, PlaylistsStatus::Loading)) => return,
            Some((WritePhase::Rejected, _)) => self.menu_subject = None,
            Some((WritePhase::Idle, _)) => {
                self.menu_subject = None;
                let Some(v) = view else { return };
                let new_index = v.entries.iter().position(|e| e.occurrence == occurrence)
                    .unwrap_or(index.min(Self::entries_len(Some(v)).saturating_sub(1)));
                if Self::entries_len(Some(v)) > 0 {
                    self.seat_elem(fx, new_index as u32);
                }
            }
        }
    }

    /// The action of a menu element, if it is a focusable (non-dim) menu row.
    fn menu_action_at(&self, elem: u32) -> Option<MenuAction> {
        let row = (elem.saturating_sub(MENU_ELEM_BASE)) as usize;
        self.menu_actions.get(row).copied().flatten()
    }

    /// The confirmation sheet's two answers as one extent.
    fn confirm_rect(&self, measure: &dyn crate::ui::machine::Measure) -> Rect {
        let (cancel, confirm) = self.confirm.frames(measure);
        cancel.union(confirm)
    }

    /// One answer's frame (the destructive one is the confirmation).
    fn confirm_frame(&self, confirm: bool, measure: &dyn crate::ui::machine::Measure) -> Rect {
        let (cancel, destructive) = self.confirm.frames(measure);
        if confirm { destructive } else { cancel }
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
                if !self.menu_pop.visible() && !self.confirm.visible() {
                    self.table.sel = cx.focus.current.filter(|key| key.entry == self.entry)
                        .map(|key| key.elem as i32)
                        .unwrap_or(-1);
                    self.table.update(t.dt(), self.entries_frame().h);
                }
            }
        }
        // Step the menu and the confirmation, attributing their motion to the popover, not the page.
        {
            let _own = crate::ui::popover::own_motion();
            if self.menu_pop.visible() {
                let frame_h = self.menu_frame(cx.measure).h;
                self.menu_table.sel = cx.focus.current.filter(|key| key.entry == self.entry)
                    .map(|key| key.elem.saturating_sub(MENU_ELEM_BASE) as i32)
                    .unwrap_or(self.menu_table.sel);
                self.menu_table.update(t.dt(), frame_h);
            }
            self.menu_pop.update(t.dt());
            self.confirm.update(t.dt());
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
        // The confirmation sheet owns the whole focus model while it is up.
        if self.confirm.is_open() {
            out.push(GroupSpec { id: CONFIRM_GROUP, kind: GroupKind::Row { wrap: false },
                seat: Seat::First, reachable: AxisMask::BOTH, edge: [EdgeRule::Stop; 4],
                extent: self.confirm_rect(cx.measure), len: 2, elem: ElemKind::Control });
            return;
        }
        // The entries menu likewise.
        if self.menu_pop.is_open() {
            out.push(GroupSpec { id: MENU_GROUP, kind: GroupKind::Column,
                seat: Seat::First, reachable: AxisMask::VERTICAL, edge: [EdgeRule::Stop; 4],
                extent: self.menu_frame(cx.measure),
                len: self.menu_actions.iter().filter(|a| a.is_some()).count(),
                elem: ElemKind::Bare });
            return;
        }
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
        if self.confirm.is_open() {
            return matches!(*key, CONFIRM_CANCEL_ELEM | CONFIRM_CONFIRM_ELEM).then_some(CONFIRM_GROUP);
        }
        if self.menu_pop.is_open() {
            return self.menu_action_at(*key).is_some().then_some(MENU_GROUP);
        }
        match self.page {
            Page::List if self.index_of(*key).is_some() => Some(GRID_GROUP),
            Page::Entries if self.entry_index(*key).is_some() => Some(ENTRIES_GROUP),
            _ => None,
        }
    }

    fn neighbour(&self, key: crate::ui::machine::FocusKey<u32>, dir: Dir, cx: &Cx<'_, H>) -> Step<u32> {
        let _ = cx;
        if self.confirm.is_open() {
            let elem = match (key.elem, dir) {
                (CONFIRM_CANCEL_ELEM, Dir::Right) => CONFIRM_CONFIRM_ELEM,
                (CONFIRM_CONFIRM_ELEM, Dir::Left) => CONFIRM_CANCEL_ELEM,
                _ => return Step::Edge,
            };
            return Step::Move(crate::ui::machine::FocusKey { entry: self.entry, elem });
        }
        if self.menu_pop.is_open() {
            let focusable: Vec<u32> = self.menu_actions.iter().enumerate()
                .filter(|(_, a)| a.is_some())
                .map(|(i, _)| MENU_ELEM_BASE + i as u32)
                .collect();
            let Some(at) = focusable.iter().position(|e| *e == key.elem) else { return Step::Edge };
            let next = match dir {
                Dir::Up => at.checked_sub(1),
                Dir::Down => Some(at + 1),
                _ => None,
            };
            return next.and_then(|i| focusable.get(i))
                .map_or(Step::Edge, |&elem| Step::Move(crate::ui::machine::FocusKey { entry: self.entry, elem }));
        }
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
        if self.confirm.is_open() {
            if !matches!(*key, CONFIRM_CANCEL_ELEM | CONFIRM_CONFIRM_ELEM) { return None; }
            let rect = self.confirm_frame(*key == CONFIRM_CONFIRM_ELEM, cx.measure);
            return Some(Placed { rect, rest_rect: rect, clip: Rect::FULL,
                index: Some((*key == CONFIRM_CONFIRM_ELEM) as u32) });
        }
        if self.menu_pop.is_open() {
            let row = (*key).saturating_sub(MENU_ELEM_BASE) as usize;
            self.menu_action_at(*key)?;
            let rect = self.menu_table.row_frame(self.menu_frame(cx.measure), row as i32)?;
            return Some(Placed { rect, rest_rect: rect, clip: self.menu_frame(cx.measure),
                index: Some(row as u32) });
        }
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
        if self.confirm.is_open() {
            let elem = match self.confirm.choice() {
                Choice::Destructive => CONFIRM_CONFIRM_ELEM,
                Choice::Cancel => CONFIRM_CANCEL_ELEM,
            };
            return crate::ui::machine::FocusKey { entry: self.entry, elem };
        }
        if self.menu_pop.is_open() {
            if self.menu_action_at(want.elem).is_some() { return want; }
            let opening = self.menu_actions.iter().position(|a| a.is_some()).unwrap_or(0) as u32;
            return crate::ui::machine::FocusKey { entry: self.entry, elem: MENU_ELEM_BASE + opening };
        }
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
        if group == CONFIRM_GROUP {
            return crate::ui::machine::FocusKey { entry: self.entry, elem: CONFIRM_CANCEL_ELEM };
        }
        if group == MENU_GROUP {
            let opening = self.menu_actions.iter().position(|a| a.is_some()).unwrap_or(0) as u32;
            return crate::ui::machine::FocusKey { entry: self.entry, elem: MENU_ELEM_BASE + opening };
        }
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
        // The confirmation sheet traps its own input while it is up.
        if self.confirm.visible() {
            match ev {
                ScreenEvent::FocusMoved { to, .. } => {
                    self.confirm.set_choice(if to.elem == CONFIRM_CONFIRM_ELEM { Choice::Destructive } else { Choice::Cancel });
                    return Handled::Yes;
                }
                ScreenEvent::Activate(elem) => {
                    self.confirm_answer(*elem == CONFIRM_CONFIRM_ELEM, fx);
                    return Handled::Yes;
                }
                ScreenEvent::PressCommit(_) => {
                    if let Some(key) = cx.focus.current.filter(|k| k.entry == self.entry) {
                        if matches!(key.elem, CONFIRM_CANCEL_ELEM | CONFIRM_CONFIRM_ELEM) {
                            self.confirm_answer(key.elem == CONFIRM_CONFIRM_ELEM, fx);
                        }
                    }
                    return Handled::Yes;
                }
                ScreenEvent::Input(InputEvent { kind: InputKind::Key { key: Key::Back, edge, .. }, .. })
                    if *edge == crate::ui::machine::Edge::Down => {
                    if self.confirm.is_open() {
                        self.confirm_answer(false, fx);
                    }
                    return Handled::Yes;
                }
                ScreenEvent::Input(_) if self.confirm.is_open() => return Handled::Yes,
                _ => {}
            }
        }
        // The entries menu traps its own input while it is open.
        if self.menu_pop.is_open() {
            match ev {
                ScreenEvent::Activate(elem) => { self.menu_activate(*elem, fx); return Handled::Yes; }
                ScreenEvent::PressCommit(_) => {
                    if let Some(key) = cx.focus.current.filter(|k| k.entry == self.entry) {
                        self.menu_activate(key.elem, fx);
                    }
                    return Handled::Yes;
                }
                ScreenEvent::Input(InputEvent { kind: InputKind::Key { key: Key::Back, edge, .. }, .. })
                    if *edge == crate::ui::machine::Edge::Down => {
                    self.menu_pop.dismiss();
                    self.menu_subject = None;
                    self.seat_group(fx, ENTRIES_GROUP);
                    fx.invalidate(Provenance::Input);
                    return Handled::Yes;
                }
                _ => {}
            }
        }
        match ev {
            ScreenEvent::Tick(t) => { self.tick(*t, cx, fx); Handled::Yes }
            ScreenEvent::Enter(_) | ScreenEvent::Uncover => {
                self.request_open(fx);
                fx.invalidate(Provenance::Nav);
                Handled::Yes
            }
            ScreenEvent::StoreChanged(ord, _) if *ord == StoreId::Playlists.ord() => {
                self.sync(cx);
                self.follow_write(cx, fx);
                Handled::Yes
            }
            ScreenEvent::PressHold(_) => {
                if self.page == Page::Entries { self.open_menu(cx, fx) } else { Handled::No }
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
                        // A rejected write is read out over the unchanged list, never silent.
                        if view.is_some_and(|v| v.write_phase == WritePhase::Rejected) {
                            let overlay = StatusOverlay::new(WRITE_READOUT_FRAME,
                                crate::i18n::msg::browse_playlists_write_failed_c(), StatusKind::Failed);
                            overlay.draw_measured(&Env::inert(), p, f.measure);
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
        // The entries context menu, drawn over the page.
        if self.menu_pop.visible() {
            self.menu_pop.scrim(theme::underlay::DIM_COMPACT);
            let mp = self.menu_pop.content_painter(Popover::RISE);
            let r = self.menu_frame(f.measure);
            crate::ui::widgets::panel_ground(mp, r, MENU_PANEL_RAD, f.underlay);
            self.menu_table.draw(mp, r, f.measure);
            for row in 0..self.menu_actions.len() {
                if self.menu_actions[row].is_none() { continue; }
                if let Some(rect) = self.menu_table.row_frame(r, row as i32) {
                    f.stop(mp, Stop { key: crate::ui::machine::FocusKey { entry: self.entry, elem: MENU_ELEM_BASE + row as u32 },
                        rect, rest_rect: rect, clip: r, hover: Hover::Focus, activate: Activate::Press });
                }
            }
        }
        // The confirmation sheet, on top of everything.
        if self.confirm.visible() {
            self.confirm.draw_scrim();
            self.confirm.draw(crate::i18n::msg::settings_cancel_c(),
                crate::i18n::msg::browse_playlists_remove_c(), f.measure);
            if self.confirm.is_open() && self.confirm.settled() {
                let (cancel, destructive) = self.confirm.frames(f.measure);
                for (elem, rect) in [(CONFIRM_CANCEL_ELEM, cancel), (CONFIRM_CONFIRM_ELEM, destructive)] {
                    f.stop(Painter::root(), Stop { key: crate::ui::machine::FocusKey { entry: self.entry, elem },
                        rect, rest_rect: rect, clip: Rect::FULL, hover: Hover::Focus, activate: Activate::Press });
                }
            }
        }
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

    /// An entry with an explicit occurrence — the write commands must name the ROW's occurrence,
    /// not re-derive it.
    fn entry_keyed(id: &str, occurrence: &str) -> PlaylistEntry {
        PlaylistEntry {
            id: id.into(),
            occurrence: occurrence.into(),
            line: id.into(),
            play: Some(crate::jellyfin::playlists::PlayTarget {
                part: format!("src-{id}"),
                vcodec: "h264".into(),
                acodec: "eac3".into(),
            }),
            ..Default::default()
        }
    }

    /// A menu built for the first, a middle and the last entry: rows map to actions, the first
    /// and last move rows are dim and inert at the extremes, and "Quitar" is always destructive
    /// and never the opening row while a move row is on offer.
    #[test]
    fn the_entries_menu_maps_rows_to_actions_and_dims_the_ends() {
        let (mut store, mut screen) = seeded();
        store.install_entries_for_test(vec![
            entry_keyed("1", "o1"), entry_keyed("2", "o2"), entry_keyed("3", "o3"),
        ]);
        let elem = screen.card_at(0).unwrap();
        step(&mut screen, ScreenEvent::Activate(elem), &cx(store.view(), None));
        screen.sync(&cx(store.view(), None));
        let view = store.view();
        let rows = view.current().unwrap();

        // First entry: Mover arriba is dim/inert; Mover abajo and Quitar are live.
        screen.build_menu(0, &rows.entries[0], Some(rows));
        assert_eq!(screen.menu_actions, vec![None, Some(MenuAction::MoveDown), Some(MenuAction::Remove)]);
        assert!(screen.menu_table.sections[0].rows[0].dim);
        assert!(!screen.menu_table.sections[0].rows[1].dim);
        assert!(screen.menu_table.sections[0].rows[2].destructive);
        // The menu never opens on the destructive row: here it opens on Mover abajo.
        assert_eq!(screen.menu_table.sel, 1);

        // Last entry: Mover abajo is dim/inert.
        screen.build_menu(2, &rows.entries[2], Some(rows));
        assert_eq!(screen.menu_actions, vec![Some(MenuAction::MoveUp), None, Some(MenuAction::Remove)]);
        assert!(!screen.menu_table.sections[0].rows[0].dim);
        assert!(screen.menu_table.sections[0].rows[1].dim);
        assert_eq!(screen.menu_table.sel, 0, "the menu opens on the first live row");

        // Middle entry: all three rows live, and the opening row is Mover arriba, never Quitar.
        screen.build_menu(1, &rows.entries[1], Some(rows));
        assert_eq!(screen.menu_actions, vec![Some(MenuAction::MoveUp), Some(MenuAction::MoveDown), Some(MenuAction::Remove)]);
        assert_eq!(screen.menu_table.sel, 0);
    }

    /// PressHold on an entry opens the menu on that row.
    #[test]
    fn press_hold_on_an_entry_opens_the_menu() {
        let (mut store, mut screen) = seeded();
        store.install_entries_for_test(vec![entry_keyed("1", "o1"), entry_keyed("2", "o2")]);
        let elem = screen.card_at(0).unwrap();
        step(&mut screen, ScreenEvent::Activate(elem), &cx(store.view(), None));
        screen.sync(&cx(store.view(), None));
        let focus = crate::ui::machine::FocusKey { entry: EntryId(9), elem: 0 };
        step(&mut screen, ScreenEvent::PressHold(crate::ui::machine::PressId(1)),
            &cx(store.view(), Some(focus)));
        assert!(screen.menu_pop.is_open());
        assert_eq!(screen.menu_subject, Some((0, "o1".to_string())));
    }

    /// A move row hands the store a Move with the row's own occurrence and the destination index;
    /// "Quitar" opens the confirmation and writes nothing yet.
    #[test]
    fn the_menu_rows_emit_the_move_and_open_the_remove_confirmation() {
        let (mut store, mut screen) = seeded();
        store.install_entries_for_test(vec![
            entry_keyed("1", "o1"), entry_keyed("2", "o2"), entry_keyed("3", "o3"),
        ]);
        let elem = screen.card_at(0).unwrap();
        step(&mut screen, ScreenEvent::Activate(elem), &cx(store.view(), None));
        screen.sync(&cx(store.view(), None));
        // Open the menu on the middle entry.
        step(&mut screen, ScreenEvent::PressHold(crate::ui::machine::PressId(1)),
            &cx(store.view(), Some(crate::ui::machine::FocusKey { entry: EntryId(9), elem: 1 })));

        // Mover abajo on entry 1 -> Move to index 2.
        let out = step(&mut screen, ScreenEvent::Activate(MENU_ELEM_BASE + 1), &cx(store.view(), None));
        assert!(out.iter().any(|e| matches!(&e.fx,
            crate::ui::machine::Fx::App(AppFx::Store(StoreId::Playlists,
                StoreCmd::Playlists(PlaylistsCmd::Move { playlist, occurrence, index })))
                if playlist == "a" && occurrence == "o2" && *index == 2)));
        assert!(!screen.menu_pop.is_open(), "acting closes the menu");

        // "Quitar" on entry 0 opens the confirmation and writes nothing.
        step(&mut screen, ScreenEvent::PressHold(crate::ui::machine::PressId(1)),
            &cx(store.view(), Some(crate::ui::machine::FocusKey { entry: EntryId(9), elem: 0 })));
        let out = step(&mut screen, ScreenEvent::Activate(MENU_ELEM_BASE + 2), &cx(store.view(), None));
        assert!(screen.confirm.is_open());
        assert!(!out.iter().any(|e| matches!(&e.fx,
            crate::ui::machine::Fx::App(AppFx::Store(StoreId::Playlists,
                StoreCmd::Playlists(PlaylistsCmd::Remove { .. }))))),
            "no remove is written before the confirmation");
    }

    /// Cancelling the confirmation writes nothing.
    #[test]
    fn cancelling_the_confirmation_does_not_write() {
        let (mut store, mut screen) = seeded();
        store.install_entries_for_test(vec![entry_keyed("1", "o1"), entry_keyed("2", "o2")]);
        let elem = screen.card_at(0).unwrap();
        step(&mut screen, ScreenEvent::Activate(elem), &cx(store.view(), None));
        screen.sync(&cx(store.view(), None));
        step(&mut screen, ScreenEvent::PressHold(crate::ui::machine::PressId(1)),
            &cx(store.view(), Some(crate::ui::machine::FocusKey { entry: EntryId(9), elem: 0 })));
        step(&mut screen, ScreenEvent::Activate(MENU_ELEM_BASE + 2), &cx(store.view(), None));
        assert!(screen.confirm.is_open());

        let out = step(&mut screen,
            ScreenEvent::Input(crate::ui::machine::InputEvent {
                at: Tick::default(), source: crate::ui::machine::Source::Script,
                kind: InputKind::Key { key: Key::Back, sym: 0, wcode: 0,
                    edge: crate::ui::machine::Edge::Down, at_edge: false } }),
            &cx(store.view(), None));
        assert!(!screen.confirm.is_open());
        assert!(!out.iter().any(|e| matches!(&e.fx,
            crate::ui::machine::Fx::App(AppFx::Store(StoreId::Playlists,
                StoreCmd::Playlists(PlaylistsCmd::Remove { .. }))))));
    }

    /// Confirming the removal writes it, with the row's own occurrence.
    #[test]
    fn confirming_the_removal_writes_it() {
        let (mut store, mut screen) = seeded();
        store.install_entries_for_test(vec![entry_keyed("1", "o1"), entry_keyed("2", "o2")]);
        let elem = screen.card_at(0).unwrap();
        step(&mut screen, ScreenEvent::Activate(elem), &cx(store.view(), None));
        screen.sync(&cx(store.view(), None));
        step(&mut screen, ScreenEvent::PressHold(crate::ui::machine::PressId(1)),
            &cx(store.view(), Some(crate::ui::machine::FocusKey { entry: EntryId(9), elem: 0 })));
        step(&mut screen, ScreenEvent::Activate(MENU_ELEM_BASE + 2), &cx(store.view(), None));
        assert!(screen.confirm.is_open());
        let out = step(&mut screen, ScreenEvent::Activate(CONFIRM_CONFIRM_ELEM), &cx(store.view(), None));
        assert!(!screen.confirm.is_open());
        assert!(out.iter().any(|e| matches!(&e.fx,
            crate::ui::machine::Fx::App(AppFx::Store(StoreId::Playlists,
                StoreCmd::Playlists(PlaylistsCmd::Remove { playlist, occurrence })))
                if playlist == "a" && occurrence == "o1")));
    }
}
