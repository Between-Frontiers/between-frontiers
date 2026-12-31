//! The production methods of a building, by symbols: a strip in its line of the economy window and
//! in the state panel, one symbol each, with how it stands. The card of a symbol, under the pointer
//! or with the keyboard on it, says whether the switch would pay and what it would move
//! (`method_sheet::brief`); a click opens the method's page, where it is fixed for the whole country
//! (`SetMethod`, owner's decisions M1 and M2), handed back, or its technology or law looked at.
//! Here too, the pieces of that page that read the methods as they stand.

use bf_i18n::{Arg, I18n};
use bf_sim::game::GameCommand;
use bf_sim::order_dates::Dated;
use bf_ui_kit::methods::{Gate, Sign, card, strip as symbols};
use bf_ui_kit::tokens::{color, size, space};
use egui::{RichText, Ui};

use super::method_sheet;
use crate::keys;
use crate::method_ahead_view::Ask;
use crate::methods_view::{KindMethods, MethodRow, MethodsView, StateRun};
use crate::text::money_short;
use crate::waiting::{self, Order};

/// Widths of the table: the lines' names, and the least and the most of a method's column.
const NAMES: f32 = 150.0;
const COL_MIN: f32 = 100.0;
const COL_MAX: f32 = 190.0;
/// Room of the word that opens the page, after the symbols.
const SEE_W: f32 = 44.0;

/// Whose plants a strip speaks of. A method is fixed for the whole country either way.
#[derive(Clone, Copy, Debug)]
pub enum Target<'a> {
    Country,
    State(&'a StateRun),
}

impl Target<'_> {
    pub(super) fn region(self) -> Option<u32> {
        match self {
            Target::Country => None,
            Target::State(r) => Some(r.region),
        }
    }

    /// Its id among the strips of the building.
    fn id(self) -> String {
        self.region()
            .map_or_else(|| "all".into(), |r| r.to_string())
    }
}

/// What a click asks for.
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    /// Fix a method, or hand it back.
    Command(GameCommand),
    /// Open the research on a technology.
    Research(String),
    /// Open the ownership laws: the one in force does not let the government fix a method.
    Ownership,
    /// Open the page of a method.
    Sheet(Ask),
    /// Order this building: it makes what the method would leave short.
    Build(u16),
}

/// Width of the strip of `k`, with the word that opens the page.
pub fn width(k: &KindMethods) -> f32 {
    bf_ui_kit::methods::width(k.methods.len()) + SEE_W
}

/// Height of a strip: that of the country has the number of states under each symbol.
pub fn height(target: Target<'_>) -> f32 {
    bf_ui_kit::methods::height(matches!(target, Target::Country))
}

pub(super) fn method_name(i18n: &I18n, m: &MethodRow) -> String {
    i18n.tr(&format!("method-{}", m.key))
}

fn gate(m: &MethodRow) -> Gate {
    if !m.available {
        Gate::Locked
    } else if !m.usable {
        Gate::Short
    } else {
        Gate::Open
    }
}

fn in_use(m: &MethodRow, target: Target<'_>) -> bool {
    match target {
        Target::Country => m.levels > 0,
        Target::State(r) => r.method == m.index,
    }
}

/// The method the card compares with: what the state runs, or what most levels of the country do.
fn reference<'a>(k: &'a KindMethods, target: Target<'_>) -> Option<&'a MethodRow> {
    match target {
        Target::Country => k.main(),
        Target::State(r) => k.methods.get(usize::from(r.method)),
    }
}

/// What the page offers for `m`; `None` where there is nothing to choose.
pub(super) fn act(v: &MethodsView, k: &KindMethods, m: &MethodRow) -> Option<Act> {
    let set = |method| {
        Some(Act::Command(GameCommand::SetMethod {
            tag: v.tag.clone(),
            kind: k.kind,
            method,
        }))
    };
    if k.fixed == Some(m.index) {
        return set(None);
    }
    if !m.available {
        return m.tech.clone().map(Act::Research);
    }
    if !v.rule_on || k.methods.len() < 2 {
        return None;
    }
    if !v.can_fix(k) {
        return Some(Act::Ownership);
    }
    set(Some(m.index))
}

/// The orders on the method of `k` that wait for their day.
fn given(ui: &Ui, k: &KindMethods) -> Vec<Dated> {
    let mut all = waiting::given(ui.ctx(), Order::Method);
    all.retain(|d| matches!(d.command, GameCommand::SetMethod { kind, .. } if kind == k.kind));
    all
}

