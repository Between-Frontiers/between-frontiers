//! The forces in service, by origin and type: a line for each origin, which opens on its types,
//! the country's total at the foot, and the marks that say which types to disband. Disbanding
//! has its own step, with what goes back to the depot shown before the confirming click.

use bf_i18n::{Arg, I18n};
use bf_sim::game::GameCommand;
use bf_sim::war::Domain;
use bf_ui_kit::icons::{Icon, paint_icon};
use bf_ui_kit::theme::{sans, sans_semibold};
use bf_ui_kit::tokens::{control, radius, size, space};
use bf_ui_kit::{Button, ButtonSize, dossier, figure, ink, troops};
use egui::{Pos2, Rect, Sense, Stroke, Ui, Vec2};

use super::budget::pct;
use super::defence_strip::{SHORT, average, equipped, uniform, worst};
use super::forces::{OrdersUi, Page, Step, amount, good_name, unit_name};
use super::government::TabContext;
use crate::forces_view::{ForceRow, ForcesView, MenOf};
use crate::keys;
use crate::text::{money, month_year};

fn arg(s: String) -> Arg<'static> {
    Arg::String(s)
}

/// Height of a line of the table.
const ROW_H: f32 = 26.0;
/// The columns: the name, the units (outside land), the men, the equipment and the training. They
/// keep their widths when a line opens or the filter changes; what the window has beyond their
/// sum goes to the name.
const NAME_W: f32 = 382.0;
const UNITS_W: f32 = 80.0;
const MEN_W: f32 = 104.0;
const SHARE_W: f32 = 250.0;
/// The training has no standard to write at its right.
const TRAINING_W: f32 = 214.0;
/// The training where every type has the same: a number, with nothing to compare in a bar.
const TRAINING_FLAT_W: f32 = 60.0;
/// Within a column of a share: the number, the worst type at its right, the mark and the bar.
const PCT_W: f32 = 48.0;
const WORST_W: f32 = 66.0;
/// The same room in the equipment, where the standard of 1925 is written too.
const STANDARD_W: f32 = WORST_W + 22.0;
const MARK_W: f32 = 18.0;
const BAR_W: f32 = 88.0;
const BAR_H: f32 = 7.0;
/// A bar shorter than this says nothing.
const BAR_LEAST: f32 = 24.0;
/// Room of the arrow and of the engraving at the left of a name.
const ARROW_W: f32 = 18.0;
const ICON_W: f32 = 24.0;

const FILTERS: [Option<Domain>; 5] = [
    None,
    Some(Domain::Land),
    Some(Domain::Sea),
    Some(Domain::Air),
    Some(Domain::Strategic),
];

/// A type marked to be disbanded: the row it is, to find it again when the table is read anew.
#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    pub unit: String,
    pub generation: u8,
    pub origin: MenOf,
    /// Elements to disband.
    pub count: u32,
}

impl Mark {
    fn is(&self, r: &ForceRow) -> bool {
        self.unit == r.unit && self.generation == r.generation && self.origin == r.origin
    }
}

/// What the player set on the table.
#[derive(Clone, Debug, Default)]
pub struct TableUi {
    pub filter: Option<Domain>,
    /// The origins turned from how they first show, under each filter: closed in the whole
    /// country, open in one domain.
    turned: Vec<(Option<Domain>, MenOf)>,
    pub marks: Vec<Mark>,
    /// The type to scroll to, asked from outside the lines.
    sought: Option<Mark>,
}

impl TableUi {
    fn opened(&self, origin: MenOf) -> bool {
        self.filter.is_some() != self.turned.contains(&(self.filter, origin))
    }

    /// Puts the type of `row` in sight: its origin open, under a filter that lets it through.
    pub(super) fn reveal(&mut self, row: &ForceRow) {
        if self.filter.is_some_and(|d| d != row.domain) {
            self.filter = None;
        }
        if !self.opened(row.origin) {
            self.turn(row.origin);
        }
        self.sought = Some(Mark {
            unit: row.unit.clone(),
            generation: row.generation,
            origin: row.origin,
            count: 1,
        });
    }

    fn turn(&mut self, origin: MenOf) {
        let at = (self.filter, origin);
        match self.turned.iter().position(|x| *x == at) {
            Some(i) => {
                self.turned.remove(i);
            }
            None => self.turned.push(at),
        }
    }
}

/// Drops the marks of rows that are gone and holds the others to what is left of them.
fn keep_marks(st: &mut OrdersUi, f: &ForcesView) {
    if st.disband_sent.is_some_and(|s| s != f.stock) {
        st.disband_sent = None;
    }
    st.table.marks.retain_mut(|m| {
        let row = f.rows.iter().position(|r| m.is(r));
        let most = row.map_or(0, |i| f.disbandable(i));
        m.count = m.count.clamp(1, most.max(1));
        most > 0
    });
}

fn generation(i18n: &I18n, n: u8) -> String {
    i18n.tr_args("defence-generation", &[("n", Arg::Num(f64::from(n)))])
}

/// Where each column ends, from the left edge of a line.
struct Columns {
    name: f32,
    units: f32,
    men: f32,
    equipment: f32,
    training: f32,
    /// The training is the same in every type.
    flat: bool,
    /// How much of its full width a column has.
    scale: f32,
}

impl Columns {
    fn of(width: f32, units: bool, flat: bool) -> Self {
        let training_w = if flat { TRAINING_FLAT_W } else { TRAINING_W };
        let full = NAME_W + MEN_W + SHARE_W + training_w;
        let scale = (width / full).min(1.0);
        let units_w = if units { UNITS_W * scale } else { 0.0 };
        let equipment = width - training_w * scale;
        let men = equipment - SHARE_W * scale;
        let units = men - MEN_W * scale;
        Self {
            name: units - units_w,
            units,
            men,
            equipment,
            training: width,
            flat,
            scale,
        }
    }
}

/// Read on the whole country, so the columns stay where they are under every filter.
fn flat(f: &ForcesView) -> bool {
    uniform(&f.rows, |r| r.training)
}

