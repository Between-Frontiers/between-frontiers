//! Map mode panel at the bottom left: political, resources, climate, land use, with a legend.

use bf_i18n::{Arg, I18n};
use bf_sim::resources::{CLIMATES, FARMS, RESOURCES};
use bf_ui_kit::palette::{fill as paint, map as map_colors, opaque, sea as sea_colors};
use bf_ui_kit::theme::sans;
use bf_ui_kit::tokens::{color, radius, size, space};
use egui::{Align2, Pos2, Rect, Sense, Stroke, Ui, Vec2};

use crate::keys::{self, Tip, id};
use crate::map::MapView;
use crate::map::lens::{self, Lens};
use crate::map::power_lines;
use crate::power_view::{FULL, MapLine, PowerView, SHORT, Standing, Use};
use crate::world::World;

// Wide enough for the nine families in English and Portuguese, as the kit draws them
// (`the_lens_families_fit_across_the_panel` measures them).
const WIDTH: f32 = 764.0;
/// Sets the map's lens and recolours it, open picker or not (a command calls this; the
/// `map.mode_*` commands can pass the family's first lens).
pub fn choose(view: &mut MapView, world: &World, lens: Lens, year: i32) {
    view.lens = lens;
    view.set_palette(lens::palette(world, lens, year));
}

/// The collapsed picker: a button with a magnifier and the lens in use.
pub const BUTTON: Vec2 = Vec2::new(200.0, 40.0);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Family {
    Political,
    Resources,
    Climate,
    Farms,
    Infrastructure,
    Sea,
    /// Ties between countries: influence and blocs.
    Ties,
    /// A metric of each state: people, density, income, schooling, towns, jobs, works.
    States,
    /// The lens of trade, which has panels of its own: the picker only opens it.
    Trade,
}

/// The ties family's list: influence both ways, then the blocs in the order of
/// `blocs_view::KINDS`, then the wars (`lens-ties-*`).
const TIES_ITEMS: [&str; 9] = [
    "influence_over",
    "influence_on",
    "military",
    "monetary",
    "subjects",
    "war",
    "gold",
    "fronts",
    "theatres",
];
/// Index of the war lens in [`TIES_ITEMS`].
const TIES_WAR: usize = 5;
/// Index of the gold standard's lens in [`TIES_ITEMS`].
const TIES_GOLD: usize = 6;
/// Index of the drawn fronts' lens in [`TIES_ITEMS`].
const TIES_FRONTS: usize = 7;
/// Index of the theatres' lens in [`TIES_ITEMS`].
const TIES_THEATRES: usize = 8;

/// Index of a ties lens in [`TIES_ITEMS`].
fn ties_index(lens: Lens) -> Option<usize> {
    match lens {
        Lens::Influence { on, .. } => Some(usize::from(on)),
        Lens::Blocs(k) => Some(2 + k),
        Lens::War => Some(TIES_WAR),
        Lens::Gold => Some(TIES_GOLD),
        Lens::Fronts => Some(TIES_FRONTS),
        Lens::Theatres => Some(TIES_THEATRES),
        _ => None,
    }
}

fn ties_lens(i: usize) -> Lens {
    match i {
        0 | 1 => Lens::Influence {
            issue: 0,
            on: i == 1,
        },
        TIES_WAR => Lens::War,
        TIES_GOLD => Lens::Gold,
        TIES_FRONTS => Lens::Fronts,
        TIES_THEATRES => Lens::Theatres,
        k => Lens::Blocs(k - 2),
    }
}

fn family(lens: Lens) -> Family {
    match lens {
        // Choosing on the map is a moment of the political map, not a mode of its own.
        Lens::Political | Lens::Pick | Lens::Build => Family::Political,
        Lens::Resource(_) => Family::Resources,
        Lens::Climate => Family::Climate,
        Lens::Farm(_) => Family::Farms,
        Lens::Local(_) | Lens::Systems => Family::Infrastructure,
        Lens::Sea => Family::Sea,
        Lens::Influence { .. }
        | Lens::Blocs(_)
        | Lens::War
        | Lens::Fronts
        | Lens::Gold
        | Lens::Theatres => Family::Ties,
        Lens::State(_) => Family::States,
        Lens::Trade => Family::Trade,
    }
}

/// The goods of [`lens::LOCAL_GOODS`], then the systems of power lines.
const INFRA_ITEMS: [&str; 3] = [lens::LOCAL_GOODS[0], lens::LOCAL_GOODS[1], "systems"];

fn infra_lens(i: usize) -> Lens {
    match i {
        i if i < lens::LOCAL_GOODS.len() => Lens::Local(i),
        _ => Lens::Systems,
    }
}

fn items(fam: Family) -> &'static [&'static str] {
    match fam {
        Family::Resources => RESOURCES,
        Family::Farms => FARMS,
        Family::Infrastructure => &INFRA_ITEMS,
        Family::Ties => &TIES_ITEMS,
        Family::States => &crate::state_metric::METRICS,
        _ => &[],
    }
}

// ---------------------------------------------------------------------------------------------
// Layout. The panel is measured from the same regions it is drawn in: a header, the families,
// the list of the family's items (scrolling inside when the room is short) and the legend,
// fixed at the foot. The heights of the families and the legend are what the last frame drew.

/// Padding inside the frame and the gap between regions.
const PAD: f32 = space::LG;
const GAP: f32 = space::SM;
const HEAD_H: f32 = 20.0;
/// Height of a row of the list (two items a row).
const ROW: f32 = 24.0;
/// The list keeps at least this many rows in view.
const MIN_ROWS: f32 = 2.0;

fn families_id() -> egui::Id {
    egui::Id::NULL.with("bf-lens-families")
}

fn legend_id(lens: Lens) -> egui::Id {
    egui::Id::NULL.with(("bf-lens-legend", family(lens) as u8))
}

/// Height of the families' row as drawn last; a guess before the first frame.
fn families_h(ctx: &egui::Context) -> f32 {
    ctx.data(|d| d.get_temp(families_id())).unwrap_or(36.0)
}

/// Height of the legend as drawn last; a guess before the first frame.
fn legend_h(ctx: &egui::Context, lens: Lens) -> f32 {
    let guess = match family(lens) {
        Family::Political | Family::Trade => 0.0,
        Family::Climate => 7.0 * 20.0,
        Family::Sea => 96.0,
        Family::Ties => 80.0,
        _ => 56.0,
    };
    ctx.data(|d| d.get_temp(legend_id(lens))).unwrap_or(guess)
}

/// Where each part of the panel goes inside `frame`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LensLayout {
    pub frame: Rect,
    pub header: Rect,
    pub families: Rect,
    /// The part of the list in view; `None` for a family without a list.
    pub list: Option<Rect>,
    /// The whole list's height (more than the view when it scrolls).
    pub list_h: f32,
    pub legend: Option<Rect>,
}

impl LensLayout {
    /// Lays the regions out in `frame`, the list taking what the others leave.
    fn new(frame: Rect, lens: Lens, families_h: f32, legend_h: f32) -> Self {
        let inner = frame.shrink(PAD);
        let header = Rect::from_min_size(inner.min, Vec2::new(inner.width(), HEAD_H));
        let families = Rect::from_min_size(
            Pos2::new(inner.left(), header.bottom() + GAP),
            Vec2::new(inner.width(), families_h),
        );
        let legend = (legend_h > 0.0).then(|| {
            Rect::from_min_max(
                Pos2::new(inner.left(), inner.bottom() - legend_h),
                inner.max,
            )
        });
        let rows = items(family(lens)).len().div_ceil(2) as f32;
        let list = (rows > 0.0).then(|| {
            let bottom = legend.map_or(inner.bottom(), |l| l.top() - GAP);
            Rect::from_min_max(
                Pos2::new(inner.left(), families.bottom() + GAP),
                Pos2::new(inner.right(), bottom.max(families.bottom() + GAP)),
            )
        });
        Self {
            frame,
            header,
            families,
            list,
            list_h: rows * ROW,
            legend,
        }
    }
}

/// Height the panel needs with its whole list in view.
fn natural_h(lens: Lens, families_h: f32, legend_h: f32) -> f32 {
    let rows = items(family(lens)).len().div_ceil(2) as f32;
    let list = if rows > 0.0 { GAP + rows * ROW } else { 0.0 };
    let legend = if legend_h > 0.0 { GAP + legend_h } else { 0.0 };
    PAD * 2.0 + HEAD_H + GAP + families_h + list + legend
}

/// The least height: the list keeps two rows in view.
fn least_h(lens: Lens, families_h: f32, legend_h: f32) -> f32 {
    let rows = items(family(lens)).len().div_ceil(2) as f32;
    natural_h(lens, families_h, legend_h) - (rows - rows.min(MIN_ROWS)) * ROW
}

/// Size of the panel for a lens in at most `max_h` of height: its whole content, or less
/// with the list scrolling (never less than two rows of it).
pub fn size(ctx: &egui::Context, lens: Lens, max_h: f32) -> Vec2 {
    size_with(lens, max_h, families_h(ctx), legend_h(ctx, lens))
}

fn size_with(lens: Lens, max_h: f32, families_h: f32, legend_h: f32) -> Vec2 {
    let h = natural_h(lens, families_h, legend_h)
        .min(max_h)
        .max(least_h(lens, families_h, legend_h));
    Vec2::new(WIDTH, h)
}

