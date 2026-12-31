//! Country choice for a new campaign: the world map, a sidebar with the selected country and the
//! button that starts the campaign.

use bf_ui_kit::{
    Button, ButtonSize,
    tokens::{color, size, space},
};
use egui::{Rect, Sense, Ui};

use super::list_tools::{self, ListTools};
use super::{country_panel, region};
use crate::app::{Shared, Transition};
use crate::map::MapMode;
use crate::saves::{self, Save};
use crate::text::country_name;

const SIDEBAR_W: f32 = 400.0;
const FOOTER_H: f32 = 96.0;
const BANNER_W: f32 = 700.0;
/// Under this width the banner goes below the buttons instead of beside them.
const BANNER_MIN_W: f32 = 420.0;
const BANNER_PAD: egui::Vec2 = egui::vec2(space::XL, space::MD);

/// Where the title banner goes on `screen`: centred on the map left of the sidebar (`sidebar`
/// wide, 0 without one), never over the `buttons`. `text_h` measures its text at a width.
fn banner_rect(screen: Rect, buttons: Rect, sidebar: f32, text_h: impl Fn(f32) -> f32) -> Rect {
    let right = screen.right() - sidebar - space::LG;
    let beside = buttons.right() + space::LG;
    let (left, top) = if right - beside >= BANNER_MIN_W {
        (beside, screen.top() + 20.0)
    } else {
        (screen.left() + space::LG, buttons.bottom() + space::MD)
    };
    let width = BANNER_W.min(right - left);
    let middle = (screen.left() + screen.right() - sidebar) / 2.0;
    let x = middle.clamp(left + width / 2.0, right - width / 2.0) - width / 2.0;
    let height = text_h(width - 2.0 * BANNER_PAD.x) + 2.0 * BANNER_PAD.y;
    Rect::from_min_size(egui::pos2(x, top), egui::vec2(width, height))
}

pub struct State {
    save: Save,
    selected: Option<usize>,
    /// Choosing another country in a saved campaign: the map shows the save's borders, and the
    /// choice is written to the campaign instead of starting one.
    switching: bool,
    /// The list of countries, to choose by keyboard, is open.
    finding: bool,
}

impl State {
    pub fn new(save: Save) -> Self {
        Self {
            save,
            selected: None,
            switching: false,
            finding: false,
        }
    }

    /// Another country for a saved campaign: reads the borders of the save into the world, so
    /// that every country that exists there can be chosen.
    pub fn switching(save: Save, shared: &mut Shared) -> Self {
        let path = save.dir.join(saves::WORLD_FILE);
        if let (Ok(bytes), Some(world)) = (std::fs::read(&path), shared.world.as_mut())
            && let Ok(session) = bf_sim::game::Session::load(&bytes, 1, None)
        {
            let born = crate::newborn::births(&session.world().borders.changes);
            world.apply_borders(&owners_of(session.world(), world), &born);
            // The save's own figures, not 1925's: a country born in the campaign has people.
            world.live = crate::live::read(session.world(), session.clock().date, None)
                .map(|f| crate::world::FigureTable::live(&world.countries, &f));
        }
        Self {
            save,
            selected: None,
            switching: true,
            finding: false,
        }
    }

    /// Selects a country as if the player had clicked it (used by tests and screenshots).
    pub fn select(&mut self, country: Option<usize>) {
        self.selected = country;
    }
}

