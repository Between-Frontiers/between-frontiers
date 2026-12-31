//! Where in a folder a link leads (C6): the window that asks and the page that has the control do
//! not know each other. The page that draws the control scrolls to it once.

use egui::{Context, Id, Ui};

/// A control a link leads to, on a page longer than the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spot {
    /// The policy rate, in the money folder.
    Rate,
    /// The deficit's cap, in the budget.
    Deficit,
    /// The income tax, the state's purchases and the treasury's reserve, in the budget.
    Tax,
    Purchases,
    Reserve,
    /// Where the treasury sells its bonds, in the money folder.
    Bonds,
}

/// An asked spot the page does not have is forgotten after this many seconds.
const WAIT: f64 = 2.0;

fn id() -> Id {
    Id::unique("seek.spot")
}

/// The next page that has `spot` shows it.
pub fn ask(ctx: &Context, spot: Spot) {
    let now = ctx.input(|i| i.time);
    ctx.data_mut(|d| d.insert_temp(id(), (spot, now)));
}

/// `spot` is drawn from here on: scrolls to it, if it was asked for.
pub fn here(ui: &Ui, spot: Spot) {
    let Some((asked, at)) = ui.data(|d| d.get_temp::<(Spot, f64)>(id())) else {
        return;
    };
    let late = ui.input(|i| i.time) - at > WAIT;
    if late || asked == spot {
        ui.data_mut(|d| d.remove::<(Spot, f64)>(id()));
    }
    if asked == spot && !late {
        ui.scroll_to_cursor(Some(egui::Align::TOP));
    }
}
