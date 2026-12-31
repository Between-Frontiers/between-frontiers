//! The production methods of a building, by symbols: a strip in its line of the economy window and
//! in the state panel, one symbol each, with how it stands. A click fixes the method for the whole
//! country (`SetMethod`, owner's decisions M1 and M2), or hands a fixed one back; on a method whose
//! technology is not known it opens the research. The card of a symbol says what would change
//! against the method in use, who pays, when the plants switch and what stands in the way; it opens
//! under the pointer, with the keyboard on the symbol, and in place with "see". There, behind "see
//! numbers", the methods stand side by side.

use bf_i18n::{Arg, I18n};
use bf_sim::game::GameCommand;
use bf_sim::order_dates::Dated;
use bf_ui_kit::figures::{Cell, CompareRow, Head, compare};
use bf_ui_kit::methods::{Gate, Sign, card, strip as symbols};
use bf_ui_kit::tokens::{color, size, space};
use bf_ui_kit::{Button, ButtonSize};
use egui::{Id, RichText, Ui};

use crate::keys;
use crate::methods_view::{KindMethods, MethodRow, MethodsView, StateRun};
use crate::text::money_short;
use crate::waiting::{self, Order};

/// Widths of the table: the lines' names, and the least and the most of a method's column.
const NAMES: f32 = 150.0;
const COL_MIN: f32 = 100.0;
const COL_MAX: f32 = 190.0;
/// Room of the word that opens the card in place, after the symbols.
const SEE_W: f32 = 44.0;

/// Whose plants a strip speaks of. A method is fixed for the whole country either way.
#[derive(Clone, Copy, Debug)]
pub enum Target<'a> {
    Country,
    State(&'a StateRun),
}

impl Target<'_> {
    fn region(self) -> Option<u32> {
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
}

/// The card opened in place: one at a time.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Seen {
    kind: u16,
    region: Option<u32>,
    method: u8,
}

fn seen_id() -> Id {
    Id::unique("methods.seen")
}

/// The strip where the government tried to fix a method under a law that refuses it.
type Refused = (u16, Option<u32>);

fn refused_id() -> Id {
    Id::unique("methods.refused")
}

/// Width of the strip of `k`, with the word that opens the card.
pub fn width(k: &KindMethods) -> f32 {
    bf_ui_kit::methods::width(k.methods.len()) + SEE_W
}

/// Height of a strip: that of the country has the number of states under each symbol.
pub fn height(target: Target<'_>) -> f32 {
    bf_ui_kit::methods::height(matches!(target, Target::Country))
}

