//! Prints of the research screen: what a technology opens, and the way back from a unit.
//! `cargo test -p bf-client --release --test shots_research -- --ignored`; images in
//! `target/screenshots/research/`.
#[path = "common/rules_env.rs"]
mod rules_env;
#[path = "common/shots.rs"]
mod shots;

use bf_client::App;
use bf_client::app::Transition;
use bf_client::saves;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use laplace_schelling::calendar::Date;
use shots::*;

const THEME: &str = "research";

/// A campaign of `tag` run from 1925 to `until` with the shipped rules, written under `user`.
fn campaign(user: &std::path::Path, tag: &str, until: Date) -> saves::Save {
    let switches = bf_sim::data::GameData::load(&root())
        .expect("game data")
        .switches;
    write_campaign(user, &session(tag, until, switches), "Pesquisa", tag)
}

fn settle(h: &mut Harness<'_, App>) {
    for _ in 0..40 {
        std::thread::sleep(std::time::Duration::from_millis(25));
        h.run_steps(1);
    }
}

fn save_shot(h: &mut Harness<'_, App>, name: &str) {
    shot(h, THEME, name);
}

/// The way back: Britain in February 1926 searches for the armour; the tree lights the tank
/// and centres it, and its tip says what it opens (the armour), what it leads to, its gains and
/// what Britain still has to research first; then the atomic bomb, far ahead, with the
/// technologies missing on the way. Portuguese at 1600 × 900, English at 1280 × 720.
#[test]
#[ignore = "needs a GPU (or software Vulkan) and the generated map; run with --ignored"]
fn research_unlocks() {
    // The three tests of this binary run at once, and each reads `BF_RULES`.
    let _env = rules_env::rules_env();
    let user = std::env::temp_dir().join(format!("bf-shots-research-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    let save = campaign(&user.join("save"), "GBR", Date::new(1926, 2, 1));
    for (locale, size, tag, query, tank, bomb) in [
        (
            "pt-BR",
            egui::vec2(1600.0, 900.0),
            "pt",
            "blindados",
            "Carro de combate",
            "Bomba atômica",
        ),
        (
            "en",
            egui::vec2(1280.0, 720.0),
            "en-1280",
            "armour",
            "Tank",
            "Atomic bomb",
        ),
    ] {
        let mut h = harness(user.join(tag), locale, size);
        let ctx = h.ctx.clone();
        h.state_mut().apply(Transition::Game(save.clone()), &ctx);
        settle(&mut h);
        h.key_press(egui::Key::R);
        settle(&mut h);
        h.query_all(egui_kittest::kittest::by().role(egui::accesskit::Role::TextInput))
            .next()
            .expect("the search field")
            .click();
        h.run_steps(2);
        h.event(egui::Event::Text(query.into()));
        settle(&mut h);
        let at = h
            .query_all(egui_kittest::kittest::by().label(tank))
            .next()
            .expect("the tank's card")
            .rect()
            .center();
        h.hover_at(at);
        settle(&mut h);
        save_shot(&mut h, &format!("294-research-{tag}"));
        // A technology far ahead: what Britain still has to research first.
        h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
        h.event(egui::Event::Text(bomb.into()));
        settle(&mut h);
        let at = h
            .query_all(egui_kittest::kittest::by().label(bomb))
            .next()
            .expect("the bomb's card")
            .rect()
            .center();
        h.hover_at(at);
        settle(&mut h);
        save_shot(&mut h, &format!("295-research-path-{tag}"));
    }
    let _ = std::fs::remove_dir_all(&user);
}

/// The goal: Britain in February 1926 with four and ten technologies to go and with one that only a
/// nuclear programme opens in the middle of the way; the line, the way lit close and from afar, the
/// whole queue open, a step in the middle, the goal under the pointer and the way back.
#[test]
#[ignore = "needs a GPU (or software Vulkan) and the generated map; run with --ignored"]
fn research_goal() {
    // The three tests of this binary run at once, and each reads `BF_RULES`.
    let env = rules_env::rules_env();
    let user = std::env::temp_dir().join(format!("bf-shots-goal-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    let data = bf_sim::data::GameData::load(&root()).expect("game data");
    let rules = data.rules();
    let tree = rules.tree.as_ref().expect("the tree");
    // With the war on, for the nuclear programme the warning leads to.
    const RULES: &str = "forces,war";
    env.set(RULES);
    let switches = data.switches.with(RULES).expect("switches");
    let mut s = session("GBR", Date::new(1926, 2, 1), switches);
    let c = s
        .world()
        .countries
        .iter()
        .position(|(_, c)| c.tag == "GBR")
        .expect("GBR");
    let stages = s.world().research.stage[c].clone();
    let way = |t: usize| tree.way_to(&stages, t);
    let long = |n: usize| {
        (0..tree.techs.len())
            .find(|&t| {
                let way = way(t);
                way.len() == n && way.iter().all(|&t| !tree.techs[t].programme_only)
            })
            .unwrap_or_else(|| panic!("no goal {n} steps away"))
    };
    let blocked = tree.tech("thermonuclear_weapon").expect("the weapon");
    let (small, hd) = (egui::vec2(1280.0, 720.0), egui::vec2(1920.0, 1080.0));
    let least = egui::vec2(960.0, 540.0);
    for (goal, shots) in [
        (
            long(4),
            [
                (680, "pt-BR", small),
                (681, "pt-BR", hd),
                (682, "en", small),
            ],
        ),
        (
            long(10),
            [
                (683, "pt-BR", small),
                (684, "pt-BR", hd),
                (685, "en", small),
            ],
        ),
        (
            blocked,
            [
                (686, "pt-BR", small),
                (687, "pt-BR", hd),
                (688, "pt-BR", least),
            ],
        ),
        (
            blocked,
            [(689, "en", small), (690, "en", hd), (691, "en", least)],
        ),
    ] {
        let key = &tree.techs[goal].key;
        println!("goal {key}: {} on the way", way(goal).len());
        s.submit(bf_sim::game::GameCommand::SetResearch {
            tag: "GBR".into(),
            tech: Some(goal as u16),
        });
        for (n, locale, size) in shots {
            let home = user.join(n.to_string());
            let save = write_campaign(&home, &s, "Pesquisa", "GBR");
            let mut h = harness(home, locale, size);
            let tag = format!("{n}-goal-{key}-{locale}-{}", size.x);
            let i18n = bf_i18n::I18n::load(
                &root().join("assets/i18n"),
                if locale == "en" {
                    bf_i18n::Locale::En
                } else {
                    bf_i18n::Locale::PtBr
                },
            )
            .expect("texts");
            let name = |t: usize| i18n.tr(&format!("tech-{}", tree.techs[t].key));
            open(&mut h, save);
            settle(&mut h);
            h.key_press(egui::Key::R);
            settle(&mut h);
            save_shot(&mut h, &tag);
            // The sum behind the time, under the pointer.
            let line = i18n.tr_args(
                "research-queue-goal",
                &[("goal", bf_i18n::Arg::String(name(goal)))],
            );
            let at = h
                .query_all(egui_kittest::kittest::by().label_contains(&line))
                .next()
                .expect("the line of the goal")
                .rect()
                .center();
            h.hover_at(at);
            settle(&mut h);
            save_shot(&mut h, &format!("{tag}-sum"));
            h.remove_cursor();
            settle(&mut h);
            // All the way from afar.
            h.get_by_label(&i18n.tr("research-fit")).click();
            h.remove_cursor();
            settle(&mut h);
            save_shot(&mut h, &format!("{tag}-afar"));
            // The whole queue, and from it the step in the middle: the card told from the others,
            // and its tip once the pointer moves.
            let step = way(goal)[way(goal).len() / 2];
            let more = h
                .query_all(egui_kittest::kittest::by().label_contains("+"))
                .find(|n| {
                    let label = n.accesskit_node().label().unwrap_or_default();
                    let rest = label.strip_prefix('+');
                    rest.is_some_and(|r| !r.is_empty() && r.bytes().all(|b| b.is_ascii_digit()))
                })
                .map(|n| n.click());
            if more.is_some() {
                settle(&mut h);
                save_shot(&mut h, &format!("{tag}-queue"));
            }
            let label = format!(" · {}", name(step));
            let row = h
                .query_all(egui_kittest::kittest::by().label_contains(&label))
                .next_back()
                .map(|n| n.click());
            // On a line that names every step, the step itself.
            if row.is_some() {
                settle(&mut h);
                save_shot(&mut h, &format!("{tag}-brought"));
                let at = card_at(&h, &name(step));
                h.hover_at(at);
                settle(&mut h);
                save_shot(&mut h, &format!("{tag}-step"));
            }
            search_for(&mut h, &name(goal));
            save_shot(&mut h, &format!("{tag}-hover"));
            let press = |h: &mut Harness<'_, App>, at: egui::Pos2| {
                h.drag_at(at);
                h.drop_at(at);
                settle(h);
            };
            // Another goal: what it put aside stands on the line.
            if n == 680 {
                let other = name(tree.tech("guided_missile").expect("the missile"));
                let at = search_for(&mut h, &other);
                press(&mut h, at);
                save_shot(&mut h, &format!("{tag}-changed"));
            }
            if n == 686 || n == 689 {
                // Another one the programme closes: before the click, and after it.
                let other = name(tree.tech("production_reactor").expect("the reactor"));
                let at = search_for(&mut h, &other);
                save_shot(&mut h, &format!("{tag}-swap"));
                press(&mut h, at);
                save_shot(&mut h, &format!("{tag}-swapped"));
                // Let go: the way back is on the line.
                h.get_by_label(&i18n.tr("research-unset-goal")).click();
                h.remove_cursor();
                settle(&mut h);
                save_shot(&mut h, &format!("{tag}-let-go"));
                h.get_by_label(&i18n.tr("research-undo")).click();
                settle(&mut h);
            }
            // Where the warning leads.
            if goal == blocked {
                let programme = i18n.tr("research-needs-programme");
                let short = i18n.tr("research-needs-programme-short");
                h.query_all(egui_kittest::kittest::by().role(egui::accesskit::Role::Button))
                    .find(|n| {
                        let label = n.accesskit_node().label().unwrap_or_default();
                        label == programme || label == short
                    })
                    .expect("the way to the programme")
                    .click();
                settle(&mut h);
                save_shot(&mut h, &format!("{tag}-programme"));
            }
        }
    }
    let _ = std::fs::remove_dir_all(&user);
}

/// What stops the queue at once and what has no programme at all, and a goal with a long name:
/// Britain in February 1926, with the requirements of the reactor known, on its way to the rocket,
/// and in a campaign without wars.
#[test]
#[ignore = "needs a GPU (or software Vulkan) and the generated map; run with --ignored"]
fn research_stopped() {
    // The three tests of this binary run at once, and each reads `BF_RULES`.
    let env = rules_env::rules_env();
    let user = std::env::temp_dir().join(format!("bf-shots-stopped-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    let data = bf_sim::data::GameData::load(&root()).expect("game data");
    let sizes = [
        egui::vec2(960.0, 540.0),
        egui::vec2(1280.0, 720.0),
        egui::vec2(1920.0, 1080.0),
    ];
    for (n, rules, goal) in [
        (692, "forces,war", "production_reactor"),
        (693, "forces,war", "liquid_fuel_rocket"),
        (694, "", "thermonuclear_weapon"),
    ] {
        env.set(rules);
        let switches = data.switches.with(rules).expect("switches");
        let mut s = session("GBR", Date::new(1926, 2, 1), switches);
        let tree = data.rules().tree.expect("the tree");
        let t = tree.tech(goal).expect("the goal");
        if n == 692 {
            let world = s.sim.world_mut();
            let c = world
                .countries
                .iter()
                .position(|(_, c)| c.tag == "GBR")
                .expect("GBR");
            for step in tree.way_to(&world.research.stage[c], t) {
                if step != t {
                    world.research.stage[c][step] = bf_sim::research::Stage::Science;
                }
            }
        }
        s.submit(bf_sim::game::GameCommand::SetResearch {
            tag: "GBR".into(),
            tech: Some(t as u16),
        });
        for size in sizes {
            let tag = format!("{n}-{goal}-{}", size.x);
            let home = user.join(&tag);
            let save = write_campaign(&home, &s, "Pesquisa", "GBR");
            let mut h = harness(home, "pt-BR", size);
            open(&mut h, save);
            settle(&mut h);
            h.key_press(egui::Key::R);
            settle(&mut h);
            save_shot(&mut h, &tag);
        }
    }
    let _ = std::fs::remove_dir_all(&user);
}

/// A point on the name of a card: on its middle a closed one has the link to the programme.
fn card_at(h: &Harness<'_, App>, name: &str) -> egui::Pos2 {
    let card = h
        .query_all(egui_kittest::kittest::by().label(name))
        .next()
        .expect("the card")
        .rect();
    card.left_top() + card.size() * egui::vec2(0.4, 0.2)
}

/// Types `name` in the search and leaves the pointer on its card.
fn search_for(h: &mut Harness<'_, App>, name: &str) -> egui::Pos2 {
    h.query_all(egui_kittest::kittest::by().role(egui::accesskit::Role::TextInput))
        .next()
        .expect("the search field")
        .click();
    h.run_steps(2);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.event(egui::Event::Text(name.into()));
    settle(h);
    let at = card_at(h, name);
    h.hover_at(at);
    settle(h);
    at
}
