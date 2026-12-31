//! The economy window: what the player's country has built (the buildings tab). Every building
//! kind with its levels and the levels under construction, workers, a year's output and profit,
//! use, and in how many states; filtered by sector, sorted by any column; a kind opens on its
//! states, one line each with the method the plant runs. Each line carries the symbols of the
//! production methods (`methods.rs`), each leading to its page (`method_sheet.rs`), where the
//! player sees what the switch comes to and fixes one; the public services come last,
//! under their own heading, for there the state picks the method and pays. From the monthly
//! snapshot.

use bf_i18n::{Arg, I18n};
use bf_sim::economy::BUILDING_GROUPS;
use bf_ui_kit::tokens::{color, size, space};
use bf_ui_kit::{Button, ButtonSize, figure};
use egui::{Align, Layout, Rect, RichText, Sense, Ui, vec2};

use super::methods::{self, Act, Target};
use super::region;
use super::{list_tools, method_sheet};
use crate::buildings_view::{BuildingsView, KindRow, StateRow};
use crate::hud::FolderRoom;
use crate::keys::{self, Tip, id};
use crate::methods_view::{KindMethods, MethodsView};
use crate::text::money_short;

const MIN_WINDOW: egui::Vec2 = FolderRoom::MIN;
const ROW: f32 = 26.0;
/// Width of each figure column, between these; the name takes what is left.
const COL_MIN: f32 = 84.0;
const COL_MAX: f32 = 110.0;
/// Width the name column keeps before the figure columns narrow.
const NAME_MIN: f32 = 200.0;
const SCROLL_GUTTER: f32 = 14.0;
/// Room of the close button beside the path of a page.
const CLOSE_ROOM: f32 = 48.0;

/// The window's tabs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Buildings,
    /// Every state of the country with its metrics (`states_table.rs`).
    States,
    /// The market good by good (`goods_table.rs`).
    Goods,
}

/// A column the buildings table sorts by.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Column {
    Name,
    #[default]
    Levels,
    Workers,
    Output,
    Use,
    Profit,
    States,
    /// What the owners would earn more with the method that pays best: no column, an order the
    /// filters offer.
    Gain,
}

impl Column {
    const FIGURES: [Column; 6] = [
        Column::Levels,
        Column::Workers,
        Column::Output,
        Column::Use,
        Column::Profit,
        Column::States,
    ];

    fn key(self) -> &'static str {
        match self {
            Column::Name => "economy-col-building",
            Column::Levels => "economy-col-levels",
            Column::Workers => "economy-col-workers",
            Column::Output => "economy-col-output",
            Column::Use => "economy-col-use",
            Column::Profit => "economy-col-profit",
            Column::States => "economy-col-states",
            Column::Gain => "economy-sort-gain",
        }
    }

    fn id(self) -> &'static str {
        match self {
            Column::Name => "name",
            Column::Levels => "levels",
            Column::Workers => "workers",
            Column::Output => "output",
            Column::Use => "use",
            Column::Profit => "profit",
            Column::States => "states",
            Column::Gain => "gain",
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Window {
    pub tab: Tab,
    /// The sector shown (`BUILDING_GROUPS` index); `None` for all.
    pub group: Option<u8>,
    pub sort: Column,
    /// Smallest first.
    pub ascending: bool,
    /// The kind opened on its states.
    pub open: Option<u16>,
    /// A state line was clicked: the map state id to show (the game selects it and closes the
    /// window).
    pub goto: Option<u16>,
    /// Only the buildings with a method that would do better than the one some plant runs.
    pub better: bool,
    /// Only the buildings with another method the country can run.
    pub other: bool,
    /// The states tab's sorting.
    pub states: super::states_table::StatesUi,
    /// Text a building's or a state's name must hold.
    pub search: String,
    /// Where: everywhere, the metropole or the colonies.
    pub place: Place,
    /// The goods tab's sorting, filters and the good opened.
    pub goods: super::goods_table::GoodsUi,
    /// A building to order, picked in the goods tab: the kind, and whether among the state's own
    /// factories (the game opens the works on it).
    pub build: Option<(u16, bool)>,
    /// A local good to see on the map (`Catalogue::local` index; the game sets the lens and
    /// closes the window).
    pub lens: Option<usize>,
    /// A good whose tariff to see (catalogue index; the game opens the government's trade tab).
    pub tariff: Option<u16>,
    /// A supply contract to be opened on the negotiation table.
    pub contract: Option<super::goods_table::Contract>,
    /// The page of a method, in the place of the buildings.
    pub sheet: Option<super::method_sheet::Sheet>,
}

impl Window {
    /// What Escape closes before the window: the page of a method. Whether there was one.
    pub fn escape(&mut self) -> bool {
        let page = self.sheet.take();
        if let Some(sheet) = &page {
            self.tab = Tab::Buildings;
            self.open = Some(sheet.ask.kind);
        }
        page.is_some()
    }
}

/// The states a table counts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Place {
    #[default]
    All,
    Metropole,
    Colonies,
}

