//! The power lines in Government → Works (`lines_view`, switch `power_lines`): those going up, each
//! with how far it is, and those that would bring power to a state that lacks it, against a power
//! plant built there. Design rules: A2 for the progress, A10 for the lines against the plant, B1 to
//! B3 for the words, C4 for the length of the list.

use bf_i18n::{Arg, I18n};
use bf_sim::game::GameCommand;
use bf_ui_kit::figures::{self, Cell, CompareRow, Head, NONE};
use bf_ui_kit::tokens::space;
use bf_ui_kit::{Button, ButtonSize};
use egui::Ui;

use super::government::TabContext;
use super::works::{ready, share, state_name};
use crate::keys;
use crate::lines_view::{Border, LineOffer, LineRow, LinesView, Nothing};
use crate::text::money;

/// Lines offered before the rest is folded.
const FIRST: usize = 6;

/// What the section keeps between frames.
#[derive(Clone, Debug, Default)]
pub struct LinesUi {
    /// The line picked to build.
    picked: Option<Border>,
    /// A cancellation waiting for its second click.
    cancel: Option<Border>,
    /// The line the map sent here, to bring into view once.
    find: Option<Border>,
    /// "See on the map" was pressed for the line between these states.
    pub show: Option<[u16; 2]>,
}

impl LinesUi {
    /// Opens the section at a line chosen on the map.
    pub fn open_at(&mut self, border: Border) {
        self.picked = Some(border);
        self.find = Some(border);
    }

    /// Scrolls to the line the map sent here when `rect` is its.
    fn found(&mut self, ui: &Ui, border: Border, rect: egui::Rect) {
        if self.find == Some(border) {
            ui.scroll_to_rect(rect, Some(egui::Align::Center));
            self.find = None;
        }
    }
}

/// The one way to give up a line, here and on the map: asked twice. True at the second click.
pub(super) fn cancel(
    ui: &mut Ui,
    i18n: &I18n,
    waiting: &mut Option<Border>,
    border: Border,
    n: &str,
) -> bool {
    let label = i18n.tr("lines-cancel");
    if *waiting != Some(border) {
        let b = Button::ghost(&label).size(ButtonSize::Small).show(ui);
        if b.clicked() || keys::item(ui, 'X', format!("works.lines.cancel.{n}"), n, b.rect) {
            *waiting = Some(border);
        }
        return false;
    }
    let mut sure = false;
    ui.horizontal_wrapped(|ui| {
        bf_ui_kit::warn(ui, &i18n.tr("works-cancel-explain"));
        let yes = Button::danger(&label).size(ButtonSize::Small).show(ui);
        sure = yes.clicked() || keys::single(ui, "works.lines.cancel.yes", 'Y', yes.rect);
        let no = Button::ghost(&i18n.tr("works-keep"))
            .size(ButtonSize::Small)
            .show(ui);
        if sure || no.clicked() || keys::single(ui, "works.lines.cancel.no", 'N', no.rect) {
            *waiting = None;
        }
    });
    sure
}

fn arg(s: String) -> Arg<'static> {
    Arg::String(s)
}

/// "110 kV", from the key of the class.
pub(super) fn volts(class: &str) -> String {
    format!("{} kV", class.trim_start_matches("kv"))
}

pub(super) fn gwh(i18n: &I18n, mwh: f64) -> String {
    let gwh = mwh / 1000.0;
    let digits = match gwh {
        x if x < 0.1 => 2,
        x if x < 10.0 => 1,
        _ => 0,
    };
    i18n.decimal(gwh, digits)
}

