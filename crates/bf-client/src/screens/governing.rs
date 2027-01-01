//! Government tab: who governs. Drawn inside the government window (`government.rs`).
//!
//! At the top, always in sight, the legitimacy, the regime and who votes. Under it one page scrolls:
//! on the left the seat of government, the parts the legitimacy is the sum of and the person at the
//! head; in the middle the interest groups by their weight, those in government over those out of it;
//! on the right the movements by what they take from the legitimacy. On a narrow page the three stand
//! in one column. A person, a group or a movement opens its file right under its row, on every size
//! of page, and the row stays at the top while its file is in view. The laws are in their folder:
//! here they are only links.

use std::cell::Cell;

use bf_i18n::{Arg, I18n};
use bf_sim::game::GameCommand;
use bf_sim::politics::GoalRef;
use bf_ui_kit::dossier;
use bf_ui_kit::figures::{NONE, collapse};
use bf_ui_kit::polity::{
    Asking, Engraving, Held, Level, Person, Standing, block_head, engraving, opened, part_row,
    two_sides,
};
use bf_ui_kit::tokens::space;
use bf_ui_kit::{Button, ButtonSize};
use egui::Ui;

use super::government::{SCROLL_GUTTER, Tab, TabContext};
use super::law_votes;
use super::laws::movement_name;
use crate::governing_view::{Board, Civil, Mobilized};
use crate::house_view::{Chamber, Join};
use crate::keys;
use crate::laws_view::{Catalogue, LawsView};
use crate::text::{date_short, pct_text};
use laplace_schelling::calendar::Date;

/// Width of the seat, the groups and the movements, in parts of the page.
const THREE: [f32; 3] = [0.31, 0.34, 0.35];
/// The width from which the three stand side by side, and the height of the screen from which the
/// letters grow, every group has its row and the sheet is as tall as what it holds.
const THREE_W: f32 = 880.0;
const ROOMY_H: f32 = 900.0;
/// The line of the law asked for, at the foot.
const FOOT_H: f32 = 34.0;
/// Under this weight, per mille, the groups of a block fold into one line.
const SMALL_GROUP: i32 = 50;
/// The end of the scale of the groups' bars, per mille: the same in every country, unless a group
/// holds more than half.
const FULL: i32 = 500;
/// Half of the house, per mille.
const HALF: i32 = 500;
/// How many laws a group's file names on each side.
const WANTS: usize = 3;
/// The widest the building is drawn, and on a narrow page, where it is at most 60 px high.
const BUILDING_W: f32 = 320.0;
const BUILDING_SLIM_W: f32 = 180.0;

/// The file open on the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Card {
    Head,
    Group(usize),
    Movement(usize),
}

/// What the page keeps while the game runs, by country.
#[derive(Clone, Copy, Debug, Default)]
struct Kept {
    card: Option<Card>,
    /// The passes until the file that has just opened scrolls into sight: the sheet first grows
    /// with it.
    fresh: u8,
    /// The list of movements was asked for from the top of the page.
    to_movements: bool,
}

/// Where a press leads.
#[derive(Default)]
struct Leads {
    /// The row pressed: it opens its file, or closes it.
    card: Option<Card>,
    /// The list of movements, open at the strongest.
    movements: Option<usize>,
    law: Option<usize>,
    group: Option<&'static str>,
    monuments: bool,
    /// A group taken into the government or sent away from it.
    command: Option<GameCommand>,
    /// The page itself was drawn, with the files.
    drawn: bool,
}

/// The row of the open file, and where the file ends.
#[derive(Clone, Copy, Debug)]
struct Open {
    card: Card,
    row: egui::Rect,
    bottom: f32,
}

/// What [`Held`] shows of a row.
#[derive(Default)]
struct HeldWords {
    name: String,
    side: String,
    value: String,
    link: String,
    path: String,
}

impl HeldWords {
    fn held(&self) -> Held<'_> {
        Held {
            name: &self.name,
            side: &self.side,
            value: &self.value,
            link: [&self.link, &self.path],
        }
    }
}

/// Whether the screen has room for larger letters and every row.
fn tall(ui: &Ui) -> bool {
    fits_content(ui.ctx())
}

/// What the legitimacy, the regime and the vote read stays while the page scrolls.
pub fn head(ui: &mut Ui, cx: &mut TabContext<'_>) {
    ui.scope(|ui| {
        // In line with the page, which leaves its scroll bar room.
        ui.set_max_width(ui.available_width() - SCROLL_GUTTER);
        on_page(ui, cx, |page, ui, leads| page.top(ui, leads));
    });
}

/// How much of the page [`foot`] keeps at the bottom: the line of a law asked for.
pub fn foot_height(ui: &Ui, cx: &TabContext<'_>) -> f32 {
    let view = Catalogue::shared().and_then(|c| c.country(cx.tag, cx.snap.laws.as_deref()));
    match view {
        Some(view) if !pending(ui, cx, &view).is_empty() => FOOT_H + space::SM,
        _ => 0.0,
    }
}

pub fn foot(ui: &mut Ui, cx: &mut TabContext<'_>) {
    on_page(ui, cx, |page, ui, leads| page.foot(ui, leads));
}

/// The laws asked for: those the simulation holds, and the one it has not taken in yet.
fn pending(ui: &Ui, cx: &TabContext<'_>, view: &LawsView) -> Vec<usize> {
    let mut all: Vec<usize> = (view.live().into_iter())
        .flat_map(|l| &l.pending)
        .map(|&l| usize::from(l))
        .collect();
    let sent = super::laws::sent(ui.ctx(), cx.tag, cx.snap);
    all.extend(sent.filter(|l| !all.contains(l)));
    all
}