#[derive(Default)]
pub struct Response {
    pub close: bool,
    pub place_done: bool,
    /// A method fixed or handed back to the owners, or its technology to look at.
    pub method: Option<Act>,
}

fn pct(i18n: &I18n, x: f64) -> String {
    crate::text::share_text(i18n, x, 0)
}

fn count(i18n: &I18n, x: f64) -> String {
    i18n.compact_short(x)
}

fn levels_text(i18n: &I18n, levels: i64, building: i64) -> String {
    if building > 0 {
        i18n.tr_args(
            "economy-levels-building",
            &[
                ("levels", Arg::String(i18n.int(levels))),
                ("building", Arg::String(i18n.int(building))),
            ],
        )
    } else {
        i18n.int(levels)
    }
}

/// The search by name and the place (everywhere, the metropole, the colonies), as the
/// buildings and the states tabs share them; the place only for a country with colonies.
pub(super) fn search_and_place(
    ui: &mut Ui,
    i18n: &I18n,
    search: &mut String,
    place: &mut Place,
    colonies: bool,
) {
    ui.horizontal_wrapped(|ui| {
        let field = ui.add(
            egui::TextEdit::singleline(search)
                .hint_text(i18n.tr("economy-search"))
                .desired_width(260.0)
                .event_filter(bf_ui_kit::ESCAPE_KEPT),
        );
        bf_ui_kit::leave_on_escape(ui, &field);
        if keys::single(ui, "economy.search", 'F', field.rect) {
            field.request_focus();
        }
        if colonies {
            ui.add_space(space::MD);
            let options = [
                (Place::All, i18n.tr("economy-place-all")),
                (Place::Metropole, i18n.tr("economy-place-metropole")),
                (Place::Colonies, i18n.tr("economy-place-colonies")),
            ];
            let tips = [
                Tip::Item('L', "economy.place.all".into(), "all"),
                Tip::Item('L', "economy.place.metropole".into(), "metropole"),
                Tip::Item('L', "economy.place.colonies".into(), "colonies"),
            ];
            keys::segmented(ui, place, &options, &tips);
        }
    });
}

fn sort_value(k: &KindRow, c: Column, methods: Option<&MethodsView>) -> f64 {
    match c {
        Column::Name => 0.0,
        Column::Levels => k.levels as f64 + k.building as f64 * 1e-6,
        Column::Workers => k.workers,
        Column::Output => k.output,
        Column::Use => k.utilization,
        Column::Profit => k.profit,
        Column::States => k.states.len() as f64,
        Column::Gain => methods
            .and_then(|v| v.kind(k.kind))
            .map_or(0.0, KindMethods::gain),
    }
}