pub fn show(state: &mut State, shared: &mut Shared, ui: &mut Ui, rect: Rect) -> Option<Transition> {
    let mut out = None;
    let i18n = &shared.i18n;
    let Some((map, view, world)) = (match (&shared.map, &mut shared.map_view, &shared.world) {
        (Some(m), Some(v), Some(w)) => Some((m, v, w)),
        _ => None,
    }) else {
        let msg = shared.load_error.clone().unwrap_or_default();
        region(ui, rect.shrink(48.0), |ui| {
            bf_ui_kit::surface::set_night(ui);
            bf_ui_kit::title(ui, &shared.tr("pick-title"));
            bf_ui_kit::error_text(ui, &msg);
            if Button::secondary(&shared.tr("pick-back"))
                .show(ui)
                .clicked()
            {
                out = Some(Transition::Saves);
            }
        });
        return out;
    };

    view.selected_owner = state.selected;
    view.selected_state = None;
    let names = |c: usize| country_name(i18n, world.countries[c].tag());
    let response = view.show(ui, rect, map, world, &names, MapMode::Interactive);
    if let Some(id) = response.clicked_province {
        state.selected = world.provinces[id as usize - 1].owner;
    }
    if response.clicked_sea {
        state.selected = None;
    }

    // Tooltip with the state and country under the pointer.
    if let (Some(id), Some(pos)) = (
        response.hovered_province,
        ui.input(|i| i.pointer.hover_pos()),
    ) && let Some((state_name, owner)) = world.place_name(&shared.i18n, id)
    {
        let owner = owner
            .map(names)
            .unwrap_or_else(|| shared.i18n.tr("map-unowned"));
        let extra = world.provinces[id as usize - 1].state.and_then(|s| {
            super::lens_panel::tooltip_line(&shared.i18n, world, s, view.lens, world.start.year)
        });
        paint_tip(ui, pos, &state_name, &owner, extra.as_deref());
    }
    let size = super::lens_panel::size(ui.ctx(), view.lens, rect.height() * 0.6);
    let origin = egui::pos2(rect.left() + 12.0, rect.bottom() - 12.0 - size.y);
    let modes = Rect::from_min_size(origin, size);
    let sidebar = if state.selected.is_some() {
        SIDEBAR_W + space::LG
    } else {
        0.0
    };
    // A narrow screen has no room for the map modes beside the country's sheet: they wait for it
    // to close, rather than going on under it.
    if modes.right() <= rect.right() - sidebar {
        super::lens_panel::show(ui, modes, &shared.i18n, world, view, world.start.year, None);
    }

    // Back
    let back = Rect::from_min_size(
        rect.min + egui::vec2(space::LG, space::LG + 16.0),
        egui::vec2(240.0, 40.0),
    );
    let buttons = region(ui, back, |ui| {
        ui.horizontal(|ui| {
            if Button::secondary(&format!("←  {}", shared.i18n.tr("pick-back")))
                .show(ui)
                .clicked()
            {
                out = Some(Transition::Saves);
            }
            let label = shared.i18n.tr("pick-find");
            let find = Button::secondary(&label).show(ui);
            let find = find.on_hover_text(crate::keys::tip(
                ui.ctx(),
                &label,
                crate::keys::id::PICK_FIND,
            ));
            if crate::keys::pressed(ui, crate::keys::id::PICK_FIND, &find) {
                state.finding = !state.finding;
                list_tools::clear(ui.ctx(), "pick-countries");
            }
        })
        .response
        .rect
    });
    // Title banner, clear of the buttons and of the sidebar: beside the buttons, or under them
    // where the row has no room for it.
    let (title, hint) = if state.switching {
        ("pick-switch-title", "pick-switch-hint")
    } else {
        ("pick-title", "pick-hint")
    };
    let (title, hint) = (shared.i18n.tr(title), shared.i18n.tr(hint));
    let banner = banner_rect(rect, buttons, sidebar, |width| {
        let line = |text: &str, font| {
            let color = egui::Color32::PLACEHOLDER;
            ui.painter().layout(text.to_owned(), font, color, width)
        };
        use bf_ui_kit::theme;
        line(&title, theme::serif_medium(size::HEADING)).size().y
            + 2.0
            + line(&hint, theme::sans(size::SMALL)).size().y
    });
    // The open list of countries hangs from the buttons, where the banner may be.
    if !state.finding || banner.top() < buttons.bottom() {
        bf_ui_kit::paint_overlay(ui, banner);
        ui.interact(
            banner,
            ui.make_persistent_id("banner"),
            Sense::click_and_drag(),
        );
        region(ui, banner.shrink2(BANNER_PAD), |ui| {
            ui.vertical_centered(|ui| {
                ui.spacing_mut().item_spacing.y = space::XXS;
                bf_ui_kit::heading(ui, &title);
                bf_ui_kit::small(ui, &hint);
            });
        });
    }

    if crate::keys::fired(ui.ctx(), crate::keys::id::PICK_FIND) {
        state.finding = !state.finding;
        list_tools::clear(ui.ctx(), "pick-countries");
    }

    // The list of countries, to choose by keyboard: type part of a name or the tag, Enter takes
    // the first; each line has its key tip.
    if state.finding {
        let list = Rect::from_min_size(
            back.left_bottom() + egui::vec2(0.0, space::SM),
            egui::vec2(
                320.0f32.min(rect.width() - 2.0 * space::LG),
                (rect.height() * 0.55).min(480.0),
            ),
        );
        super::frame(ui, list, "pick-countries");
        crate::keys::cover(ui, list);
        let owners: std::collections::BTreeSet<usize> =
            world.provinces.iter().filter_map(|p| p.owner).collect();
        region(ui, list.shrink(space::MD), |ui| {
            ui.spacing_mut().item_spacing.y = space::XS;
            let country = |c: &usize| &world.countries[*c];
            let area = |c: &usize| country(c).area_km2 + country(c).colonial_area_km2;
            let (found, field) = ListTools::new("pick-countries", owners.into_iter().collect())
                .always()
                .by_name()
                .code(|c| country(c).tag().to_owned())
                .filter(i18n.tr("list-countries-sovereign"), |c| {
                    !country(c).is_subject()
                })
                .filter(i18n.tr("list-countries-subject"), |c| {
                    country(c).is_subject()
                })
                .filter(i18n.tr("list-countries-colonies"), |c| {
                    country(c).has_colonies()
                })
                .sort(i18n.tr("list-largest"), |a, b| area(b).total_cmp(&area(a)))
                .show_field(ui, i18n, |c| names(*c));
            if let Some(field) = field {
                // A menu of the tools keeps the keyboard while it is open.
                if !field.has_focus() && !field.lost_focus() && !egui::Popup::is_any_open(ui.ctx())
                {
                    field.request_focus();
                }
                let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if enter && let Some(c) = found.first() {
                    state.selected = Some(*c);
                    state.finding = false;
                }
            }
            egui::ScrollArea::vertical()
                .id_salt("pick-countries")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for (k, c) in found.iter().enumerate() {
                        let name = names(*c);
                        let row = ui.add(
                            egui::Button::selectable(state.selected == Some(*c), name.as_str())
                                .truncate(),
                        );
                        let typed = crate::keys::item(
                            ui,
                            'Z',
                            format!("pick.country.{}", world.countries[*c].tag()),
                            &(k + 1).to_string(),
                            row.rect,
                        );
                        if row.clicked() || typed {
                            state.selected = Some(*c);
                            state.finding = false;
                        }
                    }
                });
        });
    }

    // Sidebar
    if let Some(country) = state.selected {
        let side = Rect::from_min_max(
            egui::pos2(rect.right() - SIDEBAR_W - space::LG, rect.top() + space::LG),
            egui::pos2(rect.right() - space::LG, rect.bottom() - space::LG),
        );
        bf_ui_kit::paint_overlay(ui, side);
        ui.interact(
            side,
            ui.make_persistent_id("sidebar"),
            Sense::click_and_drag(),
        );
        let body = Rect::from_min_max(
            side.min + egui::vec2(space::XL, space::XL),
            egui::pos2(side.right() - space::XL, side.bottom() - FOOTER_H),
        );
        region(ui, body, |ui| {
            country_panel::head(shared, ui, country);
            ui.add_space(space::XS);
            egui::ScrollArea::vertical()
                .id_salt(("pick-country", country))
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    // Room on the right for the scroll bar.
                    ui.set_max_width(ui.available_width() - space::MD);
                    country_panel::show(shared, ui, country, None);
                });
        });
        bf_ui_kit::paint_rule(ui, side, side.bottom() - FOOTER_H + space::SM);
        let footer = Rect::from_min_max(
            egui::pos2(
                side.left() + space::XL,
                side.bottom() - FOOTER_H + space::LG + space::SM,
            ),
            egui::pos2(side.right() - space::XL, side.bottom() - space::LG),
        );
        region(ui, footer, |ui| {
            let label = if state.switching {
                "pick-switch"
            } else {
                "pick-start"
            };
            let start = Button::primary(&shared.i18n.tr(label))
                .size(ButtonSize::Large)
                .width(f32::INFINITY)
                .show(ui);
            if start.clicked() || crate::keys::single(ui, "pick.start", 'S', start.rect) {
                let tag = shared
                    .world
                    .as_ref()
                    .map(|w| w.countries[country].tag().to_owned());
                state.save.meta.player = tag;
                state.save.meta.last_played = saves::now();
                match saves::write(&state.save) {
                    // A new country for a saved campaign goes back to the campaigns: the game
                    // takes it when the campaign opens.
                    Ok(()) if state.switching => out = Some(Transition::Saves),
                    Ok(()) => {
                        shared.first_tips = !shared.settings.first_tips_done;
                        out = Some(Transition::Game(state.save.clone()));
                    }
                    Err(e) => {
                        let now = ui.input(|i| i.time);
                        let msg = shared.i18n.tr_args(
                            "saves-error-io",
                            &[("error", bf_i18n::Arg::String(e.to_string()))],
                        );
                        shared.toast(msg, now);
                    }
                }
            }
        });
    }

    if crate::keys::fired(ui.ctx(), crate::keys::id::BACK) {
        if state.finding {
            state.finding = false;
        } else if state.selected.is_some() {
            state.selected = None;
        } else {
            out = Some(Transition::Saves);
        }
    }
    out
}

