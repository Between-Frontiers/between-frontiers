//! Government: a folder for each area the player governs (budget, works, money and debt, laws...),
//! opened from the rack at the left edge (`folders_rail`), one at a time, each with its own name,
//! place and size. What a folder holds is a function in its own module that draws into the
//! window's body and pushes the commands the player gave; this module owns the window (see
//! `bf_ui_kit::dossier`) and the hand-off of the commands to the simulation.

use bf_i18n::I18n;
use bf_sim::game::GameCommand;
use bf_ui_kit::{Icon, dossier, tokens::space};
use egui::{Rect, Ui, Vec2};

use super::region;
use crate::government::GovernmentView;
use crate::keys::{self, id};
use crate::sim::Snapshot;
use crate::world::World;
use bf_sim::econ::Catalogue;
use bf_sim::econ::migration::MigrationLaw;
use bf_sim::econ::money::CentralBank;
use bf_sim::econ::state::{PUBLIC_CATEGORIES, TAX_CLASSES};

/// The folders, in the order they stand in the rack.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Budget,
    Money,
    Laws,
    /// Who governs, and what the consent to it is made of.
    Governing,
    /// Debts between governments.
    Ledger,
    Forces,
    /// The public works' queue (D8).
    Works,
    /// The tariff by good and by partner (CT1, CT2).
    Trade,
}

impl Tab {
    pub const ALL: [Tab; 8] = [
        Tab::Budget,
        Tab::Works,
        Tab::Money,
        Tab::Ledger,
        Tab::Trade,
        Tab::Laws,
        Tab::Governing,
        Tab::Forces,
    ];

    /// The command that opens this folder.
    pub fn command(self) -> &'static str {
        match self {
            Tab::Budget => id::TAB_BUDGET,
            Tab::Money => id::TAB_MONEY,
            Tab::Laws => id::TAB_LAWS,
            Tab::Governing => id::TAB_GOVERNING,
            Tab::Ledger => id::TAB_LEDGER,
            Tab::Forces => id::TAB_FORCES,
            Tab::Works => id::TAB_WORKS,
            Tab::Trade => id::TAB_TRADE,
        }
    }

    /// The folder's name.
    pub fn label_key(self) -> &'static str {
        match self {
            Tab::Budget => "gov-tab-budget",
            Tab::Money => "gov-tab-money",
            Tab::Laws => "gov-tab-laws",
            Tab::Governing => "gov-tab-governing",
            Tab::Ledger => "gov-tab-ledger",
            Tab::Forces => "gov-tab-forces",
            Tab::Works => "gov-tab-works",
            Tab::Trade => "gov-tab-trade",
        }
    }

    /// One line on what is in the folder.
    pub fn tip_key(self) -> &'static str {
        match self {
            Tab::Budget => "gov-folder-budget",
            Tab::Money => "gov-folder-money",
            Tab::Laws => "gov-folder-laws",
            Tab::Governing => "gov-folder-governing",
            Tab::Ledger => "gov-folder-ledger",
            Tab::Forces => "gov-folder-forces",
            Tab::Works => "gov-folder-works",
            Tab::Trade => "gov-folder-trade",
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            Tab::Budget => Icon::Budget,
            Tab::Money => Icon::Coin,
            Tab::Laws => Icon::Scales,
            Tab::Governing => Icon::Government,
            Tab::Ledger => Icon::Bond,
            Tab::Forces => Icon::Helmet,
            Tab::Works => Icon::Works,
            Tab::Trade => Icon::Ship,
        }
    }

    /// The name the layout keeps the folder's place and size under.
    pub fn place_key(self) -> &'static str {
        match self {
            Tab::Budget => "government-budget",
            Tab::Money => "government-money",
            Tab::Laws => "government-laws",
            Tab::Governing => "government-governing",
            Tab::Ledger => "government-ledger",
            Tab::Forces => "government-forces",
            Tab::Works => "government-works",
            Tab::Trade => "government-trade",
        }
    }
}

