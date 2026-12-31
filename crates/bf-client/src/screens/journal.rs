//! The journal window (J): every entry of the player's country on the left, the one picked on
//! the right with where it comes from, the conditions that open and close it measured against
//! their limits, its milestones, the forces that push it, and a pin for the side panel.

use crate::hud::FolderRoom;
use crate::keys::{self, id};
use bf_i18n::{Arg as I18nArg, I18n};
use bf_ui_kit::theme::{sans, sans_medium};
use bf_ui_kit::tokens::{color, radius, size, space};
use bf_ui_kit::{Button, ButtonSize, TitlePath};
use egui::{Align2, Color32, Rect, Sense, Stroke, Ui, Vec2};

use super::list_tools::ListTools;
use super::region;
use crate::journal::{Arg, Cmp, Condition, Entry, Journal, Kind, Label, Tone, Value};
use crate::text::{date_long, money};
use crate::world::World;

/// Window size: two columns, short enough for 1280 × 720 under the HUD.
/// Kept beside the title for the button that closes the window.
const CLOSE_ROOM: f32 = 48.0;
const LIST_W: f32 = 330.0;
/// The smallest the player may make the window.
const MIN_WINDOW: Vec2 = FolderRoom::MIN;
const SCROLL_GUTTER: f32 = 16.0;

/// The open window: the entry picked.
#[derive(Clone, Debug, Default)]
pub struct Window {
    pub picked: Option<String>,
    /// The literacy campaign's order just given, until the simulation carries it out.
    pub literacy_sent: Option<bool>,
    /// The decision to free land, while it is open.
    pub liberate: Liberate,
    /// A decision clicked once and waiting for its confirmation (the entry id).
    pub confirm: Option<String>,
    /// The answer to a demand of independence, while it is open.
    pub demand: super::demand::DemandUi,
    /// The demand on another country being drafted (crisis).
    pub crisis_demand: super::crisis::DemandUi,
    /// A crisis's choice waiting for its confirmation.
    pub crisis: super::crisis::CrisisUi,
    /// A call's choice waiting for its confirmation.
    pub call: super::crisis::CallUi,
    /// The negotiation table: the draft, a counter, an answer waiting for its confirmation.
    pub table: super::treaty_table::TableUi,
    /// The agreements screen: a denunciation being weighed.
    pub agreements: super::agreements::AgreementsUi,
    /// The embargo decision: the country picked, a lift asked.
    pub embargo: super::embargo::EmbargoUi,
    /// The monuments decision: the order waiting for its confirmation.
    pub monuments: super::monuments::MonumentsUi,
    /// The gold standard decision: the choice waiting for its confirmation.
    pub gold: super::gold_decision::GoldUi,
    /// The orders against the economic crisis given and not read yet.
    pub orders: super::works_order::OrdersUi,
    /// The programme, the capital controls and the arms caps: the first click, and what was sent.
    pub decisions: super::agenda_decisions::DecisionsUi,
    /// Scorched earth: the confirmation waiting.
    pub scorch: super::scorch::ScorchUi,
    /// Resettlement: the state whose order waits for its confirmation.
    pub resettle: super::resettle::ResettleUi,
    /// The grant of the citizen's status: the community whose grant waits for its confirmation.
    pub status: super::status::StatusUi,
    /// The length of service being drafted, months (forces' entry).
    pub service: Option<u16>,
    /// Asked to open on the historical track: the list scrolls to it once.
    pub to_history: bool,
    /// The answer open on the page of the economic crisis.
    pub answer: Option<usize>,
    /// That page is scrolled, and its head goes in fewer lines.
    pub crisis_folded: bool,
    /// The entry whose link opened the decision: the way back leads to it.
    pub back: Option<String>,
    /// A decision or another inner screen shows in place of the list, as last drawn.
    pub inside: bool,
}

impl Window {
    /// The peace with `enemy`: its own proposal while one waits for the player's answer, a new
    /// draft otherwise.
    pub fn peace(table: Option<&crate::treaty_view::TableView>, me: &str, enemy: &str) -> Self {
        if let Some((line, _)) = table.and_then(|t| t.peace_from(enemy)) {
            return Self {
                picked: Some(format!("{RECEIVED}{}", line.id)),
                ..Self::default()
            };
        }
        Self {
            picked: Some(TABLE.to_owned()),
            table: super::treaty_table::TableUi::peace(me, enemy),
            ..Self::default()
        }
    }

    /// Back from an inner screen to the agendas, leaving what was being drafted in it; false when
    /// the agendas show already.
    pub fn up(&mut self) -> bool {
        if !std::mem::take(&mut self.inside) {
            return false;
        }
        self.decisions.leave();
        *self = Self {
            decisions: std::mem::take(&mut self.decisions),
            service: self.service.take(),
            answer: self.answer,
            crisis_folded: self.crisis_folded,
            picked: self.back.take(),
            ..Self::default()
        };
        true
    }

    /// What Escape closes: first what is open on the agreement's table, then the inner screen.
    pub fn escape(&mut self) -> bool {
        (self.drafting() && self.table.fold()) || self.up()
    }

    /// Something is being made in it and not sent yet: an agreement, a demand, a decision.
    pub fn half_made(&self) -> bool {
        self.inside || self.drafting() || self.service.is_some() || self.confirm.is_some()
    }

    /// The table shows, with an agreement being drafted.
    fn drafting(&self) -> bool {
        let picked = self.picked.as_deref();
        picked == Some(TABLE) || (self.table.counter.is_some() && picked != Some(AGREEMENTS))
    }

    /// The table of an agreement: its two sides ask for the widest window.
    pub fn two_sides(&self) -> bool {
        self.drafting()
            || self
                .picked
                .as_deref()
                .is_some_and(|p| p == TABLE || p.starts_with(RECEIVED))
    }
}

/// The name of the inner screen the window shows, if it shows one.
fn inside(
    i18n: &I18n,
    world: Option<&World>,
    demands: Option<&crate::demands_view::DemandsView>,
    orders: Option<&crate::journal::OrdersView>,
    crises: CrisisInput<'_>,
    table: &TableInput<'_>,
    window: &Window,
) -> Option<String> {
    let picked = window.picked.as_deref();
    let of = |prefix: &str| picked.and_then(|p| p.strip_prefix(prefix));
    let number = |prefix: &str| of(prefix).and_then(|id| id.parse::<u32>().ok());
    if picked == Some(LIBERATE) {
        return Some(i18n.tr("liberate-title"));
    }
    if let Some(d) = of(DEMAND).and_then(|u| demands?.demands.iter().find(|d| d.view.unit == u)) {
        return Some(super::demand::title(i18n, d));
    }
    if picked == Some(AGREEMENTS) && table.agreements.is_some() {
        return Some(i18n.tr("agreements-title"));
    }
    if picked == Some(NOTICES) && table.notices.is_some() {
        return Some(i18n.tr("notices-history-title"));
    }
    if picked == Some(GOLD) && table.gold.is_some() {
        return Some(i18n.tr("gold-decision-title"));
    }
    if picked == Some(CONTROLS) && table.capital().is_some() {
        return Some(i18n.tr("gold-controls"));
    }
    if picked == Some(ARMS) && table.caps().is_some() {
        return Some(i18n.tr("arms-decision-title"));
    }
    if picked == Some(PROGRAMME) && table.programme().is_some() {
        return Some(i18n.tr("programme-title"));
    }
    if picked == Some(ORDERS) && orders.is_some() {
        return Some(i18n.tr("slump-orders-title"));
    }
    if let Some(o) = of(OFFER).and_then(|id| table.folder?.offers.iter().find(|o| o.id() == id)) {
        return Some(super::folder_offer::title(i18n, o));
    }
    if let (Some(enemy), Some(war)) = (of(SCORCH), table.war)
        && super::scorch::fronts(war).iter().any(|(e, _)| *e == enemy)
    {
        return Some(super::scorch::title(i18n, enemy));
    }
    if let (Some(id), Some(war)) = (number(RESETTLE), table.war)
        && let Some((_, r)) = super::resettle::wars(war)
            .into_iter()
            .find(|(w, _)| *w == id)
    {
        return Some(super::resettle::title(i18n, r));
    }
    if picked == Some(STATUS) && table.status.is_some() {
        return Some(i18n.tr("status-title"));
    }
    if picked == Some(EMBARGO) && table.trade.is_some() {
        return Some(i18n.tr("embargo-title"));
    }
    if picked == Some(MONUMENTS) && table.monuments.is_some() {
        return Some(i18n.tr("monuments-title"));
    }
    if let Some(view) = table.view {
        if picked == Some(TABLE) || window.table.counter.is_some() {
            return Some(super::treaty_table::title(i18n, &window.table));
        }
        if let Some(l) = number(RECEIVED).and_then(|id| view.incoming.iter().find(|l| l.id == id)) {
            return Some(super::treaty_table::received_title(i18n, world, l));
        }
    }
    if let Some(c) = number(CALL).and_then(|id| crises.view?.calls.iter().find(|c| c.war == id)) {
        return Some(super::crisis::call_label(i18n, c));
    }
    if let Some(l) = number(CRISIS).and_then(|id| crises.view?.crises.iter().find(|c| c.id == id)) {
        return Some(super::crisis::title(i18n, l));
    }
    (picked == Some(CRISIS_DEMAND)).then(|| i18n.tr("crisis-demand-title"))
}

