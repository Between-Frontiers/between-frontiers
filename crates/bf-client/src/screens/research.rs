//! Research: the technology tree as a graph. Columns are levels (two per era, pushed right by the
//! requirements, each asking for more research), rows are fields; curves link each technology to
//! what it requires. Each card shows the stage the player's country has reached (science,
//! prototype, industrial, diffused). Drag to pan, scroll to zoom. A click on a technology still
//! unknown makes it the goal: what it requires is researched first, in the order the strip above
//! the tree shows ([`super::research_queue`]); a second click lets it go. A click on a known one
//! keeps its links lit.

use std::collections::BTreeSet;

use bf_i18n::{Arg, I18n};
use bf_sim::econ::Catalogue;
use bf_sim::research::{ERAS, FIELDS, LEVELS_PER_ERA, Stage, TechTree};
use bf_ui_kit::palette::tech as tech_colors;
use bf_ui_kit::theme::{sans, sans_semibold};
use bf_ui_kit::tokens::{color, radius, size, space};
use bf_ui_kit::{Button, ButtonSize, tree as marks};
use egui::epaint::CubicBezierShape;
use egui::text::{LayoutJob, TextWrapping};
use egui::{Align2, Color32, Popup, Pos2, Rect, RectAlign, Sense, Stroke, Tooltip, Ui, Vec2};

use super::research_queue::{Queue, Swapped};
use super::research_way::{Column, nudge, route};
use crate::keys::{self, Tip, id};
use crate::research_pace;
use crate::sim::ResearchView;
use bf_sim::war::Military;

/// Card size and gaps, in tree units (pixels at zoom 1).
const NODE: Vec2 = Vec2::new(212.0, 66.0);
const GAP_X: f32 = 84.0;
const GAP_Y: f32 = 12.0;
/// Room on top for the level headers, in screen pixels.
const HEADER: f32 = 40.0;
const MINIMAP: Vec2 = Vec2::new(220.0, 132.0);
/// Height of the zoom buttons, their widths, and room for the scale after them.
const CONTROLS: f32 = 28.0;
const CONTROL_WIDTHS: [f32; 3] = [30.0, 30.0, 76.0];
const SCALE_ROOM: f32 = 48.0;
/// The least width of the sheet at which the search fits beside the eras and the fields.
const SEARCH_BELOW: f32 = 1200.0;
/// Height of the row of the title, with the search in it or not, empty or not.
const HEAD: f32 = 34.0;
/// Small enough for the whole tree on the smallest window.
const ZOOM_MIN: f32 = 0.08;
/// Below this zoom a card is only its stage, and the curves only the ones looked at.
const FAR: f32 = 0.45;
const ZOOM_MAX: f32 = 1.6;

/// The widest a card's tip gets, and what its frame adds.
const TIP_WIDTH: f32 = 420.0;
const TIP_FRAME: f32 = 16.0;

/// Where the tip of a card goes, of `size` as last drawn, and how wide its text may be: beside the
/// card, inside the tree, so that it leaves the line of the goal in sight.
fn tip_place(card: Rect, size: Vec2, tree: Rect, screen: Rect) -> (Pos2, f32) {
    let gap = space::SM;
    let right = screen.right() - card.right() - 2.0 * gap;
    let left = card.left() - screen.left() - 2.0 * gap;
    let width = right.max(left).min(TIP_WIDTH + TIP_FRAME);
    let x = if right >= size.x.min(width) || right >= left {
        card.right() + gap
    } else {
        card.left() - gap - size.x.min(width)
    };
    let y = card.top().max(tree.top());
    let y = y
        .min(screen.bottom() - gap - size.y)
        .max(screen.top() + gap);
    (Pos2::new(x, y), width - TIP_FRAME)
}

#[derive(Default)]
pub struct ResearchResponse {
    pub close: bool,
    /// The player picked a focus (`Some(None)` hands the choice back to the country).
    pub focus: Option<Option<u16>>,
    /// The player takes the focus from its folder as it is.
    pub take: bool,
    /// To the nuclear programme, in the defence folder.
    pub programme: bool,
    /// To the budget, which pays for the state's orders.
    pub budget: bool,
    /// The state orders a technology, changes the terms or gives it up.
    pub order: Option<super::research_order::Ask>,
}

pub fn stage_color(stage: Stage) -> Color32 {
    match stage {
        Stage::Unknown => tech_colors::UNKNOWN,
        Stage::Science => tech_colors::SCIENCE,
        Stage::Prototype => tech_colors::PROTOTYPE,
        Stage::Industrial => tech_colors::INDUSTRIAL,
        Stage::Diffused => tech_colors::DIFFUSED,
    }
}

/// Era shown when the screen opens: the one the calendar is in.
pub fn current_era(year: i32) -> u8 {
    ERAS.iter().rposition(|start| *start <= year).unwrap_or(0) as u8
}

pub(super) fn open(tree: &TechTree, view: &ResearchView, t: usize) -> bool {
    view.stages[t] == Stage::Unknown
        && !closed_by_programme(tree, view, t)
        && tree.techs[t]
            .requires
            .iter()
            .all(|&r| view.stages[r as usize] >= Stage::Science)
}

/// A programme-only technology (the production reactor) for a country without a nuclear
/// programme: out of its research, whatever it knows.
pub(super) fn closed_by_programme(tree: &TechTree, view: &ResearchView, t: usize) -> bool {
    tree.techs[t].programme_only && !view.programme
}

/// Where each card sits in the tree, in tree units.
pub struct TreeLayout {
    pub pos: Vec<Pos2>,
    pub levels: usize,
    /// Median cost of each level.
    pub level_cost: Vec<u32>,
    pub size: Vec2,
    /// For each technology, the ones that require it.
    pub dependents: Vec<Vec<u16>>,
    /// The top of each card of each level, sorted.
    tops: Vec<Vec<f32>>,
}

fn column_x(level: usize) -> f32 {
    level as f32 * (NODE.x + GAP_X)
}

impl TreeLayout {
    /// One tree for every field: layered graph drawing, with the levels as layers. Each card is
    /// pulled toward the cards it links to (the barycentre method), so the curves run as flat
    /// as they can whatever field they cross into, and weakly toward its field's home row, so
    /// that the fields still gather in rough regions.
    pub fn new(tree: &TechTree) -> Self {
        let n = tree.techs.len();
        let levels = usize::from(tree.levels());
        let mut dependents = vec![Vec::new(); n];
        for (t, tech) in tree.techs.iter().enumerate() {
            for &r in &tech.requires {
                dependents[r as usize].push(t as u16);
            }
        }
        let mut columns = vec![Vec::new(); levels];
        let mut order: Vec<usize> = (0..n).collect();
        order.sort_by_key(|&t| (tree.techs[t].field, tree.techs[t].demonstrated, t));
        for t in order {
            columns[usize::from(tree.techs[t].level)].push(t);
        }
        let slot = NODE.y + GAP_Y;
        let most = columns.iter().map(Vec::len).max().unwrap_or(1).max(1);
        let height = most as f32 * slot;
        let home =
            |t: usize| f32::from(tree.techs[t].field) / (FIELDS.len() - 1) as f32 * (height - slot);
        let mut pos = vec![Pos2::ZERO; n];
        for (l, column) in columns.iter().enumerate() {
            let top = (height - column.len() as f32 * slot) * 0.5;
            for (k, &t) in column.iter().enumerate() {
                pos[t] = Pos2::new(column_x(l), top + k as f32 * slot);
            }
        }
        for pass in 0..12 {
            // Down the levels, toward the requirements; back up, toward the dependents.
            let down = pass % 2 == 0;
            let sweep: Vec<usize> = if down {
                (0..levels).collect()
            } else {
                (0..levels).rev().collect()
            };
            for l in sweep {
                let column = &mut columns[l];
                let desired: Vec<(usize, f32)> = column
                    .iter()
                    .map(|&t| {
                        let links: &[u16] = if down && !tree.techs[t].requires.is_empty() {
                            &tree.techs[t].requires
                        } else if !dependents[t].is_empty() {
                            &dependents[t]
                        } else {
                            &tree.techs[t].requires
                        };
                        let pull = if links.is_empty() {
                            pos[t].y
                        } else {
                            links.iter().map(|&r| pos[r as usize].y).sum::<f32>()
                                / links.len() as f32
                        };
                        (t, pull * 0.8 + home(t) * 0.2)
                    })
                    .collect();
                let mut sorted = desired.clone();
                sorted.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
                // Keep the cards a slot apart, then move the column back toward where the
                // cards wanted to be.
                let mut ys = Vec::with_capacity(sorted.len());
                let mut next = f32::MIN;
                for &(_, want) in &sorted {
                    let y = want.max(next);
                    ys.push(y);
                    next = y + slot;
                }
                let shift = sorted
                    .iter()
                    .zip(&ys)
                    .map(|(&(_, want), &y)| want - y)
                    .sum::<f32>()
                    / sorted.len().max(1) as f32;
                for (&(t, _), &y) in sorted.iter().zip(&ys) {
                    pos[t].y = y + shift;
                }
                *column = sorted.into_iter().map(|(t, _)| t).collect();
            }
        }
        let top = pos.iter().map(|p| p.y).fold(f32::MAX, f32::min);
        for p in &mut pos {
            p.y -= top;
        }
        let bottom = pos.iter().map(|p| p.y).fold(0.0, f32::max) + NODE.y;
        let mut level_cost = Vec::with_capacity(levels);
        for l in 0..levels {
            let mut costs: Vec<u32> = tree
                .techs
                .iter()
                .filter(|t| usize::from(t.level) == l)
                .map(|t| t.cost)
                .collect();
            costs.sort_unstable();
            level_cost.push(costs.get(costs.len() / 2).copied().unwrap_or(0));
        }
        let mut tops = vec![Vec::new(); levels];
        for (t, tech) in tree.techs.iter().enumerate() {
            tops[usize::from(tech.level)].push(pos[t].y);
        }
        for column in &mut tops {
            column.sort_by(f32::total_cmp);
        }
        Self {
            tops,
            pos,
            levels,
            level_cost,
            size: Vec2::new(column_x(levels) - GAP_X, bottom),
            dependents,
        }
    }

