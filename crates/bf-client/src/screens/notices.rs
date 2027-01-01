//! The notices over the map: puts into words what [`crate::notices`] read and hands it to the
//! stack of the kit. A notice only leads to a window; it never answers or orders for the player.

use bf_i18n::{Arg, I18n};
use bf_sim::borders::op::Operation;
use bf_sim::polity::Enactor;
use bf_sim::research::TechTree;
use bf_ui_kit::Icon;
use bf_ui_kit::notice_stack::{self, Act, Disc, Stack, Tone, Words};
use bf_ui_kit::tokens::space;
use egui::{Rect, Ui, pos2, vec2};
use laplace_schelling::calendar::Date;

use super::list_tools::ListTools;
use crate::characters_view::CharacterRole;
use crate::history_view::AlertKind;
use crate::journal;
use crate::keys::{self, id};
use crate::notices::{Event, Goto, Kind, Nature, Notice, Reader, Told, What};
use crate::sim::Snapshot;
use crate::text::{country_article, country_name, date_long, pct_text};
use crate::treaty_view::Request;
use crate::world::World;

/// Notices in sight on a narrow screen and on a wide one.
const ROOM: [usize; 2] = [4, 8];
const WIDE: f32 = 1500.0;
/// The least the gap between the two bars must have for the stack to lie there.
const LEAST: f32 = 96.0;
/// Lines the sheet of a notice of many things gives them.
const LINES: usize = 5;

/// The stack of the campaign on screen.
#[derive(Default)]
pub struct Notices {
    pub reader: Reader,
    stack: Stack,
    arrived: bool,
    /// The day, and the commands the simulation had answered, at the last reading.
    read: Option<(Date, u64)>,
}

/// What the words need.
#[derive(Clone, Copy)]
pub struct Source<'a> {
    pub i18n: &'a I18n,
    pub world: Option<&'a World>,
    pub tree: Option<&'a TechTree>,
}

impl Notices {
    /// Compares the game with the last look, once a day of the game and after each order
    /// (`answered`: `SimHandle::answered`). `proposals`: the others propose treaties.
    pub fn look(&mut self, snap: &Snapshot, answered: u64, proposals: bool) {
        let now = Some((snap.date, answered));
        if self.read != now {
            self.read = now;
            self.reader.look(snap, proposals, self.stack.open());
        }
    }

    /// Whether something came in sight since the last call.
    pub fn take_arrived(&mut self) -> bool {
        std::mem::take(&mut self.arrived)
    }

    pub fn is_open(&self) -> bool {
        self.stack.open()
    }

    pub fn close(&mut self) {
        self.stack.close();
    }

    /// Keeps the sheets in `room` ([`room`]).
    pub fn keep_to(&mut self, room: Option<Rect>) {
        self.stack.room = room;
    }

    /// Keeps the sheets under the `bars` and beside the open `window`, where there is room.
    pub fn keep_off(&mut self, bars: Vec<Rect>, window: Option<Rect>) {
        self.stack.bars = bars;
        self.stack.window = window;
    }

    /// Whether something with a day to answer was not looked at yet.
    pub fn stands(&self) -> bool {
        self.reader.notices().iter().any(Notice::stands)
    }

    /// Shows the stack in `dock`; what the player asked to see, if anything. `busy`, a screen that
    /// has no place for the stack, takes only what stands.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        dock: Rect,
        src: &Source<'_>,
        calm: bool,
        busy: bool,
    ) -> Option<Goto> {
        let i18n = src.i18n;
        // What presses is in sight whatever the room.
        let room = if busy {
            0
        } else {
            ROOM[usize::from(ui.ctx().content_rect().width() >= WIDE)]
        };
        let arrived = self.reader.arrivals(room);
        self.arrived |= !arrived.is_empty();
        let (notices, hidden) = self.reader.in_sight(room);
        let notices: Vec<&Notice> = (notices.iter()).filter(|n| !busy || n.stands()).collect();
        let discs: Vec<Disc> = notices.iter().map(|n| disc(src, n)).collect();
        let ways: Vec<Goto> = notices.iter().map(|n| n.goto().clone()).collect();
        let asked = keys::target(ui, id::NOTICES, dock);
        if asked || keys::fired(ui.ctx(), id::NOTICES) {
            notice_stack::focus(ui, &discs);
        }
        let words = Words {
            name: i18n.tr("notices-name"),
            remove: i18n.tr("notices-remove"),
            fold: i18n.tr("notices-fold"),
            more: if hidden > 0 {
                i18n.tr_args("notices-more", &[("n", Arg::Num(hidden as f64))])
            } else {
                i18n.tr("notices-history-title")
            },
            open_all: i18n.tr("notices-open-all"),
        };
        let shown = notice_stack::show(
            ui,
            dock,
            &discs,
            hidden,
            &words,
            &mut self.stack,
            &arrived,
            calm,
        );
        let mut act = shown.act;
        for (i, (key, rect)) in shown.discs.iter().enumerate() {
            let leads = discs.get(i).is_none_or(|d| d.action.is_some());
            let letter = (i + 1).to_string();
            if leads && keys::item(ui, 'Z', format!("notice.{key}"), &letter, *rect) {
                act = Some(if i < discs.len() {
                    Act::Open(key.clone())
                } else {
                    Act::More
                });
            }
        }
        if let Some(group) = shown.seen {
            self.reader.see(&group);
        }
        match act? {
            Act::Open(group) => {
                self.reader.see(&group);
                let i = discs.iter().position(|d| d.key == group)?;
                ways.get(i).filter(|g| **g != Goto::Nowhere).cloned()
            }
            Act::Fold(group) => {
                self.reader.see(&group);
                None
            }
            Act::Dismiss(group) => {
                self.reader.dismiss(&group);
                None
            }
            Act::More => Some(Goto::Entry(super::journal::NOTICES.to_owned())),
        }
    }
}