/// The id the decision "Libertar território" takes in `Window::picked`.
pub const LIBERATE: &str = "decision:liberate";
/// The prefix of the id a demand of independence takes in `Window::picked`, before the unit.
pub const DEMAND: &str = "decision:demand:";
/// The id the decision to demand of another country takes in `Window::picked`.
pub const CRISIS_DEMAND: &str = "decision:exigency";
/// The prefix of a crisis in `Window::picked`, before its id.
pub const CRISIS: &str = "crisis:";
/// The prefix of a call to honour an agreement in `Window::picked`, before the war's id.
pub const CALL: &str = "call:";
/// `Window::picked` set by a war's button: the war window opens.
pub const OPEN_WAR: &str = "open:war";
/// The id the agreements screen takes in `Window::picked`.
pub const AGREEMENTS: &str = "decision:agreements";
/// The id the page of the session's notices takes in `Window::picked`.
pub const NOTICES: &str = "decision:notices";
/// The id the gold standard decision takes in `Window::picked`.
pub const GOLD: &str = "decision:gold";
/// The id the decision on the capital controls takes in `Window::picked`.
pub const CONTROLS: &str = "decision:controls";
/// The id the decision on the treaties' arms caps takes in `Window::picked`.
pub const ARMS: &str = "decision:arms";
/// The id the decision to start a nuclear programme takes in `Window::picked`.
pub const PROGRAMME: &str = "decision:programme";
/// The id the orders against the economic crisis take in `Window::picked`.
pub const ORDERS: &str = "decision:crisis-orders";
/// The prefix of the scorched earth decision in `Window::picked`, before the enemy's tag.
pub const SCORCH: &str = "decision:scorch:";
/// The prefix of the resettlement decision in `Window::picked`, before the colonial war's id.
pub const RESETTLE: &str = "decision:resettle:";
/// The id the grant of the citizen's status takes in `Window::picked`.
pub const STATUS: &str = "decision:status";
/// The id the monuments decision takes in `Window::picked`.
pub const MONUMENTS: &str = "decision:monuments";
/// The id the embargo decision takes in `Window::picked`.
pub const EMBARGO: &str = "decision:embargo";
/// The id the negotiation table takes in `Window::picked`.
pub const TABLE: &str = "decision:treaty";
/// The prefix of a proposal received in `Window::picked`, before its id.
pub const RECEIVED: &str = "proposal:";
/// The prefix of an act a folder of the government proposes in `Window::picked`, before its id.
pub const OFFER: &str = "offer:";

/// The decision to free land: the option picked (index into the view's options), independent
/// or subject, and whether the player is at the confirmation step.
#[derive(Clone, Debug, Default)]
pub struct Liberate {
    pub option: Option<usize>,
    pub subject: bool,
    pub confirming: bool,
    /// The land asked for on the map.
    pub pick: Option<super::map_pick::Request>,
    /// The name of the country that would be born, for its tag and its land: it takes a look at
    /// every state and country, too much for each frame.
    pub born: Option<(String, Vec<String>, String)>,
}

#[derive(Default)]
pub struct Response {
    pub close: bool,
    /// The player finished moving or resizing the window.
    pub place_done: bool,
    /// Entry ids whose pin was toggled.
    pub toggle_pin: Vec<String>,
    pub open: Option<crate::journal::Screen>,
    /// A decision of this window an entry leads to (its id in `Window::picked`).
    pub decide: Option<&'static str>,
    /// The player confirmed freeing land: (states, the catalogue's tag, as a subject).
    pub liberate: Option<(Vec<String>, Option<String>, bool)>,
    /// The player confirmed mobilizing (`true`) or sending the reserve home (`false`).
    pub mobilize: Option<bool>,
    /// The player confirmed starting (`true`) or stopping the literacy campaign.
    pub literacy: Option<bool>,
    /// The player confirmed a new length of military service, months.
    pub service_months: Option<u16>,
    /// The player confirmed an answer to a demand of independence: (unit, answer).
    pub answer: Option<(String, bf_sim::borders::independence::Answer)>,
    /// The player confirmed a demand on another country: the target and the proposal.
    pub crisis_demand: Option<(String, bf_sim::treaty::Proposal)>,
    /// The player, target of a crisis, accepted (`true`) or refused it.
    pub crisis_answer: Option<(u32, bool)>,
    /// The player, after a refusal, declared war (`true`) or backed down.
    pub declare: Option<(u32, bool)>,
    /// The player, called by an agreement into war `0`, honoured it (`true`) or not.
    pub call_answer: Option<(u32, bool)>,
    /// The demand being drafted, to weigh (`None` off the demand screen).
    pub draft: Option<(String, bf_sim::treaty::Proposal)>,
    /// The player proposed an agreement, or answered a proposal received.
    pub treaty: Option<super::treaty_table::Sent>,
    /// Open the war window (from a war's line).
    pub open_war: bool,
    /// The player confirmed denouncing this agreement.
    pub denounce: Option<u32>,
    /// The player confirmed denouncing the caps by type of this agreement (AL6).
    pub denounce_arms: Option<u32>,
    /// The player confirmed giving (`true`) or withdrawing scorched earth against this enemy.
    pub scorch: Option<(String, bool)>,
    /// The player confirmed resettling this region (a state of a colonial war's unit).
    pub resettle: Option<u32>,
    /// The player confirmed granting the citizen's status: (unit, community).
    pub grant_status: Option<(String, u16)>,
    /// The player confirmed imposing (`true`) or lifting an embargo on this country.
    pub embargo: Option<(String, bool)>,
    /// The player confirmed building (or authorising) this monument.
    pub monument: Option<String>,
    /// Show the place of this monument on the map: the window closes.
    pub goto_monument: Option<String>,
    /// The player confirmed a choice of exchange regime (`None` inside: back to the rule).
    pub gold: Option<Option<bf_sim::econ::gold::GoldChoice>>,
    /// The player confirmed turning the capital controls on (`true`) or off.
    pub controls: Option<bool>,
    /// The player confirmed passing an arms cap, or chose where a secret breach is made.
    pub arms: Vec<bf_sim::game::GameCommand>,
    /// The player ordered against the crisis: works, per mille of GDP a year, and the taxes held.
    pub crisis_orders: Option<(u16, bool)>,
    /// The player started a nuclear programme, of its own or signing what its defence folder
    /// proposed, at this share of GDP a year, per mille.
    pub programme: Option<u16>,
    /// The player signed the conscription law its defence folder proposed.
    pub law: Option<u16>,
    /// The player refused an act a folder of the government proposed.
    pub refuse_offer: Option<bf_sim::delegation::RareAct>,
    /// The proposal on the negotiation table, to weigh (`None` off the table).
    pub treaty_draft: Option<crate::treaty_view::Draft>,
    /// Open this agreement in the list of agreements; the draft on the table stays.
    pub open_agreement: Option<u32>,
    /// Show this state (index into the map's states) on the map: the window closes.
    pub goto_state: Option<usize>,
}

/// What the journal shows of the negotiation table.
#[derive(Clone, Copy, Default)]
pub struct TableInput<'a> {
    /// `None` with the `negotiation` rule off.
    pub view: Option<&'a crate::treaty_view::TableView>,
    pub draft: Option<&'a crate::treaty_view::Weighed>,
    pub flags: Option<&'a crate::flags::Flags>,
    pub catalogue: Option<&'a bf_sim::treaty::ClauseCatalogue>,
    pub today: Option<laplace_schelling::calendar::Date>,
    /// The player's agreements, breaches and reputations.
    pub agreements: Option<&'a crate::agreements_view::AgreementsView>,
    /// The player's trade by partner and embargoes (the embargo decision).
    pub trade: Option<&'a crate::tariff_view::TariffView>,
    /// The monuments of the player's states; `None` with `monuments` off.
    pub monuments: Option<&'a crate::monuments_view::MonumentsView>,
    /// The exchange regime and its choices; `None` with the gold standard off.
    pub gold: Option<&'a crate::gold_view::GoldView>,
    /// What the folders of the government propose; `None` with `folder_delegation` off.
    pub folder: Option<&'a crate::folder_view::FolderView>,
    /// The player's wars (scorched earth, with its rule on).
    pub war: Option<&'a crate::war_view::WarView>,
    /// The colonial units by community (grant of the citizen's status); `None` with
    /// `community_support` off.
    pub status: Option<&'a crate::status_view::StatusView>,
    /// The player's forces: the arms caps on them and the nuclear programme.
    pub forces: Option<&'a crate::forces_view::ForcesView>,
    /// What the session told the player, and the tree that names its technologies.
    pub notices: Option<&'a crate::notices::Reader>,
    pub tree: Option<&'a bf_sim::research::TechTree>,
}

impl<'a> TableInput<'a> {
    /// The exchange and the capital across the border; `None` without the rule of capital.
    fn capital(
        &self,
    ) -> Option<(
        &'a crate::gold_view::GoldView,
        &'a crate::gold_view::CapitalView,
    )> {
        let g = self.gold?;
        Some((g, g.capital.as_ref()?))
    }

    /// The orders, with a treaty's cap by type on the country.
    fn caps(&self) -> Option<&'a crate::orders_view::OrdersView> {
        self.forces?.orders.as_ref().filter(|o| !o.caps.is_empty())
    }

    /// The nuclear programme, offered or under way.
    fn programme(&self) -> Option<&'a crate::forces_view::ProgrammeView> {
        let p = self.forces?.programme.as_ref()?;
        super::agenda_decisions::programme_page(p).then_some(p)
    }

    /// The offer of a programme by the defence folder, to sign or refuse.
    fn programme_offer(&self) -> Option<&'a crate::folder_view::OfferLine> {
        use bf_sim::delegation::RareAct;
        let mut offers = self.folder?.offers.iter();
        offers.find(|o| matches!(o.act, RareAct::NuclearProgramme { .. }))
    }
}

/// What the journal shows of crises: the player's, the draft's weighing, and the country picked
/// on the map as the target of a demand.
#[derive(Clone, Copy, Default)]
pub struct CrisisInput<'a> {
    pub view: Option<&'a crate::crisis_view::CrisisView>,
    pub draft: Option<&'a crate::crisis_view::DraftWeighing>,
    pub me: Option<&'a str>,
    pub target: Option<&'a str>,
}

/// Formats a value.
pub fn value(i18n: &I18n, v: Value) -> String {
    // From 10 up the decimal is noise.
    let pct = |p: f64| crate::text::pct_read(i18n, if p.abs() < 10.0 { p } else { p.round() });
    // A value never breaks across lines.
    let out = match v {
        Value::Share(s) => pct(s * 100.0),
        Value::Percent(p) => pct(p),
        Value::Rate(p) => super::budget::pct(i18n, p, 1),
        Value::Money(m) if m < 0.0 => format!("−{}", money(i18n, -m)),
        Value::Money(m) => money(i18n, m),
        Value::MoneyShort(m) => crate::text::money_short(i18n, m),
        Value::Weeks(w) => i18n.tr_args(
            "journal-weeks",
            &[("weeks", I18nArg::String(i18n.int(w.round() as i64)))],
        ),
        Value::Count(n) => i18n.int(n),
        Value::Year(y) => y.to_string(),
        Value::Number(x) => i18n.decimal(x, 2),
        Value::Whole(x) if x > 0.0 && x < 0.5 => i18n.tr("journal-under-one"),
        Value::Whole(x) => i18n.int(x.round() as i64),
    };
    out.replace(' ', "\u{a0}")
}

