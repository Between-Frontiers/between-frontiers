//! The tools of the long lists (`docs/design-rules.md`, L1) on lists of the game, drawn on their
//! own: the search leaves accents aside, the count follows it, and an empty list offers the way
//! back. A list of twenty has none.

mod common;

use bf_client::hud::{FolderRoom, WindowPlace};
use bf_client::influence_view::{ISSUES, InfluenceView, IssueRow, Pair};
use bf_client::screens::crisis::{self, DemandUi};
use bf_client::screens::influence;
use bf_client::screens::journal::Response;
use bf_client::text::state_name;
use bf_client::world::World;
use bf_i18n::{Arg, I18n, Locale};
use bf_sim::treaty::{ClauseKind, Proposal};
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{Queryable, by};

const TAGS: [&str; 24] = [
    "GBR", "FRA", "BEL", "NLD", "ESP", "ITA", "GER", "HUN", "CZE", "POL", "LTU", "LAT", "EST",
    "FIN", "SWE", "NOR", "DEN", "BUL", "ALB", "GRE", "TUR", "USA", "AUT", "AUS",
];

fn i18n() -> I18n {
    I18n::load(&common::layout::root().join("assets/i18n"), Locale::PtBr).expect("the texts")
}

fn has<S>(h: &Harness<'_, S>, label: &str) -> bool {
    h.query_all(by().label(label)).next().is_some()
}

/// Types `text` where the search field was left empty.
fn search<S>(h: &mut Harness<'_, S>, text: &str) {
    let field = h
        .query_all(by().role(Role::TextInput))
        .next()
        .expect("the search field");
    field.focus();
    field.type_text(text);
    h.run_steps(4);
}

/// The first `n` countries, each with less influence than the one before.
fn countries(n: usize) -> InfluenceView {
    let pair = |(k, tag): (usize, &&str)| Pair {
        other: (*tag).to_owned(),
        issues: (0..ISSUES)
            .map(|i| IssueRow {
                channels: Vec::new(),
                goodwill: 0.0,
                influence: if i == k % ISSUES {
                    0.05 - k as f64 / 1000.0
                } else {
                    0.0
                },
            })
            .collect(),
        regime: 1.0,
        people: 1.0,
        factor: 1.0,
        worth: vec![0.0; ISSUES],
    };
    InfluenceView {
        month: (1925, 1),
        tag: "BRA".into(),
        over: TAGS.iter().take(n).enumerate().map(pair).collect(),
        on: Vec::new(),
    }
}

#[test]
fn the_influence_list_is_searched_and_cleared() {
    let i18n = i18n();
    for n in [20, 24] {
        let view = countries(n);
        let mut window = influence::Window::default();
        let mut place = WindowPlace::default();
        let mut h = Harness::builder()
            .with_size(egui::vec2(1280.0, 720.0))
            .build_ui(|ui| {
                bf_ui_kit::theme::install(ui.ctx());
                let screen = ui.ctx().content_rect();
                let room = FolderRoom::new(screen, 0.0, None);
                influence::show(ui, room, &i18n, Some(&view), &mut window, &mut place);
            });
        h.run_steps(4);
        let fields = h.query_all(by().role(Role::TextInput)).count();
        assert_eq!(fields, usize::from(n > 20), "{n} countries");
        if n == 20 {
            continue;
        }
        assert!(has(&h, "24 de 24"));
        search(&mut h, "austr");
        assert!(has(&h, "2 de 24"));
        assert!(has(&h, "Áustria") && has(&h, "Austrália"));
        assert!(!has(&h, "França"));
        search(&mut h, "zz");
        assert!(has(&h, "0 de 24") && !has(&h, "Áustria"));
        h.get_by_label("Limpar").click();
        h.run_steps(4);
        assert!(has(&h, "24 de 24"));
    }
}

/// Two states marked, one of them out of the search: the screen says so and names both beside the
/// button, in the two steps, and the demand takes both.
#[test]
fn a_state_the_search_hides_is_still_demanded() {
    let i18n = i18n();
    let root = common::layout::root();
    let world = World::load(
        &root.join("assets/map/provinces.ron"),
        &root.join("data/scenario/1925/countries.ron"),
    )
    .expect("the world");
    let states = world.states_of("USA");
    assert!(states.len() > bf_ui_kit::list::LONG);
    let named: Vec<(String, String)> = states
        .iter()
        .map(|s| (s.def.key.clone(), state_name(&i18n, &s.def)))
        .collect();
    let folded = bf_ui_kit::list::folded;
    let one = &named[0];
    let other = named
        .iter()
        .find(|s| !folded(&s.1).contains(&folded(&one.1)))
        .expect("another state");
    let mut h = Harness::builder()
        .with_size(egui::vec2(900.0, 1000.0))
        .build_ui_state(
            |ui, (d, sent): &mut (DemandUi, Option<Proposal>)| {
                bf_ui_kit::theme::install(ui.ctx());
                let mut out = Response::default();
                crisis::show_demand(
                    ui,
                    &i18n,
                    Some(&world),
                    "GBR",
                    Some("USA"),
                    None,
                    None,
                    d,
                    &mut out,
                );
                if let Some((_, p)) = out.crisis_demand {
                    *sent = Some(p);
                }
            },
            (DemandUi::default(), None),
        );
    h.run_steps(4);
    for (_, name) in [one, other] {
        h.get(by().role(Role::CheckBox).label(name))
            .click_accesskit();
        h.run_steps(4);
    }
    let hidden = i18n.tr_args("list-states-hidden", &[("n", Arg::Num(1.0))]);
    assert!(!has(&h, &hidden));
    search(&mut h, &one.1);
    assert!(has(&h, &hidden), "the screen says one is hidden");
    let mut names = [one.1.clone(), other.1.clone()];
    names.sort_by_cached_key(|n| folded(n));
    let what = i18n.tr("crisis-demand-states");
    let all = format!("{what} (2): {}", names.join(", "));
    assert!(has(&h, &all), "both are named before the review");
    h.get_by_label(&i18n.tr("crisis-demand-review"))
        .click_accesskit();
    h.run_steps(4);
    assert!(has(&h, &all), "and before sending");
    h.get_by_label(&i18n.tr("crisis-demand-send"))
        .click_accesskit();
    h.run_steps(4);
    let sent = h.state().1.as_ref().expect("the demand sent");
    let ClauseKind::CedeStates { states } = &sent.clauses[0].kind else {
        panic!("not a cession");
    };
    let mut marked = [one.0.clone(), other.0.clone()];
    marked.sort();
    assert_eq!(states[..], marked);
}