/// The filter and the way to the orders, over the table.
pub fn filter(ui: &mut Ui, cx: &mut TabContext<'_>) {
    let i18n = cx.i18n;
    let options = FILTERS.map(|d| {
        let key = match d {
            None => "defence-filter-all",
            Some(d) => super::forces::domain_key(d),
        };
        (d, i18n.tr(key))
    });
    let numbers = ["1", "2", "3", "4", "5"];
    let tips = numbers.map(|n| keys::Tip::Item('F', format!("forces.filter.{n}"), n));
    ui.horizontal(|ui| {
        keys::segmented(ui, &mut cx.orders.table.filter, &options, &tips);
        let Some(f) = cx.snap.forces.as_deref() else {
            return;
        };
        keep_marks(cx.orders, f);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if f.orders.is_some() {
                let b = Button::secondary(&i18n.tr("defence-order"))
                    .size(ButtonSize::Small)
                    .show(ui);
                if b.clicked() || keys::single(ui, "forces.order", 'O', b.rect) {
                    cx.orders.step = Step::Orders;
                }
            }
            disband_marked(ui, cx.i18n, cx.orders, f);
        });
    });
}

/// The button that takes what is marked to its step.
fn disband_marked(ui: &mut Ui, i18n: &I18n, st: &mut OrdersUi, f: &ForcesView) {
    let sent = st.disband_sent.is_some();
    let n = st.table.marks.len();
    let of = |m: &Mark| f.rows.iter().position(|r| m.is(r));
    let marked: Vec<(usize, u32)> = st
        .table
        .marks
        .iter()
        .filter_map(|m| Some((of(m)?, m.count)))
        .collect();
    // The marks the filter leaves out: they are disbanded with the others.
    let hidden: Vec<&ForceRow> = marked
        .iter()
        .map(|(i, _)| &f.rows[*i])
        .filter(|r| st.table.filter.is_some_and(|d| d != r.domain))
        .collect();
    let types = || ("n", Arg::Num(n as f64));
    let out = match hidden[..] {
        [] => None,
        [one] => Some([
            i18n.tr_args(
                "defence-marked-out-one",
                &[("unit", arg(unit_name(i18n, &one.unit)))],
            ),
            i18n.tr_args("defence-marked-out", &[("n", Arg::Num(1.0))]),
        ]),
        _ => {
            let text = i18n.tr_args(
                "defence-marked-out",
                &[("n", Arg::Num(hidden.len() as f64))],
            );
            Some([text.clone(), text])
        }
    };
    let labels = if n > 0 {
        [
            i18n.tr_args("defence-disband-marked", &[types()]),
            i18n.tr_args("defence-disband-marked-short", &[types()]),
        ]
    } else {
        [i18n.tr("forces-disband"), i18n.tr("forces-disband")]
    };
    // The longest wording the row has room for, the link before the button.
    let wide = |text: &str| {
        let g = ui
            .painter()
            .layout_no_wrap(text.to_owned(), sans(size::BODY), ink(ui).text);
        g.size().x + space::MD * 2.0
    };
    let room = ui.available_width();
    let link = |i: usize| out.as_ref().map_or(0.0, |o| wide(&o[i]));
    let (b_at, l_at) = [(0, 0), (0, 1), (1, 0), (1, 1)]
        .into_iter()
        .find(|(b, l)| wide(&labels[*b]) + link(*l) <= room)
        .unwrap_or((1, 1));
    let label = &labels[b_at];
    let on = n > 0 && !sent;
    // With nothing marked it has no border: it reads as off.
    let b = if n > 0 {
        Button::secondary(label)
    } else {
        Button::ghost(label)
    };
    let b = b.size(ButtonSize::Small).enabled(on).show(ui);
    if on && (b.clicked() || keys::single(ui, "forces.disband", 'K', b.rect)) {
        st.step = Step::Disband;
    }
    let why = if sent {
        "forces-disband-waiting"
    } else {
        "defence-mark-first"
    };
    b.on_disabled_hover_text(bf_ui_kit::tooltip_text(&i18n.tr(why)));
    if let (Some(out), Some(first)) = (&out, hidden.first()) {
        let b = bf_ui_kit::link(ui, &out[l_at])
            .on_hover_text(bf_ui_kit::tooltip_text(&i18n.tr("defence-marked-out-tip")));
        if b.clicked() || keys::single(ui, "forces.marked", 'M', b.rect) {
            st.table.reveal(first);
        }
    }
}

/// The rows of one origin that the filter lets through.
fn groups(f: &ForcesView, filter: Option<Domain>) -> impl Iterator<Item = &[ForceRow]> {
    f.rows
        .chunk_by(|a, b| a.origin == b.origin)
        .filter(move |g| filter.is_none_or(|d| g[0].domain == d))
}

/// The heads of the columns; nothing where the filter leaves no line.
pub fn heads(ui: &mut Ui, cx: &TabContext<'_>, f: &ForcesView) {
    let filter = cx.orders.table.filter;
    if groups(f, filter).next().is_none() {
        return;
    }
    let i18n = cx.i18n;
    let units = in_units(filter);
    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), ROW_H - space::XS),
        Sense::hover(),
    );
    // As wide as the lines, which leave room for the scroll bar.
    let gutter = if cx.orders.strip_scrolls {
        0.0
    } else {
        super::government::SCROLL_GUTTER
    };
    let c = Columns::of(rect.width() - gutter, units, flat(f));
    let basis = i18n.tr("forces-basis");
    let mut heads = vec![
        ("forces-col-unit", 0.0, c.name, ""),
        ("forces-col-men", c.units, c.men, ""),
        ("forces-col-equipment", c.men, c.equipment, basis.as_str()),
        (
            "forces-col-training",
            c.equipment,
            c.training,
            basis.as_str(),
        ),
    ];
    if units {
        heads.push(("defence-col-units", c.name, c.units, ""));
    }
    for (key, from, to, tip) in heads {
        let text = i18n.tr(key);
        let cell = Rect::from_x_y_ranges(rect.left() + from..=rect.left() + to, rect.y_range());
        let tint = ink(ui).text_muted;
        let font = sans(size::SMALL);
        // Over a share, the head stands over its number.
        let right = if tip.is_empty() {
            cell.right()
        } else {
            let beside = match key {
                "forces-col-equipment" => STANDARD_W,
                _ if c.flat => 0.0,
                _ => WORST_W,
            };
            cell.right() - beside * c.scale
        };
        let (galley, _) = super::journal::one_line(ui.painter(), &text, font, tint, cell.width());
        let x = if from == 0.0 {
            cell.left() + space::SM
        } else {
            right - galley.size().x
        };
        let at = Pos2::new(x, cell.center().y - galley.size().y / 2.0);
        let written = Rect::from_min_size(at, galley.size());
        let id = ui.make_persistent_id(("forces-head", key));
        let response = ui.interact(written, id, Sense::hover());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &text));
        ui.painter().galley(at, galley, tint);
        if !tip.is_empty() {
            response.on_hover_text(bf_ui_kit::tooltip_text(tip));
        }
    }
    let rule = Stroke::new(1.0, ink(ui).border);
    ui.painter().hline(rect.x_range(), rect.bottom(), rule);
}