/// Formats a label.
pub fn text(i18n: &I18n, world: Option<&World>, l: &Label) -> String {
    let args: Vec<(&str, I18nArg<'_>)> = l
        .args
        .iter()
        .map(|(name, a)| {
            let s = match a {
                Arg::Value(v) => value(i18n, *v),
                Arg::Key(id) => i18n.tr(id),
                Arg::Work(building, state) => {
                    super::monuments::work_name(i18n, world, building, *state)
                }
                Arg::State(id) => world
                    .and_then(|w| w.states.get(usize::from(*id).checked_sub(1)?))
                    .map(|s| crate::text::state_name(i18n, &s.def))
                    .unwrap_or_else(|| "—".into()),
                Arg::Date(d) => date_long(i18n, *d),
                Arg::Article(tag) => crate::text::country_article(i18n, tag),
            };
            (*name, I18nArg::String(s))
        })
        .collect();
    i18n.tr_args(&l.id, &args)
}

pub fn tone_color(tone: Tone) -> Color32 {
    match tone {
        Tone::Neutral => color::ACCENT,
        Tone::Warning => color::ACCENT_HOVER,
        Tone::Danger => color::DANGER,
    }
}

/// The group an entry is listed under.
fn group_key(kind: &Kind) -> &'static str {
    match kind {
        Kind::Works | Kind::LargeWork => "journal-group-works",
        Kind::Research => "journal-group-research",
        Kind::Fiscal(_) | Kind::Gold | Kind::Slump { .. } => "journal-group-fiscal",
        Kind::Movement(_) | Kind::PendingLaw(_) | Kind::LawChanges => "journal-group-politics",
        Kind::Forces { .. }
        | Kind::Revolt(_)
        | Kind::CivilWar(_)
        | Kind::NuclearProgramme { .. }
        | Kind::Aging => "journal-group-forces",
        Kind::Campaign { .. } => "journal-group-society",
    }
}

/// Agendas first: entries with a condition and a consequence. Then what is only followed.
const AGENDAS: [&str; 4] = [
    "journal-group-politics",
    "journal-group-society",
    "journal-group-fiscal",
    "journal-group-forces",
];
const FOLLOWED: [&str; 2] = ["journal-group-works", "journal-group-research"];

fn is_agenda(kind: &Kind) -> bool {
    AGENDAS.contains(&group_key(kind))
}

/// [`one_line`] painted centred on `at.y`, from `at.x` on (`Align::Min`) or up to it; the width it
/// takes. The one place where the lines of a table made of cells are drawn.
pub fn put_line(
    ui: &Ui,
    text: &str,
    (font, tint): (egui::FontId, Color32),
    at: egui::Pos2,
    align: egui::Align,
    room: f32,
) -> f32 {
    let (g, _) = one_line(ui.painter(), text, font, tint, room);
    let size = g.size();
    let x = match align {
        egui::Align::Min => at.x,
        egui::Align::Center => at.x - size.x / 2.0,
        egui::Align::Max => at.x - size.x,
    };
    ui.painter()
        .galley(egui::pos2(x, at.y - size.y / 2.0), g, tint);
    size.x
}

/// One line of text no wider than `width`, ended with "…" when it does not fit; the flag
/// says whether it was cut. A number is never cut: when the text holds one, the "…" falls in
/// the words before it ("Fábrica de máq… em 55 estados"), unless the number's part alone does
/// not fit.
pub fn one_line(
    p: &egui::Painter,
    text: &str,
    font: egui::FontId,
    tint: Color32,
    width: f32,
) -> (std::sync::Arc<egui::Galley>, bool) {
    let cut_job = |text: &str, width: f32| {
        let mut job = egui::text::LayoutJob::simple_singleline(text.to_owned(), font.clone(), tint);
        job.wrap = egui::text::TextWrapping {
            max_width: width.max(10.0),
            max_rows: 1,
            break_anywhere: false,
            overflow_character: Some('…'),
        };
        p.layout_job(job)
    };
    // The galley keeps the whole text when it elides: the width says whether it fits.
    let fits = p
        .layout_no_wrap(text.to_owned(), font.clone(), tint)
        .size()
        .x
        <= width.max(10.0);
    let galley = cut_job(text, width);
    if fits {
        return (galley, false);
    }
    if let Some(at) = number_tail(text) {
        let tail = &text[at..];
        let tail_w = p
            .layout_no_wrap(tail.to_owned(), font.clone(), tint)
            .size()
            .x;
        let room = width - tail_w;
        if room >= 24.0 {
            let head = fit_words(p, &text[..at], &font, tint, room);
            // The tail starts at a space: "Fábrica de máq…" + " em 55 estados".
            return (p.layout_no_wrap(format!("{head}{tail}"), font, tint), true);
        }
    }
    (galley, true)
}

/// The longest start of `text`, by characters, that with "…" fits in `width`.
fn fit_words(
    p: &egui::Painter,
    text: &str,
    font: &egui::FontId,
    tint: Color32,
    width: f32,
) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut n = chars.len();
    loop {
        let head: String = chars[..n].iter().collect::<String>().trim_end().to_owned() + "…";
        if n == 0 || p.layout_no_wrap(head.clone(), font.clone(), tint).size().x <= width {
            return head;
        }
        n -= 1;
    }
}

/// Where the part of `text` that holds its first number starts, at the space before it: the
/// word with the first digit, with a short word before it (" em 55 estados"); `None` without
/// a digit or when the number opens the text.
pub fn number_tail(text: &str) -> Option<usize> {
    let digit = text.find(|c: char| c.is_ascii_digit())?;
    let word = text[..digit].rfind(' ').map_or(0, |i| i + 1);
    if word == 0 {
        return None;
    }
    let before = text[..word - 1].rfind(' ').map_or(0, |i| i + 1);
    let short = text[before..word - 1].chars().count() <= 3 && before > 0;
    Some(if short { before - 1 } else { word - 1 })
}

/// The mark at the head of a line: drawn, since the fonts lack the geometric glyphs.
#[derive(Clone, Copy)]
pub enum Mark {
    /// A filled dot: the condition holds.
    Holds,
    /// A ring: it does not.
    Fails,
    /// A small dot: the simulation does not tell.
    Unknown,
    /// A filled diamond: a milestone reached.
    Reached,
    /// An empty diamond: one still ahead.
    Ahead,
    Plus,
    Minus,
}

pub fn mark(ui: &mut Ui, m: Mark, tint: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(12.0, 16.0), Sense::hover());
    let c = rect.center();
    let p = ui.painter();
    let diamond = |r: f32| {
        vec![
            c + Vec2::new(0.0, -r),
            c + Vec2::new(r, 0.0),
            c + Vec2::new(0.0, r),
            c + Vec2::new(-r, 0.0),
        ]
    };
    match m {
        Mark::Holds => {
            p.circle_filled(c, 4.0, tint);
        }
        Mark::Fails => {
            p.circle_stroke(c, 3.5, Stroke::new(1.3, tint));
        }
        Mark::Unknown => {
            p.circle_filled(c, 1.8, tint);
        }
        Mark::Reached => {
            p.add(egui::Shape::convex_polygon(
                diamond(4.5),
                tint,
                Stroke::NONE,
            ));
        }
        Mark::Ahead => {
            p.add(egui::Shape::closed_line(
                diamond(4.0),
                Stroke::new(1.3, tint),
            ));
        }
        Mark::Plus => {
            p.hline(c.x - 4.0..=c.x + 4.0, c.y, Stroke::new(1.6, tint));
            p.vline(c.x, c.y - 4.0..=c.y + 4.0, Stroke::new(1.6, tint));
        }
        Mark::Minus => {
            p.hline(c.x - 4.0..=c.x + 4.0, c.y, Stroke::new(1.6, tint));
        }
    }
}

/// A thin progress bar across `width`.
pub fn bar(ui: &mut Ui, share: f32, fill: Color32, width: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 5.0), Sense::hover());
    super::gov_ui::share_bar(ui, rect, share, fill, true);
}

