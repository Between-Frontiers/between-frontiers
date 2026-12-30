//! Three rare decisions of the Agendas: start a nuclear programme, turn the capital controls on or
//! off, and pass a treaty's cap on arms, openly or in secret. Each page says what the decision costs
//! and does before the first click; the second click gives the order, with a restore point before.
//! The folders of the government show the state of each and lead here.

use bf_i18n::{Arg, I18n};
use bf_sim::econ::gold::Regime;
use bf_sim::game::GameCommand;
use bf_sim::treaty::ArmsCategory;
use bf_ui_kit::tokens::space;
use bf_ui_kit::{Button, ButtonSize};
use egui::Ui;

use super::budget::with_gdp;
use super::forces::{arms_units, confirm_text};
use super::gold::{by_key, points_text};
use super::journal::{Response, open_key};
use crate::agreements_view::AgreementsView;
use crate::forces_view::ProgrammeView;
use crate::gold_view::{CapitalView, GoldView};
use crate::journal::Screen;
use crate::keys;
use crate::orders_view::{ArmsCap, OrdersView};
use crate::text::{and_list, country_name, money, pct_read};

/// The decision clicked once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ask {
    Programme,
    /// The controls on (`true`) or off.
    Controls(bool),
    /// Pass the cap of a category, in secret (`true`) or openly.
    Cap(ArmsCategory, bool),
}

/// The three decisions' state. What was sent stays until the simulation carries it out: with the
/// game paused nothing else on the page would answer the click.
#[derive(Clone, Debug, Default)]
pub struct DecisionsUi {
    ask: Option<Ask>,
    programme_sent: bool,
    controls_sent: Option<bool>,
    caps_sent: Vec<ArmsCategory>,
    /// AL10: the host just chosen (`None` inside: at home).
    host_sent: Option<Option<String>>,
}

impl DecisionsUi {
    /// The page left: a first click is forgotten, an order given is not.
    pub fn leave(&mut self) {
        self.ask = None;
    }
}

fn arg(s: String) -> Arg<'static> {
    Arg::String(s)
}

fn first(ui: &mut Ui, label: &str) -> egui::Response {
    Button::secondary(label).size(ButtonSize::Small).show(ui)
}

/// The link to the folder where the rest of the matter is.
fn folder(ui: &mut Ui, i18n: &I18n, screen: Screen, out: &mut Response) {
    bf_ui_kit::gap(ui, space::SM);
    let b = bf_ui_kit::link(ui, &format!("{} ›", i18n.tr(open_key(screen))));
    if b.clicked() || keys::single(ui, "journal.decisions.folder", 'L', b.rect) {
        out.open = Some(screen);
    }
}

// ------------------------------------------------------------------------------ the programme

/// Whether the programme has a page: offered, or under way (just begun from it).
pub fn programme_page(p: &ProgrammeView) -> bool {
    p.share > 0 || p.offer.is_some()
}

pub fn programme(
    ui: &mut Ui,
    i18n: &I18n,
    p: &ProgrammeView,
    st: &mut DecisionsUi,
    out: &mut Response,
) {
    let share = |per_mille: u16| pct_read(i18n, f64::from(per_mille) / 10.0);
    if p.share > 0 {
        st.programme_sent = false;
        let running = [("share", arg(share(p.share)))];
        bf_ui_kit::body(ui, &i18n.tr_args("programme-offer-running", &running));
        folder(ui, i18n, Screen::Forces, out);
        return;
    }
    let Some(offer) = &p.offer else {
        return;
    };
    if offer.fission {
        bf_ui_kit::body(ui, &i18n.tr("programme-offer-fission"));
    }
    if !offer.tested.is_empty() {
        let names = offer.tested.iter().map(|t| country_name(i18n, t)).collect();
        let args = [
            ("countries", arg(and_list(i18n, names))),
            ("count", Arg::Num(offer.tested.len() as f64)),
        ];
        bf_ui_kit::body(ui, &i18n.tr_args("programme-offer-tested", &args));
    }
    bf_ui_kit::gap(ui, space::SM);
    bf_ui_kit::caption(ui, &i18n.tr("programme-offer-cost"));
    let year = |per_mille: u16| {
        let x = p.gdp * f64::from(per_mille) / 1000.0;
        with_gdp(i18n, money(i18n, x), x, p.gdp)
    };
    bf_ui_kit::stat_row(ui, &i18n.tr("programme-offer-first"), &year(1));
    bf_ui_kit::stat_row(ui, &i18n.tr("programme-offer-most"), &year(p.max_share));
    bf_ui_kit::small(ui, &i18n.tr("programme-offer-cost-note"));
    bf_ui_kit::gap(ui, space::SM);
    bf_ui_kit::caption(ui, &i18n.tr("programme-offer-steps"));
    super::forces::programme_steps(ui, i18n, p);
    bf_ui_kit::small(ui, &i18n.tr("programme-basis"));
    bf_ui_kit::small(ui, &i18n.tr("programme-offer-no-date"));
    bf_ui_kit::gap(ui, space::SM);
    bf_ui_kit::heading(ui, &i18n.tr("journal-decision"));
    if st.programme_sent {
        bf_ui_kit::body(ui, &i18n.tr("programme-offer-sent"));
        return;
    }
    if st.ask != Some(Ask::Programme) {
        let b = first(ui, &i18n.tr("programme-offer-ask"));
        if b.clicked() || keys::single(ui, "journal.programme", 'D', b.rect) {
            st.ask = Some(Ask::Programme);
        }
        return;
    }
    let sure = i18n.tr_args("programme-offer-sure", &[("cost", arg(year(1)))]);
    if let Some(yes) = confirm_text(ui, i18n, &sure, "programme-start", "journal.programme") {
        st.ask = None;
        if yes {
            st.programme_sent = true;
            out.programme = Some(1);
        }
    }
}