fn method_name(i18n: &I18n, m: &MethodRow) -> String {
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

/// What a click on `m` does; `None` where there is nothing to choose.
fn act(v: &MethodsView, k: &KindMethods, m: &MethodRow) -> Option<Act> {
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
    set(Some(m.index))
}

/// Remembers a choice the ownership law refuses, to say so under the strip: the command goes to
/// the simulation all the same, and the refusal is its own; unless the order would wait for its
/// day, only to be refused then: `false`, it does not go.
fn sent(ui: &Ui, v: &MethodsView, k: &KindMethods, target: Target<'_>, act: &Act) -> bool {
    let mut goes = true;
    if let Act::Command(GameCommand::SetMethod { method, .. }) = act {
        let refused = method.is_some() && !v.can_fix(k);
        goes = !refused || waiting::counts_from(ui.ctx(), Order::Method).is_none();
        ui.data_mut(|d| {
            if refused {
                d.insert_temp(refused_id(), (k.kind, target.region()));
            } else {
                d.remove_temp::<Refused>(refused_id());
            }
        });
    }
    goes
}

/// The orders on the method of `k` that wait for their day.
fn given(ui: &Ui, k: &KindMethods) -> Vec<Dated> {
    let mut all = waiting::given(ui.ctx(), Order::Method);
    all.retain(|d| matches!(d.command, GameCommand::SetMethod { kind, .. } if kind == k.kind));
    all
}

/// The symbols of `k` and the word that opens the card in place ([`opened`]).
pub fn strip(
    ui: &mut Ui,
    i18n: &I18n,
    v: &MethodsView,
    k: &KindMethods,
    target: Target<'_>,
) -> Option<Act> {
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
            let mut seen = ui.data(|d| d.get_temp::<Seen>(seen_id()));
            let was = seen;
            let here = |method| Seen {
                kind: k.kind,
                region: target.region(),
                method,
            };
            for (m, r) in k.methods.iter().zip(symbols(ui, &signs)) {
                card(&r, |ui| {
                    figures(ui, i18n, v, k, m, target);
                    bf_ui_kit::small(ui, &invitation(i18n, act(v, k, m), k, m));
                });
                if r.clicked() {
                    match act(v, k, m) {
                        Some(a) => {
                            if sent(ui, v, k, target, &a) {
                                out = Some(a);
                            }
                        }
                        // Nothing to choose: the click opens the card.
                        None => seen = Some(here(m.index)),
                    }
                }
            }
            ui.add_space(space::XS);
            let open = seen.is_some_and(|s| s.kind == k.kind && s.region == target.region());
            let word = i18n.tr(if open { "methods-hide" } else { "methods-see" });
            ui.vertical(|ui| {
                ui.add_space(space::SM);
                let see = bf_ui_kit::link(ui, &word)
                    .on_hover_text(bf_ui_kit::tooltip_text(&i18n.tr("methods-see-tip")));
                let id = format!("methods.see.{}.{}", k.key, target.id());
                if see.clicked() || keys::item(ui, 'V', id, &k.key, see.rect) {
                    seen = (!open).then(|| {
                        let first = k.fixed.or_else(|| reference(k, target).map(|m| m.index));
                        here(first.unwrap_or(0))
                    });
                }
            });
            if seen != was {
                ui.data_mut(|d| match seen {
                    Some(s) => {
                        d.insert_temp(seen_id(), s);
                    }
                    None => {
                        d.remove_temp::<Seen>(seen_id());
                    }
                });
            }
        });
    });
    out
}

fn refused(ui: &Ui, v: &MethodsView, k: &KindMethods, target: Target<'_>) -> bool {
    let at = ui.data(|d| d.get_temp::<Refused>(refused_id()));
    at == Some((k.kind, target.region())) && !v.can_fix(k)
}

/// [`opened`] has something to show under the strip.
pub fn is_open(ui: &Ui, v: &MethodsView, k: &KindMethods, target: Target<'_>) -> bool {
    let seen = ui.data(|d| d.get_temp::<Seen>(seen_id()));
    seen.is_some_and(|s| s.kind == k.kind && s.region == target.region())
        || refused(ui, v, k, target)
        || !given(ui, k).is_empty()
}

/// Under a strip: the refusal of the law, and the card where "see" opened it, with the choice in
/// words for the keyboard and the methods side by side.
pub fn opened(
    ui: &mut Ui,
    i18n: &I18n,
    v: &MethodsView,
    k: &KindMethods,
    target: Target<'_>,
) -> Option<Act> {
    if refused(ui, v, k, target) {
        bf_ui_kit::warn(ui, &i18n.tr("methods-fixed-laissez"));
    }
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
    let mut seen = ui.data(|d| d.get_temp::<Seen>(seen_id()))?;
    if seen.kind != k.kind || seen.region != target.region() {
        return None;
    }
    let mut out = None;
    ui.push_id(("methods-open", k.kind, target.region()), |ui| {
        ui.spacing_mut().item_spacing.y = space::XS;
        if k.methods.len() > 1 {
            ui.horizontal_wrapped(|ui| {
                for m in &k.methods {
                    let name = method_name(i18n, m);
                    let b = if seen.method == m.index {
                        Button::primary(&name)
                    } else {
                        Button::ghost(&name)
                    }
                    .size(ButtonSize::Small)
                    .show(ui);
                    let id = format!("methods.show.{}.{}", k.key, m.key);
                    let digit = (m.index + 1).to_string();
                    if b.clicked() || keys::item(ui, 'M', id, &digit, b.rect) {
                        seen.method = m.index;
                    }
                }
            });
            ui.data_mut(|d| d.insert_temp(seen_id(), seen));
        }
        let Some(m) = k.methods.get(usize::from(seen.method)) else {
            return;
        };
        ui.scope(|ui| {
            ui.set_max_width(ui.available_width().min(560.0));
            figures(ui, i18n, v, k, m, target);
        });
        if let Some(a) = act(v, k, m) {
            let label = i18n.tr(match &a {
                Act::Research(_) => "methods-do-research",
                Act::Command(_) if k.fixed != Some(m.index) => "methods-do-fix",
                Act::Command(_) if k.public => "methods-do-release-public",
                Act::Command(_) => "methods-do-release",
            });
            let b = Button::secondary(&label).size(ButtonSize::Small).show(ui);
            let asked = b.clicked() || keys::single(ui, "methods.do", 'D', b.rect);
            if asked && sent(ui, v, k, target, &a) {
                out = Some(a);
            }
        }
        if k.methods.len() > 1 {
            let mut fold = bf_ui_kit::collapse(ui, "methods.numbers", &i18n.tr("methods-numbers"));
            if keys::single(ui, "methods.numbers", 'U', fold.rect) {
                fold.toggle(ui.ctx());
            }
            if fold.open {
                bf_ui_kit::small(ui, &i18n.tr("methods-basis"));
                table(ui, i18n, k);
            }
        }
        bf_ui_kit::gap(ui, space::SM);
    });
    out
}