#[allow(clippy::too_many_arguments)]
pub fn show(
    ui: &mut Ui,
    room: FolderRoom,
    i18n: &I18n,
    world: Option<&World>,
    journal: Option<&Journal>,
    liberation: Option<&crate::sim::LiberationView>,
    demands: Option<&crate::demands_view::DemandsView>,
    history: Option<&crate::history_view::HistoryView>,
    crises: CrisisInput<'_>,
    table: TableInput<'_>,
    pinned: &[String],
    window: &mut Window,
    place: &mut crate::hud::WindowPlace,
) -> Response {
    let mut out = Response::default();
    let want = if window.two_sides() {
        FolderRoom::WIDE
    } else {
        FolderRoom::SIZE
    };
    let (rect, moved) = super::window_frame(ui, i18n, "journal", room, place, want);
    out.place_done |= moved;
    if window.picked.as_deref() == Some(OPEN_WAR) {
        window.picked = None;
        out.open_war = true;
    }
    // The folder's own proposal is the page of a programme, while it waits for an answer.
    if window.picked.as_deref() == Some(PROGRAMME)
        && let Some(o) = table.programme_offer()
    {
        window.picked = Some(format!("{OFFER}{}", o.id()));
    }
    let orders = journal.and_then(|j| j.slump()?.1.orders.as_ref());
    let mut up = false;
    // The table has the whole window for its sheets.
    let drafting = window.drafting() && table.view.is_some();
    let margin = if drafting {
        egui::vec2(space::LG, space::MD)
    } else {
        egui::Vec2::splat(space::XL)
    };
    region(ui, rect.shrink2(margin), |ui| {
        ui.horizontal(|ui| {
            let agendas = i18n.tr("journal-title");
            let inside = inside(i18n, world, demands, orders, crises, &table, window);
            window.inside = inside.is_some();
            let above = [agendas.as_str()];
            let path = TitlePath {
                up: if inside.is_some() { &above } else { &[] },
                here: inside.as_deref().unwrap_or(&agendas),
                tip: &keys::tip(ui.ctx(), &i18n.tr("journal-up"), crate::keys::id::BACK),
            }
            .show(
                ui,
                if drafting {
                    // The other party stands after it.
                    (ui.available_width() * 0.42).min(420.0)
                } else {
                    ui.available_width() - CLOSE_ROOM
                },
            );
            let key = path
                .nearest
                .is_some_and(|r| keys::single(ui, "journal.decision.back", 'B', r));
            up = path.pressed.is_some() || key;
            if drafting {
                ui.add_space(space::MD);
                let st = &mut window.table;
                super::treaty_table::show_party(ui, i18n, world, table.flags, st);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let label = i18n.tr("gov-close");
                let tip = keys::tip(ui.ctx(), &label, crate::keys::id::BACK);
                let close = bf_ui_kit::close_button(ui, &label, &tip);
                if close.clicked() || keys::single(ui, "journal.close", 'X', close.rect) {
                    out.close = true;
                }
                if drafting {
                    super::treaty_table::show_party_map(ui, i18n, &mut window.table);
                }
            });
        });
        if !drafting {
            bf_ui_kit::divider(ui);
        }
        if up {
            window.up();
        }
        // A decision takes the whole window: it is rare, and it asks for attention.
        if window.picked.as_deref() == Some(LIBERATE) {
            super::liberate::show(ui, i18n, world, liberation, &mut window.liberate, &mut out);
            return;
        }
        let demand = window
            .picked
            .as_deref()
            .and_then(|p| p.strip_prefix(DEMAND))
            .and_then(|unit| demands?.demands.iter().find(|d| d.view.unit == unit));
        if let (Some(d), Some(all)) = (demand, demands) {
            egui::ScrollArea::vertical()
                .id_salt("demand")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    // Clear of the scroll bar.
                    ui.set_max_width(ui.available_width() - space::LG);
                    super::scroll_keys(ui);
                    super::demand::show(ui, i18n, world, &all.tags, d, &mut window.demand, &mut out)
                });
            return;
        }
        // The agreements screen takes the whole window too.
        if let Some(view) = table
            .agreements
            .filter(|_| window.picked.as_deref() == Some(AGREEMENTS))
        {
            egui::ScrollArea::vertical()
                .id_salt("agreements")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    super::scroll_keys(ui);
                    ui.set_max_width(ui.available_width() - space::LG);
                    super::agreements::show(
                        ui,
                        i18n,
                        world,
                        view,
                        &mut window.agreements,
                        &mut out,
                    );
                });
            return;
        }
        // So does the page of the notices.
        if let Some(reader) = table
            .notices
            .filter(|_| window.picked.as_deref() == Some(NOTICES))
        {
            let src = super::notices::Source {
                i18n,
                world,
                tree: table.tree,
            };
            egui::ScrollArea::vertical()
                .id_salt("notices")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    super::scroll_keys(ui);
                    ui.set_max_width(ui.available_width() - space::LG);
                    super::notices::show_history(ui, &src, reader);
                });
            return;
        }
        // The gold standard decision takes the whole window too.
        if let Some(g) = table
            .gold
            .filter(|_| window.picked.as_deref() == Some(GOLD))
        {
            egui::ScrollArea::vertical()
                .id_salt("gold-decision")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.set_max_width(ui.available_width() - space::LG);
                    super::scroll_keys(ui);
                    out.gold = super::gold_decision::show(ui, i18n, g, &mut window.gold);
                });
            return;
        }
        // So do the capital controls, the arms caps and the nuclear programme.
        let page = window.picked.as_deref();
        let capital = table.capital().filter(|_| page == Some(CONTROLS));
        let caps = table.caps().filter(|_| page == Some(ARMS)).zip(crises.me);
        let programme = table.programme().filter(|_| page == Some(PROGRAMME));
        if capital.is_some() || caps.is_some() || programme.is_some() {
            let st = &mut window.decisions;
            let mut agreement = None;
            egui::ScrollArea::vertical()
                .id_salt("agenda-decision")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    use super::agenda_decisions as page;
                    ui.set_max_width(ui.available_width() - space::LG);
                    super::scroll_keys(ui);
                    if let Some((g, c)) = capital {
                        page::controls(ui, i18n, g, c, st, &mut out);
                    } else if let Some((v, me)) = caps {
                        agreement = page::caps(ui, i18n, me, v, table.agreements, st, &mut out);
                    } else if let Some(p) = programme {
                        page::programme(ui, i18n, p, st, &mut out);
                    }
                });
            if let Some(id) = agreement {
                window.decisions.leave();
                window.back = Some(ARMS.to_owned());
                window.picked = Some(AGREEMENTS.to_owned());
                window.agreements = super::agreements::AgreementsUi {
                    sought: Some(id),
                    ..Default::default()
                };
            }
            return;
        }
        // The orders against the economic crisis take the whole window too.
        if let Some(v) = orders.filter(|_| window.picked.as_deref() == Some(ORDERS)) {
            egui::ScrollArea::vertical()
                .id_salt("crisis-orders")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.set_max_width(ui.available_width() - space::LG);
                    super::scroll_keys(ui);
                    super::works_order::show(ui, i18n, v, &mut window.orders, &mut out);
                });
            // The way back stays the crisis the orders were opened from.
            if let Some(id) = out.decide.take() {
                window.gold = Default::default();
                window.picked = Some(id.to_owned());
            }
            return;
        }
        // An act a folder proposes takes the whole window too.
        let offer = window
            .picked
            .as_deref()
            .and_then(|p| p.strip_prefix(OFFER))
            .and_then(|id| table.folder?.offers.iter().find(|o| o.id() == id));
        if let Some(o) = offer {
            egui::ScrollArea::vertical()
                .id_salt("folder-offer")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.set_max_width(ui.available_width() - space::LG);
                    super::scroll_keys(ui);
                    if super::folder_offer::show(ui, i18n, o, table.trade, table.gold, &mut out) {
                        window.picked = None;
                    }
                });
            return;
        }
        // Scorched earth against an enemy takes the whole window too.
        let scorch_pick = window
            .picked
            .as_deref()
            .and_then(|p| p.strip_prefix(SCORCH))
            .map(str::to_owned);
        if let (Some(enemy), Some(war)) = (scorch_pick, table.war)
            && let Some((_, s)) = super::scorch::fronts(war)
                .into_iter()
                .find(|(e, _)| *e == enemy)
        {
            egui::ScrollArea::vertical()
                .id_salt("scorch")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.set_max_width(ui.available_width() - space::LG);
                    super::scroll_keys(ui);
                    super::scorch::show(ui, i18n, world, &enemy, s, &mut window.scorch, &mut out);
                });
            return;
        }
        // The resettlement of a colonial war's unit takes the whole window too.
        let resettle_pick = window
            .picked
            .as_deref()
            .and_then(|p| p.strip_prefix(RESETTLE))
            .and_then(|p| p.parse::<u32>().ok());
        if let (Some(id), Some(war)) = (resettle_pick, table.war)
            && let Some((_, r)) = super::resettle::wars(war)
                .into_iter()
                .find(|(w, _)| *w == id)
        {
            egui::ScrollArea::vertical()
                .id_salt("resettle")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.set_max_width(ui.available_width() - space::LG);
                    super::scroll_keys(ui);
                    super::resettle::show(ui, i18n, world, r, &mut window.resettle, &mut out);
                });
            return;
        }
        // The grant of the citizen's status takes the whole window too.
        if let Some(view) = table
            .status
            .filter(|_| window.picked.as_deref() == Some(STATUS))
        {
            // Its own scroll areas: the list of colonies and the one shown.
            super::status::show(ui, i18n, world, view, &mut window.status, &mut out);
            return;
        }
        // The embargo decision takes the whole window too.
        if let Some(view) = table
            .trade
            .filter(|_| window.picked.as_deref() == Some(EMBARGO))
        {
            egui::ScrollArea::vertical()
                .id_salt("embargo")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.set_max_width(ui.available_width() - space::LG);
                    super::scroll_keys(ui);
                    super::embargo::show(ui, i18n, world, view, &mut window.embargo, &mut out);
                });
            return;
        }
        // The monuments take the whole window too.
        if let Some(view) = table
            .monuments
            .filter(|_| window.picked.as_deref() == Some(MONUMENTS))
        {
            egui::ScrollArea::vertical()
                .id_salt("monuments")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.set_max_width(ui.available_width() - space::LG);
                    super::scroll_keys(ui);
                    super::monuments::show(ui, i18n, world, view, &mut window.monuments, &mut out);
                });
            return;
        }
        // The negotiation table and a proposal received take the whole window too.
        let picked_received = window
            .picked
            .as_deref()
            .and_then(|p| p.strip_prefix(RECEIVED))
            .and_then(|id| id.parse::<u32>().ok())
            .and_then(|id| table.view?.incoming.iter().find(|l| l.id == id));
        let on_table = window.drafting();
        if let Some(view) = table.view.filter(|_| on_table || picked_received.is_some()) {
            if on_table {
                if let Some(me) = crises.me {
                    out.treaty_draft = super::treaty_table::show_table(
                        ui,
                        i18n,
                        world,
                        table.catalogue,
                        me,
                        crises.target,
                        view,
                        table.draft,
                        table.flags,
                        &mut window.table,
                        &mut out,
                    );
                    if let Some(id) = out.open_agreement.take() {
                        window.picked = Some(AGREEMENTS.to_owned());
                        window.agreements.sought = Some(id);
                    }
                }
            } else if let Some(l) = picked_received {
                egui::ScrollArea::vertical()
                    .id_salt("treaty-table")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.set_max_width(ui.available_width() - space::LG);
                        super::scroll_keys(ui);
                        super::treaty_table::show_received(
                            ui,
                            i18n,
                            world,
                            l,
                            &mut window.table,
                            &mut out,
                        );
                    });
            }
            // An answer sent, or a counter dropped, goes back to the agendas.
            if out.treaty.is_some() {
                window.picked = None;
            }
            return;
        }
        // The decision to demand of another country, and a crisis, take the whole window too.
        let picked_crisis = window
            .picked
            .as_deref()
            .and_then(|p| p.strip_prefix(CRISIS))
            .and_then(|id| id.parse::<u32>().ok())
            .and_then(|id| crises.view?.crises.iter().find(|c| c.id == id));
        let picked_call = window
            .picked
            .as_deref()
            .and_then(|p| p.strip_prefix(CALL))
            .and_then(|id| id.parse::<u32>().ok())
            .and_then(|id| crises.view?.calls.iter().find(|c| c.war == id));
        let on_demand = window.picked.as_deref() == Some(CRISIS_DEMAND);
        if on_demand || picked_crisis.is_some() || picked_call.is_some() {
            egui::ScrollArea::vertical()
                .id_salt("crisis")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.set_max_width(ui.available_width() - space::LG);
                    super::scroll_keys(ui);
                    if let Some(c) = picked_call {
                        super::crisis::show_call(ui, i18n, c, &mut window.call, &mut out);
                    } else if let Some(l) = picked_crisis {
                        super::crisis::show_crisis(
                            ui,
                            i18n,
                            world,
                            l,
                            &mut window.crisis,
                            &mut out,
                        );
                    } else if let Some(me) = crises.me {
                        out.draft = super::crisis::show_demand(
                            ui,
                            i18n,
                            world,
                            me,
                            crises.target,
                            crises.draft,
                            history,
                            &mut window.crisis_demand,
                            &mut out,
                        );
                    }
                });
            return;
        }
        // UD4: the wars the country is in and the decisions they open, above every other; only with
        // a war.
        let war_group = |ui: &mut Ui, window: &mut Window| {
            let wars = crises.view.map_or(&[][..], |v| &v.wars);
            let decides = table.war.is_some_and(|w| {
                !super::scorch::fronts(w).is_empty() || !super::resettle::wars(w).is_empty()
            });
            if wars.is_empty() && !decides {
                return;
            }
            bf_ui_kit::heading(ui, &i18n.tr("journal-war-group"));
            for (k, w) in wars.iter().enumerate() {
                // Each side by its leader and how many stand with it; all the names in the
                // tip.
                let label = i18n.tr_args(
                    "crisis-war-line",
                    &[
                        ("a", I18nArg::String(war_side(i18n, "a", &w.side_a))),
                        ("b", I18nArg::String(war_side(i18n, "b", &w.side_b))),
                        ("year", I18nArg::String(w.since.0.to_string())),
                    ],
                );
                // The war's window: its fronts, postures and peace.
                let mut b = Button::danger(&label).size(ButtonSize::Small).show(ui);
                if w.side_a.len() > 1 || w.side_b.len() > 1 {
                    b = b.on_hover_ui(|ui| {
                        bf_ui_kit::small(ui, &war_names(i18n, &w.side_a));
                        bf_ui_kit::small(ui, &i18n.tr("crisis-war-against"));
                        bf_ui_kit::small(ui, &war_names(i18n, &w.side_b));
                    });
                }
                if b.clicked()
                    || keys::item(
                        ui,
                        'G',
                        format!("journal.war.{}", w.id),
                        &(k + 1).to_string(),
                        b.rect,
                    )
                {
                    window.picked = Some(OPEN_WAR.to_owned());
                }
            }
            // Scorched earth: one decision per enemy fought, with its rule on.
            if let Some(war) = table.war {
                for (i, (enemy, s)) in super::scorch::fronts(war).into_iter().enumerate() {
                    let b = Button::secondary(&super::scorch::open_label(i18n, enemy, s))
                        .size(ButtonSize::Small)
                        .show(ui);
                    if b.clicked()
                        || keys::item(
                            ui,
                            'A',
                            format!("journal.decision.scorch.{enemy}"),
                            &(i + 1).to_string(),
                            b.rect,
                        )
                    {
                        window.picked = Some(format!("{SCORCH}{enemy}"));
                        window.scorch = Default::default();
                    }
                }
                // Resettlement: one decision per colonial war of the player's, with its rule on.
                for (i, (id, r)) in super::resettle::wars(war).into_iter().enumerate() {
                    let b = Button::secondary(&super::resettle::open_label(i18n, r))
                        .size(ButtonSize::Small)
                        .show(ui);
                    if b.clicked()
                        || keys::item(
                            ui,
                            'R',
                            format!("journal.decision.resettle.{id}"),
                            &(i + 1).to_string(),
                            b.rect,
                        )
                    {
                        window.picked = Some(format!("{RESETTLE}{id}"));
                        window.resettle = Default::default();
                    }
                }
            }
            bf_ui_kit::gap(ui, space::SM);
        };
        // What the folders of the government ask the player to sign; only with something to sign.
        let offers_group = |ui: &mut Ui, window: &mut Window| {
            let Some(f) = table.folder.filter(|f| !f.offers.is_empty()) else {
                return;
            };
            bf_ui_kit::heading(ui, &i18n.tr("folder-offers"));
            bf_ui_kit::small(ui, &i18n.tr("folder-offers-hint"));
            for (k, o) in f.offers.iter().enumerate() {
                let b = Button::primary(&super::folder_offer::title(i18n, o))
                    .size(ButtonSize::Small)
                    .show(ui);
                let key = (k + 1).to_string();
                if b.clicked()
                    || keys::item(ui, 'F', format!("journal.offer.{}", o.id()), &key, b.rect)
                {
                    window.picked = Some(format!("{OFFER}{}", o.id()));
                }
            }
            bf_ui_kit::gap(ui, space::SM);
        };
        let decisions = |ui: &mut Ui, window: &mut Window| {
            war_group(ui, window);
            offers_group(ui, window);
            bf_ui_kit::heading(ui, &i18n.tr("decisions-title"));
            bf_ui_kit::small(ui, &i18n.tr("decisions-hint"));
            let b = Button::secondary(&i18n.tr("liberate-title"))
                .size(ButtonSize::Small)
                .show(ui);
            if b.clicked() || keys::single(ui, "journal.decision.liberate", 'D', b.rect) {
                window.picked = Some(LIBERATE.to_owned());
                window.liberate = Liberate::default();
            }
            // A colony's demand waits for an answer: one button each, in the danger colour.
            for (k, d) in demands.iter().flat_map(|d| &d.demands).enumerate() {
                let label = i18n.tr_args(
                    "independence-demand-title",
                    &[(
                        "unit",
                        bf_i18n::Arg::String(crate::text::country_name(i18n, &d.view.unit)),
                    )],
                );
                let b = Button::danger(&label).size(ButtonSize::Small).show(ui);
                if b.clicked()
                    || keys::item(
                        ui,
                        'D',
                        format!("journal.decision.demand.{}", d.view.unit),
                        &(k + 1).to_string(),
                        b.rect,
                    )
                {
                    window.picked = Some(format!("{DEMAND}{}", d.view.unit));
                    window.demand = Default::default();
                }
            }
            // The country's agreements, breaches and reputations, and the way to denounce.
            if let Some(a) = table.agreements {
                let b = Button::secondary(&i18n.tr_args(
                    "agreements-open",
                    &[("n", I18nArg::String(a.in_force.len().to_string()))],
                ))
                .size(ButtonSize::Small)
                .show(ui);
                if b.clicked() || keys::single(ui, "journal.decision.agreements", 'O', b.rect) {
                    window.picked = Some(AGREEMENTS.to_owned());
                    window.agreements = Default::default();
                }
            }
            // What the treaties hold the country's arms to, and passing it.
            if let Some(v) = table.caps() {
                let n = [("n", I18nArg::Num(v.caps.len() as f64))];
                let b = Button::secondary(&i18n.tr_args("arms-decision-open", &n))
                    .size(ButtonSize::Small)
                    .show(ui);
                if b.clicked() || keys::single(ui, "journal.decision.arms", 'W', b.rect) {
                    window.picked = Some(ARMS.to_owned());
                    window.back = None;
                }
            }
            // A nuclear programme, once the country understands fission or another tested a bomb.
            let offered = table.programme().filter(|p| p.share == 0);
            if offered.is_some() && table.programme_offer().is_none() {
                let b = Button::secondary(&i18n.tr("programme-title"))
                    .size(ButtonSize::Small)
                    .show(ui);
                if b.clicked() || keys::single(ui, "journal.decision.programme", 'Q', b.rect) {
                    window.picked = Some(PROGRAMME.to_owned());
                    window.back = None;
                }
            }
            // The gold standard: adhere or leave, with what each choice means this week.
            if let Some(g) = table.gold {
                let b = Button::secondary(&super::gold_decision::open_label(i18n, g))
                    .size(ButtonSize::Small)
                    .show(ui);
                if b.clicked() || keys::single(ui, "journal.decision.gold", 'U', b.rect) {
                    window.picked = Some(GOLD.to_owned());
                    window.back = None;
                    window.gold = Default::default();
                }
            }
            // The capital controls: on or off, with what it freezes or lets go.
            if let Some((_, c)) = table.capital() {
                let label = super::agenda_decisions::controls_label(i18n, c);
                let b = Button::secondary(&label).size(ButtonSize::Small).show(ui);
                if b.clicked() || keys::single(ui, "journal.decision.controls", 'I', b.rect) {
                    window.picked = Some(CONTROLS.to_owned());
                    window.back = None;
                }
            }
            // The citizen's status for a colonial community, with `community_support` on.
            if let Some(v) = table.status.filter(|v| !v.units.is_empty()) {
                let b = Button::secondary(&super::status::open_label(i18n, v))
                    .size(ButtonSize::Small)
                    .show(ui);
                if b.clicked() || keys::single(ui, "journal.decision.status", 'C', b.rect) {
                    window.picked = Some(STATUS.to_owned());
                    window.status = Default::default();
                }
            }
            // Embargoes: imposing one, and those in force by the country and on it.
            if let Some(t) = table.trade {
                let b = Button::secondary(&super::embargo::open_label(i18n, t))
                    .size(ButtonSize::Small)
                    .show(ui);
                if b.clicked() || keys::single(ui, "journal.decision.embargo", 'M', b.rect) {
                    window.picked = Some(EMBARGO.to_owned());
                    window.embargo.target = None;
                    window.embargo.lift = None;
                }
            }
            // The monuments of the country's states, with their rule on.
            if let Some(v) = table.monuments.filter(|v| !v.rows.is_empty()) {
                let b = Button::secondary(&super::monuments::open_label(i18n, v))
                    .size(ButtonSize::Small)
                    .show(ui);
                if b.clicked() || keys::single(ui, "journal.decision.monuments", 'N', b.rect) {
                    window.picked = Some(MONUMENTS.to_owned());
                    window.monuments.asked = None;
                }
            }
            // With the negotiation rule on: propose an agreement to the country picked on the map,
            // the proposals received and the player's own.
            if let Some(v) = table.view {
                let label = match crises.target.filter(|t| Some(*t) != crises.me) {
                    Some(t) => i18n.tr_args(
                        "table-propose-to",
                        &[
                            (
                                "country",
                                I18nArg::String(crate::text::country_name(i18n, t)),
                            ),
                            (
                                "article",
                                I18nArg::String(crate::text::country_article(i18n, t)),
                            ),
                        ],
                    ),
                    None => i18n.tr("table-title"),
                };
                let b = Button::secondary(&label).size(ButtonSize::Small).show(ui);
                if b.clicked() || keys::single(ui, "journal.decision.treaty", 'T', b.rect) {
                    window.picked = Some(TABLE.to_owned());
                    window.table.counter = None;
                    window.table.fixed = false;
                }
                for (k, l) in v.incoming.iter().enumerate() {
                    let label = table.today.map_or_else(String::new, |d| {
                        super::treaty_table::received_label(i18n, l, d)
                    });
                    let b = Button::danger(&label).size(ButtonSize::Small).show(ui);
                    if b.clicked()
                        || keys::item(
                            ui,
                            'P',
                            format!("journal.proposal.{}", l.id),
                            &(k + 1).to_string(),
                            b.rect,
                        )
                    {
                        window.picked = Some(format!("{RECEIVED}{}", l.id));
                        window.table = Default::default();
                    }
                }
                if !v.outgoing.is_empty() || !v.closed.is_empty() {
                    bf_ui_kit::gap(ui, space::SM);
                    bf_ui_kit::caption(ui, &i18n.tr("table-section"));
                    for l in &v.outgoing {
                        bf_ui_kit::small(ui, &super::treaty_table::outgoing_label(i18n, l));
                    }
                    if let Some(me) = crises.me {
                        for c in &v.closed {
                            bf_ui_kit::small(
                                ui,
                                &super::treaty_table::closed_label(i18n, world, me, c),
                            );
                        }
                    }
                }
            }
            // With the crisis rule on: demand of the country picked on the map, and the crises the
            // country is in.
            if let Some(v) = crises.view {
                let label = match crises.target {
                    Some(t) => i18n.tr_args(
                        "crisis-demand-from",
                        &[
                            (
                                "country",
                                I18nArg::String(crate::text::country_name(i18n, t)),
                            ),
                            (
                                "article",
                                I18nArg::String(crate::text::country_article(i18n, t)),
                            ),
                        ],
                    ),
                    None => i18n.tr("crisis-demand-title"),
                };
                let b = Button::secondary(&label).size(ButtonSize::Small).show(ui);
                if b.clicked() || keys::single(ui, "journal.decision.exigency", 'E', b.rect) {
                    window.picked = Some(CRISIS_DEMAND.to_owned());
                }
                if !v.crises.is_empty() || !v.calls.is_empty() {
                    bf_ui_kit::gap(ui, space::SM);
                    bf_ui_kit::caption(ui, &i18n.tr("crisis-section"));
                }
                // A call by an agreement waits for an answer, like a demand.
                for (k, c) in v.calls.iter().enumerate() {
                    let b = Button::danger(&super::crisis::call_label(i18n, c))
                        .size(ButtonSize::Small)
                        .show(ui);
                    if b.clicked()
                        || keys::item(
                            ui,
                            'H',
                            format!("journal.call.{}", c.war),
                            &(k + 1).to_string(),
                            b.rect,
                        )
                    {
                        window.picked = Some(format!("{CALL}{}", c.war));
                    }
                }
                for (k, c) in v.crises.iter().enumerate() {
                    let b = Button::danger(&super::crisis::list_label(i18n, c))
                        .size(ButtonSize::Small)
                        .show(ui);
                    if b.clicked()
                        || keys::item(
                            ui,
                            'K',
                            format!("journal.crisis.{}", c.id),
                            &(k + 1).to_string(),
                            b.rect,
                        )
                    {
                        window.picked = Some(format!("{CRISIS}{}", c.id));
                    }
                }
            }
        };
        let Some(journal) = journal else {
            bf_ui_kit::muted(ui, &i18n.tr("journal-not-ready"));
            return;
        };
        if journal.entries.is_empty() {
            bf_ui_kit::muted(ui, &i18n.tr("journal-empty"));
            bf_ui_kit::gap(ui, space::LG);
            decisions(ui, window);
            return;
        }
        let picked = window
            .picked
            .as_deref()
            .and_then(|id| journal.entry(id))
            .or_else(|| journal.slump().map(|(e, _)| e))
            .or_else(|| journal.entries.iter().find(|e| is_agenda(&e.kind)))
            .unwrap_or(&journal.entries[0]);
        let picked_id = picked.id.clone();
        let body = ui.available_rect_before_wrap();
        let list = Rect::from_min_size(body.min, Vec2::new(LIST_W, body.height()));
        let detail = Rect::from_min_max(egui::pos2(list.right() + space::XL, body.top()), body.max);
        ui.painter().vline(
            list.right() + space::XL / 2.0,
            body.y_range(),
            Stroke::new(1.0, color::BORDER),
        );
        region(ui, list, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("journal-list")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.set_max_width(LIST_W - SCROLL_GUTTER);
                    super::scroll_keys(ui);
                    // An open crisis comes before everything else in the list.
                    if let Some((e, _)) = journal.slump() {
                        let pin = pinned.contains(&e.id);
                        let row = list_row(ui, i18n, world, e, e.id == picked_id, pin);
                        let id = format!("journal.entry.{}", e.id);
                        if row.clicked() || keys::item(ui, 'H', id, &e.id, row.rect) {
                            window.picked = Some(e.id.clone());
                        }
                        bf_ui_kit::gap(ui, space::SM);
                    }
                    decisions(ui, window);
                    bf_ui_kit::gap(ui, space::SM);
                    if let Some(h) = history
                        && super::history::open_entries(ui, i18n, h)
                    {
                        window.to_history = true;
                    }
                    bf_ui_kit::heading(ui, &i18n.tr("journal-agendas"));
                    if !journal
                        .entries
                        .iter()
                        .any(|e| e.slump.is_none() && is_agenda(&e.kind))
                    {
                        bf_ui_kit::small(ui, &i18n.tr("journal-agendas-none"));
                        bf_ui_kit::gap(ui, space::SM);
                    }
                    let entries = journal.entries.iter().filter(|e| e.slump.is_none());
                    let mut tools = ListTools::new("agendas", entries.collect());
                    for g in AGENDAS.iter().chain(&FOLLOWED) {
                        tools = tools.filter(i18n.tr(g), move |e| group_key(&e.kind) == *g);
                    }
                    let shown: Vec<&Entry> = tools
                        .filter(i18n.tr("list-agendas-pinned"), |e| pinned.contains(&e.id))
                        .show(ui, i18n, |e| text(i18n, world, &e.title));
                    for (i, g) in AGENDAS.iter().chain(&FOLLOWED).enumerate() {
                        if i == AGENDAS.len() {
                            bf_ui_kit::gap(ui, space::SM);
                            bf_ui_kit::heading(ui, &i18n.tr("journal-followed"));
                            bf_ui_kit::small(ui, &i18n.tr("journal-followed-hint"));
                            bf_ui_kit::gap(ui, space::XS);
                        }
                        let g = *g;
                        let entries: Vec<&Entry> = shown
                            .iter()
                            .copied()
                            .filter(|e| group_key(&e.kind) == g)
                            .collect();
                        if entries.is_empty() {
                            continue;
                        }
                        bf_ui_kit::caption(ui, &i18n.tr(g));
                        for e in entries {
                            let pin = pinned.contains(&e.id);
                            let row = list_row(ui, i18n, world, e, e.id == picked_id, pin);
                            let id = format!("journal.entry.{}", e.id);
                            if row.clicked() || keys::item(ui, 'H', id, &e.id, row.rect) {
                                window.picked = Some(e.id.clone());
                            }
                        }
                        bf_ui_kit::gap(ui, space::SM);
                    }
                    if let Some(h) = history.filter(|h| {
                        !h.entries.is_empty() || !h.war_push.is_empty() || !h.agendas.is_empty()
                    }) {
                        if std::mem::take(&mut window.to_history) {
                            ui.scroll_to_cursor(Some(egui::Align::TOP));
                        }
                        super::history::show(ui, i18n, h);
                    }
                });
        });
        region(ui, detail, |ui| {
            if let Some(v) = &picked.slump {
                let w = detail.width() - SCROLL_GUTTER;
                let folded = window.crisis_folded;
                ui.scope(|ui| {
                    ui.set_max_width(w);
                    let pin = pinned.contains(&picked.id);
                    if super::economic_crisis::head(ui, i18n, v, pin, folded) {
                        out.toggle_pin.push(picked.id.clone());
                    }
                });
                bf_ui_kit::divider(ui);
                let (trade, answer) = (table.trade, &mut window.answer);
                let page = egui::ScrollArea::vertical()
                    .id_salt("journal-slump")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.set_max_width(w);
                        super::scroll_keys(ui);
                        let month = journal.month;
                        super::economic_crisis::body(ui, i18n, v, month, trade, answer, &mut out);
                    });
                window.crisis_folded =
                    super::economic_crisis::folds(folded, page.state.clamped_offset().y);
                if window.crisis_folded != folded {
                    ui.ctx().request_repaint();
                }
                if let Some(id) = out.decide.take() {
                    window.back = Some(picked_id.clone());
                    window.picked = Some(id.to_owned());
                }
                return;
            }
            egui::ScrollArea::vertical()
                .id_salt("journal-detail")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.set_max_width(detail.width() - SCROLL_GUTTER);
                    super::scroll_keys(ui);
                    let gold = table.gold.is_some();
                    entry_detail(ui, i18n, world, picked, pinned, gold, &mut out);
                    if let Some(id) = out.decide.take() {
                        window.back = Some(picked_id.clone());
                        window.picked = Some(id.to_owned());
                    }
                    decision(ui, i18n, picked, &mut window.confirm, &mut out);
                    if let Some(v) = &picked.campaign {
                        let (confirm, sent) = (&mut window.confirm, &mut window.literacy_sent);
                        super::campaign::show(ui, i18n, v, confirm, sent, &mut out);
                    }
                    if let Some(s) = &picked.service {
                        service(
                            ui,
                            i18n,
                            picked,
                            s,
                            &mut window.confirm,
                            &mut window.service,
                            &mut out,
                        );
                    }
                });
        });
    });
    out.place_done |= super::window_grip(ui, "journal", rect, place, MIN_WINDOW);
    out
}

