//! A work the simulation refuses is told among the notices, once however many levels were asked
//! for, with the way to the works.

mod common;

use std::time::{Duration, Instant};

use bf_client::notices::{Goto, Kind, Reader};
use bf_client::refusals::Dropped;
use bf_client::sim::{Command, Extras, SimHandle, Snapshot};
use bf_i18n::{I18n, Locale};
use bf_sim::data::GameData;
use bf_sim::game::{GameCommand, Session};
use common::layout::root;
use laplace_schelling::calendar::Date;

fn wait(sim: &SimHandle, ok: impl Fn(&Snapshot) -> bool) -> Snapshot {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(120) {
        let settled = sim.settled();
        let s = sim.snapshot();
        if settled && ok(&s) {
            return s;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    panic!("no such snapshot in two minutes");
}

#[test]
fn a_refused_work_is_told_once_with_the_way_out() {
    let names = GameData::profile(&root().join("data"), "play").expect("the play profile");
    let data = GameData::load_with(&root(), &names).expect("game data");
    let start = Date::new(1925, 1, 1);
    let mut s = Session::new(data.new_world(), 7, start, 2, Some(data.rules()));
    s.submit(GameCommand::ChoosePlayer { tag: "BRA".into() });
    let w = s.world();
    let ci = w.countries.iter().position(|(_, c)| c.tag == "BRA");
    let abroad = (w.econ.regions.iter())
        .position(|r| Some(usize::from(r.market)) != ci)
        .expect("another country") as u32;
    let railway = data.catalogue.building("railway").expect("the railway") as u16;
    let sim = SimHandle::start(s, Some(data.rules()), Extras::default(), || {});
    let mut reader = Reader::default();
    reader.look(&wait(&sim, |_| true), false, false);
    for _ in 0..3 {
        sim.send(Command::Issue(GameCommand::AddWork {
            tag: "BRA".into(),
            region: abroad,
            kind: railway,
        }));
    }
    let snap = wait(&sim, |s| !s.dropped.is_empty());
    assert_eq!(snap.dropped.len(), 1, "{:?}", snap.dropped);
    reader.look(&snap, false, false);
    let told = reader
        .notices()
        .iter()
        .find(|n| n.kind == Kind::OrderRefused);
    let told = told.expect("the notice of the refusal");
    assert_eq!((told.goto(), told.events.len()), (&Goto::Works, 1));
    for locale in [Locale::PtBr, Locale::En] {
        let i18n = I18n::load(&root().join("assets/i18n"), locale).expect("the texts");
        let Dropped::Work { .. } = &snap.dropped[0].what else {
            panic!("a work was asked for");
        };
        let (what, why) = snap.dropped[0].what.words(&i18n, None);
        assert!(
            !what.contains("refusal-") && !why.contains("refusal-"),
            "{what}: {why}"
        );
        assert_eq!(why, i18n.tr("build-refusal-foreign"));
    }
}
