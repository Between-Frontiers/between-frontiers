//! Prints of the lens of trade, with the switches of the player's game.
//! `cargo test -p bf-client --test shots_trade_lens -- --ignored`; images in
//! `target/screenshots/trade-lens/`.

#[path = "common/build_case.rs"]
mod build_case;
#[path = "common/pick_case.rs"]
mod pick_case;
#[path = "common/rules_env.rs"]
mod rules_env;
#[path = "common/shots.rs"]
mod shots;
#[path = "common/union_case.rs"]
mod union_case;

use bf_client::trade_lens::Way;
use egui_kittest::kittest::Queryable;
use pick_case::{H, game, game_mut, until};
use shots::{click_containing, click_label, harness, root, shot, write_campaign};

const THEME: &str = "trade-lens";

fn settle(h: &mut H) {
    for _ in 0..30 {
        std::thread::sleep(std::time::Duration::from_millis(25));
        h.run_steps(1);
    }
}

/// The lens from its opening to an adjustment being weighed and the table of partners.
fn walk(h: &mut H, end: &str) {
    game_mut(h).start_trade();
    let read = |h: &H| game(h).snapshot().trade_lens.is_some();
    assert!(until(h, read), "the lens did not answer");
    settle(h);
    shot(h, THEME, &format!("a-open-{end}"));
    let view = game(h).snapshot().trade_lens.unwrap();
    // The good it has the most of over what it uses.
    let most = (view.goods.iter()).max_by(|a, b| a.balance.total_cmp(&b.balance));
    let good = most.expect("the goods").good;
    let lens = game_mut(h).trade_lens().expect("the lens");
    lens.good = Some(good);
    settle(h);
    shot(h, THEME, &format!("b-good-{end}"));
    let place = view.place(good);
    let mut buyers: Vec<_> = view
        .countries
        .iter()
        .filter(|c| c.closed.is_none())
        .collect();
    buyers.sort_by(|a, b| {
        view.value(b, place, Way::Sell)
            .total_cmp(&view.value(a, place, Way::Sell))
    });
    let first = buyers.first().expect("a buyer").tag.clone();
    game_mut(h).trade_lens().unwrap().pick(&first);
    let weighed = |h: &H| {
        let v = game(h).snapshot().trade_lens;
        v.is_some_and(|v| v.ask.country.as_deref() == Some(&first))
    };
    assert!(until(h, weighed), "no offers");
    settle(h);
    let brings = egui_kittest::kittest::by().label_contains("importa hoje, de todos");
    assert!(
        h.query_all(brings).next().is_some(),
        "what it already imports of the good is not beside what it asks for"
    );
    shot(h, THEME, &format!("c-country-{end}"));
    for _ in 0..2 {
        let more = egui_kittest::kittest::by().label("+");
        let more = h.query_all(more).last().expect("the step of the tariff");
        more.scroll_to_me();
        h.run_steps(8);
        assert!(click_label(h, "+"), "the step went away");
    }
    settle(h);
    let apply = egui_kittest::kittest::by().label("Aplicar");
    assert!(h.query_all(apply).next().is_some(), "nothing to apply");
    shot(h, THEME, &format!("d-tariff-{end}"));
    game_mut(h).trade_lens().unwrap().way = Way::Buy;
    game_mut(h).trade_lens().unwrap().back();
    settle(h);
    shot(h, THEME, &format!("e-buy-{end}"));
    // By the agreements: the map, and the sheet of a country bound to the player.
    game_mut(h).trade_lens().unwrap().way = Way::Deals;
    game_mut(h).trade_lens().unwrap().good = None;
    settle(h);
    shot(h, THEME, &format!("g-deals-{end}"));
    game_mut(h).trade_lens().unwrap().pick("USA");
    settle(h);
    shot(h, THEME, &format!("h-union-{end}"));
    game_mut(h).trade_lens().unwrap().back();
    settle(h);
    assert!(click_containing(h, "Por parceiro"));
    settle(h);
    shot(h, THEME, &format!("f-table-{end}"));
}

#[test]
#[ignore = "needs a GPU (or software Vulkan) and the generated map; run with --ignored"]
fn lens_of_trade() {
    let _env = rules_env::rules_env();
    // SAFETY: the lock of `rules_env` is held to the end of the test.
    unsafe { std::env::set_var("BF_PROFILE", "play") };
    let user = std::env::temp_dir().join(format!("bf-shots-trade-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    let s = union_case::played(&root());
    for size in [
        egui::vec2(1280.0, 720.0),
        egui::vec2(1600.0, 900.0),
        egui::vec2(1920.0, 1080.0),
    ] {
        let end = size.x.to_string();
        let home = user.join(&end);
        let save = write_campaign(&home, &s, "Lente", "BRA");
        let mut h = harness(home, "pt-BR", size);
        shots::open(&mut h, save);
        let ready = |h: &H| {
            let map = &h.state().shared.map_view;
            map.as_ref().is_some_and(|v| v.camera.is_some())
        };
        assert!(until(&mut h, ready), "the campaign did not open");
        h.state_mut().shared.keys.set_hint_mode(false);
        settle(&mut h);
        walk(&mut h, &end);
    }
    let _ = std::fs::remove_dir_all(&user);
}