/// A side of a war in a few words: "France and 3 more". `side` is "a" or "b", for the article
/// after "against" in Portuguese.
pub(super) fn war_side(i18n: &I18n, side: &str, tags: &[String]) -> String {
    let Some(leader) = tags.first() else {
        return String::new();
    };
    i18n.tr_args(
        &format!("crisis-war-side-{side}"),
        &[
            (
                "country",
                I18nArg::String(crate::text::country_name(i18n, leader)),
            ),
            ("more", I18nArg::Num((tags.len() - 1) as f64)),
        ],
    )
}

fn war_names(i18n: &I18n, tags: &[String]) -> String {
    tags.iter()
        .map(|t| crate::text::country_name(i18n, t))
        .collect::<Vec<_>>()
        .join(", ")
}

fn list_row(
    ui: &mut Ui,
    i18n: &I18n,
    world: Option<&World>,
    e: &Entry,
    selected: bool,
    pinned: bool,
) -> egui::Response {
    let title = text(i18n, world, &e.title);
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 46.0), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, title.clone()));
    let p = ui.painter();
    let fill = if selected {
        color::ACCENT_SOFT
    } else if response.hovered() {
        color::SURFACE_HOVER
    } else {
        color::SURFACE_RAISED
    };
    p.rect(
        rect,
        radius::MD,
        fill,
        Stroke::new(
            1.0,
            if selected {
                color::ACCENT.gamma_multiply(0.7)
            } else {
                color::BORDER
            },
        ),
        egui::StrokeKind::Inside,
    );
    let mark = Rect::from_min_size(rect.min + Vec2::new(8.0, 10.0), Vec2::new(3.0, 26.0));
    p.rect_filled(mark, radius::HAIR, tone_color(e.tone));
    let x = rect.left() + 20.0;
    let title_w = width - 20.0 - if pinned { 54.0 } else { 10.0 };
    let (galley, mut cut) = one_line(p, &title, sans_medium(size::SMALL), color::TEXT, title_w);
    p.galley(egui::pos2(x, rect.top() + 6.0), galley, color::TEXT);
    let mut full = title.clone();
    if pinned {
        p.text(
            egui::pos2(rect.right() - 10.0, rect.top() + 8.0),
            Align2::RIGHT_TOP,
            i18n.tr("journal-pinned"),
            sans(size::CAPTION),
            color::ACCENT,
        );
    }
    if let Some((share, line)) = &e.progress {
        let line = text(i18n, world, line);
        let (g, line_cut) = one_line(
            p,
            &line,
            sans(size::CAPTION),
            color::TEXT_MUTED,
            width - 30.0,
        );
        p.galley(egui::pos2(x, rect.top() + 25.0), g, color::TEXT_MUTED);
        cut |= line_cut;
        full = format!("{full}\n{line}");
        let track = Rect::from_min_size(
            egui::pos2(x, rect.bottom() - 6.0),
            Vec2::new(width - 30.0, 3.0),
        );
        p.rect_filled(track, radius::HAIR, color::SURFACE_SUNKEN);
        let mut done = track;
        done.set_width(track.width() * share.clamp(0.0, 1.0));
        p.rect_filled(done, radius::HAIR, tone_color(e.tone));
    }
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    if cut {
        response.on_hover_text(bf_ui_kit::tooltip_text(&full))
    } else {
        response
    }
}

