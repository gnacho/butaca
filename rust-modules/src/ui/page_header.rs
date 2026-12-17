//! The mockup header for the Settings pages that wear their own bar (Perfil y servidor and the
//! Añadir servidor / Conexión rápida forms): Back, Home, the page title, Search, the profile
//! avatar and the clock, all on the mockup's own line and margins.

use crate::ui::machine::{EntryId, Host};
use crate::ui::screen::{Activate, DrawFrame, Hover, Stop};
use crate::ui::{fmt, icons, theme, widgets, Painter, Rect};

/// The page content's left and right margin on these pages (the mockup's 33px at 1412 wide).
pub(crate) const MARGIN_X: f32 = 48.0;
/// The mockup's header discs (50px at 1412 wide).
pub(crate) const DISC_D: f32 = 68.0;
pub(crate) const TOP_Y: f32 = 19.0;
pub(crate) const CENTER_Y: f32 = TOP_Y + DISC_D * 0.5;
pub(crate) const BACK: Rect = Rect::new(45.0, TOP_Y, DISC_D, DISC_D);
pub(crate) const HOME: Rect = Rect::new(127.0, TOP_Y, DISC_D, DISC_D);
pub(crate) const TITLE_X: f32 = 234.0;
pub(crate) const TITLE_SZ: i32 = 32;
pub(crate) const SEARCH: Rect = Rect::new(1634.0, TOP_Y, DISC_D, DISC_D);
pub(crate) const AVATAR: Rect = Rect::new(1722.0, TOP_Y, DISC_D, DISC_D);
/// The clock's right edge (the mockup's 1390px at 1412 wide) and box.
pub(crate) const CLOCK_RIGHT: f32 = 1890.0;
pub(crate) const CLOCK_SZ: i32 = 28;
/// The subtitle line's centre and size.
pub(crate) const SUBTITLE_CY: f32 = 154.0;
pub(crate) const SUBTITLE_SZ: i32 = 28;

pub(crate) const SEARCH_ELEM: u32 = crate::ui::dispatch::STRIP_BASE + 3;
pub(crate) const AVATAR_ELEM: u32 = crate::ui::dispatch::STRIP_BASE + 4;

pub(crate) fn clock_frame() -> Rect {
    Rect::new(CLOCK_RIGHT - 96.0, TOP_Y, 96.0, DISC_D)
}

fn draw_run(p: Painter, text: &str, rect: Rect, sz: i32, ink: [f32; 4], bold: bool) {
    let Ok(cs) = std::ffi::CString::new(text) else { return };
    let mut label = crate::ui::label::Label::new(cs.as_ptr(), sz, ink)
        .v(crate::ui::label::VAlign::Middle);
    if bold { label = label.face(crate::text::FontRole::InterfaceMedium); }
    label.draw(p, rect);
}

pub(crate) fn draw_title(p: Painter, text: &str) {
    draw_run(p, text, Rect::new(TITLE_X, TOP_Y, 1280.0, DISC_D), TITLE_SZ, theme::TEXT_PRIMARY, true);
}

pub(crate) fn draw_subtitle(p: Painter, text: &str, ink: [f32; 4]) {
    let Ok(cs) = std::ffi::CString::new(text) else { return };
    crate::ui::label::Label::new(cs.as_ptr(), SUBTITLE_SZ, ink)
        .face(crate::text::FontRole::InterfaceSubTight)
        .v(crate::ui::label::VAlign::Middle)
        .draw(p, Rect::new(MARGIN_X, SUBTITLE_CY - 24.0, 1920.0 - 2.0 * MARGIN_X, 48.0));
}

/// The top-right clock on the mockup's own line. Pages without the shared bar draw it themselves.
pub(crate) fn draw_clock(p: Painter) {
    if !crate::route::show_clock() { return; }
    let Some(min) = fmt::wall_minutes() else { return };
    let text = fmt::wall_clock(min);
    let Ok(cs) = std::ffi::CString::new(text) else { return };
    crate::ui::label::Label::new(cs.as_ptr(), CLOCK_SZ, theme::CHROME_MUTED)
        .face(crate::text::FontRole::Clock)
        .h(crate::ui::label::HAlign::Right)
        .v(crate::ui::label::VAlign::Middle)
        .draw(p, clock_frame());
}