/// The regions of the panel in `frame`, as `show` draws them.
pub fn layout(ctx: &egui::Context, lens: Lens, frame: Rect) -> LensLayout {
    LensLayout::new(frame, lens, families_h(ctx), legend_h(ctx, lens))
}

/// Width inside the frame, where the families have to fit.
pub fn inner_width() -> f32 {
    WIDTH - PAD * 2.0
}

/// The families' names, as the panel shows them.
pub fn family_labels(i18n: &I18n) -> Vec<String> {
    [
        "lens-political",
        "lens-resources",
        "lens-climate",
        "lens-farms",
        "lens-infrastructure",
        "lens-sea",
        "lens-ties",
        "lens-states",
        "lens-trade",
    ]
    .iter()
    .map(|k| i18n.tr(k))
    .collect()
}

/// Every lens, one per family and every item: for checks that go through them all.
pub fn all_lenses() -> Vec<Lens> {
    let mut out = vec![Lens::Political, Lens::Climate];
    out.extend((0..RESOURCES.len()).map(Lens::Resource));
    out.extend((0..FARMS.len()).map(Lens::Farm));
    out.extend((0..INFRA_ITEMS.len()).map(infra_lens));
    out.push(Lens::Sea);
    out.extend((0..TIES_ITEMS.len()).map(ties_lens));
    out.extend((0..crate::state_metric::METRICS.len()).map(Lens::State));
    out
}

/// A list item's name.
fn item_label(i18n: &I18n, fam: Family, key: &str) -> String {
    match fam {
        Family::Resources => i18n.tr(&format!("resource-{key}")),
        Family::Infrastructure if key == "systems" => i18n.tr("lens-systems"),
        Family::Infrastructure => i18n.tr(&format!("good-{key}")),
        Family::Ties => i18n.tr(&format!("lens-ties-{key}")),
        Family::States => i18n.tr(&format!("lens-state-{key}")),
        _ => i18n.tr(&format!("building-{key}")),
    }
}

/// The lens in words: its family, and the resource, crop or good when it has one.
pub fn name(i18n: &I18n, lens: Lens) -> String {
    let fam = match family(lens) {
        Family::Political => "lens-political",
        Family::Resources => "lens-resources",
        Family::Climate => "lens-climate",
        Family::Farms => "lens-farms",
        Family::Infrastructure => "lens-infrastructure",
        Family::Sea => "lens-sea",
        Family::Ties => "lens-ties",
        Family::States => "lens-states",
        Family::Trade => "lens-trade",
    };
    let fam = i18n.tr(fam);
    let item = match lens {
        Lens::Resource(i) => RESOURCES.get(i).map(|k| i18n.tr(&format!("resource-{k}"))),
        Lens::Farm(i) => FARMS.get(i).map(|k| i18n.tr(&format!("building-{k}"))),
        Lens::Local(i) => lens::LOCAL_GOODS
            .get(i)
            .map(|k| i18n.tr(&format!("good-{k}"))),
        Lens::Systems => Some(i18n.tr("lens-systems")),
        Lens::Influence { .. } | Lens::Blocs(_) => ties_index(lens)
            .and_then(|i| TIES_ITEMS.get(i))
            .map(|k| item_label(i18n, Family::Ties, k)),
        Lens::State(i) => crate::state_metric::METRICS
            .get(i)
            .map(|k| item_label(i18n, Family::States, k)),
        _ => None,
    };
    match item {
        Some(item) => format!("{fam} · {item}"),
        None => fam,
    }
}

/// What the player did in the panel.
#[derive(Clone, Debug, Default)]
pub struct LensResponse {
    /// Clicked the link that keeps the panel open or folds it.
    pub toggle_pin: bool,
    /// Finished a choice: an item of a list, or a family without one. Picking a family with a
    /// list leaves the list to choose from.
    pub chosen: bool,
    /// Asked for the lens of trade, which the screen opens.
    pub trade: bool,
    /// Clicked a figure of the power systems.
    pub power: Option<PowerLink>,
}

/// The collapsed picker: a magnifier and the lens in use. True when clicked.
pub fn button(ui: &mut Ui, rect: Rect, i18n: &I18n, lens: Lens, open: bool) -> bool {
    // The systems have their own name, long enough without the family's.
    let label = match lens {
        Lens::Systems => i18n.tr("lens-systems"),
        _ => name(i18n, lens),
    };
    let resp = ui.interact(rect, ui.make_persistent_id("lens-button"), Sense::click());
    let a11y = format!("{}: {label}", i18n.tr("lens-title"));
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, a11y.clone()));
    bf_ui_kit::paint_overlay(ui, rect);
    let p = ui.painter();
    if resp.hovered() || open {
        p.rect_filled(rect.shrink(2.0), radius::MD, color::SURFACE_HOVER);
    }
    // The magnifier, drawn: a ring and a handle.
    let c = rect.left_center() + Vec2::new(20.0, -2.0);
    let tint = if open {
        color::ACCENT_HOVER
    } else {
        color::ACCENT
    };
    p.circle_stroke(c, 7.0, Stroke::new(2.0, tint));
    p.line_segment(
        [c + Vec2::new(5.0, 5.0), c + Vec2::new(10.5, 10.5)],
        Stroke::new(2.5, tint),
    );
    let (g, cut) = super::journal::one_line(
        p,
        &label,
        sans(size::SMALL),
        color::TEXT,
        rect.width() - 50.0,
    );
    p.galley(
        Pos2::new(rect.left() + 38.0, rect.center().y - g.size().y / 2.0),
        g,
        color::TEXT,
    );
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let tip = if cut {
        format!("{}\n{label}", i18n.tr("lens-button-tip"))
    } else {
        i18n.tr("lens-button-tip")
    };
    let tip = keys::tip(ui.ctx(), &tip, id::LENS_PICKER);
    let resp = resp.on_hover_text(bf_ui_kit::tooltip_text(&tip));
    keys::pressed(ui, id::LENS_PICKER, &resp)
}

/// The lens a map mode command picks: the family's first lens, or the one in use when it is
/// already of that family. The influence and blocs commands switch their lens on and off: a
/// second press goes back to the political map.
pub fn mode_lens(mode: usize, current: Lens) -> Lens {
    let lens = match mode {
        0 => Lens::Political,
        1 => Lens::Resource(RESOURCES.iter().position(|r| *r == "copper").unwrap_or(0)),
        2 => Lens::Climate,
        3 => Lens::Farm(0),
        4 => Lens::Local(lens::LOCAL_DEFAULT),
        5 => Lens::Sea,
        6 => Lens::Influence {
            issue: 0,
            on: false,
        },
        8 => Lens::State(0),
        _ => Lens::Blocs(0),
    };
    // The ties commands switch: a second press goes back to the political map.
    match (lens, current) {
        (Lens::Influence { .. }, Lens::Influence { .. }) | (Lens::Blocs(_), Lens::Blocs(_)) => {
            Lens::Political
        }
        (Lens::Influence { .. } | Lens::Blocs(_), _) => lens,
        _ if family(lens) == family(current) => current,
        _ => lens,
    }
}

