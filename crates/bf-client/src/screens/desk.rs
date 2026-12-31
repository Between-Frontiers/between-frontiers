//! What the objects on the table around the map open (`map::table` says which one was clicked).
//! All of them are shortcuts: each place has its own way in on the HUD.

use bf_i18n::{Arg, I18n};
use bf_sim::war::Stage;
use laplace_schelling::calendar::Date;

use super::government::Tab;
use super::journal;
use crate::crisis_view::Role;
use crate::map::table::Object;
use crate::sim::Snapshot;
use crate::text::date_short;

/// Where a click on an object leads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Go {
    Folder(Tab),
    /// The laws, at the one being passed.
    Laws(Option<u16>),
    /// The Agendas, at an entry (`journal::Window::picked`) or at their start.
    Agendas(Option<String>),
    /// The drawing over the map.
    Pen,
    /// All sound on or off.
    Sound,
}

/// Something in the Agendas with a day to answer by.
struct Due {
    by: Date,
    entry: String,
    /// The text and the country of what another country sent; `None` for what comes from the
    /// player's own land or act.
    sent: Option<(&'static str, String)>,
}

/// What waits for a day, the nearest first.
fn dues(snap: &Snapshot) -> Vec<Due> {
    let weeks = |n: u16| Date::from_days(snap.date.to_days() + 7 * i64::from(n));
    let mut out = Vec::new();
    for l in snap.treaty_table.iter().flat_map(|t| &t.incoming) {
        out.push(Due {
            by: l.deadline,
            entry: format!("{}{}", journal::RECEIVED, l.id),
            sent: Some(("desk-proposal", l.from.clone())),
        });
    }
    for v in snap.crises.iter() {
        out.extend(v.calls.iter().map(|c| Due {
            by: weeks(c.weeks_left),
            entry: format!("{}{}", journal::CALL, c.war),
            sent: Some(("desk-call", c.ally.clone())),
        }));
        out.extend(
            (v.crises.iter())
                .filter(|c| c.stage == Stage::Waiting)
                .map(|c| Due {
                    by: weeks(c.weeks_left),
                    entry: format!("{}{}", journal::CRISIS, c.id),
                    sent: (c.role == Role::Target).then(|| ("desk-demand", c.by.clone())),
                }),
        );
    }
    for d in snap.demands.iter().flat_map(|v| &v.demands) {
        out.push(Due {
            by: d.view.deadline,
            entry: format!("{}{}", journal::DEMAND, d.view.unit),
            sent: None,
        });
    }
    out.sort_by_key(|d| d.by);
    out
}

/// The nearest of what is due that the object shows: the telegram only what someone sent.
fn due(object: Object, snap: &Snapshot) -> Option<Due> {
    let mut all = dues(snap).into_iter();
    match object {
        Object::Telegram => all.find(|d| d.sent.is_some()),
        _ => all.next(),
    }
}

/// Where a click on the object leads; `None` for one that only moves.
pub fn go(object: Object, snap: &Snapshot) -> Option<Go> {
    Some(match object {
        Object::Debt => Go::Folder(Tab::Ledger),
        Object::War => Go::Folder(Tab::Forces),
        Object::Treaties => Go::Agendas(Some(journal::AGREEMENTS.to_owned())),
        Object::Calendar | Object::Telegram => Go::Agendas(due(object, snap).map(|d| d.entry)),
        Object::Stamp => Go::Laws(
            (snap.laws.as_ref())
                .and_then(|l| l.bills.as_ref()?.open.as_ref())
                .map(|b| b.law),
        ),
        Object::Inkwell => Go::Folder(Tab::Laws),
        Object::Calculator => Go::Folder(Tab::Budget),
        Object::Radio | Object::Telephone => Go::Sound,
        Object::Pen => Go::Pen,
        Object::Cup | Object::Clip(_) => return None,
    })
}

/// What the click does, in the words of the place it opens.
pub fn label(i18n: &I18n, object: Object, snap: &Snapshot, muted: bool) -> Option<String> {
    let due = match object {
        Object::Calendar | Object::Telegram => due(object, snap),
        _ => None,
    };
    if let Some(d) = due {
        return Some(match (object, d.sent) {
            (Object::Telegram, Some((key, from))) => {
                let name = crate::text::country_name(i18n, &from);
                i18n.tr_args(key, &[("name", Arg::String(name))])
            }
            _ => i18n.tr_args("desk-due", &[("date", Arg::String(date_short(i18n, d.by)))]),
        });
    }
    Some(match go(object, snap)? {
        Go::Folder(tab) => i18n.tr(tab.label_key()),
        Go::Laws(Some(_)) => i18n.tr("desk-bill"),
        Go::Laws(None) => i18n.tr(Tab::Laws.label_key()),
        Go::Agendas(Some(_)) => i18n.tr("agreements-title"),
        Go::Agendas(None) => i18n.tr("journal-title"),
        Go::Pen => i18n.tr("desk-pen"),
        Go::Sound if muted => i18n.tr("desk-sound-on"),
        Go::Sound => i18n.tr("desk-sound-off"),
    })
}