/// Ships, aircraft and strategic weapons are counted; an army is its men.
fn in_units(filter: Option<Domain>) -> bool {
    !matches!(filter, None | Some(Domain::Land))
}

/// A share of a line: what it shows, whether it is short, and its worst type where that one is
/// short and hidden in the line.
struct Share {
    shown: f64,
    /// IA10: what the army makes good, where it is held to the share it had in 1925.
    standard: Option<f64>,
    short: bool,
    worst: Option<f64>,
}

impl Share {
    fn said(&self, i18n: &I18n) -> String {
        let held = pct(i18n, self.shown * 100.0, 0);
        match self.standard {
            Some(s) => i18n.tr_args(
                "forces-equipment-standard",
                &[
                    ("held", arg(held)),
                    ("standard", arg(pct(i18n, s * 100.0, 0))),
                ],
            ),
            None => held,
        }
    }
}

/// What a line of the table shows.
struct Line {
    name: String,
    /// After the name, in muted ink: the first of these the line has room for.
    notes: Vec<String>,
    /// The last note is what tells the line from another of the same name: the name gives way
    /// to it.
    keep: bool,
    units: Option<f64>,
    men: i64,
    equipment: Option<Share>,
    training: Option<Share>,
    strong: bool,
}

impl Line {
    /// The line in words, for who does not see it.
    fn said(&self, i18n: &I18n) -> String {
        let mut said = self.name.clone();
        if let Some(note) = self.notes.first() {
            said = format!("{said}, {note}");
        }
        let men = [("men", arg(i18n.int(self.men)))];
        said = format!("{said}: {}", i18n.tr_args("defence-said-men", &men));
        for (share, key) in [
            (&self.equipment, "forces-col-equipment"),
            (&self.training, "forces-col-training"),
        ] {
            if let Some(s) = share {
                said = format!("{said} · {} {}", i18n.tr(key), s.said(i18n));
            }
        }
        said
    }
}

/// The shares of `rows`. `hides`: the types are not on show under the line.
fn shares(rows: &[ForceRow], hides: bool) -> [Option<Share>; 2] {
    let standard = rows
        .iter()
        .any(|r| r.standard.is_some())
        .then(|| average(rows, |r| r.standard.unwrap_or(1.0)))
        .flatten();
    let of = |shown: fn(&ForceRow) -> f64, due: fn(&ForceRow) -> f64, standard| {
        // One type may hold more than it needs; the average of several does not count it.
        let value = match rows {
            [one] => shown(one),
            _ => average(rows, shown)?,
        };
        Some(Share {
            shown: value,
            standard,
            short: average(rows, due).is_some_and(|x| x < SHORT),
            worst: worst(rows, due)
                .filter(|(_, x)| hides && rows.len() > 1 && *x < SHORT)
                .map(|(r, _)| shown(r)),
        })
    };
    [
        of(|r| r.equipment, equipped, standard),
        of(|r| r.training, |r| r.training, None),
    ]
}