/// The symbols of `k` and the word that opens the page of the one in use.
pub fn strip(ui: &mut Ui, i18n: &I18n, k: &KindMethods, target: Target<'_>) -> Option<Act> {
    let mut out = None;
    let texts: Vec<(String, String)> = k
        .methods
        .iter()
        .map(|m| {
            let count = match target {
                Target::Country => i18n.int(m.states as i64),
                Target::State(_) => String::new(),
            };
            let said = format!("{}: {}", method_name(i18n, m), standing(i18n, k, m, target));
            (count, said)
        })
        .collect();
    let signs: Vec<Sign<'_>> = k
        .methods
        .iter()
        .zip(&texts)
        .map(|(m, (count, said))| Sign {
            key: &m.key,
            in_use: in_use(m, target),
            fixed: k.fixed == Some(m.index),
            gate: gate(m),
            count,
            said,
        })
        .collect();
    ui.push_id(("methods", k.kind, target.region()), |ui| {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let page = |method| Ask {
                kind: k.kind,
                method,
                region: target.region(),
            };
            for (m, r) in k.methods.iter().zip(symbols(ui, &signs)) {
                card(&r, |ui| preview(ui, i18n, k, m, target, page(m.index)));
                if r.clicked() {
                    out = Some(Act::Sheet(page(m.index)));
                }
            }
            ui.add_space(space::XS);
            ui.vertical(|ui| {
                ui.add_space(space::SM);
                let see = bf_ui_kit::link(ui, &i18n.tr("methods-see"))
                    .on_hover_text(bf_ui_kit::tooltip_text(&i18n.tr("methods-see-tip")));
                let id = format!("methods.see.{}.{}", k.key, target.id());
                if see.clicked() || keys::item(ui, 'V', id, &k.key, see.rect) {
                    let first = k.fixed.or_else(|| reference(k, target).map(|m| m.index));
                    out = Some(Act::Sheet(page(first.unwrap_or(0))));
                }
            });
        });
    });
    out
}

/// Orders on the method of `k` wait, to be shown under the strip ([`given_rows`]).
pub fn has_given(ui: &Ui, k: &KindMethods) -> bool {
    !given(ui, k).is_empty()
}

/// The orders on the method of `k` that wait for their day, each with the way back.
pub fn given_rows(ui: &mut Ui, i18n: &I18n, k: &KindMethods, target: Target<'_>) {
    for d in given(ui, k) {
        if let GameCommand::SetMethod { method, .. } = d.command {
            let m = method.and_then(|m| k.methods.get(usize::from(m)));
            let what = match m {
                Some(m) => method_name(i18n, m),
                None => i18n.tr("methods-do-release"),
            };
            waiting::row(ui, i18n, &format!("{}.{}", k.key, target.id()), &d, &what);
        }
    }
}

/// How `m` stands, in one sentence.
pub(super) fn standing(i18n: &I18n, k: &KindMethods, m: &MethodRow, target: Target<'_>) -> String {
    let mut parts = Vec::new();
    if k.fixed == Some(m.index) {
        parts.push(i18n.tr("methods-fixed-badge"));
    }
    match target {
        Target::Country if m.states > 0 => parts.push(i18n.tr_args(
            "methods-in-use",
            &[
                ("on", Arg::Num(m.states as f64)),
                ("states", Arg::Num(k.states as f64)),
            ],
        )),
        Target::State(r) if r.method == m.index => parts.push(i18n.tr("methods-in-use-here")),
        _ => {}
    }
    if !m.available {
        parts.push(m.tech.as_ref().map_or_else(
            || i18n.tr("methods-not-yet"),
            |t| {
                i18n.tr_args(
                    "methods-needs",
                    &[
                        ("tech", Arg::String(i18n.tr(&format!("tech-{t}")))),
                        (
                            "stage",
                            Arg::String(
                                i18n.tr(&format!("tech-stage-{}", m.tech_stage.key()))
                                    .to_lowercase(),
                            ),
                        ),
                    ],
                )
            },
        ));
    } else if !m.usable {
        parts.push(i18n.tr("methods-short"));
    }
    if parts.is_empty() {
        parts.push(i18n.tr("methods-free"));
    }
    parts.join(" · ")
}

/// The words of the button that does `act`.
pub(super) fn act_key(act: &Act, k: &KindMethods, m: &MethodRow) -> &'static str {
    match act {
        Act::Research(_) => "methods-do-research",
        Act::Ownership => "methods-do-law",
        _ if k.fixed != Some(m.index) => "methods-do-fix",
        _ if k.public => "methods-do-release-public",
        _ => "methods-do-release",
    }
}