#[allow(clippy::too_many_arguments)]
pub fn show(
    ui: &mut Ui,
    room: FolderRoom,
    i18n: &I18n,
    world: Option<&crate::world::World>,
    view: Option<&BuildingsView>,
    methods: Option<&MethodsView>,
    goods: Option<&crate::goods_view::GoodsView>,
    works: Option<&crate::works_view::WorksView>,
    player: Option<usize>,
    window: &mut Window,
    place: &mut crate::hud::WindowPlace,
) -> Response {
    let mut out = Response::default();
    let (rect, moved) = super::window_frame(ui, i18n, "economy", room, place, FolderRoom::SIZE);
    out.place_done |= moved;
    let mut back = false;
    region(ui, rect.shrink(space::XL), |ui| {
        ui.horizontal(|ui| {
            let page = window.sheet.as_ref().zip(methods);
            if let Some((sheet, methods)) = page {
                let read = method_sheet::Read {
                    i18n,
                    world,
                    methods,
                    works,
                };
                let room = ui.available_width() - CLOSE_ROOM;
                back = method_sheet::path(ui, &read, sheet, room);
                close(ui, i18n, &mut out);
                return;
            }
            bf_ui_kit::title(ui, &i18n.tr("economy-title"));
            ui.add_space(space::MD);
            let options = vec![
                (Tab::Buildings, i18n.tr("economy-tab-buildings")),
                (Tab::States, i18n.tr("economy-tab-states")),
                (Tab::Goods, i18n.tr("economy-tab-goods")),
            ];
            let tips = [
                Tip::Item('Z', "economy.tab.buildings".into(), "1"),
                Tip::Item('Z', "economy.tab.states".into(), "2"),
                Tip::Item('Z', "economy.tab.goods".into(), "3"),
            ];
            keys::page_tabs(ui, &mut window.tab, &options, &tips);
            close(ui, i18n, &mut out);
        });
        bf_ui_kit::divider(ui);
        if let Some((sheet, methods)) = window.sheet.as_mut().zip(methods) {
            let read = method_sheet::Read {
                i18n,
                world,
                methods,
                works,
            };
            let shown = method_sheet::show(ui, &read, sheet);
            out.method = shown.act;
            if back || shown.back {
                // The list as it was, on the building the page was about.
                window.escape();
            }
            return;
        }
        // The states tab reads the map's monthly figures, not the buildings' view.
        if window.tab == Tab::States {
            if let Some(id) = super::states_table::show(
                ui,
                i18n,
                world,
                player,
                &mut window.states,
                &mut window.search,
                &mut window.place,
            ) {
                window.goto = Some(id);
            }
            return;
        }
        // The goods tab reads the market's monthly figures; what it leads to outside the
        // window is the game's to open.
        if window.tab == Tab::Goods {
            match goods {
                Some(g) => {
                    use super::goods_table::Goto;
                    let offered = |kind| works.and_then(|w| w.offers(kind));
                    match super::goods_table::show(ui, i18n, g, &offered, &mut window.goods) {
                        Some(Goto::Buildings(kind)) => {
                            window.tab = Tab::Buildings;
                            window.group = None;
                            window.better = false;
                            window.other = false;
                            window.open = Some(kind);
                        }
                        Some(Goto::Works { kind, factories }) => {
                            window.build = Some((kind, factories));
                        }
                        Some(Goto::Lens(i)) => window.lens = Some(i),
                        Some(Goto::Tariff(good)) => window.tariff = Some(good),
                        Some(Goto::Contract(c)) => window.contract = Some(c),
                        None => {}
                    }
                }
                None => {
                    bf_ui_kit::muted(ui, &i18n.tr("economy-waiting"));
                }
            }
            return;
        }
        let Some(v) = view else {
            bf_ui_kit::muted(ui, &i18n.tr("economy-waiting"));
            return;
        };
        match buildings(ui, i18n, world, v, methods, works, window) {
            Some(Act::Sheet(ask)) => window.sheet = Some(method_sheet::Sheet::new(ask)),
            act => out.method = act,
        }
    });
    out.place_done |= super::window_grip(ui, "economy", rect, place, MIN_WINDOW);
    out
}

/// The window's close button, at the end of its first row.
fn close(ui: &mut Ui, i18n: &I18n, out: &mut Response) {
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        let label = i18n.tr("gov-close");
        let tip = keys::tip(ui.ctx(), &label, id::BACK);
        let close = bf_ui_kit::close_button(ui, &label, &tip);
        if close.clicked() || keys::single(ui, "economy.close", 'X', close.rect) {
            out.close = true;
        }
    });
}

