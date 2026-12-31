//! The same campaign writes the same save on one thread and on all of them.

use bf_sim::data::GameData;
use bf_sim::game::{GameCommand, Session};
use laplace_schelling::calendar::Date;

#[test]
fn a_save_does_not_depend_on_the_threads() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let data = GameData::load(&root).unwrap();
    let start = Date::new(1925, 1, 1);
    let save = |threads| {
        let mut s = Session::new(data.new_world(), 1925, start, threads, Some(data.rules()));
        s.submit(GameCommand::ChoosePlayer { tag: "BRA".into() });
        // Over the turn of a month.
        for _ in 0..40 {
            s.sim.step();
        }
        s.save_file("test", "").unwrap().content().unwrap()
    };
    let (one, all) = std::thread::scope(|s| {
        let one = s.spawn(|| save(1));
        let all = save(0);
        (one.join().unwrap(), all)
    });
    assert!(one == all, "the content of the two saves differs");
}
