//! The law on its way to a vote, and the one that fell a short time ago (switch `law_takes_time`,
//! `bf_sim::bills`).

use bf_sim::bills::WHOLE;
use bf_sim::game::GameWorld;
use laplace_schelling::calendar::Date;

use super::{Condition, Entry, Kind, Screen, Tone, Value, entry, label};

/// Days a defeat stays among the matters.
const TOLD: i64 = 90;

pub(super) fn entries<'a>(
    world: &GameWorld,
    c: usize,
    date: Date,
    law_key: &dyn Fn(u16) -> &'a str,
    out: &mut Vec<Entry>,
) {
    let name = |l: u16| format!("law-{}", law_key(l));
    if let Some(b) = world.bills.of(c) {
        let mut e = entry(
            Kind::PendingLaw(b.law),
            Tone::Neutral,
            label("bill-journal-title").key("law", name(b.law)),
            label("bill-journal-cause"),
            Screen::Laws,
        );
        e.enter
            .push(Condition::new(label("bill-journal-enter")).holds(true));
        e.exit
            .push(Condition::new(label("bill-journal-exit")).holds(false));
        let share = b.done as f32 / WHOLE as f32;
        let text = label("bill-journal-progress").value("share", Value::Share(share.into()));
        e.progress = Some((share, text));
        e.completes = Some(label("journal-pending-completes").key("law", name(b.law)));
        out.push(e);
    }
    let lately = |d: Date| date.to_days() - d.to_days() < TOLD;
    for r in &world.bills.rests {
        if usize::from(r.country) != c || !lately(r.fell) {
            continue;
        }
        let mut e = entry(
            Kind::PendingLaw(r.law),
            Tone::Warning,
            label("bill-fell-title").key("law", name(r.law)),
            label("bill-fell-cause"),
            Screen::Laws,
        );
        e.enter
            .push(Condition::new(label("bill-fell-enter")).holds(true));
        e.exit
            .push(Condition::new(label("bill-fell-exit")).holds(false));
        out.push(e);
    }
}