fn buildings(
    ui: &mut Ui,
    i18n: &I18n,
    world: Option<&crate::world::World>,
    v: &BuildingsView,
    methods: Option<&MethodsView>,
    works: Option<&crate::works_view::WorksView>,
    window: &mut Window,
) -> Option<Act> {
    ui.spacing_mut().item_spacing.y = space::XS;
    crate::forecast::noted(
        bf_ui_kit::small(ui, &i18n.tr("economy-basis")),
        i18n,
        crate::forecast::Closes::Week,
    );
    // The state's own firms: their profit or loss is the treasury's.
    let (state, building) = v.state_levels();
    bf_ui_kit::small(
        ui,
        &i18n.tr_args(
            "economy-state-firms",
            &[("levels", Arg::String(levels_text(i18n, state, building)))],
        ),
    );
    // What the "+85" beside a number of levels is.
    let rising: i64 = v.kinds.iter().map(|k| k.building).sum();
    if rising > 0 {
        bf_ui_kit::small(
            ui,
            &i18n.tr_args(
                "economy-building-note",
                &[("n", Arg::String(i18n.int(rising)))],
            ),
        );
    }
    bf_ui_kit::gap(ui, space::SM);

    // Search by name and the place: the kinds over the states they keep.
    search_and_place(
        ui,
        i18n,
        &mut window.search,
        &mut window.place,
        v.has_colonies(),
    );
    bf_ui_kit::gap(ui, space::XS);
    let needle = crate::text::folded(window.search.trim());
    let place = window.place;
    let state_name = |id: u16| {
        world
            .and_then(|w| w.states.get(usize::from(id).saturating_sub(1)))
            .map_or_else(String::new, |st| crate::text::state_name(i18n, &st.def))
    };
    let kinds: Vec<KindRow> = v
        .kinds
        .iter()
        .filter_map(|k| {
            let by_name = needle.is_empty()
                || crate::text::folded(&i18n.tr(&format!("building-{}", k.key))).contains(&needle);
            k.over(|s| {
                let here = match place {
                    Place::All => true,
                    Place::Metropole => !s.colony,
                    Place::Colonies => s.colony,
                };
                here && (by_name || crate::text::folded(&state_name(s.state)).contains(&needle))
            })
        })
        .collect();

    // Sectors: all, then each one with its levels.
    let totals = crate::buildings_view::BuildingsView {
        month: v.month,
        queue: v.queue,
        kinds: kinds.clone(),
        missing: Vec::new(),
    }
    .groups();
    ui.horizontal_wrapped(|ui| {
        let all = i18n.tr("economy-group-all");
        let mut chip = |ui: &mut Ui, label: String, group: Option<u8>, key: String| {
            let on = window.group == group;
            let b = if on {
                Button::primary(&label)
            } else {
                Button::secondary(&label)
            }
            .size(ButtonSize::Small)
            .show(ui);
            let id = format!(
                "economy.group.{}",
                group.map_or("all", |g| BUILDING_GROUPS[usize::from(g)])
            );
            if b.clicked() || keys::item(ui, 'S', id, &key, b.rect) {
                window.group = group;
                window.open = None;
            }
        };
        chip(ui, all, None, "0".into());
        for (g, key) in BUILDING_GROUPS.iter().enumerate() {
            let levels = totals[g][0];
            if levels <= 0.0 && !kinds.iter().any(|k| usize::from(k.group) == g) {
                continue;
            }
            let label = i18n.tr_args(
                "economy-group-chip",
                &[
                    (
                        "group",
                        Arg::String(i18n.tr(&format!("building-group-{key}"))),
                    ),
                    ("levels", Arg::String(count(i18n, levels))),
                ],
            );
            chip(ui, label, Some(g as u8), (g + 1).to_string());
        }
    });
    bf_ui_kit::gap(ui, space::XS);

    let mut rows: Vec<&KindRow> = kinds
        .iter()
        .filter(|k| window.group.is_none_or(|g| g == k.group))
        .collect();
    let of = |k: &KindRow| methods.and_then(|m| m.kind(k.kind));
    if methods.is_some() {
        let better = rows
            .iter()
            .filter(|k| of(k).is_some_and(|m| m.has_better()));
        let other = rows.iter().filter(|k| of(k).is_some_and(|m| m.has_other()));
        let found = (better.count(), other.count());
        by_method(ui, i18n, window, found);
        if window.better {
            rows.retain(|k| of(k).is_some_and(|m| m.has_better()));
        }
        if window.other {
            rows.retain(|k| of(k).is_some_and(|m| m.has_other()));
        }
    }
    bf_ui_kit::small(ui, &list_tools::count(i18n, rows.len(), v.kinds.len()));
    bf_ui_kit::gap(ui, space::XS);

    let name = |k: &KindRow| i18n.tr(&format!("building-{}", k.key));
    match window.sort {
        Column::Name => rows.sort_by_key(|k| name(k)),
        c => rows.sort_by(|a, b| {
            sort_value(a, c, methods)
                .partial_cmp(&sort_value(b, c, methods))
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.kind.cmp(&b.kind))
        }),
    }
    if !window.ascending {
        rows.reverse();
    }
    // The public services last, in the same order among themselves.
    rows.sort_by_key(|k| k.public);

    // Header: each column sorts; again flips the order.
    // Room on the right for the list's scroll bar.
    let width = ui.available_width() - SCROLL_GUTTER;
    let n = Column::FIGURES.len() as f32;
    let col = ((width - NAME_MIN) / n).clamp(COL_MIN, COL_MAX);
    let name_w = width - col * n;
    let header = |ui: &mut Ui, window: &mut Window| {
        let (rect, _) = ui.allocate_exact_size(vec2(name_w + col * n, ROW), Sense::hover());
        let mut x = rect.left();
        for (i, c) in std::iter::once(Column::Name)
            .chain(Column::FIGURES)
            .enumerate()
        {
            let w = match i {
                0 => name_w,
                _ => figure_w(col, i - 1),
            };
            let arrow = if window.sort == c {
                if window.ascending { " ↑" } else { " ↓" }
            } else {
                ""
            };
            let text = format!("{}{arrow}", i18n.tr(c.key()));
            let (left, right) = if c == Column::Name {
                (x + space::XS, false)
            } else {
                (x, true)
            };
            let cell_rect =
                Rect::from_min_size(egui::pos2(left, rect.top()), vec2(w - space::SM, ROW));
            let layout = if right {
                Layout::right_to_left(Align::Center)
            } else {
                Layout::left_to_right(Align::Center)
            };
            let r = super::works::aside(ui, cell_rect, layout, |ui| {
                ui.add(
                    egui::Label::new(
                        RichText::new(text)
                            .font(bf_ui_kit::theme::sans_semibold(size::SMALL))
                            .color(color::TEXT_MUTED),
                    )
                    .sense(Sense::click())
                    .selectable(false)
                    .wrap_mode(egui::TextWrapMode::Extend),
                )
            })
            .on_hover_cursor(egui::CursorIcon::PointingHand);
            let typed = keys::item(
                ui,
                'O',
                format!("economy.sort.{}", c.id()),
                &(i + 1).to_string(),
                r.rect,
            );
            if r.clicked() || typed {
                if window.sort == c {
                    window.ascending = !window.ascending;
                } else {
                    window.sort = c;
                    window.ascending = c == Column::Name;
                }
            }
            x += w;
        }
    };
    let place = window
        .open
        .and_then(|open| rows.iter().position(|k| k.kind == open));
    let shown = list_tools::paged(ui, i18n, "economy-buildings", rows.len(), place);
    header(ui, window);
    bf_ui_kit::divider(ui);

    // The services the country has none of yet, when no filter asks for what only a plant has: they
    // close the last page.
    let missing: Vec<&KindRow> = (v.missing.iter())
        .filter(|k| {
            window.group.is_none_or(|g| g == k.group)
                && !(window.better || window.other)
                && window.place != Place::Colonies
                && (needle.is_empty() || crate::text::folded(&name(k)).contains(&needle))
        })
        .collect();
    let missing = if shown.end == rows.len() {
        missing
    } else {
        Vec::new()
    };
    if rows.is_empty() && missing.is_empty() {
        bf_ui_kit::muted(ui, &i18n.tr("economy-none"));
        return None;
    }
    let mut act = None;
    egui::ScrollArea::vertical()
        .id_salt("economy-buildings")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            super::scroll_keys(ui);
            ui.spacing_mut().item_spacing.y = 0.0;
            let first = shown.start;
            for (i, k) in rows.iter().enumerate().take(shown.end).skip(first) {
                if k.public && (i == first || !rows[i - 1].public) {
                    bf_ui_kit::gap(ui, space::MD);
                    bf_ui_kit::heading(ui, &i18n.tr("economy-public"));
                    bf_ui_kit::small(ui, &i18n.tr("economy-public-note"));
                    bf_ui_kit::gap(ui, space::XS);
                }
                let open = window.open == Some(k.kind);
                let symbols = of(k);
                let figures = [
                    levels_text(i18n, k.levels, k.building),
                    count(i18n, k.workers),
                    money_short(i18n, k.output),
                    if k.levels > 0 {
                        pct(i18n, k.utilization)
                    } else {
                        String::new()
                    },
                    // No owners and no profit, as the note over the group says: no figure is due.
                    if k.public {
                        String::new()
                    } else {
                        money_short(i18n, k.profit)
                    },
                    k.states.len().to_string(),
                ];
                let (r, room) = line(
                    ui,
                    (name_w, col),
                    Some(open),
                    &if k.state_firm {
                        i18n.tr_args(
                            "economy-state-firm-name",
                            &[("building", Arg::String(name(k)))],
                        )
                    } else if k.owned > 0 {
                        i18n.tr_args(
                            "economy-state-owned-name",
                            &[
                                ("building", Arg::String(name(k))),
                                ("levels", Arg::Num(k.owned as f64)),
                            ],
                        )
                    } else {
                        name(k)
                    },
                    &figures,
                    k.profit < 0.0 && !k.public,
                    color::TEXT,
                    i % 2 == 1,
                    symbols.map(|m| room_of(m, Target::Country)),
                );
                let typed = keys::item(
                    ui,
                    'E',
                    format!("economy.kind.{}", k.key),
                    &(i + 1).to_string(),
                    r.rect,
                );
                if r.clicked() || typed {
                    window.open = if open { None } else { Some(k.kind) };
                }
                if let Some((m, room)) = symbols.zip(room) {
                    act = strip(ui, i18n, m, Target::Country, room).or(act.take());
                }
                if open {
                    let (goto, a) = states(ui, i18n, world, k, symbols, (name_w, col));
                    window.goto = goto.or(window.goto);
                    act = a.or(act.take());
                }
            }
            if !missing.is_empty() {
                bf_ui_kit::gap(ui, space::MD);
                bf_ui_kit::heading(ui, &i18n.tr("economy-missing"));
                bf_ui_kit::gap(ui, space::XS);
            }
            for k in &missing {
                let offered = works.is_some_and(|w| w.buildable.iter().any(|b| b.kind == k.kind));
                let (build, a) = none_yet(ui, i18n, k, of(k), offered);
                if build {
                    window.build = Some((k.kind, false));
                }
                act = a.or(act.take());
            }
        });
    act
}

