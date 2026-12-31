//! The sheet and the notices of a technology the state orders, with the rules the player's own game
//! opens with (`Switches::tech_orders`, docs/research.pt-BR.md, "Encomenda tecnológica").

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{Arc, OnceLock};

use bf_client::screens::notices::ordered_line;
use bf_client::screens::research::ResearchResponse;
use bf_client::screens::research_order::{self, Ask, Draft};
use bf_client::sim::ResearchView;
use bf_client::tech_orders_view::{self, OrdersView};
use bf_i18n::{I18n, Locale};
use bf_sim::data::GameData;
use bf_sim::game::{GameWorld, Rules};
use bf_sim::research::Stage;
use bf_sim::tech_orders::{Form, TechOrder};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use laplace_schelling::{Date, Fixed};

const DAY: Date = Date::new(1955, 2, 1);

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn data() -> &'static GameData {
    static DATA: OnceLock<GameData> = OnceLock::new();
    DATA.get_or_init(|| {
        let names = GameData::profile(&root().join("data"), "play").expect("the play profile");
        GameData::load_with(&root(), &names).expect("game data")
    })
}

fn i18n() -> I18n {
    I18n::load(&root().join("assets/i18n"), Locale::PtBr).expect("texts")
}

/// Brazil with an order for `key`, at `stage`.
fn world(key: &str, stage: Stage) -> (GameWorld, usize, usize) {
    let mut w = data().new_world();
    let c = (w.countries.iter())
        .position(|(_, c)| c.tag == "BRA")
        .unwrap();
    let t = data().tree.as_deref().unwrap().tech(key).unwrap();
    w.research.stage[c].fill(Stage::Industrial);
    w.research.stage[c][t] = stage;
    w.research.progress[c][t] = Fixed::from_ratio(1, 2);
    w.tech_orders.give(TechOrder {
        country: c as u16,
        tech: t as u16,
        share: 100,
        spent: Fixed::from_int(7_000_000),
        ..Default::default()
    });
    (w, c, t)
}

fn read(w: &GameWorld, c: usize, rules: &Rules, last: Option<Arc<OrdersView>>) -> Arc<OrdersView> {
    tech_orders_view::read(w, rules, DAY, c, &last).expect("the rule is on")
}

/// The sheet of `t` alone, and what the player last asked on it.
fn sheet(view: OrdersView, t: usize) -> (Harness<'static>, Rc<Cell<Option<Ask>>>) {
    let techs = &view.techs;
    let research = ResearchView {
        stages: techs.iter().map(|l| l.stage).collect(),
        progress: vec![0.0; techs.len()],
        focus: None,
        points: 0.0,
        firsts: Vec::new(),
        programme: false,
        programmes: true,
        costs: Vec::new(),
        date: DAY,
        folder: None,
        orders: None,
    };
    let asked = Rc::new(Cell::new(None));
    let (said, words) = (Rc::clone(&asked), i18n());
    let draft: RefCell<Option<Draft>> = RefCell::default();
    let ready = Cell::new(false);
    let mut h = Harness::builder()
        .with_size(egui::vec2(420.0, 900.0))
        .build_ui(move |ui| {
            // The fonts are there from the next frame on.
            if !ready.replace(true) {
                bf_ui_kit::theme::install(ui.ctx());
                return;
            }
            let mut out = ResearchResponse::default();
            let tree = data().tree.as_deref().unwrap();
            let rect = ui.max_rect();
            let draft = &mut draft.borrow_mut();
            research_order::show(ui, rect, &words, tree, &research, &view, t, draft, &mut out);
            if out.order.is_some() {
                said.set(out.order);
            }
        });
    h.run_steps(4);
    (h, asked)
}

/// The nuclear programme took all the money: the order still shows what it spent and may be
/// cancelled, for it would spend again as soon as there were room.
#[test]
fn an_order_without_room_may_be_cancelled() {
    let rules = data().rules();
    let (w, c, t) = world("penicillin", Stage::Science);
    let mut view = OrdersView::clone(&read(&w, c, &rules, None));
    view.ceiling = 0;
    let i18n = i18n();
    let has = |h: &Harness<'_>, key: &str| h.query_by_label(&i18n.tr(key)).is_some();
    let (mut h, asked) = sheet(view.clone(), t);
    assert!(has(&h, "order-no-room") && has(&h, "order-spent"));
    assert!(!has(&h, "order-sign") && !has(&h, "order-change"));
    h.get_by_label(&i18n.tr("order-cancel")).click();
    h.run_steps(3);
    let ask = asked.get().expect("the click cancels");
    assert_eq!((usize::from(ask.tech), ask.terms), (t, None));

    view.order = None;
    let (h, _) = sheet(view, t);
    assert!(has(&h, "order-no-room"));
    assert!(!has(&h, "order-sign") && !has(&h, "order-cancel"));
}