    /// The line from the card of `r` to the one of `t`, in tree units, between the cards of the
    /// levels it crosses.
    fn line(&self, tree: &TechTree, r: usize, t: usize) -> Vec<Pos2> {
        let level = |t: usize| usize::from(tree.techs[t].level);
        let crossed: Vec<Column<'_>> = (level(r) + 1..level(t))
            .map(|l| Column {
                left: column_x(l),
                right: column_x(l) + NODE.x,
                tops: &self.tops[l],
            })
            .collect();
        let middle = NODE.y * 0.5;
        let from = self.pos[r] + Vec2::new(NODE.x, middle);
        route(from, self.pos[t] + Vec2::new(0.0, middle), &crossed, NODE.y)
    }
}

/// Pan and zoom of the tree, kept while the game runs.
pub struct TreeCamera {
    pub pan: Vec2,
    pub zoom: f32,
    pub era: u8,
    /// Field picked in the filter: its technologies stay lit, the rest fade.
    pub field: Option<u8>,
    layout: Option<TreeLayout>,
    /// Era to bring into view on the next frame.
    jump: Option<u8>,
    /// Technology to bring to the middle on the next frame.
    pub(super) center: Option<usize>,
    /// Opened for the first time: from the step in progress to the goal, in view together.
    way: bool,
    /// The goal whose way was last kept clear of what covers the canvas.
    cleared: Option<usize>,
    /// The goal the last click put aside.
    pub(super) swapped: Option<Swapped>,
    /// A known technology clicked: its links stay lit until another click.
    pinned: Option<usize>,
    /// The one the sheet of the state's orders was last open on.
    beside: Option<usize>,
    /// The terms on that sheet, not yet signed.
    order: Option<super::research_order::Draft>,
    /// What the player searched: a technology, or a building, method, good or unit it opens.
    pub query: String,
    /// The technologies the search found, for `found_for`.
    found: BTreeSet<usize>,
    found_for: String,
}

impl TreeCamera {
    pub fn new(era: u8) -> Self {
        Self {
            pan: Vec2::ZERO,
            zoom: 1.0,
            era,
            field: None,
            layout: None,
            jump: Some(era),
            center: None,
            way: false,
            cleared: None,
            swapped: None,
            pinned: None,
            beside: None,
            order: None,
            query: String::new(),
            found: BTreeSet::new(),
            found_for: String::new(),
        }
    }

    /// Opens on technology `t`: in the middle, with only its links lit.
    pub fn look_at(&mut self, t: usize) {
        self.center = Some(t);
        self.pinned = Some(t);
        self.query.clear();
    }

    /// Moves the tree by as little as brings the card of `t` out from under what stands at its right.
    fn reveal(&mut self, area: Rect, l: &TreeLayout, t: usize) {
        let card = Rect::from_min_size(self.to_screen(area, l.pos[t]), NODE * self.zoom);
        self.pan.x += (area.right() - space::LG - card.right()).min(0.0);
    }

    fn to_screen(&self, canvas: Rect, p: Pos2) -> Pos2 {
        canvas.min + self.pan + p.to_vec2() * self.zoom
    }

    fn to_tree(&self, canvas: Rect, p: Pos2) -> Pos2 {
        ((p - canvas.min - self.pan) / self.zoom).to_pos2()
    }

    fn zoom_at(&mut self, canvas: Rect, pointer: Pos2, factor: f32) {
        let before = self.to_tree(canvas, pointer);
        self.zoom = (self.zoom * factor).clamp(ZOOM_MIN, ZOOM_MAX);
        self.pan = pointer - canvas.min - before.to_vec2() * self.zoom;
    }

    fn clamp(&mut self, canvas: Rect, size: Vec2) {
        let content = size * self.zoom;
        let margin = canvas.size() * 0.5;
        self.pan.x = self
            .pan
            .x
            .clamp((canvas.width() - content.x - margin.x).min(0.0), margin.x);
        self.pan.y = self
            .pan
            .y
            .clamp((canvas.height() - content.y - margin.y).min(0.0), margin.y);
    }
}

/// The least height left to the sheet for it to go under the country's figures: its header takes
/// some 260 of it, and the tree needs the rest.
const MIN_SHEET: f32 = 520.0;

/// The sheet: under the country's figures, as the other windows, or over their last rows, right
/// under the clock, on a screen too short for that.
fn panel(screen: Rect) -> Rect {
    let under = super::top_bar::LEFT_BOTTOM;
    let top = if screen.height() - under - space::XL >= MIN_SHEET {
        under
    } else {
        72.0
    };
    Rect::from_min_max(
        screen.min + Vec2::new(space::XL, top),
        screen.max - Vec2::splat(space::XL),
    )
}