/// Where a tip of this size goes: below the pointer and to its right, or on the other side of it
/// where the screen ends, and whole on the screen either way.
fn tip_rect(screen: Rect, pointer: egui::Pos2, size: egui::Vec2) -> Rect {
    let side = |at: f32, gap: f32, len: f32, lo: f32, hi: f32| {
        let after = at + gap;
        let min = if after + len <= hi {
            after
        } else {
            at - gap - len
        };
        min.min(hi - len).max(lo)
    };
    let x = side(pointer.x, 18.0, size.x, screen.left(), screen.right());
    let y = side(pointer.y, 20.0, size.y, screen.top(), screen.bottom());
    Rect::from_min_size(egui::pos2(x, y), size)
}

/// [`tip_rect`], or the first other side of the pointer where the tip covers none of `clear`; it
/// slides along the screen before it covers anything, then goes to the nearest place against the
/// edge of one of them, and where none is free to the one that covers least. It covers one of
/// `rather` only to save one of `clear`, and never the place pointed at.
fn tip_clear(
    screen: Rect,
    pointer: egui::Pos2,
    size: egui::Vec2,
    [clear, rather]: [&[Rect]; 2],
) -> Rect {
    let usual = tip_rect(screen, pointer, size);
    let (left, right) = (pointer.x - 18.0 - size.x, pointer.x + 18.0);
    let (above, below) = (pointer.y - 20.0 - size.y, pointer.y + 20.0);
    let slid = |x: f32| x.min(screen.right() - size.x).max(screen.left());
    let top = (clear.iter().filter(|c| c.top() <= pointer.y + 20.0))
        .fold(above, |y, c| y.min(c.top() - 4.0 - size.y));
    let sides = [
        (right, above),
        (left, below),
        (left, above),
        (slid(right), above),
        (slid(right), top),
    ]
    .map(|(x, y)| Rect::from_min_size(egui::pos2(x, y), size));
    let over = |all: &[Rect], r: &Rect| -> f32 {
        (all.iter().filter(|c| c.intersects(*r)))
            .map(|c| c.intersect(*r).area())
            .sum()
    };
    let first = std::iter::once(usual).chain(sides);
    let cost = |r: &Rect| (over(clear, r), over(rather, r));
    let free = |r: &Rect| screen.contains_rect(*r) && cost(r) == (0.0, 0.0);
    if let Some(r) = first.clone().find(free) {
        return r;
    }
    let edges = || clear.iter().chain(rather);
    let xs = (edges().flat_map(|c| [c.right() + 4.0, c.left() - 4.0 - size.x])).chain([
        right,
        left,
        slid(pointer.x - size.x / 2.0),
    ]);
    let ys: Vec<f32> = (edges().flat_map(|c| [c.bottom() + 4.0, c.top() - 4.0 - size.y]))
        .chain([above, below])
        .collect();
    let mut against: Vec<Rect> = xs
        .flat_map(|x| ys.iter().map(move |&y| egui::pos2(x, y)))
        .map(|at| Rect::from_min_size(at, size))
        .filter(|r| !r.expand(8.0).contains(pointer))
        .collect();
    let away = |r: &Rect| r.distance_sq_to_pos(pointer);
    against.sort_by(|a, b| away(a).total_cmp(&away(b)));
    if let Some(r) = against.iter().copied().find(free) {
        return r;
    }
    (first.chain(against))
        .filter(|r| screen.contains_rect(*r))
        .min_by(|a, b| {
            let (a, b) = (cost(a), cost(b));
            a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1))
        })
        .unwrap_or(usual)
}