/// What the player changed and the snapshot does not show yet. Cleared by a later tick that
/// counts the orders behind it as applied: the clock runs on while an order is on its way, and a
/// tick published before it holds still has the old value.
#[derive(Clone, Debug, Default)]
pub struct Drafts {
    /// Tick the last of the drafts was made on.
    pub tick: u64,
    /// The number of its order among the commands sent; `None` until it goes.
    order: Option<u64>,
    pub tax: Option<Option<[u16; TAX_CLASSES]>>,
    pub priority: Option<[u8; PUBLIC_CATEGORIES]>,
    pub migration: Option<MigrationLaw>,
    pub rate: Option<Option<u16>>,
    pub bank: Option<CentralBank>,
    /// The budget levers as the player set them this tick (shown before the tick applies them).
    pub levers: Option<bf_sim::econ::levers::Levers>,
    /// Where the treasury issues, as the player set it this tick (`Some(None)`: the rule).
    pub issuance: Option<Option<[u16; 3]>>,
    /// The order of the public works the player set this tick (`Some(None)`: back to arrival).
    pub works_order: Option<Option<Vec<bf_sim::econ::levers::WorkKey>>>,
    /// The player's tariff table as set this tick.
    pub tariffs: Option<bf_sim::econ::customs::TariffTable>,
    /// Whether the points by partner are the player's, as set this tick.
    pub points_taken: Option<bool>,
    /// Whether the military share of the purchases is the player's, as set this tick.
    pub military_taken: Option<bool>,
    /// Whether the orders of January are the player's, as set this tick.
    pub orders_taken: Option<bool>,
    /// Whether the deficit cap is the player's, as set this tick.
    pub cap_taken: Option<bool>,
    /// Whether the state's purchases are the player's, as set this tick.
    pub purchases_taken: Option<bool>,
    /// Whether the months of service are the player's, as set this tick.
    pub service_taken: Option<bool>,
    /// Whether the weights of the public works are the player's, as set this tick.
    pub weights_taken: Option<bool>,
    /// The posture on gold as set this tick.
    pub posture: Option<bf_sim::econ::gold::Posture>,
    /// The capital controls as set this tick (`Some(None)`: back to the folder).
    pub controls: Option<Option<bool>>,
    /// Paid propaganda as set this tick (`Some(None)`: back to the rule).
    pub propaganda: Option<Option<u16>>,
    /// The war economy's share as set this tick (`Some(None)`: back to the rule).
    pub war_economy: Option<Option<u16>>,
    /// The nuclear programme's share, as set this tick.
    pub programme: Option<u16>,
}

impl Drafts {
    /// Records a draft made on `tick`, before its order goes.
    pub fn touch(&mut self, tick: u64) {
        self.tick = tick;
        self.order = None;
    }

    /// The orders of this frame went: `sent` commands so far.
    pub fn went(&mut self, sent: u64) {
        self.order.get_or_insert(sent);
    }

    /// Whether `snap` shows what they hold.
    fn shown_by(&self, snap: &Snapshot) -> bool {
        snap.tick > self.tick && self.order.is_some_and(|n| snap.applied >= n)
    }
}

/// The open window: its folder and the player's pending changes.
#[derive(Clone, Debug, Default)]
pub struct Window {
    pub tab: Tab,
    pub drafts: Drafts,
    /// The debts tab's selected line.
    pub ledger: super::ledger::LedgerUi,
    /// The forces tab's order being made and the cancellation being confirmed.
    pub orders: super::forces::OrdersUi,
    /// The works tab's cancellation and new work.
    pub works: super::works::WorksUi,
    /// The trade tab's open category and partners picked by name.
    pub tariffs: super::tariffs::TariffUi,
    /// The budget's page of the state's payroll.
    pub payroll: super::payroll::PayrollUi,
}

impl Window {
    /// Escape goes up from a page of a folder to the folder; false when there is none.
    pub fn escape(&mut self) -> bool {
        self.tab == Tab::Budget && std::mem::take(&mut self.payroll.open)
    }
}

impl TabContext<'_> {
    /// The posture as just ordered; one that waits for its day changes nothing yet.
    pub fn draft_posture(&mut self, posture: bf_sim::econ::gold::Posture) {
        let order = crate::waiting::Order::GoldPosture;
        if self.snap.waiting.counts_from(order).is_none() {
            self.drafts.posture = Some(posture);
        }
    }
}

