//! The bytes of a save as the versions before 126 wrote it.

use bf_sim::game::GameWorld;
use bf_sim::war::state::CountryWar;
use laplace_schelling::save::encode_snapshot;

/// A list as a save writes it: how many, then each.
fn list(items: Vec<Vec<u8>>) -> Vec<u8> {
    let mut b = encode_snapshot(&(items.len() as u64)).unwrap();
    items.iter().for_each(|i| b.extend(i));
    b
}

/// The forces of a country without what version 126 added: the classes of a formation, the
/// number of an order and whether it replaces, the next number and the choices.
fn country(c: &CountryWar) -> Vec<u8> {
    assert!(c.choices.is_empty(), "a choice has no place in an old save");
    let formations = (c.formations.iter())
        .map(|f| {
            let mut b = encode_snapshot(f).unwrap();
            assert_eq!(b.pop(), Some(0), "the empty classes");
            b
        })
        .collect();
    let queue = (c.queue.iter())
        .map(|o| {
            let mut b = encode_snapshot(o).unwrap();
            assert_eq!(b.pop(), Some(0), "an order that replaces nothing");
            b.split_off(encode_snapshot(&o.id).unwrap().len())
        })
        .collect();
    let now = encode_snapshot(c).unwrap();
    let first = encode_snapshot(&c.formations).unwrap().len();
    let last = encode_snapshot(&(&c.queue, c.next_order, &c.choices)).unwrap();
    assert!(now.ends_with(&last), "the fields of the forces moved");
    let mut b = list(formations);
    b.extend(&now[first..now.len() - last.len()]);
    b.extend(list(queue));
    b
}

/// `save`, a save of `w` by this build, with the war as the versions before 126 wrote it and
/// without the laws taking hold, which version 127 added.
pub fn before_126(w: &GameWorld, mut save: Vec<u8>) -> Vec<u8> {
    assert!(
        w.rollouts.is_empty(),
        "a law has no old save to take hold in"
    );
    // Version 151 added the civil war of any country after it.
    assert!(w.civil.is_empty(), "a civil war has no old save to be in");
    let civil = encode_snapshot(&w.civil).unwrap();
    assert!(save.ends_with(&civil), "the civil war comes last");
    save.truncate(save.len() - civil.len());
    let rollouts = encode_snapshot(&w.rollouts).unwrap();
    assert!(save.ends_with(&rollouts), "the laws taking hold come last");
    save.truncate(save.len() - rollouts.len());
    let now = encode_snapshot(&w.war.countries).unwrap();
    if w.war.countries.is_empty() {
        return save;
    }
    let mut at = save.windows(now.len()).enumerate();
    let (from, _) = (at.find(|(_, b)| *b == now)).expect("the forces are in the save");
    let old = list(w.war.countries.iter().map(country).collect());
    save.splice(from..from + now.len(), old);
    save
}
