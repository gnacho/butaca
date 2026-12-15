//! The Jellyfin flavor's **server picker** — a table page of the Settings surface, one row per
//! configured server (name + URL), the active one checked. OK on a row signs in against that
//! server and makes it active; the store reset and navigation are the loop's, requested through
//! [`LoopReq::JfSwitchServer`] exactly as the root's other door rows reach the loop (§2.1: a
//! screen names no `Route`).
//!
//! Modeled on `screens::legal::LegalIndex` (a list of rows, OK activates, BACK pops the surface's
//! own stack) and `screens::settings::LanguagePage` (the `.checked` active marker).
use std::borrow::Cow;

use crate::jellyfin::boot::ServerEntry;
use crate::ui::frame::Budget;
use crate::ui::machine::{
    Canon, Cx, Effects, EntryId, FocusKey, Fx, GroupId, Handled, Key, LogicalState, Machine,
    NavOpKind,
};
use crate::ui::screen::{
    Activate, At, AxisMask, Dir, DrawFrame, EdgeRule, ElemKind, FocusSource, Focusable,
    GroupKind, GroupSpec, HitSource, Hover, Placed, RenderStrategy, Screen, ScreenEvent, Seat,
    Step, Stop,
};
use crate::ui::table::{Row, Section, TableView};
use crate::ui::{theme, Painter, Rect};

use super::family::InnerHost;
use super::registry::{AppFx, LoopReq};

/// The mockup's page metrics: rows under the 40px title, 72 in from each edge, 110 high.
const ROW_TOP: f32 = 246.0;
const ROW_H: f32 = 110.0;
const MARGIN: f32 = 72.0;

fn row_rect(i: usize) -> Rect {
    Rect::new(MARGIN, ROW_TOP + ROW_H * i as f32, 1920.0 - 2.0 * MARGIN, ROW_H)
}

/// One text at a rect, cap-top; 600 for the headings, as the mockup sets them.
fn draw_run(p: Painter, text: &str, rect: Rect, sz: std::os::raw::c_int, ink: [f32; 4], bold: bool) {
    let Ok(cs) = std::ffi::CString::new(text) else { return };
    let mut label = crate::ui::label::Label::new(cs.as_ptr(), sz, ink)
        .v(crate::ui::label::VAlign::CapTop);
    if bold { label = label.face(crate::text::FontRole::InterfaceMedium); }
    label.draw(p, rect);
}

fn focus_outline(p: Painter, rect: Rect) {
    const RING: f32 = theme::CONTROL_FOCUS_W;
    let col = theme::CONTROL_FOCUS_OUTLINE;
    let f = rect.inset(-(theme::CONTROL_FOCUS_OFFSET + RING));
    p.rect(Rect::new(f.x, f.y, f.w, RING), 0.0, col, col, 0.0);
    p.rect(Rect::new(f.x, f.y + f.h - RING, f.w, RING), 0.0, col, col, 0.0);
    p.rect(Rect::new(f.x, f.y + RING, RING, f.h - 2.0 * RING), 0.0, col, col, 0.0);
    p.rect(Rect::new(f.x + f.w - RING, f.y + RING, RING, f.h - 2.0 * RING), 0.0, col, col, 0.0);
}

pub(crate) struct ServersPage {
    entry: EntryId,
    table: TableView,
    state: ServersState,
    /// How many server rows the table has — the picker's index → server mapping. A switch request
    /// names a LIST index, so the row position is the index the loop resolves.
    count: usize,
}

struct ServersState {
    sel: i32,
}

impl LogicalState for ServersState {
    fn write(&self, w: &mut Canon) {
        w.u32(self.sel as u32);
    }
    fn probe(&self, out: &mut String) {
        out.push_str(&format!("servers sel={}", self.sel));
    }
}

impl ServersPage {
    pub(crate) fn new(entry: EntryId) -> Self {
        let (servers, active) = match crate::jellyfin::boot::load_servers() {
            Some(list) => (list.servers, list.active),
            None => (Vec::new(), 0),
        };
        Self::with_servers(entry, servers, active)
    }

    /// Build the page from an explicit list — the filesystem read is `new`'s, this is the pure
    /// half the tests drive.
    fn with_servers(entry: EntryId, servers: Vec<ServerEntry>, active: usize) -> Self {
        let count = servers.len();
        let sections = Self::sections(&servers, active);
        let mut table = TableView::new();
        table.compact = false;
        table.header_ink = theme::TEXT_READING;
        table.set_sections(sections, 0, false);
        table.list_focused = true;
        Self {
            entry,
            table,
            state: ServersState { sel: 0 },
            count,
        }
    }