pub fn show(ui: &mut Ui, cx: &mut TabContext<'_>, view: &LinesView) {
    let i18n = cx.i18n;
    bf_ui_kit::gap(ui, space::MD);
    bf_ui_kit::divider(ui);
    bf_ui_kit::heading(ui, &i18n.tr("lines-title"));
    bf_ui_kit::small(ui, &i18n.tr("lines-note"));
    for (i, asked) in view.asked.iter().enumerate() {
        let [a, b] = asked.states;
        let ends = [
            ("a", arg(state_name(i18n, cx.world, a))),
            ("b", arg(state_name(i18n, cx.world, b))),
        ];
        let r = bf_ui_kit::small(ui, &i18n.tr_args("lines-asked", &ends));
        cx.works.lines.found(ui, asked.border, r.rect);
        actions(ui, cx, (asked.border, asked.states, true), i + 1);
    }
    for (i, row) in view.going_up.iter().enumerate() {
        going_up(ui, cx, row, view.asked.len() + i + 1);
    }
    bf_ui_kit::gap(ui, space::SM);
    if let Some(why) = view.nothing {
        nothing(ui, cx, why, &view.tech);
        return;
    }
    // The lines into the state chosen on the map come first.
    let mut offers: Vec<&LineOffer> = view.offers.iter().collect();
    // One picked on the map is here even if another serves the state better, and in view.
    if let Some(border) = cx.works.lines.picked {
        if !offers.iter().any(|o| o.border == border) {
            offers.extend(view.all.iter().find(|o| o.border == border));
        }
        if cx.works.lines.find == Some(border) {
            offers.sort_by_key(|o| o.border != border);
        }
    }
    if let Some(s) = cx.works.state {
        offers.sort_by_key(|o| o.to != s && o.from != s);
    }
    let (first, rest) = offers.split_at(if offers.len() > FIRST + 1 {
        FIRST
    } else {
        offers.len()
    });
    table(ui, cx, first);
    if !rest.is_empty() {
        let n = Arg::Num(rest.len() as f64);
        let mut fold =
            figures::collapse(ui, "works.lines", &i18n.tr_args("lines-more", &[("n", n)]));
        if keys::single(ui, "works.lines.more", 'K', fold.rect) {
            fold.toggle(ui.ctx());
        }
        if fold.open {
            table(ui, cx, rest);
        }
    }
}

fn nothing(ui: &mut Ui, cx: &mut TabContext<'_>, why: Nothing, tech: &str) {
    let i18n = cx.i18n;
    match why {
        Nothing::Served => {
            bf_ui_kit::muted(ui, &i18n.tr("lines-none-served"));
        }
        Nothing::NoSpare => {
            bf_ui_kit::muted(ui, &i18n.tr("lines-none-spare"));
        }
        Nothing::Unknown => {
            let tech = arg(i18n.tr(&format!("tech-{tech}")));
            let link = bf_ui_kit::link(ui, &i18n.tr_args("lines-none-tech", &[("tech", tech)]));
            *cx.open_research |=
                link.clicked() || keys::single(ui, "works.lines.tech", 'T', link.rect);
        }
    }
}

fn going_up(ui: &mut Ui, cx: &mut TabContext<'_>, row: &LineRow, i: usize) {
    let i18n = cx.i18n;
    let label = i18n.tr_args(
        "lines-way",
        &[
            ("from", arg(state_name(i18n, cx.world, row.from))),
            ("to", arg(state_name(i18n, cx.world, row.to))),
        ],
    );
    let when = if row.stopped {
        i18n.tr("lines-stopped")
    } else {
        ready(i18n, cx.snap.date, row.weeks)
    };
    let value = format!("{} · {when}", share(i18n, row.progress));
    let tip = i18n.tr_args(
        if row.public {
            "lines-tip-public"
        } else {
            "lines-tip-fund"
        },
        &[
            ("class", arg(volts(&row.class))),
            ("circuits", Arg::Num(f64::from(row.circuits))),
            ("cost", arg(money(i18n, row.cost_left))),
        ],
    );
    let meter = figures::meter(ui, &label, &value, Some(row.progress), &tip);
    cx.works.lines.found(ui, row.border, meter.rect);
    actions(ui, cx, (row.border, [row.from, row.to], row.public), i);
}

/// What can be done with a line going up: see it on the map, and give up the government's.
fn actions(
    ui: &mut Ui,
    cx: &mut TabContext<'_>,
    (border, states, public): (Border, [u16; 2], bool),
    i: usize,
) {
    let n = i.to_string();
    ui.horizontal_wrapped(|ui| {
        see_on_map(ui, cx, states, &n);
        if public && cancel(ui, cx.i18n, &mut cx.works.lines.cancel, border, &n) {
            cx.commands.push(GameCommand::CancelLine {
                tag: cx.tag.to_owned(),
                a: border.0,
                b: border.1,
            });
        }
    });
}