/// Where the stack lies: between the country's bar and the clock, or under the clock when they
/// leave no room or do not share a line; over it, with the clock at the foot of `screen`. `panel` is
/// the sheet it must not cover there.
pub fn dock(screen: Rect, country: Option<Rect>, time: Rect, panel: Option<Rect>) -> Rect {
    let height = notice_stack::DISC;
    if let Some(c) = country {
        let (left, right) = (c.right() + space::MD, time.left() - space::MD);
        if (c.top() - time.top()).abs() < 1.0 && right - left >= LEAST {
            return Rect::from_min_max(
                pos2(left.max(right - 420.0), time.top()),
                pos2(right, time.top() + height),
            );
        }
    }
    let width = time.width().clamp(LEAST, 420.0);
    let below = time.bottom() + space::SM;
    let top = if below + height <= screen.bottom() {
        below
    } else {
        time.top() - space::SM - height
    };
    let under = |right: f32| Rect::from_min_size(pos2(right - width, top), vec2(width, height));
    let at = under(time.right());
    match panel.filter(|p| p.intersects(at)) {
        Some(p) => under(p.left() - space::MD),
        None => at,
    }
}

/// Where the sheets of the stack lie with `panel` out: on its left and under the country's bar, so
/// that neither is covered. `None`, with no panel on the right of `dock`, leaves them the whole
/// screen.
pub fn room(screen: Rect, dock: Rect, country: Option<Rect>, panel: Option<Rect>) -> Option<Rect> {
    let panel = panel.filter(|p| dock.center().x < p.left())?;
    let top = country.map_or(screen.top(), |c| c.bottom() + space::MD);
    let room = Rect::from_min_max(
        pos2(screen.left(), top),
        pos2(panel.left(), screen.bottom()),
    );
    room.is_positive().then_some(room)
}

fn arg(s: String) -> Arg<'static> {
    Arg::String(s)
}

/// A country at the head of a sentence: its name and the article, which gives the verb's number.
fn named(i18n: &I18n, key: &'static str, tag: &str) -> [(&'static str, Arg<'static>); 2] {
    [
        (key, arg(country_name(i18n, tag))),
        ("article", arg(country_article(i18n, tag))),
    ]
}

fn icon(kind: Kind) -> Icon {
    match kind {
        Kind::PeaceOffer => Icon::Pen,
        Kind::Answer | Kind::Call | Kind::Proposal => Icon::Letter,
        Kind::Refused | Kind::PartnerLeft => Icon::Forbid,
        Kind::TableAnswer => Icon::Letter,
        Kind::TradeDeal => Icon::Coins,
        Kind::FolderOffer => Icon::Pen,
        Kind::War | Kind::CivilWar | Kind::RivalMobilized => Icon::Helmet,
        Kind::Revolt | Kind::PushAgainst | Kind::Character => Icon::People,
        Kind::Slump | Kind::SlumpOver => Icon::Chart,
        Kind::Fiscal | Kind::PayrollLate | Kind::PayrollPaid => Icon::Coins,
        Kind::Ammunition | Kind::IdleFleet => Icon::Shield,
        Kind::StateTaken | Kind::StateLost => Icon::Map,
        Kind::GarrisonShort => Icon::Helmet,
        Kind::ResistanceGrowing => Icon::People,
        Kind::AgendaAgainst => Icon::Globe,
        Kind::Crowd => Icon::City,
        Kind::BorderRefused => Icon::Map,
        Kind::Law => Icon::Scales,
        Kind::Technology | Kind::TechOrder => Icon::Flask,
        Kind::LargeWork | Kind::OrderRefused => Icon::Works,
        Kind::CampaignEnded => Icon::Book,
    }
}

