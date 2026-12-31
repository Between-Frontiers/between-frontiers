//! Screens. Each one draws with `bf_ui_kit` components only and returns a transition.

pub mod agenda_decisions;
pub mod agreements;
pub mod budget;
pub mod build_lens;
pub mod campaign;
pub mod country_find;
pub mod country_panel;
pub mod crisis;
pub mod debt;
pub mod defence_folder;
pub mod defence_strip;
pub mod defence_table;
pub mod demand;
pub mod desk;
pub mod economic_crisis;
pub mod economy;
pub mod embargo;
pub mod fleet;
pub mod folder_offer;
pub mod folders_overview;
pub mod folders_rail;
pub mod forces;
pub mod fronts;
pub mod game;
pub mod gold;
pub mod gold_decision;
pub mod goods_table;
pub mod gov_ui;
pub mod governing;
pub mod government;
pub mod history;
pub mod hud_edit;
pub mod influence;
pub mod issuance;
pub mod journal;
pub mod keys_editor;
pub mod keys_sheet;
pub mod law_decree;
pub mod law_hold;
pub mod law_term;
pub mod law_votes;
pub mod laws;
pub mod ledger;
pub mod lens_panel;
pub mod levers;
pub mod liberate;
pub mod lines_map;
pub mod list_tools;
pub mod loading;
pub mod loans;
pub mod map_menu;
pub mod map_pick;
pub mod menu;
pub mod method_sheet;
pub mod methods;
pub mod migration_law;
pub mod money;
pub mod money_folder;
pub mod monuments;
pub mod mood_chart;
pub mod notices;
pub mod nuclear;
pub mod occupation;
pub mod orders;
pub mod outliner;
pub mod payroll;
pub mod pen;
pub mod pick;
pub mod population;
pub mod primary;
pub mod propaganda;
pub mod relations;
pub mod research;
pub mod research_folder;
pub mod research_order;
pub mod research_queue;
mod research_way;
pub mod resettle;
pub mod saves;
pub mod scorch;
pub mod sea_lens;
pub mod seek;
pub mod settings;
pub mod shortcuts_chip;
pub mod state_panel;
pub mod state_sale;
pub mod states_table;
pub mod status;
mod supply_terms;
pub mod tariff_goods;
pub mod tariffs;
pub mod tax_folder;
pub mod tech_unlocks;
pub mod tiles;
pub mod top_bar;
pub mod trade;
pub mod trade_folder;
pub mod trade_lens;
pub mod treasury_folder;
pub mod treaty_meter;
mod treaty_sheet;
pub mod treaty_table;
pub mod troops;
pub mod war;
pub mod war_economy;
pub mod works;
pub mod works_folder;
pub mod works_lines;
pub mod works_order;
pub mod works_queue;
pub mod works_weights;

use egui::{Rect, Ui, UiBuilder};

use crate::app::{Shared, Transition};
use crate::hud::{FolderRoom, Moved};
use crate::map::MapMode;

pub enum Screen {
    Menu,
    Settings(Box<Screen>),
    Saves(Box<saves::State>),
    Pick(Box<pick::State>),
    /// A campaign being opened.
    Loading(Box<loading::State>),
    Game(Box<game::State>),
}

pub fn show(
    screen: &mut Screen,
    shared: &mut Shared,
    ui: &mut Ui,
    rect: Rect,
) -> Option<Transition> {
    match screen {
        Screen::Menu => menu::show(shared, ui, rect),
        Screen::Settings(back) => {
            // Settings open over whatever was behind them; only the map backdrop is redrawn.
            let backdrop = !matches!(**back, Screen::Game(_));
            if backdrop {
                backdrop_map(shared, ui, rect, 0.0);
            }
            let done = settings::show(shared, ui, rect);
            if done {
                let back = std::mem::replace(&mut **back, Screen::Menu);
                *screen = back;
                if let Some(v) = &mut shared.map_view {
                    v.camera = None;
                }
            }
            None
        }
        Screen::Saves(state) => saves::show(state, shared, ui, rect),
        Screen::Pick(state) => pick::show(state, shared, ui, rect),
        Screen::Loading(state) => loading::show(state, shared, ui, rect),
        Screen::Game(state) => game::show(state, shared, ui, rect),
    }
}

