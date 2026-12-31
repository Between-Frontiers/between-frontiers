//! The income tax set while the days run at the fastest speed: every click counts, the number never
//! goes back between the click and the order, a rate is typed to the tenth, and what is asked over
//! the ceiling of the law shows as asked and as charged.

#[path = "common/build_case.rs"]
mod build_case;
mod common;
#[path = "common/lever_case.rs"]
mod lever_case;
#[path = "common/pick_case.rs"]
mod pick_case;

use std::time::{Duration, Instant};

use bf_client::government::GovernmentView;
use bf_client::screens::government::Tab;
use bf_client::sim::{Command, SimHandle};
use bf_sim::data::GameData;
use bf_sim::game::{GameCommand, Session};
use common::layout::{app, root};
use egui_kittest::kittest::{NodeT, Queryable, by};
use laplace_schelling::calendar::Date;
use lever_case::{H, Place, button, game, go, has, press, settle};

const TAG: &str = "BRA";
/// The upper class, the last of the three rows.
const UPPER: usize = 2;

fn government(h: &H) -> GovernmentView {
    let snap = game(h).snapshot();
    snap.government.as_deref().cloned().expect("the government")
}

/// Brazil's budget with the income tax taken by the player and the days running at speed 5.
fn running(name: &str) -> (H, std::path::PathBuf) {
    GameData::open_with_profile("play");
    let s = build_case::played(&root(), TAG, 0);
    let user = std::env::temp_dir().join(format!("bf-tax-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    let mut h = app(user.clone(), "pt-BR", egui::vec2(1600.0, 900.0));
    h.state_mut().shared.settings.pause_urgent = false;
    pick_case::open(&mut h, &user, &s, TAG);
    go(&mut h, Place::Folder(Tab::Budget));
    let take = button(&h, "gov-taxes", true);
    press(&mut h, &take);
    assert!(has(&h, &button(&h, "gov-taxes", false)), "not taken");
    // Both rows of buttons in sight, before the days run.
    h.query_all(by().label("+0,1"))
        .nth(UPPER)
        .expect("the steps of the upper class")
        .scroll_to_me();
    settle(&mut h);
    h.key_press(egui::Key::Num5);
    h.run_steps(1);
    h.key_press(egui::Key::Space);
    let day = game(&h).snapshot().date;
    assert!(
        pick_case::until(&mut h, |h| game(h).snapshot().date > day),
        "the days do not run"
    );
    (h, user)
}

/// The rate of the upper class as its field shows it, in thousandths.
fn shown(h: &H) -> i32 {
    let value = (h.query_all(by().label_contains("Conta da pasta: base de")))
        .nth(UPPER)
        .and_then(|n| n.accesskit_node().value())
        .expect("the field of the upper class");
    let number: String = (value.chars())
        .filter(|c| c.is_ascii_digit() || *c == ',')
        .collect();
    let number: f64 = number.replace(',', ".").parse().expect(&value);
    (number * 10.0).round() as i32
}

/// Frames while the days run for `days` more; the field never shows a number but `want`.
fn holds(h: &mut H, want: i32, days: i64) {
    let end = game(h).snapshot().date.to_days() + days;
    let started = Instant::now();
    while game(h).snapshot().date.to_days() < end {
        assert!(started.elapsed().as_secs() < 120, "the days stopped");
        h.run_steps(1);
        assert_eq!(shown(h), want, "the number went back");
        std::thread::sleep(Duration::from_millis(3));
    }
}

fn step(h: &H, label: &str) {
    h.query_all(by().label(label))
        .nth(UPPER)
        .expect(label)
        .click();
}

#[test]
fn every_click_counts_and_the_number_never_goes_back() {
    let (mut h, user) = running("clicks");
    let before = shown(&h);
    for n in 1..=5 {
        step(&h, "+0,1");
        // The click is read in one frame and the number it gives painted in the next.
        h.run_steps(2);
        assert_eq!(shown(&h), before + n, "click {n}");
        // The days go by between two clicks: any of these frames may bring a new snapshot.
        holds(&mut h, before + n, 3);
    }
    // Five in a row, without waiting for any.
    for n in 1..=5 {
        step(&h, "+0,1");
        // The click is read in one frame and the number it gives painted in the next.
        h.run_steps(2);
        assert_eq!(shown(&h), before + 5 + n, "click {n} in a row");
    }
    step(&h, "−1");
    h.run_steps(2);
    holds(&mut h, before, 40);
    let rates = government(&h).tax_asked.expect("the rates asked");
    assert_eq!(i32::from(rates[UPPER]), before, "the order says another");
    let _ = std::fs::remove_dir_all(&user);
}

#[test]
fn a_button_held_goes_on_and_stops_when_let_go() {
    let (mut h, user) = running("held");
    let before = shown(&h);
    let at = {
        let n = h.query_all(by().label("+0,1")).nth(UPPER).unwrap();
        n.rect().center()
    };
    pick_case::button(&mut h, at, egui::PointerButton::Primary, true);
    for _ in 0..12 {
        h.run_steps(1);
    }
    let held = shown(&h);
    assert!(held >= before + 3, "{before} to {held}");
    pick_case::button(&mut h, at, egui::PointerButton::Primary, false);
    h.run_steps(2);
    let after = shown(&h);
    assert!(after - held <= 1, "it went on: {held} to {after}");
    holds(&mut h, after, 20);

    // Dragged off the button it waits, the page under it stays, and let go there it does nothing.
    pick_case::button(&mut h, at, egui::PointerButton::Primary, true);
    h.run_steps(12);
    assert!(shown(&h) >= after + 3, "the second press does not go on");
    let off = at + egui::vec2(0.0, 70.0);
    h.event(egui::Event::PointerMoved(off));
    h.run_steps(2);
    let left = shown(&h);
    h.run_steps(12);
    assert_eq!(shown(&h), left, "it goes on off the button");
    let place = h.query_all(by().label("+0,1")).nth(UPPER).unwrap().rect();
    assert!(
        place.contains(at),
        "the page moved with the pointer: {place}"
    );
    pick_case::button(&mut h, off, egui::PointerButton::Primary, false);
    holds(&mut h, left, 20);
    let _ = std::fs::remove_dir_all(&user);
}

/// Clicks the field of the upper class, types `text` as the days run and presses Enter.
fn type_in(h: &mut H, text: &str) {
    h.query_all(by().label_contains("Conta da pasta: base de"))
        .nth(UPPER)
        .unwrap()
        .click();
    h.run_steps(2);
    assert!(
        h.ctx.egui_wants_keyboard_input(),
        "the click opened no field"
    );
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.run_steps(1);
    for c in text.chars() {
        h.event(egui::Event::Text(c.to_string()));
        // Many days, and as many snapshots, between two keys.
        let end = game(h).snapshot().date.to_days() + 8;
        assert!(pick_case::until(h, |h| {
            game(h).snapshot().date.to_days() >= end
        }));
        assert!(h.ctx.egui_wants_keyboard_input(), "the field closed");
    }
    h.key_press(egui::Key::Enter);
    h.run_steps(2);
}

/// The keyboard is taken from a field in any frame that does not draw it: the frame after gives it
/// back with what was typed, and only Enter, Escape or a click elsewhere closes it.
#[test]
fn only_the_player_closes_the_field() {
    let (mut h, user) = running("kept");
    let top = |h: &H| {
        let field = h.query_all(by().label_contains("Conta da pasta: base de"));
        field.last().map(|n| n.rect().top())
    };
    // Where the page puts the field as the days run, for who aims at it.
    let end = game(&h).snapshot().date.to_days() + 45;
    let mut at = top(&h).expect("the field");
    while game(&h).snapshot().date.to_days() < end {
        h.run_steps(1);
        let now = top(&h).expect("the field");
        if now != at {
            println!(
                "{:?}: the field moved {}",
                game(&h).snapshot().date,
                now - at
            );
            at = now;
        }
        std::thread::sleep(Duration::from_millis(3));
    }
    h.query_all(by().label_contains("Conta da pasta: base de"))
        .nth(UPPER)
        .unwrap()
        .click();
    h.run_steps(2);
    assert!(
        h.ctx.egui_wants_keyboard_input(),
        "the click opened no field"
    );
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.run_steps(1);
    for c in "12,3".chars() {
        h.event(egui::Event::Text(c.to_string()));
        h.run_steps(1);
        // One frame of another folder, and the turn of a month.
        pick_case::game_mut(&mut h).government_window_mut().tab = Tab::Money;
        h.run_steps(1);
        pick_case::game_mut(&mut h).government_window_mut().tab = Tab::Budget;
        h.run_steps(3);
        assert!(
            h.ctx.egui_wants_keyboard_input(),
            "a frame closed the field"
        );
        let end = game(&h).snapshot().date.to_days() + 32;
        assert!(pick_case::until(&mut h, |h| {
            game(h).snapshot().date.to_days() >= end
        }));
        assert!(
            h.ctx.egui_wants_keyboard_input(),
            "a month closed the field"
        );
    }
    h.key_press(egui::Key::Enter);
    h.run_steps(2);
    assert_eq!(shown(&h), 123);
    // A click elsewhere leaves the number as it was.
    h.query_all(by().label_contains("Conta da pasta: base de"))
        .nth(UPPER)
        .unwrap()
        .click();
    h.run_steps(2);
    h.event(egui::Event::Text("9".into()));
    h.run_steps(1);
    pick_case::button(
        &mut h,
        egui::pos2(4.0, 500.0),
        egui::PointerButton::Primary,
        true,
    );
    pick_case::button(
        &mut h,
        egui::pos2(4.0, 500.0),
        egui::PointerButton::Primary,
        false,
    );
    h.run_steps(3);
    assert!(
        !h.ctx.egui_wants_keyboard_input(),
        "it holds on to the keyboard"
    );
    assert_eq!(shown(&h), 123, "a number left behind was taken");
    let _ = std::fs::remove_dir_all(&user);
}

#[test]
fn a_rate_is_typed_while_the_days_run_and_the_ceiling_says_what_it_takes() {
    let (mut h, user) = running("typed");
    type_in(&mut h, "12,3");
    assert_eq!(shown(&h), 123);
    holds(&mut h, 123, 30);
    assert_eq!(government(&h).tax_asked.expect("asked")[UPPER], 123);

    let caps = government(&h).laws.effects[0].tax_caps;
    let cap = caps[UPPER].to_f64_lossy() * 100.0;
    assert!(cap < 40.0, "Brazil's law has no ceiling to test: {cap}");
    let over = cap.floor() as i32 + 4;
    type_in(&mut h, &over.to_string());
    holds(&mut h, over * 10, 30);
    let v = government(&h);
    assert_eq!(v.budget.tax_rates[UPPER], caps[UPPER], "not cut");
    let note = format!("Pedido: {over},0 %. Cobrado: ").replace(' ', "");
    let told = (h.query_all(by().label_contains("Pedido: ")))
        .filter_map(|n| {
            let n = n.accesskit_node();
            n.label().or_else(|| n.value())
        })
        .map(|l| l.split_whitespace().collect::<String>())
        .find(|l| l.starts_with(&note))
        .expect("what is asked and charged is not said");
    let law = game(&h).snapshot().laws;
    let view = bf_client::laws_view::Catalogue::shared()
        .and_then(|c| c.country(TAG, law.as_deref()))
        .expect("the laws");
    let group = (0..view.group_count())
        .find(|&g| view.group_key(g) == "taxation")
        .unwrap();
    let name = lever_case::tr(
        &h,
        &format!("law-{}", view.law_key(view.in_force(group).unwrap())),
    );
    let name: String = name.split_whitespace().collect();
    assert!(told.contains(&name), "{told}: not the law {name}");
    let _ = std::fs::remove_dir_all(&user);
}

/// Paused, with the button held: the screens read once a month (the week's balance, the outlook,
/// the opinion) follow the rate within a second, without waiting for it to be let go.
#[test]
fn the_other_screens_follow_within_a_second_while_paused() {
    GameData::open_with_profile("play");
    let data = GameData::load(&root()).expect("game data");
    let s = build_case::played(&root(), TAG, 0);
    let sim = SimHandle::start(s, Some(data.rules()), Default::default(), || {});
    assert!(sim.snapshot().paused);
    let mut read = sim.snapshot().journal.expect("the journal");
    // The first order the views in sight have not told yet.
    let mut unread: Option<Instant> = None;
    let mut worst = Duration::ZERO;
    let mut reads = 0;
    let (started, mut n) = (Instant::now(), 0u16);
    let mut next = started;
    while started.elapsed() < Duration::from_secs(5) {
        let held = started.elapsed() < Duration::from_secs(3);
        if held && Instant::now() >= next {
            n += 1;
            sim.send(Command::Issue(GameCommand::SetTaxRates {
                tag: TAG.into(),
                rates: Some([50 + n, 50, 50]),
            }));
            unread.get_or_insert_with(Instant::now);
            next = Instant::now() + Duration::from_millis(90);
        }
        let now = sim.snapshot().journal.expect("the journal");
        if !std::sync::Arc::ptr_eq(&now, &read) {
            read = now;
            reads += 1;
            worst = worst.max(unread.take().map_or(Duration::ZERO, |at| at.elapsed()));
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    println!("{n} orders, {reads} readings, at worst {worst:?} behind");
    assert!(unread.is_none(), "the last rates were never read");
    assert!(reads >= 3, "read only when the button was let go: {reads}");
    assert!(worst < Duration::from_secs(1), "{worst:?} behind");
}

/// A save keeps what is charged and not what was asked: opened again, the number the next step
/// starts from still charges the tax on consumption.
#[test]
fn a_campaign_opened_again_keeps_the_tax_on_consumption() {
    GameData::open_with_profile("play");
    let data = GameData::load(&root()).expect("game data");
    let mut s = build_case::played(&root(), TAG, 0);
    s.submit(GameCommand::SetTaxRates {
        tag: TAG.into(),
        rates: Some([50, 50, 400]),
    });
    let next = Date::from_days(s.clock().date.to_days() + 7);
    s.sim.run_until(next);
    let bytes = s.save("test", "tax").unwrap();
    let s = Session::load(&bytes, 2, Some(data.rules())).expect("the save reads");
    let sim = SimHandle::start(s, Some(data.rules()), Default::default(), || {});
    let v = sim.snapshot().government.expect("the government");
    let consumption = v.budget.indirect_rate;
    assert!(consumption.raw() > 0, "the ceiling cuts nothing to test");
    let mut asked = v.tax_asked.expect("what the rates in force stand for");
    // One step up on the lower class, as the button gives it.
    asked[0] += 1;
    sim.send(Command::Issue(GameCommand::SetTaxRates {
        tag: TAG.into(),
        rates: Some(asked),
    }));
    let started = Instant::now();
    while !sim.settled() {
        assert!(started.elapsed().as_secs() < 60, "the order was not read");
        std::thread::sleep(Duration::from_millis(5));
    }
    let after = sim.snapshot().government.expect("the government");
    // To the thousandth the cut is divided by the classes with.
    let lost = consumption.raw() - after.budget.indirect_rate.raw();
    assert!(lost.abs() <= 1, "the tax on consumption lost {lost}");
}

/// How long an order keeps the days from running: the budget's own, and one that has every view
/// read again. `BF_YEARS` says the years, the first of January of each being kept under
/// `target/order-cost/`.
#[test]
#[ignore = "a measure, not a check; run with --ignored --nocapture"]
fn order_cost() {
    GameData::open_with_profile("play");
    let data = GameData::load(&root()).expect("game data");
    let years = std::env::var("BF_YEARS").unwrap_or_else(|_| "1927".into());
    let dir = root().join("target/order-cost");
    std::fs::create_dir_all(&dir).unwrap();
    for year in years.split(',').map(|y| y.trim().parse::<i32>().unwrap()) {
        let file = dir.join(format!("{TAG}-{year}.lss"));
        if !file.is_file() {
            let start = Date::new(1925, 1, 1);
            let mut s = Session::new(data.new_world(), 1925, start, 2, Some(data.rules()));
            s.submit(GameCommand::ChoosePlayer { tag: TAG.into() });
            s.sim.run_until(Date::new(year, 1, 1));
            std::fs::write(&file, s.save("test", "cost").unwrap()).unwrap();
        }
        let bytes = std::fs::read(&file).unwrap();
        let s = Session::load(&bytes, 2, Some(data.rules())).expect("the save reads");
        let sim = SimHandle::start(s, Some(data.rules()), Default::default(), || {});
        let cost = |make: &dyn Fn(u16) -> GameCommand| {
            let mut all: Vec<f64> = (0..15u16)
                .map(|n| {
                    std::thread::sleep(Duration::from_millis(40));
                    let t = Instant::now();
                    sim.send(Command::Issue(make(n)));
                    while !sim.settled() {
                        std::thread::sleep(Duration::from_micros(200));
                    }
                    t.elapsed().as_secs_f64() * 1e3
                })
                .collect();
            all.sort_by(f64::total_cmp);
            (all[7], all[14])
        };
        let tag = || TAG.to_owned();
        let tax = cost(&|n| GameCommand::SetTaxRates {
            tag: tag(),
            rates: Some([50 + n, 50, 50]),
        });
        let all = cost(&|n| GameCommand::SetPolicyRate {
            tag: tag(),
            rate: Some(50 + n),
        });
        println!(
            "{year}: tax {:.1} ms (max {:.1}); every view read again {:.1} ms (max {:.1})",
            tax.0, tax.1, all.0, all.1
        );
    }
}

/// Probe, not to be merged: what moves the field as the days run on a slow machine, and how many
/// clicks aimed at where it was drawn open it. Four threads keep the processor busy.
#[test]
#[ignore = "a probe"]
fn probe_clicks() {
    use std::collections::BTreeSet;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    let stop = Arc::new(AtomicBool::new(false));
    let busy: Vec<_> = (0..4)
        .map(|_| {
            let stop = Arc::clone(&stop);
            std::thread::spawn(move || {
                while !stop.load(Ordering::Relaxed) {
                    std::hint::spin_loop();
                }
            })
        })
        .collect();
    let field = |h: &H| {
        h.query_all(by().label_contains("Conta da pasta: base de"))
            .nth(UPPER)
            .map(|n| n.rect())
    };
    // A node with no box of its own is left out: `rect()` would panic on it.
    let words = |h: &H| -> BTreeSet<String> {
        h.query_all(by())
            .filter(|n| n.accesskit_node().bounding_box().is_some())
            .filter(|n| n.rect().left() > 500.0)
            .filter_map(|n| {
                let n = n.accesskit_node();
                n.label().or_else(|| n.value())
            })
            .filter(|l| l.len() > 24)
            .map(|l| {
                (l.chars().filter(|c| !c.is_ascii_digit()))
                    .take(90)
                    .collect()
            })
            .collect()
    };
    let (mut h, user) = running("probe");
    let (mut clicks, mut missed, mut absent, mut moved, mut stuck) = (0, 0, 0, 0, 0);
    let mut at = field(&h).expect("the field");
    let mut said = words(&h);
    let started = Instant::now();
    let mut frames = 0u32;
    // One frame, and what it moved.
    let mut frame = |h: &mut H, during: &str| {
        h.run_steps(1);
        frames += 1;
        let day = game(h).snapshot().date;
        let new = words(h);
        match field(h) {
            None => {
                absent += 1;
                println!("PROBE {day:?} {during}: the field is not drawn");
            }
            Some(now) => {
                if (now.top() - at.top()).abs() > 0.5 {
                    moved += 1;
                    let gone: Vec<_> = said.difference(&new).collect();
                    let come: Vec<_> = new.difference(&said).collect();
                    println!(
                        "PROBE {day:?} {during}: moved {} gone {gone:?} come {come:?}",
                        now.top() - at.top()
                    );
                }
                at = now;
            }
        }
        said = new;
    };
    while started.elapsed().as_secs() < 1200 && clicks < 3000 {
        frame(&mut h, "idle");
        // A field still open from the click before would hide a click that is lost.
        if h.ctx.egui_wants_keyboard_input() {
            stuck += 1;
            h.key_press(egui::Key::Escape);
            continue;
        }
        let Some(aim) = field(&h) else { continue };
        h.query_all(by().label_contains("Conta da pasta: base de"))
            .nth(UPPER)
            .unwrap()
            .click();
        frame(&mut h, "click");
        frame(&mut h, "click");
        clicks += 1;
        if h.ctx.egui_wants_keyboard_input() {
            h.key_press(egui::Key::Escape);
        } else {
            missed += 1;
            println!(
                "PROBE {:?} MISSED aimed {aim} now {:?}",
                game(&h).snapshot().date,
                field(&h)
            );
        }
        frame(&mut h, "after");
    }
    println!(
        "PROBE TOTAL clicks {clicks} missed {missed} moved {moved} absent {absent} stuck {stuck} frames {frames} \
         until {:?} in {:?}",
        game(&h).snapshot().date,
        started.elapsed()
    );
    stop.store(true, Ordering::Relaxed);
    for b in busy {
        b.join().unwrap();
    }
    let _ = std::fs::remove_dir_all(&user);
}
