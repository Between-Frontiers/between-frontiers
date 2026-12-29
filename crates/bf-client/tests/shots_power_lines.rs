//! Prints of the power lines (switch `power_lines`): the lens of the systems from afar and up
//! close; the choice of a line from node to node, its request and its cancelling, on the map and
//! in the works; and what a frame of them costs.
//! `BF_PROFILE=play cargo test -p bf-client --release --test shots_power_lines -- --ignored`;
//! images in `target/screenshots/power-lines/`.

#[path = "common/shots.rs"]
mod shots;

use bf_client::lines_view::LineOffer;
use bf_client::map::lens::Lens;
use bf_client::power_view::{PowerView, Standing};
use egui_kittest::kittest::Queryable;
use laplace_schelling::calendar::Date;
use shots::*;

const THEME: &str = "power-lines";
const YEAR: i32 = 1934;

type Game<'a> = egui_kittest::Harness<'a, bf_client::App>;

/// Which lines a scene is for.
type Is<'a> = &'a dyn Fn(&&LineOffer) -> bool;

fn settle(h: &mut Game<'_>) {
    for _ in 0..40 {
        std::thread::sleep(std::time::Duration::from_millis(25));
        h.run_steps(1);
    }
}

fn set(h: &mut Game<'_>, lens: Lens) {
    let shared = &mut h.state_mut().shared;
    if let (Some(view), Some(world)) = (&mut shared.map_view, &shared.world) {
        bf_client::screens::lens_panel::choose(view, world, lens, YEAR);
    }
}

fn look(h: &mut Game<'_>, at: egui::Pos2, zoom: f32) {
    let view = h.state_mut().shared.map_view.as_mut().unwrap();
    view.camera.as_mut().unwrap().look_at(at, zoom);
}

/// Asks the pointer to stand on a point of the map, in texels.
fn point_at(h: &mut Game<'_>, at: egui::Pos2) -> egui::Pos2 {
    let screen = h.ctx.content_rect();
    let view = h.state_mut().shared.map_view.as_ref().unwrap();
    let pos = view.camera.as_ref().unwrap().to_screen(screen, at);
    h.hover_at(pos);
    settle(h);
    pos
}

fn snapshot(h: &Game<'_>) -> bf_client::sim::Snapshot {
    match &h.state().screen {
        bf_client::screens::Screen::Game(g) => g.snapshot(),
        _ => panic!("no game on the screen"),
    }
}

fn click_at(h: &mut Game<'_>, at: egui::Pos2) {
    let pos = point_at(h, at);
    h.drag_at(pos);
    h.run_steps(1);
    h.drop_at(pos);
    settle(h);
}

fn camera(h: &mut Game<'_>) -> bf_client::map::Camera {
    let view = h.state_mut().shared.map_view.as_ref().unwrap();
    view.camera.expect("a map on the screen")
}

fn wires<'a>(h: &'a mut Game<'_>) -> &'a mut bf_client::map::power_lines::Wires {
    &mut h.state_mut().shared.map_view.as_mut().unwrap().wires
}

fn power(h: &mut Game<'_>) -> std::sync::Arc<PowerView> {
    let world = h.state_mut().shared.world.as_ref().unwrap();
    world.live_power.clone().expect("the lines")
}

fn place(h: &mut Game<'_>, s: usize) -> egui::Pos2 {
    let view = h.state_mut().shared.map_view.as_ref().unwrap();
    view.wires.place(s).expect("a node")
}

fn offers(h: &Game<'_>) -> Vec<LineOffer> {
    let works = snapshot(h).works.clone();
    (works.and_then(|w| w.lines.as_ref().map(|l| l.all.clone()))).unwrap_or_default()
}

fn ends(o: &LineOffer) -> [usize; 2] {
    [o.from, o.to].map(|s| usize::from(s) - 1)
}

/// Both ends on the screen, about 300 points apart; on the smallest, 130, in the part of it that
/// the panels leave free.
fn look_at_both(h: &mut Game<'_>, states: [usize; 2]) {
    let [a, b] = states.map(|s| place(h, s));
    let screen = h.ctx.content_rect();
    let small = screen.width() < 1200.0;
    let apart = if small { 130.0_f32 } else { 300.0 };
    let zoom = (apart / a.distance(b)).clamp(0.6, 9.0);
    let free = if small {
        egui::pos2(660.0, 310.0) - screen.center()
    } else {
        egui::Vec2::ZERO
    };
    look(h, a + (b - a) / 2.0 - free / zoom, zoom);
    settle(h);
}

