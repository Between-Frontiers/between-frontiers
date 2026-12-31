//! What happened to the player's country and has to be told: every reading of the snapshot is
//! compared with the one before, and what is new becomes a notice. Nothing here draws or writes a
//! text: the stack over the map (`screens::notices`), the history in the Agendas and the sound
//! read the same list, each in its way.
//!
//! Two sorts of notice. A situation (a war, a demand, a treasury in trouble) stays for as long as
//! it holds. A piece of news (a technology ready, a treaty broken) stays thirty days of the game,
//! and those of one kind share a notice. The list lives with the campaign on screen and is not
//! saved: what is already there when it opens arrives without a sound.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Arc;

use bf_sim::borders::op::Operation;
use bf_sim::econ::levers::WorkKey;
use bf_sim::polity::Enactor;
use bf_sim::research::Stage;
use laplace_schelling::Fixed;
use laplace_schelling::calendar::Date;

use crate::characters_view::CharacterRole;
use crate::crisis_view::{CallLine, Role};
use crate::folder_view::OfferLine;
use crate::history_view::{Alert, AlertKind};
use crate::journal::{self, Fiscal, Label, SlumpView, Tone};
use crate::sim::Snapshot;

/// Days of the game a piece of news stays.
pub const NEWS_DAYS: i64 = 30;
/// A situation that comes back within these days is the same one: no arrival, no sound.
pub const SAME_DAYS: i64 = 183;
/// Days from an agreement on tariffs to the notice of what the trade did: just before the table
/// forgets, at 180 days, the day it was signed.
const DEAL_DAYS: i64 = 150;
/// Months in a row without trouble before the treasury's notice goes away.
const GOOD_MONTHS: u8 = 2;
/// Lines the history of the session keeps.
const LOG: usize = 100;

/// What a notice is to the player. The order is that of the stack.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Nature {
    /// It waits for an answer.
    Asks,
    /// Something goes badly.
    Bad,
    /// A decision that took effect, or a change to know of.
    Own,
    /// Good news.
    Good,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    PeaceOffer,
    Answer,
    Refused,
    Call,
    Proposal,
    FolderOffer,
    War,
    CivilWar,
    Revolt,
    Slump,
    Fiscal,
    PayrollLate,
    Ammunition,
    StateLost,
    GarrisonShort,
    ResistanceGrowing,
    IdleFleet,
    RivalMobilized,
    AgendaAgainst,
    PushAgainst,
    Crowd,
    BorderRefused,
    OrderRefused,
    PartnerLeft,
    TableAnswer,
    TradeDeal,
    Law,
    Character,
    SlumpOver,
    PayrollPaid,
    StateTaken,
    Technology,
    /// What the state ordered reached another stage.
    TechOrder,
    LargeWork,
    CampaignEnded,
}

impl Kind {
    /// To let it lapse has a price: the war goes on, the demand is refused, the ally is on its own.
    /// A common proposal only goes away.
    pub fn costly(self) -> bool {
        matches!(self, Kind::PeaceOffer | Kind::Answer | Kind::Call)
    }

    /// The name in the message ids (`notices-many-<key>`) and in the log of the long test.
    pub fn key(self) -> &'static str {
        match self {
            Kind::PeaceOffer => "peace-offer",
            Kind::Answer => "answer",
            Kind::Refused => "refused",
            Kind::Call => "call",
            Kind::Proposal => "proposal",
            Kind::FolderOffer => "folder-offer",
            Kind::War => "war",
            Kind::CivilWar => "civil-war",
            Kind::Revolt => "revolt",
            Kind::Slump => "slump",
            Kind::Fiscal => "fiscal",
            Kind::PayrollLate => "payroll-late",
            Kind::Ammunition => "ammunition",
            Kind::StateLost => "state-lost",
            Kind::GarrisonShort => "garrison-short",
            Kind::ResistanceGrowing => "resistance-growing",
            Kind::IdleFleet => "idle-fleet",
            Kind::RivalMobilized => "rival-mobilized",
            Kind::AgendaAgainst => "agenda-against",
            Kind::PushAgainst => "push-against",
            Kind::Crowd => "crowd",
            Kind::BorderRefused => "border-refused",
            Kind::OrderRefused => "order-refused",
            Kind::PartnerLeft => "partner-left",
            Kind::TableAnswer => "table-answer",
            Kind::TradeDeal => "trade-deal",
            Kind::Law => "law",
            Kind::Character => "character",
            Kind::SlumpOver => "slump-over",
            Kind::PayrollPaid => "payroll-paid",
            Kind::StateTaken => "state-taken",
            Kind::Technology => "technology",
            Kind::TechOrder => "tech-order",
            Kind::LargeWork => "large-work",
            Kind::CampaignEnded => "campaign-ended",
        }
    }
}