/// A service the country has none of: said so, with the methods it would open with and the way to
/// the work that builds the first.
fn none_yet(
    ui: &mut Ui,
    i18n: &I18n,
    k: &KindRow,
    symbols: Option<&KindMethods>,
    offered: bool,
) -> (bool, Option<Act>) {
    let mut build = false;
    let name = i18n.tr(&format!("building-{}", k.key));
    ui.horizontal_wrapped(|ui| {
        let said = i18n.tr_args("economy-none-yet", &[("building", Arg::String(name))]);
        bf_ui_kit::small(ui, &said);
        if offered {
            let link = bf_ui_kit::link(ui, &i18n.tr("economy-build-first"));
            let id = format!("economy.first.{}", k.key);
            build = link.clicked() || keys::item(ui, 'E', id, &k.key, link.rect);
        } else {
            bf_ui_kit::small(ui, &i18n.tr("economy-no-work-offered"));
        }
    });
    let act = symbols.and_then(|m| {
        let act = methods::strip(ui, i18n, m, Target::Country);
        methods::given_rows(ui, i18n, m, Target::Country);
        act
    });
    bf_ui_kit::gap(ui, space::SM);
    (build, act)
}

/// The filters and the order that read the methods; `found` counts the buildings of each filter.
fn by_method(ui: &mut Ui, i18n: &I18n, window: &mut Window, found: (usize, usize)) {
    ui.horizontal_wrapped(|ui| {
        let chip = |ui: &mut Ui, on: bool, label: &str, tip: &str, id: &str, key: &str| {
            let b = if on {
                Button::primary(label)
            } else {
                Button::secondary(label)
            }
            .size(ButtonSize::Small)
            .show(ui)
            .on_hover_text(bf_ui_kit::tooltip_text(&i18n.tr(tip)));
            b.clicked() || keys::item(ui, 'G', id.into(), key, b.rect)
        };
        let counted = |key: &str, n: usize| i18n.tr_args(key, &[("n", Arg::Num(n as f64))]);
        let label = counted("economy-filter-better", found.0);
        let tip = "economy-filter-better-tip";
        if chip(ui, window.better, &label, tip, "economy.filter.better", "1") {
            window.better = !window.better;
        }
        let label = counted("economy-filter-other", found.1);
        let tip = "economy-filter-other-tip";
        if chip(ui, window.other, &label, tip, "economy.filter.other", "2") {
            window.other = !window.other;
        }
        let on = window.sort == Column::Gain;
        let label = i18n.tr(Column::Gain.key());
        if chip(
            ui,
            on,
            &label,
            "economy-sort-gain-tip",
            "economy.sort.gain",
            "3",
        ) {
            window.sort = if on { Column::Levels } else { Column::Gain };
            window.ascending = false;
        }
    });
}

