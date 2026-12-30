//! The nuclear programme on the Agendas: offered once the country understands fission or another
//! tested a bomb, never before, and gone from the offers with one under way.

use std::path::PathBuf;

use bf_client::forces_view::{ProgrammeView, programme_view};
use bf_client::screens::agenda_decisions::programme_page;
use bf_sim::game::{GameCommand, Session};
use bf_sim::research::Stage;
use laplace_schelling::calendar::Date;

#[test]
fn a_programme_is_offered_with_fission_or_a_foreign_bomb() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let data = bf_sim::data::GameData::load_with(&root, "forces,crisis,war").expect("game data");
    let rules = data.rules();
    let setup = rules.fight.as_ref().and_then(|f| f.programme.clone());
    let setup = setup.expect("the programme's rule");
    let tree = rules.tree.clone().expect("the tree");
    let catalogue = rules.catalogue.clone();
    let military = rules.war.as_ref().expect("the forces").0.clone();
    let world = data.new_world();
    let mut s = Session::new(world, 7, Date::new(1925, 1, 1), 1, Some(rules));
    s.submit(GameCommand::ChoosePlayer { tag: "FRA".into() });
    s.sim.step();
    let at = |s: &Session, tag: &str| {
        let mut all = s.world().countries.iter();
        all.position(|(_, c)| c.tag == tag).expect("the country")
    };
    let (fra, usa) = (at(&s, "FRA"), at(&s, "USA"));
    let read = |s: &Session| -> ProgrammeView {
        programme_view(s.world(), &catalogue, &military, &setup, &tree, fra).expect("the view")
    };

    let p = read(&s);
    assert_eq!(p.offer, None, "1925: no fission and no bomb");
    assert!(!programme_page(&p));

    // The country's own bomb is no reason; another's is, and it is named.
    s.sim.world_mut().war.nuclear.tested = vec![fra as u16];
    assert_eq!(read(&s).offer, None);
    s.sim.world_mut().war.nuclear.tested = vec![usa as u16];
    let offer = read(&s).offer.expect("a foreign bomb");
    assert_eq!(
        (offer.fission, offer.tested),
        (false, vec!["USA".to_owned()])
    );

    s.sim.world_mut().war.nuclear.tested.clear();
    let fission = setup.chain[0];
    s.sim.world_mut().research.stage[fra][fission] = Stage::Science;
    let p = read(&s);
    assert!(
        p.offer
            .as_ref()
            .is_some_and(|o| o.fission && o.tested.is_empty())
    );
    assert!(programme_page(&p));
}