/// What happened, with what its text needs. The words are put on screen, in the language of the
/// moment.
#[derive(Clone, Debug, PartialEq)]
pub enum What {
    Answer {
        rival: String,
        weeks: u16,
    },
    Refused {
        rival: String,
    },
    Call(CallLine),
    Proposal {
        from: String,
        /// The clauses' kinds (`clause-<key>`), each once.
        kinds: Vec<&'static str>,
        weeks: i64,
        /// A guarantee alone: the sentence that says who guarantees whom, and the country asked.
        guarantee: Option<(&'static str, String)>,
    },
    /// The enemy offers the peace: what it gives, and until when it waits.
    PeaceOffer {
        from: String,
        offer: crate::treaty_view::EnemyOffer,
        by: Date,
        days: i64,
        /// Whether it stays on the table, or is about to leave it.
        request: Option<crate::treaty_view::Request>,
    },
    /// The enemy took its request of peace back, or changed its terms.
    PeaceGone(crate::treaty_view::Withdrawn),
    FolderOffer(OfferLine),
    War {
        theirs: Vec<String>,
        allies: usize,
    },
    /// An entry of the Agendas: its title and what stands behind it.
    Entry {
        title: Label,
        cause: Label,
    },
    Slump(Box<SlumpView>),
    /// How many months it lasted.
    SlumpOver(u32),
    /// The state pays only this share of its payroll.
    PayrollLate(f64),
    /// It pays all of it again.
    PayrollPaid,
    /// The share of the ammunition asked for that the front gets.
    Ammunition(f64),
    /// A state (map state id) that fell, and the country it was taken from.
    StateTaken {
        state: u16,
        owner: String,
    },
    /// One of ours that fell, and who took it.
    StateLost {
        state: u16,
        by: String,
    },
    /// The states whose garrison is short, the one that asks most first, and the men of all the
    /// land held: kept, needed.
    GarrisonShort {
        states: Vec<u16>,
        kept: u64,
        need: u64,
    },
    /// The states where the resistance grows, the most hostile first, with its hostility per
    /// mille and what a week adds.
    ResistanceGrowing {
        states: Vec<u16>,
        level: i32,
        trend: i32,
    },
    /// Task forces a new war finds in port, where the last peace sent them: the first one's
    /// number, how many, and whether some enemy has a coast.
    IdleFleet {
        first: u16,
        count: usize,
        coast: bool,
    },
    RivalMobilized {
        rival: String,
        /// The country has forces or a reserve to mobilize.
        can: bool,
    },
    Against(Alert),
    Crowd {
        country: String,
        fall: i64,
    },
    /// The operation; the simulation keeps the reason in its own words, which are not shown.
    BorderRefused(Box<Operation>),
    /// A work or a line the simulation did not take.
    OrderRefused(crate::refusals::Dropped),
    PartnerLeft {
        agreement: String,
        by: String,
    },
    /// How a proposal of the player's ended.
    TableAnswer(crate::treaty_view::ClosedLine),
    /// An agreement on tariffs: when it came into force, or what the trade did since (`later`).
    TradeDeal {
        deal: Box<crate::trade_deals::Deal>,
        /// The year running.
        year: i32,
        later: bool,
    },
    /// Index in the technology tree.
    Technology(u16),
    /// The technology the state ordered and the stage it reached.
    Ordered {
        tech: u16,
        stage: Stage,
        form: bf_sim::tech_orders::Form,
    },
    LargeWork {
        building: String,
        state: u16,
        /// Whose work: the player's country.
        country: String,
    },
    /// Indices in the catalogue of laws.
    Law {
        to: u16,
        by: Enactor,
    },
    Character {
        name: String,
        country: String,
        role: CharacterRole,
        died: bool,
    },
    CampaignEnded(Arc<crate::campaign_view::Ended>),
}

/// Where a click on the notice leads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Goto {
    /// An entry of the Agendas, by its id.
    Entry(String),
    War,
    /// The panel of a state (map state id), framed on the map.
    State(u16),
    /// The order of garrisons, with what is missing filled in.
    Garrison,
    /// The War window on the navy.
    Fleet,
    Supplies,
    Mobilize,
    Money,
    Debt,
    Budget,
    /// The budget's page of the state's payroll.
    Payroll,
    /// The historical track.
    History,
    Research,
    /// The research, on this technology.
    Tech(u16),
    Works,
    /// The line between two regions, among the works.
    Line(u32, u32),
    Laws,
    /// The lens of trade, on the sheet of a country (tag).
    Trade(String),
    /// Told and nothing else.
    Nowhere,
}

/// Weeks left to answer, out of how many.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Deadline {
    pub left: u32,
    pub total: u32,
}

impl Deadline {
    pub fn share(self) -> f32 {
        if self.total == 0 {
            return 0.0;
        }
        (self.left as f32 / self.total as f32).clamp(0.0, 1.0)
    }
}

/// One thing that happened or holds.
#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    /// Tells it from every other of the campaign.
    pub key: String,
    /// The notice it belongs to.
    pub group: String,
    pub kind: Kind,
    pub nature: Nature,
    pub what: What,
    pub goto: Goto,
    /// When it began or happened, where the game knows it.
    pub since: Option<Date>,
    pub deadline: Option<Deadline>,
    /// Holds for as long as it is read; otherwise it is news.
    pub lasting: bool,
}

/// What one look at the game found.
#[derive(Clone, Debug, PartialEq)]
pub struct Reading {
    pub date: Date,
    /// The country played.
    pub me: Option<String>,
    /// The month of the journal behind the treasury's notice.
    pub fiscal: Option<(i32, u8)>,
    pub events: Vec<Event>,
}

/// One notice of the stack.
#[derive(Clone, Debug, PartialEq)]
pub struct Notice {
    pub group: String,
    pub kind: Kind,
    pub nature: Nature,
    /// The worst or the newest first.
    pub events: Vec<Event>,
    pub since: Option<Date>,
    /// It arrived, or something joined it, since the player last looked.
    pub fresh: bool,
    pub lasting: bool,
    /// Days of the game each event of the news was in sight, in the order of `events`.
    ages: Vec<i64>,
    /// It has not been heard yet.
    ring: bool,
    /// The order of arrival, the last the highest.
    turn: u64,
}

impl Notice {
    pub fn deadline(&self) -> Option<Deadline> {
        self.events.first().and_then(|e| e.deadline)
    }

    pub fn goto(&self) -> &Goto {
        self.events.first().map_or(&Goto::Nowhere, |e| &e.goto)
    }

    /// Waits for an answer until a date: it never leaves the front of the stack.
    pub fn pressing(&self) -> bool {
        self.nature == Nature::Asks && self.deadline().is_some()
    }

    /// Pressing, with a price if it lapses, and the player has not looked at it: it stays open.
    pub fn stands(&self) -> bool {
        self.fresh && self.kind.costly() && self.pressing()
    }
}

/// A line of the history of the session.
#[derive(Clone, Debug, PartialEq)]
pub struct Told {
    pub date: Date,
    pub event: Event,
}

/// Holds what was told, and compares.
#[derive(Clone, Debug, Default)]
pub struct Reader {
    me: Option<String>,
    date: Option<Date>,
    notices: Vec<Notice>,
    /// The news already told, which does not come back once it left.
    told: HashSet<String>,
    /// The situations that ended: the day, and when each had begun.
    closed: HashMap<String, (Date, Option<Date>)>,
    /// The last month of the journal the treasury was judged by, and the good ones in a row.
    fiscal: (Option<(i32, u8)>, u8),
    log: VecDeque<Told>,
    turn: u64,
    memory: Memory,
}

/// What only the comparison of two snapshots tells.
#[derive(Clone, Debug, Default)]
struct Memory {
    stages: Option<Vec<Stage>>,
    works: Option<Works>,
    held: Option<Held>,
    /// The last day the state's payroll was in arrears, until it is told that it ended.
    late: Option<Date>,
}

/// The states occupied at one reading: those the player holds, and the player's others hold.
#[derive(Clone, Debug, Default, PartialEq)]
struct Held {
    ours: Vec<u16>,
    lost: Vec<u16>,
}

/// The largest public work in the queue at one reading of it.
#[derive(Clone, Debug, PartialEq)]
struct Works {
    date: Date,
    month: (i32, u8),
    keys: Vec<WorkKey>,
    largest: Option<Largest>,
}

#[derive(Clone, Debug, PartialEq)]
struct Largest {
    key: WorkKey,
    building: String,
    state: u16,
    weeks: Option<i64>,
}

impl Reader {
    /// Reads the snapshot. The life of the news does not run while the player reads them (`open`).
    pub fn look(&mut self, snap: &Snapshot, proposals: bool, open: bool) {
        if self.me != snap.player {
            self.memory = Memory::default();
        }
        let reading = read(snap, proposals, &mut self.memory);
        self.apply(reading, open);
    }