fn nature(i18n: &I18n, n: Nature) -> (Tone, String) {
    match n {
        Nature::Asks => (Tone::Asks, i18n.tr("notices-nature-asks")),
        Nature::Bad => (Tone::Bad, i18n.tr("notices-nature-bad")),
        Nature::Own => (Tone::Own, i18n.tr("notices-nature-own")),
        Nature::Good => (Tone::Good, i18n.tr("notices-nature-good")),
    }
}

/// The button that leads there; `None` for what leads nowhere.
fn action(i18n: &I18n, goto: &Goto) -> Option<String> {
    Some(i18n.tr(match goto {
        Goto::Entry(id) if id.starts_with(super::journal::RECEIVED) => "notices-go-proposal",
        Goto::Entry(_) => "notices-go-entry",
        Goto::War => "notices-go-war",
        Goto::State(_) => "notices-go-state",
        Goto::Garrison => "notices-go-garrison",
        Goto::Fleet => "notices-go-fleet",
        Goto::Supplies => "notices-go-supplies",
        Goto::Mobilize => "notices-go-mobilize",
        Goto::Money => "notices-go-money",
        Goto::Debt => "notices-go-debt",
        Goto::Budget => "notices-go-budget",
        Goto::Payroll => "notices-go-payroll",
        Goto::History => "notices-go-history",
        Goto::Research => "notices-go-research",
        Goto::Tech(_) => "notices-go-tech",
        Goto::Works => "notices-go-works",
        Goto::Line(..) => "notices-go-line",
        Goto::Laws => "notices-go-laws",
        Goto::Trade(_) => "notices-go-trade",
        Goto::Nowhere => return None,
    }))
}

/// The button of a notice: what it asks for by its name, where it has one.
fn button(i18n: &I18n, n: &Notice) -> Option<String> {
    use crate::treaty_view::EnemyOffer;
    match n.events.first().map(|e| &e.what) {
        Some(What::PeaceOffer {
            offer: EnemyOffer::Annexed,
            ..
        }) => Some(i18n.tr("notices-go-surrender")),
        Some(What::Answer { .. }) => Some(i18n.tr("notices-go-demand")),
        _ => action(i18n, n.goto()),
    }
}

/// The time left to answer, for the disc: days where the game counts them, or weeks.
fn wait(i18n: &I18n, n: &Notice) -> Option<String> {
    let left = n.deadline().filter(|_| n.pressing())?.left;
    let (key, count) = match n.events.first().map(|e| &e.what) {
        // It stays while its maker wants out: no day to answer by.
        Some(What::PeaceOffer {
            request: Some(Request::Stays),
            ..
        }) => return None,
        Some(What::PeaceOffer { days, .. }) => ("notices-left-days", *days as f64),
        _ => ("notices-left-weeks", f64::from(left)),
    };
    Some(i18n.tr_args(key, &[("n", Arg::Num(count))]))
}

/// The title of many things of one kind; `None` for a kind that is told by its worst.
fn many(kind: Kind) -> Option<&'static str> {
    Some(match kind {
        Kind::AgendaAgainst => "notices-many-agenda-against",
        Kind::PushAgainst => "notices-many-push-against",
        Kind::BorderRefused => "notices-many-border-refused",
        Kind::OrderRefused => "notices-many-order-refused",
        Kind::PartnerLeft => "notices-many-partner-left",
        Kind::TableAnswer => "notices-many-table-answer",
        Kind::TradeDeal => "notices-many-trade-deal",
        Kind::Law => "notices-many-law",
        Kind::Character => "notices-many-character",
        Kind::Technology => "notices-many-technology",
        Kind::StateTaken => "notices-many-state-taken",
        Kind::StateLost => "notices-many-state-lost",
        Kind::LargeWork => "notices-many-large-work",
        _ => return None,
    })
}

