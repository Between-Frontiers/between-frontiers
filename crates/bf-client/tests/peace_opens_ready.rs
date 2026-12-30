//! "Propose peace" in the war window opens a proposal that can be sent as it is: the promise of
//! both not to attack each other for five years, what signing does to the war said over the
//! answer, and the button on. Sent, the other side has it. Poland against Czechoslovakia, both
//! languages.

mod common;
use common::layout::*;
#[path = "common/rules_env.rs"]
mod rules_env;
#[path = "common/war_end_case.rs"]
mod war_end_case;

use bf_client::app::Transition;
use bf_client::saves;
use bf_client::screens::Screen;
use bf_client::treaty_view::OpenLine;
use bf_sim::treaty::{ClauseKind, Side};
use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT, Queryable, by};
use laplace_schelling::calendar::Date;

type H = egui_kittest::Harness<'static, bf_client::App>;

fn has(h: &H, part: &str) -> bool {
    nodes(h).iter().any(|n| n.label.contains(part))
}

fn outgoing(h: &H) -> Vec<OpenLine> {
    let Screen::Game(g) = &h.state().screen else {
        panic!("not in a campaign");
    };
    let table = g.snapshot().treaty_table.clone().expect("the table");
    table.outgoing.clone()
}

#[test]
fn propose_peace_opens_ready_to_send() {
    let env = rules_env::rules_env();
    // The table is there only with `negotiation`.
    env.set(&format!("{},relations,negotiation", war_end_case::RULES));
    let data = bf_sim::data::GameData::load(&root()).expect("game data");
    let s = war_end_case::before_peace(&data);
    let world = s.save("test", "peace").unwrap();
    for (locale, peace, ends, truce, send) in [
        (
            "pt-BR",
            "Propor paz",
            "a guerra acaba e a ocupação entre os dois lados termina",
            "Nenhum dos dois ataca o outro por 5 anos",
            ["Propor", "Propor mesmo assim"],
        ),
        (
            "en",
            "Propose peace",
            "the war ends and so does the occupation between the two sides",
            "Neither attacks the other for 5 years",
            ["Propose", "Propose anyway"],
        ),
    ] {
        let user =
            std::env::temp_dir().join(format!("bf-peace-ready-{locale}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&user);
        let start = Date::new(1925, 1, 1);
        let mut save = saves::create(&user.join("saves"), "Paz", 7, start).unwrap();
        save.meta.player = Some("POL".into());
        std::fs::write(save.dir.join(saves::WORLD_FILE), &world).unwrap();
        saves::write(&save).unwrap();
        let mut h = app(user.clone(), locale, egui::vec2(1280.0, 720.0));
        h.run_steps(4);
        let ctx = h.ctx.clone();
        h.state_mut().apply(Transition::Game(save), &ctx);
        settle(&mut h);
        h.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::W);
        settle(&mut h);

        let button = || by().role(Role::Button).label_contains(peace);
        for _ in 0..2 {
            let b = h.query_all(button()).next().expect(peace);
            b.scroll_to_me();
            h.run_steps(4);
        }
        h.query_all(button()).next().expect(peace).click();
        h.run_steps(4);
        settle(&mut h);
        assert!(
            has(&h, ends),
            "{locale}: what signing does to the war, in {:#?}",
            nodes(&h).iter().map(|n| &n.label).collect::<Vec<_>>()
        );
        for (w, hh) in [(1920.0, 1080.0), (1600.0, 900.0), (1280.0, 720.0)] {
            h.set_size(egui::vec2(w, hh));
            h.run_steps(4);
            let case = format!("{locale} {w}×{hh}");
            assert!(has(&h, truce), "{case}: the promise and its term");
            let mut failures = check(&h, &case);
            failures.extend(no_overlapping_text(&h, &case));
            assert!(failures.is_empty(), "{}", failures.join("\n"));
        }

        assert!(outgoing(&h).is_empty());
        let named = |name| h.query_all(by().role(Role::Button).label(name)).last();
        let go = send.into_iter().find_map(named).expect("the send button");
        assert!(!go.accesskit_node().is_disabled(), "{locale}: it is off");
        go.click();
        h.run_steps(4);
        settle(&mut h);
        let sent = outgoing(&h);
        assert_eq!(sent.len(), 1, "{locale}: it was not sent");
        let p = &sent[0].weighed.proposal;
        assert_eq!(p.side_a, ["POL"]);
        assert_eq!(p.side_b, ["CZE"]);
        assert_eq!((p.clauses.len(), p.term_years), (1, Some(5)));
        let c = &p.clauses[0];
        assert!(matches!(c.kind, ClauseKind::NonAggression));
        assert_eq!((&c.giver, &c.receiver), (&Side::All, &Side::All));
        drop(h);
        let _ = std::fs::remove_dir_all(&user);
    }
}