/// Writes the numbers of a line in its columns.
fn numbers(ui: &Ui, i18n: &I18n, rect: Rect, c: &Columns, line: &Line) {
    let inks = ink(ui);
    let bold = if line.strong {
        sans_semibold(size::BODY)
    } else {
        sans(size::BODY)
    };
    let font = figure(ui, bold);
    let right = |x: f32, text: &str, font: egui::FontId, tint| {
        let g = ui.painter().layout_no_wrap(text.to_owned(), font, tint);
        let at = Pos2::new(
            rect.left() + x - g.size().x,
            rect.center().y - g.size().y / 2.0,
        );
        ui.painter().galley(at, g, tint);
    };
    if let Some(n) = line.units {
        let whole = (n - n.round()).abs() < 0.05;
        let text = i18n.decimal(n, if whole { 0 } else { 1 });
        right(c.units, &text, font.clone(), inks.text);
    }
    right(c.men, &i18n.int(line.men), font.clone(), inks.text);
    let training = if c.flat {
        (c.training, TRAINING_FLAT_W, 0.0, &line.training)
    } else {
        (c.training, TRAINING_W, WORST_W, &line.training)
    };
    for (end, wide, beside_w, share) in [
        (c.equipment, SHARE_W, STANDARD_W, &line.equipment),
        training,
    ] {
        let Some(s) = share else {
            continue;
        };
        let end = end - beside_w * c.scale;
        let tint = if s.short { inks.danger } else { inks.text };
        right(end, &pct(i18n, s.shown * 100.0, 0), font.clone(), tint);
        let room = (wide - beside_w) * c.scale - PCT_W - MARK_W - space::SM;
        let bar_w = room.min(BAR_W);
        let bar_right = rect.left() + end - PCT_W - space::XS;
        if bar_w >= BAR_LEAST {
            let bar = Rect::from_min_size(
                Pos2::new(bar_right - bar_w, rect.center().y - BAR_H / 2.0),
                Vec2::new(bar_w, BAR_H),
            );
            ui.painter().rect_filled(bar, radius::HAIR, inks.sunken);
            let mut fill = bar;
            fill.set_width(bar_w * s.shown.clamp(0.0, 1.0) as f32);
            let tint = if s.short { inks.danger } else { inks.accent };
            ui.painter().rect_filled(fill, radius::HAIR, tint);
            if let Some(standard) = s.standard {
                let x = bar.left() + bar_w * standard.clamp(0.0, 1.0) as f32;
                let mark = Stroke::new(1.5, inks.text);
                ui.painter().vline(x, bar.expand(2.0).y_range(), mark);
            }
        }
        if s.short || s.worst.is_some() {
            let x = bar_right - bar_w.max(0.0) - MARK_W / 2.0 - space::XXS;
            let at = Rect::from_center_size(Pos2::new(x, rect.center().y), Vec2::splat(size::BODY));
            paint_icon(ui, Icon::Alert, at, inks.danger);
        }
        let beside = match (s.worst, s.standard) {
            (Some(w), _) => Some(("defence-worst", w, inks.danger)),
            (None, Some(w)) => Some(("defence-standard", w, inks.text_muted)),
            (None, None) => None,
        };
        if let Some((key, share, tint)) = beside {
            let text = i18n.tr_args(key, &[("share", arg(pct(i18n, share * 100.0, 0)))]);
            let (g, cut) = super::journal::one_line(
                ui.painter(),
                &text,
                sans(size::SMALL),
                tint,
                beside_w * c.scale - space::SM,
            );
            // The mark on the bar and the tip still tell the standard.
            if cut && s.worst.is_none() {
                continue;
            }
            let at = Pos2::new(
                rect.left() + end + space::SM,
                rect.center().y - g.size().y / 2.0,
            );
            ui.painter().galley(at, g, tint);
        }
    }
}

/// Writes the name of a line from `x` on, with its note.
fn name(ui: &Ui, rect: Rect, x: f32, to: f32, line: &Line) {
    let inks = ink(ui);
    let font = if line.strong {
        sans_semibold(size::BODY)
    } else {
        sans(size::BODY)
    };
    let small = sans(size::SMALL);
    let muted = inks.text_muted;
    let whole = |text: &str| {
        let g = ui
            .painter()
            .layout_no_wrap(text.to_owned(), small.clone(), muted);
        g.size().x
    };
    let kept = line.notes.last().filter(|_| line.keep);
    let kept = kept.map_or(0.0, |note| whole(note) + space::SM * 2.0);
    let room = rect.left() + to - x - space::SM - kept;
    let (g, _) = super::journal::one_line(ui.painter(), &line.name, font, inks.text, room);
    let y = rect.center().y;
    let after = x + g.size().x + space::SM;
    ui.painter()
        .galley(Pos2::new(x, y - g.size().y / 2.0), g, inks.text);
    let left = rect.left() + to - after - space::SM;
    let fits = line.notes.iter().find(|note| whole(note) <= left);
    let Some(note) = fits.or(line.notes.last().filter(|_| left >= 40.0)) else {
        return;
    };
    let g = super::journal::one_line(ui.painter(), note, small.clone(), muted, left).0;
    let at = Pos2::new(after, y - g.size().y / 2.0);
    ui.painter().galley(at, g, muted);
}

fn under_pointer(ui: &Ui, rect: Rect, response: &egui::Response) {
    let inks = ink(ui);
    if response.hovered() {
        ui.painter().rect_filled(rect, radius::HAIR, inks.hover);
    }
    if response.has_focus() {
        let line = Stroke::new(1.5, inks.accent);
        ui.painter()
            .rect_stroke(rect, radius::HAIR, line, egui::StrokeKind::Inside);
    }
}

/// The engraving of an origin: of its troops, by the key of a type.
fn mark_of(origin: MenOf) -> &'static str {
    match origin {
        MenOf::Home => "infantry",
        MenOf::Raised => "light_infantry",
        MenOf::Colonial => "garrison",
        MenOf::CalledUp => "reserve",
        MenOf::Sea => "anchor",
        MenOf::Air => "fighter",
        MenOf::Strategic => "ballistic_missile",
    }
}

/// The lines of the table: each origin, and its types where it is open.
pub fn rows(ui: &mut Ui, cx: &mut TabContext<'_>, f: &ForcesView) {
    let i18n = cx.i18n;
    let st = &mut *cx.orders;
    keep_marks(st, f);
    let filter = st.table.filter;
    if groups(f, filter).next().is_none() {
        let key = match filter {
            None => "forces-none",
            Some(Domain::Land) => "defence-none-land",
            Some(Domain::Sea) => "defence-none-sea",
            Some(Domain::Air) => "defence-none-air",
            Some(Domain::Strategic) => "defence-none-strategic",
        };
        bf_ui_kit::gap(ui, space::SM);
        bf_ui_kit::muted(ui, &i18n.tr(key));
        return;
    }
    let units = in_units(filter);
    let spacing = ui.spacing().item_spacing.y;
    ui.spacing_mut().item_spacing.y = 0.0;
    // The number a type is marked by stays the same whichever lines are open.
    let number = |r: &ForceRow| f.rows.iter().position(|x| std::ptr::eq(x, r));
    for (nth, group) in groups(f, filter).enumerate() {
        let origin = group[0].origin;
        let open = st.table.opened(origin);
        let [equipment, training] = shares(group, !open);
        let marked = st.table.marks.iter().filter(|m| m.origin == origin).count();
        let marked = (marked > 0 && !open)
            .then(|| i18n.tr_args("defence-marked-in", &[("n", Arg::Num(marked as f64))]));
        let line = Line {
            name: i18n.tr(origin.key()),
            notes: marked.into_iter().collect(),
            keep: true,
            units: units.then(|| group.iter().map(|r| r.elements).sum()),
            men: group.iter().map(|r| r.men).sum(),
            equipment,
            training,
            strong: true,
        };
        let (rect, response) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), ROW_H), Sense::click());
        let said = line.said(i18n);
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::Role::DisclosureTriangle, true, open, &said)
        });
        under_pointer(ui, rect, &response);
        let c = Columns::of(rect.width(), units, flat(f));
        let tint = ink(ui).text;
        arrow(
            ui,
            Pos2::new(rect.left() + ARROW_W / 2.0, rect.center().y),
            open,
        );
        let at = Pos2::new(rect.left() + ARROW_W + ICON_W / 2.0, rect.center().y);
        let at = Rect::from_center_size(at, Vec2::splat(ICON_W - space::XS));
        troops::paint(ui, mark_of(origin), at, tint);
        let x = rect.left() + ARROW_W + ICON_W + space::XS;
        name(ui, rect, x, c.name, &line);
        numbers(ui, i18n, rect, &c, &line);
        let key = (nth + 1).to_string();
        let id = format!("forces.open.{origin:?}");
        let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
        if response.clicked() || keys::item(ui, 'G', id, &key, rect) {
            st.table.turn(origin);
        }
        ui.painter().hline(
            rect.x_range(),
            rect.bottom(),
            Stroke::new(1.0, ink(ui).border),
        );
        if open {
            for r in group {
                let at = (number(r).unwrap_or(0), units);
                type_row(ui, i18n, cx.catalogue, f, r, at, &mut st.table);
            }
        }
    }
    ui.spacing_mut().item_spacing.y = spacing;
}