fn disc(src: &Source<'_>, n: &Notice) -> Disc {
    let i18n = src.i18n;
    let (tone, nature) = nature(i18n, n.nature);
    let when = match n.since {
        Some(d) => {
            let key = if n.lasting {
                "notices-since"
            } else {
                "notices-on"
            };
            let args = [("nature", arg(nature)), ("date", arg(date_long(i18n, d)))];
            i18n.tr_args(key, &args)
        }
        None => nature,
    };
    let count = n.events.len();
    let (title, lines) = match (n.events.as_slice(), many(n.kind)) {
        ([], _) => (String::new(), Vec::new()),
        ([one], _) => words(src, one),
        (all, Some(key)) => {
            let title = i18n.tr_args(key, &[("n", Arg::Num(count as f64))]);
            (title, titles(src, all))
        }
        ([worst, rest @ ..], None) => {
            let (title, mut lines) = words(src, worst);
            lines.extend(titles(src, rest));
            (title, lines)
        }
    };
    Disc {
        key: n.group.clone(),
        icon: icon(n.kind),
        tone,
        count,
        left: n.deadline().map(|d| d.share()),
        wait: wait(i18n, n),
        fresh: n.fresh,
        stand: n.stands(),
        title,
        when,
        lines,
        action: button(i18n, n),
        news: !n.lasting,
    }
}

/// The title of each, as many as the sheet takes, and how many more there are.
fn titles(src: &Source<'_>, events: &[Event]) -> Vec<String> {
    let mut out: Vec<String> = (events.iter().take(LINES))
        .map(|e| words(src, e).0)
        .collect();
    if let Some(more) = events.len().checked_sub(LINES).filter(|n| *n > 0) {
        let n = [("n", Arg::Num(more as f64))];
        out.push(src.i18n.tr_args("notices-and-more", &n));
    }
    out
}

