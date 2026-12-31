//! Government tab: trade, the tariff by good and by partner (`docs/trade.pt-BR.md`, section 13;
//! owner's decisions CT1 and CT2). The goods, by category, each on the historical rule (the
//! trade law, from the 1925 tariff) or at a rate the government fixed; and the partners, the
//! largest sellers first, each with the agreements in force for the pair and the points the
//! government adds or takes off every good's tariff. The agreements hold the result: the
//! screen says when they cut what the player asked. Read from `crate::tariff_view`.

use bf_i18n::{Arg, I18n};
use bf_sim::econ::customs::TariffTable;
use bf_sim::game::GameCommand;
use bf_ui_kit::theme::{sans, sans_medium};
use bf_ui_kit::tokens::{control, radius, size, space};
use bf_ui_kit::{Button, ButtonSize, figure, ink};
use egui::{Align, Layout, RichText, Ui, vec2};
use laplace_schelling::Fixed;

use super::budget::{WEEKS, pct, with_gdp};
use super::country_find::{self, FindUi};
use super::gov_ui::{
    StepOut, StepTips, Typed, step_width, stepper_typed, stepper_wide, typed_range,
};
use super::government::TabContext;
use super::list_tools::ListTools;
use super::map_pick::{CountryFor, Purpose, Request};
use super::trade_folder;
use crate::keys;
use crate::tariff_view::{PartnerLine, TOP_PARTNERS, TariffView};
use crate::text::{country_name, money, money_short};

/// The trade tab's state.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TariffUi {
    /// Bring the partners into view: another screen led to them.
    pub to_partners: bool,
    /// The goods: what is searched, filtered and open.
    pub goods: super::tariff_goods::GoodsUi,
    pub find: FindUi,
    /// Partners picked by name, listed after the largest.
    pub picked: Vec<String>,
    /// Points asked for a partner past what the agreement allows, waiting for the player to
    /// confirm the breach of the clause: `(partner, per_mille)`.
    pub confirm: Option<(String, i16)>,
    /// A partner asked for on the map.
    pub pick: Option<Request>,
    /// The lens of trade asked for.
    pub map: bool,
}

/// A partner's points: steps of one point, from −100 to +100.
pub(super) const POINT_STEP: i32 = 10;
pub(super) const POINT_MAX: i32 = 1000;

pub(super) const ROW_H: f32 = 28.0;
pub(super) const GAP: f32 = 8.0;
/// Under this width, beside the rack on the smallest screen, the columns close up and the names
/// give way.
const NARROW: f32 = 800.0;

fn narrow(ui: &Ui) -> bool {
    ui.available_width() < NARROW
}

/// The least a column of names takes.
fn least_name(ui: &Ui) -> f32 {
    if narrow(ui) { 64.0 } else { 96.0 }
}

pub(super) fn arg(s: String) -> Arg<'static> {
    Arg::String(s)
}

/// A rate, a fraction, as "26,0 %".
pub(super) fn rate(i18n: &I18n, r: Fixed) -> String {
    pct(i18n, r.to_f64_lossy() * 100.0, 1)
}

/// "+10 pontos", "−5 pontos", "sem ajuste".
pub(super) fn points(i18n: &I18n, per_mille: i32) -> String {
    if per_mille == 0 {
        return i18n.tr("tariff-points-none");
    }
    let sign = if per_mille > 0 { "+" } else { "−" };
    let n = f64::from(per_mille.abs()) / 10.0;
    i18n.tr_args(
        "tariff-points",
        &[("sign", arg(sign.into())), ("n", Arg::Num(n))],
    )
}

/// A cell of a row: `width` wide, its content aligned left or right.
pub(super) fn cell<R>(ui: &mut Ui, width: f32, right: bool, add: impl FnOnce(&mut Ui) -> R) -> R {
    let layout = if right {
        Layout::right_to_left(Align::Center)
    } else {
        Layout::left_to_right(Align::Center)
    };
    ui.allocate_ui_with_layout(vec2(width, ROW_H), layout, |ui| {
        // The cell keeps its width even when its content is narrower, so columns line up.
        ui.set_min_size(vec2(width, ROW_H));
        add(ui)
    })
    .inner
}