/// The room the symbols of a line take.
fn room_of(k: &KindMethods, target: Target<'_>) -> egui::Vec2 {
    vec2(methods::width(k), methods::height(target))
}

/// The symbols in the room [`line`] kept for them, and under the line the orders that wait.
fn strip(ui: &mut Ui, i18n: &I18n, k: &KindMethods, target: Target<'_>, room: Rect) -> Option<Act> {
    // Over the line, whose room is taken already: it moves nothing.
    let mut over = ui.new_child(
        egui::UiBuilder::new()
            .id_salt(("symbols", k.kind, room.top() as i32))
            .max_rect(room)
            .layout(Layout::top_down(Align::Min)),
    );
    let act = methods::strip(&mut over, i18n, k, target);
    if methods::has_given(ui, k) {
        ui.horizontal_top(|ui| {
            ui.add_space(space::LG);
            ui.vertical(|ui| methods::given_rows(ui, i18n, k, target));
        });
    }
    act
}

/// What each figure takes of the common width `col`: the money more, the counts less.
fn figure_w(col: f32, i: usize) -> f32 {
    const SHARE: [f32; 6] = [0.9, 1.0, 1.15, 0.8, 1.2, 0.95];
    col * SHARE.get(i).copied().unwrap_or(1.0)
}

/// Width of the mark of a line that folds, before its name.
const FOLD_W: f32 = 14.0;