/// The title of an event and what stands under it.
fn words(src: &Source<'_>, e: &Event) -> (String, Vec<String>) {
    let i18n = src.i18n;
    let weeks = |n: f64| i18n.tr_args("notices-answer-weeks", &[("weeks", Arg::Num(n))]);
    match &e.what {
        What::Answer { rival, weeks: left } => (
            i18n.tr_args("outliner-crisis-answer", &named(i18n, "rival", rival)),
            vec![weeks(f64::from(*left))],
        ),
        What::Refused { rival } => (
            i18n.tr_args("outliner-crisis-refused", &named(i18n, "rival", rival)),
            vec![i18n.tr("notices-refused-line")],
        ),
        What::Call(c) => (
            super::crisis::call_label(i18n, c),
            vec![weeks(f64::from(c.weeks_left))],
        ),
        What::Proposal {
            from,
            kinds,
            weeks: left,
            guarantee,
        } => {
            if let Some((key, to)) = guarantee {
                let title = super::treaty_table::guarantee_text(i18n, key, from, to);
                return (title, vec![weeks(*left as f64)]);
            }
            let kinds: Vec<String> = kinds
                .iter()
                .map(|k| i18n.tr(&format!("clause-{k}")))
                .collect();
            let [country, article] = named(i18n, "country", from);
            let args = [country, article, ("kinds", arg(kinds.join(", ")))];
            (
                i18n.tr_args("outliner-proposal", &args),
                vec![weeks(*left as f64)],
            )
        }
        What::PeaceOffer {
            from,
            offer,
            by,
            days,
            request,
        } => {
            use crate::treaty_view::EnemyOffer;
            let (title, line) = match offer {
                EnemyOffer::Annexed => ("notices-surrender", "notices-surrender-line"),
                EnemyOffer::Yields => ("notices-yields", "notices-yields-line"),
                EnemyOffer::Peace => ("notices-peace", "notices-peace-line"),
            };
            let country = [("country", arg(country_name(i18n, from)))];
            let until = [
                ("date", arg(date_long(i18n, *by))),
                ("days", Arg::Num(*days as f64)),
            ];
            let (title, wait) = match request {
                None => (title, i18n.tr_args("notices-answer-by", &until)),
                Some(Request::Stays) => (title, i18n.tr("outliner-peace-stays")),
                Some(Request::Doubts(_)) => (
                    "outliner-peace-doubts",
                    i18n.tr_args("outliner-peace-until", &until),
                ),
            };
            (
                i18n.tr_args(title, &country),
                vec![i18n.tr_args(line, &country), wait],
            )
        }
        What::FolderOffer(o) => (
            super::folder_offer::title(i18n, o),
            vec![i18n.tr("notices-offer-line")],
        ),
        What::War { theirs, allies } => {
            let enemy = arg(super::journal::war_side(i18n, "b", theirs));
            let mut lines = Vec::new();
            if *allies > 0 {
                let allies = [("allies", Arg::Num(*allies as f64))];
                lines.push(i18n.tr_args("notices-war-allies", &allies));
            }
            (i18n.tr_args("outliner-war", &[("enemy", enemy)]), lines)
        }
        What::Entry { title, cause } => (
            super::journal::text(i18n, src.world, title),
            vec![super::journal::text(i18n, src.world, cause)],
        ),
        What::Slump(v) => (
            i18n.tr("slump-title"),
            vec![super::economic_crisis::notice_line(i18n, v)],
        ),
        What::SlumpOver(months) => {
            let n = [("n", Arg::Num(f64::from(*months)))];
            (
                i18n.tr("outliner-slump-over"),
                vec![i18n.tr_args("outliner-slump-over-line", &n)],
            )
        }
        What::PayrollLate(share) => {
            let share = [("share", arg(crate::text::pct_read(i18n, share * 100.0)))];
            (
                i18n.tr("notices-payroll-late"),
                vec![i18n.tr_args("notices-payroll-late-line", &share)],
            )
        }
        What::PayrollPaid => (
            i18n.tr("notices-payroll-paid"),
            vec![i18n.tr("notices-payroll-paid-line")],
        ),
        What::Ammunition(share) => {
            let share = pct_text(i18n, i18n.decimal((share * 100.0).min(99.0), 0));
            (
                i18n.tr("outliner-ammo"),
                vec![i18n.tr_args("outliner-ammo-line", &[("share", arg(share))])],
            )
        }
        What::StateTaken { state, owner } => (
            i18n.tr_args("notices-taken", &[("state", arg(state_of(src, *state)))]),
            vec![i18n.tr_args("notices-taken-line", &named(i18n, "country", owner))],
        ),
        What::StateLost { state, by } => (
            i18n.tr_args("notices-lost", &[("state", arg(state_of(src, *state)))]),
            vec![i18n.tr_args("notices-lost-line", &named(i18n, "country", by))],
        ),
        What::GarrisonShort { states, kept, need } => {
            let men = [
                ("kept", arg(super::occupation::men(i18n, *kept))),
                ("need", arg(super::occupation::men(i18n, *need))),
            ];
            (
                i18n.tr_args("notices-garrison", &places(src, states)),
                vec![
                    i18n.tr_args("notices-garrison-men", &men),
                    i18n.tr("notices-garrison-line"),
                ],
            )
        }
        What::ResistanceGrowing {
            states,
            level,
            trend,
        } => {
            let tenth = |x: i32, digits| i18n.decimal(f64::from(x) / 10.0, digits);
            let line = [
                (
                    "state",
                    arg(state_of(src, states.first().copied().unwrap_or(0))),
                ),
                ("level", arg(pct_text(i18n, tenth(*level, 0)))),
                ("step", arg(tenth(*trend, 1))),
                ("many", super::occupation::many_points(*trend)),
            ];
            (
                i18n.tr_args("notices-resistance", &places(src, states)),
                vec![
                    i18n.tr_args("notices-resistance-line", &line),
                    i18n.tr("notices-resistance-why"),
                ],
            )
        }
        What::IdleFleet {
            first,
            count,
            coast,
        } => {
            let n = [
                ("n", arg(first.to_string())),
                ("count", Arg::Num(*count as f64)),
            ];
            let line = if *coast {
                "outliner-fleet-line"
            } else {
                "outliner-fleet-no-coast"
            };
            (i18n.tr_args("outliner-fleet", &n), vec![i18n.tr(line)])
        }
        What::RivalMobilized { rival, can } => (
            i18n.tr_args("outliner-rival-mobilized", &named(i18n, "rival", rival)),
            vec![i18n.tr(if *can {
                "notices-mobilized-line"
            } else {
                "outliner-rival-mobilized-none"
            })],
        ),
        What::Against(a) => {
            let country = [("country", arg(country_name(i18n, &a.by)))];
            let weight = arg(super::history::signed(i18n, a.share));
            match &a.what {
                AlertKind::Agenda(name) => {
                    let name = arg(super::history::text_of(i18n, name));
                    let line = [("name", name), ("weight", weight)];
                    (
                        i18n.tr_args("outliner-agenda-against", &country),
                        vec![i18n.tr_args("notices-agenda-line", &line)],
                    )
                }
                AlertKind::Push => (
                    i18n.tr_args("outliner-push-against", &country),
                    vec![i18n.tr_args("outliner-push-against-line", &[("weight", weight)])],
                ),
                AlertKind::PushGrew => (
                    i18n.tr_args("outliner-push-against", &country),
                    vec![i18n.tr_args("outliner-push-against-grew", &[("weight", weight)])],
                ),
            }
        }
        What::Crowd { country, fall } => {
            let fall = pct_text(i18n, i18n.decimal(*fall as f64, 0));
            let cause = [
                ("country", arg(country_name(i18n, country))),
                ("fall", arg(fall)),
            ];
            (
                i18n.tr("outliner-crowd"),
                vec![
                    i18n.tr("outliner-crowd-tip"),
                    i18n.tr_args("notices-crowd-cause", &cause),
                ],
            )
        }
        What::OrderRefused(what) => {
            let (title, why) = what.words(i18n, src.world);
            (title, vec![why])
        }
        What::BorderRefused(op) => (i18n.tr("notices-border"), border(i18n, op)),
        What::PeaceGone(w) => {
            let country = ("country", arg(country_name(i18n, &w.from)));
            let (title, line) = super::treaty_table::withdrawn_texts(i18n, w, country);
            (title, vec![line])
        }
        What::TableAnswer(l) => table_answer(i18n, src.world, l),
        What::TradeDeal { deal, year, later } => trade_deal(i18n, deal, *year, *later),
        What::PartnerLeft { agreement, by } => {
            let treaty = arg(super::ledger::treaty_name(i18n, agreement));
            (
                i18n.tr_args("outliner-partner-left", &[("treaty", treaty)]),
                vec![i18n.tr_args(
                    "notices-partner-left-line",
                    &[("country", arg(country_name(i18n, by)))],
                )],
            )
        }
        What::Technology(t) => {
            let tech = src.tree.and_then(|t2| t2.techs.get(usize::from(*t)));
            let title = match tech {
                Some(t) => i18n.tr(&format!("tech-{}", t.key)),
                None => i18n.tr("notices-tech"),
            };
            let line = match tech {
                Some(t) if t.taught => "notices-practice-line",
                _ => "notices-tech-line",
            };
            (title, vec![i18n.tr(line)])
        }
        What::Ordered { tech, stage, form } => {
            let t = usize::from(*tech);
            let known = src.tree.filter(|tree| t < tree.techs.len());
            let title = match known {
                Some(tree) => {
                    let name = i18n.tr(&format!("tech-{}", tree.techs[t].key));
                    let stage = i18n.tr(&format!("tech-stage-{}", tree.stage_key(t, *stage)));
                    let args = [("tech", arg(name)), ("stage", arg(stage))];
                    i18n.tr_args("notices-order-title", &args)
                }
                None => i18n.tr("notices-tech"),
            };
            let line = ordered_line(*form, *stage, known.is_some_and(|tree| tree.is_taught(t)));
            (title, vec![i18n.tr(line)])
        }
        What::LargeWork {
            building,
            state,
            country,
        } => {
            let title = journal::label("journal-large-title")
                .arg("building", journal::Arg::Work(building.clone(), *state))
                .arg("state", journal::Arg::State(*state));
            let stays = src
                .world
                .filter(|_| building == "monument")
                .and_then(|w| super::monuments::done_line(i18n, w, country, *state));
            (
                super::journal::text(i18n, src.world, &title),
                std::iter::once(i18n.tr("notices-work-line"))
                    .chain(stays)
                    .collect(),
            )
        }
        What::Law { to, by } => law(i18n, *to, *by),
        What::Character {
            name,
            country,
            role,
            died,
        } => {
            let name = [("name", arg(name.clone()))];
            let title = if *died {
                i18n.tr_args("outliner-character-died", &name)
            } else {
                i18n.tr_args("outliner-character-appeared", &name)
            };
            let led = |key: &str, name: String| i18n.tr_args(key, &[("name", arg(name))]);
            let role = match role {
                CharacterRole::Agitator(m) => led(
                    "outliner-character-movement",
                    i18n.tr(&format!("movement-{m}")),
                ),
                CharacterRole::GroupLeader(g) => {
                    led("outliner-character-group", i18n.tr(&format!("ig-{g}")))
                }
                CharacterRole::HeadOfGovernment => i18n.tr("history-character-head"),
            };
            let line = [
                ("country", arg(country_name(i18n, country))),
                ("role", arg(role)),
            ];
            (title, vec![i18n.tr_args("outliner-character-line", &line)])
        }
        What::CampaignEnded(e) => (
            i18n.tr("campaign-ended"),
            vec![super::campaign::ended_line(i18n, e)],
        ),
    }
}