/// Shows the panel in `frame` and recolours the map when the lens changes. Every part is drawn
/// in its region of [`layout`] and clipped to it, so nothing leaves the frame. With `pinned`
/// given, a link at the top keeps the panel open or folds it back into its button.
#[allow(clippy::too_many_arguments)]
pub fn show(
    ui: &mut Ui,
    frame: Rect,
    i18n: &I18n,
    world: &World,
    view: &mut MapView,
    year: i32,
    pinned: Option<bool>,
) -> LensResponse {
    let mut toggle_pin = false;
    let mut chosen = false;
    let mut trade = false;
    let mut power = None;
    let current = view.lens;
    let fam = family(current);
    let list = items(fam);
    let lay = layout(ui.ctx(), current, frame);
    bf_ui_kit::paint_overlay(ui, frame);
    let block = ui.interact(
        frame,
        ui.make_persistent_id("lens-panel"),
        Sense::click_and_drag(),
    );
    let title = i18n.tr("lens-title");
    block.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Pane, true, title.clone()));
    let region = |ui: &mut Ui, r: Rect| {
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(r));
        child.set_clip_rect(r.intersect(ui.clip_rect()));
        child
    };

    // Header: the title and the pin.
    {
        let mut ui = region(ui, lay.header);
        ui.horizontal(|ui| {
            bf_ui_kit::caption(ui, &title);
            if let Some(pinned) = pinned {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let text = i18n.tr(if pinned { "lens-fold" } else { "lens-pin" });
                    let link = ui
                        .add(
                            egui::Label::new(
                                egui::RichText::new(&text)
                                    .font(sans(size::HINT))
                                    .color(color::ACCENT),
                            )
                            .sense(Sense::click())
                            .selectable(false),
                        )
                        .on_hover_cursor(egui::CursorIcon::PointingHand);
                    let link = link.on_hover_text(keys::tip(ui.ctx(), &text, id::LENS_KEEP_OPEN));
                    if keys::pressed(ui, id::LENS_KEEP_OPEN, &link) {
                        toggle_pin = true;
                    }
                });
            }
        });
    }

    // The families; their height is kept for the next measure.
    let mut next = current;
    {
        let mut ui = region(ui, lay.families);
        // The key tips stand on the tabs' upper edge, a little above the region.
        ui.set_clip_rect(lay.frame.intersect(ui.ctx().content_rect()));
        let mut f = fam;
        let mut options = vec![
            (Family::Political, i18n.tr("lens-political")),
            (Family::Resources, i18n.tr("lens-resources")),
            (Family::Climate, i18n.tr("lens-climate")),
            (Family::Farms, i18n.tr("lens-farms")),
            (Family::Infrastructure, i18n.tr("lens-infrastructure")),
            (Family::Sea, i18n.tr("lens-sea")),
            (Family::Ties, i18n.tr("lens-ties")),
            (Family::States, i18n.tr("lens-states")),
            (Family::Trade, i18n.tr("lens-trade")),
        ];
        let tips = [
            Tip::Command(id::MODE_POLITICAL),
            Tip::Command(id::MODE_RESOURCES),
            Tip::Command(id::MODE_CLIMATE),
            Tip::Command(id::MODE_FARMS),
            Tip::Command(id::MODE_INFRASTRUCTURE),
            Tip::Command(id::MODE_SEA),
            Tip::Command(id::MODE_INFLUENCE),
            Tip::Command(id::MODE_STATES),
            Tip::Command(id::MODE_TRADE),
        ];
        // The lens of trade reads a campaign: the choice of the country has none yet.
        if pinned.is_none() {
            options.retain(|(f, _)| *f != Family::Trade);
        }
        // The keys of these commands are read by the game screen, folded or not.
        let changed = keys::segmented(&mut ui, &mut f, &options, &tips[..options.len()]);
        let used = ui.min_rect().height();
        ui.ctx().data_mut(|d| d.insert_temp(families_id(), used));
        if changed {
            chosen = items(f).is_empty();
            trade = f == Family::Trade;
            next = match f {
                Family::Political => Lens::Political,
                Family::Resources => {
                    Lens::Resource(RESOURCES.iter().position(|r| *r == "copper").unwrap_or(0))
                }
                Family::Climate => Lens::Climate,
                Family::Farms => Lens::Farm(0),
                Family::Infrastructure => Lens::Local(lens::LOCAL_DEFAULT),
                Family::Sea => Lens::Sea,
                Family::Ties => ties_lens(0),
                Family::States => Lens::State(0),
                Family::Trade => current,
            };
        }
    }

    // The list, scrolling inside its region when the room is short.
    if let Some(area) = lay.list {
        let selected = match current {
            Lens::Resource(i) | Lens::Farm(i) | Lens::Local(i) | Lens::State(i) => i,
            Lens::Systems => INFRA_ITEMS.len() - 1,
            Lens::Influence { .. } | Lens::Blocs(_) | Lens::War | Lens::Fronts | Lens::Gold => {
                ties_index(current).unwrap_or(usize::MAX)
            }
            _ => usize::MAX,
        };
        let mut ui = region(ui, area);
        egui::ScrollArea::vertical()
            .id_salt(("lens-list", fam as u8))
            .max_height(area.height())
            .auto_shrink([false, false])
            .show(&mut ui, |ui| {
                let width = ui.available_width()
                    - if lay.list_h > area.height() {
                        12.0
                    } else {
                        0.0
                    };
                let (rows_rect, _) =
                    ui.allocate_exact_size(Vec2::new(width, lay.list_h), Sense::hover());
                let col_w = (width - space::SM) / 2.0;
                for (i, key) in list.iter().enumerate() {
                    // The systems are no choice in a game without the lines.
                    if *key == "systems" && world.live_power.is_none() {
                        continue;
                    }
                    let r = Rect::from_min_size(
                        Pos2::new(
                            rows_rect.left() + (i % 2) as f32 * (col_w + space::SM),
                            rows_rect.top() + (i / 2) as f32 * ROW,
                        ),
                        Vec2::new(col_w, ROW - 2.0),
                    );
                    let id = ui.make_persistent_id(("lens-item", i));
                    let resp = ui.interact(r, id, Sense::click());
                    let label = item_label(i18n, fam, key);
                    resp.widget_info(|| {
                        egui::WidgetInfo::labeled(egui::Role::Button, true, label.clone())
                    });
                    let on = i == selected;
                    let painter = ui.painter();
                    if on {
                        painter.rect(
                            r,
                            radius::SM,
                            color::ACCENT_SOFT,
                            Stroke::new(1.0, color::ACCENT.gamma_multiply(0.6)),
                            egui::StrokeKind::Inside,
                        );
                    } else if resp.hovered() {
                        painter.rect_filled(r, radius::SM, color::SURFACE_HOVER);
                    }
                    let (g, _) = super::journal::one_line(
                        painter,
                        &label,
                        sans(size::NOTE),
                        if on { color::ACCENT } else { color::TEXT },
                        r.width() - 12.0,
                    );
                    painter.galley(
                        Pos2::new(r.left() + 8.0, r.center().y - g.size().y / 2.0),
                        g,
                        color::TEXT,
                    );
                    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                    if resp.clicked() || keys::item(ui, 'W', format!("lens.item.{key}"), key, r) {
                        chosen = true;
                        next = match fam {
                            Family::Resources => Lens::Resource(i),
                            Family::Infrastructure => infra_lens(i),
                            Family::Ties => ties_lens(i),
                            Family::States => Lens::State(i),
                            _ => Lens::Farm(i),
                        };
                    }
                }
            });
    }

    // The legend, fixed at the foot; its height is kept for the next measure.
    {
        let area = lay.legend.unwrap_or(Rect::from_min_size(
            Pos2::new(lay.header.left(), frame.bottom() - PAD),
            Vec2::new(lay.header.width(), 0.0),
        ));
        // Drawn from the top of its region; a taller legend than measured is clipped once and
        // measured whole for the next frame.
        let mut ui = region(
            ui,
            Rect::from_min_size(area.min, Vec2::new(area.width(), 400.0)),
        );
        ui.set_clip_rect(area.intersect(ui.clip_rect()));
        ui.spacing_mut().item_spacing.y = space::XS;
        let top = ui.cursor().top();
        let zones = view.ground && !world.live_traded.is_empty();
        let bare = matches!(current, Lens::Pick | Lens::Build | Lens::Trade)
            || (current == Lens::Political && !zones);
        if !bare {
            // The systems are read on the map itself, so their legend grows with its letters.
            let grown = current == Lens::Systems && super::large(ui.ctx());
            power = bf_ui_kit::larger(&mut ui, grown, |ui| legend(ui, i18n, current, world, view));
        }
        let used = if bare {
            0.0
        } else {
            ui.min_rect().bottom() - top
        };
        ui.ctx()
            .data_mut(|d| d.insert_temp(legend_id(current), used.max(0.0)));
    }

    if next != current {
        choose(view, world, next, year);
    }
    LensResponse {
        toggle_pin,
        chosen,
        trade,
        power,
    }
}

fn ramp(ui: &mut Ui, from: [u8; 4], to: [u8; 4], low: &str, high: &str) {
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 30.0), Sense::hover());
    let bar = Rect::from_min_size(rect.min, Vec2::new(w, 10.0));
    let mut mesh = egui::Mesh::default();
    let c = |x: [u8; 4]| paint([x[0], x[1], x[2]]);
    mesh.colored_vertex(bar.left_top(), c(from));
    mesh.colored_vertex(bar.right_top(), c(to));
    mesh.colored_vertex(bar.right_bottom(), c(to));
    mesh.colored_vertex(bar.left_bottom(), c(from));
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    let painter = ui.painter();
    painter.add(mesh);
    painter.rect_stroke(
        bar,
        radius::XS,
        Stroke::new(1.0, color::BORDER),
        egui::StrokeKind::Inside,
    );
    painter.text(
        Pos2::new(bar.left(), bar.bottom() + 4.0),
        Align2::LEFT_TOP,
        low,
        sans(size::MARK),
        color::TEXT_MUTED,
    );
    painter.text(
        Pos2::new(bar.right(), bar.bottom() + 4.0),
        Align2::RIGHT_TOP,
        high,
        sans(size::MARK),
        color::TEXT_MUTED,
    );
}