    /// Compares a reading with what is on the stack.
    pub fn apply(&mut self, reading: Reading, open: bool) {
        let Reading {
            date,
            me,
            fiscal,
            events,
        } = reading;
        // Another country, or the first look: what is there is no news.
        let first = self.date.is_none() || self.me != me;
        if first {
            *self = Self {
                me,
                memory: std::mem::take(&mut self.memory),
                ..Self::default()
            };
        }
        let days = self
            .date
            .map_or(0, |was| (date.to_days() - was.to_days()).max(0));
        self.date = Some(date);
        self.closed
            .retain(|_, (end, _)| date.to_days() - end.to_days() < SAME_DAYS);
        let (lasting, news): (Vec<_>, Vec<_>) = events.into_iter().partition(|e| e.lasting);
        self.age(if open { 0 } else { days });
        self.situations(lasting, date, fiscal, first);
        for e in news {
            self.news(e, date, first);
        }
        self.sort();
    }

    /// News grows old and leaves.
    fn age(&mut self, days: i64) {
        for n in self.notices.iter_mut().filter(|n| !n.lasting) {
            for a in &mut n.ages {
                *a += days;
            }
            let ages = std::mem::take(&mut n.ages);
            let mut keep = ages.iter().map(|a| *a <= NEWS_DAYS);
            n.events.retain(|_| keep.next().unwrap_or(false));
            n.ages = ages.into_iter().filter(|a| *a <= NEWS_DAYS).collect();
            n.since = n.events.iter().filter_map(|e| e.since).max();
        }
        self.notices.retain(|n| !n.events.is_empty());
    }

    fn situations(
        &mut self,
        events: Vec<Event>,
        date: Date,
        fiscal: Option<(i32, u8)>,
        first: bool,
    ) {
        let mut now: Vec<(String, Vec<Event>)> = Vec::new();
        for e in events {
            match now.iter_mut().find(|(g, _)| *g == e.group) {
                Some((_, all)) => all.push(e),
                None => now.push((e.group.clone(), vec![e])),
            }
        }
        // The treasury's trouble comes and goes with the month: it closes after two good ones.
        if now.iter().any(|(_, all)| all[0].kind == Kind::Fiscal) {
            self.fiscal = (fiscal, 0);
        } else if fiscal.is_some() && fiscal != self.fiscal.0 {
            self.fiscal = (fiscal, self.fiscal.1.saturating_add(1));
        }
        let healed = self.fiscal.1 >= GOOD_MONTHS;
        let mut kept = Vec::with_capacity(self.notices.len());
        for n in std::mem::take(&mut self.notices) {
            let holds = !n.lasting
                || now.iter().any(|(g, _)| *g == n.group)
                || (n.kind == Kind::Fiscal && !healed);
            if holds {
                kept.push(n);
            } else {
                self.closed.insert(n.group.clone(), (date, n.since));
            }
        }
        self.notices = kept;
        for (group, events) in now {
            if let Some(n) = self.notices.iter_mut().find(|n| n.group == group) {
                // One more country against, one more trouble: a dot, without the arrival.
                let new: Vec<Event> = events
                    .iter()
                    .filter(|e| !n.events.iter().any(|was| was.key == e.key))
                    .cloned()
                    .collect();
                n.nature = events[0].nature;
                n.events = events;
                n.fresh |= !new.is_empty() && n.kind != Kind::Fiscal;
                for e in new {
                    self.write(e, date);
                }
                continue;
            }
            let back = self.closed.remove(&group);
            let known = events.iter().filter_map(|e| e.since).min();
            let since = match (&back, known) {
                (_, Some(d)) => Some(d),
                (Some((_, since)), None) => *since,
                // Nobody knows for how long what is there at the first look has been.
                (None, None) => (!first).then_some(date),
            };
            let quiet = first || back.is_some();
            if back.is_none() {
                for e in &events {
                    self.write(e.clone(), date);
                }
            }
            // An answer still due when the campaign opens may never have been looked at.
            let due = events[0].kind.costly() && events[0].deadline.is_some();
            self.turn += 1;
            self.notices.push(Notice {
                group,
                kind: events[0].kind,
                nature: events[0].nature,
                since,
                fresh: !quiet || (first && due),
                lasting: true,
                ages: Vec::new(),
                ring: !quiet,
                turn: self.turn,
                events,
            });
        }
    }

    fn news(&mut self, e: Event, date: Date, first: bool) {
        if self.told.contains(&e.key) {
            return;
        }
        self.told.insert(e.key.clone());
        let age = e.since.map_or(0, |d| (date.to_days() - d.to_days()).max(0));
        if age > NEWS_DAYS {
            return;
        }
        self.write(e.clone(), date);
        self.turn += 1;
        if let Some(n) = self.notices.iter_mut().find(|n| n.group == e.group) {
            n.since = n.since.max(e.since);
            n.nature = n.nature.min(e.nature);
            n.fresh |= !first;
            n.turn = self.turn;
            n.events.insert(0, e);
            n.ages.insert(0, age);
            return;
        }
        self.notices.push(Notice {
            group: e.group.clone(),
            kind: e.kind,
            nature: e.nature,
            since: e.since,
            fresh: !first,
            lasting: false,
            ages: vec![age],
            ring: !first,
            turn: self.turn,
            events: vec![e],
        });
    }

    fn write(&mut self, event: Event, date: Date) {
        self.log.push_front(Told { date, event });
        self.log.truncate(LOG);
    }

    /// What waits for an answer first, the soonest at the front; then what goes badly, the
    /// decisions and the good news, the newest of each first.
    fn sort(&mut self) {
        self.notices.sort_by_key(|n| {
            let left = n.pressing().then(|| n.deadline().map_or(0, |d| d.left));
            (
                left.is_none(),
                left.unwrap_or(0),
                n.nature,
                std::cmp::Reverse(n.turn),
            )
        });
    }

    /// The whole stack, in its order.
    pub fn notices(&self) -> &[Notice] {
        &self.notices
    }

    /// The first `room` notices, all of the pressing ones among them whatever the room, and how
    /// many stay out.
    pub fn in_sight(&self, room: usize) -> (&[Notice], usize) {
        let pressing = self.notices.iter().take_while(|n| n.pressing()).count();
        let shown = room.max(pressing).min(self.notices.len());
        (&self.notices[..shown], self.notices.len() - shown)
    }

    /// The groups that come in sight for the first time with `room` places, once each.
    pub fn arrivals(&mut self, room: usize) -> Vec<String> {
        let shown = self.in_sight(room).0.len();
        let mut out = Vec::new();
        for n in &mut self.notices[..shown] {
            if std::mem::take(&mut n.ring) {
                out.push(n.group.clone());
            }
        }
        out
    }

    /// The player looked at it: the dot goes away.
    pub fn see(&mut self, group: &str) {
        if let Some(n) = self.notices.iter_mut().find(|n| n.group == group) {
            n.fresh = false;
        }
    }

    /// The player has this entry of the Agendas in front: what leads there was looked at.
    pub fn see_entry(&mut self, entry: &str) {
        for n in &mut self.notices {
            if matches!(n.goto(), Goto::Entry(id) if id == entry) {
                n.fresh = false;
            }
        }
    }

