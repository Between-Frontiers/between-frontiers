//! Government tab: who governs. Drawn inside the government window (`government.rs`).
//!
//! On the left the country's form of government, the person at its head and the legitimacy with the
//! parts it is the sum of, each a link to where it can be changed; in the middle the interest groups
//! by their weight, on the side they are on; on the right the movements by the people they bring to
//! the street. A person, a group or a movement opens its file in place of the movements, or in a
//! column of its own on a page with room to spare. The laws are in their folder: here they are only
//! links.

use bf_i18n::{Arg, I18n};
use bf_sim::politics::GoalRef;
use bf_ui_kit::figures::{NONE, Part, Stat, Threshold, collapse, meter, share_bar};
use bf_ui_kit::polity::{Asking, Engraving, Person, Standing, engraving, part_row};
use bf_ui_kit::tokens::space;
use bf_ui_kit::{TitlePath, dossier};
use egui::Ui;

use super::government::{Tab, TabContext};
use super::laws::{ROOMY, column, divider_v, movement_name, narrow, percent, points};
use crate::governing_view::{Board, Mobilized};
use crate::keys;
use crate::laws_view::{Catalogue, LawsView};
use crate::text::{date_short, pct_text};
use laplace_schelling::calendar::Date;

/// Width of the first column and of the groups', in parts of the page, by the room there is.
const THREE: [f32; 3] = [0.28, 0.37, 0.35];
const FOUR: [f32; 4] = [0.23, 0.29, 0.25, 0.23];
const TWO: [f32; 2] = [0.46, 0.54];
/// The line of the law asked for, at the foot.
const FOOT_H: f32 = 34.0;
/// The most rows a list shows before the smaller ones fold into one line.
const KEEP: usize = 5;
/// How many laws a group's file names on each side.
const WANTS: usize = 3;
/// The widest the building is drawn.
const BUILDING_W: f32 = 320.0;

/// The file open on the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Card {
    Head,
    Group(usize),
    Movement(usize),
}

/// Where a press leads.
#[derive(Default)]
struct Leads {
    card: Option<Card>,
    back: bool,
    law: Option<usize>,
    group: Option<&'static str>,
    monuments: bool,
}

fn card_id(tag: &str) -> egui::Id {
    egui::Id::unique(("governing-card", tag))
}