fn legend(
    ui: &mut Ui,
    i18n: &I18n,
    current: Lens,
    world: &World,
    view: &MapView,
) -> Option<PowerLink> {
    if current == Lens::Political {
        // The one mark of the political map that no name on it explains.
        let glow = bf_ui_kit::palette::map::trade_glow(255).to_array();
        swatch(ui, glow, false, &i18n.tr("legend-trade-zone"));
        if world.live_occupation.is_some() {
            occupation_legend(ui, i18n);
        }
        return None;
    }
    if current == Lens::Sea {
        sea_legend(ui, i18n);
        return None;
    }
    if let Lens::Influence { issue, on } = current {
        let _ = issue;
        influence_legend(ui, i18n, world, on);
        return None;
    }
    if let Lens::Blocs(kind) = current {
        blocs_legend(ui, i18n, world, kind);
        return None;
    }
    if current == Lens::War {
        war_legend(ui, i18n, world);
        return None;
    }
    if current == Lens::Fronts {
        fronts_legend(ui, i18n, world);
        return None;
    }
    if current == Lens::Gold {
        gold_legend(ui, i18n, world);
        return None;
    }
    if current == Lens::Systems {
        // Before the map is first drawn it has no camera, and nothing is in sight.
        let sight = (view.camera.as_ref())
            .map(|c| view.wires.in_sight(ui.ctx().content_rect(), c))
            .unwrap_or_default();
        return systems_legend(ui, i18n, world, &sight);
    }
    if current == Lens::Theatres {
        let Some(t) = world.theatres.as_deref() else {
            bf_ui_kit::small(ui, &i18n.tr("lens-no-data"));
            return None;
        };
        let names = t.list.iter().map(|(key, _)| theatre_name(i18n, key));
        let hue = |i: usize| crate::map::theatres::hue(i as u8);
        two_columns(ui, names.enumerate().map(|(i, name)| (hue(i), name)));
        return None;
    }
    if let Lens::State(m) = current {
        state_legend(ui, i18n, world, m);
        return None;
    }
    if let Lens::Local(_) = current {
        if world.live_local.is_empty() {
            bf_ui_kit::small(ui, &i18n.tr("lens-no-data"));
            return None;
        }
        bf_ui_kit::caption(ui, &i18n.tr("legend-local"));
        ramp(
            ui,
            lens::met_color(0.0),
            lens::met_color(1.0),
            &i18n.tr("legend-unmet"),
            &i18n.tr("legend-met"),
        );
        return None;
    }
    if !world.has_resources() {
        bf_ui_kit::small(ui, &i18n.tr("lens-no-data"));
        return None;
    }
    match current {
        Lens::Resource(i) => {
            let key = RESOURCES[i];
            bf_ui_kit::caption(ui, &i18n.tr("legend-deposit"));
            ramp(
                ui,
                lens::ramp_color(key, 1),
                lens::ramp_color(key, 5),
                &i18n.tr("legend-small"),
                &i18n.tr("legend-large"),
            );
        }
        Lens::Farm(_) => {
            bf_ui_kit::caption(ui, &i18n.tr("legend-suitability"));
            ramp(
                ui,
                opaque(map_colors::EMPTY),
                opaque(map_colors::FARM_HIGH),
                &i18n.tr("legend-low"),
                &i18n.tr("legend-high"),
            );
        }
        Lens::Climate => {
            let name = |k: &&str| i18n.tr(&format!("climate-{k}"));
            let names = CLIMATES.iter().map(name);
            two_columns(ui, map_colors::CLIMATES.into_iter().zip(names));
        }
        Lens::Political
        | Lens::Pick
        | Lens::Build
        | Lens::Trade
        | Lens::Local(_)
        | Lens::Systems
        | Lens::Sea
        | Lens::Influence { .. }
        | Lens::Blocs(_)
        | Lens::War
        | Lens::Fronts
        | Lens::Gold
        | Lens::Theatres
        | Lens::State(_) => {}
    }
    None
}

/// What a figure of the power systems leads to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PowerLink {
    /// The map goes to these states, by id, and outlines those of `marked`, by index.
    Frame {
        states: Vec<u16>,
        marked: Vec<usize>,
    },
    /// The power lines of the works.
    Works,
}

/// The ways a line stands, as the legend names them, each with its tip; those of `only` alone.
fn strokes(ui: &mut Ui, i18n: &I18n, width: f32, only: impl Fn(Standing) -> bool) {
    let full = share(i18n, FULL);
    for (standing, key) in [
        (Standing::Working, "legend-line-working"),
        (Standing::Full, "legend-line-full"),
        (Standing::Parted, "legend-line-cut"),
        (Standing::GoingUp, "legend-line-going-up"),
    ] {
        if !only(standing) {
            continue;
        }
        let tip = match standing {
            Standing::Full => i18n.tr_args(
                "legend-line-full-tip",
                &[("share", Arg::String(full.clone()))],
            ),
            Standing::Parted => i18n.tr("legend-line-cut-tip"),
            Standing::GoingUp => i18n.tr("legend-line-going-up-tip"),
            _ => i18n.tr("legend-line-working-tip"),
        };
        let r = bf_ui_kit::legend_item(ui, Vec2::new(width, 14.0), &i18n.tr(key), &tip);
        power_lines::sample(ui, r, standing, true);
    }
}

/// The ways the lines of the player's country stand that are not plainly in service, as the legend
/// names them.
fn unlike(view: &PowerView, standing: Standing) -> bool {
    let named = |s| {
        if s == Standing::Fought {
            Standing::Parted
        } else {
            s
        }
    };
    let here = |l: &&MapLine| l.mine && named(l.standing) == standing;
    standing != Standing::Working && view.lines.iter().any(|l| here(&l))
}

/// The strip has a row for the strokes: the map draws lines, and some are to be told apart.
pub fn strip_strokes(world: &World, zoom: f32) -> bool {
    let all = [Standing::Full, Standing::Parted, Standing::GoingUp];
    let view = world.live_power.as_deref();
    zoom >= power_lines::LINES_FROM && view.is_some_and(|v| all.into_iter().any(|s| unlike(v, s)))
}

fn share(i18n: &I18n, x: f64) -> String {
    crate::text::pct_text(i18n, i18n.decimal(x * 100.0, 0))
}

/// The share of the demand met. One that lacks power never reads as the limit that says so: it
/// takes a decimal, cut and not rounded ("89,7 %", not "90 %").
pub fn met_text(i18n: &I18n, met: f64) -> String {
    if met < SHORT && (met * 100.0).round() >= SHORT * 100.0 {
        let cut = (met * 1000.0).floor() / 10.0;
        return crate::text::pct_text(i18n, i18n.decimal(cut, 1));
    }
    share(i18n, met)
}

/// The player's country in one row: its name and its figures, each a link to what it counts. What
/// fails is there only when it does, with its sign.
fn power_figures(ui: &mut Ui, i18n: &I18n, world: &World, view: &PowerView) -> Option<PowerLink> {
    let Some(home) = view.home() else {
        let args = [("systems", Arg::Num(view.systems.len() as f64))];
        bf_ui_kit::small(ui, &i18n.tr_args("legend-systems-count", &args));
        return None;
    };
    let country = (view.mine.iter().position(|m| *m))
        .and_then(|s| world.states.get(s)?.owner)
        .and_then(|c| world.countries.get(c));
    if let Some(c) = country {
        let name = crate::text::country_name(i18n, &c.def.tag);
        let ink = bf_ui_kit::ink(ui).text;
        let text = egui::RichText::new(name);
        let text = text
            .font(bf_ui_kit::theme::sans_semibold(size::SMALL))
            .color(ink);
        ui.add(egui::Label::new(text).selectable(false));
    }
    let go = |states: Vec<usize>, marked: Vec<usize>| PowerLink::Frame {
        states: (states.into_iter())
            .filter_map(|s| Some(world.states.get(s)?.def.id))
            .collect(),
        marked,
    };
    let mine = || (0..view.of.len()).filter(|&s| view.is_mine(s));
    let largest = view.largest_at_home();
    let alone: Vec<usize> = view.alone_at_home().collect();
    let short: Vec<usize> = view.short_at_home().collect();
    let full = |l: &&MapLine| l.mine && l.standing == Standing::Full;
    let full: Vec<usize> = (view.lines.iter().filter(full).flat_map(|l| l.states)).collect();
    let n = |n: usize| Arg::Num(n as f64);
    let figures = [
        (
            home.systems,
            false,
            i18n.tr_args("legend-systems-home", &[("systems", n(home.systems))]),
            go(largest.clone(), largest),
        ),
        (
            // Where the player acts: the states without a line, in their country.
            home.states,
            false,
            i18n.tr_args(
                "legend-systems-linked",
                &[("linked", n(home.linked)), ("states", n(home.states))],
            ),
            go(mine().collect(), alone),
        ),
        (
            home.going_up,
            false,
            i18n.tr_args("legend-systems-works", &[("lines", n(home.going_up))]),
            PowerLink::Works,
        ),
        (
            home.full,
            true,
            i18n.tr_args("legend-systems-full", &[("lines", n(home.full))]),
            go(full.clone(), full),
        ),
        (
            home.short,
            true,
            i18n.tr_args("legend-systems-lacking", &[("states", n(home.short))]),
            go(short.clone(), short),
        ),
    ];
    let mut out = None;
    for (i, (count, fails, text, to)) in figures.into_iter().enumerate() {
        if count == 0 {
            if !fails {
                bf_ui_kit::small(ui, &text);
            }
            continue;
        }
        if fails {
            let (at, _) = ui.allocate_exact_size(Vec2::splat(size::BODY), Sense::hover());
            let tint = bf_ui_kit::ink(ui).danger;
            bf_ui_kit::paint_icon(ui, bf_ui_kit::Icon::Alert, at, tint);
        }
        let link = bf_ui_kit::link_plain(ui, &text);
        let id = format!("lens.power.{}", i + 1);
        if link.clicked() || keys::item(ui, 'P', id, &(i + 1).to_string(), link.rect) {
            out = Some(to);
        }
    }
    out
}

