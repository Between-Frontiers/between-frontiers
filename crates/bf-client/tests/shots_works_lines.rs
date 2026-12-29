//! Prints of the power lines in Government → Works (switch `power_lines`): one going up, those
//! offered, one picked and asked for; and the line going up on the map.
//! `BF_PROFILE=play cargo test -p bf-client --release --test shots_works_lines -- --ignored`;
//! images in `target/screenshots/works-lines/`.

#[path = "common/shots.rs"]
mod shots;

use bf_sim::econ::line_works::{Offer, prospects};
use bf_sim::game::GameCommand;
use egui_kittest::kittest::Queryable;
use laplace_schelling::calendar::Date;
use shots::*;

const THEME: &str = "works-lines";
const YEAR: i32 = 1934;

type Game<'a> = egui_kittest::Harness<'a, bf_client::App>;

fn settle(h: &mut Game<'_>) {
    for _ in 0..40 {
        std::thread::sleep(std::time::Duration::from_millis(25));
        h.run_steps(1);
    }
}

/// Brings to view the last element whose label has `part`, and clicks it if asked.
fn last(h: &mut Game<'_>, part: &str, click: bool) {
    let found = h.query_all_by_label_contains(part).last();
    found
        .unwrap_or_else(|| panic!("no {part:?} on the screen"))
        .scroll_to_me();
    settle(h);
    if click {
        h.query_all_by_label_contains(part).last().unwrap().click();
        settle(h);
    }
}

/// Brings to view the first element whose label has `part`.
fn first(h: &mut Game<'_>, part: &str) {
    let found = h.query_all_by_label_contains(part).next();
    found
        .unwrap_or_else(|| panic!("no {part:?} on the screen"))
        .scroll_to_me();
    settle(h);
}

/// Turns the wheel down until the last element whose label has `part` is whole in the window, as
/// who reads the page does.
fn wheel_to(h: &mut Game<'_>, part: &str) {
    let size = h.ctx.content_rect().size();
    h.hover_at((size * 0.5).to_pos2());
    for _ in 0..40 {
        let found = h.query_all_by_label_contains(part).last();
        let bottom = found
            .unwrap_or_else(|| panic!("no {part:?} on the screen"))
            .rect()
            .bottom();
        if bottom < size.y - 75.0 {
            break;
        }
        h.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, -20.0),
            modifiers: egui::Modifiers::NONE,
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
        });
        h.run_steps(8);
    }
    h.event(egui::Event::PointerGone);
    settle(h);
}

/// The pointer on the first element whose label has `part`, long enough for its tip.
fn tip(h: &mut Game<'_>, part: &str) {
    let found = h.query_all_by_label_contains(part).next();
    let at = found
        .unwrap_or_else(|| panic!("no {part:?} on the screen"))
        .rect();
    h.hover_at(at.center());
    settle(h);
}

/// The lines each country could string.
fn offered(data: &bf_sim::data::GameData, world: &bf_sim::game::GameWorld) -> Vec<Found> {
    let rules = data.rules();
    (0..world.econ.markets.len())
        .filter_map(|ci| {
            let p = prospects(&data.catalogue, rules.tree.as_deref(), world, ci)?;
            let tag = world.countries.iter().nth(ci)?.1.tag.clone();
            Some((p.offers.len(), p.short.len(), p.knows, tag, p.offers))
        })
        .collect()
}

type Found = (usize, usize, bool, String, Vec<Offer>);