    /// Takes a piece of news off the stack; a situation stays for as long as it holds.
    pub fn dismiss(&mut self, group: &str) {
        self.notices.retain(|n| n.lasting || n.group != group);
    }

    /// What was told since the campaign opened, the last first.
    pub fn log(&self) -> impl ExactSizeIterator<Item = &Told> {
        self.log.iter()
    }

    pub fn date(&self) -> Option<Date> {
        self.date
    }
}

// ---------------------------------------------------------------------------------------------
// The snapshot

fn day((year, month, day): (i32, u8, u8)) -> Date {
    Date::new(year, month.clamp(1, 12), day.clamp(1, 28))
}

/// The day a wait of `total` weeks began, with `left` of them to go.
fn began(today: Date, left: u32, total: u32) -> Date {
    Date::from_days(today.to_days() - i64::from(total.saturating_sub(left)) * 7)
}

/// A situation with a notice of its own.
fn situation(group: String, kind: Kind, nature: Nature, what: What, goto: Goto) -> Event {
    Event {
        key: group.clone(),
        group,
        kind,
        nature,
        what,
        goto,
        since: None,
        deadline: None,
        lasting: true,
    }
}

/// A piece of news, together with the others of its kind.
fn news(key: String, kind: Kind, nature: Nature, what: What, goto: Goto, on: Date) -> Event {
    Event {
        key,
        group: kind.key().to_owned(),
        kind,
        nature,
        what,
        goto,
        since: Some(on),
        deadline: None,
        lasting: false,
    }
}

/// Everything the snapshot has to tell. `proposals`: the other countries propose treaties
/// (`Switches::ai_agreements`), and the ones waiting are the player's to answer.
fn read(snap: &Snapshot, proposals: bool, memory: &mut Memory) -> Reading {
    let mut out = Vec::new();
    if snap.player.is_some() {
        conflicts(snap, &mut out);
        occupation(snap, memory, &mut out);
        entries(snap, &mut out);
        against(snap, &mut out);
        offers(snap, proposals, &mut out);
        deals(snap, &mut out);
        money(snap, &mut out);
        let view = snap.government.as_deref();
        if let Some(p) = view.and_then(|g| g.payroll.as_deref()) {
            out.extend(payroll(p.paid, snap.date, &mut memory.late));
        }
        borders(snap, &mut out);
        orders(snap, &mut out);
        laws(snap, &mut out);
        research(snap, memory, &mut out);
        works(snap, memory, &mut out);
    }
    Reading {
        date: snap.date,
        me: snap.player.clone(),
        fiscal: snap.journal.as_deref().map(|j| j.month),
        events: out,
    }
}

/// The crises, the calls of the allies, the wars and the front's ammunition.
fn conflicts(snap: &Snapshot, out: &mut Vec<Event>) {
    use bf_sim::war::Stage;
    if let Some(v) = snap.crises.as_deref() {
        let can = snap
            .journal
            .as_deref()
            .is_some_and(|j| j.entry("forces").is_some());
        for l in &v.crises {
            let rival = l.rival().to_owned();
            let entry = Goto::Entry(format!("{}{}", crate::screens::journal::CRISIS, l.id));
            match (l.role, l.stage) {
                (Role::Target, Stage::Waiting) => {
                    let (left, total) = (u32::from(l.weeks_left), u32::from(l.deadline_weeks));
                    let what = What::Answer {
                        rival,
                        weeks: l.weeks_left,
                    };
                    let group = format!("answer.{}", l.id);
                    out.push(Event {
                        since: Some(began(snap.date, left, total)),
                        deadline: Some(Deadline { left, total }),
                        ..situation(group, Kind::Answer, Nature::Asks, what, entry)
                    });
                }
                (Role::Demander, Stage::Refused) => out.push(situation(
                    format!("refused.{}", l.id),
                    Kind::Refused,
                    Nature::Asks,
                    What::Refused { rival },
                    entry,
                )),
                _ => {}
            }
            if l.rival_mobilized() {
                let rival = l.rival().to_owned();
                out.push(situation(
                    format!("mobilized.{}", l.id),
                    Kind::RivalMobilized,
                    Nature::Bad,
                    What::RivalMobilized { rival, can },
                    if can { Goto::Mobilize } else { Goto::Nowhere },
                ));
            }
        }
        for c in &v.calls {
            let (left, total) = (u32::from(c.weeks_left), u32::from(c.call_weeks));
            let entry = Goto::Entry(format!("{}{}", crate::screens::journal::CALL, c.war));
            let group = format!("call.{}", c.war);
            out.push(Event {
                since: Some(began(snap.date, left, total)),
                deadline: Some(Deadline { left, total }),
                ..situation(
                    group,
                    Kind::Call,
                    Nature::Asks,
                    What::Call(c.clone()),
                    entry,
                )
            });
        }
        for w in &v.wars {
            let (ours, theirs) = if w.side_a.contains(&v.me) {
                (&w.side_a, &w.side_b)
            } else {
                (&w.side_b, &w.side_a)
            };
            let what = What::War {
                theirs: theirs.clone(),
                allies: ours.len().saturating_sub(1),
            };
            let group = format!("war.{}", w.id);
            out.push(Event {
                since: Some(day(w.since)),
                ..situation(group, Kind::War, Nature::Bad, what, Goto::War)
            });
        }
    }
    if let Some(v) = snap.fleet.as_deref()
        && let idle = v.idle()
        && let Some(&first) = idle.first()
    {
        let what = What::IdleFleet {
            first,
            count: idle.len(),
            coast: !v.out_of_reach(),
        };
        let kind = Kind::IdleFleet;
        out.push(situation(
            "idle-fleet".into(),
            kind,
            Nature::Bad,
            what,
            Goto::Fleet,
        ));
    }
    let ammunition = snap.war.as_deref().and_then(|v| v.ammunition.as_ref());
    if let Some(a) = ammunition.filter(|a| a.rationed) {
        out.push(situation(
            "ammunition".into(),
            Kind::Ammunition,
            Nature::Bad,
            What::Ammunition(a.share),
            Goto::Supplies,
        ));
    }
}

/// The state's payroll falls into arrears, and is paid in full again: told after four weeks of it,
/// because the cash may stay around the line for a while. `late`: the last day in arrears.
fn payroll(paid: Fixed, today: Date, late: &mut Option<Date>) -> Option<Event> {
    if paid < Fixed::ONE {
        *late = Some(today);
        return Some(situation(
            "payroll-late".into(),
            Kind::PayrollLate,
            Nature::Bad,
            What::PayrollLate(paid.to_f64_lossy()),
            Goto::Payroll,
        ));
    }
    late.take_if(|last| today.to_days() - last.to_days() >= 28)?;
    Some(news(
        format!("payroll-paid.{}.{}.{}", today.year, today.month, today.day),
        Kind::PayrollPaid,
        Nature::Good,
        What::PayrollPaid,
        Goto::Payroll,
        today,
    ))
}