/// The world map drifting behind menus, darkened toward the left where the menu sits.
pub fn backdrop_map(shared: &mut Shared, ui: &mut Ui, rect: Rect, extra_dim: f32) {
    let i18n = &shared.i18n;
    if let Some((map, view, world)) = match (&shared.map, &mut shared.map_view, &shared.world) {
        (Some(m), Some(v), Some(w)) => Some((m, v, w)),
        _ => None,
    } {
        let names = |c: usize| crate::text::country_name(i18n, world.countries[c].tag());
        view.show(ui, rect, map, world, &names, MapMode::Backdrop);
    }
    // Left-to-right shade so text on the left stays readable over any country colour.
    let mut mesh = egui::Mesh::default();
    let a = bf_ui_kit::tokens::color::backdrop_shade;
    let mid = rect.left() + rect.width() * 0.62;
    for (x0, x1, c0, c1) in [
        (rect.left(), mid, a(0.92), a(0.25 + extra_dim)),
        (mid, rect.right(), a(0.25 + extra_dim), a(0.15 + extra_dim)),
    ] {
        let base = mesh.vertices.len() as u32;
        mesh.colored_vertex(egui::pos2(x0, rect.top()), c0);
        mesh.colored_vertex(egui::pos2(x1, rect.top()), c1);
        mesh.colored_vertex(egui::pos2(x1, rect.bottom()), c1);
        mesh.colored_vertex(egui::pos2(x0, rect.bottom()), c0);
        mesh.add_triangle(base, base + 1, base + 2);
        mesh.add_triangle(base, base + 2, base + 3);
    }
    ui.painter().add(mesh);
}

/// A child Ui confined to `rect`.
/// Scrolls the enclosing scroll area by most of a page when the player asks by key
/// (`window.scroll_down`, `window.scroll_up`). Call it inside the scroll area's body.
pub fn scroll_keys(ui: &mut Ui) {
    let page = ui.clip_rect().height() * 0.8;
    if crate::keys::fired(ui.ctx(), crate::keys::id::SCROLL_DOWN) {
        ui.scroll_with_delta(egui::vec2(0.0, -page));
    }
    if crate::keys::fired(ui.ctx(), crate::keys::id::SCROLL_UP) {
        ui.scroll_with_delta(egui::vec2(0.0, page));
    }
}

pub fn region<R>(ui: &mut Ui, rect: Rect, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.scope_builder(UiBuilder::new().max_rect(rect), add).inner
}

/// Rectangle of `size` centred in `outer`.
pub fn centered(outer: Rect, size: egui::Vec2) -> Rect {
    Rect::from_center_size(
        outer.center(),
        size.min(outer.size() - egui::vec2(32.0, 32.0)),
    )
}

const WINDOW_GRIP: f32 = 18.0;
/// Where the mark a window is taken by answers, at the middle of the top of its sheet.
const WINDOW_HANDLE: egui::Vec2 = egui::vec2(88.0, 13.0);

fn window_id() -> egui::Id {
    egui::Id::unique("bf-window-drawn")
}

/// Keeps where the window of this frame lies, for [`window_drawn`], and the room it is in, for its
/// grip.
fn keep_window(ctx: &egui::Context, rect: Rect, room: FolderRoom) {
    let now = ctx.cumulative_frame_nr();
    ctx.data_mut(|d| {
        d.insert_temp(window_id(), (now, rect));
        d.insert_temp(window_id(), room);
    });
}

/// Where the folder or the window drawn earlier in this frame lies.
pub(crate) fn window_drawn(ctx: &egui::Context) -> Option<Rect> {
    let (frame, rect): (u64, Rect) = ctx.data(|d| d.get_temp(window_id()))?;
    (frame == ctx.cumulative_frame_nr()).then_some(rect)
}