fn state_of(src: &Source<'_>, state: u16) -> String {
    let at = usize::from(state).checked_sub(1);
    let s = at.and_then(|i| src.world?.states.get(i));
    s.map_or_else(String::new, |s| crate::text::state_name(src.i18n, &s.def))
}

/// The first of the states by its name, and how many there are.
fn places(src: &Source<'_>, states: &[u16]) -> [(&'static str, Arg<'static>); 2] {
    let first = states
        .first()
        .map_or_else(String::new, |s| state_of(src, *s));
    [("state", arg(first)), ("n", Arg::Num(states.len() as f64))]
}

fn law(i18n: &I18n, to: u16, by: Enactor) -> (String, Vec<String>) {
    let catalogue = crate::laws_view::Catalogue::shared();
    let title = match catalogue.and_then(|c| c.law_name_key(to)) {
        Some(key) => i18n.tr(&format!("law-{key}")),
        None => i18n.tr("notices-law"),
    };
    let by = match by {
        Enactor::Command => i18n.tr("laws-by-command"),
        Enactor::Groups => i18n.tr("laws-by-groups"),
        Enactor::Programme(_) => i18n.tr("laws-by-programme"),
        Enactor::Overturned => i18n.tr("laws-by-overturned"),
        Enactor::Movement(_) | Enactor::Led(..) => i18n.tr("notices-law-movement"),
    };
    (
        title,
        vec![i18n.tr_args("notices-law-line", &[("by", arg(by))])],
    )
}