/// Each line offered against the plants that would make as much there, and the smallest plant
/// that can be built.
fn weigh(data: &bf_sim::data::GameData, world: &bf_sim::game::GameWorld, found: &[Found]) {
    let cat = &data.catalogue;
    let rules = cat.power_lines.as_deref().expect("the lines are on");
    let kind = cat.building("power_plant").expect("the plant");
    let makes: Vec<f64> = (cat.buildings[kind].methods.iter())
        .map(|m| m.outputs[0].1.to_f64_lossy())
        .collect();
    println!("the plant's methods make a week, MWh: {makes:?}");
    // By country: the offers, those that cost less than the plants, and by class how many of how
    // many and the longest that does.
    let mut table = String::from(
        "| country | offers | beat the plant | by class (kV: beat/offers, km of those that do, km of those that do not) |\n|---|---|---|---|\n",
    );
    for (.., tag, offers) in found {
        let mut by: std::collections::BTreeMap<u8, [Vec<i64>; 2]> = Default::default();
        for o in offers {
            let w = &o.work;
            let state = |r: usize| world.econ.regions[r].state;
            let (from, to) = (state(o.from), state(w.to as usize));
            let km = rules.km(from, to).unwrap_or(0);
            let room =
                rules.classes[usize::from(w.class)].capacity.to_f64_lossy() * f64::from(w.circuits);
            let points = w.points.to_f64_lossy();
            let plant = o.plant.map_or(0.0, |p| p.to_f64_lossy());
            by.entry(w.class).or_default()[usize::from(points >= plant)].push(km);
            println!(
                "OFFER {tag} {from}->{to} class {} x{} {km} km: brings {:.0} takes {:.0} of {room:.0} MWh, \
                 line {points:.1} points, plants {plant:.1} points, {:.1} times, pays {:.4}, cost {:.1}",
                w.class,
                w.circuits,
                o.brings.to_f64_lossy(),
                o.takes.to_f64_lossy(),
                points / plant,
                o.pays.to_f64_lossy(),
                o.cost.to_f64_lossy() / 1e6,
            );
        }
        if offers.is_empty() {
            continue;
        }
        let span = |km: &[i64]| match (km.iter().min(), km.iter().max()) {
            (Some(a), Some(b)) => format!("{a}-{b}"),
            _ => "none".into(),
        };
        let classes: Vec<String> = (by.iter())
            .map(|(c, [beat, lose])| {
                let key = &rules.classes[usize::from(*c)].key;
                let all = beat.len() + lose.len();
                format!(
                    "{key}: {}/{all}, {} | {}",
                    beat.len(),
                    span(beat),
                    span(lose)
                )
            })
            .collect();
        let beat: usize = by.values().map(|v| v[0].len()).sum();
        let line = classes.join("; ");
        table += &format!("| {tag} | {} | {beat} | {line} |\n", offers.len());
    }
    println!("{table}");
}

#[test]
#[ignore = "needs the generated map and BF_PROFILE=play; run with --ignored"]
fn the_lines_are_weighed_against_the_plants() {
    let data = bf_sim::data::GameData::load(&root()).expect("game data");
    assert!(data.switches.power_lines, "run with BF_PROFILE=play");
    let s = session("GER", Date::new(YEAR, 1, 2), data.switches);
    weigh(&data, s.world(), &offered(&data, s.world()));
}