/// The systems of power lines: how the player's country stands, and what the strokes, the nodes
/// and the tones in `sight` say.
fn systems_legend(
    ui: &mut Ui,
    i18n: &I18n,
    world: &World,
    sight: &power_lines::InSight,
) -> Option<PowerLink> {
    let view = world.live_power.as_deref()?;
    let out = (ui.horizontal_wrapped(|ui| power_figures(ui, i18n, world, view))).inner;
    // Those not plainly in service are told for the whole country, as its figures over them.
    let shown = |s: Standing| match view.home() {
        Some(_) if s != Standing::Working => sight.drawn && unlike(view, s),
        _ => {
            sight.standing.contains(&s)
                || s == Standing::Parted && sight.standing.contains(&Standing::Fought)
        }
    };
    let ways = [
        Standing::Working,
        Standing::Full,
        Standing::Parted,
        Standing::GoingUp,
    ];
    if sight.full_abroad || ways.into_iter().any(shown) {
        ui.horizontal_wrapped(|ui| {
            strokes(ui, i18n, 40.0, shown);
            if sight.full_abroad {
                let full = [("share", Arg::String(share(i18n, FULL)))];
                let tip = i18n.tr_args("legend-line-full-abroad-tip", &full);
                let name = i18n.tr("legend-line-full-abroad");
                let r = bf_ui_kit::legend_item(ui, Vec2::new(40.0, 14.0), &name, &tip);
                power_lines::sample(ui, r, Standing::Full, false);
            }
        });
    }
    ui.horizontal_wrapped(|ui| {
        let mark = Vec2::splat(14.0);
        for (joined, key) in [(true, "legend-node-joined"), (false, "legend-node-alone")] {
            if !sight.nodes[usize::from(!joined)] {
                continue;
            }
            let r = bf_ui_kit::legend_item(ui, mark, &i18n.tr(key), "");
            power_lines::sample_node(ui, r.center(), joined);
        }
        if sight.short {
            let below = [("share", Arg::String(share(i18n, SHORT)))];
            let tip = i18n.tr_args("legend-systems-short-tip", &below);
            let r = bf_ui_kit::legend_item(ui, mark, &i18n.tr("legend-systems-short"), &tip);
            power_lines::sample_short(ui, r.center());
        }
        let tones = [
            (
                map_colors::SYSTEMS[0],
                "legend-systems",
                i18n.tr("legend-systems-tip"),
            ),
            (
                map_colors::HOME_ALONE,
                "legend-systems-alone",
                String::new(),
            ),
            (map_colors::FOREIGN, "legend-systems-foreign", String::new()),
        ];
        let seen = tones.into_iter().zip(sight.tones).filter(|t| t.1);
        for ((tone, key, tip), _) in seen {
            let side = Vec2::new(16.0, 12.0);
            // Of the player's systems, every colour they may have.
            let own = [tone];
            let tones: &[[u8; 3]] = match key {
                "legend-systems" => &map_colors::SYSTEMS,
                _ => &own,
            };
            let room = Vec2::new(side.x * tones.len() as f32, side.y);
            let r = bf_ui_kit::legend_item(ui, room, &i18n.tr(key), &tip);
            for (i, tone) in tones.iter().enumerate() {
                let at = r.min + Vec2::new(side.x * i as f32, 0.0);
                power_lines::sample_tone(ui, Rect::from_min_size(at, side), *tone);
            }
        }
    });
    out
}

/// Width of the strip over the folded picker, and the height of one of its rows.
const STRIP: Vec2 = Vec2::new(600.0, 26.0);

/// The strip's height: the figures, and the strokes under them where there are any.
fn strip_h(strokes: bool) -> f32 {
    let rows = if strokes { 2.0 } else { 1.0 };
    rows * STRIP.y + space::XS
}

/// The folded picker's size, `least` with the buttons alone: the lens of the systems has a strip
/// over them, with a row more for its `strokes`, larger on a `large` screen.
pub fn folded_size(lens: Lens, (strokes, large): (bool, bool), least: Vec2) -> Vec2 {
    match lens {
        Lens::Systems => {
            let wide = if large { STRIP.x * 1.17 } else { STRIP.x };
            Vec2::new(least.x.max(wide), least.y + space::XS + strip_h(strokes))
        }
        _ => least,
    }
}

/// The strip and the buttons in the folded picker's place.
pub fn split_strip(r: Rect, lens: Lens, least: Vec2) -> (Option<Rect>, Rect) {
    if lens != Lens::Systems {
        return (None, r);
    }
    let foot = Pos2::new(r.left(), r.bottom() - least.y);
    let strip = Rect::from_min_max(r.min, Pos2::new(r.right(), foot.y - space::XS));
    (Some(strip), Rect::from_min_size(foot, least))
}

/// How the player's country stands, over the folded picker, and the strokes of its lines that are
/// not plainly in service.
pub fn strip(ui: &mut Ui, rect: Rect, i18n: &I18n, world: &World) -> Option<PowerLink> {
    let on = super::large(ui.ctx());
    bf_ui_kit::larger(ui, on, |ui| strip_rows(ui, rect, i18n, world))
}

fn strip_rows(ui: &mut Ui, rect: Rect, i18n: &I18n, world: &World) -> Option<PowerLink> {
    let view = world.live_power.as_deref()?;
    bf_ui_kit::paint_overlay(ui, rect);
    ui.interact(
        rect,
        ui.make_persistent_id("lens-strip"),
        Sense::click_and_drag(),
    );
    let inner = rect.shrink2(Vec2::new(space::SM, space::XS / 2.0));
    let layout = egui::Layout::left_to_right(egui::Align::Center);
    let row = |ui: &mut Ui, n: f32| {
        let at = Pos2::new(inner.left(), inner.top() + n * STRIP.y);
        let r = Rect::from_min_size(at, Vec2::new(inner.width(), STRIP.y));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(r).layout(layout));
        child.set_clip_rect(rect.intersect(ui.clip_rect()));
        child.spacing_mut().item_spacing.x = space::SM;
        child
    };
    if inner.height() > STRIP.y * 1.5 {
        strokes(&mut row(ui, 1.0), i18n, 32.0, |s| unlike(view, s));
    }
    power_figures(&mut row(ui, 0.0), i18n, world, view)
}

/// What the state itself asks for and what its factories wait for, then the same of its system,
/// each on a line of its own, and the shortage. The figures of the state are those of the works.
fn systems_tip(i18n: &I18n, world: &World, state: usize) -> Option<String> {
    let view = world.live_power.as_deref()?;
    let system = view.system_of(state);
    let own = *view.used.get(state)?;
    let asks = |key: &str, used: Use| {
        let [demand, got] =
            [used.demand, used.demand * used.met].map(|mwh| super::works_lines::gwh(i18n, mwh));
        let args = [
            ("demand", Arg::String(demand)),
            ("got", Arg::String(got)),
            ("met", Arg::String(met_text(i18n, used.met))),
        ];
        i18n.tr_args(key, &args)
    };
    // What rounds to nothing is not told.
    let waits = |key: &str, mwh: f64| {
        let waiting = Arg::String(super::works_lines::gwh(i18n, mwh));
        (mwh >= 5.0).then(|| i18n.tr_args(key, &[("waiting", waiting)]))
    };
    let waiting = |s: usize| view.waiting.get(s).copied().unwrap_or(0.0);
    let mut tip = Vec::new();
    match system {
        Some(s) => {
            tip.push(asks("tip-systems-own", own));
            tip.extend(waits("tip-systems-own-waiting", waiting(state)));
            let head = world.states.get(s.head)?;
            let name = crate::text::state_name(i18n, &head.def);
            let args = [
                ("name", Arg::String(name)),
                ("states", Arg::Num(s.states.len() as f64)),
            ];
            tip.push(i18n.tr_args("tip-systems", &args));
            tip.push(asks("tip-systems-use", s.used));
            let all = s.states.iter().map(|&s| waiting(s)).sum();
            tip.extend(waits("tip-systems-waiting-all", all));
        }
        None => {
            tip.push(i18n.tr("tip-systems-alone"));
            tip.push(asks("tip-systems-use-alone", own));
            tip.extend(waits("tip-systems-waiting", waiting(state)));
        }
    }
    if system.map_or(own, |s| s.used).short() {
        let below = [("share", Arg::String(share(i18n, SHORT)))];
        tip.push(i18n.tr_args("tip-systems-short", &below));
    }
    Some(tip.join("\n"))
}

/// A legend of many colours, each with its name, in two columns.
fn two_columns(ui: &mut Ui, items: impl ExactSizeIterator<Item = ([u8; 3], String)>) {
    let w = ui.available_width();
    let rows = items.len().div_ceil(2);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, rows as f32 * 20.0), Sense::hover());
    let painter = ui.painter();
    for (i, (c, name)) in items.enumerate() {
        let x = rect.left() + (i % 2) as f32 * (w / 2.0);
        let y = rect.top() + (i / 2) as f32 * 20.0;
        painter.rect_filled(
            Rect::from_min_size(Pos2::new(x, y + 3.0), Vec2::splat(12.0)),
            radius::XS,
            paint(c),
        );
        painter.text(
            Pos2::new(x + 18.0, y + 9.0),
            Align2::LEFT_CENTER,
            name,
            sans(size::CAPTION),
            color::TEXT,
        );
    }
}

