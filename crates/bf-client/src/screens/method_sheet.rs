//! The page of a production method, in the economy window: whether the switch pays, before it is
//! ordered. At the top the answer and what solves what is in the way; then the goods it uses and
//! makes, what runs short and what gets dearer, state by state where the good is local; who loses
//! by it; and at the foot the owners' profit a year ahead, with the account behind it. The reading
//! is the simulation's (`method_ahead_view`); the card of a symbol ([`brief`]) shows its short form.

use bf_i18n::{Arg, I18n};
use bf_ui_kit::ahead::{Line, Words, table};
use bf_ui_kit::tokens::space;
use bf_ui_kit::{Button, ButtonSize, TitlePath};
use egui::{Align, Layout, Ui};

use super::methods::{self, Act, Target};
use crate::keys::{self, id};
use crate::method_ahead_view::{self as ahead, AheadView, Ask, Figure, GoodLine, Move, Place};
use crate::methods_view::{KindMethods, MethodRow, MethodsView};
use crate::text::{money_short, share_text};
use crate::works_view::WorksView;
use crate::world::World;

/// Height of the foot, and of each line of the account it opens on.
const FOOT: f32 = 62.0;
const ACCOUNT_LINE: f32 = 20.0;
const ACCOUNT: usize = 4;
/// States shown under a good, the worst first.
const STATES: usize = 8;
/// Losers shown before the rest are gathered.
const LOSERS: usize = 3;
/// Goods on the card of a symbol.
const BRIEF: usize = 3;
/// A profit that moves less than this share of itself stays about the same.
const SAME: f64 = 0.05;

/// The page open: the change it is about, and what the player opened on it.
#[derive(Clone, Debug)]
pub struct Sheet {
    pub ask: Ask,
    /// The good opened on its states; `None` until the player opens or closes one, while the
    /// first to run short shows its own.
    open: Option<Option<String>>,
    all_losers: bool,
    account: bool,
}

impl Sheet {
    pub fn new(ask: Ask) -> Self {
        Self {
            ask,
            open: None,
            all_losers: false,
            account: false,
        }
    }
}

/// What the player did on the page.
#[derive(Default)]
pub struct Shown {
    pub act: Option<Act>,
    /// Back to the buildings.
    pub back: bool,
}

/// What the whole page reads.
pub struct Read<'a> {
    pub i18n: &'a I18n,
    pub world: Option<&'a World>,
    pub methods: &'a MethodsView,
    pub works: Option<&'a WorksView>,
}

fn good_name(i18n: &I18n, good: &str) -> String {
    i18n.tr(&format!("good-{good}"))
}

fn building_name(i18n: &I18n, key: &str) -> String {
    i18n.tr(&format!("building-{key}"))
}