/// "+1.200", "−3,5": the sign on both sides.
pub(super) fn signed(i18n: &I18n, x: f64, write: impl Fn(&I18n, f64) -> String) -> String {
    let text = write(i18n, x.abs());
    if x < 0.0 {
        format!("−{text}")
    } else {
        format!("+{text}")
    }
}

/// In full from a thousand on: "9.000" and "15,0 mil" on one line do not compare.
pub(super) fn quantity(i18n: &I18n, q: f64) -> String {
    if q.abs() >= 1000.0 {
        i18n.int(q.round() as i64)
    } else {
        i18n.compact_short(q)
    }
}

/// The card of `m`: how it stands, what is in the way, and what the switch would come to.
fn preview(ui: &mut Ui, i18n: &I18n, k: &KindMethods, m: &MethodRow, target: Target<'_>, ask: Ask) {
    words(
        ui,
        method_name(i18n, m),
        bf_ui_kit::theme::sans_semibold(size::BODY),
        color::TEXT,
    );
    bf_ui_kit::small(ui, &standing(i18n, k, m, target));
    if m.available && !m.missing.is_empty() {
        let short: Vec<String> = (m.missing.iter())
            .map(|(g, got)| {
                i18n.tr_args(
                    "methods-short-good",
                    &[
                        ("good", Arg::String(i18n.tr(&format!("good-{g}")))),
                        ("share", Arg::String(crate::text::share_text(i18n, *got, 0))),
                    ],
                )
            })
            .collect();
        let goods = Arg::String(crate::text::and_list(i18n, short));
        bf_ui_kit::warn(ui, &i18n.tr_args("methods-short-why", &[("goods", goods)]));
    }
    if reference(k, target).is_some_and(|n| n.index == m.index) {
        level(ui, i18n, k, m, target);
    } else {
        method_sheet::brief(ui, i18n, k, ask);
    }
    bf_ui_kit::small(ui, &i18n.tr("methods-click-see"));
}

/// The method in use, a level and a year: what it earns or costs, makes, uses and employs.
pub(super) fn level(ui: &mut Ui, i18n: &I18n, k: &KindMethods, m: &MethodRow, target: Target<'_>) {
    let tfp = match target {
        Target::Country => k.tfp,
        Target::State(r) => r.tfp,
    };
    let goods = |items: &[(String, f64)]| -> String {
        let one = |(g, q): &(String, f64)| {
            let name = i18n.tr(&format!("good-{g}"));
            format!("{name} {}", quantity(i18n, q * tfp))
        };
        items.iter().map(one).collect::<Vec<_>>().join(", ")
    };
    let money = if k.public {
        ("methods-level-cost", m.cost_at(tfp))
    } else {
        ("methods-level-profit", m.profit_at(tfp))
    };
    let hands: i64 = m.jobs.iter().map(|(_, n)| n).sum();
    let lines = [
        Some((money.0, money_short(i18n, money.1))),
        (!m.outputs.is_empty()).then(|| ("methods-level-makes", goods(&m.outputs))),
        (!m.inputs.is_empty()).then(|| ("methods-level-uses", goods(&m.inputs))),
        Some(("methods-level-hands", i18n.int(hands))),
    ];
    bf_ui_kit::small(ui, &i18n.tr("methods-level"));
    for (text, value) in lines.into_iter().flatten() {
        let line = i18n.tr_args(text, &[("value", Arg::String(value))]);
        words(ui, line, bf_ui_kit::theme::sans(size::SMALL), color::TEXT);
    }
}

/// Who picks the method and who pays, and what the government may do about it.
pub(super) fn who(ui: &mut Ui, i18n: &I18n, v: &MethodsView, k: &KindMethods, m: &MethodRow) {
    bf_ui_kit::small(
        ui,
        &i18n.tr(if k.public {
            "methods-who-public"
        } else {
            "methods-who-owners"
        }),
    );
    if k.methods.len() < 2 {
        return;
    }
    if !k.public && k.best == Some(m.index) {
        bf_ui_kit::small(ui, &i18n.tr("methods-owners-pick"));
    } else if !k.public && k.best.is_none() {
        bf_ui_kit::small(ui, &i18n.tr("methods-best-none"));
    }
    if !v.rule_on {
        bf_ui_kit::small(ui, &i18n.tr("methods-fixed-off"));
    } else if v.own_only(k) {
        bf_ui_kit::small(ui, &own_note(i18n, k));
        waiting::from_line(ui, i18n, Order::Method);
    } else if !v.may_fix {
        let key = if k.fixed.is_some() {
            "methods-fixed-resting"
        } else if k.public {
            "methods-fixed-laissez-public"
        } else {
            "methods-fixed-laissez"
        };
        bf_ui_kit::small(ui, &i18n.tr(key));
    } else {
        let states = Arg::Num(k.states as f64);
        bf_ui_kit::small(ui, &i18n.tr_args("methods-reach", &[("states", states)]));
        waiting::from_line(ui, i18n, Order::Method);
        if k.fixed == Some(m.index) {
            bf_ui_kit::small(
                ui,
                &i18n.tr_args(
                    "methods-fixed-on",
                    &[
                        ("on", Arg::Num(k.states_on_fixed as f64)),
                        ("states", Arg::Num(k.states as f64)),
                    ],
                ),
            );
        }
    }
}