/// How `m` stands, in one sentence.
fn standing(i18n: &I18n, k: &KindMethods, m: &MethodRow, target: Target<'_>) -> String {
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

/// What a click on the symbol does.
fn invitation(i18n: &I18n, act: Option<Act>, k: &KindMethods, m: &MethodRow) -> String {
    i18n.tr(match act {
        None => "methods-click-see",
        Some(Act::Research(_)) => "methods-click-research",
        Some(_) if k.fixed != Some(m.index) => "methods-click-fix",
        Some(_) if k.public => "methods-click-release-public",
        Some(_) => "methods-click-release",
    })
}

/// "+1.200", "−3,5": the sign on both sides.
fn signed(i18n: &I18n, x: f64, write: impl Fn(&I18n, f64) -> String) -> String {
    let text = write(i18n, x.abs());
    if x < 0.0 {
        format!("−{text}")
    } else {
        format!("+{text}")
    }
}

/// In full from a thousand on: "9.000" and "15,0 mil" on one line do not compare.
fn quantity(i18n: &I18n, q: f64) -> String {
    if q.abs() >= 1000.0 {
        i18n.int(q.round() as i64)
    } else {
        i18n.compact_short(q)
    }
}

/// A line of the card: its name, the change by level and in all, and whether more is better.
struct Change {
    label: String,
    level: f64,
    total: f64,
    money: bool,
    better: Option<bool>,
}

/// What `m` would change against the method in use: by level, and over every level that runs
/// another one.
fn changes(i18n: &I18n, k: &KindMethods, m: &MethodRow, target: Target<'_>) -> Vec<Change> {
    let Some(now) = reference(k, target) else {
        return Vec::new();
    };
    let (tfp, runs): (f64, Vec<&StateRun>) = match target {
        Target::Country => (k.tfp, k.runs.iter().collect()),
        Target::State(r) => (r.tfp, vec![r]),
    };
    // `amount` of a method in a plant of that productivity, a level and a year.
    let change = |amount: &dyn Fn(&MethodRow, f64) -> f64| -> (f64, f64) {
        let all = runs.iter().filter_map(|r| {
            let runs = k.methods.get(usize::from(r.method))?;
            Some((amount(m, r.tfp) - amount(runs, r.tfp)) * r.levels as f64)
        });
        (amount(m, tfp) - amount(now, tfp), all.sum())
    };
    let mut out = Vec::new();
    let mut add = |label: String, (level, total): (f64, f64), money, more: Option<bool>| {
        // What does not change is left out.
        if level.abs() > 1e-6 || total.abs() > 1e-6 {
            let sign = if level == 0.0 { total } else { level };
            out.push(Change {
                label,
                level,
                total,
                money,
                better: more.map(|up| (sign > 0.0) == up),
            });
        }
    };
    if k.public {
        let cost = change(&|m, tfp| m.cost_at(tfp));
        add(i18n.tr("methods-cost"), cost, true, Some(false));
    } else {
        let profit = change(&|m, tfp| m.profit_at(tfp));
        add(i18n.tr("methods-profit"), profit, true, Some(true));
    }
    type Goods = fn(&MethodRow) -> &[(String, f64)];
    let sides: [(&str, Goods); 2] = [
        ("methods-makes-good", |m| &m.outputs),
        ("methods-uses-good", |m| &m.inputs),
    ];
    for (text, of) in sides {
        let mut goods: Vec<&str> = Vec::new();
        for (g, _) in k.methods.iter().flat_map(of) {
            if !goods.contains(&&**g) {
                goods.push(g);
            }
        }
        for good in goods {
            let amount = |m: &MethodRow, tfp: f64| {
                let found = of(m).iter().find(|(g, _)| g == good);
                found.map_or(0.0, |(_, q)| q * tfp)
            };
            let name = Arg::String(i18n.tr(&format!("good-{good}")));
            add(
                i18n.tr_args(text, &[("good", name)]),
                change(&amount),
                false,
                None,
            );
        }
    }
    let hands = change(&|m, _| m.jobs.iter().map(|(_, n)| *n as f64).sum());
    add(i18n.tr("methods-hands"), hands, false, None);
    out
}

/// The card of `m`: how it stands, what it would change, who picks and pays, and when.
fn figures(
    ui: &mut Ui,
    i18n: &I18n,
    v: &MethodsView,
    k: &KindMethods,
    m: &MethodRow,
    target: Target<'_>,
) {
    words(
        ui,
        method_name(i18n, m),
        bf_ui_kit::theme::sans_semibold(size::BODY),
        color::TEXT,
    );
    bf_ui_kit::small(ui, &standing(i18n, k, m, target));
    // What stands in the way.
    if m.available && !m.missing.is_empty() {
        let short: Vec<String> = m
            .missing
            .iter()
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
    // What it is, or what it would change.
    let now = reference(k, target);
    if now.is_some_and(|n| n.index == m.index) {
        level(ui, i18n, k, m, target);
    } else if let Some(n) = now {
        let name = Arg::String(method_name(i18n, n));
        bf_ui_kit::small(ui, &i18n.tr_args("methods-against", &[("method", name)]));
        against(ui, i18n, &changes(i18n, k, m, target));
    }
    if k.methods.len() < 2 {
        bf_ui_kit::small(ui, &i18n.tr("methods-single"));
    }
    who(ui, i18n, v, k, m);
    if k.methods.len() > 1 {
        when(ui, i18n, v, k, target);
    }
}

/// The method in use, a level and a year: what it earns or costs, makes, uses and employs.
fn level(ui: &mut Ui, i18n: &I18n, k: &KindMethods, m: &MethodRow, target: Target<'_>) {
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

/// The changes in columns: a level, and all of them.
fn against(ui: &mut Ui, i18n: &I18n, changes: &[Change]) {
    if changes.is_empty() {
        bf_ui_kit::small(ui, &i18n.tr("methods-same"));
        return;
    }
    let write = |c: &Change, x: f64| {
        if x == 0.0 {
            return "0".to_owned();
        }
        signed(i18n, x, if c.money { money_short } else { quantity })
    };
    let texts: Vec<[String; 2]> = changes
        .iter()
        .map(|c| [write(c, c.level), write(c, c.total)])
        .collect();
    let cells: Vec<[Cell<'_>; 2]> = changes
        .iter()
        .zip(&texts)
        .map(|(c, t)| {
            [0, 1].map(|n| Cell {
                text: &t[n],
                good: c.better,
            })
        })
        .collect();
    let rows: Vec<CompareRow<'_>> = changes
        .iter()
        .zip(&cells)
        .map(|(c, cells)| CompareRow {
            label: &c.label,
            cells,
            seal: None,
            asked: None,
            needs: None,
            picked: false,
            tip: "",
        })
        .collect();
    let (one, all) = (i18n.tr("methods-by-level"), i18n.tr("methods-in-all"));
    compare(ui, &[Head::from(&*one), Head::from(&*all)], &rows, false);
}

/// Who picks the method and who pays, and what the government may do about it.
fn who(ui: &mut Ui, i18n: &I18n, v: &MethodsView, k: &KindMethods, m: &MethodRow) {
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
fn when(ui: &mut Ui, i18n: &I18n, v: &MethodsView, k: &KindMethods, target: Target<'_>) {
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
fn table(ui: &mut Ui, i18n: &I18n, k: &KindMethods) {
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