#[allow(clippy::too_many_arguments)]
pub fn show(
    ui: &mut Ui,
    screen: Rect,
    i18n: &I18n,
    tree: &TechTree,
    cat: &Catalogue,
    military: Option<&Military>,
    view: &ResearchView,
    camera: &mut TreeCamera,
) -> ResearchResponse {
    let mut out = ResearchResponse::default();
    let layout = camera.layout.take().unwrap_or_else(|| {
        // Opened for the first time: on the way to the goal, unless another was asked for.
        camera.way = camera.center.is_none();
        TreeLayout::new(tree)
    });
    ui.painter().rect_filled(screen, 0, color::SCRIM_WINDOW);
    let panel = panel(screen);
    keys::cover(ui, panel);
    super::sheet(ui, panel, "research-panel");
    let block = ui.interact(
        screen,
        ui.make_persistent_id("research-block"),
        Sense::click(),
    );
    if block.clicked()
        && !ui
            .input(|i| i.pointer.interact_pos())
            .is_some_and(|p| panel.contains(p))
    {
        out.close = true;
    }
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(panel.shrink(space::LG)));
    let ui = &mut child;
    ui.spacing_mut().item_spacing.y = space::SM;

    let queue = Queue::read(tree, view);
    // Where it fits, the search stands beside the fields, and the title keeps the line to itself.
    let below = panel.width() >= SEARCH_BELOW;
    // Header: title, effort, who holds the goal, and the search.
    ui.horizontal(|ui| {
        ui.set_min_height(HEAD);
        bf_ui_kit::title(ui, &i18n.tr("research-title"));
        ui.add_space(space::LG);
        let points = Arg::String(i18n.decimal(f64::from(view.points), 0));
        bf_ui_kit::muted(ui, &i18n.tr_args("research-points", &[("points", points)]));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let label = i18n.tr("research-close");
            let tip = keys::tip(ui.ctx(), &label, crate::keys::id::BACK);
            let close = bf_ui_kit::close_button(ui, &label, &tip);
            if close.clicked() || keys::single(ui, "research.close", 'X', close.rect) {
                out.close = true;
            }
            if !below {
                search(ui, i18n, camera);
            }
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                super::research_folder::show(ui, i18n, view, &mut out);
            });
        });
    });
    super::research_queue::show(ui, i18n, tree, view, queue.as_ref(), camera, &mut out);
    ui.horizontal(|ui| {
        ui.set_min_height(HEAD);
        eras(ui, i18n, camera);
        ui.add_space(space::LG);
        fields(ui, i18n, camera);
        if below {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                search(ui, i18n, camera);
            });
        }
    });
    if camera.found_for != camera.query {
        camera.found = super::tech_unlocks::search(i18n, tree, cat, military, &camera.query);
        camera.found_for = camera.query.clone();
        // The first found in view.
        if let Some(&t) = camera
            .found
            .iter()
            .min_by_key(|&&t| (tree.techs[t].level, t))
        {
            camera.center = Some(t);
        }
    }

    let canvas = Rect::from_min_max(
        Pos2::new(ui.max_rect().left(), ui.cursor().top() + space::XS),
        ui.max_rect().max,
    );
    // The state's order for the technology clicked, beside the tree.
    let sheet = (view.orders.as_deref()).and_then(|orders| Some((orders, camera.pinned?)));
    let (canvas, beside) = match sheet {
        Some(_) => {
            let (canvas, beside) = super::research_order::split(canvas);
            (canvas, Some(beside))
        }
        None => (canvas, None),
    };
    let on = sheet.map(|(_, t)| t);
    if std::mem::replace(&mut camera.beside, on) != on
        && let Some(t) = on
    {
        camera.reveal(canvas, &layout, t);
    }
    graph(
        ui,
        canvas,
        i18n,
        tree,
        cat,
        military,
        view,
        queue.as_ref(),
        camera,
        &layout,
        &mut out,
    );
    if let (Some((orders, t)), Some(rect)) = (sheet, beside) {
        let draft = &mut camera.order;
        if super::research_order::show(ui, rect, i18n, tree, view, orders, t, draft, &mut out) {
            camera.pinned = None;
        }
    }
    camera.layout = Some(layout);
    out
}

/// The way back: from what the player wants to the technology behind it.
fn search(ui: &mut Ui, i18n: &I18n, camera: &mut TreeCamera) {
    let hint = i18n.tr("research-search-hint");
    let search = ui.add(
        egui::TextEdit::singleline(&mut camera.query)
            .id(ui.make_persistent_id("research-search"))
            .font(sans(size::NOTE))
            .hint_text(egui::RichText::new(i18n.tr("research-search-short")).font(sans(size::NOTE)))
            .desired_width(200.0)
            .event_filter(bf_ui_kit::ESCAPE_KEPT),
    );
    let search = search.on_hover_text(bf_ui_kit::tooltip_text(&hint));
    bf_ui_kit::leave_on_escape(ui, &search);
    if keys::item(ui, 'Z', "research.search".into(), "search", search.rect) {
        search.request_focus();
    }
    if !camera.query.trim().is_empty() {
        let n = Arg::Num(camera.found.len() as f64);
        bf_ui_kit::small(ui, &i18n.tr_args("research-search-found", &[("n", n)]));
    }
}

/// A jump to each era; the one in the middle of the view is marked.
fn eras(ui: &mut Ui, i18n: &I18n, camera: &mut TreeCamera) {
    let eras: Vec<(u8, String)> = (0..ERAS.len() as u8)
        .map(|e| (e, i18n.tr(&format!("tech-era-{e}"))))
        .collect();
    let digits: Vec<String> = (1..=eras.len()).map(|e| e.to_string()).collect();
    let tips: Vec<Tip<'_>> = (0..eras.len())
        .map(|e| Tip::Item('Y', format!("research.era.{e}"), &digits[e]))
        .collect();
    let mut jump = keys::segmented(ui, &mut camera.era, &eras, &tips);
    let last = eras.len().saturating_sub(1) as u8;
    if keys::fired(ui.ctx(), id::RESEARCH_PREV_ERA) && camera.era > 0 {
        camera.era -= 1;
        jump = true;
    }
    if keys::fired(ui.ctx(), id::RESEARCH_NEXT_ERA) && camera.era < last {
        camera.era += 1;
        jump = true;
    }
    if jump {
        camera.jump = Some(camera.era);
    }
}

/// The filter of fields: one tree, any field lit on demand. A list that opens over the tree, so
/// that the head keeps its height.
fn fields(ui: &mut Ui, i18n: &I18n, camera: &mut TreeCamera) {
    let name = |f: Option<u8>| match f {
        None => i18n.tr("research-all-fields"),
        Some(f) => i18n.tr(&format!("tech-field-{}", FIELDS[usize::from(f)])),
    };
    let b = Button::secondary(&name(camera.field))
        .size(ButtonSize::Small)
        .menu()
        .show(ui)
        .on_hover_text(bf_ui_kit::tooltip_text(&i18n.tr("research-fields-tip")));
    if keys::item(ui, 'Z', "research.field".into(), "fields", b.rect) {
        Popup::toggle_id(ui.ctx(), Popup::default_response_id(&b));
    }
    Popup::menu(&b).show(|ui| {
        let all = (0..FIELDS.len() as u8).map(Some);
        for f in std::iter::once(None).chain(all) {
            let mut job = LayoutJob::default();
            if let Some(f) = f {
                let dot = tech_colors::FIELDS[usize::from(f)];
                job.append("● ", 0.0, egui::TextFormat::simple(sans(size::NOTE), dot));
            }
            let format = egui::TextFormat::simple(sans(size::NOTE), color::TEXT);
            job.append(&name(f), 0.0, format);
            let row = ui.selectable_label(camera.field == f, job);
            let key = f.map_or("all", |f| FIELDS[usize::from(f)]);
            let typed = keys::item(ui, 'Z', format!("research.field.{key}"), key, row.rect);
            if row.clicked() || typed {
                camera.field = f;
                ui.close();
            }
        }
    });
}

/// The part of the canvas nothing covers: left of the minimap and over the zoom buttons.
fn clear_of(area: Rect) -> Rect {
    let right = area.right() - MINIMAP.x - 2.0 * space::MD;
    Rect::from_min_max(
        area.min + Vec2::splat(space::LG),
        Pos2::new(right, area.bottom() - CONTROLS - 2.0 * space::MD),
    )
}

impl TreeCamera {
    /// The way from the step in progress to the goal in the clear part of the canvas, as large as
    /// it opens; where it does not fit, the step in progress, whole.
    fn frame_way(
        &mut self,
        area: Rect,
        view: &ResearchView,
        queue: Option<&Queue>,
        l: &TreeLayout,
    ) {
        let Some(goal) = view.focus.map(usize::from) else {
            return;
        };
        let card = |t: usize| Rect::from_min_size(l.pos[t], NODE);
        let way = queue
            .into_iter()
            .flat_map(Queue::all)
            .fold(card(goal), |r, t| r.union(card(t)));
        let clear = clear_of(area);
        let now = queue.and_then(Queue::now).unwrap_or(goal);
        let size = way.size() * self.zoom;
        let (over, at) = if size.x <= clear.width() && size.y <= clear.height() {
            (way, clear.center())
        } else {
            // What follows is on its right.
            let left = clear.left() + NODE.x * self.zoom;
            (card(now), Pos2::new(left, clear.center().y))
        };
        self.jump = None;
        self.pan = at - area.min - over.center().to_vec2() * self.zoom;
    }