pub(super) fn arrow(ui: &Ui, center: Pos2, open: bool) {
    let r = 3.5;
    let points = if open {
        [(-r, -r / 2.0), (r, -r / 2.0), (0.0, r)]
    } else {
        [(-r / 2.0, -r), (r, 0.0), (-r / 2.0, r)]
    };
    let points = points.map(|(x, y)| center + Vec2::new(x, y)).to_vec();
    let tint = ink(ui).text_muted;
    ui.painter()
        .add(egui::Shape::convex_polygon(points, tint, Stroke::NONE));
}

/// A type of an open origin. The whole line is its mark, where some of it can be disbanded.
fn type_row(
    ui: &mut Ui,
    i18n: &I18n,
    cat: &bf_sim::econ::Catalogue,
    f: &ForcesView,
    r: &ForceRow,
    (row, units): (usize, bool),
    st: &mut TableUi,
) {
    let can = f.disbandable(row) > 0;
    let marked = st.marks.iter().any(|m| m.is(r));
    let [equipment, training] = shares(std::slice::from_ref(r), false);
    // The generation is written where it tells two lines of a type apart.
    let twins = f
        .rows
        .iter()
        .any(|x| x.origin == r.origin && x.unit == r.unit && x.generation != r.generation);
    let made = twins.then(|| generation(i18n, r.generation));
    let lack = r.lack.filter(|_| equipped(r) < SHORT);
    let mut notes = Vec::new();
    if let Some(l) = &lack {
        let good = || ("good", arg(good_name(i18n, cat, l.good).to_lowercase()));
        let share = ("share", arg(pct(i18n, l.delivered * 100.0, 0)));
        for text in [
            i18n.tr_args("defence-lack-market", &[good(), share]),
            i18n.tr_args("defence-lack", &[good()]),
        ] {
            notes.push(match &made {
                Some(made) => format!("{made} · {text}"),
                None => text,
            });
        }
    }
    notes.extend(made);
    let line = Line {
        name: unit_name(i18n, &r.unit),
        notes,
        keep: twins,
        units: units.then_some(r.elements),
        men: r.men,
        equipment,
        training,
        strong: false,
    };
    let sense = if can { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(Vec2::new(ui.available_width(), ROW_H), sense);
    if st.sought.as_ref().is_some_and(|m| m.is(r)) {
        st.sought = None;
        ui.scroll_to_rect(rect, Some(egui::Align::Center));
    }
    let said = line.said(i18n);
    response.widget_info(|| {
        if can {
            egui::WidgetInfo::selected(egui::Role::CheckBox, true, marked, &said)
        } else {
            egui::WidgetInfo::labeled(egui::Role::Label, true, &said)
        }
    });
    let inks = ink(ui);
    if marked {
        ui.painter()
            .rect_filled(rect, radius::HAIR, inks.accent_soft);
    }
    if can {
        under_pointer(ui, rect, &response);
    }
    let c = Columns::of(rect.width(), units, flat(f));
    let y = rect.center().y;
    let mut x = rect.left() + ARROW_W + space::SM;
    if can {
        let side = 13.0;
        let tick = Rect::from_center_size(Pos2::new(x + side / 2.0, y), Vec2::splat(side));
        let (fill, edge) = if marked {
            (inks.accent, inks.accent)
        } else {
            (inks.raised, inks.border_strong)
        };
        ui.painter().rect(
            tick,
            radius::HAIR,
            fill,
            Stroke::new(1.0, edge),
            egui::StrokeKind::Inside,
        );
        if marked {
            let at = |dx: f32, dy: f32| tick.min + Vec2::new(dx, dy) * side;
            ui.painter().line(
                vec![at(0.22, 0.52), at(0.42, 0.74), at(0.78, 0.28)],
                Stroke::new(1.6, inks.raised),
            );
        }
    }
    x += 13.0 + space::SM;
    let at = Pos2::new(x + ICON_W / 2.0, y);
    let at = Rect::from_center_size(at, Vec2::splat(ICON_W - space::XS));
    troops::paint(ui, &r.unit, at, inks.text);
    x += ICON_W + space::XS;
    name(ui, rect, x, c.name, &line);
    numbers(ui, i18n, rect, &c, &line);
    let faint = Stroke::new(1.0, inks.border.gamma_multiply(0.5));
    ui.painter().hline(rect.x_range(), rect.bottom(), faint);
    let mut tip = format!("{}, {}", line.name, generation(i18n, r.generation));
    if r.domain != Domain::Land {
        tip = format!("{tip}\n{}", amount(i18n, r.domain, r.elements, 0));
    }
    // IA10: held to the 1925 share of the full equipment.
    if let Some(share) = line.equipment.as_ref().filter(|s| s.standard.is_some()) {
        let held = share.said(i18n);
        tip = format!("{tip}\n{held}\n{}", i18n.tr("forces-standard-tip"));
    }
    if let Some(l) = &lack {
        let what = i18n.tr_args(
            "defence-lack-tip",
            &[
                ("good", arg(good_name(i18n, cat, l.good).to_lowercase())),
                ("value", arg(money(i18n, l.value))),
                ("share", arg(pct(i18n, l.delivered * 100.0, 0))),
            ],
        );
        tip = format!("{tip}\n{what}");
    }
    if can {
        tip = format!("{tip}\n{}", i18n.tr("defence-mark-tip"));
    }
    let mut response = response.on_hover_text(bf_ui_kit::tooltip_text(&tip));
    if can {
        response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
        let id = format!("forces.mark.{:?}.{}.{}", r.origin, r.unit, r.generation);
        if response.clicked() || keys::item(ui, 'D', id, &(row + 1).to_string(), rect) {
            if marked {
                st.marks.retain(|m| !m.is(r));
            } else {
                st.marks.push(Mark {
                    unit: r.unit.clone(),
                    generation: r.generation,
                    origin: r.origin,
                    count: 1,
                });
            }
        }
    }
}

/// The men who do their military service, where a filter counts them. Not once the country is
/// mobilized: they are then the core of the army at war.
fn conscripts(f: &ForcesView, filter: Option<Domain>) -> Option<i64> {
    let land = matches!(filter, None | Some(Domain::Land));
    let men = f.pay.as_ref().map_or(0, |p| p.conscripts);
    (land && men > 0 && !f.at_war && !f.mobilized).then_some(men)
}

/// How tall [`foot`] is.
pub fn foot_height(f: &ForcesView, st: &OrdersUi) -> f32 {
    let filter = st.table.filter;
    let subtotal = filter.is_some() && groups(f, filter).next().is_some();
    let lines = 1
        + usize::from(subtotal)
        + usize::from(conscripts(f, filter).is_some())
        + usize::from(f.forming_men(filter) > 0);
    lines as f32 * ROW_H + space::SM
}

/// The country's total, what the filter adds up to over it, the men in formation under it, out
/// of the sum.
pub fn foot(ui: &mut Ui, cx: &mut TabContext<'_>, f: &ForcesView) {
    let i18n = cx.i18n;
    keep_marks(cx.orders, f);
    let filter = cx.orders.table.filter;
    let spacing = ui.spacing().item_spacing.y;
    ui.spacing_mut().item_spacing.y = 0.0;
    ui.add_space(space::XS);
    let units = in_units(filter);
    let total = |ui: &mut Ui, name_of: String, rows: &[ForceRow], counted: bool, strong: bool| {
        let [equipment, training] = shares(rows, false);
        let line = Line {
            name: name_of,
            notes: Vec::new(),
            keep: false,
            units: counted.then(|| rows.iter().map(|r| r.elements).sum()),
            men: rows.iter().map(|r| r.men).sum(),
            equipment,
            training,
            strong,
        };
        let rect = said_row(ui, &line.said(i18n), Sense::hover()).rect;
        let c = Columns::of(rect.width(), units, flat(f));
        name(ui, rect, rect.left() + space::SM, c.name, &line);
        numbers(ui, i18n, rect, &c, &line);
        rect
    };
    if let Some(d) = filter {
        let of: Vec<ForceRow> = groups(f, filter).flatten().cloned().collect();
        if !of.is_empty() {
            let domain = [("domain", arg(i18n.tr(super::forces::domain_key(d))))];
            let text = i18n.tr_args("defence-subtotal", &domain);
            total(ui, text, &of, units, false);
        }
    }
    let rect = total(ui, i18n.tr("defence-total"), &f.rows, false, true);
    dossier::total_lines(ui, rect.shrink2(Vec2::new(0.0, 1.5)));
    if let Some(men) = conscripts(f, filter) {
        let text = i18n.tr("defence-conscripts");
        let tip = i18n.tr("defence-conscripts-tip");
        aside(
            ui,
            i18n,
            (units, flat(f)),
            (text, Vec::new(), men, tip),
            false,
        );
    }
    let men = f.forming_men(filter);
    if men > 0 {
        let out = i18n.tr("defence-forming-out");
        let notes = match until(f, filter).map(|m| month_year(i18n, m)) {
            Some(month) => vec![format!("{out} · {month} ›"), format!("{month} ›")],
            None => vec![format!("{out} ›")],
        };
        let text = i18n.tr("defence-forming");
        let tip = i18n.tr("defence-forming-tip");
        let r = aside(ui, i18n, (units, flat(f)), (text, notes, men, tip), true);
        if r.clicked() || keys::single(ui, "forces.forming", 'E', r.rect) {
            cx.orders.step = Step::Orders;
        }
    }
    ui.spacing_mut().item_spacing.y = spacing;
}

/// The month in which the last order of the filter is delivered; `None` where one has no date.
fn until(f: &ForcesView, filter: Option<Domain>) -> Option<(i32, u8)> {
    let rows = f.orders.as_ref()?.rows.iter();
    let of = rows.filter(|o| filter.is_none_or(|d| o.domain == d));
    let dates: Option<Vec<_>> = of.map(|o| o.expected).collect();
    dates?.into_iter().max()
}

fn said_row(ui: &mut Ui, said: &str, sense: Sense) -> egui::Response {
    let size = Vec2::new(ui.available_width(), ROW_H);
    let (_, response) = ui.allocate_exact_size(size, sense);
    let role = if sense.senses_click() {
        egui::Role::Button
    } else {
        egui::Role::Label
    };
    response.widget_info(|| egui::WidgetInfo::labeled(role, true, said));
    response
}

/// A line under the total that is no part of the sum, set in from it: a name, its note, the men
/// and the tip. `leads`: it is a button, and the caller reads its click.
fn aside(
    ui: &mut Ui,
    i18n: &I18n,
    // Whether the lines count units, and whether the training is the same in all.
    columns: (bool, bool),
    (text, notes, men, tip): (String, Vec<String>, i64, String),
    leads: bool,
) -> egui::Response {
    let line = Line {
        name: text,
        notes,
        keep: false,
        units: None,
        men,
        equipment: None,
        training: None,
        strong: false,
    };
    let sense = if leads {
        Sense::click()
    } else {
        Sense::hover()
    };
    let response = said_row(ui, &line.said(i18n), sense);
    let rect = response.rect;
    let c = Columns::of(rect.width(), columns.0, columns.1);
    if leads {
        under_pointer(ui, rect, &response);
    }
    name(ui, rect, rect.left() + ARROW_W + ICON_W, c.name, &line);
    numbers(ui, i18n, rect, &c, &line);
    let response = response.on_hover_text(bf_ui_kit::tooltip_text(&tip));
    if leads {
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        response
    }
}

/// The way back from a step to the table.
pub fn back(ui: &mut Ui, cx: &mut TabContext<'_>) {
    let label = format!("‹ {}", cx.i18n.tr(Page::Strength.label_key()));
    let b = bf_ui_kit::link(ui, &label);
    if b.clicked() || keys::single(ui, "forces.back", 'B', b.rect) {
        cx.orders.step = Step::Table;
    }
}

/// Goods named in the disband step; the rest are counted.
const GOODS_SHOWN: usize = 4;

/// What the marks say to disband, as `(row, count)`, and what it does.
type Plan = (Vec<(usize, u32)>, crate::forces_view::Disband);

fn plan(st: &OrdersUi, f: &ForcesView) -> Option<Plan> {
    let row_of = |m: &Mark| f.rows.iter().position(|r| m.is(r));
    let marks = st.table.marks.iter();
    let rows: Vec<(usize, u32)> = marks.filter_map(|m| Some((row_of(m)?, m.count))).collect();
    let all = f.disband_all(&rows)?;
    Some((rows, all))
}

/// How tall [`confirm`] is where it stays under the page.
pub const CONFIRM_H: f32 = control::HEIGHT_MD + space::SM * 2.0;

/// The step that disbands what is marked: how many units of each, where the men go and what goes
/// to the depot. [`confirm`] has its click.
pub fn disband(ui: &mut Ui, cx: &mut TabContext<'_>, f: &ForcesView) {
    let i18n = cx.i18n;
    let st = &mut *cx.orders;
    keep_marks(st, f);
    let row_of = |m: &Mark| f.rows.iter().position(|r| m.is(r));
    let Some((rows, plan)) = plan(st, f) else {
        st.step = Step::Table;
        return;
    };
    bf_ui_kit::heading(ui, &i18n.tr("forces-disband-yes"));
    for (i, m) in st.table.marks.iter_mut().enumerate() {
        let Some(row) = row_of(m) else {
            continue;
        };
        let r = &f.rows[row];
        let most = f.disbandable(row);
        ui.horizontal(|ui| {
            let (at, _) = ui.allocate_exact_size(Vec2::splat(ICON_W), Sense::hover());
            troops::paint(ui, &r.unit, at, ink(ui).text);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.set_width((ui.available_width() * 0.4).min(NAME_W));
                ui.strong(unit_name(i18n, &r.unit));
                bf_ui_kit::small(ui, &i18n.tr(r.origin.key()));
            });
            let step = super::gov_ui::stepper_typed(
                ui,
                &m.count.to_string(),
                super::gov_ui::STEP_VALUE_W,
                &i18n.tr("forces-disband-count-tip"),
                m.count > 1,
                m.count < most,
                super::gov_ui::StepTips {
                    family: 'Q',
                    id: &format!("forces.disband.count.{i}"),
                    row: i + 1,
                },
                super::gov_ui::typed_int(i18n, m.count.into(), 1, most.into()),
            );
            if let Some(to) = super::gov_ui::step_to(step, m.count as i32, 1, 1.0, 1, most as i32) {
                m.count = to as u32;
            }
            if m.count < most {
                let b = Button::ghost(&i18n.tr("defence-disband-all"))
                    .size(ButtonSize::Small)
                    .show(ui);
                let id = format!("forces.disband.all.{i}");
                if b.clicked() || keys::item(ui, 'A', id, &(i + 1).to_string(), b.rect) {
                    m.count = most;
                }
            }
            // Out of how many, and the men of the ones chosen; one type alone has the total's.
            let of = ("n", Arg::Num(f64::from(most)));
            let most = ("most", arg(i18n.int(most.into())));
            let mut text = i18n.tr_args("defence-disband-of-units", &[of, most]);
            if rows.len() > 1 {
                let men = f.disband(row, m.count).map_or(0, |d| d.men);
                let men = i18n.tr_args("defence-said-men", &[("men", arg(i18n.int(men)))]);
                text = format!("{text} · {men}");
            }
            ui.label(text);
        });
    }
    bf_ui_kit::gap(ui, space::SM);
    let told = |ui: &mut Ui, key: &str, value: &str, tip: &str| {
        bf_ui_kit::stat_row_label(ui, &i18n.tr(key), value)
            .on_hover_text(bf_ui_kit::tooltip_text(&i18n.tr(tip)));
    };
    // All the men, and how many of them join the reserve: those of land units raised by order
    // (`war::disband`), and no one else.
    let men = [
        ("men", arg(i18n.int(plan.men))),
        ("reserve", arg(i18n.int(plan.to_reserve))),
    ];
    let key = if plan.to_reserve > 0 {
        "defence-disband-leave-reserve"
    } else {
        "defence-disband-leave-none"
    };
    told(
        ui,
        "defence-disband-leave",
        &i18n.tr_args(key, &men),
        "defence-disband-leave-tip",
    );
    // Only the army in peace of the metropole comes back to its size by itself.
    let own = |i: usize| f.rows[i].origin == MenOf::Home;
    let returns = rows.iter().any(|(i, _)| own(*i));
    if returns && let Some(back) = comes_back(i18n, f) {
        // 3b: a January refills only with the share of the class the law takes.
        let note = if f.refill {
            "forces-disband-note-peace-refill"
        } else {
            "forces-disband-note-peace"
        };
        told(ui, "defence-disband-back", &back, note);
    }
    if rows.iter().any(|(i, _)| !own(*i)) {
        let key = if returns {
            "defence-disband-back-others"
        } else {
            "defence-disband-back-service"
        };
        let never = i18n.tr("defence-disband-back-never");
        told(ui, key, &never, "forces-disband-note-service");
    }
    goods(ui, cx.i18n, cx.catalogue, &plan);
    if cx.orders.strip_scrolls {
        bf_ui_kit::gap(ui, space::SM);
        confirm(ui, cx, f);
    }
}