pub(super) fn text_cell(ui: &mut Ui, width: f32, right: bool, text: RichText) {
    cell(ui, width, right, |ui| {
        ui.add(egui::Label::new(text).truncate());
    });
}

pub(super) fn faint(ui: &Ui, text: String) -> RichText {
    RichText::new(text)
        .font(sans(size::CAPTION))
        .color(ink(ui).text_faint)
}

pub(super) fn body(ui: &Ui, text: String) -> RichText {
    RichText::new(text)
        .font(sans(size::BODY))
        .color(ink(ui).text)
}

/// A number of a row.
pub(super) fn number(ui: &Ui, text: String) -> RichText {
    RichText::new(text)
        .font(figure(ui, sans(size::BODY)))
        .color(ink(ui).text)
}

pub(super) fn text_w(ui: &Ui, t: &str, font: egui::FontId) -> f32 {
    ui.painter()
        .layout_no_wrap(t.to_owned(), font, ink(ui).text)
        .size()
        .x
}

/// The width of a column of sums under the heading `head`: the longest short sum of every
/// size, since "US$ 58,7 mil" is longer than "US$ 999 bi", and a margin.
pub(super) fn money_col(ui: &Ui, i18n: &I18n, head: &str) -> f32 {
    let font = figure(ui, sans(size::BODY));
    [88_800.0, 888_000.0, 88.8e6, 888e6, 88.8e9, 888e9]
        .into_iter()
        .map(|v| text_w(ui, &money_short(i18n, v), font.clone()))
        .fold(text_w(ui, &i18n.tr(head), sans(size::CAPTION)), f32::max)
        .ceil()
        + if narrow(ui) { space::XS } else { space::MD }
}

pub fn show(ui: &mut Ui, cx: &mut TabContext<'_>) {
    let i18n = cx.i18n;
    let Some(v) = cx.snap.tariffs.clone() else {
        bf_ui_kit::muted(ui, &i18n.tr(super::government::waiting_key(cx.snap)));
        return;
    };
    if v.tag != cx.tag {
        bf_ui_kit::muted(ui, &i18n.tr("gov-waiting"));
        return;
    }
    // What the player set this tick wins over the view until the tick applies it.
    let mut table = cx.drafts.tariffs.clone().unwrap_or_else(|| v.table.clone());
    let mut out: Vec<GameCommand> = Vec::new();
    let gap = if narrow(ui) { space::XS } else { GAP };
    ui.spacing_mut().item_spacing = vec2(gap, space::XS);

    // Who holds each lever here (`folder_delegation`).
    let folder = cx.view.and_then(|g| g.folder.as_ref());
    let folders = folder.is_some();
    if let Some(f) = folder {
        trade_folder::strip(ui, cx, &v, f, &mut table, &mut out);
        bf_ui_kit::gap(ui, space::SM);
    }
    summary(ui, i18n, &v, &table, folders);
    if folder.is_some() {
        trade_folder::goods(ui, cx, &v, &mut table, &mut out);
    }
    bf_ui_kit::gap(ui, space::SM);
    let tag = cx.tag.to_owned();
    let mut set = |table: &mut TariffTable, goods: Vec<u16>, per_mille: Option<u16>| {
        if goods.is_empty() {
            return;
        }
        for &g in &goods {
            table.set_good(g, per_mille);
        }
        out.push(GameCommand::SetGoodsTariff {
            tag: tag.clone(),
            goods,
            per_mille,
        });
    };
    super::tariff_goods::show(ui, cx, &v, folders, &mut table, &mut set);

    bf_ui_kit::gap(ui, space::MD);
    let mut partner_out = partners(ui, cx, &v, &mut table);
    out.append(&mut partner_out);

    if !out.is_empty() {
        // A draft of an older tick is dropped before this one is kept.
        let points = cx.drafts.points_taken;
        cx.drafts.touch(cx.snap.tick);
        cx.drafts.points_taken = points;
        cx.drafts.tariffs = Some(table);
        cx.commands.extend(out);
    }
}