    /// Moves the tree by as little as brings the numbered cards out from under the minimap and the
    /// zoom buttons, with `focus` still in view.
    fn keep_clear(
        &mut self,
        area: Rect,
        queue: Option<&Queue>,
        l: &TreeLayout,
        focus: Option<usize>,
    ) {
        let card = |t: usize| {
            let r = Rect::from_min_size(self.to_screen(area, l.pos[t]), NODE * self.zoom);
            // With its number.
            Rect::from_min_max(r.min - Vec2::splat(marks::NUMBER + 1.0), r.max)
        };
        let way: Vec<Rect> = queue
            .into_iter()
            .flat_map(Queue::all)
            .chain(focus)
            .map(card)
            .collect();
        let covers = [minimap_frame(area), controls_frame(area)];
        self.pan += nudge(area, &covers, &way, focus.map(card));
    }

    /// The whole tree: between the zoom buttons and the minimap where there is room.
    fn fit(&mut self, area: Rect, l: &TreeLayout) {
        // The numbers of the first cards stand over them.
        let room = area.size() - Vec2::splat(2.0 * (marks::NUMBER + space::XXS));
        self.zoom = (room.x / l.size.x)
            .min(room.y / l.size.y)
            .clamp(ZOOM_MIN, ZOOM_MAX);
        let size = l.size * self.zoom;
        let (left, right) = (controls_frame(area).right(), minimap_frame(area).left());
        let middle = if right - left >= size.x + 2.0 * space::SM {
            (left + right) / 2.0
        } else {
            area.center().x
        };
        self.pan = Vec2::new(middle - area.left(), area.height() * 0.5) - size * 0.5;
    }
}

#[allow(clippy::too_many_arguments)]
fn graph(
    ui: &mut Ui,
    canvas: Rect,
    i18n: &I18n,
    tree: &TechTree,
    cat: &Catalogue,
    military: Option<&Military>,
    view: &ResearchView,
    queue: Option<&Queue>,
    camera: &mut TreeCamera,
    layout: &TreeLayout,
    out: &mut ResearchResponse,
) {
    // The tree itself, below the level headers.
    let area = Rect::from_min_max(canvas.min + Vec2::new(0.0, HEADER), canvas.max);
    let bg = ui.interact(
        area,
        ui.make_persistent_id("research-canvas"),
        Sense::click_and_drag(),
    );
    let goal = queue.map(|q| q.goal);
    let mut focus = None;
    let mut centred = goal != camera.cleared && goal.is_some();
    camera.cleared = goal;
    if let Some(era) = camera.jump.take() {
        centred = true;
        // Its columns in the middle, where the tabs read the era from.
        let middle = f32::from(era * LEVELS_PER_ERA) + f32::from(LEVELS_PER_ERA) * 0.5;
        let x = middle * (NODE.x + GAP_X) - GAP_X * 0.5;
        camera.pan.x = area.width() * 0.5 - x * camera.zoom;
        camera.pan.y = space::LG;
    }
    if std::mem::take(&mut camera.way) {
        camera.frame_way(area, view, queue, layout);
        focus = queue.and_then(Queue::now);
        centred = true;
    }
    if let Some(t) = camera.center.take() {
        camera.pan = area.size() * 0.5 - (layout.pos[t].to_vec2() + NODE * 0.5) * camera.zoom;
        focus = Some(t);
        centred = true;
    }
    if centred {
        camera.keep_clear(area, queue, layout, focus);
    }
    if bg.clicked() {
        camera.pinned = None;
    }
    if bg.dragged() {
        camera.pan += bg.drag_delta();
    }
    if let Some(pointer) = bg.hover_pos() {
        let (scroll, pinch) = ui.input(|i| (i.smooth_scroll_delta, i.zoom_delta()));
        let factor = pinch * (scroll.y * 0.0015).exp();
        if factor != 1.0 {
            camera.zoom_at(area, pointer, factor);
        }
        camera.pan.x += scroll.x;
    }
    camera.clamp(area, layout.size);
    // The era shown in the tabs follows the middle of the view.
    let middle = camera.to_tree(area, area.center()).x;
    let level = ((middle + GAP_X * 0.5) / (NODE.x + GAP_X)).max(0.0) as u8;
    camera.era = (level / LEVELS_PER_ERA).min(ERAS.len() as u8 - 1);

    let frame_painter = ui.painter_at(canvas);
    frame_painter.rect_filled(canvas, radius::MD, color::SURFACE_SUNKEN);
    let painter = ui.painter_at(area);
    let canvas = area;
    let z = camera.zoom;
    // Dotted background, as in node editors.
    let step = 24.0 * z;
    if step > 6.0 {
        let origin = canvas.min + camera.pan;
        let mut x = canvas.left() + (origin.x - canvas.left()).rem_euclid(step);
        while x < canvas.right() {
            let mut y = canvas.top() + (origin.y - canvas.top()).rem_euclid(step);
            while y < canvas.bottom() {
                painter.circle_filled(Pos2::new(x, y), 0.9, color::BORDER);
                y += step;
            }
            x += step;
        }
    }
    // Eras, as alternating bands of two levels each.
    for era in 0..ERAS.len() {
        let first = era * usize::from(LEVELS_PER_ERA);
        if first >= layout.levels {
            break;
        }
        let last = if era + 1 == ERAS.len() {
            layout.levels
        } else {
            (first + usize::from(LEVELS_PER_ERA)).min(layout.levels)
        };
        let a = camera
            .to_screen(canvas, Pos2::new(column_x(first) - GAP_X * 0.5, 0.0))
            .x;
        let b = camera
            .to_screen(canvas, Pos2::new(column_x(last) - GAP_X * 0.5, 0.0))
            .x;
        if era % 2 == 1 {
            painter.rect_filled(
                Rect::from_x_y_ranges(a..=b, canvas.y_range()),
                0,
                color::BAND,
            );
        }
    }
    // What the pointer is on: that technology, what it needs and what it leads to.
    let over = ui.rect_contains_pointer(canvas);
    let over_canvas = ui.input(|i| i.pointer.hover_pos()).filter(|_| over);
    let hovered = over_canvas.and_then(|p| {
        (0..tree.techs.len()).find(|&t| {
            Rect::from_min_size(camera.to_screen(canvas, layout.pos[t]), NODE * z).contains(p)
        })
    });
    // Inspected: its whole chain, up and down. Otherwise the way to the goal, and nothing more.
    let inspected = hovered.or(camera.pinned);
    let on_way = |t: usize| queue.is_some_and(|q| q.holds(t));
    let chain = inspected
        .map(|t| {
            let mut set = BTreeSet::new();
            let mut stack = vec![t];
            while let Some(x) = stack.pop() {
                if set.insert(x) {
                    stack.extend(tree.techs[x].requires.iter().map(|&r| r as usize));
                }
            }
            let mut stack = vec![t];
            let mut down = BTreeSet::new();
            while let Some(x) = stack.pop() {
                if down.insert(x) {
                    stack.extend(layout.dependents[x].iter().map(|&d| d as usize));
                }
            }
            set.extend(down);
            set
        })
        .or_else(|| queue.map(|q| (0..tree.techs.len()).filter(|&t| q.holds(t)).collect()));
    let lit = |t: usize| chain.as_ref().is_none_or(|c| c.contains(&t));
    let in_field = |t: usize| camera.field.is_none_or(|f| tree.techs[t].field == f);
    let searching = !camera.query.trim().is_empty();
    let faded = |t: usize| {
        if on_way(t) {
            // A numbered card is always read.
            false
        } else if inspected.is_some() {
            !lit(t)
        } else if searching {
            !camera.found.contains(&t)
        } else {
            !in_field(t)
        }
    };
    let dim = |c: Color32, t: usize| {
        if faded(t) { c.gamma_multiply(0.3) } else { c }
    };

    // Edges, behind the cards; the way to the goal comes over the cards that are not on it.
    let mut way: Vec<Vec<Pos2>> = Vec::new();
    for (t, tech) in tree.techs.iter().enumerate() {
        let to = camera.to_screen(canvas, layout.pos[t]) + Vec2::new(0.0, NODE.y * z * 0.5);
        for &r in &tech.requires {
            let r = r as usize;
            let from =
                camera.to_screen(canvas, layout.pos[r]) + Vec2::new(NODE.x * z, NODE.y * z * 0.5);
            let span = Rect::from_two_pos(from, to);
            if !span.intersects(canvas) {
                continue;
            }
            let met = view.stages[r] >= Stage::Science;
            let on_chain = chain
                .as_ref()
                .is_some_and(|c| c.contains(&t) && c.contains(&r));
            let (col, width) = if on_chain {
                (color::ACCENT, 2.0)
            } else if met {
                (stage_color(view.stages[r]).gamma_multiply(0.55), 1.4)
            } else {
                (color::BORDER_STRONG, 1.2)
            };
            // From afar the curves are a tangle: only the ones being looked at.
            if z < FAR && !on_chain {
                continue;
            }
            let off = if inspected.is_some() || (queue.is_some() && camera.field.is_none()) {
                !on_chain
            } else if searching {
                faded(t) && faded(r)
            } else {
                !in_field(t) && !in_field(r)
            };
            let col = if off { col.gamma_multiply(0.25) } else { col };
            if on_chain && on_way(t) && on_way(r) {
                let line = layout.line(tree, r, t);
                way.push(
                    line.into_iter()
                        .map(|p| camera.to_screen(canvas, p))
                        .collect(),
                );
                continue;
            }
            let dx = ((to.x - from.x) * 0.5).max(40.0 * z);
            let curve = CubicBezierShape::from_points_stroke(
                [from, from + Vec2::new(dx, 0.0), to - Vec2::new(dx, 0.0), to],
                false,
                Color32::TRANSPARENT,
                Stroke::new(width * z.max(0.6), col),
            );
            painter.add(curve);
        }
    }

    // Cards; the ones on the way to the goal last, over its line.
    let (last, first): (Vec<usize>, Vec<usize>) = (0..tree.techs.len()).partition(|&t| on_way(t));
    let between = first.len();
    for (k, t) in first.into_iter().chain(last).enumerate() {
        if k == between && !way.is_empty() {
            // It moves, like an animated edge.
            let time = ui.input(|i| i.time) as f32;
            let width = if z < FAR { 3.0 } else { 2.0 };
            for line in &way {
                marks::way(ui, canvas, line, z, width, time);
            }
            ui.ctx().request_repaint();
        }
        let r = Rect::from_min_size(camera.to_screen(canvas, layout.pos[t]), NODE * z);
        if !r.intersects(canvas) {
            continue;
        }
        let response = ui.interact(
            r.intersect(canvas),
            ui.make_persistent_id(("tech", t)),
            Sense::click(),
        );
        let name = i18n.tr(&format!("tech-{}", tree.techs[t].key));
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
        card(
            ui,
            &painter,
            r,
            z,
            i18n,
            tree,
            view,
            queue,
            t,
            &response,
            !layout.dependents[t].is_empty(),
            &dim,
        );
        if response.clicked() {
            if view.stages[t] != Stage::Unknown {
                camera.pinned = (camera.pinned != Some(t)).then_some(t);
            } else {
                camera.pinned = None;
                let t = t as u16;
                let picked = (view.focus != Some(t)).then_some(t);
                camera.swapped = Swapped::by(view, picked);
                out.focus = Some(picked);
            }
        }
        // What research alone does not open says where it opens, over the click of the card.
        if z >= FAR && view.stages[t] == Stage::Unknown && closed_by_programme(tree, view, t) {
            let text = i18n.tr("research-needs-programme");
            let inner = r.shrink(space::SM * z);
            let at = Pos2::new(inner.left(), inner.top() + STATUS * z);
            let id = ui.make_persistent_id(("tech-programme", t));
            let link = marks::warn_link(ui, canvas, at, z, id, &text);
            if link.clicked() {
                out.programme = true;
            }
        }
        let mut tip = Tooltip::for_enabled(&response);
        let id = response.id.with("tip-size");
        let size = ui.data(|d| d.get_temp::<Vec2>(id)).unwrap_or(Vec2::ZERO);
        let (at, width) = tip_place(r, size, canvas, ui.ctx().content_rect());
        tip.popup = tip
            .popup
            .at_position(at)
            .align(RectAlign::BOTTOM_START)
            .align_alternatives(&[])
            .gap(0.0);
        let shown = tip.show(|ui| {
            ui.set_max_width(width);
            tooltip(ui, i18n, tree, cat, military, view, t);
        });
        if let Some(shown) = shown {
            let now = shown.response.rect.size();
            if now != size {
                ui.data_mut(|d| d.insert_temp(id, now));
                ui.ctx().request_repaint();
            }
        }
    }
    if let Some(q) = queue {
        way_marks(ui, canvas, i18n, tree, q, camera, layout, &way);
    }

    // Level headers, pinned to the top.
    let painter = frame_painter;
    let header = Rect::from_min_max(
        Pos2::new(area.left(), area.top() - HEADER),
        Pos2::new(area.right(), area.top()),
    );
    painter.rect_filled(header, 0, color::SURFACE);
    painter.line_segment(
        [header.left_bottom(), header.right_bottom()],
        Stroke::new(1.0, color::BORDER),
    );
    // Where the last era written ends: from afar one that would run into it is left out.
    let mut written = f32::NEG_INFINITY;
    for (l, cost) in layout.level_cost.iter().enumerate() {
        let x = camera.to_screen(canvas, Pos2::new(column_x(l), 0.0)).x;
        if x > canvas.right() || x + NODE.x * z < canvas.left() {
            continue;
        }
        let era = l / usize::from(LEVELS_PER_ERA);
        if l % usize::from(LEVELS_PER_ERA) == 0 && era < ERAS.len() {
            let text = i18n.tr(&format!("tech-era-{era}")).to_uppercase();
            let text = painter.layout_no_wrap(text, sans_semibold(size::MARK), color::ACCENT);
            if x >= written + space::XS {
                written = x + text.size().x;
                painter.galley(Pos2::new(x, header.top() + 5.0), text, color::ACCENT);
            }
        }
        // As much of the level as fits over its column.
        let width = (NODE.x + GAP_X) * z;
        let n = Arg::String((l + 1).to_string());
        let label = if width > 230.0 {
            i18n.tr_args(
                "research-level",
                &[("n", n), ("cost", Arg::String(i18n.int(i64::from(*cost))))],
            )
        } else if width > 70.0 {
            i18n.tr_args("research-level-short", &[("n", n)])
        } else {
            (l + 1).to_string()
        };
        painter.text(
            Pos2::new(x, header.top() + 21.0),
            Align2::LEFT_TOP,
            label,
            sans(size::HINT),
            color::TEXT_MUTED,
        );
    }
    minimap(ui, area, view, tree, queue, camera, layout);
    controls(ui, area, i18n, queue, camera, layout);
}