/// The hostility from which its growth is worth a notice, per mille.
const HOSTILE: i32 = 150;

/// The land that changed hands since the last look, and what the land the player holds lacks.
fn occupation(snap: &Snapshot, memory: &mut Memory, out: &mut Vec<Event>) {
    let Some(me) = &snap.player else {
        return;
    };
    let view = snap.occupation.as_deref();
    let all = || view.iter().flat_map(|v| &v.states);
    let now = Held {
        ours: all().filter(|s| s.by == *me).map(|s| s.state).collect(),
        lost: all().filter(|s| s.owner == *me).map(|s| s.state).collect(),
    };
    let on = snap.date;
    if let Some(was) = &memory.held {
        for s in all() {
            let key = |what: &str| format!("{what}.{}.{}", s.state, on.to_days());
            if s.by == *me && !was.ours.contains(&s.state) {
                out.push(news(
                    key("taken"),
                    Kind::StateTaken,
                    Nature::Good,
                    What::StateTaken {
                        state: s.state,
                        owner: s.owner.clone(),
                    },
                    Goto::State(s.state),
                    on,
                ));
            }
            if s.owner == *me && !was.lost.contains(&s.state) {
                out.push(news(
                    key("lost"),
                    Kind::StateLost,
                    Nature::Bad,
                    What::StateLost {
                        state: s.state,
                        by: s.by.clone(),
                    },
                    Goto::State(s.state),
                    on,
                ));
            }
        }
    }
    if memory.held.as_ref() != Some(&now) {
        memory.held = Some(now);
    }
    let Some(view) = view else {
        return;
    };
    let mut short: Vec<_> = view
        .held_by(me)
        .filter(|s| s.garrisoned().short())
        .collect();
    short.sort_by_key(|s| std::cmp::Reverse(s.need));
    if !short.is_empty() {
        out.push(situation(
            "garrison".into(),
            Kind::GarrisonShort,
            Nature::Bad,
            What::GarrisonShort {
                kept: short.iter().map(|s| s.kept).sum(),
                need: short.iter().map(|s| s.need).sum(),
                states: short.iter().map(|s| s.state).collect(),
            },
            Goto::Garrison,
        ));
    }
    let mut hostile: Vec<_> = (view.held_by(me))
        .filter(|s| s.trend > 0 && (HOSTILE..1000).contains(&s.resistance))
        .collect();
    hostile.sort_by_key(|s| std::cmp::Reverse(s.resistance));
    if let Some(worst) = hostile.first() {
        out.push(situation(
            "resistance".into(),
            Kind::ResistanceGrowing,
            Nature::Bad,
            What::ResistanceGrowing {
                states: hostile.iter().map(|s| s.state).collect(),
                level: worst.resistance,
                trend: worst.trend,
            },
            Goto::State(worst.state),
        ));
    }
}

/// How bad a trouble of the treasury is, the worst first.
fn severity(f: Fiscal) -> u8 {
    match f {
        Fiscal::ShutOut => 0,
        Fiscal::Unfunded => 1,
        Fiscal::PurchasesCut => 2,
        Fiscal::Inflation => 3,
        Fiscal::DebtRoom => 4,
        Fiscal::NoWorksBudget => 5,
    }
}

/// The entries of the Agendas that go badly: the treasury's in one notice, the revolts, the civil
/// wars and the economic crisis.
fn entries(snap: &Snapshot, out: &mut Vec<Event>) {
    if let Some(months) = snap.slump_over {
        let d = snap.date;
        out.push(news(
            format!("slump-over.{}.{}", d.year, d.month),
            Kind::SlumpOver,
            Nature::Good,
            What::SlumpOver(months),
            Goto::Nowhere,
            d,
        ));
    }
    if let Some(e) = &snap.campaign_ended {
        out.push(news(
            format!("campaign-ended.{}.{}", e.month.0, e.month.1),
            Kind::CampaignEnded,
            Nature::Good,
            What::CampaignEnded(e.clone()),
            Goto::Nowhere,
            snap.date,
        ));
    }
    let Some(j) = snap.journal.as_deref() else {
        return;
    };
    if let Some((e, v)) = j.slump() {
        let goto = Goto::Entry(e.id.clone());
        let what = What::Slump(Box::new(v.clone()));
        out.push(Event {
            since: Some(v.since),
            ..situation("slump".into(), Kind::Slump, Nature::Bad, what, goto)
        });
    }
    let mut fiscal: Vec<(bool, u8, Event)> = Vec::new();
    for e in j.entries.iter().filter(|e| e.tone != Tone::Neutral) {
        let what = || What::Entry {
            title: e.title.clone(),
            cause: e.cause.clone(),
        };
        let entry = || Goto::Entry(e.id.clone());
        match &e.kind {
            journal::Kind::Fiscal(f) => {
                let goto = match e.screen {
                    journal::Screen::Money => Goto::Money,
                    journal::Screen::Debt => Goto::Debt,
                    _ => Goto::Budget,
                };
                let line = Event {
                    key: e.id.clone(),
                    ..situation("fiscal".into(), Kind::Fiscal, Nature::Bad, what(), goto)
                };
                fiscal.push((e.tone != Tone::Danger, severity(*f), line));
            }
            journal::Kind::Revolt(_) => out.push(situation(
                e.id.clone(),
                Kind::Revolt,
                Nature::Bad,
                what(),
                entry(),
            )),
            journal::Kind::CivilWar(_) => out.push(situation(
                e.id.clone(),
                Kind::CivilWar,
                Nature::Bad,
                what(),
                entry(),
            )),
            _ => {}
        }
    }
    fiscal.sort_by_key(|(mild, severity, _)| (*mild, *severity));
    out.extend(fiscal.into_iter().map(|(_, _, e)| e));
}

/// What the others intend against the country, and the characters of the time.
fn against(snap: &Snapshot, out: &mut Vec<Event>) {
    let Some(h) = snap.history.as_deref() else {
        return;
    };
    for a in &h.alerts {
        // A pressure that grew is the same pressure.
        let kind = match &a.what {
            AlertKind::Agenda(_) => Kind::AgendaAgainst,
            AlertKind::Push | AlertKind::PushGrew => Kind::PushAgainst,
        };
        out.push(Event {
            key: format!("{}.{}", kind.key(), a.by),
            since: Some(day((a.since.0, a.since.1, 1))),
            ..situation(
                kind.key().to_owned(),
                kind,
                Nature::Bad,
                What::Against(a.clone()),
                Goto::History,
            )
        });
    }
    for c in &h.characters {
        let Some((on, died)) = c.news(h.month) else {
            continue;
        };
        let what = What::Character {
            name: c.name.clone(),
            country: c.tag.clone(),
            role: c.role.clone(),
            died,
        };
        out.push(news(
            format!("character.{}.{died}", c.wikidata),
            Kind::Character,
            Nature::Own,
            what,
            Goto::History,
            day((on.0, on.1, on.2)),
        ));
    }
}