    /// One section of server rows (the account name labels it, the URL is the detail, the active
    /// one carries the check), then a separate section with the *Add by password* row that starts
    /// the password sign-in form in add-server mode. Two doors to a second server, kept apart: the
    /// Settings root's Quick Connect row, and this password row.
    ///
    /// **Cambiar servidor o perfil** (2026-12-14): each row is one profile ON one server (the
    /// account name labels it, the URL is the detail), so this page is where both are changed.
    /// The two ways to add one follow — by password and by Quick Connect. Signing out moved back
    /// to the Settings root, where it is red and asks first: a destructive row on a picker was one
    /// D-pad slip from a sign-out.
    fn sections(servers: &[ServerEntry], active: usize) -> Vec<Section> {
        let mut servers_section = Section::new("");
        for (i, server) in servers.iter().enumerate() {
            servers_section = servers_section.row(
                Row::new(server.user.clone())
                    .detail(server.url.clone())
                    .checked(i == active),
            );
        }
        let add_section = Section::new("").row(
            Row::new(crate::i18n::msg::settings_servers_add_password())
                .detail(crate::i18n::msg::settings_servers_add_password_detail())
                .chevron(true),
        );
        let quick_section = Section::new("").row(
            Row::new(crate::i18n::msg::settings_servers_quick())
                .detail(crate::i18n::msg::settings_servers_quick_detail())
                .chevron(true),
        );
        vec![servers_section, add_section, quick_section]
    }

    fn activate(&mut self, row: i32, fx: &mut Effects<'_, InnerHost>) {
        if row >= 0 && (row as usize) < self.count {
            fx.push(Fx::App(AppFx::Loop(LoopReq::JfSwitchServer(row as usize))));
        } else if row as usize == self.count {
            // The *Add by password* row, the flat index right after the server rows.
            fx.push(Fx::App(AppFx::Loop(LoopReq::JfAddServer)));
        } else if row as usize == self.count + 1 {
            // *Conexión rápida*, last: the code-based add, over this page.
            fx.push(Fx::App(AppFx::Loop(LoopReq::JfQuickConnect)));
        }
    }

    fn n_rows(&self) -> i32 {
        self.table.n_rows().max(0)
    }
}

impl Machine<InnerHost> for ServersPage {
    type Ev = ScreenEvent<InnerHost>;
    fn step(
        &mut self,
        ev: &Self::Ev,
        cx: &Cx<'_, InnerHost>,
        fx: &mut Effects<'_, InnerHost>,
    ) -> Handled {
        match ev {
            ScreenEvent::FocusMoved { to, .. } => {
                if (to.elem as i32) < self.n_rows() {
                    self.state.sel = to.elem as i32;
                }
                Handled::Yes
            }
            ScreenEvent::Activate(e) => {
                self.activate(*e as i32, fx);
                Handled::Yes
            }
            ScreenEvent::Input(crate::ui::machine::InputEvent {
                kind:
                    crate::ui::machine::InputKind::Key {
                        key: Key::Right,
                        at_edge: true,
                        ..
                    },
                ..
            }) => {
                // rule 8: RIGHT on a row that opens nested content enters it, exactly as OK does
                if let Some(k) = cx.focus.current {
                    if self.table.row_opens(k.elem as i32) {
                        self.activate(k.elem as i32, fx);
                    }
                }
                Handled::Yes
            }
            _ => Handled::No,
        }
    }
}