// ------------------------------------------------------------------------------- the controls

/// Whether the controls are on: the government's choice wins over last week's state.
fn controls_on(c: &CapitalView) -> bool {
    c.chosen.unwrap_or(c.controls)
}

/// The label of the Agendas' button.
pub fn controls_label(i18n: &I18n, c: &CapitalView) -> String {
    i18n.tr(if controls_on(c) {
        "gold-controls-ask-off"
    } else {
        "gold-controls-ask-on"
    })
}

pub fn controls(
    ui: &mut Ui,
    i18n: &I18n,
    g: &GoldView,
    c: &CapitalView,
    st: &mut DecisionsUi,
    out: &mut Response,
) {
    if st.controls_sent.is_some() && st.controls_sent == c.chosen {
        st.controls_sent = None;
    }
    let on = controls_on(c);
    let state = i18n.tr(if on {
        "gold-controls-on"
    } else {
        "gold-controls-off"
    });
    let by = i18n.tr(by_key(c.chosen.is_some(), g.folders));
    let name = i18n.tr("gold-controls");
    bf_ui_kit::stat_row(ui, &name, &format!("{state} · {by}"));
    bf_ui_kit::small(ui, &i18n.tr("gold-controls-tip"));
    super::gold::capital(ui, i18n, c);
    bf_ui_kit::gap(ui, space::SM);
    bf_ui_kit::heading(ui, &i18n.tr("journal-decision"));
    if super::gold::controls_given(ui, i18n) {
        (st.controls_sent, st.ask) = (None, None);
        folder(ui, i18n, Screen::Money, out);
        return;
    }
    if let Some(on) = st.controls_sent {
        let key = if on {
            "controls-sent-on"
        } else {
            "controls-sent-off"
        };
        bf_ui_kit::body(ui, &i18n.tr(key));
        return;
    }
    let points = [("points", arg(points_text(i18n, c.control_premium)))];
    let means = if on {
        "gold-controls-off-means"
    } else {
        "gold-controls-on-means"
    };
    let means = i18n.tr_args(means, &points);
    let note = |ui: &mut Ui| {
        // Ordering takes the lever from the folder; exchange control closes the border by itself.
        if g.folders && c.chosen.is_none() {
            bf_ui_kit::small(ui, &i18n.tr("controls-from-folder"));
        }
        if on && g.regime == Regime::Control {
            bf_ui_kit::small(ui, &i18n.tr("controls-exchange-control"));
        }
    };
    if st.ask != Some(Ask::Controls(!on)) {
        bf_ui_kit::small(ui, &means);
        note(ui);
        let order = crate::waiting::Order::CapitalControls;
        crate::waiting::from_line(ui, i18n, order);
        let b = first(ui, &controls_label(i18n, c));
        if b.clicked() || keys::single(ui, "journal.controls", 'D', b.rect) {
            st.ask = Some(Ask::Controls(!on));
        }
    } else {
        note(ui);
        let sure = if on {
            "gold-controls-turn-off"
        } else {
            "gold-controls-turn-on"
        };
        if let Some(yes) = confirm_text(ui, i18n, &means, sure, "journal.controls") {
            st.ask = None;
            if yes {
                st.controls_sent = Some(!on);
                out.controls = Some(!on);
            }
        }
    }
    folder(ui, i18n, Screen::Money, out);
}

// ----------------------------------------------------------------------------------- the caps

fn category_key(c: ArmsCategory) -> String {
    format!("arms-name-{}", super::forces::arms_key(c))
}