/// The minimap's place on the canvas.
fn minimap_frame(canvas: Rect) -> Rect {
    Rect::from_min_size(
        canvas.right_bottom() - MINIMAP - Vec2::splat(space::MD),
        MINIMAP,
    )
}

/// The zoom buttons' place on the canvas.
fn controls_frame(canvas: Rect) -> Rect {
    let width = CONTROL_WIDTHS.iter().map(|w| w + 4.0).sum::<f32>() + SCALE_ROOM;
    let size = Vec2::new(width, CONTROLS + 8.0);
    let corner = Vec2::new(space::MD - 4.0, 4.0 - space::MD - size.y);
    Rect::from_min_size(canvas.left_bottom() + corner, size)
}

/// Over the cards of the queue: the number of each step, fainter behind a block, where the way
/// stops, the second outline of the goal and, from afar, the names of the goal and of the block.
#[allow(clippy::too_many_arguments)]
fn way_marks(
    ui: &mut Ui,
    canvas: Rect,
    i18n: &I18n,
    tree: &TechTree,
    q: &Queue,
    camera: &TreeCamera,
    layout: &TreeLayout,
    way: &[Vec<Pos2>],
) {
    let z = camera.zoom;
    let card = |t: usize| Rect::from_min_size(camera.to_screen(canvas, layout.pos[t]), NODE * z);
    let goal = card(q.goal);
    marks::goal(ui, canvas, goal, z);
    for (k, t) in q.all().enumerate() {
        marks::number(ui, canvas, card(t), z, k + 1, k >= q.steps.len());
    }
    if z >= FAR {
        // The card says it.
        return;
    }
    let stop = q.blocked.first().map(|&t| card(t));
    if let Some(stop) = stop {
        marks::stop(ui, canvas, stop);
    }
    let name = i18n.tr(&format!("tech-{}", tree.techs[q.goal].key));
    let name = i18n.tr_args("research-queue-goal", &[("goal", Arg::String(name))]);
    let programme = i18n.tr("research-needs-programme");
    let names: Vec<(Rect, &str, bool)> = [
        Some((goal, name.as_str(), false)),
        stop.map(|s| (s, programme.as_str(), true)),
    ]
    .into_iter()
    .flatten()
    .filter(|(r, ..)| r.intersects(canvas))
    .collect();
    // Off the numbered cards, their numbers and the way between them.
    let mut keep_off = vec![minimap_frame(canvas), controls_frame(canvas)];
    keep_off.extend(q.all().map(|t| card(t).expand(marks::NUMBER)));
    let dots = way.iter().flatten();
    keep_off.extend(dots.map(|p| Rect::from_center_size(*p, Vec2::splat(6.0))));
    marks::names(ui, canvas, &names, &keep_off);
}

