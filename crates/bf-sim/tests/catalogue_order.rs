//! The save writes units, states and countries as places in the lists of the data: `Formation::unit`,
//! `TypeAges::unit` and `fronts::Kind::unit` are lines of `data/military/units.ron`; `Region::state`
//! is `StateDef::id`, and the regions follow the map's states; every table by country follows
//! `countries.ron`. The save keeps no keys of them (`save_format::CatalogKeys` has the technologies,
//! the goods and the buildings), so an entry put in the middle makes a save of before read another
//! one, without a word. `tests/schema/{units,states,countries}.txt` keep the order;
//! `BF_BLESS=1 cargo test -p bf-sim --test catalogue_order` adds new ones at the end and never
//! rewrites a line.

use std::path::PathBuf;
use std::sync::OnceLock;

use bf_sim::data::GameData;

fn data() -> &'static GameData {
    static DATA: OnceLock<GameData> = OnceLock::new();
    DATA.get_or_init(|| {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        GameData::load(&root).unwrap_or_else(|e| panic!("{e}"))
    })
}

/// What is wrong with `now` against the order the saves were written in: the place, what stood
/// there and what stands there now.
fn moved<'a>(saved: &'a [String], now: &'a [String]) -> Option<(usize, &'a str, &'a str)> {
    let mut places = saved.iter().enumerate();
    places.find_map(|(i, was)| {
        let is = now.get(i).map_or("nothing", String::as_str);
        (is != was).then_some((i, was.as_str(), is))
    })
}

/// `name` of the lists: where it comes from, and what one more at the end still asks for.
fn keeps_its_order(name: &str, source: &str, at_the_end: &str, now: &[String]) {
    let file = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("tests/schema/{name}.txt"));
    let text = std::fs::read_to_string(&file)
        .unwrap_or_else(|e| panic!("{}: {e}", file.display()))
        .replace("\r\n", "\n");
    let saved: Vec<String> = text
        .lines()
        .filter_map(|l| l.split_once(' ').map(|(_, k)| k.to_owned()))
        .collect();
    assert!(!saved.is_empty(), "{} is empty", file.display());
    if let Some((i, was, is)) = moved(&saved, now) {
        panic!(
            "{source}: place {i} was {was} and is now {is}. The saves hold {name} by their place \
             in this list, not by their key: a save of before would read {is} as {was}. Put a new \
             one at the end, and leave the others where they are. To take one out or change the \
             order, first write the migration of the saves by key (docs/saves.pt-BR.md, \
             \"Unidade, estado ou país novo vai no fim da lista\")"
        );
    }
    if now.len() > saved.len() {
        assert!(
            std::env::var_os("BF_BLESS").is_some(),
            "{source}: new at the end: {:?}. {at_the_end} Then bless them with BF_BLESS=1 cargo \
             test -p bf-sim --test catalogue_order",
            &now[saved.len()..]
        );
        let text: String = (now.iter().enumerate())
            .map(|(i, k)| format!("{i} {k}\n"))
            .collect();
        std::fs::write(&file, text).unwrap();
    }
}

#[test]
fn units_keep_their_order() {
    let war = data().war.as_ref().expect("the forces' data");
    let now: Vec<String> = war.military.types.iter().map(|t| t.key.clone()).collect();
    let end = "A save of before reads on as it is.";
    keeps_its_order("units", "data/military/units.ron", end, &now);
}

#[test]
fn states_keep_their_order() {
    let states = &data().map.states;
    // The number the save keeps is the place, from 1.
    for (i, s) in states.iter().enumerate() {
        assert_eq!(usize::from(s.id), i + 1, "the id of {}", s.key);
    }
    let now: Vec<String> = states.iter().map(|s| s.key.clone()).collect();
    let end = "A save of before has no region for them: it needs a rule that says which of its \
               states each one was part of.";
    keeps_its_order("states", "assets/map/provinces.ron, states", end, &now);
}

#[test]
fn countries_keep_their_order() {
    let list = &data().countries.countries;
    let now: Vec<String> = list.iter().map(|c| c.tag.clone()).collect();
    let end = "A save of before may already have a country born in play at that place \
               (`borders::op::ensure_country` puts it at the end): it needs a migration.";
    keeps_its_order("countries", "data/scenario/1925/countries.ron", end, &now);
}

#[test]
fn only_the_end_is_free() {
    let list = |s: &str| -> Vec<String> { s.split(' ').map(str::to_owned).collect() };
    let saved = list("a b c");
    assert_eq!(moved(&saved, &list("a b c")), None);
    assert_eq!(moved(&saved, &list("a b c d")), None);
    assert_eq!(moved(&saved, &list("a d b c")), Some((1, "b", "d")));
    assert_eq!(moved(&saved, &list("a c b")), Some((1, "b", "c")));
    assert_eq!(moved(&saved, &list("a b")), Some((2, "c", "nothing")));
}
