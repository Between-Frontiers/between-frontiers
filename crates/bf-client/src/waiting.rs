//! The orders of the first weeks that wait for the world to take them. The simulation says from
//! which day each counts (`Session::counts_from`) and keeps the ones given (`Session::waiting`);
//! here is what the screens read of both, the line that says the day beside the order, and the way
//! back. No day is worked out here.

use std::sync::Arc;

use bf_i18n::{Arg, I18n};
use bf_sim::econ::gold::Posture;
use bf_sim::game::{GameCommand, Session};
use bf_sim::order_dates::Dated;
use bf_ui_kit::{Button, ButtonSize};
use egui::{Context, Id, Ui};
use laplace_schelling::calendar::Date;

use crate::keys;

/// An order that may have to wait.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Order {
    GoldStandard,
    GoldPosture,
    CapitalControls,
    Line,
    Method,
    Literacy,
}

impl Order {
    pub const ALL: [Self; 6] = [
        Self::GoldStandard,
        Self::GoldPosture,
        Self::CapitalControls,
        Self::Line,
        Self::Method,
        Self::Literacy,
    ];

    fn of(command: &GameCommand) -> Option<Self> {
        Some(match command {
            GameCommand::SetGoldStandard { .. } => Self::GoldStandard,
            GameCommand::SetGoldPosture { .. } => Self::GoldPosture,
            GameCommand::SetCapitalControls { .. } => Self::CapitalControls,
            GameCommand::BuildLine { .. } => Self::Line,
            GameCommand::SetMethod { .. } => Self::Method,
            GameCommand::LiteracyCampaign { .. } => Self::Literacy,
            _ => return None,
        })
    }

    /// The order as `tag` could give it, to ask the simulation for its day.
    fn sample(self, tag: String) -> GameCommand {
        match self {
            Self::GoldStandard => GameCommand::SetGoldStandard { tag, choice: None },
            Self::GoldPosture => GameCommand::SetGoldPosture {
                tag,
                posture: Posture::Rule,
            },
            Self::CapitalControls => GameCommand::SetCapitalControls { tag, on: false },
            Self::Line => GameCommand::BuildLine {
                tag,
                a: 0,
                b: 0,
                class: 0,
                circuits: 1,
            },
            Self::Method => GameCommand::SetMethod {
                tag,
                kind: 0,
                method: Some(0),
            },
            Self::Literacy => GameCommand::LiteracyCampaign { tag, on: true },
        }
    }
}

/// What a snapshot says of them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Waiting {
    /// By [`Order::ALL`]: the day one given now counts from; `None` when it counts at once.
    from: [Option<Date>; Order::ALL.len()],
    /// Those the player gave and are not in force yet, the first to count first.
    pub given: Vec<Dated>,
}

impl Waiting {
    pub fn read(session: &Session) -> Self {
        let Some(tag) = session.player() else {
            return Self::default();
        };
        let from = Order::ALL.map(|o| session.counts_from(&o.sample(tag.to_owned())));
        let mut given = session.waiting();
        given.retain(|d| Order::of(&d.command).is_some());
        given.sort_by_key(|d| (d.from, d.seq));
        Self { from, given }
    }

    /// The day `order` counts from when given now; `None` when it counts at once.
    pub fn counts_from(&self, order: Order) -> Option<Date> {
        let at = Order::ALL.iter().position(|o| *o == order)?;
        self.from[at]
    }

    pub fn of(&self, order: Order) -> impl Iterator<Item = &Dated> {
        let its = move |d: &&Dated| Order::of(&d.command) == Some(order);
        self.given.iter().filter(its)
    }

    /// Kept for the frame's screens.
    pub fn keep(self: &Arc<Self>, ctx: &Context) {
        ctx.data_mut(|d| d.insert_temp(kept(), Arc::clone(self)));
    }
}

fn kept() -> Id {
    Id::unique("orders-waiting")
}

fn undone() -> Id {
    Id::unique("orders-undone")
}

fn now(ctx: &Context) -> Arc<Waiting> {
    ctx.data(|d| d.get_temp(kept())).unwrap_or_default()
}

/// The day `order` counts from when given now; `None` when it counts at once.
pub fn counts_from(ctx: &Context, order: Order) -> Option<Date> {
    now(ctx).counts_from(order)
}

/// The orders of this kind the player gave that are not in force yet.
pub fn given(ctx: &Context, order: Order) -> Vec<Dated> {
    now(ctx).of(order).cloned().collect()
}

/// The orders taken back since the last call, for the simulation.
pub fn taken_back(ctx: &Context) -> Vec<u64> {
    ctx.data_mut(|d| d.remove_temp(undone()))
        .unwrap_or_default()
}

fn long(i18n: &I18n, day: Date) -> Arg<'static> {
    Arg::String(crate::text::date_long(i18n, day))
}

/// "Esta ordem vale a partir de 6 de janeiro de 1925." `None` when it counts at once.
pub fn from_text(ctx: &Context, i18n: &I18n, order: Order) -> Option<String> {
    let day = counts_from(ctx, order)?;
    Some(i18n.tr_args("order-from", &[("day", long(i18n, day))]))
}

/// [`from_text`] as the line beside the order.
pub fn from_line(ui: &mut Ui, i18n: &I18n, order: Order) {
    if let Some(text) = from_text(ui.ctx(), i18n, order) {
        bf_ui_kit::small(ui, &text);
    }
}

/// "Ordem dada, vale a partir de 6 de janeiro de 1925: Controle de capital: ligado."
pub fn given_text(i18n: &I18n, order: &Dated, what: &str) -> String {
    let args = [
        ("what", Arg::String(what.to_owned())),
        ("day", long(i18n, order.from)),
    ];
    i18n.tr_args("order-given", &args)
}

/// An order given: what it does, from when, and the way to take it back. `place` tells apart two
/// rows of the same order on one screen.
pub fn row(ui: &mut Ui, i18n: &I18n, place: &str, order: &Dated, what: &str) {
    bf_ui_kit::body(ui, &given_text(i18n, order, what));
    let undo = Button::secondary(&i18n.tr("order-undo"))
        .size(ButtonSize::Small)
        .show(ui);
    let id = format!("order.undo.{place}.{}", order.seq);
    if undo.clicked() || keys::item(ui, 'Z', id, &order.seq.to_string(), undo.rect) {
        let ctx = ui.ctx();
        ctx.data_mut(|d| {
            d.get_temp_mut_or_default::<Vec<u64>>(undone())
                .push(order.seq);
        });
        ctx.request_repaint();
    }
}