/// What a tab gets to draw with.
pub struct TabContext<'a> {
    pub i18n: &'a I18n,
    pub snap: &'a Snapshot,
    /// The player's treasury, currency and debt; `None` without an economy.
    pub view: Option<&'a GovernmentView>,
    pub catalogue: &'a Catalogue,
    /// Map states and countries, for names; `None` before the map loads.
    pub world: Option<&'a World>,
    pub drafts: &'a mut Drafts,
    /// Tag of the player's country.
    pub tag: &'a str,
    /// Commands for the simulation; they apply at the start of the next tick.
    pub commands: &'a mut Vec<GameCommand>,
    /// The debts tab's selection.
    pub ledger: &'a mut super::ledger::LedgerUi,
    pub orders: &'a mut super::forces::OrdersUi,
    pub works: &'a mut super::works::WorksUi,
    pub tariffs: &'a mut super::tariffs::TariffUi,
    pub payroll: &'a mut super::payroll::PayrollUi,
    /// The principal each 1925 debt was signed with.
    pub signed: &'a crate::ledger_view::Signed,
    /// The debts tab asked to renegotiate a debt: the other party and the proposal to put on
    /// the negotiation table.
    pub renegotiate: &'a mut Option<(String, bf_sim::treaty::Proposal)>,
    /// A link to another tab was pressed.
    pub goto: &'a mut Option<Tab>,
    /// The link to the technology tree was pressed.
    pub open_research: &'a mut bool,
    /// The same, with the technology of this key in the middle.
    pub open_technology: &'a mut Option<String>,
    /// The link to the routes of the fronts, in the war window, was pressed.
    pub open_routes: &'a mut bool,
    /// The link to the war's support, at the top of the war window, was pressed.
    pub open_war: &'a mut bool,
    /// A link to the entry of the forces in the Agendas was pressed.
    pub open_forces_entry: &'a mut bool,
    /// The link to the monuments, in the Agendas, was pressed.
    pub open_monuments: &'a mut bool,
    /// A link to an entry or a decision of the Agendas was pressed: its id in `Window::picked`.
    pub open_agenda: &'a mut Option<&'static str>,
    /// The link to the agreement of this id, in the Agendas, was pressed.
    pub open_agreement: &'a mut Option<u32>,
    /// The link to this good, in the economy's goods, was pressed (catalogue index).
    pub open_good: &'a mut Option<u16>,
}

#[derive(Default)]
pub struct GovernmentResponse {
    pub close: bool,
    /// The player finished moving or resizing the window.
    pub place_done: bool,
    pub commands: Vec<GameCommand>,
    /// Open the negotiation table with this proposal (the debts tab's "Renegotiate").
    pub renegotiate: Option<(String, bf_sim::treaty::Proposal)>,
    /// Open the technology tree in place of this window.
    pub open_research: bool,
    /// The same, at the technology of this key.
    pub open_technology: Option<String>,
    /// Open the war window at the fronts, with their routes, in place of this one.
    pub open_routes: bool,
    /// Open the war window at the top, on the support.
    pub open_war: bool,
    /// Open the Agendas on the forces' entry, where a mobilization is decided, in place of this
    /// window.
    pub open_forces_entry: bool,
    /// Open the Agendas on the monuments, in place of this window.
    pub open_monuments: bool,
    /// Open the Agendas on this entry or decision, in place of this window.
    pub open_agenda: Option<&'static str>,
    /// Open the Agendas on the agreements, at the one of this id, in place of this window.
    pub open_agreement: Option<u32>,
    /// Open the economy's goods at this one, in place of this window.
    pub open_good: Option<u16>,
}

/// Space kept clear of the scroll bar on the right of the window's body.
pub(super) const SCROLL_GUTTER: f32 = 16.0;
/// Size of every folder, whatever its page holds: wide enough for two columns of figures, as tall
/// as the screen leaves up to this. Changing the page or the folder moves nothing under the
/// pointer.
const WINDOW: Vec2 = Vec2::new(1040.0, 900.0);

/// The laws alone are wider, over the same middle: a table of alternatives stands between the list
/// and the groups.
const WIDE_WINDOW: Vec2 = Vec2::new(1440.0, WINDOW.y);

/// The smallest the player may make the window.
const MIN_WINDOW: Vec2 = Vec2::new(720.0, 420.0);

/// The height a folder takes to show all it holds, on a screen with room to spare: the paper does
/// not go on empty under it. It follows what is opened and closed by its foot alone, so that what is
/// under the pointer stays there (J13).
#[derive(Clone, Copy, Debug)]
struct Fit {
    height: f32,
    /// The pass it was last drawn in: a folder opened again starts over.
    pass: u64,
}

impl Fit {
    fn id() -> egui::Id {
        egui::Id::unique("government-fit")
    }