/// Clicks the node of a state; where nodes crowd, the first clicks only bring the map closer.
fn choose(h: &mut Game<'_>, state: usize) {
    for _ in 0..4 {
        let before = (wires(h).from, wires(h).picked);
        let at = place(h, state);
        click_at(h, at);
        if (wires(h).from, wires(h).picked) != before {
            return;
        }
    }
    panic!("the node of state {state} takes no click");
}

/// The pointer on the first element whose label has `part`, long enough for its tip.
fn hover(h: &mut Game<'_>, part: &str) {
    let found = h.query_all_by_label_contains(part).next();
    let at = found
        .unwrap_or_else(|| panic!("no {part:?} on the screen"))
        .rect();
    h.hover_at(at.center());
    settle(h);
}

/// Clicks the first element in sight whose label has `part` (the line asked for today heads the
/// list), and takes the pointer away.
fn press(h: &mut Game<'_>, part: &str) {
    // A folder has others of the same name over and under what is in sight.
    let sight = h.ctx.content_rect().shrink2(egui::vec2(0.0, 40.0));
    // The page of a folder starts under its title: what is higher is cut off, and takes no click.
    let sight = sight.with_min_y(240.0);
    let all: Vec<_> = h.query_all_by_label_contains(part).collect();
    let seen = all.iter().find(|n| sight.contains(n.rect().center()));
    seen.or(all.first())
        .unwrap_or_else(|| panic!("no {part:?} on the screen"))
        .click();
    drop(all);
    settle(h);
    h.event(egui::Event::PointerGone);
    settle(h);
}