/// Where the line under the name starts on a card, at zoom 1.
const STATUS: f32 = 21.0;
/// The same under a name of two lines, which starts higher.
const STATUS_LOW: f32 = 29.0;
const NAME_UP: f32 = 4.0;
/// Where the last line of a card closed by a programme starts, in place of its track.
const LAST: f32 = 36.0;

/// What a click on the unknown technology `t` does to the goal.
fn goal_action(i18n: &I18n, queue: Option<&Queue>, t: usize) -> String {
    i18n.tr(match queue {
        Some(q) if q.goal == t => "research-unset-goal",
        Some(_) => "research-swap-goal",
        None => "research-set-goal",
    })
}

#[allow(clippy::too_many_arguments)]
fn card(
    ui: &Ui,
    painter: &egui::Painter,
    r: Rect,
    z: f32,
    i18n: &I18n,
    tree: &TechTree,
    view: &ResearchView,
    queue: Option<&Queue>,
    t: usize,
    response: &egui::Response,
    has_dependents: bool,
    dim: &dyn Fn(Color32, usize) -> Color32,
) {
    let tech = &tree.techs[t];
    let stage = view.stages[t];
    let goal = queue.is_some_and(|q| q.goal == t);
    let now = queue.is_some_and(|q| q.now() == Some(t));
    let can_focus = open(tree, view, t);
    let fill = if response.hovered() {
        color::SURFACE_HOVER
    } else {
        color::SURFACE_RAISED
    };
    let (border, width) = if goal || now {
        (color::ACCENT, 2.0)
    } else if queue.is_some_and(|q| q.holds(t)) {
        (color::ACCENT, 1.4)
    } else if can_focus {
        (color::ACCENT.gamma_multiply(0.55), 1.0)
    } else if stage >= Stage::Industrial {
        (stage_color(stage).gamma_multiply(0.45), 1.0)
    } else {
        (color::BORDER, 1.0)
    };
    painter.rect(
        r,
        radius::MD,
        dim(fill, t),
        Stroke::new(width, dim(border, t)),
        egui::StrokeKind::Inside,
    );
    // Handles where the curves meet the card.
    for (side, show) in [
        (r.left_center(), !tech.requires.is_empty()),
        (r.right_center(), has_dependents),
    ] {
        if show {
            painter.circle(
                side,
                3.5 * z.max(0.6),
                dim(color::SURFACE, t),
                Stroke::new(1.2, dim(color::BORDER_STRONG, t)),
            );
        }
    }
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if z < FAR {
        // Far away: only the stage, as a coloured strip.
        let strip = Rect::from_min_size(
            r.left_bottom() - Vec2::new(0.0, 5.0),
            Vec2::new(r.width(), 5.0),
        );
        painter.rect_filled(strip, radius::XS, dim(stage_color(stage), t));
        return;
    }

    let inner = r.shrink(space::SM * z);
    // The field, as a dot before the name.
    let dot = 4.0 * z;
    painter.circle_filled(
        Pos2::new(inner.left() + dot, inner.top() + 8.0 * z),
        dot,
        dim(tech_colors::FIELDS[usize::from(tech.field)], t),
    );
    let name_left = inner.left() + dot * 2.0 + 5.0 * z;
    let name = i18n.tr(&format!("tech-{}", tech.key));
    let name_color = if stage == Stage::Unknown && !can_focus {
        color::TEXT_MUTED
    } else {
        color::TEXT
    };
    let closed = stage == Stage::Unknown && closed_by_programme(tree, view, t);
    let lay = |rows: usize| {
        let font = sans_semibold(size::TREE_NAME * z);
        let mut job = LayoutJob::single_section(
            name.clone(),
            egui::TextFormat::simple(font, dim(name_color, t)),
        );
        job.wrap = TextWrapping {
            max_width: inner.right() - name_left,
            max_rows: rows,
            break_anywhere: rows == 1,
            overflow_character: Some('…'),
        };
        ui.fonts_mut(|f| f.layout_job(job))
    };
    // A long name takes two lines, but on a card closed by a programme, which has a line more.
    let mut words = lay(1);
    let two = words.elided && !closed;
    if two {
        words = lay(2);
    }
    let (up, status_at) = if two {
        (NAME_UP * z, STATUS_LOW)
    } else {
        (0.0, STATUS)
    };
    painter.galley(Pos2::new(name_left, inner.top() - up), words, name_color);

    let line = inner.top() + status_at * z;
    let unknown = stage == Stage::Unknown;
    let hovered = response.contains_pointer();
    let queued = queue.is_some_and(|q| q.holds(t));
    let (status, status_color) = if unknown && hovered {
        (goal_action(i18n, queue, t), color::ACCENT_HOVER)
    } else if goal && now {
        let (goal, now) = (i18n.tr("research-goal"), i18n.tr("research-now"));
        let done = super::research_queue::done(i18n, view, t);
        (format!("{goal} · {now} · {done}"), color::ACCENT)
    } else if goal {
        (i18n.tr("research-goal"), color::ACCENT)
    } else if now {
        let done = super::research_queue::done(i18n, view, t);
        (
            format!("{} · {done}", i18n.tr("research-now")),
            color::ACCENT,
        )
    } else if queued {
        (i18n.tr("research-queued"), color::ACCENT)
    } else if closed {
        // The link over this line says why.
        (String::new(), color::TEXT_FAINT)
    } else if unknown && !can_focus {
        (i18n.tr("research-locked-short"), color::TEXT_FAINT)
    } else {
        (
            i18n.tr(&format!("tech-stage-{}", tree.stage_key(t, stage))),
            stage_color(stage),
        )
    };
    // The link to the programme stands where the status would (`graph`), and this under it.
    let line = if closed { inner.top() + LAST * z } else { line };
    painter.text(
        Pos2::new(inner.left(), line),
        Align2::LEFT_TOP,
        status,
        sans(size::SMALL * z),
        dim(status_color, t),
    );
    // The year of history.
    let (year, corner) = if closed {
        // In the corner, off the line of the link.
        (r.bottom() - space::XS * z, Align2::RIGHT_BOTTOM)
    } else {
        (line, Align2::RIGHT_TOP)
    };
    painter.text(
        Pos2::new(inner.right(), year),
        corner,
        tech.demonstrated.to_string(),
        sans(size::MARK * z),
        dim(color::TEXT_FAINT, t),
    );
    if closed {
        return;
    }
    // The track, a mark by stage: four for a product, three for a practice, which has no
    // prototype.
    // Under a name of two lines it goes lower, off the letters of the status.
    let (down, height) = if two { (-1.0, 5.0) } else { (6.0, 6.0) };
    let track = Rect::from_min_size(
        Pos2::new(inner.left(), inner.bottom() - down * z),
        Vec2::new(inner.width(), height * z),
    );
    let gap = 3.0 * z;
    let practice = tree.is_taught(t);
    let marks: Vec<Stage> = (Stage::ALL.into_iter().skip(1))
        .filter(|&s| !(practice && s == Stage::Prototype))
        .collect();
    let step_w = (track.width() - (marks.len() - 1) as f32 * gap) / marks.len() as f32;
    for (i, s) in marks.iter().enumerate() {
        let seg = Rect::from_min_size(
            Pos2::new(track.left() + i as f32 * (step_w + gap), track.top()),
            Vec2::new(step_w, track.height()),
        );
        painter.rect_filled(seg, radius::XS, dim(color::SURFACE_SUNKEN, t));
        let filled = if stage >= *s {
            1.0
        } else if stage.next(practice) == Some(*s) {
            view.progress[t].clamp(0.0, 1.0)
        } else {
            0.0
        };
        if filled > 0.0 {
            let mut done = seg;
            done.set_width(seg.width() * filled);
            painter.rect_filled(done, radius::XS, dim(stage_color(*s), t));
        }
    }
}