/// One line of the table: the name, then the figures right-aligned in their columns; a click
/// anywhere on it is the response's. The symbols that need `room` stand at the end of the name's
/// column, or under the name where both do not fit side by side: the rectangle is theirs.
#[allow(clippy::too_many_arguments)]
fn line(
    ui: &mut Ui,
    (name_w, col): (f32, f32),
    // What folds under the line, open or not.
    folds: Option<bool>,
    name: &str,
    figures: &[String],
    loss: bool,
    text: egui::Color32,
    stripe: bool,
    room: Option<egui::Vec2>,
) -> (egui::Response, Option<Rect>) {
    let width = name_w + col * figures.len() as f32;
    let font = bf_ui_kit::theme::sans(size::SMALL);
    let written = ui
        .painter()
        .layout_no_wrap(name.to_owned(), font, text)
        .size()
        .x;
    let mark = folds.map_or(0.0, |_| FOLD_W);
    let beside = room.filter(|r| mark + written + r.x + space::XL <= name_w);
    let below = room.filter(|_| beside.is_none());
    // The height of the words, and of the whole line.
    let words = beside.map_or(ROW, |r| ROW.max(r.y + space::XS));
    let tall = words + below.map_or(0.0, |r| r.y + space::XS);
    let (rect, response) = ui.allocate_exact_size(vec2(width, tall), Sense::click());
    if stripe {
        bf_ui_kit::band(ui, rect);
    }
    if response.hovered() {
        bf_ui_kit::band(ui, rect);
    }
    let mut x = rect.left();
    let name_room = name_w - mark - space::SM - beside.map_or(0.0, |r| r.x + space::SM);
    let name_cell = cell(
        ui,
        Rect::from_min_size(
            egui::pos2(x + space::XS + mark, rect.top()),
            vec2(name_room, words),
        ),
        name,
        text,
        false,
    );
    if let Some(open) = folds {
        let at = egui::pos2(x + space::XS + 4.0, rect.top() + words / 2.0);
        bf_ui_kit::fold_mark(ui.painter(), at, open, text);
        // A screen reader is told by a sign what the eye reads in the mark.
        let read = format!("{} {name}", if open { "−" } else { "+" });
        name_cell.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &read));
    }
    x += name_w;
    for (j, s) in figures.iter().enumerate() {
        // The profit column (fifth) shows a loss in red.
        let c = if j == 4 && loss { color::DANGER } else { text };
        let w = figure_w(col, j);
        cell(
            ui,
            Rect::from_min_size(egui::pos2(x, rect.top()), vec2(w - space::SM, words)),
            s,
            c,
            true,
        );
        x += w;
    }
    // The next line goes under the whole of this one, not under its last cell.
    ui.advance_cursor_after_rect(rect);
    let symbols = match (beside, below) {
        (Some(r), _) => {
            let left = rect.left() + name_w - space::SM - r.x;
            Some(Rect::from_min_size(
                egui::pos2(left, rect.top() + (words - r.y) / 2.0),
                r,
            ))
        }
        (None, Some(r)) => Some(Rect::from_min_size(
            egui::pos2(rect.left() + space::LG, rect.top() + words),
            r,
        )),
        (None, None) => None,
    };
    let name_cell = name_cell.on_hover_cursor(egui::CursorIcon::PointingHand);
    (response | name_cell, symbols)
}