/// The height the whole page took when it was last drawn: what the sheet follows on a tall screen.
pub fn content_height(ctx: &egui::Context) -> Option<f32> {
    ctx.data(|d| d.get_temp(egui::Id::unique("governing-height")))
}

/// Whether the sheet is as tall as what it holds, instead of all the height the screen leaves.
pub fn fits_content(ctx: &egui::Context) -> bool {
    ctx.content_rect().height() >= ROOMY_H
}

pub fn show(ui: &mut Ui, cx: &mut TabContext<'_>) {
    if Catalogue::shared()
        .and_then(|c| c.country(cx.tag, cx.snap.laws.as_deref()))
        .is_none()
    {
        bf_ui_kit::muted(ui, &cx.i18n.tr("laws-missing"));
        return;
    }
    let top = ui.cursor().top();
    on_page(ui, cx, |page, ui, leads| {
        ui.spacing_mut().item_spacing = egui::vec2(space::SM, space::SM);
        let width = ui.available_width();
        if width >= THREE_W {
            // Two gaps around each divider, and the dividers.
            let room = width - 2.0 * (2.0 * space::LG + 1.0);
            let left = ui.max_rect().left();
            let mut x = left;
            let mut lines = Vec::new();
            let mut bottom = ui.cursor().top();
            let from = bottom;
            for (k, part) in THREE.iter().enumerate() {
                let w = part * room;
                let place = egui::Rect::from_min_size(egui::pos2(x, from), egui::vec2(w, 0.0));
                let mut col = ui.new_child(
                    egui::UiBuilder::new()
                        .id_salt(("governing-column", k))
                        .max_rect(place)
                        .layout(egui::Layout::top_down(egui::Align::Min)),
                );
                col.set_width(w);
                match k {
                    0 => {
                        page.building(&mut col, BUILDING_W);
                        page.seat(&mut col, leads);
                    }
                    1 => page.groups(&mut col, leads),
                    _ => page.movements(&mut col, true, leads),
                }
                bottom = bottom.max(col.min_rect().bottom());
                x += w + space::LG;
                if k < 2 {
                    lines.push(x);
                    x += 1.0 + space::LG;
                }
            }
            let all =
                egui::Rect::from_min_max(egui::pos2(left, from), egui::pos2(left + width, bottom));
            ui.allocate_rect(all, egui::Sense::hover());
            // Down to the end of the sheet, however short the page.
            let down = from..=bottom.max(ui.clip_rect().bottom());
            for x in lines {
                dossier::divider_v(ui, x, down.clone());
            }
        } else {
            page.seat(ui, leads);
            page.building(ui, BUILDING_SLIM_W);
            bf_ui_kit::gap(ui, space::SM);
            // What they come to stands just above, among the parts.
            page.movements(ui, false, leads);
            bf_ui_kit::gap(ui, space::SM);
            page.groups(ui, leads);
        }
        page.hold(ui, leads);
    });
    let height = ui.min_rect().bottom() - top;
    let id = egui::Id::unique("governing-height");
    ui.data_mut(|d| d.insert_temp(id, height));
}

/// Draws a part of the page and follows what was pressed in it.
fn on_page(ui: &mut Ui, cx: &mut TabContext<'_>, add: impl FnOnce(&Page<'_>, &mut Ui, &mut Leads)) {
    let Some(view) = Catalogue::shared().and_then(|c| c.country(cx.tag, cx.snap.laws.as_deref()))
    else {
        return;
    };
    let id = egui::Id::unique(("governing-card", cx.tag));
    let board = view.live().and_then(|l| l.board.as_ref());
    let mut kept: Kept = ui.data(|d| d.get_temp(id)).unwrap_or_default();
    kept.card = kept.card.filter(|card| match card {
        Card::Head => board.is_some_and(|b| b.head.is_some()),
        Card::Group(_) => true,
        // A movement that lost all of its people has no file.
        Card::Movement(k) => support(&view, *k).is_some(),
    });
    let page = Page {
        i18n: cx.i18n,
        view: &view,
        board,
        tag: cx.tag,
        date: cx.snap.date,
        pending: pending(ui, cx, &view),
        kept,
        open: Cell::new(None),
    };
    let mut leads = Leads::default();
    let roomy = tall(ui) && ui.available_width() >= THREE_W;
    bf_ui_kit::roomy(ui, roomy, |ui| add(&page, ui, &mut leads));
    let card = match (leads.movements, leads.card) {
        (Some(kind), _) => Some(Card::Movement(kind)),
        // The same row again closes the file.
        (None, Some(card)) => (Some(card) != kept.card).then_some(card),
        (None, None) => kept.card,
    };
    let pressed = leads.card.is_some() || leads.movements.is_some();
    // The head and the foot are drawn beside the page, which is the one that scrolls to a file.
    if pressed || leads.drawn {
        let next = if pressed {
            Kept {
                card,
                fresh: if card.is_some() { 2 } else { 0 },
                to_movements: leads.movements.is_some(),
            }
        } else {
            let fresh = kept.fresh.saturating_sub(1);
            Kept {
                card,
                fresh,
                to_movements: kept.to_movements && fresh > 0,
            }
        };
        if next.fresh > 0 {
            ui.ctx().request_repaint();
        }
        ui.data_mut(|d| d.insert_temp(id, next));
    }
    if let Some(key) = leads.group {
        super::laws::open_group(ui.ctx(), cx, key);
        *cx.goto = Some(Tab::Laws);
    }
    if let Some(law) = leads.law {
        super::laws::open_law(ui.ctx(), cx.tag, view.law_group(law), law);
        *cx.goto = Some(Tab::Laws);
    }
    *cx.open_monuments |= leads.monuments;
    cx.commands.extend(leads.command);
}