/// Small tooltip next to the pointer: the state in bold, its country below, and a line from
/// the current map mode when there is one. An empty `detail` leaves no line.
pub fn paint_tip(ui: &Ui, pointer: egui::Pos2, title: &str, detail: &str, extra: Option<&str>) {
    paint_tip_clear(ui, pointer, [title, detail], extra, [&[], &[]], 0.0);
}

/// The widest a tip of the map gets on a small screen, where it wraps.
const TIP_NARROW: f32 = 320.0;

/// [`paint_tip`] on the side of the pointer where it covers none of `clear` and, that kept, as
/// little as it can of `rather`; with the letters `step` points larger.
pub fn paint_tip_clear(
    ui: &Ui,
    pointer: egui::Pos2,
    [title, detail]: [&str; 2],
    extra: Option<&str>,
    clear: [&[Rect]; 2],
    step: f32,
) {
    let wide = match super::lines_map::narrow(ui.ctx().content_rect()) {
        true => TIP_NARROW - 20.0,
        false => f32::INFINITY,
    };
    let painter = ui.ctx().layer_painter(egui::LayerId::new(
        egui::Order::Tooltip,
        egui::Id::unique("map-tip"),
    ));
    let t = painter.layout(
        title.to_owned(),
        bf_ui_kit::theme::sans_semibold(size::LABEL + step),
        color::TEXT,
        wide,
    );
    let d = painter.layout(
        detail.to_owned(),
        bf_ui_kit::theme::sans(size::SMALL + step),
        color::TEXT_MUTED,
        wide,
    );
    let e = extra.map(|x| {
        painter.layout(
            x.to_owned(),
            bf_ui_kit::theme::sans_medium(size::SMALL + step),
            color::TEXT,
            wide,
        )
    });
    let e_h = e.as_ref().map_or(0.0, |g| g.size().y + 3.0);
    let d_h = if detail.is_empty() {
        0.0
    } else {
        d.size().y + 2.0
    };
    let e_w = e.as_ref().map_or(0.0, |g| g.size().x);
    let size = egui::vec2(t.size().x.max(d.size().x).max(e_w), t.size().y + d_h + e_h)
        + egui::vec2(20.0, 14.0);
    let r = tip_clear(ui.ctx().content_rect(), pointer, size, clear);
    painter.rect(
        r,
        bf_ui_kit::tokens::radius::MD,
        color::SURFACE_OVERLAY,
        egui::Stroke::new(1.0, color::BORDER_STRONG),
        egui::StrokeKind::Inside,
    );
    let th = t.size().y;
    painter.galley(r.min + egui::vec2(10.0, 7.0), t, color::TEXT);
    painter.galley(r.min + egui::vec2(10.0, 9.0 + th), d, color::TEXT_MUTED);
    if let Some(e) = e {
        painter.galley(r.min + egui::vec2(10.0, 10.0 + th + d_h), e, color::TEXT);
    }
}