/// The click that disbands and the one that keeps, under the lines of [`disband`]. Sends one
/// `DisbandForces` per formation touched.
pub fn confirm(ui: &mut Ui, cx: &mut TabContext<'_>, f: &ForcesView) {
    let i18n = cx.i18n;
    let st = &mut *cx.orders;
    let Some((rows, plan)) = plan(st, f) else {
        return;
    };
    let waiting = st.disband_sent.is_some();
    let (mut close, mut sent) = (false, false);
    ui.horizontal(|ui| {
        let args = [
            ("n", Arg::Num(rows.len() as f64)),
            ("men", arg(i18n.int(plan.men))),
        ];
        let yes = Button::danger(&i18n.tr_args("defence-disband-yes", &args))
            .size(ButtonSize::Medium)
            .enabled(!waiting)
            .show(ui);
        if (yes.clicked() || keys::single(ui, "forces.disband.yes", 'Y', yes.rect)) && !waiting {
            sent = true;
        }
        let no = Button::ghost(&i18n.tr("forces-disband-no"))
            .size(ButtonSize::Medium)
            .show(ui);
        close = no.clicked() || keys::single(ui, "forces.disband.no", 'N', no.rect);
    });
    if sent {
        for (formation, elements) in &plan.commands {
            cx.commands.push(GameCommand::DisbandForces {
                tag: cx.tag.to_owned(),
                formation: *formation,
                elements: *elements,
            });
        }
        st.disband_sent = Some(f.stock);
    }
    if sent || close {
        st.table.marks.clear();
        st.step = Step::Table;
    }
}