/// The name of the theatre with this key in `data/map/theatres.ron`.
pub fn theatre_name(i18n: &I18n, key: &str) -> String {
    i18n.tr(&format!("theatre-{key}"))
}

/// The sea lens: the ice of each zone, and how to ask for a route.
fn sea_legend(ui: &mut Ui, i18n: &I18n) {
    bf_ui_kit::caption(ui, &i18n.tr("legend-sea-ice"));
    ui.horizontal_wrapped(|ui| {
        for (key, fill, hatch) in [
            (
                "sea-ice-free",
                sea_colors::zone(3).gamma_multiply(2.5),
                None,
            ),
            (
                "sea-ice-seasonal",
                sea_colors::zone(3).gamma_multiply(2.5),
                Some(sea_colors::LEGEND_ICE_SEASONAL),
            ),
            (
                "sea-ice-permanent",
                sea_colors::LEGEND_ICE,
                Some(sea_colors::LEGEND_ICE_LINE),
            ),
        ] {
            let (r, _) = ui.allocate_exact_size(Vec2::new(16.0, 12.0), Sense::hover());
            ui.painter().rect_filled(r, radius::XS, fill);
            if let Some(h) = hatch {
                for k in 0..3 {
                    let x = r.left() + 3.0 + k as f32 * 5.0;
                    ui.painter().line_segment(
                        [Pos2::new(x, r.bottom()), Pos2::new(x + 4.0, r.top())],
                        Stroke::new(1.0, h),
                    );
                }
            }
            ui.label(
                egui::RichText::new(i18n.tr(key))
                    .font(sans(size::CAPTION))
                    .color(color::TEXT),
            );
            ui.add_space(space::SM);
        }
    });
    bf_ui_kit::caption(ui, &i18n.tr("legend-sea-trade"));
    bf_ui_kit::small(ui, &i18n.tr("legend-sea-trade-tip"));
    bf_ui_kit::small(ui, &i18n.tr("legend-sea-route"));
}

/// The trade zone the state is part of, while the map shows them.
pub fn zone_tip(
    i18n: &I18n,
    world: &World,
    view: &crate::map::MapView,
    state: usize,
) -> Option<String> {
    let zone = view.zones.of_state(state)?;
    let heart = zone.states[0];
    let city = view.cities.name_of(heart).map_or_else(
        || crate::text::state_name(i18n, &world.states[heart].def),
        |name| {
            match i18n.locale() {
                bf_i18n::Locale::PtBr => &name.pt,
                _ => &name.en,
            }
            .clone()
        },
    );
    let share = crate::text::pct_text(i18n, i18n.decimal(zone.share * 100.0, 1));
    let mut tip = i18n.tr_args(
        "tip-trade-zone",
        &[
            ("city", Arg::String(city)),
            ("share", Arg::String(share)),
            ("states", Arg::Num(zone.states.len() as f64)),
        ],
    );
    for (line, goods) in [
        ("tip-trade-zone-sells", &zone.sells),
        ("tip-trade-zone-buys", &zone.buys),
    ] {
        let keys = goods.iter().filter_map(|&g| world.live_traded.goods.get(g));
        let names: Vec<String> = keys.map(|k| i18n.tr(&format!("good-{k}"))).collect();
        if !names.is_empty() {
            tip.push('\n');
            tip += &i18n.tr_args(line, &[("goods", Arg::String(names.join(", ")))]);
        }
    }
    Some(tip)
}

/// The name of a monument of 1925 and, when it is known, the year it was done.
pub fn landmark_tip(i18n: &I18n, m: &crate::map::landmark::Standing) -> (String, String) {
    let name = match i18n.locale() {
        bf_i18n::Locale::PtBr => &m.name.pt,
        _ => &m.name.en,
    };
    let done = m.finished.map(|year| {
        let line = match year {
            ..0 => "tip-landmark-bc",
            0..1000 => "tip-landmark-ad",
            _ => "tip-landmark-year",
        };
        let year = Arg::String(year.unsigned_abs().to_string());
        i18n.tr_args(line, &[("year", year)])
    });
    (name.clone(), done.unwrap_or_default())
}

/// Extra tooltip line for the state under the pointer in the current lens.
pub fn tooltip_line(
    i18n: &I18n,
    world: &World,
    state: usize,
    lens: Lens,
    year: i32,
) -> Option<String> {
    match lens {
        Lens::Political | Lens::Sea | Lens::Build | Lens::Trade => None,
        Lens::Pick => {
            let id = world.states.get(state)?.def.id;
            let valid = world.live_pick.as_ref()?.valid.contains(&id);
            (!valid).then(|| i18n.tr("pick-tip-invalid"))
        }
        Lens::Influence { issue, on } => influence_tip(i18n, world, state, issue, on),
        Lens::Blocs(kind) => blocs_tip(i18n, world, state, kind),
        Lens::War => war_tip(i18n, world, state),
        Lens::Fronts => fronts_tip(i18n, world, state),
        Lens::Gold => gold_tip(i18n, world, state),
        Lens::Theatres => {
            let of = world.theatres.as_deref()?;
            let t = of.of(world.states.get(state)?.def.id)?;
            let name = Arg::String(theatre_name(i18n, &of.list[usize::from(t)].0));
            Some(i18n.tr_args("tip-theatre", &[("theatre", name)]))
        }
        Lens::Systems => systems_tip(i18n, world, state),
        Lens::State(m) => state_tip(i18n, world, state, m),
        Lens::Local(i) => {
            let v = world.live_local.get(state)?.get(i).copied()?;
            if v < 0.0 {
                return None;
            }
            Some(i18n.tr_args(
                "tip-local",
                &[
                    (
                        "good",
                        Arg::String(i18n.tr(&format!("good-{}", lens::LOCAL_GOODS[i]))),
                    ),
                    (
                        "share",
                        Arg::String(crate::text::pct_text(
                            i18n,
                            i18n.decimal(f64::from(v) * 100.0, 0),
                        )),
                    ),
                ],
            ))
        }
        Lens::Resource(i) => {
            let key = RESOURCES[i];
            let d = world.deposits[state]
                .iter()
                .filter(|d| d.resource == key && d.discovered <= year)
                .max_by_key(|d| d.size)?;
            Some(i18n.tr_args(
                "tip-deposit",
                &[
                    ("resource", Arg::String(i18n.tr(&format!("resource-{key}")))),
                    ("size", Arg::Num(d.size as f64)),
                ],
            ))
        }
        Lens::Climate => {
            let land = world.land[state].as_ref()?;
            let (key, share) = land.climate.iter().max_by(|a, b| a.1.total_cmp(&b.1))?;
            Some(i18n.tr_args(
                "tip-climate",
                &[
                    ("climate", Arg::String(i18n.tr(&format!("climate-{key}")))),
                    (
                        "share",
                        Arg::String(crate::text::pct_text(
                            i18n,
                            i18n.decimal(*share as f64 * 100.0, 0),
                        )),
                    ),
                ],
            ))
        }
        Lens::Farm(i) => {
            let key = FARMS[i];
            let land = world.land[state].as_ref()?;
            let v = land.farms.iter().find(|(k, _)| k == key).map(|(_, v)| *v)?;
            Some(i18n.tr_args(
                "tip-farm",
                &[
                    ("farm", Arg::String(i18n.tr(&format!("building-{key}")))),
                    ("value", Arg::String(i18n.decimal(v as f64, 2))),
                ],
            ))
        }
    }
}

/// A share of GDP as a percentage: two decimals, influence is small.
fn gdp_pct(i18n: &I18n, x: f64) -> String {
    crate::text::pct_text(i18n, i18n.decimal(x * 100.0, 2))
}

/// A colour swatch with its label beside it: every colour of a legend says what it is.
fn swatch(ui: &mut Ui, fill: [u8; 4], hatch: bool, label: &str) {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(Vec2::new(16.0, 12.0), Sense::hover());
        ui.painter()
            .rect_filled(r, radius::XS, paint([fill[0], fill[1], fill[2]]));
        if hatch {
            for k in 0..3 {
                let x = r.left() + 2.0 + k as f32 * 5.0;
                ui.painter().line_segment(
                    [Pos2::new(x, r.top()), Pos2::new(x + 5.0, r.bottom())],
                    Stroke::new(1.2, color::KEYLINE),
                );
            }
        }
        ui.painter().rect_stroke(
            r,
            radius::XS,
            Stroke::new(1.0, color::BORDER),
            egui::StrokeKind::Inside,
        );
        ui.add(
            egui::Label::new(
                egui::RichText::new(label)
                    .font(sans(size::CAPTION))
                    .color(color::TEXT),
            )
            .wrap(),
        );
    });
}