/// The owners of a saved world, read without the rules: the subjects of the scenario stand
/// until a border operation ran.
fn owners_of(
    w: &bf_sim::game::GameWorld,
    client: &crate::world::World,
) -> bf_sim::borders::op::OwnersView {
    let n = client.states.len();
    let mut owners = vec![(u16::MAX, false); n];
    let mut people = vec![0i64; n];
    for r in &w.econ.regions {
        if let Some(i) = usize::from(r.state).checked_sub(1).filter(|&i| i < n) {
            owners[i] = (r.market, r.colony);
            people[i] = r.population();
        }
    }
    let tags: Vec<String> = w.countries.iter().map(|(_, c)| c.tag.clone()).collect();
    let overlords = (0..tags.len())
        .map(|c| match w.borders.subjects.get(c) {
            Some(s) if !w.borders.subjects.is_empty() => s.as_ref().map(|s| s.overlord),
            _ => client
                .countries
                .get(c)
                .and_then(|k| k.overlord)
                .map(|o| o as u16),
        })
        .collect();
    let bonds = (0..tags.len())
        .map(|c| match w.borders.subjects.get(c) {
            Some(s) => s.as_ref().map(|s| s.kind.clone()),
            None => client.countries.get(c).and_then(|k| match &k.def.status {
                bf_sim::scenario::Status::Subject { kind, .. } => Some(kind.clone()),
                bf_sim::scenario::Status::Sovereign => None,
            }),
        })
        .collect();
    bf_sim::borders::op::OwnersView {
        changes: w.borders.changes.len(),
        tags,
        owners,
        overlords,
        bonds,
        people,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tip_leaves_the_card_and_the_ends_in_sight() {
        let screen = Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(960.0, 540.0));
        let node =
            |x: f32, y: f32| Rect::from_center_size(egui::pos2(x, y), egui::Vec2::splat(28.0));
        let card = Rect::from_min_size(egui::pos2(386.0, 348.0), egui::vec2(460.0, 180.0));
        let clear = [node(640.0, 288.0), node(705.0, 257.0), card];
        let size = egui::vec2(375.0, 84.0);
        let r = tip_clear(screen, egui::pos2(645.0, 293.0), size, [&clear, &[]]);
        assert!(screen.contains_rect(r), "{r:?}");
        assert!(!clear.iter().any(|c| c.intersects(r)), "{r:?}");
        // A panel of the HUD gives way to them, and is left alone where another side will do.
        let clock = Rect::from_min_size(egui::pos2(700.0, 0.0), egui::vec2(260.0, 60.0));
        let size = egui::vec2(300.0, 100.0);
        let r = tip_clear(screen, egui::pos2(720.0, 30.0), size, [&[], &[clock]]);
        assert!(!r.intersects(clock), "{r:?}");
        let kept = tip_clear(screen, egui::pos2(645.0, 293.0), size, [&clear, &[screen]]);
        assert!(!clear.iter().any(|c| c.intersects(kept)), "{kept:?}");
        // Between the clock above and the card below there is room beside the pointer.
        let clear = [node(446.0, 285.0), node(513.0, 254.0), card];
        let clock = Rect::from_min_size(egui::pos2(500.0, 143.0), egui::vec2(450.0, 55.0));
        let size = egui::vec2(272.0, 113.0);
        let r = tip_clear(screen, egui::pos2(491.0, 330.0), size, [&clear, &[clock]]);
        assert!(
            !clear.iter().chain([&clock]).any(|c| c.intersects(r)),
            "{r:?}"
        );
    }

    #[test]
    fn the_banner_stays_clear_of_the_buttons_and_the_sidebar() {
        let buttons = Rect::from_min_size(egui::pos2(16.0, 32.0), egui::vec2(330.0, 40.0));
        for (w, h) in [(1024.0, 600.0), (1280.0, 720.0), (1920.0, 1080.0)] {
            let screen = Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, h));
            for sidebar in [0.0, SIDEBAR_W + space::LG] {
                let b = banner_rect(screen, buttons, sidebar, |_| 44.0);
                assert!(!b.intersects(buttons), "{w}: {b:?}");
                assert!(b.right() <= w - sidebar && b.left() >= 0.0, "{w}: {b:?}");
                assert!(b.width() >= BANNER_MIN_W, "{w}: {b:?}");
            }
        }
    }

    #[test]
    fn a_tip_is_whole_on_the_screen_at_every_edge() {
        for (w, h) in [(1280.0, 720.0), (1920.0, 1080.0)] {
            let screen = Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, h));
            // A monument's, and a trade zone's, which is the tallest.
            for size in [egui::vec2(160.0, 48.0), egui::vec2(430.0, 96.0)] {
                for x in [0.0, 3.0, w * 0.5, w - 3.0, w] {
                    for y in [0.0, 3.0, h * 0.5, h - 3.0, h] {
                        let pointer = egui::pos2(x, y);
                        let r = tip_rect(screen, pointer, size);
                        assert!(screen.contains_rect(r), "{w}: {pointer:?} {r:?}");
                        assert!(!r.contains(pointer), "{w}: {pointer:?} {r:?}");
                    }
                }
                // Where there is room it stays where it was: below, to the right.
                let r = tip_rect(screen, screen.center(), size);
                assert_eq!(r.min, screen.center() + egui::vec2(18.0, 20.0));
            }
        }
    }
}