impl Focusable<InnerHost> for ServersPage {
    fn groups(&self, _cx: &Cx<'_, InnerHost>, out: &mut Vec<GroupSpec>) {
        let n = self.n_rows() as usize;
        out.push(GroupSpec {
            id: GroupId(0),
            kind: GroupKind::Column,
            seat: Seat::First,
            reachable: AxisMask::BOTH,
            edge: [EdgeRule::Geometric, EdgeRule::Geometric, EdgeRule::Nav(NavOpKind::Back), EdgeRule::Screen],
            extent: Rect::new(MARGIN, ROW_TOP, 1920.0 - 2.0 * MARGIN, n as f32 * ROW_H),
            len: n,
            elem: ElemKind::Bare,
        });
    }
    fn group_of(&self, key: &u32, _cx: &Cx<'_, InnerHost>) -> Option<GroupId> {
        (*key < self.n_rows() as u32).then_some(GroupId(0))
    }
    fn neighbour(&self, key: FocusKey<u32>, dir: Dir, _cx: &Cx<'_, InnerHost>) -> Step<u32> {
        let delta = match dir {
            Dir::Up => -1,
            Dir::Down => 1,
            _ => return Step::Edge,
        };
        let next = key.elem as i32 + delta;
        if next >= 0 && next < self.n_rows() {
            Step::Move(FocusKey { entry: key.entry, elem: next as u32 })
        } else {
            Step::Edge
        }
    }
    fn place(&self, key: &u32, _cx: &Cx<'_, InnerHost>, _at: At) -> Option<Placed> {
        let i = *key as i32;
        if i < 0 || i >= self.n_rows() {
            return None;
        }
        let rect = row_rect(i as usize);
        Some(Placed { rect, rest_rect: rect, clip: Rect::new(460.0, crate::ui::widgets::TOP_BAR_H, 1460.0, 1080.0 - crate::ui::widgets::TOP_BAR_H), index: Some(*key) })
    }
    fn reconcile(&self, want: FocusKey<u32>, _cx: &Cx<'_, InnerHost>) -> FocusKey<u32> {
        if want.elem >= crate::screens::registry::BAND {
            return want;
        }
        let n = self.n_rows().max(1) as u32;
        FocusKey { entry: want.entry, elem: want.elem.min(n - 1) }
    }
    fn seat(&self, g: GroupId, from: Placed, _cx: &Cx<'_, InnerHost>) -> FocusKey<u32> {
        let _ = g;
        let n = self.n_rows().max(0) as usize;
        let row = ((from.rect.cy() - ROW_TOP) / ROW_H).floor().clamp(0.0, (n.max(1) - 1) as f32);
        FocusKey { entry: self.entry, elem: row as u32 }
    }
}