/// How the proposal the player sent ended: who answered, and why.
fn table_answer(
    i18n: &I18n,
    world: Option<&World>,
    l: &crate::treaty_view::ClosedLine,
) -> (String, Vec<String>) {
    use bf_sim::treaty_table::Outcome;
    let key = match l.outcome {
        Outcome::Signed(_) => "notices-table-signed",
        Outcome::Lapsed => "notices-table-lapsed",
        Outcome::Failed(_) => "notices-table-failed",
        Outcome::Refused(_) | Outcome::Countered(_) => "notices-table-refused",
    };
    let country = [("country", arg(country_name(i18n, &l.to)))];
    let line = super::treaty_table::closed_said(i18n, world, &l.from, l);
    (i18n.tr_args(key, &country), vec![line])
}

/// An agreement on tariffs: the rates it moved, or the trade of last year against this one's pace.
fn trade_deal(
    i18n: &I18n,
    d: &crate::trade_deals::Deal,
    year: i32,
    later: bool,
) -> (String, Vec<String>) {
    use super::trade_lens::{flow_line, moved_line};
    let country = ("country", arg(country_name(i18n, &d.tag)));
    if later {
        let line = |key: &str, f| {
            let args = [
                ("last", arg((year - 1).to_string())),
                ("year", arg(year.to_string())),
                ("change", arg(flow_line(i18n, f))),
            ];
            i18n.tr_args(key, &args)
        };
        return (
            i18n.tr_args("notices-deal-later", &[country]),
            vec![
                line("notices-deal-exports", d.exports),
                line("notices-deal-imports", d.imports),
            ],
        );
    }
    let key = if d.union() {
        "notices-deal-union"
    } else {
        "notices-deal-tariffs"
    };
    let line = |key: &str, m| i18n.tr_args(key, &[("change", arg(moved_line(i18n, m)))]);
    let mut lines = Vec::new();
    if !d.to_us.is_empty() {
        lines.push(line("notices-deal-theirs", d.charges_us));
    }
    if !d.to_it.is_empty() {
        lines.push(line("notices-deal-ours", d.we_charge));
    }
    (i18n.tr_args(key, &[country]), lines)
}

/// What the change of the borders would have done.
fn border(i18n: &I18n, op: &Operation) -> Vec<String> {
    let name = |key: &'static str, tag: &str| (key, arg(country_name(i18n, tag)));
    vec![match op {
        Operation::Transfer {
            from, to, states, ..
        } => i18n.tr_args(
            "notices-border-transfer",
            &[
                name("from", from),
                name("to", to),
                ("n", Arg::Num(states.len() as f64)),
            ],
        ),
        Operation::Secede { from, tag, .. } => i18n.tr_args(
            "notices-border-secede",
            &[name("from", from), name("country", tag)],
        ),
        Operation::Annex { from, into, .. } => i18n.tr_args(
            "notices-border-annex",
            &[name("from", from), name("into", into)],
        ),
        Operation::Status {
            tag,
            overlord: Some(o),
        } => i18n.tr_args(
            "notices-border-subject",
            &[name("country", tag), name("overlord", o)],
        ),
        Operation::Status {
            tag,
            overlord: None,
        } => i18n.tr_args("notices-border-free", &[name("country", tag)]),
        Operation::Grade { tag, .. } => {
            i18n.tr_args("notices-border-grade", &[name("country", tag)])
        }
        Operation::Dissolve { from, .. } => {
            i18n.tr_args("notices-border-dissolve", &[name("country", from)])
        }
        Operation::Terms { .. } => i18n.tr("notices-border-terms"),
    }]
}