/// What a country has to show, as far as it has it: its systems, a shortage, a line in service
/// and one at its limit, two systems joined, an end that cannot be, and a line asked for on the
/// map, found again in the works, and given up there.
fn tour(h: &mut Game<'_>, name: &dyn Fn(&str) -> String) {
    set(h, Lens::Systems);
    settle(h);
    let view = power(h);
    let mine: Vec<usize> = (0..view.of.len()).filter(|&s| view.is_mine(s)).collect();
    // As the lens opens: on the largest system.
    shot(h, THEME, &name("systems"));
    if view.home().is_some_and(|v| v.systems > 0) {
        look(h, egui::pos2(4400.0, 1330.0), 0.3);
        settle(h);
        press(h, " sistema");
        shot(h, THEME, &name("systems-link"));
        wires(h).choose_nothing();
    }
    if let Some((head, _)) = view.shortages().find(|(s, _)| view.is_mine(*s)) {
        let at = place(h, head);
        look(h, at, 4.0);
        settle(h);
        point_at(h, at + egui::vec2(6.0, 6.0));
        shot(h, THEME, &name("short"));
    }
    for (what, standing) in [("working", Standing::Working), ("full", Standing::Full)] {
        let line = (view.lines.iter()).find(|l| l.mine && l.standing == standing);
        let Some(states) = line.map(|l| l.states) else {
            continue;
        };
        look_at_both(h, states);
        let laid = wires(h).lines().iter().find(|l| l.0.states == states);
        let Some(at) = laid.map(|l| l.1.at(0.5)) else {
            continue;
        };
        point_at(h, at);
        shot(h, THEME, &name(what));
        // From one end the other says there is a line already.
        wires(h).choose_nothing();
        let ends = match view.is_mine(states[0]) {
            true => states,
            false => [states[1], states[0]],
        };
        choose(h, ends[0]);
        let other = place(h, ends[1]);
        point_at(h, other);
        shot(h, THEME, &name(&format!("{what}-line-there")));
        choose(h, ends[1]);
        shot(h, THEME, &name(&format!("{what}-card")));
        // The ends out of the picture close it.
        look(h, other + egui::vec2(900.0, 0.0), 4.0);
        settle(h);
        assert!(!wires(h).on_line(), "the card stays without its ends");
        shot(h, THEME, &name(&format!("{what}-card-gone")));
    }
    if let Some((head, _)) = view.shortages().find(|(s, _)| view.is_mine(*s)) {
        // Too near the right edge for its words: they go to the left.
        let (at, half) = (place(h, head), h.ctx.content_rect().width() / 2.0);
        look(h, at - egui::vec2((half - 40.0) / 4.0, 0.0), 4.0);
        settle(h);
        shot(h, THEME, &name("edge"));
    }
    let all = offers(h);
    let system = |s: usize| view.of[s];
    let two = |o: &&LineOffer| {
        let [a, b] = ends(o).map(system);
        a.is_some() && b.is_some() && a != b
    };
    // Each scene of another line, as far as there are lines for that.
    let mut told = Vec::new();
    let cheaper = |o: &&LineOffer| is_cheaper(o);
    let also = |o: &&LineOffer| o.also.is_some();
    let more = |o: &&LineOffer| o.reinforces;
    let plant = |o: &&LineOffer| plant_wins(o);
    let scenes: [(&str, Is<'_>); 5] = [
        // One that costs less than its share of a plant: the whole button.
        ("cheaper", &cheaper),
        // More circuits that cost more than their share of a plant: the plain button, the link.
        ("plant-wins", &plant),
        ("also", &also),
        ("reinforcement", &more),
        ("joins-two", &two),
    ];
    for (what, is) in scenes {
        let new = |o: &&LineOffer| is(o) && !told.contains(&o.border);
        let Some(o) = all.iter().find(new).or_else(|| all.iter().find(is)) else {
            println!("no line for {what}");
            continue;
        };
        told.push(o.border);
        look_at_both(h, ends(o));
        wires(h).choose_nothing();
        choose(h, ends(o)[0]);
        choose(h, ends(o)[1]);
        shot(h, THEME, &name(what));
    }
    // A new line, for its own words, and none of those above.
    let plain = |o: &&LineOffer| !o.reinforces && !told.contains(&o.border);
    let new = all.iter().find(plain);
    let new = new.or_else(|| all.iter().find(|o| !o.reinforces));
    let Some(o) = new.or(all.first()) else { return };
    let [from, to] = ends(o);
    let (build, cancel) = if o.reinforces {
        ("Construir reforço", "Cancelar reforço")
    } else {
        ("Construir a linha", "Cancelar a linha")
    };
    look_at_both(h, [from, to]);
    wires(h).choose_nothing();
    // The pointer on the node before the click, and the map as still after it.
    let node = place(h, from);
    point_at(h, node);
    shot(h, THEME, &name("before-from"));
    let still = camera(h);
    choose(h, from);
    assert_eq!(camera(h), still, "the first click moves nothing");
    shot(h, THEME, &name("from"));
    // From close by the others are out of the picture, and the card leads to them.
    look(h, node, 9.0);
    settle(h);
    if h.query_all_by_label_contains("fora do quadro")
        .next()
        .is_some()
    {
        shot(h, THEME, &name("outside"));
        press(h, "fora do quadro");
        shot(h, THEME, &name("outside-shown"));
    }
    look_at_both(h, [from, to]);
    // The nearest of the country that is no end for it.
    let start = place(h, from);
    let valid = wires(h).valid.clone();
    let bad = (mine.iter().copied())
        .filter(|s| *s != from && !valid.contains(s))
        .min_by(|a, b| {
            let d = |h: &mut Game<'_>, s: usize| place(h, s).distance(start);
            d(h, *a).total_cmp(&d(h, *b))
        });
    if let Some(bad) = bad {
        look_at_both(h, [from, bad]);
        choose(h, bad);
        shot(h, THEME, &name("cannot"));
        wires(h).choose_nothing();
        look_at_both(h, [from, to]);
        choose(h, from);
    }
    choose(h, to);
    shot(h, THEME, &name("preview"));
    hover(h, build);
    shot(h, THEME, &name("preview-build-tip"));
    // The same line in the works, on the same day: the same figures.
    press(h, "Abrir em Obras");
    shot(h, THEME, &name("same-list"));
    press(h, "Ver no mapa");
    press(h, build);
    shot(h, THEME, &name("asked-map"));
    press(h, cancel);
    shot(h, THEME, &name("cancel-map"));
    press(h, "Manter");
    press(h, "Abrir em Obras");
    assert!(
        h.query_all_by_label_contains("pedida hoje")
            .next()
            .is_some()
    );
    shot(h, THEME, &name("asked-list"));
    press(h, "Ver no mapa");
    shot(h, THEME, &name("back-map"));
    press(h, "Abrir em Obras");
    shot(h, THEME, &name("back-list"));
    press(h, cancel);
    shot(h, THEME, &name("cancel-list"));
    press(h, "Confirmar o cancelamento");
    assert!(
        h.query_all_by_label_contains("pedida hoje")
            .next()
            .is_none()
    );
    shot(h, THEME, &name("cancelled-list"));
    // From the verdict against a line to the order of the plant.
    let plant = |o: &&LineOffer| o.over_plant().is_some_and(|x| x > 1.05);
    if let Some(o) = all.iter().find(plant) {
        h.key_press(egui::Key::Escape);
        settle(h);
        look_at_both(h, ends(o));
        wires(h).choose_nothing();
        choose(h, ends(o)[0]);
        choose(h, ends(o)[1]);
        press(h, "Para a mesma entrega");
        shot(h, THEME, &name("plant-order"));
    }
}

/// A country, its systems, its states short of power and its lines that would join two systems,
/// add to one that is there, do so for more than a plant costs, and cost less than a plant.
struct Shows {
    tag: String,
    systems: usize,
    short: usize,
    two: usize,
    more: usize,
    plant: usize,
    cheaper: usize,
}

/// More circuits that cost more than their share of a plant.
fn plant_wins(o: &LineOffer) -> bool {
    o.reinforces && o.over_plant().is_some_and(|x| x > 1.0)
}

/// A line that costs less than its share of a plant.
fn is_cheaper(o: &LineOffer) -> bool {
    o.over_plant().is_some_and(|x| x < 1.0)
}

/// The countries to tour: the one with the most systems, one short of power at home, and the ones
/// with the most lines of each kind.
fn to_tour(data: &bf_sim::data::GameData, s: &bf_sim::game::Session) -> Vec<String> {
    let (cat, world) = (&data.catalogue, s.world());
    let rules = data.rules();
    let found: Vec<Shows> = (world.countries.iter().enumerate())
        .filter_map(|(ci, (_, c))| {
            let view = bf_client::power_view::read(world, cat, s.clock().date, Some(ci))?;
            let home = view.home()?;
            let lines = bf_client::lines_view::read(world, ci, cat, rules.tree.as_deref(), 1.0)?;
            let two = |o: &&LineOffer| {
                let [a, b] = ends(o).map(|s| view.of[s]);
                a.is_some() && b.is_some() && a != b
            };
            let two = lines.all.iter().filter(two).count();
            let count =
                |is: &dyn Fn(&LineOffer) -> bool| lines.all.iter().filter(|o| is(o)).count();
            let more = count(&|o| o.reinforces);
            let (plant, cheaper) = (count(&plant_wins), count(&is_cheaper));
            if home.systems + home.short + two > 0 {
                println!(
                    "{}: {home:?}, {} offers: {two} would join two systems, {more} add to a line \
                     ({plant} dearer than the plant), {cheaper} cheaper than the plant",
                    c.tag,
                    lines.all.len()
                );
            }
            Some(Shows {
                tag: c.tag.clone(),
                systems: home.systems,
                short: home.short,
                two,
                more,
                plant,
                cheaper,
            })
        })
        .collect();
    let most = |of: &dyn Fn(&Shows) -> usize| {
        let best = found.iter().max_by_key(|f| of(f))?;
        (of(best) > 0).then(|| best.tag.clone())
    };
    let mut tags: Vec<String> = [
        most(&|f| f.systems),
        most(&|f| f.short.min(5) * (f.systems + 1)),
        most(&|f| f.two),
        most(&|f| f.more),
        most(&|f| f.plant),
        most(&|f| f.cheaper),
    ]
    .into_iter()
    .flatten()
    .collect();
    // And one of the west, with small states.
    tags.push("FRA".into());
    tags.sort();
    tags.dedup();
    tags
}

/// A staged world of 1934: Germany with one line cut by the border, one going up over a state
/// without a line, one asked for on the map; the tips.
#[test]
#[ignore = "needs a GPU, the generated map and BF_PROFILE=play; run with --ignored"]
fn the_marks_and_the_choice_on_the_map() {
    use bf_sim::econ::power_lines::{Line, LineWork};
    use laplace_schelling::Fixed;
    let user = std::env::temp_dir().join(format!("bf-shots-power-stage-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    let data = bf_sim::data::GameData::load(&root()).expect("game data");
    assert!(data.switches.power_lines, "run with BF_PROFILE=play");
    let mut s = session("GER", Date::new(YEAR, 1, 2), data.switches);
    let w = s.sim.world_mut();
    let ger = (w.countries.iter())
        .position(|(_, c)| c.tag == "GER")
        .unwrap() as u16;
    let regions = &w.econ.regions;
    let of_state: std::collections::BTreeMap<u16, u32> = (regions.iter().enumerate())
        .map(|(i, r)| (r.state, i as u32))
        .collect();
    let near = |home: bool| -> Vec<(u32, u32)> {
        (regions.iter().enumerate())
            .filter(|(_, r)| r.market == ger)
            .flat_map(|(i, r)| {
                let beside = data.border_rules.neighbours.get(&r.state);
                (beside.into_iter().flatten())
                    .filter_map(|n| of_state.get(n))
                    .map(move |&n| (i as u32, n))
            })
            .filter(|&(_, n)| (regions[n as usize].market == ger) == home)
            .filter(|&(i, n)| !home || i < n)
            .collect()
    };
    let (home, abroad) = (near(true), near(false));
    let state = &mut w.power_lines;
    // As much work as a line of the world takes: the money paid is then of its size.
    let points = (state.works.iter().map(|w| w.points)).max();
    let points = points.unwrap_or(Fixed::from_int(20_000));
    println!("the staged line takes {points:?} points");
    // The line over the border, and all of one state's lines gone: another goes up to it.
    let (a, b) = abroad[abroad.len() / 2];
    let cut = (a.min(b), a.max(b));
    let (from, to) = *(home.iter().find(|p| p.0 != a && p.1 != a)).expect("two states");
    state
        .lines
        .retain(|l| ![l.a, l.b].contains(&to) && (l.a, l.b) != cut);
    state.works.retain(|w| ![w.a, w.b].contains(&to));
    let line = Line {
        a: cut.0,
        b: cut.1,
        class: 0,
        circuits: 1,
        flow: Fixed::ZERO,
    };
    state.lines.push(line);
    state.lines.sort_by_key(|l| (l.a, l.b));
    state.works.push(LineWork {
        a: from,
        b: to,
        class: 0,
        circuits: 2,
        to,
        load: Fixed::from_int(2000),
        public: true,
        points,
        left: points * Fixed::from_ratio(6, 10),
    });
    // A state on its own right under the limit of a shortage.
    let g = data.catalogue.good("electricity").unwrap();
    let li = bf_sim::econ::local::local_index(&data.catalogue, g).unwrap();
    let joined = |i: u32| {
        (state.lines.iter()).any(|l| [l.a, l.b].contains(&i))
            || state.works.iter().any(|w| [w.a, w.b].contains(&i))
    };
    let edge = (0..w.econ.regions.len())
        .find(|&i| {
            let r = &w.econ.regions[i];
            r.market == ger
                && !joined(i as u32)
                && r.local
                    .get(li)
                    .is_some_and(|l| l.demand > Fixed::from_int(1000))
        })
        .expect("a state without a line");
    w.econ.regions[edge].local[li].buy = Fixed::from_ratio(8975, 10_000);
    let state = |r: u32| usize::from(regions_state(&s, r)) - 1;
    let edge = state(edge as u32);
    let (cut, up) = ([state(cut.0), state(cut.1)], [state(from), state(to)]);
    for (locale, size) in [
        ("pt-BR", egui::vec2(1280.0, 720.0)),
        ("pt-BR", egui::vec2(1920.0, 1080.0)),
        ("en", egui::vec2(1280.0, 720.0)),
        ("en", egui::vec2(960.0, 540.0)),
        ("pt-BR", egui::vec2(960.0, 540.0)),
    ] {
        let home = user.join(format!("{locale}-{}", size.x));
        let save = write_campaign(&home, &s, "Linhas", "GER");
        let mut h = harness(home, locale, size);
        open(&mut h, save);
        settle(&mut h);
        set(&mut h, Lens::Systems);
        settle(&mut h);
        let name = |what: &str| format!("{what}-{locale}-{}", size.x);
        // It has a decimal, and never reads as the limit.
        let at = place(&mut h, edge);
        look(&mut h, at, 4.0);
        settle(&mut h);
        shot(&mut h, THEME, &name("threshold"));
        point_at(&mut h, at + egui::vec2(5.0, 5.0));
        shot(&mut h, THEME, &name("threshold-tip"));
        for (what, states) in [("cut", cut), ("going-up", up)] {
            let [a, b] = states.map(|s| place(&mut h, s));
            let middle = a + (b - a) / 2.0;
            look(&mut h, middle, (320.0_f32 / a.distance(b)).clamp(2.4, 9.0));
            settle(&mut h);
            let view = h.state_mut().shared.map_view.as_ref().unwrap();
            let on = |l: &&(bf_client::power_view::MapLine, bf_client::map::rails::Way)| {
                l.0.states == states || l.0.states == [states[1], states[0]]
            };
            let at = view
                .wires
                .lines()
                .iter()
                .find(on)
                .expect("the staged line")
                .1
                .at(0.35);
            point_at(&mut h, at);
            shot(&mut h, THEME, &name(&format!("tip-line-{what}")));
            click_at(&mut h, at);
            shot(&mut h, THEME, &name(&format!("card-{what}")));
        }
        // The card of the line going up is there still, with money paid.
        let (cancel, keep) = match locale {
            "en" => ("Cancel the line", "Keep"),
            _ => ("Cancelar a linha", "Manter"),
        };
        press(&mut h, cancel);
        shot(&mut h, THEME, &name("cancel-paid"));
        press(&mut h, keep);
        // The state's own tip, away from its node.
        let at = place(&mut h, up[0]);
        point_at(&mut h, at + egui::vec2(5.0, 5.0));
        shot(&mut h, THEME, &name("tip-state"));
        // A line looked at from node to node: one that joins what is apart, if there is any,
        // tells the most.
        let offers = offers(&h);
        println!("{} lines could be asked for", offers.len());
        // One into the state the staged work goes to.
        if let Some(o) = offers.iter().find(|o| o.also.is_some()) {
            look_at_both(&mut h, ends(o));
            wires(&mut h).choose_nothing();
            choose(&mut h, ends(o)[0]);
            choose(&mut h, ends(o)[1]);
            shot(&mut h, THEME, &name("also"));
        } else {
            println!("no offer into a state another work goes to");
        }
        let view = power(&mut h);
        let apart = |s: [usize; 2]| view.of[s[0]] != view.of[s[1]] || view.of[s[0]].is_none();
        if let Some(states) = (offers.iter()).max_by_key(|o| apart(ends(o))).map(ends) {
            look_at_both(&mut h, states);
            wires(&mut h).choose_nothing();
            choose(&mut h, states[0]);
            shot(&mut h, THEME, &name("from"));
            choose(&mut h, states[1]);
            shot(&mut h, THEME, &name("preview"));
            hover(
                &mut h,
                if locale == "en" {
                    "Delivers"
                } else {
                    "Entrega"
                },
            );
            shot(&mut h, THEME, &name("preview-tip"));
        }
    }
    let _ = std::fs::remove_dir_all(&user);
}

fn regions_state(s: &bf_sim::game::Session, region: u32) -> u16 {
    s.world().econ.regions[region as usize].state
}

/// With the rule off the lens is not in the list, and a map that comes with it leaves it.
#[test]
#[ignore = "needs a GPU and the generated map; run with --ignored"]
fn the_lens_with_the_rule_off() {
    let user = std::env::temp_dir().join(format!("bf-shots-power-off-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    let mut switches = (bf_sim::data::GameData::load(&root()).expect("game data")).switches;
    if switches.power_lines {
        println!("run without BF_PROFILE for this print");
        return;
    }
    switches.power_lines = false;
    let s = session("GER", Date::new(1925, 1, 9), switches);
    let save = write_campaign(&user, &s, "Linhas", "GER");
    let mut h = harness(user.clone(), "pt-BR", egui::vec2(1280.0, 720.0));
    open(&mut h, save);
    settle(&mut h);
    set(&mut h, Lens::Systems);
    look(&mut h, egui::pos2(4400.0, 1330.0), 3.0);
    settle(&mut h);
    let lens = h.state_mut().shared.map_view.as_ref().unwrap().lens;
    assert_eq!(lens, Lens::Political);
    h.state_mut().shared.hud.layout.map_modes_open = true;
    settle(&mut h);
    assert!(h.query_by_label_contains("Sistemas elétricos").is_none());
    set(&mut h, Lens::Local(0));
    settle(&mut h);
    shot(&mut h, THEME, "off-1280");
    let _ = std::fs::remove_dir_all(&user);
}

/// Germany in January 1934, by when many countries have lines.
#[test]
#[ignore = "needs a GPU, the generated map and BF_PROFILE=play; run with --ignored"]
fn the_lines_and_their_systems() {
    let user = std::env::temp_dir().join(format!("bf-shots-power-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    let data = bf_sim::data::GameData::load(&root()).expect("game data");
    let switches = data.switches;
    assert!(switches.power_lines, "run with BF_PROFILE=play");
    let mut s = session("GER", Date::new(YEAR, 1, 2), switches);
    for size in [egui::vec2(1280.0, 720.0), egui::vec2(1920.0, 1080.0)] {
        let save = write_campaign(&user, &s, "Linhas", "GER");
        let mut h = harness(user.clone(), "pt-BR", size);
        open(&mut h, save);
        settle(&mut h);
        let world = h.state_mut().shared.world.as_ref().unwrap();
        let view = world.live_power.clone().expect("the lines");
        let many = |s: Standing| view.lines.iter().filter(|l| l.standing == s).count();
        println!(
            "{} systems, largest {:?} states; {} working, {} full, {} cut, {} going up; {:?}",
            view.systems.len(),
            view.systems.iter().map(|s| s.states.len()).max(),
            many(Standing::Working),
            many(Standing::Full),
            many(Standing::Parted) + many(Standing::Fought),
            many(Standing::GoingUp),
            view.home(),
        );
        assert!(!view.lines.is_empty());
        let open = |h: &mut Game<'_>, on| h.state_mut().shared.hud.layout.map_modes_open = on;
        // Middle of the map in texels, and pixels per texel.
        for (what, lens, legend, at, zoom) in [
            ("folded-europe", Lens::Systems, false, (4400.0, 1330.0), 0.9),
            ("folded-world", Lens::Systems, false, (4550.0, 1900.0), 0.17),
            ("world", Lens::Systems, true, (4550.0, 1900.0), 0.17),
            ("europe", Lens::Systems, true, (4400.0, 1330.0), 0.9),
            ("germany", Lens::Systems, false, (4400.0, 1330.0), 3.0),
            ("close", Lens::Systems, false, (4379.0, 1320.0), 9.0),
            (
                "close-political",
                Lens::Political,
                false,
                (4400.0, 1330.0),
                9.0,
            ),
            ("america", Lens::Systems, false, (2300.0, 1600.0), 1.2),
        ] {
            open(&mut h, legend);
            set(&mut h, lens);
            // The lens frames the largest system as it opens; the camera goes where asked after it.
            settle(&mut h);
            look(&mut h, egui::pos2(at.0, at.1), zoom);
            settle(&mut h);
            shot(&mut h, THEME, &format!("{what}-{}", size.x));
        }
        // The lens as it is chosen, with its panel open: what it frames is clear of the panel.
        open(&mut h, true);
        set(&mut h, Lens::Political);
        settle(&mut h);
        set(&mut h, Lens::Systems);
        settle(&mut h);
        shot(&mut h, THEME, &format!("chosen-{}", size.x));
        // The states without a line, outlined by the figure that counts them, before and after.
        open(&mut h, false);
        set(&mut h, Lens::Systems);
        settle(&mut h);
        shot(&mut h, THEME, &format!("alone-before-{}", size.x));
        press(&mut h, " ligados");
        shot(&mut h, THEME, &format!("alone-{}", size.x));
        // The same picture without the outlines.
        wires(&mut h).choose_nothing();
        settle(&mut h);
        shot(&mut h, THEME, &format!("alone-same-view-{}", size.x));
        // A click where two nodes are one target only brings the map closer.
        wires(&mut h).choose_nothing();
        let mine: Vec<egui::Pos2> = (0..view.of.len())
            .filter(|&s| view.is_mine(s))
            .map(|s| place(&mut h, s))
            .collect();
        let pairs = (mine.iter().enumerate())
            .flat_map(|(i, a)| mine[i + 1..].iter().map(move |b| (*a, *b)));
        let (a, b) = (pairs.min_by(|x, y| x.0.distance(x.1).total_cmp(&y.0.distance(y.1))))
            .expect("two states");
        look(&mut h, a, (16.0 / a.distance(b)).max(0.6));
        settle(&mut h);
        point_at(&mut h, a);
        shot(&mut h, THEME, &format!("crowded-{}", size.x));
        click_at(&mut h, a);
        assert!(!wires(&mut h).on_line(), "the first click chooses nothing");
        shot(&mut h, THEME, &format!("crowded-closer-{}", size.x));
    }
    for tag in to_tour(&data, &s) {
        s.submit(bf_sim::game::GameCommand::ChoosePlayer { tag: tag.clone() });
        s.sim.step();
        for size in [egui::vec2(1280.0, 720.0), egui::vec2(1920.0, 1080.0)] {
            let home = user.join(format!("{tag}-{}", size.x));
            let save = write_campaign(&home, &s, "Linhas", &tag);
            let mut h = harness(home, "pt-BR", size);
            open(&mut h, save);
            settle(&mut h);
            tour(&mut h, &|what| format!("{tag}-{what}-{}", size.x));
        }
    }
    let _ = std::fs::remove_dir_all(&user);
}

/// What the lens costs a frame, with and without the lines in turns, the camera moving. The
/// campaign is kept in `BF_COST_HOME`, so that two builds can draw the same one; `BF_COST_WIDTH`
/// (1280 or 1920) keeps to one window, for short runs of the two builds in turns. The figure is
/// the tenth fastest of a hundred frames: what else the machine does only adds time. The time of
/// this thread alone stands beside it.
#[test]
#[ignore = "needs a GPU, the generated map and BF_PROFILE=play; run with --ignored"]
fn the_cost_of_the_lens() {
    let Some(user) = std::env::var_os("BF_COST_HOME").map(std::path::PathBuf::from) else {
        println!("run with BF_COST_HOME, the folder of the campaign");
        return;
    };
    let width = std::env::var("BF_COST_WIDTH").ok();
    let kept = || {
        bf_client::saves::list(&user.join("saves"))
            .into_iter()
            .next()
    };
    if kept().is_none() {
        let data = bf_sim::data::GameData::load(&root()).expect("game data");
        assert!(data.switches.power_lines, "run with BF_PROFILE=play");
        let s = session("GER", Date::new(YEAR, 1, 2), data.switches);
        write_campaign(&user, &s, "Linhas", "GER");
    }
    let tenth = |mut t: Vec<f64>| {
        t.sort_by(f64::total_cmp);
        t[t.len() / 10]
    };
    for size in [egui::vec2(1280.0, 720.0), egui::vec2(1920.0, 1080.0)] {
        if width.as_ref().is_some_and(|w| *w != size.x.to_string()) {
            continue;
        }
        let mut h = harness(user.clone(), "pt-BR", size);
        open(&mut h, kept().expect("the campaign"));
        settle(&mut h);
        h.state_mut().shared.hud.layout.map_modes_open = false;
        for (what, lens, zoom) in [
            ("systems", Lens::Systems, 0.17),
            ("systems", Lens::Systems, 0.9),
            ("systems", Lens::Systems, 6.0),
            ("political", Lens::Political, 6.0),
        ] {
            set(&mut h, lens);
            let mut times = [Vec::new(), Vec::new()];
            let mut thread = [Vec::new(), Vec::new()];
            for round in 0..42 {
                let hidden = round % 2;
                (h.state_mut().shared.map_view.as_mut().unwrap().wires).hidden = hidden == 1;
                for frame in 0..7 {
                    let at = egui::pos2(4400.0 + frame as f32 * 2.0 / zoom, 1330.0);
                    look(&mut h, at, zoom);
                    let (t, own) = (std::time::Instant::now(), thread_ms());
                    h.run_steps(1);
                    h.render().expect("render");
                    // The first rounds only warm up.
                    if round > 1 && frame >= 2 {
                        times[hidden].push(t.elapsed().as_secs_f64() * 1e3);
                        thread[hidden].push(thread_ms() - own);
                    }
                }
            }
            let [with, without] = times.map(tenth);
            let [own, own_without] = thread.map(tenth);
            println!(
                "{} {what} zoom {zoom}: {with:.3} ms, {without:.3} without, {:+.3}; \
                 thread {own:.3} ms, {own_without:.3} without, {:+.3}",
                size.x,
                with - without,
                own - own_without
            );
        }
    }
}

/// The processor's time this thread has had, ms.
#[cfg(target_os = "linux")]
fn thread_ms() -> f64 {
    let mut t = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: `t` is a valid place for the time asked for.
    let got = unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &raw mut t) };
    assert_eq!(got, 0, "the clock of the thread");
    t.tv_sec as f64 * 1e3 + t.tv_nsec as f64 / 1e6
}

#[cfg(not(target_os = "linux"))]
fn thread_ms() -> f64 {
    f64::NAN
}