/// A window the player moves by any part that is not a control: paints its background, blocks the
/// map under it and returns its rectangle. Call [`window_grip`] after the window's content.
pub fn window_frame(
    ui: &mut Ui,
    i18n: &bf_i18n::I18n,
    key: &str,
    room: FolderRoom,
    place: &mut crate::hud::WindowPlace,
    want: egui::Vec2,
) -> (Rect, bool) {
    let rect = room.rect(place, want);
    crate::keys::cover(ui, rect);
    let off = rect.min - room.corner;
    keep_window(ui.ctx(), rect, room);
    sheet(ui, rect, key);
    let moved = window_hold(ui, i18n, key, (rect, None), off, place);
    (rect, moved)
}

/// [`window_frame`] drawn as a paper folder: the tabs go over its card. The map shows, and takes
/// the pointer, beside the tabs.
pub fn window_folder(
    ui: &mut Ui,
    i18n: &bf_i18n::I18n,
    key: &str,
    room: FolderRoom,
    place: &mut crate::hud::WindowPlace,
    want: egui::Vec2,
) -> (Rect, bf_ui_kit::dossier::Folder, bool) {
    let rect = room.rect(place, want);
    crate::keys::cover(ui, rect);
    let off = rect.min - room.corner;
    keep_window(ui.ctx(), rect, room);
    let folder = bf_ui_kit::dossier::Folder::of(rect);
    folder.paint(ui);
    mark_frame(ui, rect, key);
    let tab = bf_ui_kit::dossier::blank_tab(ui, folder.tabs);
    let body = (folder.card, Some(tab));
    let moved = window_hold(ui, i18n, key, body, off, place);
    (rect, folder, moved)
}

/// Blocks the map under a window, its `body` and the tab over it, and moves the window, its top left
/// corner now `off` the default middle of its top, by whatever in it is not a control: its paper,
/// its edge, its page tabs and the mark at its top, which puts it back with two clicks. True when a
/// move just ended. Called before the window's content.
pub(crate) fn window_hold(
    ui: &mut Ui,
    i18n: &bf_i18n::I18n,
    key: &str,
    (body, tab): (Rect, Option<Rect>),
    off: egui::Vec2,
    place: &mut crate::hud::WindowPlace,
) -> bool {
    let both = egui::Sense::click_and_drag();
    let id = ui.make_persistent_id((key, "block"));
    let block = ui.interact(body, id, both);
    let tab = tab.map(|t| ui.interact(t, id.with("tab"), both));
    // In the middle of what shows of a window partly off the screen.
    let middle = body.intersect(ui.ctx().content_rect()).center().x;
    let top = egui::pos2(middle - WINDOW_HANDLE.x / 2.0, body.top());
    let handle = Rect::from_min_size(top, WINDOW_HANDLE);
    let handle = ui.interact(handle, id.with("handle"), both);
    let parts: Vec<&egui::Response> = [&block, &handle].into_iter().chain(&tab).collect();
    // Where it was when pressed, and whether it moved since.
    if bf_ui_kit::window_pressed(ui, &parts) {
        ui.data_mut(|d| d.insert_temp(id, (off, false)));
    }
    let held: Option<(egui::Vec2, bool)> = ui.data(|d| d.get_temp(id));
    let dragged = held.is_some() && parts.iter().any(|p| p.dragged());
    if let (true, Some((from, moved))) = (dragged, held)
        && let Some(by) = ui.input(|i| i.pointer.total_drag_delta())
    {
        if moved || by != egui::Vec2::ZERO {
            place.moved = Some(Moved::of(from + by, body.width()));
            ui.data_mut(|d| d.insert_temp(id, (from, true)));
        }
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
    }
    let mut done = held.is_some() && parts.iter().any(|p| p.drag_stopped());
    if done && held.is_some_and(|(_, moved)| moved) {
        // Where it stopped, not where the pointer would have taken it: the next one opens there.
        place.moved = Some(Moved::of(off, body.width()));
    }
    if handle.double_clicked() {
        place.moved = None;
        done = true;
    }
    if held.is_some() && !ui.input(|i| i.pointer.any_down()) {
        ui.data_mut(|d| d.remove::<(egui::Vec2, bool)>(id));
    }

    bf_ui_kit::window_mark(ui, handle.rect, handle.hovered() || dragged);
    let name = i18n.tr("window-move");
    handle.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TitleBar, true, name.clone()));
    if !dragged {
        handle
            .on_hover_cursor(egui::CursorIcon::Grab)
            .on_hover_text(i18n.tr("window-move-tip"));
    }
    done
}