fn see_on_map(ui: &mut Ui, cx: &mut TabContext<'_>, states: [u16; 2], n: &str) {
    let link = bf_ui_kit::link(ui, &cx.i18n.tr("lines-on-map"));
    if link.clicked() || keys::item(ui, 'M', format!("works.lines.map.{n}"), n, link.rect) {
        cx.works.lines.show = Some(states);
    }
}

/// The lines offered, and under them the button of the one picked.
fn table(ui: &mut Ui, cx: &mut TabContext<'_>, offers: &[&LineOffer]) {
    let i18n = cx.i18n;
    let heads: Vec<[String; 2]> = ["brings", "lack", "lost", "cost", "plant"]
        .iter()
        .map(|k| {
            [
                i18n.tr(&format!("lines-col-{k}")),
                i18n.tr(&format!("lines-col-{k}-tip")),
            ]
        })
        .collect();
    let heads: Vec<Head<'_>> = heads
        .iter()
        .map(|[text, tip]| Head {
            over: "",
            text,
            tip,
        })
        .collect();
    let texts: Vec<([String; 5], [String; 2])> = offers
        .iter()
        .map(|o| {
            let ends = [
                ("from", arg(state_name(i18n, cx.world, o.from))),
                ("to", arg(state_name(i18n, cx.world, o.to))),
            ];
            (
                [
                    gwh(i18n, o.brings),
                    gwh(i18n, o.lack),
                    share(i18n, o.lost),
                    money(i18n, o.cost),
                    o.plant.map_or_else(|| NONE.into(), |p| money(i18n, p)),
                ],
                [i18n.tr_args("lines-way", &ends), what(i18n, o)],
            )
        })
        .collect();
    let cells: Vec<[Cell<'_>; 5]> = texts
        .iter()
        .map(|(t, _)| std::array::from_fn(|k| Cell::from(t[k].as_str())))
        .collect();
    let rows: Vec<CompareRow<'_>> = offers
        .iter()
        .zip(&cells)
        .zip(&texts)
        .map(|((o, cells), (_, [label, tip]))| CompareRow {
            label,
            cells,
            seal: None,
            asked: None,
            needs: None,
            picked: cx.works.lines.picked == Some(o.border),
            tip,
        })
        .collect();
    let drawn = figures::compare(ui, &heads, &rows, true);
    for (k, rect) in drawn.rects {
        let (a, b) = offers[k].border;
        cx.works.lines.found(ui, (a, b), rect);
        let id = format!("works.lines.offer.{a}.{b}");
        let typed = keys::item(ui, 'E', id, &(k + 1).to_string(), rect);
        if drawn.pressed == Some(k) || typed {
            cx.works.lines.picked = Some((a, b));
        }
    }
    let Some(k) = (offers.iter()).position(|o| cx.works.lines.picked == Some(o.border)) else {
        return;
    };
    let o = offers[k];
    let [way, what] = &texts[k].1;
    bf_ui_kit::body(ui, &format!("{way} · {what}"));
    see_on_map(ui, cx, [o.from, o.to], "0");
    let cost = arg(money(i18n, o.cost));
    let build = Button::primary(&i18n.tr_args("lines-build", &[("cost", cost)])).show(ui);
    if build.clicked() || keys::single(ui, "works.lines.build", 'B', build.rect) {
        cx.commands.push(GameCommand::BuildLine {
            tag: cx.tag.to_owned(),
            a: o.border.0,
            b: o.border.1,
            class: o.class,
            circuits: o.circuits,
        });
        cx.works.lines.picked = None;
    }
}

/// "110 kV, 2 circuits, 180 km".
pub(super) fn what(i18n: &I18n, o: &LineOffer) -> String {
    i18n.tr_args(
        if o.reinforces {
            "lines-what-more"
        } else {
            "lines-what"
        },
        &[
            ("class", arg(volts(&o.key))),
            ("circuits", Arg::Num(f64::from(o.circuits))),
            ("km", arg(i18n.int(o.km))),
        ],
    )
}
