//! A country history did not make: Brazil frees Rio Grande do Sul, which no country of the
//! catalogue has, and the simulation calls it `X00`. The screens call it by the state's name, with
//! its article, its capital, a colour and a flag; and the decision says the name before the click.

mod common;
use common::layout::*;
#[path = "common/shots.rs"]
mod shots;

use bf_client::screens::Screen;
use bf_client::text::{country_article, country_name};
use bf_i18n::Arg;
use bf_sim::game::GameCommand;
use laplace_schelling::calendar::Date;

type H = egui_kittest::Harness<'static, bf_client::App>;

fn no_tag_on_screen(h: &H, case: &str) {
    for n in nodes(h) {
        assert!(!n.label.contains("country-X"), "{case}: {}", n.label);
        assert!(!n.label.contains("X00"), "{case}: {}", n.label);
    }
}

#[test]
fn a_country_history_did_not_make_has_a_name() {
    let root = shots::root();
    let play = bf_sim::data::GameData::profile(&root.join("data"), "play").expect("play");
    let data = bf_sim::data::GameData::load_with(&root, &play).expect("game data");
    let mut s = shots::session("BRA", Date::new(1925, 1, 5), data.switches);
    s.submit(GameCommand::Liberate {
        by: "BRA".into(),
        states: vec!["BRA-RS".into()],
        tag: None,
        subject: false,
    });
    while s.clock().date < Date::new(1925, 2, 3) {
        s.sim.step();
    }
    let births = bf_client::newborn::births(&s.world().borders.changes);
    assert_eq!(births.len(), 1, "{births:?}");
    assert_eq!(births[0].tag, "X00");

    for (locale, of, next) in [
        ("pt-BR", "do Rio Grande do Sul", "Santa Catarina"),
        ("en", "Rio Grande do Sul", "Santa Catarina"),
    ] {
        let user = std::env::temp_dir().join(format!("bf-newborn-{locale}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&user);
        let save = shots::write_campaign(&user, &s, "Libertação", "BRA");
        let mut h: H = app(user.clone(), locale, egui::vec2(1280.0, 720.0));
        shots::open(&mut h, save);
        let ready = until(&mut h, |h| {
            matches!(&h.state().screen, Screen::Game(g) if g.snapshot().liberation.is_some())
                && (h.state().shared.world.as_ref())
                    .is_some_and(|w| w.countries.iter().any(|c| c.tag() == "X00"))
        });
        assert!(ready, "{locale}: no newborn country");
        h.run_steps(4);
        no_tag_on_screen(&h, locale);
        {
            let shared = &h.state().shared;
            let i18n = &shared.i18n;
            assert_eq!(country_name(i18n, "X00"), "Rio Grande do Sul");
            assert_eq!(i18n.tr("country-X00-capital"), "Porto Alegre");
            assert_eq!(
                country_article(i18n, "X00"),
                if locale == "en" { "" } else { "o" }
            );
            let name = Arg::String(country_name(i18n, "X00"));
            assert_eq!(i18n.tr_args("country-of", &[("name", name)]), of);
            assert!(shared.flags.get("X00").is_some(), "{locale}: no flag");

            // What the decision says of the next state, before the click, and of the same state
            // freed again while the first country lives.
            let Screen::Game(g) = &h.state().screen else {
                unreachable!()
            };
            let view = g.snapshot().liberation.expect("liberation");
            assert_eq!(view.born.len(), view.options.len());
            let world = shared.world.as_ref().expect("world");
            let i = (view.options.iter())
                .position(|o| o.tag.is_none() && o.states == ["BRA-SC"])
                .expect("Santa Catarina");
            assert_eq!(view.born[i], "X01");
            assert_eq!(
                world.name_at_birth(i18n, "X01", &view.options[i].states),
                next
            );
            let again = world.name_at_birth(i18n, "X01", &["BRA-RS".into()]);
            assert!(again.contains(' ') && again != "Rio Grande do Sul");
        }
        // The other language names it too.
        let other = if locale == "en" {
            bf_i18n::Locale::PtBr
        } else {
            bf_i18n::Locale::En
        };
        h.state_mut().shared.set_locale(other);
        h.run_steps(2);
        assert_eq!(
            country_name(&h.state().shared.i18n, "X00"),
            "Rio Grande do Sul"
        );
        no_tag_on_screen(&h, locale);
        drop(h);
        let _ = std::fs::remove_dir_all(&user);
    }
}