fn minimap(
    ui: &mut Ui,
    canvas: Rect,
    view: &ResearchView,
    tree: &TechTree,
    queue: Option<&Queue>,
    camera: &mut TreeCamera,
    layout: &TreeLayout,
) {
    let frame = minimap_frame(canvas);
    let painter = ui.painter_at(canvas);
    painter.rect(
        frame,
        radius::MD,
        color::SURFACE.gamma_multiply(0.95),
        Stroke::new(1.0, color::BORDER),
        egui::StrokeKind::Inside,
    );
    let inner = frame.shrink(space::SM);
    let scale = (inner.width() / layout.size.x).min(inner.height() / layout.size.y);
    let origin = inner.center() - layout.size * scale * 0.5;
    let at = |p: Pos2| origin + p.to_vec2() * scale;
    for t in 0..tree.techs.len() {
        let r = Rect::from_min_size(at(layout.pos[t]), NODE * scale);
        let stage = view.stages[t];
        let c = if queue.is_some_and(|q| q.holds(t)) {
            color::ACCENT
        } else if stage == Stage::Unknown {
            color::BORDER_STRONG
        } else {
            stage_color(stage)
        };
        painter.rect_filled(r, radius::HAIR, c);
    }
    if let Some(q) = queue {
        let goal = Rect::from_min_size(at(layout.pos[q.goal]), NODE * scale);
        marks::goal(ui, inner, goal, scale);
    }
    let seen = Rect::from_min_max(
        at(camera.to_tree(canvas, canvas.min)),
        at(camera.to_tree(canvas, canvas.max)),
    )
    .intersect(inner);
    painter.rect_stroke(
        seen,
        radius::XS,
        Stroke::new(1.5, color::ACCENT),
        egui::StrokeKind::Inside,
    );
    let response = ui.interact(
        frame,
        ui.make_persistent_id("research-minimap"),
        Sense::click_and_drag(),
    );
    if let Some(p) = response.interact_pointer_pos()
        && (response.dragged() || response.clicked())
    {
        let target = ((p - origin) / scale).to_pos2();
        camera.pan = canvas.size() * 0.5 - target.to_vec2() * camera.zoom;
    }
}

fn controls(
    ui: &mut Ui,
    canvas: Rect,
    i18n: &I18n,
    queue: Option<&Queue>,
    camera: &mut TreeCamera,
    layout: &TreeLayout,
) {
    let h = CONTROLS;
    let frame = controls_frame(canvas);
    let base = frame.min + Vec2::splat(4.0);
    let center = canvas.center();
    let buttons = [
        ("+".to_owned(), i18n.tr("research-zoom-in"), id::ZOOM_IN),
        ("−".to_owned(), i18n.tr("research-zoom-out"), id::ZOOM_OUT),
        (
            i18n.tr("research-fit"),
            i18n.tr("research-fit-hint"),
            id::RESEARCH_FIT,
        ),
    ];
    ui.painter_at(canvas).rect(
        frame,
        radius::MD,
        color::SURFACE,
        Stroke::new(1.0, color::BORDER),
        egui::StrokeKind::Inside,
    );
    let mut x = base.x;
    let dt = ui.input(|i| i.stable_dt).min(0.1);
    for (k, (label, hint, cmd)) in buttons.iter().enumerate() {
        let w = CONTROL_WIDTHS[k];
        let r = Rect::from_min_size(Pos2::new(x, base.y), Vec2::new(w, h));
        x += w + 4.0;
        let response = ui
            .put(
                r,
                egui::Button::new(egui::RichText::new(label).font(sans_semibold(size::SMALL)))
                    .fill(color::SURFACE_RAISED)
                    .stroke(Stroke::new(1.0, color::BORDER)),
            )
            .on_hover_text(keys::tip(ui.ctx(), hint, cmd));
        // Zoom keys act while held, like on the map.
        if k < 2 && keys::held(ui.ctx(), cmd) {
            let rate: f32 = if k == 0 { 1.6 } else { -1.6 };
            camera.zoom_at(canvas, center, (rate * dt).exp());
            ui.ctx().request_repaint();
        }
        if keys::pressed(ui, cmd, &response) || (k == 2 && keys::fired(ui.ctx(), cmd)) {
            match k {
                0 => camera.zoom_at(canvas, center, 1.2),
                1 => camera.zoom_at(canvas, center, 1.0 / 1.2),
                _ => {
                    camera.fit(canvas, layout);
                    camera.keep_clear(canvas, queue, layout, None);
                }
            }
        }
    }
    ui.painter_at(canvas).text(
        Pos2::new(x + space::XS, base.y + h * 0.5),
        Align2::LEFT_CENTER,
        crate::text::pct_text(i18n, i18n.decimal(f64::from(camera.zoom) * 100.0, 0)),
        sans(size::HINT),
        color::TEXT_FAINT,
    );
}