fn condition_line(ui: &mut Ui, i18n: &I18n, world: Option<&World>, c: &Condition) {
    let (glyph, tint) = match c.holds {
        Some(true) => (Mark::Holds, color::POSITIVE),
        Some(false) => (Mark::Fails, color::TEXT_MUTED),
        None => (Mark::Unknown, color::TEXT_FAINT),
    };
    let mut parts = vec![text(i18n, world, &c.label)];
    if let Some(m) = c.measured {
        parts.push(i18n.tr_args(
            "journal-measured",
            &[("value", I18nArg::String(value(i18n, m)))],
        ));
    }
    if let Some((cmp, limit)) = c.limit {
        parts.push(i18n.tr_args(
            match cmp {
                Cmp::AtLeast => "journal-limit-at-least",
                Cmp::AtMost => "journal-limit-at-most",
            },
            &[("value", I18nArg::String(value(i18n, limit)))],
        ));
        // Both sides round alike: say how far apart they are.
        if let Some(m) = c.measured
            && value(i18n, m) == value(i18n, limit)
            && let Some(diff) = difference(m, limit)
        {
            parts.push(i18n.tr_args(
                "journal-difference",
                &[("value", I18nArg::String(value(i18n, diff)))],
            ));
        }
    }
    // A value with no limit only informs: there is nothing left untold.
    if c.holds.is_none() && (c.measured.is_none() || c.limit.is_some()) {
        parts.push(i18n.tr("journal-unknown"));
    }
    mark_line(ui, glyph, tint, parts.join(" · "), None);
}