impl Screen<InnerHost> for ServersPage {
    fn name(&self) -> &'static str {
        "servers"
    }
    fn state(&self) -> &dyn LogicalState {
        &self.state
    }
    fn crumb(&self, _cx: &Cx<'_, InnerHost>) -> Option<Cow<'_, str>> {
        Some(Cow::Borrowed(crate::i18n::msg::settings_title()))
    }
    fn back_control(&self, _cx: &Cx<'_, InnerHost>) -> Option<Rect> {
        Some(crate::ui::widgets::back_control_frame())
    }
    fn prepare(&mut self, _b: &mut Budget, _cx: &Cx<'_, InnerHost>) {}
    fn draw(&mut self, f: &mut DrawFrame<'_, '_, InnerHost>) {
        let p = f.painter;
        crate::ui::widgets::draw_back_control(p, crate::ui::widgets::back_control_focused(f));
        crate::ui::widgets::back_control_stop(f, self.entry, crate::screens::registry::HEADER_CRUMB);
        draw_run(
            p,
            crate::i18n::msg::settings_servers_switch(),
            Rect::new(MARGIN, 167.0, 1920.0 - 2.0 * MARGIN, 48.0),
            40,
            theme::TEXT_PRIMARY,
            true,
        );
        let line = theme::with_a(theme::CHROME_TEXT, 0.1);
        let dim = theme::with_a(theme::CHROME_TEXT, 0.65);
        let rows: Vec<&Row> = self.table.sections.iter().flat_map(|s| s.rows.iter()).collect();
        let _clip = f.clip(p, Rect::new(0.0, crate::ui::widgets::TOP_BAR_H, 1920.0, 1080.0 - crate::ui::widgets::TOP_BAR_H));
        for (i, row) in rows.iter().enumerate() {
            let rect = row_rect(i);
            p.rect(Rect::new(rect.x, rect.y, rect.w, 1.0), 0.0, line, line, 0.0);
            let focused = f.cx.focus.current == Some(FocusKey { entry: self.entry, elem: i as u32 });
            if focused {
                focus_outline(p, rect);
            }
            draw_run(p, &row.label, Rect::new(rect.x, rect.y + 29.0, rect.w - 120.0, 26.0), 26, theme::TEXT_PRIMARY, false);
            if !row.detail.is_empty() {
                draw_run(p, &row.detail, Rect::new(rect.x, rect.y + 69.0, rect.w - 120.0, 20.0), 20, dim, false);
            }
            let mid = rect.y + 19.0 + 73.0 * 0.5;
            let mut x = rect.x + rect.w;
            if let Some(icon) = row.ticon {
                let isz = 24.0;
                x -= isz;
                crate::ui::icons::draw(p, icon, Rect::new(x, mid - isz * 0.5, isz, isz), theme::CHROME_TEXT);
            }
            if row.checked {
                let isz = 26.0;
                x -= isz;
                crate::ui::icons::draw(p, crate::ui::icons::Icon::Check, Rect::new(x, mid - isz * 0.5, isz, isz), theme::accent());
            }
            f.stop(
                p,
                Stop {
                    key: FocusKey { entry: self.entry, elem: i as u32 },
                    rect,
                    rest_rect: rect,
                    clip: Rect::new(0.0, crate::ui::widgets::TOP_BAR_H, 1920.0, 1080.0 - crate::ui::widgets::TOP_BAR_H),
                    hover: Hover::Focus,
                    activate: Activate::Direct,
                },
            );
        }
    }
    fn render(&self) -> RenderStrategy {
        RenderStrategy::Page
    }
    fn focus_source(&self) -> FocusSource {
        FocusSource::Engine
    }
    fn hit_source(&self) -> HitSource {
        HitSource::Engine
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::machine::{InstanceId, MachineId};
    use crate::ui::present::Present;

    fn server(url: &str, user: &str) -> ServerEntry {
        ServerEntry {
            url: url.to_string(),
            user: user.to_string(),
            password: None,
            token: Some("tok".to_string()),
            device_id: Some("dev".to_string()),
        }
    }

    /// The picker builds one row per configured server (the active one checked) plus a trailing
    /// *Add by password* row in its own section.
    #[test]
    fn the_picker_builds_one_row_per_configured_server() {
        let page = ServersPage::with_servers(
            EntryId(0),
            vec![server("http://10.0.0.2:8096", "gleb"), server("http://10.0.0.3:8096", "kid")],
            1,
        );
        assert_eq!(page.count, 2);
        let rows: Vec<_> = page.table.sections.iter().flat_map(|s| &s.rows).collect();
        assert_eq!(rows.len(), 4, "two server rows, then the two ways to add one");
        assert_eq!(rows[0].label, "gleb");
        assert_eq!(rows[0].detail, "http://10.0.0.2:8096");
        assert!(!rows[0].checked);
        assert_eq!(rows[1].label, "kid");
        assert!(rows[1].checked, "the active server carries the check");
        assert_eq!(rows[2].label, crate::i18n::msg::settings_servers_add_password());
        assert!(rows[2].ticon.is_some(), "the add row wears the drill-in chevron");
        assert_eq!(rows[3].label, crate::i18n::msg::settings_servers_quick());
        assert!(rows.iter().all(|row| !row.destructive), "signing out lives on the Settings root");
    }

    /// A switch request names the list index of the pressed row.
    #[test]
    fn activating_a_row_requests_a_switch_to_that_index() {
        let mut page = ServersPage::with_servers(
            EntryId(0),
            vec![server("http://10.0.0.2:8096", "a"), server("http://10.0.0.3:8096", "b")],
            0,
        );
        let mut out = Vec::new();
        let mut present = Present::new();
        let mut fx = Effects::new(&mut out, MachineId::Instance(InstanceId(0)), &mut present);
        page.activate(1, &mut fx);
        let reqs: Vec<_> = out
            .iter()
            .filter_map(|st| match &st.fx {
                Fx::App(AppFx::Loop(req)) => Some(*req),
                _ => None,
            })
            .collect();
        assert_eq!(reqs, vec![LoopReq::JfSwitchServer(1)]);
    }

    /// The trailing row starts the password add-server flow, distinct from a switch.
    #[test]
    fn activating_the_add_row_requests_the_password_add_server_flow() {
        let mut page = ServersPage::with_servers(
            EntryId(0),
            vec![server("http://10.0.0.2:8096", "a"), server("http://10.0.0.3:8096", "b")],
            0,
        );
        let mut out = Vec::new();
        let mut present = Present::new();
        let mut fx = Effects::new(&mut out, MachineId::Instance(InstanceId(0)), &mut present);
        page.activate(2, &mut fx); // the row right after the two server rows
        let reqs: Vec<_> = out
            .iter()
            .filter_map(|st| match &st.fx {
                Fx::App(AppFx::Loop(req)) => Some(*req),
                _ => None,
            })
            .collect();
        assert_eq!(reqs, vec![LoopReq::JfAddServer]);
    }

    /// The row after *Add by password* is Quick Connect.
    #[test]
    fn activating_the_last_row_requests_quick_connect() {
        let mut page = ServersPage::with_servers(
            EntryId(0),
            vec![server("http://10.0.0.2:8096", "a"), server("http://10.0.0.3:8096", "b")],
            0,
        );
        let mut out = Vec::new();
        let mut present = Present::new();
        let mut fx = Effects::new(&mut out, MachineId::Instance(InstanceId(0)), &mut present);
        page.activate(3, &mut fx); // two server rows, the add row, then Quick Connect
        let reqs: Vec<_> = out
            .iter()
            .filter_map(|st| match &st.fx {
                Fx::App(AppFx::Loop(req)) => Some(*req),
                _ => None,
            })
            .collect();
        assert_eq!(reqs, vec![LoopReq::JfQuickConnect]);
    }
}