/// The influence lens: its unit, the ramp with its marks, the country in focus and "nothing
/// measured". The largest issue and its channels are in the tooltip.
fn influence_legend(ui: &mut Ui, i18n: &I18n, world: &World, on: bool) {
    let Some(v) = world.live_influence.as_deref() else {
        bf_ui_kit::small(ui, &i18n.tr("lens-influence-none"));
        return;
    };
    let focus = crate::text::country_name(i18n, &v.tag);
    bf_ui_kit::small(
        ui,
        &i18n.tr_args(
            if on {
                "legend-influence-unit-on"
            } else {
                "legend-influence-unit-over"
            },
            &[
                ("country", Arg::String(focus.clone())),
                (
                    "article",
                    Arg::String(crate::text::country_article(i18n, &v.tag)),
                ),
            ],
        ),
    );
    // The ramp with a mark at each decade: 0.01 %, 0.1 %, 1 %, 10 %.
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 22.0), Sense::hover());
    let bar = Rect::from_min_size(rect.min, Vec2::new(w, 7.0));
    let steps = 24;
    let painter = ui.painter();
    for k in 0..steps {
        let t0 = k as f32 / steps as f32;
        let t1 = (k + 1) as f32 / steps as f32;
        let share = 10f64.powf(f64::from(t0) * 3.0 - 4.0);
        let c = lens::influence_color(share);
        painter.rect_filled(
            Rect::from_min_max(
                Pos2::new(bar.left() + t0 * w, bar.top()),
                Pos2::new(bar.left() + t1 * w, bar.bottom()),
            ),
            0,
            paint([c[0], c[1], c[2]]),
        );
    }
    painter.rect_stroke(
        bar,
        radius::XS,
        Stroke::new(1.0, color::BORDER),
        egui::StrokeKind::Inside,
    );
    for (k, share) in lens::INFLUENCE_DECADES.iter().enumerate() {
        let x = bar.left() + lens::influence_t(*share) * w;
        let align = match k {
            0 => Align2::LEFT_TOP,
            3 => Align2::RIGHT_TOP,
            _ => Align2::CENTER_TOP,
        };
        painter.text(
            Pos2::new(x, bar.bottom() + 2.0),
            align,
            decade(i18n, *share),
            sans(size::MARK),
            color::TEXT_MUTED,
        );
    }
    ui.horizontal_wrapped(|ui| {
        swatch(
            ui,
            opaque(map_colors::FOCUS),
            false,
            &i18n.tr_args("legend-influence-focus", &[("country", Arg::String(focus))]),
        );
        ui.add_space(space::SM);
        swatch(
            ui,
            opaque(map_colors::EMPTY),
            false,
            &i18n.tr("legend-influence-nothing"),
        );
        ui.add_space(space::SM);
        swatch(
            ui,
            lens::UNMEASURED,
            true,
            &i18n.tr("legend-influence-unmeasured"),
        );
    });
    // What is measured today, in one line; the whole story on hover.
    ui.add(
        egui::Label::new(
            egui::RichText::new(i18n.tr("legend-influence-scope"))
                .font(sans(size::CAPTION))
                .color(color::TEXT_MUTED),
        )
        .sense(Sense::hover()),
    )
    .on_hover_text(bf_ui_kit::tooltip_text(
        &i18n.tr("legend-influence-scope-tip"),
    ));
}

/// A mark of the influence ramp: 0,01 %, 0,1 %, 1 %, 10 %.
fn decade(i18n: &I18n, share: f64) -> String {
    let pct = share * 100.0;
    let digits = if pct >= 1.0 {
        0
    } else {
        (-pct.log10()).ceil() as usize
    };
    crate::text::pct_text(i18n, i18n.decimal(pct, digits))
}

/// Rows of blocs the legend shows before it scrolls.
const BLOC_ROWS: f32 = 3.0;

/// The blocs lens: each bloc of the kind with its colour, name, leader and members; the
/// leader's tone and the customs hatching.
fn blocs_legend(ui: &mut Ui, i18n: &I18n, world: &World, kind: usize) {
    let Some(v) = world.live_blocs.as_deref() else {
        bf_ui_kit::small(ui, &i18n.tr("lens-blocs-none"));
        return;
    };
    let order = lens::blocs_of_kind(v, kind);
    if order.is_empty() {
        bf_ui_kit::small(ui, &i18n.tr("lens-blocs-empty"));
        return;
    }
    // Every bloc with its colour and name, in a short list that scrolls: no colour without
    // its label.
    egui::ScrollArea::vertical()
        .id_salt(("lens-blocs", kind))
        .max_height(BLOC_ROWS * 18.0)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = space::XXS;
            for (i, b) in order.iter().enumerate() {
                swatch(
                    ui,
                    lens::bloc_color(i, true),
                    false,
                    &bloc_line(i18n, &v.blocs[*b]),
                );
            }
        });
    ui.horizontal_wrapped(|ui| {
        // The tones only differ where a bloc has a leader.
        if order.iter().any(|b| v.blocs[*b].leader.is_some()) {
            swatch(
                ui,
                lens::bloc_color(0, false),
                false,
                &i18n.tr("legend-blocs-member"),
            );
        }
        if kind == 0 {
            ui.add_space(space::SM);
            swatch(
                ui,
                opaque(map_colors::EMPTY),
                true,
                &i18n.tr("legend-blocs-customs"),
            );
        }
    });
}

/// A bloc's name: the organization's when it has one, else by kind and leader, else by members.
pub fn bloc_name(i18n: &I18n, b: &crate::blocs_view::BlocLine) -> String {
    let org = format!("org-{}", b.key);
    if i18n.has(&org) {
        return i18n.tr(&org);
    }
    let kind = match b.kind {
        bf_sim::influence::BlocKind::Military => "military",
        bf_sim::influence::BlocKind::Monetary => "monetary",
        bf_sim::influence::BlocKind::Subjects => "subjects",
        bf_sim::influence::BlocKind::Customs => "customs",
    };
    match &b.leader {
        Some(l) => i18n.tr_args(
            &format!("bloc-name-{kind}"),
            &[
                ("leader", Arg::String(crate::text::country_name(i18n, l))),
                (
                    "article",
                    Arg::String(crate::text::country_article(i18n, l)),
                ),
            ],
        ),
        None => b
            .members
            .iter()
            .map(|t| crate::text::country_name(i18n, t))
            .collect::<Vec<_>>()
            .join(", "),
    }
}

fn bloc_line(i18n: &I18n, b: &crate::blocs_view::BlocLine) -> String {
    i18n.tr_args(
        if b.leader.is_some() {
            "legend-bloc-line"
        } else {
            "legend-bloc-leaderless"
        },
        &[
            ("name", Arg::String(bloc_name(i18n, b))),
            ("members", Arg::String(b.members.len().to_string())),
            ("count", Arg::Num(b.members.len() as f64)),
        ],
    )
}

fn owner_tag(world: &World, state: usize) -> Option<&str> {
    let c = world.states.get(state)?.owner?;
    Some(world.countries.get(c)?.tag())
}

/// The influence under the pointer: the share, the largest issue and its channels.
fn influence_tip(
    i18n: &I18n,
    world: &World,
    state: usize,
    issue: usize,
    on: bool,
) -> Option<String> {
    let v = world.live_influence.as_deref()?;
    let tag = owner_tag(world, state)?;
    if tag == v.tag {
        return Some(i18n.tr("tip-influence-focus"));
    }
    let pairs = if on { &v.on } else { &v.over };
    let Some(p) = pairs.iter().find(|p| p.other == tag) else {
        return Some(i18n.tr("tip-influence-nothing"));
    };
    if p.top() <= 0.0 {
        return Some(i18n.tr("tip-influence-unmeasured"));
    }
    let k = if issue == 0 {
        p.issues
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.influence.total_cmp(&b.1.influence))
            .map_or(0, |(k, _)| k)
    } else {
        issue - 1
    };
    let row = p.issues.get(k)?;
    let mut parts: Vec<String> = row
        .channels
        .iter()
        .filter(|c| c.part > 0.0)
        .map(|c| {
            format!(
                "{} {}",
                i18n.tr(super::influence::CHANNEL_KEYS[c.kind.min(3)]),
                gdp_pct(i18n, c.part)
            )
        })
        .collect();
    if row.goodwill > 0.0 {
        parts.push(i18n.tr_args(
            "influence-goodwill",
            &[("part", Arg::String(gdp_pct(i18n, row.goodwill)))],
        ));
    }
    Some(i18n.tr_args(
        "tip-influence",
        &[
            ("share", Arg::String(gdp_pct(i18n, row.influence))),
            (
                "issue",
                Arg::String(i18n.tr(super::influence::ISSUE_KEYS[k.min(4)])),
            ),
            ("channels", Arg::String(parts.join(" · "))),
        ],
    ))
}

/// The bloc under the pointer, and the others of the kind it is in.
/// The war lens: what the colours say.
/// The occupied land on the political map, and the colours of its garrisons.
fn occupation_legend(ui: &mut Ui, i18n: &I18n) {
    use crate::occupation_view::Garrisoned;
    let c = map_colors::ANY_COUNTRY;
    swatch(ui, [c.0, c.1, c.2, 255], true, &i18n.tr("legend-occupied"));
    for (of, key) in [
        (Garrisoned::Whole, "legend-garrison-whole"),
        (Garrisoned::Short, "legend-garrison-short"),
        (Garrisoned::VeryShort, "legend-garrison-very-short"),
    ] {
        let colour = crate::map::garrison_marks::colour(of).to_array();
        swatch(ui, colour, false, &i18n.tr(key));
    }
}