/// The measured value minus the limit, in the same unit; `None` when they are equal.
fn difference(m: Value, limit: Value) -> Option<Value> {
    let d = match (m, limit) {
        (Value::Money(a), Value::Money(b)) => Value::Money(a - b),
        (Value::Share(a), Value::Share(b)) => Value::Share(a - b),
        (Value::Percent(a), Value::Percent(b)) => Value::Percent(a - b),
        (Value::Number(a), Value::Number(b)) => Value::Number(a - b),
        _ => return None,
    };
    let zero = match d {
        Value::Money(x) | Value::Share(x) | Value::Percent(x) | Value::Number(x) => x == 0.0,
        _ => true,
    };
    (!zero).then_some(d)
}

/// A line with its mark on the left, wrapped text, and a value on the right.
fn mark_line(
    ui: &mut Ui,
    glyph: Mark,
    tint: Color32,
    line: String,
    right: Option<String>,
) -> egui::Response {
    let width = ui.available_width();
    let p = ui.painter().clone();
    let right = right.map(|r| p.layout_no_wrap(r, sans(size::SMALL), color::TEXT_MUTED));
    let right_w = right.as_ref().map_or(0.0, |g| g.size().x + space::MD);
    let text_w = (width - 12.0 - space::SM - right_w).max(40.0);
    let galley = p.layout(line, sans(size::SMALL), color::TEXT, text_w);
    let height = galley.size().y.max(16.0);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    let mark_rect = Rect::from_min_size(rect.min, Vec2::new(12.0, 16.0));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(mark_rect));
    mark(&mut child, glyph, tint);
    p.galley(
        rect.min + Vec2::new(12.0 + space::SM, 0.0),
        galley,
        color::TEXT,
    );
    if let Some(g) = right {
        p.galley(
            egui::pos2(rect.right() - g.size().x, rect.top()),
            g,
            color::TEXT_MUTED,
        );
    }
    response
}

fn section(ui: &mut Ui, i18n: &I18n, key: &str) {
    bf_ui_kit::gap(ui, space::SM);
    bf_ui_kit::caption(ui, &i18n.tr(key));
}

/// The decision of an agenda, in two steps: the first click asks, the second confirms. Only the
/// forces' entry has one (mobilize, or send the reserve home), and with the levels of mobilization
/// it only says where they are; the nuclear programme's says that its test and its end are given
/// in the forces tab, where the entry's button leads.
fn decision(ui: &mut Ui, i18n: &I18n, e: &Entry, confirm: &mut Option<String>, out: &mut Response) {
    if let Kind::NuclearProgramme { can_test } = e.kind {
        bf_ui_kit::gap(ui, space::SM);
        bf_ui_kit::heading(ui, &i18n.tr("journal-decision"));
        bf_ui_kit::small(
            ui,
            &i18n.tr(if can_test {
                "journal-programme-where-test"
            } else {
                "journal-programme-where"
            }),
        );
        return;
    }
    let Kind::Forces { mobilized, levels } = e.kind else {
        return;
    };
    bf_ui_kit::gap(ui, space::SM);
    bf_ui_kit::heading(ui, &i18n.tr("journal-decision"));
    if levels {
        bf_ui_kit::small(ui, &i18n.tr("journal-mobilize-where"));
        return;
    }
    let (ask, sure, explain) = if mobilized {
        (
            "journal-demobilize",
            "journal-demobilize-confirm",
            "journal-demobilize-explain",
        )
    } else {
        (
            "journal-mobilize",
            "journal-mobilize-confirm",
            "journal-mobilize-explain",
        )
    };
    bf_ui_kit::small(ui, &i18n.tr(explain));
    if !mobilized && e.reserve_home() == Some(0) {
        bf_ui_kit::small(ui, &i18n.tr("journal-mobilize-no-reserve"));
    }
    if confirm.as_deref() == Some(e.id.as_str()) {
        ui.horizontal(|ui| {
            let yes = Button::primary(&i18n.tr(sure))
                .size(ButtonSize::Small)
                .show(ui);
            if yes.clicked() || keys::single(ui, "journal.decision.yes", 'Y', yes.rect) {
                out.mobilize = Some(!mobilized);
                *confirm = None;
            }
            let no = Button::ghost(&i18n.tr("journal-decision-cancel"))
                .size(ButtonSize::Small)
                .show(ui);
            if no.clicked() || keys::single(ui, "journal.decision.no", 'N', no.rect) {
                *confirm = None;
            }
        });
    } else {
        let first = Button::secondary(&i18n.tr(ask))
            .size(ButtonSize::Small)
            .show(ui);
        if first.clicked() || keys::single(ui, "journal.decision", 'D', first.rect) {
            *confirm = Some(e.id.clone());
        }
    }
}

/// The effect of a choice of months of service with the army in peace by the class (1a).
fn by_class_effect(i18n: &I18n, change: Option<crate::forces_view::ServiceChange>) -> String {
    let Some(c) = change else {
        return i18n.tr("service-effect-none");
    };
    let key = match c.men {
        0 => return i18n.tr("service-effect-same"),
        1.. => "service-effect-class-longer",
        _ => "service-effect-class-shorter",
    };
    let text = bf_i18n::Arg::String;
    let target = i18n.tr_args(
        key,
        &[
            ("men", text(i18n.int(c.men.abs()))),
            ("cost", text(crate::text::money(i18n, c.cost.abs()))),
        ],
    );
    let mut args = vec![
        ("here", text(i18n.int(c.here))),
        ("later", text(i18n.int(c.later))),
        (
            "januaries",
            bf_i18n::Arg::Num(crate::forces_view::JANUARIES as f64),
        ),
    ];
    // OB1 A: under the budget's ceiling that size is only what the class would give.
    let key = if let Some(paid) = c.paid {
        args.push(("paid", text(i18n.int(paid))));
        "service-effect-class-held"
    } else {
        "service-effect-class-strength"
    };
    format!("{target} {}", i18n.tr_args(key, &args))
}

