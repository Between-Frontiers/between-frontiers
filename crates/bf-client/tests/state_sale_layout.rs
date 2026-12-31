//! The sale of the state's levels in the state panel (`state_sales`): the draft fits every
//! supported logical screen in both languages, and what it orders is what the simulation gets.

mod common;
use common::layout::*;

use bf_client::app::Transition;
use bf_client::saves;
use bf_client::screens::Screen;
use bf_sim::game::{GameCommand, Session};
use egui_kittest::kittest::Queryable;
use laplace_schelling::calendar::Date;

const RULES: &str = "state_industry,fixed_methods,state_sales";
const OWN: i64 = 6;

#[test]
fn the_sale_of_the_states_levels_fits() {
    // SAFETY: the client takes its switches from `BF_RULES`; the only test of the binary.
    unsafe { std::env::set_var("BF_RULES", RULES) };
    let mut data = bf_sim::data::GameData::load(&root()).expect("game data");
    data.switches = data.switches.with(RULES).expect("switches");
    let start = Date::new(1925, 1, 1);
    let mut session = Session::new(data.new_world(), 7, start, 1, Some(data.rules()));
    session.submit(GameCommand::ChoosePlayer { tag: "BRA".into() });
    session.sim.run_until(Date::new(1925, 2, 3));
    let w = session.world();
    let bra = (w.countries.iter())
        .position(|(_, c)| c.tag == "BRA")
        .unwrap();
    // One kind alone in the panel's first lines: the largest the state may own.
    let (region, kind) = (w.econ.regions.iter().enumerate())
        .filter(|(_, r)| usize::from(r.market) == bra)
        .flat_map(|(ri, r)| r.plants.iter().map(move |p| (ri, p)))
        .filter(|(_, p)| {
            let b = &data.catalogue.buildings[usize::from(p.kind)];
            p.levels >= OWN && bf_sim::econ::industry::state_builds(b)
        })
        .max_by_key(|(_, p)| p.levels)
        .map(|(ri, p)| (ri, p.kind))
        .expect("a Brazilian plant");
    let state = usize::from(w.econ.regions[region].state) - 1;
    let world = session.sim.world_mut();
    world.industry.add_state_level(region, kind, OWN);
    let mut failures = Vec::new();
    for (locale, sell, yes) in [
        ("pt-BR", "Vender os níveis do Estado…", "Pôr à venda"),
        ("en", "Sell the state's levels…", "Put on sale"),
    ] {
        let user =
            std::env::temp_dir().join(format!("bf-state-sale-{locale}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&user);
        let mut save = saves::create(&user.join("saves"), "Venda", 7, start).unwrap();
        save.meta.player = Some("BRA".into());
        let bytes = session.save("test", "sale").unwrap();
        std::fs::write(save.dir.join(saves::WORLD_FILE), bytes).unwrap();
        saves::write(&save).unwrap();
        let mut h = app(user.clone(), locale, egui::vec2(1600.0, 900.0));
        h.run_steps(4);
        let ctx = h.ctx.clone();
        h.state_mut().apply(Transition::Game(save), &ctx);
        settle(&mut h);
        {
            let app = h.state_mut();
            let world = app.shared.world.as_ref().expect("world");
            match &mut app.screen {
                Screen::Game(g) => g.select_state(world, state),
                _ => panic!("not in a campaign"),
            }
        }
        settle(&mut h);
        h.get_by_label(sell).click_accesskit();
        settle(&mut h);
        for (w, hh) in SIZES {
            h.set_size(egui::vec2(w, hh));
            h.run_steps(4);
            let case = format!("{locale} {w}×{hh} sale");
            if h.query_by_label(yes).is_none() {
                failures.push(format!("{case}: no draft"));
            }
            failures.extend(check(&h, &case));
            failures.extend(no_overlapping_text(&h, &case));
        }
        h.get_by_label(yes).click_accesskit();
        settle(&mut h);
        let stop = if locale == "en" {
            "Stop the sale"
        } else {
            "Parar a venda"
        };
        if h.query_by_label(stop).is_none() {
            failures.push(format!("{locale}: the order is not on the panel"));
        }
        drop(h);
        let _ = std::fs::remove_dir_all(&user);
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