/// The name of the side a group is on.
fn side_key(within: bool) -> &'static str {
    if within {
        "governing-inside"
    } else {
        "governing-outside"
    }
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
    /// The laws asked for.
    pending: Vec<usize>,
    kept: Kept,
    open: Cell<Option<Open>>,
}

impl Page<'_> {
    fn tr(&self, key: &str) -> String {
        self.i18n.tr(key)
    }

    fn say(&self, key: &str, name: &'static str, value: String) -> String {
        self.i18n.tr_args(key, &[(name, Arg::String(value))])
    }

    /// Per mille as a percentage, always with its decimal: shares stand in a column.
    fn pct(&self, per_mille: i32) -> String {
        let value = self.i18n.decimal(f64::from(per_mille) / 10.0, 1);
        pct_text(self.i18n, value)
    }

    /// Per mille of the legitimacy, with its sign.
    fn pp(&self, per_mille: i32) -> String {
        let value = f64::from(per_mille.abs()) / 10.0;
        let value = self.i18n.decimal(value, 1);
        let sign = ["−", "", "+"][(per_mille.signum() + 1) as usize];
        self.say("governing-points", "value", format!("{sign}{value}"))
    }

    fn law_name(&self, law: usize) -> String {
        self.tr(&format!("law-{}", self.view.law_key(law)))
    }

    /// A law as the place it is in: "Leis › Trabalho livre".
    fn law_path(&self, law: usize) -> String {
        self.say("governing-in-laws", "name", self.law_name(law))
    }

    fn law_group_name(&self, law: usize) -> String {
        let group = self.view.law_group(law);
        self.tr(&format!("law-group-{}", self.view.group_key(group)))
    }

    fn group_name(&self, group: usize) -> String {
        self.tr(&format!("ig-{}", self.view.interest_group_key(group)))
    }

    fn day(&self, (year, month, day): (i32, u8, u8)) -> String {
        self.date(Date::new(year, month, day))
    }

    /// A date that never breaks in two lines.
    fn date(&self, date: Date) -> String {
        date_short(self.i18n, date).replace(' ', "\u{a0}")
    }

    fn clout(&self, group: usize) -> i32 {
        i32::from(self.view.clout(group).unwrap_or(0))
    }

    /// The groups from the strongest to the weakest.
    fn by_clout(&self) -> Vec<usize> {
        let mut all: Vec<usize> = (0..self.view.interest_group_count()).collect();
        all.sort_by_key(|&g| (std::cmp::Reverse(self.clout(g)), g));
        all
    }

    fn picked(&self, card: Card) -> bool {
        self.kept.card == Some(card)
    }

    /// The file of `card` under its `row`, just drawn, while it is the one open.
    fn under(&self, ui: &mut Ui, card: Card, row: egui::Rect, leads: &mut Leads) {
        if !self.picked(card) {
            return;
        }
        let drawn = opened(ui, |ui| {
            ui.spacing_mut().item_spacing.y = space::XS;
            match card {
                Card::Head => self.head_file(ui),
                Card::Group(g) => self.group_file(ui, g, leads),
                Card::Movement(k) => self.movement_file(ui, k),
            }
        });
        let bottom = drawn.response.rect.bottom();
        self.open.set(Some(Open { card, row, bottom }));
        if self.kept.fresh != 1 || self.kept.to_movements {
            return;
        }
        // Clear of the fade at the head and at the foot of the page.
        let view = ui.clip_rect();
        let (from, to) = (row.top() - dossier::CLEAR, bottom + dossier::CLEAR);
        let up = if to - from > view.height() {
            // No room for both: the file from its start, right under the head that stays.
            let words = self.held_words(card);
            let height = words.held().height(ui, row.width());
            (row.bottom() - height).max(row.top() + 1.0) - view.top()
        } else if to > view.bottom() {
            to - view.bottom()
        } else {
            (from - view.top()).min(0.0)
        };
        if up != 0.0 {
            ui.scroll_with_delta(egui::vec2(0.0, -up));
        }
    }

    /// What the row of `card` keeps in sight at the top of the page.
    fn held_words(&self, card: Card) -> HeldWords {
        match card {
            Card::Head => {
                let head = self.board.and_then(|b| b.head.as_ref());
                HeldWords {
                    name: head.map_or(String::new(), |h| h.name.clone()),
                    side: self.tr("history-character-head"),
                    ..Default::default()
                }
            }
            Card::Group(g) => {
                let board = self.board.filter(|b| b.cabinet.is_some());
                HeldWords {
                    name: self.group_name(g),
                    side: board.map_or(String::new(), |b| self.tr(side_key(b.governs(g)))),
                    value: self.pct(self.clout(g)),
                    ..Default::default()
                }
            }
            Card::Movement(k) => {
                let law = self.view.asked_by(k);
                let wants = self.wants(k);
                let (side, link) = match law {
                    Some(_) => (String::new(), wants),
                    None => (wants, String::new()),
                };
                HeldWords {
                    name: movement_name(self.i18n, self.view, k),
                    side,
                    value: self.taken(self.board.and_then(|b| b.mobilized(k))),
                    link,
                    path: law.map_or(String::new(), |l| self.law_path(l)),
                }
            }
        }
    }

    /// The row of the open file at the top of the page, while its file goes on under it.
    fn hold(&self, ui: &mut Ui, leads: &mut Leads) {
        leads.drawn = true;
        let Some(Open { card, row, bottom }) = self.open.get() else {
            return;
        };
        let Some(held) = self.held_words(card).held().show(ui, row, bottom) else {
            return;
        };
        if held.link.is_some_and(|l| l.clicked()) {
            if let Card::Movement(k) = card {
                leads.law = self.view.asked_by(k);
            }
        } else if held.row.clicked() {
            leads.card = Some(card);
        }
    }

    // -----------------------------------------------------------------------------------------
    // The seat of government

    /// The seat of government.
    fn building(&self, ui: &mut Ui, most: f32) {
        let building = match self.tag {
            "GBR" => Engraving::Westminster,
            "GER" => Engraving::Reichstag,
            _ => Engraving::Parliament,
        };
        engraving(ui, building, most);
    }

    /// A law group and what is in force of it, which leads to the group in the Laws folder.
    fn law_row(
        &self,
        ui: &mut Ui,
        name: &str,
        value: &str,
        group: &str,
        tip: &str,
    ) -> egui::Response {
        let path = self.tr(&format!("law-group-{group}"));
        let path = self.say("governing-in-laws", "name", path);
        let tip = if tip.is_empty() {
            path
        } else {
            format!("{path}\n{tip}")
        };
        part_row(ui, name, value, true, &tip)
    }

    /// The legitimacy, the day it is of and, in a country that may fall into a civil war, how far it
    /// is from it.
    fn level(&self, ui: &mut Ui) {
        let Some(now) = self.view.live().map(|l| i32::from(l.legitimacy)) else {
            return;
        };
        let label = self.tr("tile-legitimacy");
        let value = self.pct(now);
        let seal = self.board.map_or(String::new(), |b| {
            self.say("governing-measured", "date", self.day((b.year, 1, 1)))
        });
        let mut tip = self.tr("governing-legitimacy-tip");
        if let Some(u) = self.board.and_then(|b| b.unrest) {
            let args = [
                ("at", Arg::String(self.pct(u.legitimacy))),
                ("idle", Arg::String(self.pct(u.unemployment))),
            ];
            let feeds = self.i18n.tr_args("governing-unrest-tip", &args);
            tip = format!("{tip}\n{feeds}");
        }
        let civil = self.board.and_then(|b| b.civil.as_ref());
        let mark = civil.map(|civil| {
            tip = format!("{tip}\n{}", self.civil_tip(civil));
            let gap = f64::from((now - civil.at).max(0)) / 10.0;
            let stands = if now > civil.at {
                let gap = self.i18n.decimal(gap, 1);
                self.say("governing-civil-war-above", "gap", gap)
            } else {
                self.tr("governing-civil-war-reached")
            };
            // Both limits: near one of them alone is not near a war.
            let args = [
                ("at", Arg::String(self.pct(civil.at))),
                ("stands", Arg::String(stands)),
                ("mark", Arg::String(self.pct(civil.mark))),
                ("now", Arg::String(self.pct(civil.support))),
            ];
            let at = f64::from(civil.at) / 1000.0;
            (at, self.i18n.tr_args("governing-civil-war", &args))
        });
        let _ = Level {
            label: &label,
            value: &value,
            seal: &seal,
            now: f64::from(now) / 1000.0,
            mark: (mark.as_ref()).map(|(at, text)| (*at, text.as_str())),
            warns: civil.is_some_and(|c| c.backed() || now <= c.at),
            tip: &tip,
        }
        .show(ui);
    }

    /// All the civil war asks for (`war::civil`), with where the movement stands.
    fn civil_tip(&self, civil: &Civil) -> String {
        let args = [
            ("at", Arg::String(self.pct(civil.at))),
            ("mark", Arg::String(self.pct(civil.mark))),
            ("now", Arg::String(self.pct(civil.support))),
            (
                "movement",
                Arg::String(movement_name(self.i18n, self.view, civil.movement)),
            ),
            (
                "regime",
                Arg::String(self.law_name(usize::from(civil.regime))),
            ),
        ];
        self.i18n.tr_args("governing-civil-war-tip", &args)
    }

    /// The strongest movement of those the legitimacy was measured with.
    fn strongest(&self, board: &Board) -> Option<usize> {
        let mut all = self.ranked(board).into_iter();
        let found = all.find(|(_, m)| m.is_some_and(|m| m.share > 0 && !m.weekly));
        found.map(|(kind, _)| kind)
    }

    /// What stays in sight over the page: the legitimacy, and beside it the regime and the vote.
    fn top(&self, ui: &mut Ui, leads: &mut Leads) {
        // The number of the one stands clear of the names of the other.
        let gap = std::mem::replace(&mut ui.spacing_mut().item_spacing.x, space::XL);
        bf_ui_kit::columns(ui, 2, |cols| {
            for col in &mut *cols {
                col.spacing_mut().item_spacing.x = gap;
            }
            self.level(&mut cols[0]);
            let ui = &mut cols[1];
            ui.spacing_mut().item_spacing.y = space::XXS;
            let form = (0..self.view.group_count())
                .find(|&g| self.view.group_key(g) == bf_sim::politics::GOVERNMENT_GROUP)
                .and_then(|g| self.view.in_force(g));
            if let Some(law) = form {
                let group = bf_sim::politics::GOVERNMENT_GROUP;
                let name = self.tr("governing-regime");
                let row = self.law_row(ui, &name, &self.law_name(law), group, "");
                if row.clicked() || keys::single(ui, "governing.form", 'F', row.rect) {
                    leads.group = Some(group);
                }
            }
            let Some(board) = self.board else { return };
            let name = self.tr("law-group-franchise");
            let value = self.say("governing-of-adults", "value", self.pct(board.franchise));
            let tip = self.tr("governing-vote-tip");
            let vote = self.law_row(ui, &name, &value, "franchise", &tip);
            if vote.clicked() || keys::single(ui, "governing.vote", 'S', vote.rect) {
                leads.group = Some("franchise");
            }
        });
        ui.spacing_mut().item_spacing.x = gap;
        bf_ui_kit::divider(ui);
    }

    /// What the legitimacy is the sum of, and who heads the government.
    fn seat(&self, ui: &mut Ui, leads: &mut Leads) {
        let Some(board) = self.board else {
            bf_ui_kit::small(ui, &self.tr("governing-unmeasured"));
            return;
        };
        self.parts(ui, board, leads);
        bf_ui_kit::gap(ui, space::XS);
        let office = self.tr("history-character-head");
        if let Some(head) = &board.head {
            // In office since the day history gives: the game did not choose this person.
            let since = head.since.map(|(y, m, d)| Date::new(y, m, d));
            let historical = since.is_some() && since == head.history;
            let seal = if historical {
                self.tr("governing-historical")
            } else {
                String::new()
            };
            let person = Person {
                office: &office,
                name: &head.name,
                seal: &seal,
                picked: self.picked(Card::Head),
                tip: "",
            }
            .show(ui);
            if person.clicked() || keys::single(ui, "governing.head", 'N', person.rect) {
                leads.card = Some(Card::Head);
            }
            self.under(ui, Card::Head, person.rect, leads);
        } else if board.heads {
            part_row(ui, &office, NONE, false, &self.tr("governing-no-head-tip"));
        }
    }

    /// The parts of the legitimacy, from the whole down to the ceiling where it cuts.
    fn parts(&self, ui: &mut Ui, board: &Board, leads: &mut Leads) {
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = space::XXS;
            let base = self.tr("governing-part-base");
            part_row(
                ui,
                &base,
                &self.pct(1000),
                false,
                &self.tr("governing-parts-tip"),
            );
            let strongest = self.strongest(board);
            let name = self.tr("governing-movements");
            let tip = self.tr("governing-part-movements-tip");
            let value = self.pp(-board.movements);
            let row = part_row(ui, &name, &value, strongest.is_some(), &tip);
            if let Some(kind) = strongest
                && (row.clicked() || keys::single(ui, "governing.part.movements", 'P', row.rect))
            {
                leads.movements = Some(kind);
            }
            if let Some(adds) = board.head_adds.filter(|v| *v != 0) {
                let name = self.tr("history-character-head");
                let tip = self.tr("governing-part-head-tip");
                part_row(ui, &name, &self.pp(adds), false, &tip);
            }
            if let Some(adds) = board.monuments {
                let name = self.tr("governing-monuments");
                let path = self.tr("governing-in-agendas");
                let tip = format!("{path}\n{}", self.tr("governing-part-monuments-tip"));
                let row = part_row(ui, &name, &self.pp(adds), true, &tip);
                if row.clicked() || keys::single(ui, "governing.part.monuments", 'Q', row.rect) {
                    leads.monuments = true;
                }
            }
            if board.sales != 0 {
                let name = self.tr("governing-part-sales");
                let tip = self.tr("governing-part-sales-tip");
                part_row(ui, &name, &self.pp(board.sales), false, &tip);
            }
            if let Some(lost) = board.strike {
                let name = self.tr("governing-part-strike");
                let tip = self.tr("governing-part-strike-tip");
                part_row(ui, &name, &self.pp(-lost), false, &tip);
            }
            if let Some(lost) = board.decree.filter(|v| *v != 0) {
                let name = self.tr("decree-title");
                let tip = self.tr("governing-part-decree-tip");
                part_row(ui, &name, &self.pp(-lost), false, &tip);
            }
            if board.broken != 0 {
                let name = self.tr("house-broken");
                let tip = self.tr("house-broken-tip");
                part_row(ui, &name, &self.pp(-board.broken), false, &tip);
            }
            // The sum closes on the figure above it.
            let cut = board.cut();
            if cut < 0 {
                let name = self.tr("governing-part-ceiling");
                part_row(ui, &name, &self.pp(cut), false, "");
            } else if cut > 0 {
                let name = self.tr("governing-part-floor");
                part_row(ui, &name, &self.pp(cut), false, "");
            }
            if board.since() != 0 {
                let name = self.tr("governing-part-since");
                let tip = self.tr("governing-part-since-tip");
                part_row(ui, &name, &self.pp(board.since()), false, &tip);
            }
        });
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
        // One scale for every bar.
        let most = all.first().map_or(0, |&g| self.clout(g));
        let full = if most > FULL { 1000 } else { FULL };
        let tip = self.say("governing-force-tip", "full", self.pct(full));
        let title = self.say("governing-force-on", "date", self.day((board.year, 1, 1)));
        bf_ui_kit::noted(ui, &tip, |ui| bf_ui_kit::small(ui, &title));
        let row = |ui: &mut Ui, g: usize, within: Option<bool>, leads: &mut Leads| {
            let key = self.view.interest_group_key(g);
            let response = Standing {
                name: &self.group_name(g),
                value: &self.pct(self.clout(g)),
                amount: f64::from(self.clout(g)),
                full: f64::from(full),
                within,
                picked: self.picked(Card::Group(g)),
                tip: &self.tr(&format!("ig-{key}-desc")),
            }
            .show(ui);
            let id = format!("governing.group.{key}");
            if response.clicked() || keys::item(ui, 'H', id, key, response.rect) {
                leads.card = Some(Card::Group(g));
            }
            self.under(ui, Card::Group(g), response.rect, leads);
        };
        let every = tall(ui);
        let block = |ui: &mut Ui, of: &[usize], within: Option<bool>, leads: &mut Leads| {
            ui.spacing_mut().item_spacing.y = space::XXS;
            if of.is_empty() {
                bf_ui_kit::small(ui, &self.tr("governing-no-group"));
                return;
            }
            // The first always shows, and never one alone is folded (C4).
            let cut = of.partition_point(|&g| self.clout(g) >= SMALL_GROUP).max(1);
            // Nor those in government, nor any where there is room for all.
            let whole = of.len() - cut < 2 || within == Some(true) || every;
            let cut = if whole { of.len() } else { cut };
            let (shown, rest) = of.split_at(cut);
            for &g in shown {
                row(ui, g, within, leads);
            }
            if rest.is_empty() {
                return;
            }
            let sum = rest.iter().map(|&g| self.clout(g)).sum();
            let args = [
                ("n", Arg::Num(rest.len() as f64)),
                ("value", Arg::String(self.pct(sum))),
            ];
            let title = self.i18n.tr_args("governing-others", &args);
            let side = "out";
            let path = format!("governing.groups.{side}");
            let mut fold = collapse(ui, &path, &title);
            if keys::item(ui, 'I', path, side, fold.rect) {
                fold.toggle(ui.ctx());
            }
            if fold.open {
                for &g in rest {
                    row(ui, g, within, leads);
                }
            }
        };
        let Some(cabinet) = &board.cabinet else {
            block(ui, &all, None, leads);
            return;
        };
        let (inside, outside): (Vec<usize>, Vec<usize>) =
            all.iter().partition(|&&g| board.governs(g));
        let sums = [&inside, &outside].map(|of| of.iter().map(|&g| self.clout(g)).sum::<i32>());
        let names = [true, false].map(|within| self.tr(side_key(within)));
        two_sides(ui, [&names[0], &names[1]], sums.map(f64::from), "");
        // Of the government as a whole, so by the strip and in no group's file.
        let formed = self.say("governing-formed", "date", self.date(cabinet.since));
        bf_ui_kit::noted(ui, &self.tr("governing-formed-tip"), |ui| {
            bf_ui_kit::small(ui, &formed)
        });
        match self.view.house() {
            Some(house) => self.votes(ui, house),
            None => {
                bf_ui_kit::small(ui, &self.tr("governing-no-effect"));
            }
        }
        for (k, of) in [inside, outside].iter().enumerate() {
            bf_ui_kit::gap(ui, space::XS);
            block_head(ui, &names[k], &self.pct(sums[k]), "");
            block(ui, of, Some(k == 0), leads);
        }
    }

    /// The votes the government has in the house and what it lacks to half of it.
    fn votes(&self, ui: &mut Ui, house: &Chamber) {
        let percent = |v: i32| law_votes::percent(self.i18n, v);
        let tip = if house.sourced {
            "house-share-sourced-tip"
        } else {
            "house-share-tip"
        };
        let value = if house.share >= HALF {
            percent(house.share)
        } else {
            let args = [
                ("value", Arg::String(percent(house.share))),
                ("missing", Arg::String(percent(HALF - house.share))),
            ];
            self.i18n.tr_args("house-share-short", &args)
        };
        let label = self.tr("house-share");
        bf_ui_kit::stat_line(ui, &label, &value, &self.tr(tip));
        let owed = house.promises.len();
        if owed > 0 {
            let args = [
                ("n", Arg::Num(owed as f64)),
                ("most", Arg::Num(house.most as f64)),
            ];
            let value = self.i18n.tr_args("house-promises-of", &args);
            let tip = self.tr("house-promises-tip");
            bf_ui_kit::stat_line(ui, &self.tr("house-promises"), &value, &tip);
        }
    }

    /// What the house has with group `g`: its part of the government, what is owed to it and what
    /// it holds against the government.
    fn seat_of(&self, ui: &mut Ui, g: usize, leads: &mut Leads) {
        let Some(house) = self.view.house() else {
            return;
        };
        for p in house.owed(g) {
            let text = law_votes::owed(self.i18n, self.view, p);
            bf_ui_kit::noted(ui, &self.tr("house-broken-tip"), |ui| {
                bf_ui_kit::small(ui, &text)
            });
        }
        let command = |on: bool| GameCommand::SetPartner {
            tag: self.tag.to_owned(),
            group: g as u16,
            on,
        };
        if house.is_partner(g) {
            let label = self.tr("house-dismiss");
            let button = Button::ghost(&label).size(ButtonSize::Small).show(ui);
            let pressed = keys::single(ui, "governing.dismiss", 'U', button.rect);
            if button.clicked() || pressed {
                leads.command = Some(command(false));
            }
            let tip = if house.owed(g).next().is_some() {
                "house-dismiss-owed-tip"
            } else {
                "house-dismiss-tip"
            };
            button.on_hover_text(bf_ui_kit::tooltip_text(&self.tr(tip)));
        }
        match house.joins.get(g).and_then(Option::as_ref) {
            None => {}
            Some(Join::Not(no)) => {
                bf_ui_kit::small(ui, &law_votes::refusal(self.i18n, *no));
            }
            Some(Join::At(price)) => {
                let full = price.is_some() && house.promises.len() >= house.most;
                let label = match price {
                    Some(o) => {
                        let what = law_votes::offer_name(self.i18n, self.view, *o);
                        self.say("house-invite-at", "price", what)
                    }
                    None => self.tr("house-invite"),
                };
                let button = Button::secondary(&label)
                    .size(ButtonSize::Small)
                    .enabled(!full)
                    .show(ui);
                let pressed = !full && keys::single(ui, "governing.invite", 'U', button.rect);
                if button.clicked() || pressed {
                    leads.command = Some(command(true));
                }
                let tip = if full {
                    "house-no-too-many"
                } else {
                    "house-invite-tip"
                };
                button.on_hover_text(bf_ui_kit::tooltip_text(&self.tr(tip)));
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

    /// What a movement takes from the legitimacy measured; nothing yet, for one that counts only from
    /// the next measure.
    fn taken(&self, m: Option<&Mobilized>) -> String {
        match m {
            Some(m) if m.weekly => NONE.to_owned(),
            m => self.pp(-m.map_or(0, |m| m.cost)),
        }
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

    fn movements(&self, ui: &mut Ui, total: bool, leads: &mut Leads) {
        let title = dossier::section(ui, &self.tr("governing-movements"));
        if self.kept.to_movements && self.kept.fresh == 1 {
            title.scroll_to_me(Some(egui::Align::TOP));
        }
        let Some(board) = self.board else {
            bf_ui_kit::small(ui, &self.tr("governing-unmeasured"));
            return;
        };
        let all = self.ranked(board);
        if all.is_empty() {
            bf_ui_kit::small(ui, &self.tr("governing-no-movement"));
            return;
        }
        ui.spacing_mut().item_spacing.y = space::XXS;
        let day = self.say(
            "governing-measured-on",
            "date",
            self.day((board.year, 1, 1)),
        );
        bf_ui_kit::small(ui, &day);
        let name = self.tr("governing-taken");
        let tip = self.tr("governing-part-movements-tip");
        let taken = if total {
            self.pp(-board.movements)
        } else {
            String::new()
        };
        block_head(ui, &name, &taken, &tip);
        let row = |ui: &mut Ui, (kind, m): (usize, Option<&Mobilized>), leads: &mut Leads| {
            let key = self.view.movement_key(kind);
            let law = self.view.asked_by(kind);
            let mut wants = self.wants(kind);
            if m.is_some_and(|m| m.weekly && m.cost > 0) {
                let from = self.day((board.year + 1, 1, 1));
                let cost = self.pp(-m.map_or(0, |m| m.cost));
                let args = [("date", Arg::String(from)), ("value", Arg::String(cost))];
                let later = self.i18n.tr_args("governing-counts-on", &args);
                wants = format!("{wants} · {later}");
            }
            let path = law.map_or(String::new(), |l| self.law_path(l));
            let asked = Asking {
                name: &movement_name(self.i18n, self.view, kind),
                value: &self.taken(m),
                wants: &wants,
                leads: law.is_some(),
                path: &path,
                picked: self.picked(Card::Movement(kind)),
                tip: &self.tr(&format!("movement-{key}-desc")),
            }
            .show(ui);
            if let (Some(link), Some(law)) = (&asked.wants, law) {
                let id = format!("governing.asked.{key}");
                if link.clicked() || keys::item(ui, 'U', id, key, link.rect) {
                    leads.law = Some(law);
                }
            }
            let id = format!("governing.movement.{key}");
            if asked.row.clicked() || keys::item(ui, 'K', id, key, asked.row.rect) {
                leads.card = Some(Card::Movement(kind));
            }
            self.under(ui, Card::Movement(kind), asked.row.rect, leads);
        };
        // Those that take something; the others in a line that opens, but never one alone (C4).
        let active = all.partition_point(|(_, m)| m.is_some_and(|m| m.share > 0));
        let cut = if all.len() - active < 2 {
            all.len()
        } else {
            active
        };
        for &m in &all[..cut] {
            row(ui, m, leads);
        }
        if cut < all.len() {
            let n = [("n", Arg::Num((all.len() - cut) as f64))];
            let title = self.i18n.tr_args("governing-quiet", &n);
            let mut fold = collapse(ui, "governing.quiet", &title);
            if keys::single(ui, "governing.quiet", 'Y', fold.rect) {
                fold.toggle(ui.ctx());
            }
            if fold.open {
                for &m in &all[cut..] {
                    row(ui, m, leads);
                }
            }
        }
    }

    // -----------------------------------------------------------------------------------------
    // The files

    /// A line of a file; an empty `tip` key for none.
    fn line(&self, ui: &mut Ui, label: &str, value: &str, tip: &str) {
        let tip = if tip.is_empty() {
            String::new()
        } else {
            self.tr(tip)
        };
        part_row(ui, &self.tr(label), value, false, &tip);
    }

    fn head_file(&self, ui: &mut Ui) {
        let Some((board, head)) = self.board.and_then(|b| Some((b, b.head.as_ref()?))) else {
            return;
        };
        let since = head.since.map(|(y, m, d)| Date::new(y, m, d));
        if let Some(since) = since {
            self.line(ui, "governing-since-label", &self.date(since), "");
        }
        if let Some(year) = head.adds_from {
            let from = self.day((year, 1, 1));
            bf_ui_kit::small(ui, &self.say("governing-adds-from", "date", from));
        } else if let Some(adds) = board.head_adds {
            let tip = "governing-part-head-tip";
            self.line(ui, "governing-adds", &self.pp(adds), tip);
            if board.head_worth() != adds {
                let worth = self.pp(board.head_worth());
                self.line(ui, "governing-worth", &worth, "governing-worth-tip");
            }
        }
    }

    fn group_file(&self, ui: &mut Ui, g: usize, leads: &mut Leads) {
        let key = self.view.interest_group_key(g);
        bf_ui_kit::small(ui, &self.tr(&format!("ig-{key}-desc")));
        self.seat_of(ui, g, leads);
        let Some(board) = self.board else { return };
        if let Some(leader) = board.leaders.get(g).cloned().flatten() {
            self.line(ui, "governing-leader", &leader, "");
        }
        if let Some(w) = board.weights.get(g) {
            let tip = "governing-weight-tip";
            self.line(ui, "governing-of-people", &self.pct(w.people), tip);
            self.line(ui, "governing-of-income", &self.pct(w.income), tip);
        }
        if let Some(cabinet) = &board.cabinet {
            // Nothing changed for it: no line that says nothing.
            if let Some(moved) = cabinet.moved.get(g).filter(|v| **v != 0) {
                let value = self.signed(i64::from(*moved));
                let value = self.say("governing-laws-points", "value", value);
                let name = self.say("governing-balance", "date", self.date(cabinet.since));
                let tip = self.tr("governing-balance-tip");
                part_row(ui, &name, &value, false, &tip);
            }
        }
        let sides = ["governing-wants-most", "governing-rejects-most"];
        for ((k, laws), title) in (self.view.wants(g, WANTS).into_iter().enumerate()).zip(sides) {
            if laws.is_empty() {
                continue;
            }
            bf_ui_kit::gap(ui, space::XS);
            bf_ui_kit::noted(ui, &self.tr("governing-wants-tip"), |ui| {
                bf_ui_kit::small(ui, &self.tr(title))
            });
            for (law, total) in laws {
                let value = self.signed(total);
                // The law in force, which this one would take the place of.
                let now = self.view.in_force(self.view.law_group(law));
                let now = now.map_or(String::new(), |now| {
                    self.say("governing-in-force-now", "name", self.law_name(now))
                });
                let tip = format!(
                    "{} › {}\n{now}",
                    self.law_group_name(law),
                    self.law_name(law)
                );
                let tip = self.say("governing-in-laws", "name", tip);
                let row = part_row(ui, &self.law_name(law), &value, true, &tip);
                let id = format!("governing.want.{k}.{}", self.view.law_key(law));
                if row.clicked() || keys::item(ui, 'W', id, self.view.law_key(law), row.rect) {
                    leads.law = Some(law);
                }
            }
        }
        bf_ui_kit::gap(ui, space::XS);
        if self.view.house().is_none() {
            bf_ui_kit::noted(ui, &self.tr("governing-wants-tip"), |ui| {
                bf_ui_kit::small(ui, &self.tr("governing-no-effect"))
            });
        }
    }

    /// Points with their sign, as the Laws folder writes them.
    fn signed(&self, points: i64) -> String {
        super::laws::points(self.i18n, points)
    }

    fn movement_file(&self, ui: &mut Ui, kind: usize) {
        let key = self.view.movement_key(kind);
        bf_ui_kit::small(ui, &self.tr(&format!("movement-{key}-desc")));
        let mobilized = self.board.and_then(|b| b.mobilized(kind));
        let backed = support(self.view, kind).map(i32::from);
        let civil = (self.board.and_then(|b| b.civil.as_ref())).filter(|c| c.movement == kind);
        if let Some(civil) = civil {
            let gap = f64::from((civil.mark - civil.support).max(0)) / 10.0;
            let args = [
                ("at", Arg::String(self.pct(civil.mark))),
                ("gap", Arg::String(self.i18n.decimal(gap, 1))),
            ];
            let key = if civil.backed() {
                "governing-civil-war-support-now"
            } else {
                "governing-civil-war-support"
            };
            let mark = self.i18n.tr_args(key, &args);
            let _ = Level {
                label: &self.tr("governing-support"),
                value: &self.pct(civil.support),
                seal: "",
                now: f64::from(civil.support) / 1000.0,
                mark: Some((f64::from(civil.mark) / 1000.0, &mark)),
                warns: civil.backed(),
                tip: &self.civil_tip(civil),
            }
            .show(ui);
        }
        // Where everybody may join, the two are one number.
        let backed = backed.filter(|_| civil.is_none());
        if let Some(share) = backed.filter(|s| mobilized.is_none_or(|m| m.share != *s)) {
            let tip = "governing-support-tip";
            self.line(ui, "governing-support", &self.pct(share), tip);
        }
        match mobilized {
            Some(m) => {
                let label = if self.of_colonies(kind) {
                    "governing-mobilizes-colonies"
                } else {
                    "governing-mobilizes"
                };
                self.line(ui, label, &self.pct(m.share), "governing-mobilized-tip");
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
            self.line(ui, "governing-leader", &name, "");
        }
    }

    // -----------------------------------------------------------------------------------------
    // The law asked for

    fn foot(&self, ui: &mut Ui, leads: &mut Leads) {
        let Some(&law) = self.pending.first() else {
            return;
        };
        ui.horizontal(|ui| {
            ui.set_height(FOOT_H);
            ui.spacing_mut().item_spacing.x = space::MD;
            // A law asked for on one day is the one in force when the clock shows the next.
            let args = [
                ("law", Arg::String(self.law_name(law))),
                ("date", Arg::String(self.date(self.date.next_day()))),
                ("more", Arg::Num((self.pending.len() - 1) as f64)),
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