/// In the player's game a practice is ordered as a product is. The screens give it no prototype: the
/// order says nothing when it makes one, and that it is over when the practice works.
#[test]
fn a_practice_ordered_tells_only_the_stages_the_screens_show() {
    let rules = data().rules();
    let tree = data().tree.as_deref().unwrap();
    let (w, c, t) = world("supermarket", Stage::Science);
    assert!(tree.is_taught(t) && !tree.is_practice(t));
    let first = read(&w, c, &rules, None);
    assert_eq!(first.techs[t].may, Ok(Form::Order));
    let (w, ..) = world("supermarket", Stage::Prototype);
    let second = read(&w, c, &rules, Some(Arc::clone(&first)));
    assert_eq!(second.moved, None);
    let (at, done) = second.shown(tree, t);
    assert_eq!(at, Stage::Science);
    assert!(done > first.shown(tree, t).1);
    let (w, ..) = world("supermarket", Stage::Industrial);
    let third = read(&w, c, &rules, Some(second));
    let moved = third.moved.as_ref().expect("the practice works");
    assert_eq!((moved.form, moved.stage), (Form::Order, Stage::Industrial));
    let line = ordered_line(moved.form, moved.stage, tree.is_taught(t));
    assert_eq!(line, "notices-order-practice");

    // A product's prototype is told, and a programme goes on past its first places.
    let (w, _, t) = world("penicillin", Stage::Science);
    let first = read(&w, c, &rules, None);
    let (w, ..) = world("penicillin", Stage::Prototype);
    let second = read(&w, c, &rules, Some(first));
    let moved = second.moved.as_ref().expect("the prototype");
    let line = |form, stage, taught| ordered_line(form, stage, taught);
    assert_eq!(
        line(moved.form, moved.stage, tree.is_taught(t)),
        "notices-order-prototype"
    );
    assert_eq!(
        line(Form::Programme, Stage::Industrial, true),
        "notices-order-innovation"
    );
}

/// The reading follows the research of the 22nd and the money of every week: a technology just
/// understood may be ordered at once, and the next month counts from the research still to come.
#[test]
fn the_reading_follows_the_research_and_the_money() {
    let rules = data().rules();
    let at = |w: &GameWorld, c, day, last| {
        tech_orders_view::read(w, &rules, Date::new(1955, 2, day), c, &last).unwrap()
    };
    let (mut w, c, t) = world("penicillin", Stage::Science);
    let other = data().tree.as_deref().unwrap().tech("helicopter").unwrap();
    w.research.stage[c][other] = Stage::Unknown;
    let first = at(&w, c, 1, None);
    assert!(first.techs[other].may.is_err());
    assert_eq!(first.from, (1955, 2));
    // A week later the order has spent more: only that is read again.
    let row = &mut w.tech_orders.rows[0];
    row.spent += Fixed::from_int(1_000_000);
    row.month += Fixed::from_int(1_000_000);
    let second = at(&w, c, 8, Some(Arc::clone(&first)));
    let order = second.order.as_ref().unwrap();
    assert_eq!(order.spent, Fixed::from_int(8_000_000));
    assert_eq!(order.saved, Fixed::from_int(1_000_000));
    assert_eq!(second.techs, first.techs);
    assert!(Arc::ptr_eq(
        &second,
        &at(&w, c, 22, Some(Arc::clone(&second)))
    ));
    // The research of the 22nd is done.
    w.research.stage[c][other] = Stage::Science;
    w.research.progress[c][t] += Fixed::from_ratio(1, 10);
    let third = at(&w, c, 23, Some(second));
    assert_eq!(third.techs[other].may, Ok(Form::Order));
    assert!(third.techs[t].progress > first.techs[t].progress);
    assert_eq!((third.month, third.from), ((1955, 2), (1955, 3)));
    let tree = data().tree.as_deref().unwrap();
    let next = |v: &OrdersView| v.forecast(tree, t, 100, false).next;
    assert!(next(&third).is_none_or(|when| when >= (1955, 3)));
}
