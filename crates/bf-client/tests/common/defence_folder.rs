//! France played past its first January with the defence folder at work
//! (`tests/folder_defence_layout.rs`, `tests/shots_folder_defence.rs`): the military share and
//! the orders the folder moved in the run, and a nuclear programme and a law it proposes. The data must be
//! loaded with `RULES`.

use bf_sim::delegation::{Motive, Offer, RareAct};
use bf_sim::game::{GameCommand, Session, Switches};
use laplace_schelling::calendar::Date;
use std::sync::Mutex;

pub const TAG: &str = "FRA";
pub const RULES: &str = "war,crisis,forces,ai_budget,threat_orders,ai_nuclear,ai_mobilise,reserve_cohorts,folder_delegation";

/// The campaign under the rules of `d`, played once for each set of rules in a test binary: the
/// next test with the same rules opens the save of the first.
pub fn campaign(d: &bf_sim::data::GameData) -> Session {
    static PLAYED: Mutex<Vec<(Switches, Vec<u8>)>> = Mutex::new(Vec::new());
    let mut played = PLAYED.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, save)) = played.iter().find(|(rules, _)| *rules == d.switches) {
        return Session::load(save, 2, Some(d.rules())).expect("the save reads");
    }
    let s = play(d);
    played.push((d.switches, s.save("test", "folder").unwrap()));
    s
}

fn play(d: &bf_sim::data::GameData) -> Session {
    let start = Date::new(1925, 1, 1);
    let mut s = Session::new(d.new_world(), 1925, start, 2, Some(d.rules()));
    s.submit(GameCommand::ChoosePlayer { tag: TAG.into() });
    s.sim.run_until(Date::new(1926, 1, 16));
    let law = d
        .rules()
        .politics
        .and_then(|p| p.law("selective_service"))
        .unwrap() as u16;
    // The programme comes decades later, and the law with a threat: only the offers are put here.
    let folders = &mut s.sim.world_mut().delegation;
    if folders.country.is_some() {
        folders.offers.push(Offer {
            act: RareAct::NuclearProgramme { share: 2 },
            motive: Motive::RivalBomb,
            year: 1926,
            month: 1,
            refused: false,
        });
        folders.offers.push(Offer {
            act: RareAct::ConscriptionLaw { law },
            motive: Motive::Drive(430),
            year: 1926,
            month: 1,
            refused: false,
        });
    }
    s
}