/// Everything told since the campaign opened, the last first (a page of the Agendas).
pub fn show_history(ui: &mut Ui, src: &Source<'_>, reader: &Reader) {
    /// A notice told, its title and what stands under it.
    type Line<'a> = (&'a Told, (String, Vec<String>));
    let i18n = src.i18n;
    bf_ui_kit::heading(ui, &i18n.tr("notices-history-title"));
    if reader.log().len() == 0 {
        bf_ui_kit::small(ui, &i18n.tr("notices-history-none"));
    }
    let of = |n: Nature| move |x: &Line<'_>| x.0.event.nature == n;
    let all: Vec<Line<'_>> = (reader.log().map(|t| (t, words(src, &t.event)))).collect();
    let mut list = ListTools::new("notices", all).own(i18n.tr("notices-sort-last"));
    for n in [Nature::Asks, Nature::Bad, Nature::Own, Nature::Good] {
        list = list.filter(nature(i18n, n).1, of(n));
    }
    let list = list
        .sort(i18n.tr("notices-sort-first"), |a, b| {
            a.0.date.cmp(&b.0.date)
        })
        // What stands under the title is searched too: it names the countries.
        .show(ui, i18n, |(_, (title, lines))| {
            format!("{title} {}", lines.join(" "))
        });
    for (told, (title, lines)) in list {
        bf_ui_kit::gap(ui, space::SM);
        let (_, nature) = nature(i18n, told.event.nature);
        bf_ui_kit::caption(
            ui,
            &i18n.tr_args(
                "notices-on",
                &[
                    ("nature", arg(nature)),
                    ("date", arg(date_long(i18n, told.date))),
                ],
            ),
        );
        bf_ui_kit::body(ui, &title);
        for line in lines {
            bf_ui_kit::small(ui, &line);
        }
    }
}

/// What the stage an ordered technology reached means, and whether the state goes on paying: an
/// order ends in industry, a public programme when everyone has it. `taught` is what the screens
/// call a practice, which may be ordered as a product is (`Switches::practice_path` off).
pub fn ordered_line(
    form: bf_sim::tech_orders::Form,
    stage: bf_sim::research::Stage,
    taught: bool,
) -> &'static str {
    use bf_sim::research::Stage;
    use bf_sim::tech_orders::Form;
    match (form, stage) {
        (Form::Order, Stage::Prototype) => "notices-order-prototype",
        (Form::Order, _) if taught => "notices-order-practice",
        (Form::Order, _) => "notices-order-industry",
        (Form::Programme, Stage::Industrial) => "notices-order-innovation",
        (Form::Programme, _) => "notices-order-everywhere",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect::from_min_size(pos2(x, y), vec2(w, h))
    }

    const SCREEN: Rect = Rect::from_min_max(pos2(0.0, 0.0), pos2(1920.0, 1080.0));

    #[test]
    fn between_the_bars_when_they_leave_room() {
        let time = rect(1500.0, 10.0, 300.0, 60.0);
        let d = dock(SCREEN, Some(rect(10.0, 10.0, 900.0, 60.0)), time, None);
        assert_eq!(d.top(), 10.0);
        assert!(d.left() > 910.0 && d.right() < 1500.0);
    }

    #[test]
    fn under_the_clock_otherwise_and_clear_of_the_sheet() {
        let time = rect(900.0, 10.0, 300.0, 60.0);
        for country in [None, Some(rect(10.0, 10.0, 860.0, 60.0))] {
            let d = dock(SCREEN, country, time, None);
            assert!(d.top() > time.bottom());
            assert_eq!(d.right(), time.right());
        }
        let panel = rect(850.0, 75.0, 350.0, 600.0);
        assert!(!dock(SCREEN, None, time, Some(panel)).intersects(panel));
    }

    #[test]
    fn over_the_clock_at_the_foot_of_the_screen() {
        let time = rect(1500.0, 1008.0, 300.0, 60.0);
        let d = dock(SCREEN, Some(rect(10.0, 10.0, 900.0, 60.0)), time, None);
        assert!(SCREEN.contains_rect(d) && d.bottom() < time.top());
    }

    #[test]
    fn the_sheets_keep_off_the_panel_and_the_bar() {
        // The lens of works at 1280 × 720: the public queue under the clock.
        let screen = rect(0.0, 0.0, 1280.0, 720.0);
        let (bar, queue) = (
            rect(12.0, 12.0, 794.0, 118.0),
            rect(964.0, 80.0, 304.0, 628.0),
        );
        let at = dock(
            screen,
            Some(bar),
            rect(934.0, 12.0, 334.0, 56.0),
            Some(queue),
        );
        assert_eq!(room(screen, at, Some(bar), None), None);
        let left = rect(12.0, 140.0, 380.0, 500.0);
        assert_eq!(room(screen, at, Some(bar), Some(left)), None);
        let r = room(screen, at, Some(bar), Some(queue)).expect("a room");
        assert!(r.top() > bar.bottom() && r.right() <= queue.left() && r.width() > 400.0);
    }
}