    fn last(ctx: &egui::Context) -> Option<Self> {
        let fit: Option<Self> = ctx.data(|d| d.get_temp(Self::id()));
        fit.filter(|f| ctx.cumulative_pass_nr() <= f.pass + 2)
    }

    fn height(ctx: &egui::Context) -> Option<f32> {
        Self::last(ctx).map(|f| f.height)
    }

    fn keep(ctx: &egui::Context, height: f32) {
        let before = Self::height(ctx);
        let pass = ctx.cumulative_pass_nr();
        ctx.data_mut(|d| d.insert_temp(Self::id(), Self { height, pass }));
        if before.is_none_or(|b| (b - height).abs() > 0.5) {
            ctx.request_discard("the folder follows its content");
        }
    }
}

/// What the window reads from the campaign.
pub struct Sources<'a> {
    pub i18n: &'a I18n,
    pub catalogue: &'a Catalogue,
    pub world: Option<&'a World>,
    pub snap: &'a Snapshot,
    /// Tag of the player's country, from the campaign.
    pub tag: Option<&'a str>,
    /// The principal each 1925 debt was signed with.
    pub signed: &'a crate::ledger_view::Signed,
}

pub fn show(
    ui: &mut Ui,
    screen: Rect,
    rack: Option<Rect>,
    src: Sources<'_>,
    window: &mut Window,
    place: &mut crate::hud::WindowPlace,
) -> GovernmentResponse {
    let Sources {
        i18n,
        catalogue,
        world,
        snap,
        tag,
        signed,
    } = src;
    let mut out = GovernmentResponse::default();
    let top = screen.top() + super::top_bar::LEFT_BOTTOM;
    // Beside the rack of folders, when it stands at the left.
    let left = rack
        .filter(|r| r.center().x < screen.center().x)
        .map_or(screen.left(), |r| r.right())
        + space::LG;
    let size = if window.tab == Tab::Laws {
        WIDE_WINDOW
    } else {
        WINDOW
    }
    .min(Vec2::new(
        screen.right() - space::LG - left,
        screen.bottom() - top - space::LG,
    ));
    let mut size = size;
    if window.tab == Tab::Governing && super::governing::fits_content(ui.ctx()) {
        let fit = Fit::height(ui.ctx()).unwrap_or(size.y);
        size.y = size.y.min(fit.max(MIN_WINDOW.y));
    }
    let x = (screen.center().x - size.x / 2.0).max(left);
    let default = Rect::from_min_size(egui::pos2(x, top), size);
    let (rect, folder, moved) =
        super::window_folder(ui, "government", default, screen, place, MIN_WINDOW);
    out.place_done |= moved;
    if window.drafts.shown_by(snap) {
        window.drafts = Drafts::default();
    }
    let Window {
        tab,
        drafts,
        ledger,
        orders,
        works,
        tariffs,
        payroll,
    } = window;
    let shown = *tab;
    dossier::icon_tab(ui, folder.tabs, shown.icon());
    let page = folder.page();
    let mut goto = None;
    let mut foot = 0.0;
    let mut chrome = 0.0;
    region(ui, page, |ui| {
        ui.horizontal(|ui| {
            let forces = snap.forces.as_deref().filter(|_| shown == Tab::Forces);
            let title = match forces {
                Some(_) => {
                    let signs = tag.map(|t| super::forces::Signs::read(snap, t));
                    super::forces::Ministry::of(&signs.unwrap_or_default()).title_key()
                }
                None => shown.label_key(),
            };
            bf_ui_kit::title(ui, &i18n.tr(title));
            if let Some(tag) =
                tag.filter(|_| shown == Tab::Laws && super::laws::narrow(page.width()))
            {
                super::laws::title_button(ui, i18n, snap, tag);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let label = i18n.tr("gov-close");
                let tip = keys::tip(ui.ctx(), &label, id::BACK);
                let close = bf_ui_kit::close_button(ui, &label, &tip);
                if close.clicked() || keys::single(ui, "gov.close", 'X', close.rect) {
                    out.close = true;
                }
                if let Some(f) = forces {
                    super::forces::standing(ui, i18n, f);
                }
            });
        });
        let Some(tag) = tag else {
            bf_ui_kit::muted(ui, &i18n.tr("gov-no-player"));
            return;
        };
        let mut cx = TabContext {
            i18n,
            snap,
            view: snap.government.as_deref(),
            catalogue,
            world,
            drafts,
            tag,
            commands: &mut out.commands,
            ledger,
            orders,
            works,
            tariffs,
            payroll,
            signed,
            renegotiate: &mut out.renegotiate,
            goto: &mut goto,
            open_research: &mut out.open_research,
            open_technology: &mut out.open_technology,
            open_routes: &mut out.open_routes,
            open_war: &mut out.open_war,
            open_forces_entry: &mut out.open_forces_entry,
            open_monuments: &mut out.open_monuments,
            open_agenda: &mut out.open_agenda,
            open_agreement: &mut out.open_agreement,
            open_good: &mut out.open_good,
        };
        // What stays while the tab scrolls.
        match *tab {
            Tab::Budget if super::payroll::is_open(&cx) => super::payroll::head(ui, &mut cx),
            Tab::Budget => super::budget::head(ui, &mut cx),
            Tab::Governing => super::governing::head(ui, &mut cx),
            Tab::Forces => super::forces::head(ui, &mut cx),
            Tab::Ledger => {
                super::ledger::show(ui, &mut cx);
                return;
            }
            _ => {}
        }
        // Each tab keeps its own place.
        // So does each page of the forces, and each step of the first one.
        let page = match *tab {
            Tab::Forces if cx.orders.page == super::forces::Page::Strength => {
                let part = match cx.orders.step {
                    super::forces::Step::Orders => super::orders::part(cx.orders),
                    _ => 0,
                };
                (cx.orders.page as u8, cx.orders.step as u8 + part)
            }
            Tab::Forces => (cx.orders.page as u8, 0),
            Tab::Budget if super::payroll::is_open(&cx) => (1, 0),
            _ => (0, 0),
        };
        // What stays at the bottom: the total of the forces' table.
        let on_payroll = shown == Tab::Budget && super::payroll::is_open(&cx);
        foot = match *tab {
            Tab::Budget if on_payroll => super::payroll::FOOT_H,
            Tab::Forces => super::forces::foot_height(&cx),
            Tab::Governing => super::governing::foot_height(ui, &cx),
            _ => 0.0,
        };
        let mut under = ui.available_rect_before_wrap();
        let mut body = under;
        body.max.y -= foot;
        under.min.y = body.max.y;
        // All of the window but what scrolls.
        chrome = rect.height() - body.height();
        let mut body = ui.new_child(egui::UiBuilder::new().max_rect(body));
        dossier::scroll(&mut body, ("gov-tab", *tab as u8, page), |ui| {
            // Room on the right for the scroll bar.
            let width = ui.available_width() - SCROLL_GUTTER;
            ui.set_max_width(width);
            super::scroll_keys(ui);
            match *tab {
                Tab::Budget if on_payroll => super::payroll::show(ui, &mut cx),
                Tab::Budget => super::budget::show(ui, &mut cx),
                Tab::Money => super::money::show(ui, &mut cx),
                Tab::Laws => super::laws::show(ui, &mut cx),
                Tab::Governing => super::governing::show(ui, &mut cx),
                Tab::Ledger => {}
                Tab::Forces => super::forces::show(ui, &mut cx),
                Tab::Works => super::works::show(ui, &mut cx),
                Tab::Trade => super::tariffs::show(ui, &mut cx),
            }
        });
        if foot > 0.0 {
            under.max.x -= SCROLL_GUTTER;
            region(ui, under, |ui| match shown {
                Tab::Budget => super::payroll::foot(ui, &mut cx),
                Tab::Governing => super::governing::foot(ui, &mut cx),
                _ => super::forces::foot(ui, &mut cx),
            });
        }
    });
    if shown == Tab::Governing
        && let Some(content) = super::governing::content_height(ui.ctx())
    {
        Fit::keep(ui.ctx(), chrome + content + space::SM);
    }
    if let Some(to) = goto {
        *tab = to;
    }
    out.place_done |= super::window_grip_in(
        ui,
        "government",
        rect,
        place,
        MIN_WINDOW,
        &bf_ui_kit::surface::PAPER,
    );
    out
}

/// What a tab says when the simulation has no figures for the player yet: before the first
/// day of a new campaign the player is not in the world yet.
pub fn waiting_key(snap: &Snapshot) -> &'static str {
    if snap.player.is_none() {
        "gov-waiting"
    } else {
        "gov-no-economy"
    }
}
