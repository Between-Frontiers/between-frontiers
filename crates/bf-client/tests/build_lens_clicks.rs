//! The lens of works on the map of a campaign: a click on a state puts a work in the queue, a
//! short right click takes it out, and a state that refuses the building gets nothing. In the queue,
//! the works of a building in many states move together and are taken out state by state.

#[path = "common/build_case.rs"]
mod build_case;
mod common;
#[path = "common/pick_case.rs"]
mod pick_case;

use bf_client::build_balance::When;
use bf_sim::data::GameData;
use build_case::*;
use common::layout::{app, root};
use egui::PointerButton;
use egui_kittest::kittest::{NodeT, Queryable, by};
use pick_case::*;

/// Brings `texel` where the lens leaves the map open: under the country's bar and over its strip.
fn bring_open(h: &mut H, texel: egui::Pos2) -> egui::Pos2 {
    let r = h.ctx.content_rect();
    let spot = egui::pos2(r.center().x, r.top() + r.height() * 0.34);
    bring_to(h, texel, spot)
}

fn click_open(h: &mut H, texel: egui::Pos2, with: PointerButton) {
    let at = bring_open(h, texel);
    click_at(h, at, with);
}

#[test]
fn a_click_adds_a_work_and_a_right_click_takes_it_out() {
    GameData::open_with_profile("play");
    let s = played(&root(), "BRA", 0);
    let user = std::env::temp_dir().join(format!("bf-build-clicks-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    let mut h = app(user.clone(), "pt-BR", egui::vec2(1600.0, 900.0));
    open(&mut h, &user, &s, "BRA");
    let view = choose(&mut h, None);
    let kind = split_kind(&mut h, &view);
    let view = choose(&mut h, Some(kind));
    let (takes, refuses) = (states(&view, true)[0], states(&view, false)[0]);
    let before = queued(&h);

    let at = inside(&h, takes);
    click_open(&mut h, at, PointerButton::Primary);
    assert!(until(&mut h, |h| queued(h) == before + 1), "no work put in");
    let place = |h: &H| lens(h).and_then(|v| Some(v.place(takes)?.queued));
    assert!(
        until(&mut h, |h| place(h) > Some(0)),
        "the map did not follow"
    );

    click_open(&mut h, at, PointerButton::Secondary);
    assert!(until(&mut h, |h| queued(h) == before), "not taken out");
    assert!(game(&h).build_lens().is_some(), "the lens closed");

    let at = inside(&h, refuses);
    click_open(&mut h, at, PointerButton::Primary);
    for _ in 0..40 {
        std::thread::sleep(std::time::Duration::from_millis(25));
        h.run_steps(1);
    }
    assert_eq!(queued(&h), before, "a state that refuses took a work");
    let _ = std::fs::remove_dir_all(&user);
}

/// Clicks what is labelled `label`, or what `label` begins where `begins`, once it shows.
fn tap(h: &mut H, label: &str, begins: bool) {
    let at = |h: &H| {
        (h.query_all(by().label_contains(label))).position(|n| {
            (n.accesskit_node().label())
                .is_some_and(|l| l == label || begins && l.starts_with(label))
        })
    };
    assert!(until(h, |h| at(h).is_some()), "no \"{label}\"");
    let nth = at(h).unwrap();
    h.query_all(by().label_contains(label))
        .nth(nth)
        .unwrap()
        .click();
    h.run_steps(4);
}

/// Time for an order that should not have been given to reach the queue.
fn wait(h: &mut H) {
    for _ in 0..40 {
        std::thread::sleep(std::time::Duration::from_millis(25));
        h.run_steps(1);
    }
}

#[test]
fn works_in_many_states_move_together_and_leave_state_by_state() {
    GameData::open_with_profile("play");
    let s = grouped(&root(), "BRA");
    let user = std::env::temp_dir().join(format!("bf-build-group-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    let mut h = app(user.clone(), "pt-BR", egui::vec2(1600.0, 900.0));
    open(&mut h, &user, &s, "BRA");
    choose(&mut h, None);
    assert!(until(&mut h, |h| queued(h) == 4), "not the four works");
    let was = paid_works(&h);
    let [a, b, c, other] = was[..] else {
        panic!("not the four works: {was:?}");
    };
    assert!(a.1 > 0.0 && a.1 < 1.0, "the first is not paid in part");
    assert_eq!((b.1, c.1), (0.0, 0.0));
    assert!(a.0.kind == b.0.kind && b.0.kind == c.0.kind && c.0.kind != other.0.kind);
    // The state of each of the first two, as its row in the group begins.
    let names: Vec<String> = {
        let works = game(&h).snapshot().works.expect("the works");
        let shared = &h.state().shared;
        let world = shared.world.as_ref().unwrap();
        (works.rows[..2].iter())
            .map(|r| {
                let def = &world.states[usize::from(r.state) - 1].def;
                format!("{} · ×1", bf_client::text::state_name(&shared.i18n, def))
            })
            .collect()
    };

    // The group goes down one place: its three works, in their order, what was paid with them.
    press(&mut h, "3 estados · ×3");
    tap(&mut h, "Descer", false);
    let now = [other, a, b, c];
    assert!(until(&mut h, |h| paid_works(h)[0] == other), "not moved");
    assert_eq!(paid_works(&h), now);

    // One state taken out leaves the others as they were, and the group has no such button.
    press(&mut h, "3 estados · ×3");
    let out = |h: &H| h.query_all(by().label("Retirar")).count();
    assert_eq!(out(&h), 0, "the whole group can be taken out at once");
    tap(&mut h, &names[1], true);
    tap(&mut h, "Retirar", false);
    assert!(until(&mut h, |h| queued(h) == 3), "not taken out");
    assert_eq!(paid_works(&h), [other, a, c]);

    // The one paid in part asks first.
    tap(&mut h, &names[0], true);
    tap(&mut h, "Retirar", false);
    wait(&mut h);
    assert_eq!(paid_works(&h), [other, a, c], "taken out without asking");
    assert!(has(&h, "O que foi pago se perde"), "nothing was asked");
    tap(&mut h, "Retirar mesmo", false);
    assert!(until(&mut h, |h| queued(h) == 2), "not taken out");
    assert_eq!(paid_works(&h), [other, c]);
    let _ = std::fs::remove_dir_all(&user);
}

/// The texts on the screen, in the order they are painted.
fn all_texts(h: &H) -> Vec<&egui::epaint::TextShape> {
    fn texts<'a>(shape: &'a egui::Shape, out: &mut Vec<&'a egui::epaint::TextShape>) {
        match shape {
            egui::Shape::Text(t) => out.push(t),
            egui::Shape::Vec(v) => v.iter().for_each(|s| texts(s, out)),
            _ => {}
        }
    }
    let mut all = Vec::new();
    for s in &h.output().shapes {
        texts(&s.shape, &mut all);
    }
    all
}

/// The order in which the texts are painted: the leaves of the calendar on the table, which lie
/// turned, and the heads of the lens's list.
fn painted(h: &H) -> (Vec<usize>, Vec<usize>) {
    let all = all_texts(h);
    let at = |ok: &dyn Fn(&egui::epaint::TextShape) -> bool| {
        (all.iter().enumerate())
            .filter(|(_, t)| ok(t))
            .map(|(i, _)| i)
            .collect()
    };
    (
        at(&|t| t.angle != 0.0 && t.galley.text() == "1925"),
        at(&|t| t.galley.text().contains("custo de uma obra")),
    )
}

/// With the map far away the table shows, and what lies on it stays under the lens's panels.
#[test]
fn the_panels_lie_over_the_table() {
    use bf_client::map::table::{Object, place};
    GameData::open_with_profile("play");
    let s = played(&root(), "BRA", 0);
    let user = std::env::temp_dir().join(format!("bf-build-table-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    let mut h = app(user.clone(), "pt-BR", egui::vec2(1600.0, 900.0));
    open(&mut h, &user, &s, "BRA");
    choose(&mut h, None);
    // The calendar in the middle, in sight: what counts is what is painted after what.
    for _ in 0..3 {
        let screen = h.ctx.content_rect();
        let shared = &h.state().shared;
        let camera = shared.map_view.as_ref().unwrap().camera.unwrap();
        let map = shared.map.as_ref().unwrap();
        let at = place(&camera, screen, map, 1925, Object::Calendar).expect("a calendar");
        let texel = camera.center + (at - screen.center()) / camera.zoom;
        let view = h.state_mut().shared.map_view.as_mut().unwrap();
        view.camera.as_mut().unwrap().look_at(texel, 0.5);
        h.run_steps(2);
    }
    let (table, panel) = painted(&h);
    assert!(!table.is_empty(), "the calendar is not in sight");
    assert!(!panel.is_empty(), "the list of the lens is not in sight");
    assert!(
        table.iter().max() < panel.iter().min(),
        "the table is painted over the lens: {table:?}, {panel:?}"
    );
    let _ = std::fs::remove_dir_all(&user);
}

/// The building that makes transport where there is a coast: the lens says what it makes, counts
/// the works each state lacks, and on a state it cannot serve offers what can.
#[test]
fn a_port_says_what_it_makes_and_what_serves_where_it_does_not_fit() {
    GameData::open_with_profile("play");
    let s = played(&root(), "BRA", 0);
    let user = std::env::temp_dir().join(format!("bf-build-port-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    let mut h = app(user.clone(), "pt-BR", egui::vec2(1600.0, 900.0));
    open(&mut h, &user, &s, "BRA");
    let view = choose(&mut h, None);
    let port = (view.kinds.iter().find(|k| k.building == "port")).expect("a port");
    assert_eq!(port.good.as_deref(), Some("transportation"));
    let (lacking, fits) = port.states_short.expect("transport stays in its state");
    let port = port.kind;
    let view = choose(&mut h, Some(port));
    let short: Vec<_> = (view.places.iter())
        .filter_map(|p| Some((p, p.short.as_ref()?)))
        .filter(|(_, l)| l.good == "transportation" && l.when == When::Today)
        .collect();
    // The list and the map count the same states.
    assert_eq!(short.len(), lacking);
    let open = short.iter().filter(|(p, _)| p.refusal.is_none()).count();
    assert_eq!(open, fits);
    for (p, l) in &short {
        assert!(l.today > 0.0 && l.share > 0.0 && l.works.is_some(), "{l:?}");
        assert_eq!(l.makers.contains(&port), p.refusal.is_none());
    }
    assert!(
        has(&h, "usado só no estado onde está"),
        "not said what it makes"
    );
    // The port beside the railway and the road, in the same state.
    assert!(view.rivals.len() >= 2, "nothing to compare");
    assert!(view.rivals.iter().any(|l| l.order.kind == port));
    assert!(view.rivals.iter().all(|l| l.flows().0 > 0.0));

    let inland = (short.iter())
        .find(|(p, l)| p.refusal.is_some() && !l.makers.is_empty())
        .map(|(p, l)| (p.state, l.makers.clone()));
    let (state, makers) = inland.expect("a state inland that lacks transport");
    let before = queued(&h);
    let at = inside(&h, state);
    click_open(&mut h, at, PointerButton::Primary);
    wait(&mut h);
    assert_eq!(queued(&h), before, "a port went up inland");
    assert!(has(&h, "Sem litoral"), "not said why");
    let other = (view.kinds.iter().find(|k| k.kind == makers[0])).unwrap();
    let key = format!("building-{}", other.building);
    let name = h.state().shared.i18n.tr(&key);
    tap(&mut h, &format!("Escolher {name}"), false);
    let chosen = Some(makers[0]);
    let read = |h: &H| lens(h).is_some_and(|v| v.ask().kind == chosen);
    assert!(until(&mut h, read), "the other building was not chosen");
    let _ = std::fs::remove_dir_all(&user);
}

/// The buildings that make the same good, in one state: every name, sum and date is read whole, in
/// its own column, at the sizes the game is played in.
#[test]
fn the_buildings_compared_are_read_whole() {
    GameData::open_with_profile("play");
    let s = played(&root(), "BRA", 0);
    for (w, height) in [(1280.0, 720.0), (1600.0, 900.0), (1920.0, 1080.0)] {
        let user = std::env::temp_dir().join(format!("bf-build-rivals-{w}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&user);
        let mut h = app(user.clone(), "pt-BR", egui::vec2(w, height));
        open(&mut h, &user, &s, "BRA");
        let view = choose(&mut h, None);
        let railway = (view.kinds.iter().find(|k| k.building == "railway")).expect("a railway");
        let railway = railway.kind;
        choose(&mut h, Some(railway));
        let world = h.state().shared.world.as_ref().expect("the world");
        let place = world.states.iter().position(|s| s.def.key == "BRA-CE");
        let ceara = u16::try_from(place.expect("Ceará") + 1).unwrap();
        let texel = inside(&h, ceara);
        let at = bring_open(&mut h, texel);
        h.event(egui::Event::PointerMoved(at));
        let title = "Uma obra em Ceará";
        assert!(until(&mut h, |h| has(h, title)), "{w}: nothing compared");
        wait(&mut h);
        let view = lens(&h).unwrap();
        assert!(view.rivals.len() >= 2, "{w}: nothing to compare");

        // From the title on: other panels have heads of the same words.
        let mut texts = all_texts(&h);
        let from = texts.iter().position(|t| t.galley.text() == title);
        texts.drain(..from.expect("the title"));
        let of = |text: &str| {
            let mut found = texts.iter().filter(|t| t.galley.text() == text);
            found.next().unwrap_or_else(|| panic!("{w}: no {text}"))
        };
        let across = |t: &egui::epaint::TextShape| t.galley.rect.translate(t.pos.to_vec2());
        let heads = ["Custo", "Produz por ano", "Insumos por ano", "Pronta em"];
        let line: Vec<_> = std::iter::once(title).chain(heads).map(of).collect();
        for t in &line {
            let words = t.galley.text().split(' ').count();
            assert!(t.galley.rows.len() <= words, "{w}: broken {:?}", t.galley);
        }
        for pair in line.windows(2) {
            let (a, b) = (across(pair[0]), across(pair[1]));
            let apart = a.right() <= b.left() || a.bottom() <= b.top();
            assert!(apart, "{w}: {a:?} over {b:?}");
        }
        for l in view.rivals.iter() {
            let kind = view.kinds.iter().find(|k| k.kind == l.order.kind).unwrap();
            let i18n = &h.state().shared.i18n;
            let name = i18n.tr(&format!("building-{}", kind.building));
            let whole = texts.iter().any(|t| {
                let text = t.galley.text();
                let row = text == name || text == format!("{name} · não cabe");
                row && !t.galley.elided && across(t).left() >= across(line[0]).left() - 0.6
            });
            assert!(whole, "{w}: {name} is cut");
        }
        let _ = std::fs::remove_dir_all(&user);
    }
}