/// The head: the mean rate, the customs revenue and the trade law.
fn summary(ui: &mut Ui, i18n: &I18n, v: &TariffView, table: &TariffTable, folders: bool) {
    let rule = format!(
        "{}\n\n{}",
        i18n.tr(if folders {
            "folder-goods-basis"
        } else {
            "tariff-basis"
        }),
        i18n.tr("tariff-imports-only")
    );
    let line = bf_ui_kit::small(ui, &i18n.tr("tariff-line"));
    crate::forecast::noted(
        line.on_hover_text(bf_ui_kit::tooltip_text(&rule)),
        i18n,
        crate::forecast::Closes::Week,
    );
    // What the customs took in, as the budget tells it, and beside it the sum of the rows below,
    // which is on the net imports and follows the table as it is changed. What the year's purchases
    // by partner would give goes under the pointer.
    let rows = v.week_total(table) * WEEKS;
    let yearly = if v.on { v.revenue * WEEKS } else { rows };
    let mut tip = i18n.tr("tariff-total-tip");
    if v.on {
        tip.push_str("\n\n");
        tip.push_str(&i18n.tr("tariff-total-collected"));
    }
    tip.push_str("\n\n");
    tip.push_str(&i18n.tr_args(
        if v.so_far {
            "tariff-total-partners-so-far"
        } else {
            "tariff-total-partners"
        },
        &[
            ("amount", arg(money(i18n, v.by_partner(table)))),
            ("year", arg(v.year.to_string())),
        ],
    ));
    tip.push_str("\n\n");
    tip.push_str(&i18n.tr("tariff-mean-tip"));
    let mut parts = vec![
        i18n.tr_args("tariff-mean", &[("rate", arg(rate(i18n, v.mean(table))))]),
        i18n.tr_args(
            if v.on {
                "tariff-revenue"
            } else {
                "tariff-revenue-would"
            },
            &[(
                "amount",
                arg(with_gdp(i18n, money(i18n, yearly), yearly, v.gdp)),
            )],
        ),
    ];
    if v.on {
        let sum = [("amount", arg(money(i18n, rows)))];
        parts.push(i18n.tr_args("tariff-rows", &sum));
    }
    if let Some(law) = &v.law {
        parts.push(i18n.tr_args(
            "tariff-law",
            &[("law", arg(i18n.tr(&format!("law-{law}"))))],
        ));
    }
    ui.add(
        egui::Label::new(
            RichText::new(parts.join(" · "))
                .font(sans_medium(size::BODY))
                .color(ink(ui).text),
        )
        .wrap(),
    )
    .on_hover_text(bf_ui_kit::tooltip_text(&tip));
    if !v.on {
        bf_ui_kit::small(ui, &i18n.tr("tariff-off"));
    }
}

/// Widths of the partners' columns, from the right: the effective rate, the stepper, the
/// agreement, imports, exports; the name takes what is left.
struct PartnerCols {
    exports: f32,
    imports: f32,
    terms: f32,
    step_value: f32,
    stepper: f32,
    rate: f32,
    name: f32,
}

fn partner_cols(ui: &Ui, i18n: &I18n) -> PartnerCols {
    let body_w = |t: &str| text_w(ui, t, figure(ui, sans(size::BODY)));
    let cap_w = |k: &str| text_w(ui, &i18n.tr(k), sans(size::CAPTION));
    let exports = money_col(ui, i18n, "tariff-col-exports");
    let imports = money_col(ui, i18n, "tariff-col-imports");
    let rate = body_w(&pct(i18n, 200.0, 1))
        .max(cap_w("tariff-col-effective"))
        .ceil()
        + 4.0;
    let step_value = step_width(ui, &[points(i18n, -1000), points(i18n, 0)]);
    let stepper = step_value + 2.0 * (control::HEIGHT_SM + space::XS) + 4.0;
    let terms = if narrow(ui) { 130.0 } else { 160.0 };
    let used = exports + imports + rate + stepper + terms + 5.0 * GAP;
    PartnerCols {
        exports,
        imports,
        terms,
        step_value,
        stepper,
        rate,
        name: (ui.available_width() - used).max(least_name(ui)),
    }
}

/// A partner's name, with its bond when it is a subject of the player's: "Canada · Dominion".
fn partner_name(cx: &TabContext<'_>, tag: &str) -> String {
    let name = country_name(cx.i18n, tag);
    let bond = cx.world.and_then(|w| {
        let c = w.countries.iter().find(|c| c.tag() == tag)?;
        match &c.def.status {
            bf_sim::scenario::Status::Subject { overlord, kind } if overlord == cx.tag => {
                Some(cx.i18n.tr(&format!("subject-kind-{kind:?}")))
            }
            _ => None,
        }
    });
    bond.map_or_else(|| name.clone(), |b| format!("{name} · {b}"))
}