pub fn show(ui: &mut Ui, cx: &mut TabContext<'_>) {
    let i18n = cx.i18n;
    let Some(view) = Catalogue::shared().and_then(|c| c.country(cx.tag, cx.snap.laws.as_deref()))
    else {
        bf_ui_kit::muted(ui, &i18n.tr("laws-missing"));
        return;
    };
    let id = card_id(cx.tag);
    let board = view.live().and_then(|l| l.board.as_ref());
    let card = ui
        .data(|d| d.get_temp::<Option<Card>>(id))
        .flatten()
        .filter(|card| match card {
            Card::Head => board.is_some_and(|b| b.head.is_some()),
            Card::Group(_) => true,
            // A movement that lost all of its people has no file.
            Card::Movement(k) => support(&view, *k).is_some(),
        });
    let page = Page {
        i18n,
        view: &view,
        board,
        tag: cx.tag,
        date: cx.snap.date,
        card,
    };
    let mut leads = Leads::default();
    // Those the simulation holds, and the one it has not taken in yet.
    let mut pending: Vec<usize> = (view.live().into_iter())
        .flat_map(|l| &l.pending)
        .map(|&l| usize::from(l))
        .collect();
    let sent = super::laws::sent(ui.ctx(), cx.tag, cx.snap.tick);
    pending.extend(sent.filter(|l| !pending.contains(l)));
    let foot = if pending.is_empty() {
        0.0
    } else {
        FOOT_H + space::SM
    };
    let width = ui.available_width();
    // A little short of the window, so its own scroll bar never shows and steals width.
    let height = (ui.available_height() - space::SM - foot).max(1.0);
    let on = width >= ROOMY.x && height >= ROOMY.y;
    bf_ui_kit::roomy(ui, on, |ui| {
        ui.spacing_mut().item_spacing.x = space::LG;
        // Two gaps around each divider, and the dividers.
        let room = |n: usize| width - (n - 1) as f32 * (2.0 * space::LG + 1.0);
        ui.horizontal_top(|ui| {
            if on {
                let w = FOUR.map(|p| p * room(4));
                column(ui, "governing-seat", w[0], height, |ui| {
                    page.seat(ui, &mut leads)
                });
                divider_v(ui, height);
                column(ui, "governing-groups", w[1], height, |ui| {
                    page.groups(ui, &mut leads)
                });
                divider_v(ui, height);
                column(ui, "governing-movements", w[2], height, |ui| {
                    page.movements(ui, &mut leads);
                });
                divider_v(ui, height);
                column(ui, "governing-file", w[3], height, |ui| {
                    // The page never opens on an empty column.
                    let card = page.card.or_else(|| page.first_card());
                    if let Some(card) = card {
                        page.file(ui, card, None, &mut leads);
                    }
                });
            } else if narrow(width) {
                let w = TWO.map(|p| p * room(2));
                column(ui, "governing-seat", w[0], height, |ui| match page.card {
                    Some(card) => page.file(ui, card, Some("gov-tab-governing"), &mut leads),
                    None => {
                        page.seat(ui, &mut leads);
                        bf_ui_kit::gap(ui, space::SM);
                        page.movements(ui, &mut leads);
                    }
                });
                divider_v(ui, height);
                column(ui, "governing-groups", w[1], height, |ui| {
                    page.groups(ui, &mut leads)
                });
            } else {
                let w = THREE.map(|p| p * room(3));
                column(ui, "governing-seat", w[0], height, |ui| {
                    page.seat(ui, &mut leads)
                });
                divider_v(ui, height);
                column(ui, "governing-groups", w[1], height, |ui| {
                    page.groups(ui, &mut leads)
                });
                divider_v(ui, height);
                column(ui, "governing-movements", w[2], height, |ui| {
                    match page.card {
                        Some(card) => {
                            page.file(ui, card, Some("governing-movements"), &mut leads);
                        }
                        None => page.movements(ui, &mut leads),
                    }
                });
            }
        });
        if !pending.is_empty() {
            page.foot(ui, &pending, &mut leads);
        }
    });
    let next = match leads.card {
        // The same row again closes the file.
        Some(card) => (Some(card) != page.card).then_some(card),
        None if leads.back => None,
        None => page.card,
    };
    ui.data_mut(|d| d.insert_temp(id, next));
    if let Some(key) = leads.group {
        super::laws::open_group(ui.ctx(), cx, key);
        *cx.goto = Some(Tab::Laws);
    }
    if let Some(law) = leads.law {
        super::laws::open_law(ui.ctx(), cx.tag, view.law_group(law), law);
        *cx.goto = Some(Tab::Laws);
    }
    *cx.open_monuments |= leads.monuments;
}

/// The support of a movement, per mille of those who could join it; `None` when nobody backs it.
fn support(view: &LawsView, kind: usize) -> Option<u16> {
    let mut all = view.live()?.movements.iter();
    let found = all.find(|(k, _)| usize::from(*k) == kind);
    found.map(|(_, m)| m.support)
}

struct Page<'a> {
    i18n: &'a I18n,
    view: &'a LawsView,
    /// `None` before the first measure.
    board: Option<&'a Board>,
    tag: &'a str,
    date: Date,
    card: Option<Card>,
}