fn tooltip(
    ui: &mut Ui,
    i18n: &I18n,
    tree: &TechTree,
    cat: &Catalogue,
    military: Option<&Military>,
    view: &ResearchView,
    t: usize,
) {
    let tech = &tree.techs[t];
    ui.label(
        egui::RichText::new(i18n.tr(&format!("tech-{}", tech.key)))
            .font(sans_semibold(size::LABEL))
            .color(color::TEXT),
    );
    ui.label(
        egui::RichText::new(i18n.tr(&format!("tech-{}-desc", tech.key)))
            .font(sans(size::SMALL))
            .color(color::TEXT_MUTED),
    );
    ui.add_space(space::XS);
    let field = FIELDS[usize::from(tech.field)];
    let mut job = LayoutJob::default();
    let dot = tech_colors::FIELDS[usize::from(tech.field)];
    job.append("● ", 0.0, egui::TextFormat::simple(sans(size::NOTE), dot));
    let format = egui::TextFormat::simple(sans(size::NOTE), color::TEXT);
    job.append(&i18n.tr(&format!("tech-field-{field}")), 0.0, format);
    ui.label(job);
    let note = |ui: &mut Ui, text: String, ink: Color32| {
        ui.label(egui::RichText::new(text).font(sans(size::NOTE)).color(ink));
    };
    let unknown = view.stages[t] == Stage::Unknown;
    let whole = |points: f64| Arg::String(i18n.int(points.round() as i64));
    // Today's cost: less what the world already knows, more for being ahead of history.
    let base = match view.costs.get(t) {
        Some(c) if unknown => *c,
        _ => f64::from(tech.cost),
    };
    let from = tech.science_from();
    let level = Arg::String((tech.level + 1).to_string());
    if unknown {
        let today = base * research_pace::ahead(view.date.year, from);
        let args = [("n", level), ("cost", whole(today))];
        note(ui, i18n.tr_args("research-cost-today", &args), color::TEXT);
        if view.date.year < from {
            let args = [
                ("year", Arg::String(from.to_string())),
                ("cost", whole(base)),
            ];
            note(ui, i18n.tr_args("research-cost-early", &args), color::TEXT);
        }
    } else {
        let args = [("n", level), ("cost", whole(base))];
        note(ui, i18n.tr_args("research-cost", &args), color::TEXT);
    }
    let names = |list: Vec<String>| list.join(", ");
    if closed_by_programme(tree, view, t) {
        bf_ui_kit::warn(ui, &i18n.tr("research-programme-only"));
    }
    if !tech.requires.is_empty() {
        let req = names(
            tech.requires
                .iter()
                .map(|&r| i18n.tr(&format!("tech-{}", tree.techs[r as usize].key)))
                .collect(),
        );
        ui.label(
            egui::RichText::new(i18n.tr_args("research-requires", &[("list", Arg::String(req))]))
                .font(sans(size::NOTE)),
        );
    }
    let mut unlocks: Vec<String> = tech
        .methods
        .iter()
        .map(|&(b, m)| {
            let b = &cat.buildings[b as usize];
            format!(
                "{} ({})",
                i18n.tr(&format!("method-{}", b.methods[m as usize].key)),
                i18n.tr(&format!("building-{}", b.key))
            )
        })
        .collect();
    unlocks.extend(
        tech.goods
            .iter()
            .map(|&g| i18n.tr(&format!("good-{}", cat.goods[g as usize].key))),
    );
    if !unlocks.is_empty() {
        ui.label(
            egui::RichText::new(
                i18n.tr_args("research-unlocks", &[("list", Arg::String(names(unlocks)))]),
            )
            .font(sans(size::NOTE)),
        );
    }
    use super::tech_unlocks as tu;
    let line = |ui: &mut Ui, key: &str, list: Vec<String>| {
        if !list.is_empty() {
            ui.label(
                egui::RichText::new(i18n.tr_args(key, &[("list", Arg::String(names(list)))]))
                    .font(sans(size::NOTE)),
            );
        }
    };
    if let Some(m) = military {
        let units = tu::units(m, t)
            .into_iter()
            .map(|(k, g)| tu::unit_label(i18n, &k, g))
            .collect();
        line(ui, "research-units", units);
    }
    line(ui, "research-gains", tu::gains(i18n, tree, t));
    let next = tu::leads_to(tree, t)
        .into_iter()
        .map(|d| i18n.tr(&format!("tech-{}", tree.techs[d].key)))
        .collect();
    line(ui, "research-leads-to", next);
    // The way there, counted as the line of the goal counts it; the goal's own card leaves the
    // names to that line.
    if let Some(takes) = super::research_queue::takes(i18n, tree, view, t) {
        note(ui, takes, color::ACCENT);
    }
    if let Some(orders) = view.orders.as_deref() {
        super::research_order::hint(i18n, orders, t, ui);
    }
    if unknown && !closed_by_programme(tree, view, t) {
        let missing = tu::missing(tree, &view.stages, t);
        if missing.is_empty() {
            note(ui, i18n.tr("research-missing-none"), color::POSITIVE);
        } else if view.focus != Some(t as u16) {
            let list = names(
                missing
                    .iter()
                    .map(|&x| i18n.tr(&format!("tech-{}", tree.techs[x].key)))
                    .collect(),
            );
            let args = [("list", Arg::String(list))];
            note(ui, i18n.tr_args("research-missing", &args), color::ACCENT);
        }
    }
    let practice = tech.taught;
    ui.label(
        egui::RichText::new(i18n.tr_args(
            if practice {
                "research-history-practice"
            } else {
                "research-history"
            },
            &[
                ("demonstrated", Arg::String(tech.demonstrated.to_string())),
                (
                    "industrialized",
                    Arg::String(tech.industrialized.to_string()),
                ),
            ],
        ))
        .font(sans(size::NOTE))
        .color(color::TEXT_FAINT),
    );
    let first = view.firsts[t][Stage::Industrial as usize];
    if first > 0 {
        ui.label(
            egui::RichText::new(i18n.tr_args(
                if practice {
                    "research-first-innovation"
                } else {
                    "research-first-industrial"
                },
                &[("year", Arg::String(first.to_string()))],
            ))
            .font(sans(size::NOTE))
            .color(color::TEXT_FAINT),
        );
    }
    if tech.state_buyer {
        ui.label(
            egui::RichText::new(i18n.tr("research-state-buyer"))
                .font(sans(size::NOTE))
                .color(color::TEXT_FAINT),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The production reactor stays closed to a country without a nuclear programme, its
    /// requirements met or not, and opens with the programme.
    #[test]
    fn a_programme_only_technology_waits_for_the_programme() {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let data = bf_sim::data::GameData::load(&root).expect("game data");
        let rules = data.rules();
        let tree = rules.tree.as_ref().expect("the tree");
        let t = tree
            .techs
            .iter()
            .position(|t| t.key == "production_reactor")
            .expect("the production reactor");
        assert!(tree.techs[t].programme_only);
        let mut view = ResearchView {
            stages: vec![Stage::Science; tree.techs.len()],
            progress: vec![0.0; tree.techs.len()],
            focus: None,
            points: 0.0,
            firsts: vec![[0; 5]; tree.techs.len()],
            programme: false,
            costs: Vec::new(),
            date: laplace_schelling::calendar::Date::new(1926, 1, 1),
            folder: None,
            orders: None,
        };
        view.stages[t] = Stage::Unknown;
        assert!(closed_by_programme(tree, &view, t));
        assert!(!open(tree, &view, t), "closed without a programme");
        view.programme = true;
        assert!(open(tree, &view, t), "open with one");
    }

    /// Opened from a law that waits for a technology, the tree has its card in the middle and
    /// its links lit, from the smallest window to 4K.
    #[test]
    fn the_tip_of_a_card_leaves_the_line_of_the_goal_in_sight() {
        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 720.0));
        let tree = Rect::from_min_max(Pos2::new(40.0, 325.0), Pos2::new(1240.0, 680.0));
        let size = Vec2::new(420.0, 340.0);
        for x in [60.0, 560.0, 1000.0] {
            for y in [300.0, 450.0, 620.0] {
                let card = Rect::from_min_size(Pos2::new(x, y), NODE);
                let (at, _) = tip_place(card, size, tree, screen);
                let tip = Rect::from_min_size(at, size);
                assert!(screen.contains_rect(tip), "{card:?}: {tip:?}");
                assert!(tip.top() >= tree.top(), "{card:?}: {tip:?}");
                assert!(!tip.intersects(card), "{card:?}: {tip:?}");
            }
        }
    }

    #[test]
    fn the_tree_opens_on_the_technology_asked_for() {
        use egui_kittest::kittest::Queryable;
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let data = bf_sim::data::GameData::load(&root).expect("game data");
        let i18n = I18n::load(&root.join("assets/i18n"), bf_i18n::Locale::En).expect("texts");
        let rules = data.rules();
        let tree = rules.tree.as_ref().expect("the tree");
        let t = tree.tech("mass_schooling").expect("mass schooling");
        let name = i18n.tr("tech-mass_schooling");
        let view = ResearchView {
            stages: vec![Stage::Unknown; tree.techs.len()],
            progress: vec![0.0; tree.techs.len()],
            focus: None,
            points: 0.0,
            firsts: vec![[0; 5]; tree.techs.len()],
            programme: false,
            costs: Vec::new(),
            date: laplace_schelling::calendar::Date::new(1926, 1, 1),
            folder: None,
            orders: None,
        };
        for size in [Vec2::new(960.0, 540.0), Vec2::new(3840.0, 2160.0)] {
            // Another era in view and a search under way: neither holds the tree back.
            let mut camera = TreeCamera::new(ERAS.len() as u8 - 1);
            camera.query = "radar".into();
            camera.look_at(t);
            assert_eq!(camera.pinned, Some(t));
            let mut dressed = false;
            let mut h = egui_kittest::Harness::builder()
                .with_size(size)
                .build_ui_state(
                    |ui, camera: &mut TreeCamera| {
                        // The fonts are there from the next frame on.
                        if !std::mem::replace(&mut dressed, true) {
                            bf_ui_kit::install(ui.ctx());
                            ui.ctx().request_repaint();
                            return;
                        }
                        let screen = ui.ctx().content_rect();
                        show(
                            ui,
                            screen,
                            &i18n,
                            tree,
                            &data.catalogue,
                            None,
                            &view,
                            camera,
                        );
                    },
                    camera,
                );
            h.run_steps(6);
            let at = h.get_by_label(&name).rect().center();
            let off = at - Rect::from_min_size(Pos2::ZERO, size).center();
            // The tree is clamped to its own edges: the card is in view, not on the pixel.
            assert!(
                off.x.abs() < size.x * 0.3 && off.y.abs() < size.y * 0.35,
                "{size:?}: the card is at {at:?}"
            );
        }
    }
}