/// One cell's text; the name cell (left-aligned) also takes clicks, so the line can be
/// clicked by its name.
fn cell(ui: &mut Ui, r: Rect, s: &str, c: egui::Color32, right: bool) -> egui::Response {
    let layout = if right {
        Layout::right_to_left(Align::Center)
    } else {
        Layout::left_to_right(Align::Center)
    };
    super::works::aside(ui, r, layout, |ui| {
        let font = bf_ui_kit::theme::sans(size::SMALL);
        let font = if right { figure(ui, font) } else { font };
        let label = egui::Label::new(RichText::new(s).font(font).color(c)).selectable(false);
        // Figures never shorten; a name too long for its column ends in an ellipsis and shows
        // whole on hover.
        if right {
            ui.add(label.wrap_mode(egui::TextWrapMode::Extend))
        } else {
            ui.add(
                label
                    .wrap_mode(egui::TextWrapMode::Truncate)
                    .sense(Sense::click()),
            )
        }
    })
}

/// The kind's states, under its line: the state and the method its plant runs, then the same
/// figures.
fn states(
    ui: &mut Ui,
    i18n: &I18n,
    world: Option<&crate::world::World>,
    k: &KindRow,
    symbols: Option<&KindMethods>,
    widths: (f32, f32),
) -> (Option<u16>, Option<Act>) {
    let (mut goto, mut act) = (None, None);
    for (j, s) in k.states.iter().enumerate() {
        let state = world
            .and_then(|w| w.states.get(usize::from(s.state).saturating_sub(1)))
            .map_or_else(|| "—".into(), |st| crate::text::state_name(i18n, &st.def));
        let label = if s.method.is_empty() {
            format!("    {state}")
        } else {
            format!("    {state} · {}", i18n.tr(&format!("method-{}", s.method)))
        };
        let run = symbols.and_then(|m| Some((m, Target::State(m.run_in(s.region)?))));
        let (r, room) = line(
            ui,
            widths,
            None,
            &label,
            &state_figures(i18n, k, s),
            s.profit < 0.0 && !k.public,
            color::TEXT_MUTED,
            false,
            run.map(|(m, target)| room_of(m, target)),
        );
        let r = r.on_hover_text(i18n.tr("economy-goto-state"));
        let typed = keys::item(
            ui,
            'T',
            format!("economy.state.{}", s.state),
            &(j + 1).to_string(),
            r.rect,
        );
        if r.clicked() || typed {
            goto = Some(s.state);
        }
        if let Some(((m, target), room)) = run.zip(room) {
            act = strip(ui, i18n, m, target, room).or(act.take());
        }
    }
    bf_ui_kit::gap(ui, space::XS);
    (goto, act)
}

fn state_figures(i18n: &I18n, k: &KindRow, s: &StateRow) -> [String; 6] {
    [
        levels_text(i18n, s.levels, s.building),
        count(i18n, s.workers),
        money_short(i18n, s.output),
        if s.levels > 0 {
            pct(i18n, s.utilization)
        } else {
            String::new()
        },
        if k.public {
            String::new()
        } else {
            money_short(i18n, s.profit)
        },
        String::new(),
    ]
}
