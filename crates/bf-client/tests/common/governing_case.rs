//! The folder of who governs, open in a campaign, for its layout test and its prints.
#![allow(dead_code)]

use bf_client::App;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable, by};

/// The rules that make the whole folder: without them it goes on with fewer parts.
pub const RULES: &str = "who_governs,characters";

/// The same with a war to come: a country with rebels to rise has its limit on the legitimacy.
pub const WAR: &str = "who_governs,characters,forces,crisis,war,civil_war";

/// The same with laws that take time and the decrees that go before the vote. Without the banking
/// laws: the client reads the groups of laws once per process, and the other cases have none.
pub const DECREE: &str = "who_governs,characters,law_takes_time,rule_by_decree";

/// Puts in force in `tag`, under the law of emergency powers, the decree that costs the most.
pub fn decree(s: &mut bf_sim::game::Session, tag: &str) {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let data = bf_sim::data::GameData::load_with(&root, DECREE).expect("game data");
    let rules = data.rules();
    let p = data.politics.as_ref().expect("politics");
    let date = s.clock().date;
    let world = s.sim.world_mut();
    let c = (world.countries.iter())
        .position(|(_, c)| c.tag == tag)
        .expect("the country");
    let policing = p.group("policing").expect("the group");
    world.politics.laws[c][policing] = p.law("emergency_powers").map(|l| l as u16);
    let decrees = rules.decrees.as_deref().expect("decrees");
    let bills = rules.bills.as_deref().expect("bills");
    let governing = rules.governing.as_deref().expect("who governs");
    let price = |l: usize| {
        let read = decrees.read(bills, governing, p, world, c, l, date)?;
        Some((read.ok()?.price, l as u16))
    };
    let (_, law) = (0..p.laws.len())
        .filter_map(price)
        .max()
        .expect("a law to decree");
    s.submit(bf_sim::game::GameCommand::DecreeLaw {
        tag: tag.into(),
        law,
    });
    s.sim.run_until(date.next_day().next_day());
    assert!(s.world().decrees.of(c).expect("a decree").price > 0);
}

/// Leaves `tag` close to a civil war: more and more people back another form of government until the
/// movements take 46 % of the legitimacy, which is then what its parts add up to, as on the day of a
/// measure.
pub fn unsettle(s: &mut bf_sim::game::Session, tag: &str) {
    shake(s, tag, |sum, support| sum > 540 && support < 1000);
}

/// Leaves `tag` with all the support a civil war asks for, over the legitimacy it asks for: the other
/// movements go quiet, from the first, until the sum leaves it there.
pub fn alarm(s: &mut bf_sim::game::Session, tag: &str) {
    shake(s, tag, |_, support| support < 400);
}

fn shake(s: &mut bf_sim::game::Session, tag: &str, more: impl Fn(i32, u16) -> bool) {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let data = bf_sim::data::GameData::load(&root).expect("game data");
    let p = data.politics.as_ref().expect("politics");
    let regime = (p.movements.iter())
        .position(|m| m.key == "regime_change")
        .expect("the movement");
    let rules = data.rules();
    let date = s.clock().date;
    let world = s.sim.world_mut();
    let c = (world.countries.iter())
        .position(|(_, c)| c.tag == tag)
        .expect("the country");
    let sum = |world: &bf_sim::game::GameWorld| {
        bf_client::governing_view::Board::read(world, &rules, tag, date)
            .expect("the government")
            .sum()
    };
    while more(sum(world), world.politics.movements[c][regime].support) {
        world.politics.movements[c][regime].support += 1;
    }
    for k in (0..p.movements.len()).filter(|&k| k != regime) {
        if sum(world) > 500 {
            break;
        }
        world.politics.movements[c][k].support = 0;
    }
    assert!(sum(world) > 500, "over the limit of the legitimacy");
    world.politics.legitimacy[c] = u16::try_from(sum(world)).expect("a legitimacy");
}

/// Presses the button whose name starts with `part`, which ends in ": ", or is `part`: the last
/// one, as the rail of folders comes first.
pub fn press(h: &mut Harness<'_, App>, part: &str) {
    let find = |h: &Harness<'_, App>, act: fn(&egui_kittest::Node<'_>)| {
        let button = by()
            .role(egui::accesskit::Role::Button)
            .label_contains(part);
        let mut found = h.query_all(button).filter(|n| {
            let label = n.accesskit_node().label();
            label.is_some_and(|l| l == part || part.ends_with(": ") && l.starts_with(part))
        });
        act(&found
            .next_back()
            .unwrap_or_else(|| panic!("no button {part:?}")));
    };
    // Where it is once the list stopped scrolling.
    find(h, |n| n.scroll_to_me());
    h.run_steps(20);
    find(h, |n| n.click());
    h.run_steps(8);
}

/// Opens the folder from its key.
pub fn open_folder(h: &mut Harness<'_, App>) {
    h.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::L);
    h.run_steps(8);
}