/// What others put before the player to sign, and the treaties they broke.
fn offers(snap: &Snapshot, proposals: bool, out: &mut Vec<Event>) {
    use crate::screens::journal as agendas;
    let table = snap.treaty_table.as_deref().filter(|_| proposals);
    for l in table.iter().flat_map(|t| &t.incoming) {
        let mut kinds: Vec<&'static str> = Vec::new();
        for c in &l.weighed.proposal.clauses {
            let k = c.kind.key();
            if !kinds.contains(&k) {
                kinds.push(k);
            }
        }
        let weeks = |days: i64| (days.max(0) + 6) / 7;
        // A request about to be taken back waits until that day.
        let by = match l.request {
            Some(crate::treaty_view::Request::Doubts(day)) => day,
            _ => l.deadline,
        };
        let left = weeks(by.to_days() - snap.date.to_days());
        let total = weeks(l.deadline.to_days() - l.sent.to_days());
        let offer = table.and_then(|t| l.peace(&t.me));
        let (kind, what) = match offer {
            Some(offer) => (
                Kind::PeaceOffer,
                What::PeaceOffer {
                    from: l.from.clone(),
                    offer,
                    by,
                    days: (by.to_days() - snap.date.to_days()).max(0),
                    request: l.request,
                },
            ),
            None => (
                Kind::Proposal,
                What::Proposal {
                    from: l.from.clone(),
                    kinds,
                    weeks: left,
                    guarantee: crate::screens::treaty_table::guarantee_key(l)
                        .map(|(key, _)| (key, l.to.clone())),
                },
            ),
        };
        let goto = Goto::Entry(format!("{}{}", agendas::RECEIVED, l.id));
        out.push(Event {
            since: Some(l.sent),
            deadline: Some(Deadline {
                left: left as u32,
                total: total as u32,
            }),
            ..situation(format!("proposal.{}", l.id), kind, Nature::Asks, what, goto)
        });
    }
    for w in table.iter().flat_map(|t| &t.withdrawn) {
        let nature = match w.instead {
            Some(_) => Nature::Own,
            None => Nature::Bad,
        };
        out.push(news(
            format!("peace-gone.{}.{}", w.from, w.date.to_days()),
            Kind::TableAnswer,
            nature,
            What::PeaceGone(w.clone()),
            Goto::Entry(agendas::TABLE.to_owned()),
            w.date,
        ));
    }
    // How the player's own ended; a counterproposal comes as a proposal received.
    use bf_sim::treaty_table::Outcome;
    let agreed: Vec<u32> = (snap.deals.iter())
        .flat_map(|v| v.deals.iter().map(|d| d.agreement))
        .collect();
    for t in table.iter() {
        for l in t.closed.iter().filter(|l| l.from == t.me) {
            let nature = match &l.outcome {
                Outcome::Countered(_) => continue,
                // An agreement on tariffs tells of itself, with what it did.
                Outcome::Signed(id) if agreed.contains(id) => continue,
                Outcome::Signed(_) => Nature::Good,
                _ => Nature::Bad,
            };
            out.push(news(
                format!("table.{}", l.id),
                Kind::TableAnswer,
                nature,
                What::TableAnswer(l.clone()),
                Goto::Entry(agendas::TABLE.to_owned()),
                l.date,
            ));
        }
    }
    let folder = snap.government.as_deref().and_then(|g| g.folder.as_ref());
    for o in folder.iter().flat_map(|f| &f.offers) {
        let id = o.id();
        out.push(Event {
            since: Some(day((o.since.0, o.since.1, 1))),
            ..situation(
                format!("offer.{id}"),
                Kind::FolderOffer,
                Nature::Asks,
                What::FolderOffer(o.clone()),
                Goto::Entry(format!("{}{id}", agendas::OFFER)),
            )
        });
    }
    let exits = snap.agreements.as_deref().and_then(|v| v.exits.as_deref());
    for x in exits.unwrap_or_default().iter().filter(|x| x.ours) {
        let d = x.date;
        out.push(news(
            format!(
                "left.{}.{}.{}.{}.{}",
                x.by, x.agreement, d.year, d.month, d.day
            ),
            Kind::PartnerLeft,
            Nature::Bad,
            What::PartnerLeft {
                agreement: x.agreement.clone(),
                by: x.by.clone(),
            },
            Goto::Entry(agendas::AGREEMENTS.to_owned()),
            d,
        ));
    }
}

/// The agreements on tariffs signed in the last months, and what the trade did since.
fn deals(snap: &Snapshot, out: &mut Vec<Event>) {
    let Some(v) = snap.deals.as_deref() else {
        return;
    };
    for d in &v.deals {
        let Some(since) = d.since else { continue };
        let mut tell = |later: bool, on: Date| {
            let sort = if later { "later" } else { "signed" };
            out.push(news(
                format!("deal.{}.{}.{sort}", d.agreement, d.tag),
                Kind::TradeDeal,
                Nature::Own,
                What::TradeDeal {
                    deal: Box::new(d.clone()),
                    year: v.year,
                    later,
                },
                Goto::Trade(d.tag.clone()),
                on,
            ));
        };
        tell(false, since);
        let then = Date::from_days(since.to_days() + DEAL_DAYS);
        // The pace of the year says nothing in its first weeks.
        if snap.date >= then && d.exports.pace.is_some() {
            tell(true, then);
        }
    }
}

/// The first crash of the largest exchange, a crowd before a building.
fn money(snap: &Snapshot, out: &mut Vec<Event>) {
    let mood = snap.government.as_deref().and_then(|g| g.mood.as_ref());
    let Some((v, tag)) = mood.and_then(|v| Some((v, v.crowd.as_ref()?))) else {
        return;
    };
    let what = What::Crowd {
        country: tag.clone(),
        fall: v.crash,
    };
    out.push(situation(
        "crowd".into(),
        Kind::Crowd,
        Nature::Bad,
        what,
        Goto::Money,
    ));
}

/// The changes of the borders that named the player and did not happen.
fn borders(snap: &Snapshot, out: &mut Vec<Event>) {
    for (n, date, op) in snap.refused.iter() {
        out.push(news(
            format!("border.{n}"),
            Kind::BorderRefused,
            Nature::Bad,
            What::BorderRefused(Box::new(op.clone())),
            Goto::Entry(crate::screens::journal::AGREEMENTS.to_owned()),
            *date,
        ));
    }
}

/// The works and the lines the player asked for that did not begin.
fn orders(snap: &Snapshot, out: &mut Vec<Event>) {
    use crate::refusals::Dropped;
    for r in snap.dropped.iter() {
        let to = match &r.what {
            Dropped::Work { .. } => Goto::Works,
            Dropped::Line { border, .. } => Goto::Line(border.0, border.1),
            Dropped::Method { state: Some(s), .. } => Goto::State(*s),
            // For the whole country it is the law on ownership that would have to change.
            Dropped::Method { state: None, .. } => Goto::Laws,
        };
        out.push(news(
            format!("order.{}", r.n),
            Kind::OrderRefused,
            Nature::Bad,
            What::OrderRefused(r.what.clone()),
            to,
            r.date,
        ));
    }
}

