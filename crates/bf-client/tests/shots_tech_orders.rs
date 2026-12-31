//! Prints of the state's order for a technology, with the rules the player's own game opens with:
//! the United States in February 1926. The order on the table, a practice, one that asks for its
//! science first, and an order under way eight months later, on the sheet and in the side panel.
//! `cargo test -p bf-client --release --test shots_tech_orders -- --ignored`; images in
//! `target/screenshots/tech-orders/`.

#[path = "common/rules_env.rs"]
mod rules_env;
#[path = "common/shots.rs"]
mod shots;

use std::sync::Arc;

use bf_client::App;
use bf_client::tech_orders_view::{self, OrdersView};
use bf_sim::data::GameData;
use bf_sim::game::{GameCommand, Rules, Session};
use bf_sim::research::Stage;
use bf_sim::tech_orders::{Form, Refusal};
use egui_kittest::Harness;
use egui_kittest::kittest::{Queryable, by};
use laplace_schelling::calendar::Date;
use shots::*;

const THEME: &str = "tech-orders";
const TAG: &str = "USA";

fn settle(h: &mut Harness<'_, App>) {
    for _ in 0..40 {
        std::thread::sleep(std::time::Duration::from_millis(25));
        h.run_steps(1);
    }
}

fn view(s: &Session, rules: &Rules) -> Arc<OrdersView> {
    let w = s.world();
    let c = (w.countries.iter().position(|(_, c)| c.tag == TAG)).expect("the country");
    tech_orders_view::read(w, rules, s.clock().date, c, &None).expect("the rule is on")
}

/// Opens the research screen, writes `name` in the search and clicks its card; with `known` false
/// the click would set the goal, so the pointer only rests on it.
fn find(h: &mut Harness<'_, App>, name: &str, known: bool) {
    h.key_press(egui::Key::R);
    settle(h);
    h.query_all(by().role(egui::accesskit::Role::TextInput))
        .next()
        .expect("the search field")
        .click();
    h.run_steps(2);
    h.event(egui::Event::Text(name.into()));
    settle(h);
    let at = (h.query_all(by().label(name)).next())
        .unwrap_or_else(|| panic!("no card of {name}"))
        .rect()
        .center();
    h.hover_at(at);
    settle(h);
    if known {
        h.drag_at(at);
        h.drop_at(at);
        settle(h);
        h.remove_cursor();
        settle(h);
    }
}

#[test]
#[ignore = "needs a GPU (or software Vulkan) and the generated map; run with --ignored"]
fn tech_orders() {
    let env = rules_env::rules_env();
    let user = std::env::temp_dir().join(format!("bf-shots-tech-orders-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    let names = GameData::profile(&root().join("data"), "play").expect("the play profile");
    env.set(&format!("{names},tech_orders"));
    let data = GameData::load(&root()).expect("game data");
    let rules = data.rules();
    let tree = rules.tree.as_ref().expect("the tree");
    let mut s = session(TAG, Date::new(1926, 2, 2), data.switches);
    let v = view(&s, &rules);
    let v = &v;
    let month = |(y, m): (i32, u8)| y * 12 + i32::from(m);
    let gain = |t: usize| {
        let f = v.forecast(tree, t, v.first_share(tree, t), false);
        let alone = f.without.map_or(24_000 * 12, month);
        f.prototype.map_or(0, |p| alone - month(p))
    };
    let of = |form: Form| (0..tree.techs.len()).filter(move |&t| v.techs[t].may == Ok(form));
    let product = of(Form::Order)
        .filter(|&t| v.techs[t].stage == Stage::Science)
        .max_by_key(|&t| gain(t))
        .expect("a technology to order");
    let practice = of(Form::Programme).next();
    let lacks = (0..tree.techs.len())
        .find(|&t| matches!(&v.techs[t].may, Err(Refusal::Unknown(left)) if left.len() == 2));
    println!(
        "order {}, programme {:?}, lacks {:?}",
        tree.techs[product].key,
        practice.map(|t| &tree.techs[t].key),
        lacks.map(|t| &tree.techs[t].key)
    );
    let sizes = [
        ("pt-BR", egui::vec2(1920.0, 1080.0), "pt"),
        ("pt-BR", egui::vec2(1280.0, 720.0), "pt-1280"),
        ("en", egui::vec2(1280.0, 720.0), "en-1280"),
    ];
    let name = |locale: &str, t: usize| {
        let locale = if locale == "en" {
            bf_i18n::Locale::En
        } else {
            bf_i18n::Locale::PtBr
        };
        let i18n = bf_i18n::I18n::load(&root().join("assets/i18n"), locale).expect("texts");
        i18n.tr(&format!("tech-{}", tree.techs[t].key))
    };
    let shoot = |s: &Session, step: &str, t: usize, known: bool, panel: bool| {
        for (locale, size, tag) in sizes {
            let home = user.join(format!("{step}-{tag}"));
            let save = write_campaign(&home, s, "Encomenda", TAG);
            let mut h = harness(home, locale, size);
            open(&mut h, save);
            settle(&mut h);
            if panel {
                shot(&mut h, THEME, &format!("{step}-panel-{tag}"));
            }
            find(&mut h, &name(locale, t), known);
            shot(&mut h, THEME, &format!("{step}-{tag}"));
        }
    };
    shoot(&s, "1-sign", product, true, false);
    if let Some(t) = practice {
        shoot(&s, "2-programme", t, true, false);
    }
    if let Some(t) = lacks {
        shoot(&s, "3-lacks", t, false, false);
    }
    let share = v.first_share(tree, product);
    s.submit(GameCommand::OrderTechnology {
        tag: TAG.into(),
        tech: product as u16,
        share: Some(share),
        priority: false,
        site: None,
    });
    while s.clock().date < Date::new(1926, 10, 2) {
        s.sim.step();
    }
    let now = view(&s, &rules);
    let order = now.order.as_ref().expect("the order is under way");
    assert_eq!(usize::from(order.tech), product);
    assert!(order.spent > laplace_schelling::Fixed::ZERO, "it spends");
    shoot(&s, "4-running", product, true, true);
    drop(env);
    let _ = std::fs::remove_dir_all(&user);
}