/// The corner a window is resized from: its left and its top stay, and the middle of the next one
/// is the one it is left with. True when a resize just ended.
pub fn window_grip(
    ui: &mut Ui,
    key: &str,
    rect: Rect,
    place: &mut crate::hud::WindowPlace,
    min: egui::Vec2,
) -> bool {
    let ink = bf_ui_kit::ink(ui);
    window_grip_in(ui, key, rect, place, min, ink)
}

/// [`window_grip`] in the colours of the surface at the window's corner.
pub fn window_grip_in(
    ui: &mut Ui,
    key: &str,
    rect: Rect,
    place: &mut crate::hud::WindowPlace,
    min: egui::Vec2,
    ink: &bf_ui_kit::surface::Ink,
) -> bool {
    let grip = Rect::from_min_max(rect.max - egui::Vec2::splat(WINDOW_GRIP), rect.max);
    let r = ui
        .interact(
            grip,
            ui.make_persistent_id((key, "resize")),
            egui::Sense::drag(),
        )
        .on_hover_cursor(egui::CursorIcon::ResizeNwSe);
    let tint = if r.hovered() || r.dragged() {
        ink.accent
    } else {
        ink.border_strong
    };
    for k in [5.0, 10.0] {
        ui.painter().line_segment(
            [
                egui::pos2(rect.right() - 4.0 - k, rect.bottom() - 4.0),
                egui::pos2(rect.right() - 4.0, rect.bottom() - 4.0 - k),
            ],
            egui::Stroke::new(1.2, tint),
        );
    }
    if r.dragged() {
        let mut size = (rect.size() + r.drag_delta()).max(min);
        if let Some(room) = ui.data(|d| d.get_temp::<FolderRoom>(window_id())) {
            size = size.min(room.bounds.size());
            place.moved = Some(Moved::of(rect.min - room.corner, size.x));
        }
        place.size = Some([size.x, size.y]);
    }
    r.drag_stopped()
}

/// Paints an overlay panel and names it for accessibility as a window, so that checks (and
/// screen readers) know which elements it holds. `name` is stable, not shown.
pub fn frame(ui: &mut Ui, rect: Rect, name: &str) {
    bf_ui_kit::paint_overlay(ui, rect);
    mark_frame(ui, rect, name);
}

/// From this width on, in points, what is read from afar goes a step up the scale of letters.
const LARGE: f32 = 1600.0;

/// The screen is large ([`bf_ui_kit::larger`]).
pub fn large(ctx: &egui::Context) -> bool {
    ctx.content_rect().width() >= LARGE
}

/// [`frame`] of a window: a sheet on its card.
pub fn sheet(ui: &mut Ui, rect: Rect, name: &str) {
    bf_ui_kit::paint_sheet(ui, rect);
    mark_frame(ui, rect, name);
}

/// Names `rect` as a window for accessibility, for frames painted another way. Returns its id, the
/// `accessibility_parent` of what lies in it.
pub fn mark_frame(ui: &mut Ui, rect: Rect, name: &str) -> egui::Id {
    let r = ui.interact(
        rect,
        ui.make_persistent_id(("bf-frame", name)),
        egui::Sense::hover(),
    );
    let name = name.to_owned();
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Window, true, name.clone()));
    r.id
}