/// The partners: the largest sellers, those with points, those picked by name.
fn partners(
    ui: &mut Ui,
    cx: &mut TabContext<'_>,
    v: &TariffView,
    table: &mut TariffTable,
) -> Vec<GameCommand> {
    let i18n = cx.i18n;
    let mut out = Vec::new();
    if std::mem::take(&mut cx.tariffs.to_partners) {
        ui.scroll_to_cursor(Some(egui::Align::Min));
    }
    bf_ui_kit::heading(ui, &i18n.tr("tariff-partners"));
    let b = Button::secondary(&i18n.tr("trade-lens-open"))
        .size(ButtonSize::Small)
        .show(ui);
    let b = b.on_hover_text(bf_ui_kit::tooltip_text(&i18n.tr("trade-lens-open-tip")));
    cx.tariffs.map |= b.clicked() || keys::single(ui, "gov.tariff.map", 'M', b.rect);
    if let Some(f) = cx.view.and_then(|g| g.folder.as_ref()) {
        trade_folder::partners(ui, cx, f, table, &mut out);
    }
    bf_ui_kit::small(
        ui,
        &i18n.tr_args(
            if v.so_far {
                "tariff-partners-basis-so-far"
            } else {
                "tariff-partners-basis"
            },
            &[
                ("n", Arg::Num(TOP_PARTNERS as f64)),
                ("year", arg(v.year.to_string())),
            ],
        ),
    );
    let mut sales: Vec<f64> = v.partners.iter().map(|p| p.exports).collect();
    sales.sort_by(|a, b| b.total_cmp(a));
    let least = sales.get(TOP_PARTNERS - 1).copied().unwrap_or(0.0);
    let shown: Vec<&PartnerLine> = v
        .partners
        .iter()
        .enumerate()
        .filter(|(k, p)| {
            (*k < TOP_PARTNERS && p.imports > 0.0)
                || (p.exports > 0.0 && p.exports >= least)
                || table.partner(p.country) != Fixed::ZERO
                || cx.tariffs.picked.contains(&p.tag)
        })
        .map(|(_, p)| p)
        .collect();
    let none = shown.is_empty();
    let shown = ListTools::new("tariff-partners", shown)
        .filter(i18n.tr("list-partners-points"), |p| {
            table.partner(p.country) != Fixed::ZERO
        })
        .filter(i18n.tr("list-partners-agreement"), |p| !p.terms.is_empty())
        .sort(i18n.tr("tariff-col-imports"), |a, b| {
            b.imports.total_cmp(&a.imports)
        })
        .sort(i18n.tr("tariff-col-exports"), |a, b| {
            b.exports.total_cmp(&a.exports)
        })
        .show(ui, i18n, |p| country_name(i18n, &p.tag));
    let page = super::list_tools::paged(ui, i18n, "tariff-partners", shown.len(), None);
    let c = partner_cols(ui, i18n);
    ui.horizontal(|ui| {
        text_cell(ui, c.name, false, faint(ui, i18n.tr("tariff-col-partner")));
        text_cell(
            ui,
            c.exports,
            true,
            faint(ui, i18n.tr("tariff-col-exports")),
        );
        text_cell(
            ui,
            c.imports,
            true,
            faint(ui, i18n.tr("tariff-col-imports")),
        );
        text_cell(
            ui,
            c.terms,
            false,
            faint(ui, i18n.tr("tariff-col-agreement")),
        );
        text_cell(
            ui,
            c.stepper,
            false,
            faint(ui, i18n.tr("tariff-col-points")),
        );
        text_cell(ui, c.rate, true, faint(ui, i18n.tr("tariff-col-effective")));
    });
    for (row, p) in shown[page].iter().enumerate() {
        let pm = (table.partner(p.country).to_f64_lossy() * 1000.0).round() as i32;
        ui.horizontal(|ui| {
            text_cell(ui, c.name, false, body(ui, partner_name(cx, &p.tag)));
            for (sum, width) in [(p.exports, c.exports), (p.imports, c.imports)] {
                let sum = if sum > 0.0 {
                    money_short(i18n, sum)
                } else {
                    "—".into()
                };
                text_cell(ui, width, true, number(ui, sum));
            }
            let said = super::trade::said(i18n, &p.terms);
            cell(ui, c.terms, false, |ui| {
                if let Some(id) = p.union {
                    let mut tip = said.covered.clone().unwrap_or_default();
                    if !tip.is_empty() {
                        tip.push('\n');
                    }
                    tip.push_str(&i18n.tr("tariff-union-open"));
                    let to = bf_ui_kit::link(ui, &said.text);
                    let to = to.on_hover_text(bf_ui_kit::tooltip_text(&tip));
                    let key = format!("gov.tariff.union.{}", p.tag);
                    if to.clicked() || keys::item(ui, 'P', key, &format!("u{row}"), to.rect) {
                        *cx.open_agreement = Some(id);
                    }
                    return;
                }
                let text = if p.terms.is_empty() {
                    i18n.tr("tariff-agreement-none")
                } else {
                    said.text
                };
                let label = RichText::new(&text)
                    .font(sans(size::SMALL))
                    .color(ink(ui).text_muted);
                let label = egui::Label::new(label)
                    .truncate()
                    .show_tooltip_when_elided(false);
                let label = ui.add(label);
                if !p.terms.is_empty() {
                    label.on_hover_text(bf_ui_kit::tooltip_text(&text));
                }
            });
            cell(ui, c.stepper, false, |ui| {
                if p.union.is_some() {
                    let tips = StepTips {
                        family: 'P',
                        id: &format!("gov.tariff.partner.{}", p.tag),
                        row,
                    };
                    let tip = i18n.tr("tariff-union-no-points");
                    stepper_wide(
                        ui,
                        &points(i18n, pm),
                        c.step_value,
                        &tip,
                        false,
                        false,
                        tips,
                    );
                    return;
                }
                let step = stepper_typed(
                    ui,
                    &points(i18n, pm),
                    c.step_value,
                    &i18n.tr("tariff-points-tip"),
                    pm > -POINT_MAX,
                    pm < POINT_MAX,
                    StepTips {
                        family: 'P',
                        id: &format!("gov.tariff.partner.{}", p.tag),
                        row,
                    },
                    Typed {
                        current: f64::from(pm) / 10.0,
                        min: -f64::from(POINT_MAX) / 10.0,
                        max: f64::from(POINT_MAX) / 10.0,
                        decimals: 0,
                        range: typed_range(
                            i18n,
                            &points(i18n, -POINT_MAX),
                            &points(i18n, POINT_MAX),
                        ),
                        hint: i18n.tr("step-typed-hint"),
                    },
                );
                let to = match step {
                    StepOut::Step(d) => Some((pm + d * POINT_STEP).clamp(-POINT_MAX, POINT_MAX)),
                    StepOut::Set(v) => Some((v * 10.0).round() as i32),
                    StepOut::None => None,
                };
                if let Some(to) = to {
                    let d = (to - pm).signum();
                    let to = to as i16;
                    let to = (to != 0).then_some(to);
                    let mut after = table.clone();
                    if let Ok(pi) = u16::try_from(p.country) {
                        after.set_partner(pi, to);
                    }
                    // Past what an agreement allows, and further than before: a breach, asked
                    // first (CT2).
                    let breaks = d > 0
                        && v.limit(&after, p).is_some()
                        && v.effective(&after, p) == v.effective(table, p);
                    if breaks {
                        cx.tariffs.confirm = to.map(|t| (p.tag.clone(), t));
                    } else {
                        *table = after;
                        // A partner edited stays listed even once its points go back to zero.
                        if !cx.tariffs.picked.contains(&p.tag) {
                            cx.tariffs.picked.push(p.tag.clone());
                        }
                        cx.drafts.points_taken = Some(true);
                        out.push(GameCommand::SetPartnerTariff {
                            tag: cx.tag.to_owned(),
                            partner: p.tag.clone(),
                            per_mille: to,
                            breach: false,
                        });
                    }
                }
            });
            text_cell(
                ui,
                c.rate,
                true,
                number(ui, rate(i18n, v.effective(table, p))),
            );
        });
        if p.union.is_some() {
            if pm != 0 {
                ui.horizontal(|ui| {
                    ui.add_space(space::LG);
                    bf_ui_kit::small(ui, &i18n.tr("tariff-union-kept"));
                });
            }
        } else if let Some((who, to)) = cx.tariffs.confirm.clone()
            && who == p.tag
        {
            let name = country_name(i18n, &p.tag);
            let cap = v.limit(table, p).unwrap_or(Fixed::ZERO);
            let text = i18n.tr_args(
                "tariff-breach-cap",
                &[
                    ("partner", arg(name)),
                    ("rate", arg(rate(i18n, cap))),
                    ("points", arg(points(i18n, i32::from(to)))),
                ],
            );
            egui::Frame::new()
                .fill(ink(ui).danger_soft)
                .corner_radius(radius::SM)
                .inner_margin(space::SM)
                .show(ui, |ui| {
                    ui.add(
                        egui::Label::new(
                            RichText::new(text)
                                .font(sans(size::SMALL))
                                .color(ink(ui).text),
                        )
                        .wrap(),
                    );
                });
            ui.horizontal(|ui| {
                ui.add_space(space::LG);
                let yes = Button::danger(&i18n.tr("tariff-breach-confirm"))
                    .size(ButtonSize::Small)
                    .show(ui);
                if yes.clicked()
                    || keys::item(ui, 'P', "gov.tariff.breach.confirm".into(), "y", yes.rect)
                {
                    if let Ok(pi) = u16::try_from(p.country) {
                        table.set_partner(pi, Some(to));
                    }
                    cx.drafts.points_taken = Some(true);
                    out.push(GameCommand::SetPartnerTariff {
                        tag: cx.tag.to_owned(),
                        partner: p.tag.clone(),
                        per_mille: Some(to),
                        breach: true,
                    });
                    cx.tariffs.confirm = None;
                }
                let no = Button::ghost(&i18n.tr("tariff-breach-cancel"))
                    .size(ButtonSize::Small)
                    .show(ui);
                if no.clicked()
                    || keys::item(ui, 'P', "gov.tariff.breach.cancel".into(), "n", no.rect)
                {
                    cx.tariffs.confirm = None;
                }
            });
        } else if let Some(cap) = v.limit(table, p) {
            let note = i18n.tr_args("tariff-limit-cap", &[("rate", arg(rate(i18n, cap)))]);
            ui.horizontal(|ui| {
                ui.add_space(space::LG);
                ui.label(
                    RichText::new(note)
                        .font(sans(size::SMALL))
                        .color(ink(ui).accent),
                );
            });
        }
    }
    if none {
        bf_ui_kit::muted(ui, &i18n.tr("tariff-partners-none"));
    }
    if let Some(world) = cx.world {
        let id = "gov.tariff";
        let find = &mut cx.tariffs.find;
        let asked = country_find::row(ui, i18n, world, cx.tag, find, id, 'A', (id, "1"));
        if let Some(tag) = asked.tag.filter(|t| !cx.tariffs.picked.contains(t)) {
            cx.tariffs.picked.push(tag);
        }
        if asked.on_map {
            cx.tariffs.pick = Some(Request::new(Purpose::Country(CountryFor::Tariff)));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// "US$ 58,7 mil" once ran into the rate and the revenue beside it.
    #[test]
    fn a_sum_of_any_size_fits_its_column() {
        let assets = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/i18n");
        for locale in [bf_i18n::Locale::PtBr, bf_i18n::Locale::En] {
            let i18n = I18n::load(&assets, locale).expect("texts");
            for night in [false, true] {
                let ctx = egui::Context::default();
                bf_ui_kit::theme::install(&ctx);
                // The fonts are there from the second frame on.
                for pass in 0..2 {
                    ctx.run_ui(egui::RawInput::default(), |ui| {
                        if pass == 0 {
                            return;
                        }
                        if night {
                            bf_ui_kit::surface::set_night(ui);
                        }
                        let col = money_col(ui, &i18n, "tariff-col-net-imports");
                        for v in [0.0, 9_999.0, 58_700.0, 433e3, 84.9e6, 939e6, 14.7e9, 999e9] {
                            let sum = money_short(&i18n, v);
                            let w = text_w(ui, &sum, figure(ui, sans(size::BODY)));
                            assert!(w + space::SM <= col, "{sum}: {w} in {col}");
                        }
                    })
                    .textures_delta
                    .clear();
                }
            }
        }
    }
}