fn laws(snap: &Snapshot, out: &mut Vec<Event>) {
    let Some(live) = snap.laws.as_deref() else {
        return;
    };
    for c in &live.changes {
        let d = c.date;
        out.push(news(
            format!("law.{}.{}.{}.{}", c.to, d.year, d.month, d.day),
            Kind::Law,
            Nature::Own,
            What::Law { to: c.to, by: c.by },
            Goto::Laws,
            d,
        ));
    }
}

/// A technology whose industry can work with it, and could not at the last look.
fn research(snap: &Snapshot, memory: &mut Memory, out: &mut Vec<Event>) {
    let Some(r) = &snap.research else {
        return;
    };
    let moved = r.orders.as_deref().and_then(|v| v.moved.as_ref());
    if let Some(m) = moved {
        let on = Date::new(m.month.0, m.month.1, 1);
        out.push(news(
            format!("tech-order.{}.{}", m.tech, m.stage.key()),
            Kind::TechOrder,
            Nature::Good,
            What::Ordered {
                tech: m.tech,
                stage: m.stage,
                form: m.form,
            },
            Goto::Tech(m.tech),
            on,
        ));
    }
    if let Some(was) = &memory.stages {
        for (t, (now, was)) in r.stages.iter().zip(was).enumerate() {
            // The notice of the order already says it.
            let told = moved.is_some_and(|m| usize::from(m.tech) == t);
            if *now >= Stage::Industrial && *was < Stage::Industrial && !told {
                out.push(news(
                    format!("tech.{t}"),
                    Kind::Technology,
                    Nature::Good,
                    What::Technology(t as u16),
                    Goto::Research,
                    snap.date,
                ));
            }
        }
    }
    if memory.stages.as_ref() != Some(&r.stages) {
        memory.stages = Some(r.stages.clone());
    }
}