/// Under laissez-faire, with levels of the state's: what the government picks, and how far its
/// order is.
fn own_note(i18n: &I18n, k: &KindMethods) -> String {
    let n = |v: i64| Arg::String(i18n.int(v));
    let who = i18n.tr_args(
        "methods-own",
        &[
            ("own", n(k.own)),
            ("all", n(k.levels)),
            ("count", Arg::Num(k.own as f64)),
            ("private", Arg::Num((k.levels - k.own) as f64)),
            ("others", n(k.levels - k.own)),
        ],
    );
    let mut out = vec![who, i18n.tr("methods-own-pays")];
    let Some(o) = &k.order else {
        return out.join(" ");
    };
    if o.to_switch == 0 && o.coming == 0 {
        out.push(i18n.tr("methods-own-done"));
    } else {
        let args = [
            ("on", n(o.on_it)),
            ("own", n(o.own)),
            ("coming", n(o.coming)),
        ];
        out.push(i18n.tr_args("methods-own-progress", &args));
    }
    let unpaid = o.to_switch - o.cannot - o.pays_now;
    if unpaid > 0 {
        out.push(i18n.tr_args("methods-own-cash", &[("n", n(unpaid))]));
    }
    if o.cannot > 0 {
        out.push(i18n.tr_args("methods-own-cannot", &[("n", n(o.cannot))]));
    }
    out.join(" ")
}

/// When the plants switch.
pub(super) fn when(ui: &mut Ui, i18n: &I18n, v: &MethodsView, k: &KindMethods, target: Target<'_>) {
    let month = match target {
        Target::State(r) => r.month,
        Target::Country => None,
    };
    let text = match (month, v.gradual) {
        (Some(month), _) => i18n.tr_args(
            "methods-when-state",
            &[("month", Arg::String(i18n.tr(&format!("month-{month}"))))],
        ),
        (None, Some((now, next, states))) => i18n.tr_args(
            "methods-gradual",
            &[
                ("now", Arg::Num(now as f64)),
                ("next", Arg::Num(next as f64)),
                ("states", Arg::Num(states as f64)),
            ],
        ),
        (None, None) => i18n.tr("methods-when-january"),
    };
    bf_ui_kit::small(ui, &text);
    if v.weekly_orders && v.can_fix(k) {
        bf_ui_kit::small(ui, &i18n.tr("methods-when-order"));
    }
    if v.first_year {
        bf_ui_kit::small(ui, &i18n.tr("methods-when-first"));
    }
    if v.by_level {
        bf_ui_kit::small(ui, &i18n.tr("methods-when-levels"));
    }
}

/// The methods of `k` in columns; those that do not fit go in further tables below.
pub(super) fn table(ui: &mut Ui, i18n: &I18n, k: &KindMethods) {
    let width = ui.available_width() - space::MD;
    let fit = (((width - NAMES) / COL_MIN).floor() as usize).max(1);
    // Tables of about the same number of columns: never one method alone under five.
    let per = k
        .methods
        .len()
        .div_ceil(k.methods.len().div_ceil(fit).max(1));
    for (t, methods) in k.methods.chunks(per.max(1)).enumerate() {
        if t > 0 {
            bf_ui_kit::gap(ui, space::LG);
        }
        let col = ((width - NAMES) / per as f32).clamp(COL_MIN, COL_MAX);
        band(ui, i18n, k, methods, col);
    }
}

fn words(ui: &mut Ui, text: String, font: egui::FontId, tint: egui::Color32) {
    ui.add(egui::Label::new(RichText::new(text).font(font).color(tint)).wrap());
}