/// Draws the caps; `Some(id)`: the way to the agreement of that id was pressed.
pub fn caps(
    ui: &mut Ui,
    i18n: &I18n,
    tag: &str,
    view: &OrdersView,
    agreements: Option<&AgreementsView>,
    st: &mut DecisionsUi,
    out: &mut Response,
) -> Option<u32> {
    let mut open = None;
    let allowed = |k: &ArmsCategory| view.caps.iter().any(|c| c.category == *k && c.allowed);
    st.caps_sent.retain(|k| !allowed(k));
    bf_ui_kit::small(ui, &i18n.tr("arms-decision-intro"));
    if view.caps.iter().any(|c| !c.allowed) {
        bf_ui_kit::small(ui, &i18n.tr("orders-arms-breach-explain"));
    }
    for (k, cap) in view.caps.iter().enumerate() {
        bf_ui_kit::gap(ui, space::SM);
        bf_ui_kit::heading(ui, &i18n.tr(&category_key(cap.category)));
        cap_lines(ui, i18n, cap);
        let mut lines = agreements.iter().flat_map(|a| &a.in_force);
        if let Some(a) = lines.find(|a| Some(a.id) == cap.agreement) {
            let b = bf_ui_kit::link(ui, &format!("{} ›", super::agreements::name(i18n, a)));
            let id = format!("journal.arms.agreement.{k}");
            if b.clicked() || keys::item(ui, 'G', id, &(k + 1).to_string(), b.rect) {
                open = Some(a.id);
            }
        }
        cap_decision(ui, i18n, tag, (k, cap), st, out);
    }
    // AL10: one place for all the secret breaches; the evidence is of the one that leaves most.
    let secret = (view.caps.iter())
        .filter_map(|c| Some((c.category, c.secret.filter(|_| c.allowed)?)))
        .collect::<Vec<_>>();
    let most = (secret.iter()).max_by(|a, b| a.1.home_month.total_cmp(&b.1.home_month));
    if let (Some((category, s)), Some(a)) = (most, view.abroad.as_ref()) {
        bf_ui_kit::gap(ui, space::SM);
        super::forces::where_lines(ui, i18n, s, a, &mut st.host_sent, tag, &mut out.arms);
        if secret.len() > 1 {
            let of = [("name", arg(i18n.tr(&category_key(*category))))];
            bf_ui_kit::small(ui, &i18n.tr_args("arms-where-of", &of));
        }
    }
    open
}

/// The cap, what the country has and ordered, and where it stands.
fn cap_lines(ui: &mut Ui, i18n: &I18n, cap: &ArmsCap) {
    let units = |n: i64| arg(arms_units(i18n, cap.category, n));
    let held = cap.held + cap.ordered;
    let args = [("cap", units(cap.cap)), ("held", units(held))];
    bf_ui_kit::body(ui, &i18n.tr_args("orders-arms-cap", &args));
    if held > cap.cap {
        let over = [("over", units(held - cap.cap))];
        bf_ui_kit::warn(ui, &i18n.tr_args("arms-over", &over));
    }
    match (cap.allowed, &cap.secret) {
        (true, Some(s)) => super::forces::secret_lines(ui, i18n, s),
        (true, None) => {
            bf_ui_kit::small(ui, &i18n.tr("orders-arms-allowed"));
        }
        (false, _) => {
            bf_ui_kit::small(ui, &i18n.tr("arms-kept"));
        }
    }
}

fn cap_decision(
    ui: &mut Ui,
    i18n: &I18n,
    tag: &str,
    (k, cap): (usize, &ArmsCap),
    st: &mut DecisionsUi,
    out: &mut Response,
) {
    let category = cap.category;
    if cap.allowed {
        return;
    }
    if st.caps_sent.contains(&category) {
        bf_ui_kit::small(ui, &i18n.tr("arms-sent"));
        return;
    }
    let asked = match st.ask {
        Some(Ask::Cap(c, secret)) if c == category => Some(secret),
        _ => None,
    };
    let Some(secret) = asked else {
        ui.horizontal_wrapped(|ui| {
            let key = (k + 1).to_string();
            let b = first(ui, &i18n.tr("orders-arms-breach"));
            let id = format!("journal.arms.breach.{k}");
            if b.clicked() || keys::item(ui, 'P', id, &key, b.rect) {
                st.ask = Some(Ask::Cap(category, false));
            }
            if cap.secret_offered {
                let s = first(ui, &i18n.tr("orders-arms-secret"));
                let id = format!("journal.arms.secret.{k}");
                if s.clicked() || keys::item(ui, 'S', id, &key, s.rect) {
                    st.ask = Some(Ask::Cap(category, true));
                }
            }
        });
        return;
    };
    let (explain, sure) = if secret {
        ("orders-arms-secret-explain", "orders-arms-secret-yes")
    } else {
        ("orders-arms-breach-explain", "orders-arms-breach-yes")
    };
    if let Some(yes) = confirm_text(ui, i18n, &i18n.tr(explain), sure, "journal.arms") {
        st.ask = None;
        if yes {
            let tag = tag.to_owned();
            st.caps_sent.push(category);
            out.arms.push(if secret {
                GameCommand::ConcealArmsBreach { tag, category }
            } else {
                GameCommand::AllowArmsBreach { tag, category }
            });
        }
    }
}