/// How the peace army makes up for the men sent home, as far as the week's reading tells it.
fn comes_back(i18n: &I18n, f: &ForcesView) -> Option<String> {
    if f.service.as_ref()?.law_months == 0 {
        return Some(i18n.tr("defence-disband-back-volunteers"));
    }
    if !f.refill {
        return Some(i18n.tr("defence-disband-back-january"));
    }
    let room = f.by_class.as_ref()?.room?;
    Some(i18n.tr_args("defence-disband-back-year", &[("men", arg(i18n.int(room)))]))
}

/// The equipment that goes back to the depot, the dearest first: its value, and the goods where
/// there are several.
fn goods(
    ui: &mut Ui,
    i18n: &I18n,
    catalogue: &bf_sim::econ::Catalogue,
    plan: &crate::forces_view::Disband,
) {
    if plan.goods.is_empty() {
        bf_ui_kit::small(ui, &i18n.tr("forces-disband-no-goods"));
        return;
    }
    let value = money(i18n, plan.value);
    if let [(good, ..)] = plan.goods[..] {
        let key = i18n.tr_args(
            "defence-disband-depot-one",
            &[("good", arg(good_name(i18n, catalogue, good).to_lowercase()))],
        );
        bf_ui_kit::stat_row(ui, &key, &value);
        return;
    }
    bf_ui_kit::stat_row(ui, &i18n.tr("forces-disband-depot"), &value);
    let shown: Vec<String> = plan
        .goods
        .iter()
        .take(GOODS_SHOWN)
        .map(|(g, _, v)| {
            i18n.tr_args(
                "forces-disband-good",
                &[
                    ("good", arg(good_name(i18n, catalogue, *g))),
                    ("value", arg(money(i18n, *v))),
                ],
            )
        })
        .collect();
    let mut line = shown.join(" · ");
    let more = plan.goods.len().saturating_sub(GOODS_SHOWN);
    if more > 0 {
        line = i18n.tr_args(
            "forces-disband-goods-more",
            &[
                ("goods", arg(line)),
                ("n", arg(i18n.int(more as i64))),
                ("count", Arg::Num(more as f64)),
            ],
        );
    }
    ui.add(egui::Label::new(line).wrap());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_columns_keep_their_place_under_every_filter() {
        for width in [600.0, 950.0, 1000.0, 1800.0] {
            let (a, b) = (
                Columns::of(width, false, false),
                Columns::of(width, true, false),
            );
            assert_eq!((a.units, a.men, a.equipment), (b.units, b.men, b.equipment));
            assert_eq!(a.training, width);
            assert!(b.name < a.name && b.name > 100.0, "{width}: {}", b.name);
        }
        let c = Columns::of(950.0, false, false);
        assert_eq!((c.name, c.men - c.units), (NAME_W, MEN_W));
        // What the training gives up goes to the name.
        let c = Columns::of(950.0, false, true);
        assert_eq!(c.name, NAME_W + TRAINING_W - TRAINING_FLAT_W);
    }

    #[test]
    fn an_origin_is_closed_in_the_country_and_open_in_its_domain() {
        let mut t = TableUi::default();
        assert!(!t.opened(MenOf::Sea));
        t.turn(MenOf::Sea);
        assert!(t.opened(MenOf::Sea) && !t.opened(MenOf::Air));
        t.filter = Some(Domain::Sea);
        assert!(t.opened(MenOf::Sea));
        t.turn(MenOf::Sea);
        assert!(!t.opened(MenOf::Sea));
        t.filter = None;
        t.turn(MenOf::Sea);
        assert!(!t.opened(MenOf::Sea));
    }
}