fn war_legend(ui: &mut Ui, i18n: &I18n, world: &World) {
    let Some(v) = world.live_control.as_deref() else {
        bf_ui_kit::small(ui, &i18n.tr("legend-war-none"));
        return;
    };
    // The samples take the colour of a country at war on the map, so they read as it does;
    // outside the wars, a neutral grey faded the same way.
    let c = v
        .at_war
        .first()
        .and_then(|t| world.countries.iter().find(|c| c.tag() == t))
        .map_or(map_colors::UNOWNED, |c| c.def.color);
    let sample = [c.0, c.1, c.2, 255];
    swatch(ui, sample, false, &i18n.tr("legend-war-at-war"));
    swatch(ui, sample, true, &i18n.tr("legend-war-occupied"));
    swatch(
        ui,
        lens::faded(map_colors::ANY_COUNTRY),
        false,
        &i18n.tr("legend-war-outside"),
    );
    bf_ui_kit::small(
        ui,
        &i18n.tr_args(
            "legend-war-count",
            &[
                ("wars", Arg::String(i18n.int(v.at_war.len() as i64))),
                ("states", Arg::String(i18n.int(v.occupied.len() as i64))),
            ],
        ),
    );
}

/// The gold standard's lens: what the colours say, and how many on gold.
fn gold_legend(ui: &mut Ui, i18n: &I18n, world: &World) {
    use bf_sim::econ::gold::Regime;
    let Some(v) = world.live_gold.as_deref() else {
        bf_ui_kit::small(ui, &i18n.tr("legend-gold-off"));
        return;
    };
    swatch(
        ui,
        opaque(map_colors::GOLD_ON),
        false,
        &i18n.tr("legend-gold-on"),
    );
    swatch(
        ui,
        opaque(map_colors::GOLD_CONTROL),
        true,
        &i18n.tr("legend-gold-control"),
    );
    swatch(
        ui,
        lens::faded(map_colors::ANY_COUNTRY),
        false,
        &i18n.tr("legend-gold-float"),
    );
    let n = |r: Regime| v.iter().filter(|c| c.regime == r).count() as i64;
    bf_ui_kit::small(
        ui,
        &i18n.tr_args(
            "legend-gold-count",
            &[
                ("gold", Arg::String(i18n.int(n(Regime::Gold)))),
                ("control", Arg::String(i18n.int(n(Regime::Control)))),
                ("float", Arg::String(i18n.int(n(Regime::Float)))),
            ],
        ),
    );
}

/// The owner's regime of the state under the pointer: on gold with its parity and cover.
fn gold_tip(i18n: &I18n, world: &World, state: usize) -> Option<String> {
    use bf_sim::econ::gold::Regime;
    let v = world.live_gold.as_deref()?;
    let owner = owner_tag(world, state)?;
    let c = v.iter().find(|c| c.tag == owner)?;
    let pct = |x: f64| super::budget::pct(i18n, x * 100.0, 0);
    Some(match c.regime {
        Regime::Gold => i18n.tr_args(
            "tip-gold-on",
            &[
                ("parity", Arg::String(i18n.decimal(c.parity, 1))),
                ("cover", Arg::String(pct(c.cover))),
                ("legal", Arg::String(pct(c.legal))),
            ],
        ),
        Regime::Control => i18n.tr_args(
            "tip-gold-control",
            &[("parity", Arg::String(i18n.decimal(c.parity, 1)))],
        ),
        Regime::Float => i18n.tr("tip-gold-float"),
    })
}

/// A state metric's lens: the ramp from the lowest state to the highest.
fn state_legend(ui: &mut Ui, i18n: &I18n, world: &World, m: usize) {
    use crate::state_metric as sm;
    let Some(v) = world.live_states.as_deref() else {
        bf_ui_kit::small(ui, &i18n.tr("lens-no-data"));
        return;
    };
    let areas = world.state_areas();
    let values = (0..world.states.len())
        .filter_map(|s| v.states.get(s).and_then(|f| sm::value(f, areas[s], m)));
    let Some((lo, hi)) = sm::range(m, values) else {
        bf_ui_kit::small(ui, &i18n.tr("lens-no-data"));
        return;
    };
    bf_ui_kit::caption(ui, &i18n.tr(&format!("lens-state-{}", sm::METRICS[m])));
    ramp(
        ui,
        lens::state_color_at(0.0),
        lens::state_color_at(1.0),
        &sm::text(i18n, m, lo),
        &sm::text(i18n, m, hi),
    );
    bf_ui_kit::small(
        ui,
        &i18n.tr(if sm::scale(m) == sm::Scale::Log {
            "legend-state-log"
        } else {
            "legend-state-linear"
        }),
    );
}

/// A state metric under the pointer, with its unit.
fn state_tip(i18n: &I18n, world: &World, state: usize, m: usize) -> Option<String> {
    use crate::state_metric as sm;
    let f = world.live_states.as_deref()?.states.get(state)?;
    let area = world.state_areas().get(state).copied().unwrap_or(0.0);
    let v = sm::value(f, area, m)?;
    Some(format!(
        "{}: {}",
        i18n.tr(&format!("lens-state-{}", sm::METRICS[m])),
        sm::text(i18n, m, v)
    ))
}

/// Who holds the state under the pointer, in the wars.
/// The drawn fronts' lens: a sample per front, the objective and the line left open.
fn fronts_legend(ui: &mut Ui, i18n: &I18n, world: &World) {
    let Some(v) = world.live_fronts.as_deref() else {
        bf_ui_kit::small(ui, &i18n.tr("legend-fronts-none"));
        return;
    };
    for f in &v.fronts {
        let c = map_colors::FRONTS[f.colour];
        swatch(
            ui,
            crate::map::lens::front_fill(c),
            false,
            &i18n.tr_args(
                "legend-fronts-front",
                &[(
                    "enemy",
                    Arg::String(crate::text::with_article(i18n, &f.enemy)),
                )],
            ),
        );
    }
    if let Some(f) = v.fronts.first() {
        let c = map_colors::FRONTS[f.colour];
        let c = crate::map::lens::front_fill(c);
        swatch(ui, c, true, &i18n.tr("legend-fronts-objective"));
    }
    swatch(
        ui,
        opaque(map_colors::UNCOVERED),
        true,
        &i18n.tr_args(
            "legend-fronts-open",
            &[("km", Arg::String(i18n.int(i64::from(v.uncovered_km()))))],
        ),
    );
}

fn fronts_tip(i18n: &I18n, world: &World, state: usize) -> Option<String> {
    let v = world.live_fronts.as_deref()?;
    let id = world.states.get(state)?.def.id;
    let name = |t: &str| crate::text::with_article(i18n, t);
    if let Some(f) = v.fronts.iter().find(|f| f.states.contains(&id)) {
        return Some(i18n.tr_args(
            "tip-fronts-front",
            &[
                ("enemy", Arg::String(name(&f.enemy))),
                (
                    "density",
                    Arg::String(i18n.int(f.men_per_km().unwrap_or(0.0).round() as i64)),
                ),
                ("divisions", Arg::Num(f.divisions as f64)),
                super::fronts::army(v),
            ],
        ));
    }
    if let Some((_, km)) = v.uncovered.iter().find(|u| u.0 == id) {
        return Some(i18n.tr_args(
            "tip-fronts-open",
            &[("km", Arg::String(i18n.int(i64::from(*km))))],
        ));
    }
    v.fronts.iter().find(|f| f.objective == Some(id)).map(|f| {
        i18n.tr_args(
            "tip-fronts-objective",
            &[("enemy", Arg::String(name(&f.enemy)))],
        )
    })
}

fn war_tip(i18n: &I18n, world: &World, state: usize) -> Option<String> {
    let v = world.live_control.as_deref()?;
    let owner = owner_tag(world, state)?;
    let id = world.states.get(state)?.def.id;
    let name = |t: &str| crate::text::country_name(i18n, t);
    Some(match v.occupier(id) {
        Some(by) => i18n.tr_args(
            "tip-war-occupied",
            &[
                ("by", Arg::String(name(by))),
                ("owner", Arg::String(name(owner))),
            ],
        ),
        None if v.at_war.iter().any(|t| t == owner) => i18n.tr("tip-war-at-war"),
        None => i18n.tr("tip-war-outside"),
    })
}

fn blocs_tip(i18n: &I18n, world: &World, state: usize, kind: usize) -> Option<String> {
    let v = world.live_blocs.as_deref()?;
    let tag = owner_tag(world, state)?;
    let k = *crate::blocs_view::KINDS.get(kind)?;
    let mut lines: Vec<String> = v
        .blocs
        .iter()
        .filter(|b| b.kind == k && b.members.iter().any(|m| m == tag))
        .map(|b| {
            if b.leader.as_deref() == Some(tag) {
                i18n.tr_args(
                    "tip-bloc-leader",
                    &[("name", Arg::String(bloc_name(i18n, b)))],
                )
            } else {
                bloc_name(i18n, b)
            }
        })
        .collect();
    if kind == 0
        && v.blocs.iter().any(|b| {
            b.kind == bf_sim::influence::BlocKind::Customs && b.members.iter().any(|m| m == tag)
        })
    {
        lines.push(i18n.tr("legend-blocs-customs"));
    }
    if lines.is_empty() {
        return Some(i18n.tr("tip-bloc-none"));
    }
    Some(lines.join(" · "))
}
