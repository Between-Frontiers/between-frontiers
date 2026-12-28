//! The economic crisis (switch `economic_crisis`, docs/confidence.pt-BR.md, "Crise econômica") on the
//! real scenario of 1925: read once a month, saved, and blind to a province that changes hands.

use std::path::PathBuf;

use bf_sim::data::GameData;
use bf_sim::game::Session;
use bf_sim::save_format::{WORLD_MAGIC, WORLD_VERSION, decode_world, encode_world};
use laplace_schelling::{Date, Fixed};

fn at(switches: &str, to: Date) -> Session {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let data = GameData::load_with(&root, switches).unwrap_or_else(|e| panic!("{e}"));
    let start = Date::new(1925, 1, 1);
    let mut s = Session::new(data.new_world(), 1925, start, 2, Some(data.rules()));
    s.sim.run_until(to);
    s
}

#[test]
fn off_nothing_is_read_and_a_save_of_118_opens() {
    let s = at("", Date::new(1925, 2, 3));
    let w = s.world();
    assert!(w.slump.is_empty());
    // A version 118 body is this one without its last fields: the crisis, the men disbanded, the
    // laws on their way (three) and the men in instruction, six empty lists.
    let mut bytes = encode_world(w, None).unwrap();
    assert_eq!(bytes.split_off(bytes.len() - 6), [0; 6]);
    let v = WORLD_MAGIC.len();
    assert_eq!(bytes[v..v + 4], WORLD_VERSION.to_le_bytes());
    bytes[v..v + 4].copy_from_slice(&118u32.to_le_bytes());
    let opened = decode_world(&bytes).unwrap();
    assert_eq!((&opened.econ, &opened.part_time), (&w.econ, &w.part_time));
    assert!(opened.slump.is_empty());
}

#[test]
fn read_each_month_saved_and_blind_to_the_borders() {
    let s = at("confidence,economic_crisis", Date::new(1925, 4, 5));
    let w = s.world();
    assert_eq!(w.slump.countries.len(), w.econ.markets.len());
    let usa = (w.countries.iter().position(|(_, c)| c.tag == "USA")).unwrap();
    let read = &w.slump.countries[usa];
    // January 1st only starts the count: February, March and April bring a month each.
    assert_eq!(read.output.len(), 3);
    assert!(read.output.iter().all(|&o| o > Fixed::ZERO));
    // The months add up to the year's account.
    let weeks = [4, 4, 5];
    let sum: Fixed = (read.output.iter().zip(weeks)).map(|(&o, n)| o * n).sum();
    let off = (sum - read.counted).abs();
    assert!(off < Fixed::ONE, "{sum:?} against {:?}", read.counted);

    let back = decode_world(&encode_world(w, None).expect("encodes")).expect("decodes");
    assert_eq!(back.slump, w.slump);

    // Half of the regions of the United States go to France: the output kept goes with the income.
    let mut w = w.clone();
    let fra = (w.countries.iter().position(|(_, c)| c.tag == "FRA")).unwrap();
    let (usa_before, fra_before) = (
        w.slump.countries[usa].output[0],
        w.slump.countries[fra].output[0],
    );
    let before = w.slump.moving(&w.econ);
    let mut moved = 0;
    for r in w.econ.regions.iter_mut() {
        if usize::from(r.market) == usa && !r.colony {
            moved += 1;
            if moved % 2 == 0 {
                r.market = fra as u16;
            }
        }
    }
    w.slump.moved(&w.econ, &before);
    let (u, f) = (&w.slump.countries[usa], &w.slump.countries[fra]);
    assert!(u.output[0] < usa_before && u.output[0] > Fixed::ZERO);
    assert!(f.output[0] > fra_before);
}