impl Page<'_> {
    fn tr(&self, key: &str) -> String {
        self.i18n.tr(key)
    }

    fn say(&self, key: &str, name: &'static str, value: String) -> String {
        self.i18n.tr_args(key, &[(name, Arg::String(value))])
    }

    /// Per mille as a percentage.
    fn pct(&self, per_mille: i32) -> String {
        pct_text(self.i18n, percent(self.i18n, per_mille))
    }

    /// Per mille of the legitimacy, with its sign.
    fn pp(&self, per_mille: i32) -> String {
        let value = points(self.i18n, i64::from(per_mille));
        self.say("governing-points", "value", value)
    }

    fn law_name(&self, law: usize) -> String {
        self.tr(&format!("law-{}", self.view.law_key(law)))
    }

    fn law_group_name(&self, law: usize) -> String {
        let group = self.view.law_group(law);
        self.tr(&format!("law-group-{}", self.view.group_key(group)))
    }

    fn group_name(&self, group: usize) -> String {
        self.tr(&format!("ig-{}", self.view.interest_group_key(group)))
    }

    fn day(&self, (year, month, day): (i32, u8, u8)) -> String {
        date_short(self.i18n, Date::new(year, month, day))
    }

    /// The groups from the strongest to the weakest.
    fn by_clout(&self) -> Vec<usize> {
        let mut all: Vec<usize> = (0..self.view.interest_group_count()).collect();
        all.sort_by_key(|&g| (std::cmp::Reverse(self.view.clout(g)), g));
        all
    }

    /// What the file's own column shows before the player picks: the strongest group.
    fn first_card(&self) -> Option<Card> {
        self.board?;
        self.by_clout().first().map(|&g| Card::Group(g))
    }

    // -----------------------------------------------------------------------------------------
    // The seat of government

    fn seat(&self, ui: &mut Ui, leads: &mut Leads) {
        let building = match self.tag {
            "GBR" => Engraving::Westminster,
            "GER" => Engraving::Reichstag,
            _ => Engraving::Parliament,
        };
        engraving(ui, building, BUILDING_W);
        let form = |key: &str| {
            (0..self.view.group_count())
                .find(|&g| self.view.group_key(g) == key)
                .and_then(|g| self.view.in_force(g))
        };
        if let Some(law) = form(bf_sim::politics::GOVERNMENT_GROUP) {
            let name = self.law_name(law);
            let link = ui
                .vertical_centered(|ui| bf_ui_kit::link(ui, &name))
                .inner
                .on_hover_text(self.tr("governing-form-tip"));
            if link.clicked() || keys::single(ui, "governing.form", 'F', link.rect) {
                leads.group = Some(bf_sim::politics::GOVERNMENT_GROUP);
            }
        }
        let Some(board) = self.board else {
            let legitimacy = self.view.live().map(|l| i32::from(l.legitimacy));
            if let Some(v) = legitimacy {
                let label = self.tr("tile-legitimacy");
                let tip = self.tr("tile-legitimacy-tip");
                meter(ui, &label, &self.pct(v), Some(f64::from(v) / 1000.0), &tip);
            }
            return;
        };
        if let Some(head) = &board.head {
            let since = head.since.map(|d| self.day(d));
            let detail = since.map_or(String::new(), |d| {
                self.say("governing-in-office", "date", d)
            });
            let person = Person {
                office: &self.tr("history-character-head"),
                name: &head.name,
                detail: &detail,
                picked: self.card == Some(Card::Head),
                tip: "",
            }
            .show(ui);
            if person.clicked() || keys::single(ui, "governing.head", 'N', person.rect) {
                leads.card = Some(Card::Head);
            }
        }
        self.legitimacy(ui, board, leads);
        bf_ui_kit::gap(ui, space::SM);
        let label = self.tr("governing-vote");
        let value = self.pct(board.franchise);
        let detail = self.tr("governing-vote-of");
        let tip = self.tr("governing-vote-tip");
        let vote = Stat::new(&label, &value)
            .detail(&detail)
            .tip(&tip)
            .opens()
            .show(ui);
        if vote.clicked() || keys::single(ui, "governing.vote", 'S', vote.rect) {
            leads.group = Some("franchise");
        }
    }

    /// The legitimacy and what it is the sum of.
    fn legitimacy(&self, ui: &mut Ui, board: &Board, leads: &mut Leads) {
        let now = self.view.live().map_or(1000, |l| i32::from(l.legitimacy));
        let label = self.tr("tile-legitimacy");
        let value = self.pct(now);
        let measured = self.day((board.year, 1, 1));
        let tip = self.say("governing-legitimacy-tip", "date", measured.clone());
        match board.civil_war_at {
            Some(at) => {
                let missing = self.say("governing-civil-war", "value", self.pct(at));
                let _ = Threshold {
                    label: &label,
                    value: &value,
                    now: f64::from(now),
                    // At the limit the danger is already there.
                    goal: f64::from(at + 1),
                    full: 1000.0,
                    missing: &missing,
                    tip: &tip,
                }
                .show(ui);
                if now <= at {
                    bf_ui_kit::warn(ui, &self.tr("governing-civil-war-now"));
                }
            }
            None => {
                meter(ui, &label, &value, Some(f64::from(now) / 1000.0), &tip);
            }
        }
        ui.spacing_mut().item_spacing.y = space::XXS;
        let head = self.say("governing-parts", "date", measured);
        bf_ui_kit::noted(ui, &self.tr("governing-parts-tip"), |ui| {
            bf_ui_kit::small(ui, &head)
        });
        let strongest = self
            .ranked(board)
            .into_iter()
            .find(|(_, m)| m.is_some_and(|m| m.share > 0 && !m.weekly));
        let name = self.tr("governing-part-movements");
        let value = self.pp(-board.movements);
        let tip = self.tr("governing-part-movements-tip");
        let row = part_row(ui, &name, &value, strongest.is_some(), &tip);
        if let Some((kind, _)) = strongest
            && (row.clicked() || keys::single(ui, "governing.part.movements", 'P', row.rect))
        {
            leads.card = Some(Card::Movement(kind));
        }
        if let Some(adds) = board.head_adds {
            let name = self.tr("history-character-head");
            let tip = self.tr(if adds > 0 {
                "governing-part-head-tip"
            } else {
                "governing-part-no-head-tip"
            });
            let row = part_row(ui, &name, &self.pp(adds), board.head.is_some(), &tip);
            if board.head.is_some() && row.clicked() {
                leads.card = Some(Card::Head);
            }
        }
        if let Some(adds) = board.monuments {
            let name = self.tr("tile-legitimacy-monuments");
            let tip = self.tr("governing-part-monuments-tip");
            let row = part_row(ui, &name, &self.pp(adds), true, &tip);
            if row.clicked() || keys::single(ui, "governing.part.monuments", 'Q', row.rect) {
                leads.monuments = true;
            }
        }
        if let Some(lost) = board.strike {
            let name = self.tr("governing-part-strike");
            let tip = self.tr("governing-part-strike-tip");
            part_row(ui, &name, &self.pp(-lost), false, &tip);
        }
        ui.spacing_mut().item_spacing.y = space::SM;
    }

    // -----------------------------------------------------------------------------------------
    // The interest groups

    fn groups(&self, ui: &mut Ui, leads: &mut Leads) {
        dossier::section(ui, &self.tr("laws-stances"));
        let Some(board) = self.board else {
            bf_ui_kit::small(ui, &self.tr("governing-unmeasured"));
            return;
        };
        let all = self.by_clout();
        let clout = |g: usize| i32::from(self.view.clout(g).unwrap_or(0));
        // One scale for every bar, up to the next ten per cent.
        let most = all.iter().map(|&g| clout(g)).max().unwrap_or(0);
        let full = most.div_euclid(100) * 100 + if most % 100 > 0 { 100 } else { 0 };
        let full = full.max(100);
        let scale = self.pct(full);
        if let Some(cabinet) = &board.cabinet {
            let (inside, outside): (Vec<usize>, Vec<usize>) =
                all.iter().partition(|&&g| board.governs(g));
            let sum = |of: &[usize]| of.iter().map(|&g| clout(g)).sum::<i32>();
            let sides = [&inside, &outside].map(|of| (sum(of), self.pct(sum(of))));
            let names = ["governing-inside", "governing-outside"].map(|k| self.tr(k));
            let tip = self.tr("governing-force-tip");
            bf_ui_kit::noted(ui, &tip, |ui| {
                bf_ui_kit::caption(ui, &self.tr("governing-force"))
            });
            let parts: Vec<Part<'_>> = (sides.iter().zip(&names))
                .map(|((amount, value), label)| Part {
                    label,
                    value,
                    amount: f64::from(*amount),
                    tip: "",
                })
                .collect();
            share_bar(ui, &parts);
            let since = date_short(self.i18n, cabinet.since);
            bf_ui_kit::small(ui, &self.say("governing-since", "date", since));
            bf_ui_kit::columns(ui, 2, |cols| {
                for (side, (ui, of)) in cols.iter_mut().zip([&inside, &outside]).enumerate() {
                    ui.spacing_mut().item_spacing.y = space::XXS;
                    self.standings(ui, of, side, f64::from(full), leads);
                }
            });
            if cabinet.moved.iter().any(|v| *v != 0) {
                let note = self.say("governing-scale-balance", "full", scale);
                bf_ui_kit::noted(ui, &self.tr("governing-balance-tip"), |ui| {
                    bf_ui_kit::small(ui, &note)
                });
            } else {
                bf_ui_kit::small(ui, &self.say("governing-scale", "full", scale));
            }
        } else {
            let tip = self.tr("governing-force-tip");
            bf_ui_kit::noted(ui, &tip, |ui| {
                bf_ui_kit::caption(ui, &self.tr("governing-force"))
            });
            ui.spacing_mut().item_spacing.y = space::XXS;
            self.standings(ui, &all, 0, f64::from(full), leads);
            bf_ui_kit::small(ui, &self.say("governing-scale", "full", scale));
        }
    }

    /// The bars of one side; past [`KEEP`], the smaller ones in a line that opens.
    fn standings(&self, ui: &mut Ui, of: &[usize], side: usize, full: f64, leads: &mut Leads) {
        if of.is_empty() {
            bf_ui_kit::small(ui, &self.tr("governing-no-group"));
            return;
        }
        let clout = |g: usize| i32::from(self.view.clout(g).unwrap_or(0));
        let row = |ui: &mut Ui, g: usize, leads: &mut Leads| {
            let key = self.view.interest_group_key(g);
            let moved = self.board.and_then(|b| b.cabinet.as_ref());
            let moved = moved.and_then(|c| c.moved.get(g)).copied();
            let response = Standing {
                name: &self.group_name(g),
                // Nothing changed for it: no zero beside every name.
                aside: &(moved.filter(|v| *v != 0))
                    .map_or(String::new(), |v| points(self.i18n, i64::from(v))),
                value: &self.pct(clout(g)),
                amount: f64::from(clout(g)),
                full,
                side,
                picked: self.card == Some(Card::Group(g)),
                tip: &self.tr(&format!("ig-{key}-desc")),
            }
            .show(ui);
            let id = format!("governing.group.{key}");
            if response.clicked() || keys::item(ui, 'H', id, key, response.rect) {
                leads.card = Some(Card::Group(g));
            }
        };
        let (shown, rest) = folded(of);
        for &g in shown {
            row(ui, g, leads);
        }
        if !rest.is_empty() {
            let sum = rest.iter().map(|&g| clout(g)).sum();
            let title = self.i18n.tr_args(
                "governing-others",
                &[
                    ("n", Arg::Num(rest.len() as f64)),
                    ("value", Arg::String(self.pct(sum))),
                ],
            );
            let path = format!("governing.groups.{side}");
            let mut fold = collapse(ui, &path, &title);
            if keys::item(ui, 'I', path, &side.to_string(), fold.rect) {
                fold.toggle(ui.ctx());
            }
            if fold.open {
                for &g in rest {
                    row(ui, g, leads);
                }
            }
        }
    }

    // -----------------------------------------------------------------------------------------
    // The movements

    /// The movements from the one that brings most people to the street.
    fn ranked<'b>(&self, board: &'b Board) -> Vec<(usize, Option<&'b Mobilized>)> {
        let live = self.view.live();
        let mut all: Vec<(usize, u16)> = live
            .into_iter()
            .flat_map(|l| &l.movements)
            .map(|(k, m)| (usize::from(*k), m.support))
            .collect();
        let share = |k: usize| board.mobilized(k).map_or(0, |m| m.share);
        all.sort_by_key(|&(k, support)| {
            (std::cmp::Reverse(share(k)), std::cmp::Reverse(support), k)
        });
        all.into_iter()
            .map(|(k, _)| (k, board.mobilized(k)))
            .collect()
    }

    /// What a movement wants: a law, or what no law gives.
    fn wants(&self, kind: usize) -> String {
        match self.view.politics().movements[kind].goal {
            GoalRef::Law(l) => self.law_name(usize::from(l)),
            GoalRef::Independence => self.tr("governing-wants-independence"),
            GoalRef::Revision => self.tr("governing-wants-revision"),
            GoalRef::Peace => self.tr("governing-wants-peace"),
        }
    }

    fn of_colonies(&self, kind: usize) -> bool {
        self.view.politics().movements[kind].among == bf_sim::politics::Among::Colonies
    }

    /// What a movement takes from the legitimacy, in words; empty when it takes nothing.
    fn cost(&self, m: &Mobilized) -> String {
        if m.cost == 0 {
            return String::new();
        }
        let key = if m.weekly {
            "governing-cost-january"
        } else {
            "governing-cost"
        };
        self.say(key, "value", percent(self.i18n, m.cost))
    }

    fn movements(&self, ui: &mut Ui, leads: &mut Leads) {
        dossier::section(ui, &self.tr("governing-movements"));
        let Some(board) = self.board else {
            bf_ui_kit::small(ui, &self.tr("governing-unmeasured"));
            return;
        };
        let all = self.ranked(board);
        if all.is_empty() {
            bf_ui_kit::small(ui, &self.tr("governing-no-movement"));
            return;
        }
        let tip = self.tr("governing-mobilized-tip");
        bf_ui_kit::noted(ui, &tip, |ui| {
            bf_ui_kit::caption(ui, &self.tr("governing-mobilized"))
        });
        ui.spacing_mut().item_spacing.y = space::XXS;
        let row = |ui: &mut Ui, (kind, m): (usize, Option<&Mobilized>), leads: &mut Leads| {
            let key = self.view.movement_key(kind);
            let mut value = m.map_or(NONE.to_owned(), |m| self.pct(m.share));
            if m.is_some() && self.of_colonies(kind) {
                value = self.say("governing-of-colonies", "value", value);
            }
            let response = Asking {
                name: &movement_name(self.i18n, self.view, kind),
                value: &value,
                under: &self.wants(kind),
                cost: &m.map_or(String::new(), |m| self.cost(m)),
                picked: self.card == Some(Card::Movement(kind)),
                tip: &self.tr(&format!("movement-{key}-desc")),
            }
            .show(ui);
            let id = format!("governing.movement.{key}");
            if response.clicked() || keys::item(ui, 'K', id, key, response.rect) {
                leads.card = Some(Card::Movement(kind));
            }
        };
        // Those that bring somebody to the street; the others are in a line that opens.
        let active = all.partition_point(|(_, m)| m.is_some_and(|m| m.share > 0));
        if active == 0 {
            bf_ui_kit::small(ui, &self.tr("governing-nobody-mobilized"));
        }
        for &m in &all[..active] {
            row(ui, m, leads);
        }
        if active < all.len() {
            let n = [("n", Arg::Num((all.len() - active) as f64))];
            let title = self.i18n.tr_args("governing-quiet", &n);
            let mut fold = collapse(ui, "governing.quiet", &title);
            if keys::single(ui, "governing.quiet", 'Y', fold.rect) {
                fold.toggle(ui.ctx());
            }
            if fold.open {
                for &m in &all[active..] {
                    row(ui, m, leads);
                }
            }
        }
    }

    // -----------------------------------------------------------------------------------------
    // The files

    /// The file of `card`; `over` names what it took the place of, which the title leads back to.
    fn file(&self, ui: &mut Ui, card: Card, over: Option<&str>, leads: &mut Leads) {
        let what = self.tr(match card {
            Card::Head => "history-character-head",
            Card::Group(_) => "governing-file-group",
            Card::Movement(_) => "governing-file-movement",
        });
        match over {
            Some(over) => {
                let room = ui.available_width();
                let up = self.tr(over);
                let path = ui
                    .horizontal(|ui| {
                        TitlePath {
                            up: &[&up],
                            here: &what,
                            tip: &self.tr("governing-back"),
                        }
                        .show_in_column(ui, room)
                    })
                    .inner;
                let typed = path
                    .nearest
                    .is_some_and(|r| keys::single(ui, "governing.back", 'A', r));
                leads.back |= path.pressed.is_some() || typed;
            }
            None => {
                dossier::section(ui, &what);
            }
        }
        match card {
            Card::Head => self.head_file(ui),
            Card::Group(g) => self.group_file(ui, g, leads),
            Card::Movement(k) => self.movement_file(ui, k, leads),
        }
    }

    fn head_file(&self, ui: &mut Ui) {
        let Some(head) = self.board.and_then(|b| b.head.as_ref()) else {
            return;
        };
        engraving(ui, Engraving::Bust, 72.0);
        bf_ui_kit::heading(ui, &head.name);
        if let Some(since) = head.since {
            let label = self.tr("governing-since-label");
            bf_ui_kit::stat_line(ui, &label, &self.day(since), "");
        }
        let label = self.tr("tile-legitimacy");
        let adds = self.pp(bf_sim::characters::HEAD_LEGITIMACY);
        let tip = self.tr("governing-part-head-tip");
        bf_ui_kit::stat_line(ui, &label, &adds, &tip);
        if let Some(year) = head.adds_from {
            let from = self.day((year, 1, 1));
            bf_ui_kit::small(ui, &self.say("governing-adds-from", "date", from));
        }
    }

    fn group_file(&self, ui: &mut Ui, g: usize, leads: &mut Leads) {
        let i18n = self.i18n;
        let key = self.view.interest_group_key(g);
        bf_ui_kit::heading(ui, &self.group_name(g));
        bf_ui_kit::small(ui, &self.tr(&format!("ig-{key}-desc")));
        let Some(board) = self.board else { return };
        let stat = |ui: &mut Ui, label: &str, value: &str, tip: &str| {
            let tip = if tip.is_empty() {
                String::new()
            } else {
                self.tr(tip)
            };
            bf_ui_kit::stat_line(ui, &self.tr(label), value, &tip);
        };
        if let Some(cabinet) = &board.cabinet {
            let side = if board.governs(g) {
                "governing-inside"
            } else {
                "governing-outside"
            };
            let since = date_short(i18n, cabinet.since);
            let value = self.say("governing-since-short", "date", since);
            stat(ui, side, &value, "");
        }
        if let Some(leader) = board.leaders.get(g).cloned().flatten() {
            stat(ui, "governing-leader", &leader, "");
        }
        let clout = self.view.clout(g).map(|c| self.pct(i32::from(c)));
        let clout = clout.unwrap_or(NONE.to_owned());
        stat(ui, "governing-force", &clout, "governing-force-tip");
        if let Some(w) = board.weights.get(g) {
            stat(ui, "governing-of-people", &self.pct(w.people), "");
            stat(ui, "governing-of-income", &self.pct(w.income), "");
        }
        ui.spacing_mut().item_spacing.y = space::XXS;
        let sides = ["governing-wants-most", "governing-rejects-most"];
        for ((k, laws), title) in (self.view.wants(g, WANTS).into_iter().enumerate()).zip(sides) {
            if laws.is_empty() {
                continue;
            }
            bf_ui_kit::gap(ui, space::XS);
            bf_ui_kit::noted(ui, &self.tr("governing-wants-tip"), |ui| {
                bf_ui_kit::caption(ui, &self.tr(title))
            });
            for (law, total) in laws {
                let name = self.law_name(law);
                let row = part_row(
                    ui,
                    &name,
                    &points(i18n, total),
                    true,
                    &self.law_group_name(law),
                );
                let id = format!("governing.want.{k}.{}", self.view.law_key(law));
                if row.clicked() || keys::item(ui, 'U', id, self.view.law_key(law), row.rect) {
                    leads.law = Some(law);
                }
            }
        }
    }

    fn movement_file(&self, ui: &mut Ui, kind: usize, leads: &mut Leads) {
        let i18n = self.i18n;
        bf_ui_kit::heading(ui, &movement_name(i18n, self.view, kind));
        let key = self.view.movement_key(kind);
        bf_ui_kit::small(ui, &self.tr(&format!("movement-{key}-desc")));
        bf_ui_kit::caption(ui, &self.tr("governing-asks"));
        let wants = self.wants(kind);
        match self.view.asked_by(kind) {
            Some(law) => {
                let link = bf_ui_kit::link(ui, &wants).on_hover_text(self.law_group_name(law));
                if link.clicked() || keys::single(ui, "governing.asked", 'U', link.rect) {
                    leads.law = Some(law);
                }
            }
            None => {
                bf_ui_kit::body(ui, &wants);
            }
        }
        let support = support(self.view, kind).map(|s| self.pct(i32::from(s)));
        let label = self.tr("governing-support");
        let tip = self.tr("governing-support-tip");
        bf_ui_kit::stat_line(ui, &label, &support.unwrap_or(NONE.to_owned()), &tip);
        let mobilized = self.board.and_then(|b| b.mobilized(kind));
        let label = self.tr(if self.of_colonies(kind) {
            "governing-mobilizes-colonies"
        } else {
            "governing-mobilizes"
        });
        let value = mobilized.map_or(NONE.to_owned(), |m| self.pct(m.share));
        let tip = self.tr("governing-mobilized-tip");
        bf_ui_kit::stat_line(ui, &label, &value, &tip);
        match mobilized {
            Some(m) => {
                let label = self.tr(if m.weekly {
                    "governing-takes-january"
                } else {
                    "governing-takes"
                });
                bf_ui_kit::stat_line(ui, &label, &self.pp(-m.cost), "");
            }
            None => {
                bf_ui_kit::small(ui, &self.tr("governing-costs-nothing"));
            }
        }
        let live = self.view.live();
        let leader = live.and_then(|l| {
            let mut all = l.movements.iter();
            let found = all.find(|(k, _)| usize::from(*k) == kind)?;
            crate::characters_view::name_of(found.1.leader?)
        });
        if let Some(name) = leader {
            bf_ui_kit::stat_line(ui, &self.tr("governing-leader"), &name, "");
        }
    }

    // -----------------------------------------------------------------------------------------
    // The law asked for

    fn foot(&self, ui: &mut Ui, pending: &[usize], leads: &mut Leads) {
        let Some(&law) = pending.first() else {
            return;
        };
        ui.horizontal(|ui| {
            ui.set_height(FOOT_H);
            ui.spacing_mut().item_spacing.x = space::MD;
            // A law asked for on one day is the one in force when the clock shows the next.
            let args = [
                ("law", Arg::String(self.law_name(law))),
                (
                    "date",
                    Arg::String(date_short(self.i18n, self.date.next_day())),
                ),
                ("more", Arg::Num((pending.len() - 1) as f64)),
            ];
            let text = self.i18n.tr_args("governing-proposed", &args);
            bf_ui_kit::body(ui, &text);
            let link = bf_ui_kit::link(ui, &self.tr("governing-open-laws"));
            if link.clicked() || keys::single(ui, "governing.proposed", 'O', link.rect) {
                leads.law = Some(law);
            }
        });
    }
}

/// The rows to show and those to fold: past [`KEEP`], never one alone.
fn folded(all: &[usize]) -> (&[usize], &[usize]) {
    if all.len() > KEEP + 1 {
        all.split_at(KEEP)
    } else {
        (all, &[])
    }
}