/// The decision to lengthen or shorten the military service (switch `reserve_cohorts`): the
/// months asked within the rule's bounds, and before the confirmation what the army in peace
/// gains or loses, how fast and at what cost a year. Two steps, a restore point first
/// (written where the commands are sent, `screens/game.rs`).
fn service(
    ui: &mut Ui,
    i18n: &I18n,
    e: &Entry,
    s: &crate::forces_view::ServiceView,
    confirm: &mut Option<String>,
    draft: &mut Option<u16>,
    out: &mut Response,
) {
    let asked = format!("{}#service", e.id);
    bf_ui_kit::gap(ui, space::SM);
    bf_ui_kit::heading(ui, &i18n.tr("service-title"));
    let months = |m: u16| {
        i18n.tr_args(
            "service-months",
            &[("months", bf_i18n::Arg::Num(f64::from(m)))],
        )
    };
    if confirm.as_deref() != Some(asked.as_str()) {
        bf_ui_kit::small(
            ui,
            &i18n.tr_args(
                "service-now",
                &[("months", bf_i18n::Arg::Num(f64::from(s.law_months)))],
            ),
        );
        let first = Button::secondary(&i18n.tr("service-ask"))
            .size(ButtonSize::Small)
            .show(ui);
        if first.clicked() || keys::single(ui, "journal.service", 'S', first.rect) {
            *confirm = Some(asked);
            *draft = Some(s.law_months.clamp(s.min_months, s.max_months));
        }
        return;
    }
    let lo = s.min_months;
    let hi = s.max_months;
    let mut value = draft.unwrap_or(s.law_months.clamp(lo, hi));
    let m = &mut value;
    ui.horizontal(|ui| {
        ui.label(i18n.tr_args(
            "service-today",
            &[("months", bf_i18n::Arg::Num(f64::from(s.law_months)))],
        ));
        ui.label("→");
        let down = Button::ghost("−").size(ButtonSize::Small).show(ui);
        if (down.clicked() || keys::single(ui, "journal.service.less", 'L', down.rect)) && *m > lo {
            *m = m.saturating_sub(6).max(lo);
        }
        ui.label(months(*m));
        let up = Button::ghost("+").size(ButtonSize::Small).show(ui);
        if (up.clicked() || keys::single(ui, "journal.service.more", 'M', up.rect)) && *m < hi {
            *m = (*m + 6).min(hi);
        }
    });
    *draft = Some(*m);
    bf_ui_kit::small(
        ui,
        &i18n.tr_args(
            "service-bounds",
            &[
                ("min", bf_i18n::Arg::Num(f64::from(lo))),
                ("max", bf_i18n::Arg::Num(f64::from(hi))),
            ],
        ),
    );
    let effect = match s.change(*m) {
        // 1a: the law's target, and how far the army gets toward it.
        Some(_) if s.by_class.is_some() => by_class_effect(i18n, s.by_class_change(*m)),
        None => i18n.tr("service-effect-none"),
        Some((0, _, _)) => i18n.tr("service-effect-same"),
        Some((men, years, cost)) if men > 0 => i18n.tr_args(
            "service-effect-longer",
            &[
                ("men", bf_i18n::Arg::String(i18n.int(men))),
                ("years", bf_i18n::Arg::Num(f64::from(years))),
                ("cost", bf_i18n::Arg::String(crate::text::money(i18n, cost))),
            ],
        ),
        Some((men, _, cost)) => i18n.tr_args(
            "service-effect-shorter",
            &[
                ("men", bf_i18n::Arg::String(i18n.int(-men))),
                (
                    "cost",
                    bf_i18n::Arg::String(crate::text::money(i18n, -cost)),
                ),
            ],
        ),
    };
    ui.add(egui::Label::new(egui::RichText::new(effect).font(sans(size::SMALL))).wrap());
    bf_ui_kit::small(ui, &i18n.tr("service-explain"));
    ui.horizontal(|ui| {
        let changed = *m != s.law_months;
        let yes = Button::primary(&i18n.tr("service-confirm"))
            .size(ButtonSize::Small)
            .enabled(changed)
            .show(ui);
        if changed && (yes.clicked() || keys::single(ui, "journal.service.yes", 'Y', yes.rect)) {
            out.service_months = Some(*m);
            *confirm = None;
            *draft = None;
            return;
        }
        let no = Button::ghost(&i18n.tr("journal-decision-cancel"))
            .size(ButtonSize::Small)
            .show(ui);
        if no.clicked() || keys::single(ui, "journal.service.no", 'N', no.rect) {
            *confirm = None;
            *draft = None;
        }
    });
}

/// The button that opens a folder from an entry.
pub(super) fn open_key(screen: crate::journal::Screen) -> &'static str {
    use crate::journal::Screen;
    match screen {
        Screen::Budget => "journal-open-budget",
        Screen::Money => "journal-open-money",
        Screen::Debt => "journal-open-debt",
        Screen::Laws => "journal-open-laws",
        Screen::Research => "journal-open-research",
        Screen::Forces => "journal-open-forces",
        Screen::Works => "journal-open-works",
        Screen::Trade => "journal-open-trade",
    }
}

fn entry_detail(
    ui: &mut Ui,
    i18n: &I18n,
    world: Option<&World>,
    e: &Entry,
    pinned: &[String],
    // The gold standard's decision may be opened.
    gold: bool,
    out: &mut Response,
) {
    ui.spacing_mut().item_spacing.y = space::XS;
    let is_pinned = pinned.contains(&e.id);
    // A long title wraps: in a row of its own it would push the page past its edge.
    bf_ui_kit::heading(ui, &text(i18n, world, &e.title));
    ui.horizontal(|ui| {
        let unpin = i18n.tr("journal-unpin");
        let pin_label = i18n.tr("journal-pin");
        let pin = if is_pinned {
            Button::secondary(&unpin)
        } else {
            Button::primary(&pin_label)
        };
        let pin = pin.size(ButtonSize::Small).show(ui);
        let label = if is_pinned { &unpin } else { &pin_label };
        let pin = pin.on_hover_text(keys::tip(ui.ctx(), label, id::JOURNAL_PIN));
        if keys::pressed(ui, id::JOURNAL_PIN, &pin) || keys::fired(ui.ctx(), id::JOURNAL_PIN) {
            out.toggle_pin.push(e.id.clone());
        }
        let go = open_key(e.screen);
        let open = bf_ui_kit::link(ui, &i18n.tr(go));
        let open = open.on_hover_text(keys::tip(ui.ctx(), &i18n.tr(go), id::JOURNAL_GO));
        if keys::pressed(ui, id::JOURNAL_GO, &open) || keys::fired(ui.ctx(), id::JOURNAL_GO) {
            out.open = Some(e.screen);
            if matches!(e.kind, Kind::NuclearProgramme { .. }) {
                super::forces::open_page(ui.ctx(), super::forces::Page::Nuclear);
            }
        }
        if gold
            && e.kind == Kind::Gold
            && bf_ui_kit::link(ui, &i18n.tr("slump-open-gold")).clicked()
        {
            out.decide = Some(GOLD);
        }
    });
    bf_ui_kit::gap(ui, space::XS);
    bf_ui_kit::small(ui, &text(i18n, world, &e.cause));
    if let Some((share, line)) = &e.progress {
        bf_ui_kit::gap(ui, space::SM);
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(text(i18n, world, line))
                    .font(sans_medium(size::SMALL))
                    .color(color::TEXT),
            );
        });
        let w = ui.available_width();
        bar(ui, *share, tone_color(e.tone), w);
    }
    if !e.enter.is_empty() {
        section(ui, i18n, "journal-enter");
        for c in &e.enter {
            condition_line(ui, i18n, world, c);
        }
    }
    if !e.milestones.is_empty() {
        section(ui, i18n, "journal-milestones");
        for m in &e.milestones {
            let mut line = text(i18n, world, &m.label);
            if let Some(d) = m.date {
                line = format!("{} · {line}", date_long(i18n, d));
            }
            let (glyph, tint) = if m.reached {
                (Mark::Reached, color::POSITIVE)
            } else {
                (Mark::Ahead, color::TEXT_MUTED)
            };
            let right = m.progress.map(|p| value(i18n, Value::Share(f64::from(p))));
            mark_line(ui, glyph, tint, line, right);
        }
    }
    if !e.forces.is_empty() {
        section(ui, i18n, "journal-forces");
        for f in &e.forces {
            let (glyph, tint) = if f.helps {
                (Mark::Plus, color::POSITIVE)
            } else {
                (Mark::Minus, color::DANGER)
            };
            let right = f.value.map(|v| value(i18n, v));
            let line = text(i18n, world, &f.label);
            let Some(Value::Whole(n)) = f.value else {
                mark_line(ui, glyph, tint, line, right);
                continue;
            };
            let read = format!("{line}: {}", right.as_deref().unwrap_or_default());
            let shown = mark_line(ui, glyph, tint, line, right);
            shown.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, read.clone()));
            let tip = i18n.tr_args(
                "journal-whole-tip",
                &[("n", I18nArg::String(i18n.decimal(n, 2)))],
            );
            shown.on_hover_text(bf_ui_kit::tooltip_text(&tip));
        }
    }
    if !e.exit.is_empty() {
        section(ui, i18n, "journal-exit");
        for c in &e.exit {
            condition_line(ui, i18n, world, c);
        }
    }
    if let Some(c) = &e.completes {
        section(ui, i18n, "journal-completes");
        bf_ui_kit::small(ui, &text(i18n, world, c));
    }
}

#[cfg(test)]
mod number_tail_tests {
    use super::number_tail;

    #[test]
    fn the_number_and_its_short_word_stay() {
        let t = "Fábrica de máquinas em 55 estados";
        assert_eq!(&t[number_tail(t).unwrap()..], " em 55 estados");
        let t = "Usina elétrica ×12 · Budapeste";
        assert_eq!(&t[number_tail(t).unwrap()..], " ×12 · Budapeste");
        assert_eq!(number_tail("Ferrovia · Budapeste"), None);
        assert_eq!(number_tail("55 estados"), None);
    }
}

#[cfg(test)]
mod war_button {
    use super::*;

    #[test]
    fn a_side_reads_as_its_leader_and_a_count() {
        let assets = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/i18n");
        let tags = |t: &[&str]| t.iter().map(|t| (*t).to_owned()).collect::<Vec<_>>();
        for (locale, alone, allied) in [
            (bf_i18n::Locale::PtBr, "a Polônia", "a Polônia e mais 2"),
            (bf_i18n::Locale::En, "Poland", "Poland and 2 more"),
        ] {
            let i18n = I18n::load(&assets, locale).expect("texts");
            assert_eq!(war_side(&i18n, "b", &tags(&["POL"])), alone);
            assert_eq!(war_side(&i18n, "b", &tags(&["POL", "FRA", "ROM"])), allied);
        }
    }
}