#[test]
#[ignore = "needs a GPU, the generated map and BF_PROFILE=play; run with --ignored"]
fn a_line_is_asked_for_and_goes_up() {
    let user = std::env::temp_dir().join(format!("bf-shots-works-lines-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    let data = bf_sim::data::GameData::load(&root()).expect("game data");
    assert!(data.switches.power_lines, "run with BF_PROFILE=play");
    let mut s = session("GER", Date::new(YEAR, 1, 2), data.switches);
    // The country with the most lines worth stringing.
    let found = offered(&data, s.world());
    for (offers, short, knows, tag, _) in &found {
        if *short > 0 {
            println!("{tag}: {offers} offers, {short} states short, knows a line: {knows}");
        }
    }
    let (_, _, _, tag, offers) = found.into_iter().max_by_key(|f| f.0).unwrap();
    let work = offers.last().expect("a line to string").work.clone();
    s.submit(GameCommand::ChoosePlayer { tag: tag.clone() });
    s.submit(GameCommand::BuildLine {
        tag: tag.clone(),
        a: work.a,
        b: work.b,
        class: work.class,
        circuits: work.circuits,
    });
    for _ in 0..24 {
        s.sim.step();
    }
    assert!(
        (s.world().power_lines.works.iter()).any(|w| (w.a, w.b) == (work.a, work.b) && w.public),
        "the line asked for goes up"
    );
    let up = &s.world().power_lines.lines;
    let more = usize::from(up.iter().any(|l| (l.a, l.b) == (work.a, work.b)));
    for (locale, size) in [
        ("pt-BR", egui::vec2(1280.0, 720.0)),
        ("pt-BR", egui::vec2(1920.0, 1080.0)),
        ("en", egui::vec2(1280.0, 720.0)),
    ] {
        let pt = locale == "pt-BR";
        let (title, build, asked) = if pt {
            ("Linhas de energia", "Construir", "pedida hoje")
        } else {
            ("Power lines", "Build the", "ordered today")
        };
        let name = |what: &str| format!("{what}-{locale}-{}", size.x);
        let home = user.join(name("home"));
        let save = write_campaign(&home, &s, "Linhas", &tag);
        let mut h = harness(home, locale, size);
        open(&mut h, save);
        settle(&mut h);
        h.key_press(egui::Key::G);
        settle(&mut h);
        h.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::B);
        settle(&mut h);
        shot(&mut h, THEME, &name("top"));
        last(&mut h, title, false);
        shot(&mut h, THEME, &name("list"));
        last(&mut h, " → ", true);
        wheel_to(&mut h, build);
        shot(&mut h, THEME, &name("picked"));
        // The heads of the columns are named by their tips.
        let heads = if pt {
            [
                ("plant", "Quanto custaria, no estado"),
                ("pays", "O que a energia entregue vale"),
            ]
        } else {
            [
                ("plant", "What the part of a steam"),
                ("pays", "What the power delivered"),
            ]
        };
        for (what, part) in heads {
            tip(&mut h, part);
            shot(&mut h, THEME, &name(&format!("tip-{what}")));
        }
        // The tip of the button and the head stay as they are; the verdict leads to the plant.
        let verdict = if pt {
            "Para a mesma entrega"
        } else {
            "For the same power"
        };
        last(&mut h, verdict, true);
        shot(&mut h, THEME, &name("plant-order"));
        // The work going up, with money paid: the tip of its button, and the first click on it.
        let (cancel, keep, fund) = if pt {
            (
                ["Cancelar a linha", "Cancelar reforço"][more],
                "Manter",
                "· do fundo",
            )
        } else {
            (
                ["Cancel the line", "Cancel the reinforcement"][more],
                "Keep",
                "· fund",
            )
        };
        first(&mut h, cancel);
        tip(&mut h, cancel);
        shot(&mut h, THEME, &name("tip-cancel"));
        (h.query_all_by_label_contains(cancel).next().unwrap()).click();
        settle(&mut h);
        shot(&mut h, THEME, &name("cancel-paid"));
        (h.query_all_by_label_contains(keep).last().unwrap()).click();
        settle(&mut h);
        if (h.query_all_by_label_contains(fund).next()).is_some() {
            first(&mut h, fund);
            tip(&mut h, fund);
            shot(&mut h, THEME, &name("tip-fund"));
        } else {
            println!("no work of the fund in {tag}");
        }
        h.event(egui::Event::PointerGone);
        settle(&mut h);
        last(&mut h, build, true);
        last(&mut h, asked, false);
        shot(&mut h, THEME, &name("asked"));
        // The same line on the map.
        let see = if pt { "Ver no mapa" } else { "See on the map" };
        let link = h.query_all_by_label_contains(see).next();
        link.expect("a way to the map").click();
        settle(&mut h);
        shot(&mut h, THEME, &name("map"));
    }
    let _ = std::fs::remove_dir_all(&user);
}

/// A country where some lines cost less than a plant: the sentence over the table leads to them.
/// In France the sentence says there is none.
#[test]
#[ignore = "needs a GPU, the generated map and BF_PROFILE=play; run with --ignored"]
fn the_sentence_over_the_offers_and_the_detail_under_them() {
    let user = std::env::temp_dir().join(format!("bf-shots-works-said-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    let data = bf_sim::data::GameData::load(&root()).expect("game data");
    assert!(data.switches.power_lines, "run with BF_PROFILE=play");
    let mut s = session("GER", Date::new(YEAR, 1, 2), data.switches);
    for tag in ["GBR", "FRA"] {
        s.submit(GameCommand::ChoosePlayer { tag: tag.into() });
        s.sim.step();
        for size in [egui::vec2(1280.0, 720.0), egui::vec2(1920.0, 1080.0)] {
            let home = user.join(format!("{tag}-{}", size.x));
            let save = write_campaign(&home, &s, "Linhas", tag);
            let mut h = harness(home, "pt-BR", size);
            open(&mut h, save);
            settle(&mut h);
            h.key_press(egui::Key::G);
            settle(&mut h);
            h.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::B);
            settle(&mut h);
            last(&mut h, "Linhas de energia", false);
            let name = |what: &str| format!("{tag}-{what}-{}", size.x);
            last(&mut h, " que uma usina no destino", false);
            shot(&mut h, THEME, &name("some-cheaper"));
            if tag == "GBR" {
                last(&mut h, " que uma usina no destino", true);
                shot(&mut h, THEME, &name("only-cheaper"));
            } else {
                // One in the middle of the table, and one whose row is then under the heads: the
                // detail says which.
                for (what, line) in [
                    ("picked-middle", "Mauritânia → Senegal"),
                    ("picked-out-of-sight", "Saboia → Provença"),
                ] {
                    last(&mut h, line, true);
                    wheel_to(&mut h, "Construir");
                    first(&mut h, &format!("{line}: "));
                    shot(&mut h, THEME, &name(what));
                }
            }
        }
    }
    let _ = std::fs::remove_dir_all(&user);
}