fn text(i18n: &I18n, key: &str, args: &[(&'static str, String)]) -> String {
    let args: Vec<(&str, Arg<'_>)> = (args.iter())
        .map(|(k, v)| (*k, Arg::String(v.clone())))
        .collect();
    i18n.tr_args(key, &args)
}

/// The way back to the buildings, in the place of the window's title.
pub fn path(ui: &mut Ui, r: &Read<'_>, sheet: &Sheet, room: f32) -> bool {
    let Some(k) = r.methods.kind(sheet.ask.kind) else {
        return true;
    };
    let up = [
        r.i18n.tr("economy-tab-buildings"),
        building_name(r.i18n, &k.key),
    ];
    let here = (k.methods.get(usize::from(sheet.ask.method)))
        .map_or_else(String::new, |m| methods::method_name(r.i18n, m));
    let path = TitlePath {
        up: &[&up[0], &up[1]],
        here: &here,
        tip: &keys::tip(ui.ctx(), &r.i18n.tr("ahead-back"), id::BACK),
    }
    .show(ui, room);
    let key = (path.nearest).is_some_and(|at| keys::single(ui, "ahead.back", 'B', at));
    path.pressed.is_some() || key
}

/// The page, under the window's title.
pub fn show(ui: &mut Ui, r: &Read<'_>, sheet: &mut Sheet) -> Shown {
    let mut out = Shown::default();
    let i18n = r.i18n;
    let kind = r.methods.kind(sheet.ask.kind);
    let Some((k, m)) = kind.and_then(|k| Some((k, k.methods.get(usize::from(sheet.ask.method))?)))
    else {
        out.back = true;
        return out;
    };
    let run = sheet.ask.region.and_then(|region| k.run_in(region));
    if sheet.ask.region.is_some() && run.is_none() {
        // The state closed its plants.
        out.back = true;
        return out;
    }
    let target = run.map_or(Target::Country, Target::State);
    ui.spacing_mut().item_spacing.y = space::XS;
    if k.methods.len() > 1 {
        choices(ui, i18n, k, sheet);
    }
    methods::given_rows(ui, i18n, k, target);
    let read = ahead::given(ui.ctx(), sheet.ask);
    let reading = read.as_deref();
    answer(ui, r, k, m, target, reading, &mut out);
    bf_ui_kit::divider(ui);
    let account = sheet.account && !k.public && reading.is_some();
    let foot = match (k.public, account) {
        (true, _) => ACCOUNT_LINE,
        (false, false) => FOOT,
        (false, true) => FOOT + ACCOUNT as f32 * ACCOUNT_LINE,
    };
    let room = (ui.available_height() - foot - 2.0 * space::MD).max(80.0);
    egui::ScrollArea::vertical()
        .id_salt(("method-ahead", sheet.ask.kind, sheet.ask.method))
        .auto_shrink([false, false])
        .max_height(room)
        .show(ui, |ui| {
            super::scroll_keys(ui);
            ui.spacing_mut().item_spacing.y = space::XS;
            if let Some(a) = reading {
                goods(ui, r, sheet, a);
                losers(ui, i18n, sheet, a);
            }
            bf_ui_kit::gap(ui, space::SM);
            bf_ui_kit::heading(ui, &i18n.tr("ahead-how"));
            hands(ui, i18n, k, m, target);
            methods::level(ui, i18n, k, m, target);
            methods::who(ui, i18n, r.methods, k, m);
            if k.methods.len() < 2 {
                bf_ui_kit::small(ui, &i18n.tr("methods-single"));
            } else {
                methods::when(ui, i18n, r.methods, target);
                let title = i18n.tr("methods-numbers");
                let mut fold = bf_ui_kit::collapse(ui, "methods.numbers", &title);
                if keys::single(ui, "methods.numbers", 'U', fold.rect) {
                    fold.toggle(ui.ctx());
                }
                if fold.open {
                    bf_ui_kit::small(ui, &i18n.tr("methods-basis"));
                    methods::table(ui, i18n, k);
                }
            }
        });
    bf_ui_kit::divider(ui);
    if !k.public
        && let Some(a) = reading.filter(|a| a.levels > 0)
    {
        profit(ui, i18n, k, m, target, a, sheet);
    }
    bf_ui_kit::small(ui, &i18n.tr("ahead-left-out"));
    out
}

/// The methods of the building, to go from one page to the other.
fn choices(ui: &mut Ui, i18n: &I18n, k: &KindMethods, sheet: &mut Sheet) {
    ui.horizontal_wrapped(|ui| {
        for m in &k.methods {
            let name = methods::method_name(i18n, m);
            let b = match sheet.ask.method == m.index {
                true => Button::primary(&name),
                false => Button::ghost(&name),
            }
            .size(ButtonSize::Small)
            .show(ui);
            let id = format!("methods.show.{}.{}", k.key, m.key);
            let digit = (m.index + 1).to_string();
            if b.clicked() || keys::item(ui, 'M', id, &digit, b.rect) {
                sheet.ask.method = m.index;
                sheet.open = None;
            }
        }
    });
}

/// Whether the switch pays, in one line.
struct Verdict {
    text: String,
    bad: bool,
}

/// Where a good runs short, or gets much dearer.
fn trouble(i18n: &I18n, g: &GoodLine, short: bool, states: usize) -> String {
    let good = good_name(i18n, &g.good);
    let n = if short { g.runs_short() } else { g.dear() };
    let key = match (short, g.local) {
        (true, true) => "ahead-short-states",
        (true, false) => "ahead-short-country",
        (false, true) => "ahead-dear-states",
        (false, false) => "ahead-dear-country",
    };
    let of = [
        ("good", good),
        ("n", n.to_string()),
        ("states", states.to_string()),
    ];
    text(i18n, key, &of)
}

fn verdict(i18n: &I18n, k: &KindMethods, a: &AheadView) -> Verdict {
    if a.levels == 0 {
        let key = if k.levels == 0 {
            "ahead-none-built"
        } else {
            "ahead-in-use"
        };
        return Verdict {
            text: i18n.tr(key),
            bad: false,
        };
    }
    let change = a.profit.change();
    let same = change.abs() <= a.profit.still.abs() * SAME;
    let mut parts = Vec::new();
    if !k.public {
        let owners = methods::signed(i18n, change, money_short);
        parts.push(match (same, change > 0.0) {
            (true, _) => i18n.tr("ahead-owners-same"),
            (false, true) => text(i18n, "ahead-owners-gain", &[("money", owners)]),
            (false, false) => text(i18n, "ahead-owners-lose", &[("money", owners)]),
        });
    }
    let short = a.short();
    match (short, a.dear()) {
        (Some(g), _) => parts.push(trouble(i18n, g, true, a.states)),
        (None, Some(g)) => parts.push(trouble(i18n, g, false, a.states)),
        (None, None) => parts.push(i18n.tr("ahead-no-shortage")),
    }
    let others = a.lost_elsewhere();
    if others < 0.0 {
        let money = methods::signed(i18n, others, money_short);
        parts.push(text(i18n, "ahead-others-lose", &[("money", money)]));
    }
    Verdict {
        text: parts.join(" · "),
        bad: short.is_some() || (!k.public && !same && change < 0.0),
    }
}

/// The answer, and beside it what solves what is in the way.
fn answer(
    ui: &mut Ui,
    r: &Read<'_>,
    k: &KindMethods,
    m: &MethodRow,
    target: Target<'_>,
    a: Option<&AheadView>,
    out: &mut Shown,
) {
    let i18n = r.i18n;
    // What makes the good that runs short, where the state may order it.
    let maker = a.and_then(AheadView::short).and_then(|g| {
        let offered = |kind: &&u16| r.works.is_some_and(|w| w.offers(**kind).is_some());
        let kind = *g.makers.iter().find(offered)?;
        let all = r.works.into_iter();
        let mut all = all.flat_map(|w| w.buildable.iter().chain(w.factories.iter()));
        let key = &all.find(|b| b.kind == kind)?.building;
        Some((kind, building_name(i18n, key)))
    });
    let bad = a.is_some_and(|a| verdict(i18n, k, a).bad);
    ui.horizontal_top(|ui| {
        let room = (ui.available_width() * 0.32).clamp(180.0, 300.0);
        ui.vertical(|ui| {
            ui.set_width(ui.available_width() - room - space::LG);
            match a {
                Some(a) => {
                    let v = verdict(i18n, k, a);
                    if v.bad {
                        bf_ui_kit::warn(ui, &v.text);
                    } else {
                        bf_ui_kit::body(ui, &v.text);
                    }
                }
                None => {
                    bf_ui_kit::muted(ui, &i18n.tr("ahead-reading"));
                }
            }
            bf_ui_kit::small(ui, &methods::standing(i18n, k, m, target));
        });
        ui.with_layout(Layout::top_down(Align::Max), |ui| {
            if let Some((kind, name)) = &maker {
                let label = text(i18n, "ahead-build", &[("building", name.clone())]);
                let b = Button::primary(&label).size(ButtonSize::Small).show(ui);
                if b.clicked() || keys::single(ui, "ahead.build", 'C', b.rect) {
                    out.act = Some(Act::Build(*kind));
                }
            }
            let Some(act) = methods::act(r.methods, k, m) else {
                return;
            };
            let label = i18n.tr(methods::act_key(&act, k, m));
            let b = match (&act, bad || maker.is_some()) {
                (_, true) => Button::ghost(&label),
                (_, false) => Button::primary(&label),
            }
            .size(ButtonSize::Small)
            .show(ui);
            if b.clicked() || keys::single(ui, "methods.do", 'D', b.rect) {
                out.act = Some(act);
            }
        });
    });
}

fn price_word(i18n: &I18n, price: Figure) -> String {
    i18n.tr(match Move::of(price) {
        Move::FallsMuch => "ahead-falls-much",
        Move::Falls => "ahead-falls",
        Move::Same => "ahead-same",
        Move::Rises => "ahead-rises",
        Move::RisesMuch => "ahead-rises-much",
        Move::Doubles => "ahead-doubles",
    })
}

fn price(i18n: &I18n, price: Figure) -> Words {
    let of = [
        ("still", share_text(i18n, price.still, 0)),
        ("then", share_text(i18n, price.then, 0)),
    ];
    Words::new(price_word(i18n, price), text(i18n, "ahead-price", &of))
}

/// "sobra 1.200", "falta 300", "em equilíbrio".
fn left(i18n: &I18n, x: f64, short: bool) -> String {
    let amount = [("n", methods::quantity(i18n, x.abs()))];
    match (short, x > 0.0) {
        (true, _) => text(i18n, "ahead-missing", &amount),
        (false, true) => text(i18n, "ahead-spare", &amount),
        (false, false) => i18n.tr("ahead-even"),
    }
}

/// What is left over or missing in `p`, then and today.
fn standing(i18n: &I18n, p: &Place) -> Words {
    const FULL: f64 = 0.95;
    let then = left(i18n, p.left.then, p.short());
    let still = left(i18n, p.left.still, p.met.still < FULL);
    Words::new(
        text(i18n, "ahead-then", &[("left", then)]),
        text(i18n, "ahead-without", &[("left", still)]),
    )
    .alarm(p.runs_short())
}

/// How much more or less of a good the plants that change take or make.
fn moved(i18n: &I18n, g: &GoodLine) -> String {
    let part = |x: f64, more: &str, less: &str| {
        let n = methods::quantity(i18n, x.abs());
        (x.abs() > 1e-6).then(|| text(i18n, if x > 0.0 { more } else { less }, &[("n", n)]))
    };
    let used = part(g.used, "ahead-uses-more", "ahead-uses-less");
    let made = part(g.made, "ahead-makes-more", "ahead-makes-less");
    let parts: Vec<String> = [made, used].into_iter().flatten().collect();
    parts.join(" · ")
}

fn goods(ui: &mut Ui, r: &Read<'_>, sheet: &mut Sheet, a: &AheadView) {
    let i18n = r.i18n;
    if a.goods.is_empty() {
        return;
    }
    let open = match &sheet.open {
        Some(o) => o.clone(),
        None => (a.short().filter(|g| g.local)).map(|g| g.good.clone()),
    };
    let mut lines = Vec::new();
    // By line, the good it opens.
    let mut opens: Vec<Option<&str>> = Vec::new();
    for g in &a.goods {
        let worst = g.worst();
        let state = |p: &Place| {
            p.state
                .map(|s| super::works::state_name(i18n, r.world, s))
                .unwrap_or_default()
        };
        let place = if !g.local {
            standing(i18n, &worst)
        } else {
            let at = [("state", state(&worst))];
            let already = g.places.iter().filter(|p| p.short()).count();
            let of = [
                ("n", g.runs_short().max(already).to_string()),
                ("states", a.states.to_string()),
            ];
            match (g.runs_short(), already) {
                (0, 0) => Words::new(i18n.tr("ahead-no-lack"), text(i18n, "ahead-dearest", &at)),
                (0, _) => Words::new(
                    text(i18n, "ahead-lacked", &of),
                    text(i18n, "ahead-dearest", &at),
                ),
                _ => Words::new(
                    text(i18n, "ahead-lacks", &of),
                    text(i18n, "ahead-worst", &at),
                )
                .alarm(true),
            }
        };
        let is_open = open.as_deref() == Some(g.good.as_str());
        lines.push(Line {
            cells: [
                Words::new(good_name(i18n, &g.good), moved(i18n, g)),
                place,
                price(i18n, worst.price),
            ],
            open: g.local.then_some(is_open),
            part: false,
        });
        opens.push(g.local.then_some(&g.good));
        if !g.local || !is_open {
            continue;
        }
        for p in g.places.iter().take(STATES) {
            lines.push(Line {
                cells: [
                    Words::new(state(p), String::new()),
                    standing(i18n, p),
                    price(i18n, p.price),
                ],
                open: None,
                part: true,
            });
            opens.push(None);
        }
        let more = g.places.len().saturating_sub(STATES);
        if more > 0 {
            let words = i18n.tr_args("ahead-more-states", &[("n", Arg::Num(more as f64))]);
            lines.push(Line {
                cells: [
                    Words::new(String::new(), words),
                    Words::default(),
                    Words::default(),
                ],
                open: None,
                part: true,
            });
            opens.push(None);
        }
    }
    let heads = ["ahead-col-good", "ahead-col-left", "ahead-col-price"].map(|k| i18n.tr(k));
    let heads = [&*heads[0], &*heads[1], &*heads[2]];
    let shown = table(ui, heads, &lines);
    let mut n = 0;
    for (row, good) in shown.iter().zip(&opens) {
        let Some(good) = good else {
            continue;
        };
        n += 1;
        let id = format!("ahead.good.{good}");
        if row.clicked() || keys::item(ui, 'G', id, &n.to_string(), row.rect) {
            let close = open.as_deref() == Some(*good);
            sheet.open = Some((!close).then(|| (*good).to_owned()));
        }
    }
}

fn losers(ui: &mut Ui, i18n: &I18n, sheet: &mut Sheet, a: &AheadView) {
    if a.losers.is_empty() {
        return;
    }
    bf_ui_kit::gap(ui, space::SM);
    bf_ui_kit::heading(ui, &i18n.tr("ahead-losers"));
    let line = |name: String, value: f64, made: Figure, open: Option<bool>| {
        let output = match made.share().abs() < 0.005 {
            true => i18n.tr("ahead-output-same"),
            false => {
                let share = methods::signed(i18n, made.share(), |i, x| share_text(i, x, 0));
                text(i18n, "ahead-output", &[("share", share)])
            }
        };
        let money = methods::signed(i18n, value, money_short);
        Line {
            cells: [
                Words::new(name, String::new()),
                Words::new(text(i18n, "ahead-about", &[("n", money)]), String::new()).alarm(true),
                Words::new(output, String::new()),
            ],
            open,
            part: false,
        }
    };
    let gathered = a.losers.len() > LOSERS + 1;
    let shown = match gathered && !sheet.all_losers {
        true => LOSERS,
        false => a.losers.len(),
    };
    let mut lines: Vec<Line> = (a.losers.iter().take(shown))
        .map(|l| {
            let name = building_name(i18n, &l.key);
            line(name, l.value.change(), l.made, None)
        })
        .collect();
    if gathered {
        let rest = &a.losers[LOSERS..];
        let sum = |f: &dyn Fn(&ahead::Loser) -> f64| rest.iter().map(f).sum::<f64>();
        let made = Figure {
            still: sum(&|l| l.made.still),
            then: sum(&|l| l.made.then),
        };
        let name = match sheet.all_losers {
            true => i18n.tr("ahead-losers-fold"),
            false => i18n.tr_args("ahead-losers-more", &[("n", Arg::Num(rest.len() as f64))]),
        };
        lines.push(line(
            name,
            sum(&|l| l.value.change()),
            made,
            Some(sheet.all_losers),
        ));
        if sheet.all_losers {
            // The way back alone: its sum is in the lines above.
            let last = lines.last_mut().expect("just pushed");
            last.cells[1] = Words::default();
            last.cells[2] = Words::default();
        }
    }
    let heads = ["ahead-col-sector", "ahead-col-loss", "ahead-col-output"].map(|k| i18n.tr(k));
    let drawn = table(ui, [&*heads[0], &*heads[1], &*heads[2]], &lines);
    if gathered && let Some(last) = drawn.last() {
        if last.clicked() || keys::single(ui, "ahead.losers", 'O', last.rect) {
            sheet.all_losers = !sheet.all_losers;
        }
    }
}

/// Jobs the switch opens or closes.
fn hands(ui: &mut Ui, i18n: &I18n, k: &KindMethods, m: &MethodRow, target: Target<'_>) {
    let hands = |m: &MethodRow| m.jobs.iter().map(|(_, n)| *n as f64).sum::<f64>();
    let change: f64 = (k.runs.iter())
        .filter(|r| target.region().is_none_or(|x| x == r.region))
        .filter_map(|r| {
            let now = k.methods.get(usize::from(r.method))?;
            Some((hands(m) - hands(now)) * r.levels as f64)
        })
        .sum();
    if change != 0.0 {
        let n = methods::signed(i18n, change, methods::quantity);
        bf_ui_kit::small(ui, &text(i18n, "ahead-hands", &[("n", n)]));
    }
}

/// The owners' profit a year ahead, beside what it would be at today's prices, and the account.
fn profit(
    ui: &mut Ui,
    i18n: &I18n,
    k: &KindMethods,
    m: &MethodRow,
    target: Target<'_>,
    a: &AheadView,
    sheet: &mut Sheet,
) {
    let today: f64 = (k.runs.iter())
        .filter(|r| target.region().is_none_or(|x| x == r.region))
        .filter_map(|r| {
            let now = k.methods.get(usize::from(r.method))?;
            Some((m.profit_at(r.tfp) - now.profit_at(r.tfp)) * r.levels as f64)
        })
        .sum();
    let money = |x: f64| methods::signed(i18n, x, money_short);
    ui.horizontal(|ui| {
        bf_ui_kit::small(ui, &i18n.tr("ahead-profit"));
        let about = text(i18n, "ahead-about", &[("n", money(a.profit.change()))]);
        bf_ui_kit::title_beside(ui, &about);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let word = i18n.tr(match sheet.account {
                true => "ahead-account-hide",
                false => "ahead-account",
            });
            let link = bf_ui_kit::link(ui, &word);
            if link.clicked() || keys::single(ui, "ahead.account", 'V', link.rect) {
                sheet.account = !sheet.account;
            }
            let at = text(i18n, "ahead-profit-today", &[("money", money(today))]);
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                bf_ui_kit::small_in(ui, &at, 1);
            });
        });
    });
    if !sheet.account {
        return;
    }
    let lines: [(&str, Figure); ACCOUNT] = [
        ("ahead-account-made", a.made),
        ("ahead-account-lost", a.lost),
        ("ahead-account-value", a.value),
        ("ahead-account-profit", a.profit),
    ];
    for (key, f) in lines {
        let of = [
            ("still", money_short(i18n, f.still)),
            ("then", money_short(i18n, f.then)),
        ];
        let figure = text(i18n, "ahead-account-line", &of);
        bf_ui_kit::stat_row(ui, &i18n.tr(key), &figure);
    }
}

/// The short form, for the card of a symbol: the answer and the goods that move most.
pub fn brief(ui: &mut Ui, i18n: &I18n, k: &KindMethods, ask: Ask) {
    let Some(a) = ahead::given(ui.ctx(), ask) else {
        bf_ui_kit::small(ui, &i18n.tr("ahead-reading"));
        return;
    };
    let v = verdict(i18n, k, &a);
    if v.bad {
        bf_ui_kit::warn(ui, &v.text);
    } else {
        bf_ui_kit::small(ui, &v.text);
    }
    if a.levels == 0 {
        return;
    }
    for g in a.goods.iter().take(BRIEF) {
        let price = g.worst().price;
        let of = [
            ("word", price_word(i18n, price)),
            ("still", share_text(i18n, price.still, 0)),
            ("then", share_text(i18n, price.then, 0)),
        ];
        let line = text(i18n, "ahead-brief", &of);
        bf_ui_kit::stat_row(ui, &good_name(i18n, &g.good), &line);
    }
}
