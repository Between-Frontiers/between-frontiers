//! Prints of the power lines in Government → Works (switch `power_lines`): one going up, those
//! offered, one picked and asked for; and the line going up on the map.
//! `BF_RULES=power_lines cargo test -p bf-client --release --test shots_works_lines -- --ignored`;
//! images in `target/screenshots/works-lines/`.

#[path = "common/shots.rs"]
mod shots;

use bf_client::map::lens::Lens;
use bf_client::power_view::Standing;
use bf_sim::econ::line_works::prospects;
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

#[test]
#[ignore = "needs a GPU, the generated map and BF_RULES=power_lines; run with --ignored"]
fn a_line_is_asked_for_and_goes_up() {
    let user = std::env::temp_dir().join(format!("bf-shots-works-lines-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    let data = bf_sim::data::GameData::load(&root()).expect("game data");
    assert!(data.switches.power_lines, "run with BF_RULES=power_lines");
    let mut s = session("GER", Date::new(YEAR, 1, 2), data.switches);
    let rules = data.rules();
    // The country with the most lines worth stringing.
    let found: Vec<_> = (0..s.world().econ.markets.len())
        .filter_map(|ci| {
            let p = prospects(&data.catalogue, rules.tree.as_deref(), s.world(), ci)?;
            let tag = s.world().countries.iter().nth(ci)?.1.tag.clone();
            Some((p.offers.len(), p.short.len(), p.knows, tag, p.offers))
        })
        .collect();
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
    for (locale, size) in [
        ("pt-BR", egui::vec2(1280.0, 720.0)),
        ("pt-BR", egui::vec2(1920.0, 1080.0)),
        ("en", egui::vec2(1280.0, 720.0)),
    ] {
        let pt = locale == "pt-BR";
        let (title, build, asked) = if pt {
            ("Linhas de energia", "Construir a linha", "Pedida: linha")
        } else {
            ("Power lines", "Build the line", "Asked for: line")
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
        last(&mut h, title, false);
        shot(&mut h, THEME, &name("list"));
        last(&mut h, " → ", true);
        last(&mut h, build, false);
        shot(&mut h, THEME, &name("picked"));
        last(&mut h, build, true);
        last(&mut h, asked, false);
        shot(&mut h, THEME, &name("asked"));
        // The same line on the map.
        h.key_press(egui::Key::Escape);
        settle(&mut h);
        let shared = &mut h.state_mut().shared;
        let world = shared.world.as_ref().unwrap();
        let up = |l: &&bf_client::power_view::MapLine| l.standing == Standing::GoingUp;
        let power = world.live_power.clone().expect("the lines");
        println!(
            "{} going up on the map",
            power.lines.iter().filter(up).count()
        );
        let view = shared.map_view.as_mut().unwrap();
        bf_client::screens::lens_panel::choose(view, world, Lens::Systems, YEAR);
        settle(&mut h);
        shot(&mut h, THEME, &name("map"));
    }
    let _ = std::fs::remove_dir_all(&user);
}
