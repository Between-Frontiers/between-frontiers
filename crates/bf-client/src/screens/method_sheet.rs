//! The page of a production method, in the economy window: what the switch leaves short, before it
//! is ordered. At the top the answer and what solves what is in the way; then the goods it uses and
//! makes, what runs short and what gets dearer, state by state where the good is local; and at the
//! foot the owners' profit at today's prices. The reading is the simulation's
//! (`method_ahead_view`); the card of a symbol ([`brief`]) shows its short form.
//!
//! The page does not foretell the profit nor who else loses: against the world run a year on, the
//! sign was right in six switches of eleven (`tests/method_ahead.rs`).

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

/// Height of the foot, and of that of a public service, which has no owners' profit.
const FOOT: f32 = 62.0;
const PUBLIC_FOOT: f32 = 20.0;
/// States shown under a good, the worst first.
const STATES: usize = 8;
/// Goods on the card of a symbol.
const BRIEF: usize = 3;
/// The page open: the change it is about, and what the player opened on it.
#[derive(Clone, Debug)]
pub struct Sheet {
    pub ask: Ask,
    /// The good opened on its states; `None` until the player opens or closes one, while the
    /// first to run short shows its own.
    open: Option<Option<String>>,
}

impl Sheet {
    pub fn new(ask: Ask) -> Self {
        Self { ask, open: None }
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
    let foot = if k.public { PUBLIC_FOOT } else { FOOT };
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
            }
            bf_ui_kit::gap(ui, space::SM);
            bf_ui_kit::heading(ui, &i18n.tr("ahead-how"));
            if let Some(a) = reading {
                hands(ui, i18n, k, m, a);
            }
            methods::level(ui, i18n, k, m, target);
            methods::who(ui, i18n, r.methods, k, m);
            if k.methods.len() < 2 {
                bf_ui_kit::small(ui, &i18n.tr("methods-single"));
            } else {
                methods::when(ui, i18n, r.methods, k, target);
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
    if let Some(a) = reading.filter(|a| !k.public && a.levels > 0) {
        profit(ui, i18n, k, m, a);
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

/// What the switch leaves short or makes dearer, in one line.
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
        let key = match a.own {
            _ if k.levels == 0 => "ahead-none-built",
            None => "ahead-in-use",
            Some(0) => "ahead-none-own",
            Some(_) => "methods-own-done",
        };
        return Verdict {
            text: i18n.tr(key),
            bad: false,
        };
    }
    let short = a.short();
    Verdict {
        text: match (short, a.dear()) {
            (Some(g), _) => trouble(i18n, g, true, a.states),
            (None, Some(g)) => trouble(i18n, g, false, a.states),
            (None, None) => i18n.tr("ahead-no-shortage"),
        },
        bad: short.is_some(),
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

/// Jobs the switch opens or closes.
fn hands(ui: &mut Ui, i18n: &I18n, k: &KindMethods, m: &MethodRow, a: &AheadView) {
    let hands = |m: &MethodRow| m.jobs.iter().map(|(_, n)| *n as f64).sum::<f64>();
    let change: f64 = (a.moves.iter())
        .filter_map(|&(_, from, levels)| {
            let now = k.methods.get(usize::from(from))?;
            Some((hands(m) - hands(now)) * levels as f64)
        })
        .sum();
    if change != 0.0 {
        let n = methods::signed(i18n, change, methods::quantity);
        bf_ui_kit::small(ui, &text(i18n, "ahead-hands", &[("n", n)]));
    }
}

/// What the switch would earn the owners at the prices of today: the market answers it, and by how
/// much is not foretold.
fn profit(ui: &mut Ui, i18n: &I18n, k: &KindMethods, m: &MethodRow, a: &AheadView) {
    let today: f64 = (a.moves.iter())
        .filter_map(|&(region, from, levels)| {
            let now = k.methods.get(usize::from(from))?;
            let tfp = k.run_in(region)?.tfp;
            Some((m.profit_at(tfp) - now.profit_at(tfp)) * levels as f64)
        })
        .sum();
    ui.horizontal(|ui| {
        bf_ui_kit::small(ui, &i18n.tr("ahead-profit"));
        let money = methods::signed(i18n, today, money_short);
        bf_ui_kit::title_beside(ui, &money);
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            bf_ui_kit::small_in(ui, &i18n.tr("ahead-profit-note"), 1);
        });
    });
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