fn draw_search_disc(p: Painter, lit: bool) {
    let r = SEARCH;
    let fill = if lit { theme::accent() } else { theme::with_a(theme::CHROME_TEXT, 0.08) };
    let ink = if lit { theme::ink_on_accent() } else { theme::CHROME_TEXT };
    p.rect(r, r.w * 0.5, fill, fill, 0.0);
    let isz = 30.0f32;
    icons::draw(p, icons::Icon::Search,
        Rect::new(r.x + (r.w - isz) * 0.5, r.y + (r.h - isz) * 0.5, isz, isz), ink);
}

fn initial_of(name: &str) -> String {
    name.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default()
}

/// The signed-in profile's avatar disc (photo when it has one, initial otherwise).
pub(crate) fn draw_avatar(p: Painter, r: Rect, focused: bool) {
    let cur = crate::server::session::current();
    let account = crate::server::session::peek().account(cur.as_ref());
    let label = account.name.clone()
        .unwrap_or_else(|| crate::i18n::msg::settings_account_title().to_string());
    let initial = initial_of(&label);
    let mut drew = false;
    if let Some(user) = cur.as_ref() {
        if !user.thumb.is_empty() {
            let (t, tw, th) = widgets::resolve_tex_wh_on(
                crate::registry::current(), &user.thumb, 128, 128, 0);
            if t != 0 {
                let uv = r.cover_uv(tw, th, crate::ui::Crop::Centre);
                p.tex_stroked(t, uv, r, r.w * 0.5, theme::TINT_WHITE, 0.0);
                drew = true;
            }
        }
    }
    if !drew {
        p.rect_rimmed_w(
            r,
            r.w * 0.5,
            theme::CHROME_AVATAR_TOP,
            theme::CHROME_AVATAR_BOT,
            theme::CHROME_AVATAR_RIM,
            0.0,
            theme::CHROME_AVATAR_RIM_W,
        );
        if initial.is_empty() {
            icons::draw(p, icons::Icon::User, r.inset(16.0), theme::TEXT_SECONDARY);
        } else if let Ok(cs) = std::ffi::CString::new(initial) {
            let sz = (r.w * 0.36).round() as i32;
            let ty = crate::text::text_vcenter_y(sz, 1, r.cy());
            p.text_role(crate::text::FontRole::Avatar, cs.as_ptr(), r.cx(), ty, sz, theme::CHROME_AVATAR_INK, 1, 0);
        }
    }
    if focused {
        p.rring(r.inset(-3.0), r.w * 0.5 + 3.0, 3.0, theme::CARD_FOCUS_RING);
    }
}

fn stop<H: Host<Elem = u32>>(f: &mut DrawFrame<'_, '_, H>, entry: EntryId, elem: u32, rect: Rect) {
    f.stop(f.painter, Stop {
        key: crate::ui::machine::FocusKey { entry, elem },
        rect,
        rest_rect: rect,
        clip: Rect::FULL,
        hover: Hover::Focus,
        activate: Activate::Direct,
    });
}

/// Draws the whole header and registers the four stops. `draw_clock` is false on pages whose
/// clock the dispatcher draws as `Chrome::Clock` (the Settings surface pages) and true on app
/// routes that carry no chrome (`Login` in add-server mode).
pub(crate) fn draw<H: Host<Elem = u32>>(
    f: &mut DrawFrame<'_, '_, H>,
    entry: EntryId,
    title: &str,
    draw_clock_here: bool,
) {
    let p = f.painter;
    let focus = f.focus.current.map(|k| k.elem);
    widgets::draw_back_control_at(p, focus == Some(crate::screens::registry::HEADER_CRUMB), BACK);
    stop(f, entry, crate::screens::registry::HEADER_CRUMB, BACK);

    widgets::draw_own_disc(p, focus == Some(crate::screens::registry::HEADER_HOME), icons::Icon::Home, HOME);
    stop(f, entry, crate::screens::registry::HEADER_HOME, HOME);

    draw_title(p, title);

    draw_search_disc(p, focus == Some(SEARCH_ELEM));
    stop(f, entry, SEARCH_ELEM, SEARCH);

    draw_avatar(p, AVATAR, focus == Some(AVATAR_ELEM));
    stop(f, entry, AVATAR_ELEM, AVATAR);

    if draw_clock_here {
        draw_clock(p);
    }
}