/// The work that was the largest of the government's queue and is done. One the player took off
/// the queue still had weeks to go.
fn works(snap: &Snapshot, memory: &mut Memory, out: &mut Vec<Event>) {
    let Some(v) = snap.works.as_deref() else {
        return;
    };
    let same = memory.works.as_ref().is_some_and(|m| {
        m.month == v.month
            && m.keys.len() == v.rows.len()
            && m.keys.iter().zip(&v.rows).all(|(k, r)| *k == r.key)
    });
    if same {
        return;
    }
    let was = memory.works.take();
    if let Some((l, date)) = was.and_then(|m| Some((m.largest?, m.date))) {
        let gone = !v.rows.iter().any(|r| r.key == l.key);
        let elapsed = (snap.date.to_days() - date.to_days()).max(0) / 7;
        if gone && l.weeks.is_some_and(|w| w <= elapsed + 2) {
            let d = snap.date;
            out.push(news(
                format!(
                    "work.{}.{}.{}.{}.{}",
                    l.building, l.state, d.year, d.month, d.day
                ),
                Kind::LargeWork,
                Nature::Good,
                What::LargeWork {
                    building: l.building,
                    state: l.state,
                    country: snap.player.clone().unwrap_or_default(),
                },
                Goto::Works,
                d,
            ));
        }
    }
    let largest = v
        .rows
        .iter()
        .max_by(|a, b| a.points.1.total_cmp(&b.points.1));
    memory.works = Some(Works {
        date: snap.date,
        month: v.month,
        keys: v.rows.iter().map(|r| r.key).collect(),
        largest: largest.map(|r| Largest {
            key: r.key,
            building: r.building.clone(),
            state: r.state,
            weeks: r.weeks,
        }),
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(month: u8, day: u8) -> Date {
        Date::new(1930, month, day)
    }

    fn reading(date: Date, events: Vec<Event>) -> Reading {
        Reading {
            date,
            me: Some("BRA".into()),
            fiscal: Some((date.year, date.month)),
            events,
        }
    }

    fn tech(n: u16, on: Date) -> Event {
        news(
            format!("tech.{n}"),
            Kind::Technology,
            Nature::Good,
            What::Technology(n),
            Goto::Research,
            on,
        )
    }

    fn holds(group: &str, kind: Kind) -> Event {
        let what = What::RivalMobilized {
            rival: "ARG".into(),
            can: true,
        };
        situation(group.into(), kind, Nature::Bad, what, Goto::Budget)
    }

    fn asks(id: u32, left: u32) -> Event {
        let what = What::Answer {
            rival: "ARG".into(),
            weeks: left as u16,
        };
        Event {
            deadline: Some(Deadline { left, total: 12 }),
            ..situation(
                format!("answer.{id}"),
                Kind::Answer,
                Nature::Asks,
                what,
                Goto::Entry(format!("crisis:{id}")),
            )
        }
    }

    fn groups(r: &Reader) -> Vec<&str> {
        r.notices().iter().map(|n| n.group.as_str()).collect()
    }

    /// What is there when the campaign opens is shown and not heard; what comes after is heard
    /// once.
    #[test]
    fn the_payroll_in_arrears_stands_and_its_end_is_told_once() {
        let mut late = None;
        let mut on = |paid: i64, month, day| {
            let e = payroll(Fixed::from_ratio(paid, 100), at(month, day), &mut late);
            e.map(|e| (e.kind, e.lasting))
        };
        assert_eq!(on(100, 1, 1), None, "paid from the start: nothing to tell");
        assert_eq!(on(40, 2, 1), Some((Kind::PayrollLate, true)));
        assert_eq!(on(100, 2, 8), None, "one good week is not the end");
        assert_eq!(on(90, 2, 15), Some((Kind::PayrollLate, true)));
        assert_eq!(on(100, 3, 14), None);
        assert_eq!(on(100, 3, 15), Some((Kind::PayrollPaid, false)));
        assert_eq!(on(100, 4, 15), None, "told once");
    }

    #[test]
    fn the_first_look_is_silent_and_an_arrival_is_heard_once() {
        let mut r = Reader::default();
        let old = || vec![holds("war.1", Kind::War), tech(3, at(1, 1))];
        r.apply(reading(at(1, 5), old()), false);
        assert_eq!(groups(&r), ["war.1", "technology"]);
        assert!(r.arrivals(8).is_empty());
        assert!(r.notices().iter().all(|n| !n.fresh));

        let mut more = old();
        more.push(holds("slump", Kind::Slump));
        r.apply(reading(at(1, 6), more.clone()), false);
        assert_eq!(r.arrivals(8), ["slump"]);
        r.apply(reading(at(1, 7), more), false);
        assert!(r.arrivals(8).is_empty());
        // Another country starts from what it finds.
        let mut other = reading(at(1, 8), vec![holds("war.2", Kind::War)]);
        other.me = Some("ARG".into());
        r.apply(other, false);
        assert_eq!(groups(&r), ["war.2"]);
        assert!(r.arrivals(8).is_empty());
    }

    /// What waits for an answer stands from the first look until the player looks at it, and goes
    /// on waiting; the rest never stands.
    #[test]
    fn what_waits_for_an_answer_stands_until_looked_at() {
        let mut r = Reader::default();
        let all = |left| vec![holds("war.1", Kind::War), asks(7, left), asks(8, left)];
        let standing = |r: &Reader| {
            let all = r.notices().iter().filter(|n| n.stands());
            all.map(|n| n.group.clone()).collect::<Vec<_>>()
        };
        r.apply(reading(at(1, 5), all(3)), false);
        assert_eq!(standing(&r), ["answer.8", "answer.7"]);
        assert!(r.arrivals(8).is_empty());
        r.see("answer.8");
        r.see_entry("crisis:7");
        assert!(standing(&r).is_empty());
        r.apply(reading(at(1, 12), all(2)), false);
        assert!(standing(&r).is_empty());
        assert_eq!(r.notices().len(), 3);
        let mut more = all(1);
        more.push(asks(9, 4));
        // A common proposal waits on its disc, with the time it has.
        more.push(Event {
            kind: Kind::Proposal,
            ..asks(10, 1)
        });
        r.apply(reading(at(1, 19), more), false);
        assert_eq!(standing(&r), ["answer.9"]);
        assert!(
            r.notices()
                .iter()
                .any(|n| n.group == "answer.10" && n.pressing())
        );
    }

    /// A notice out of sight is heard when it comes in sight, not before.
    #[test]
    fn a_notice_is_heard_when_it_comes_in_sight() {
        let mut r = Reader::default();
        r.apply(reading(at(1, 1), vec![]), false);
        let two = vec![holds("war.1", Kind::War), holds("war.2", Kind::War)];
        r.apply(reading(at(1, 2), two), false);
        assert_eq!(r.arrivals(1), ["war.2"]);
        assert_eq!(r.in_sight(1).1, 1);
        r.apply(reading(at(1, 3), vec![holds("war.1", Kind::War)]), false);
        assert_eq!(r.arrivals(1), ["war.1"]);
    }

    #[test]
    fn news_of_a_kind_share_a_notice_and_leave_after_thirty_days() {
        let mut r = Reader::default();
        r.apply(reading(at(1, 1), vec![]), false);
        r.apply(reading(at(1, 2), vec![tech(1, at(1, 2))]), false);
        r.apply(reading(at(1, 12), vec![tech(2, at(1, 12))]), false);
        assert_eq!(r.notices().len(), 1);
        assert_eq!(r.notices()[0].events.len(), 2);
        assert_eq!(r.notices()[0].since, Some(at(1, 12)));
        // One arrival, however many joined it.
        assert_eq!(r.arrivals(8).len(), 1);
        r.apply(reading(at(2, 5), vec![]), false);
        assert_eq!(r.notices()[0].events.len(), 1);
        r.apply(reading(at(2, 20), vec![tech(2, at(1, 12))]), false);
        assert!(r.notices().is_empty(), "told once, it does not come back");
        assert_eq!(r.log().len(), 2);
    }

    /// The thirty days do not run while the stack is open.
    #[test]
    fn news_does_not_age_while_it_is_read() {
        let mut r = Reader::default();
        r.apply(reading(at(1, 1), vec![]), false);
        r.apply(reading(at(1, 2), vec![tech(1, at(1, 2))]), false);
        r.apply(reading(at(4, 2), vec![]), true);
        assert_eq!(r.notices().len(), 1);
        r.apply(reading(at(5, 5), vec![]), false);
        assert!(r.notices().is_empty());
    }

    #[test]
    fn only_news_is_taken_off_by_hand() {
        let mut r = Reader::default();
        let all = || vec![holds("war.1", Kind::War), tech(1, at(1, 1))];
        r.apply(reading(at(1, 1), all()), false);
        r.dismiss("war.1");
        r.dismiss("technology");
        assert_eq!(groups(&r), ["war.1"]);
        r.apply(reading(at(1, 2), all()), false);
        assert_eq!(groups(&r), ["war.1"]);
    }

    /// The treasury's notice outlives one good month and goes away after the second.
    #[test]
    fn the_treasury_heals_after_two_good_months() {
        let mut r = Reader::default();
        r.apply(reading(at(1, 1), vec![]), false);
        let bad = || vec![holds("fiscal", Kind::Fiscal)];
        r.apply(reading(at(2, 1), bad()), false);
        assert_eq!(r.arrivals(8), ["fiscal"]);
        r.apply(reading(at(3, 1), vec![]), false);
        r.apply(reading(at(3, 20), vec![]), false);
        assert_eq!(groups(&r), ["fiscal"], "one good month, read twice");
        r.apply(reading(at(4, 1), bad()), false);
        r.apply(reading(at(5, 1), vec![]), false);
        assert_eq!(groups(&r), ["fiscal"], "the count starts again");
        r.apply(reading(at(6, 1), vec![]), false);
        assert!(r.notices().is_empty());
        assert!(r.arrivals(8).is_empty());
    }

    /// Back within six months it is the same situation, begun when it began; later it is another.
    #[test]
    fn a_situation_that_comes_back_soon_is_resumed_in_silence() {
        let mut r = Reader::default();
        r.apply(reading(at(1, 1), vec![]), false);
        let bad = || vec![holds("ammunition", Kind::Ammunition)];
        r.apply(reading(at(2, 1), bad()), false);
        assert_eq!(r.arrivals(8).len(), 1);
        r.apply(reading(at(3, 1), vec![]), false);
        assert!(r.notices().is_empty());
        r.apply(reading(at(6, 1), bad()), false);
        assert_eq!(r.notices()[0].since, Some(at(2, 1)));
        assert!(!r.notices()[0].fresh);
        assert!(r.arrivals(8).is_empty());
        r.apply(reading(at(7, 1), vec![]), false);
        let later = Date::new(1931, 2, 1);
        r.apply(reading(later, bad()), false);
        assert_eq!(r.notices()[0].since, Some(later));
        assert_eq!(r.arrivals(8).len(), 1);
    }

    /// What has a date to answer by comes first, the soonest at the front, and is never left out.
    #[test]
    fn a_deadline_stays_in_front_and_in_sight() {
        let mut r = Reader::default();
        let all = vec![
            tech(1, at(1, 1)),
            holds("war.1", Kind::War),
            asks(1, 9),
            asks(2, 3),
            asks(3, 6),
        ];
        r.apply(reading(at(1, 1), all), false);
        assert_eq!(
            groups(&r),
            ["answer.2", "answer.3", "answer.1", "war.1", "technology"]
        );
        let (shown, out) = r.in_sight(2);
        assert_eq!((shown.len(), out), (3, 2));
        assert!((shown[0].deadline().unwrap().share() - 0.25).abs() < 1e-6);
    }
}