/// One line: its name, then a cell for each method, aligned to the right.
fn line(ui: &mut Ui, name: &str, (n, col): (usize, f32), mut cell: impl FnMut(&mut Ui, usize)) {
    let top = ui.cursor().min;
    let mut height: f32 = 0.0;
    for i in 0..=n {
        let (x, w, align) = if i == 0 {
            (0.0, NAMES, egui::Align::Min)
        } else {
            (NAMES + col * (i - 1) as f32, col, egui::Align::Max)
        };
        let rect = egui::Rect::from_min_size(
            top + egui::vec2(x, 0.0),
            egui::vec2(w - space::SM, ui.available_height()),
        );
        let mut ui = ui.new_child(
            egui::UiBuilder::new()
                .id_salt(("methods-cell", name, i))
                .max_rect(rect)
                .layout(egui::Layout::top_down(align)),
        );
        if i == 0 {
            if !name.is_empty() {
                let font = bf_ui_kit::theme::sans(size::SMALL);
                words(&mut ui, name.to_owned(), font, color::TEXT_MUTED);
            }
        } else {
            cell(&mut ui, i - 1);
        }
        height = height.max(ui.min_rect().height());
    }
    ui.allocate_space(egui::vec2(NAMES + col * n as f32, height));
}

/// `methods` side by side.
fn band(ui: &mut Ui, i18n: &I18n, k: &KindMethods, methods: &[MethodRow], col: f32) {
    use bf_ui_kit::theme::{sans, sans_semibold};
    let dims = (methods.len(), col);
    ui.spacing_mut().item_spacing.y = space::XS;
    line(ui, "", dims, |ui, i| {
        let m = &methods[i];
        let tint = if m.available {
            color::TEXT
        } else {
            color::TEXT_MUTED
        };
        words(ui, method_name(i18n, m), sans_semibold(size::SMALL), tint);
    });
    bf_ui_kit::divider(ui);
    let figure_line = |ui: &mut Ui, name: &str, value: &dyn Fn(&MethodRow) -> Option<String>| {
        line(ui, name, dims, |ui, i| {
            let (text, tint) = match value(&methods[i]) {
                Some(v) => (v, color::TEXT),
                None => ("—".into(), color::TEXT_FAINT),
            };
            let font = bf_ui_kit::figure(ui, sans(size::SMALL));
            words(ui, text, font, tint);
        });
    };
    if k.public {
        figure_line(ui, &i18n.tr("methods-cost"), &|m| {
            Some(money_short(i18n, m.cost_at(k.tfp)))
        });
    } else {
        line(ui, &i18n.tr("methods-profit"), dims, |ui, i| {
            let m = &methods[i];
            let tint = if m.profit < 0.0 {
                color::DANGER
            } else {
                color::TEXT
            };
            let font = bf_ui_kit::figure(ui, sans(size::SMALL));
            words(ui, money_short(i18n, m.profit), font, tint);
        });
    }
    figure_line(ui, &i18n.tr("economy-col-levels"), &|m| {
        (m.levels > 0).then(|| i18n.int(m.levels))
    });
    // What a level uses, makes and employs: the lines of all the methods of the building, so
    // that the tables below keep them in the same place.
    let sections: [(&str, &str, bool, Quantities); 3] = [
        ("methods-inputs", "good", true, |m| pairs(&m.inputs)),
        ("methods-outputs", "good", true, |m| pairs(&m.outputs)),
        ("methods-jobs", "profession", false, |m| {
            m.jobs.iter().map(|(p, n)| (&**p, *n as f64)).collect()
        }),
    ];
    for (title, prefix, grows, of) in sections {
        let mut keys: Vec<&str> = Vec::new();
        for (key, _) in k.methods.iter().flat_map(of) {
            if !keys.contains(&key) {
                keys.push(key);
            }
        }
        if keys.is_empty() {
            continue;
        }
        let scale = if grows { k.tfp } else { 1.0 };
        bf_ui_kit::gap(ui, space::XS);
        bf_ui_kit::caption(ui, &i18n.tr(title));
        for key in keys {
            figure_line(ui, &i18n.tr(&format!("{prefix}-{key}")), &|m| {
                of(m)
                    .into_iter()
                    .find(|(k, q)| *k == key && *q != 0.0)
                    .map(|(_, q)| quantity(i18n, q * scale))
            });
        }
    }
}

/// What a method takes, makes or employs: the key of the text and the amount per level.
type Quantities = fn(&MethodRow) -> Vec<(&str, f64)>;

fn pairs(items: &[(String, f64)]) -> Vec<(&str, f64)> {
    items.iter().map(|(k, q)| (&**k, *q)).collect()
}
