//! What changed in the types a save holds since saves were first written by names.
//!
//! A save reads field by field, by name, and anything that does not match refuses it. A change to
//! the types is accepted only by a line here, which says why it does no harm. `tests/world_schema.rs`
//! fails until the line is there; `docs/saves.pt-BR.md` has the steps.

use laplace_schelling::named::{Added, Changes, Renamed, Retired};

/// Fields that earlier saves lack. Each needs `#[serde(default)]` (or `default = "..."`), and the
/// default must be what the world of before was: an empty list for what no one had, not the start
/// value of a new campaign.
const ADDED: &[Added] = &[
    Added {
        ty: "GameWorld",
        field: "tech_orders",
        why: "no state ordered a technology before the orders existed",
    },
    Added {
        ty: "GameWorld",
        field: "exchange",
        why: "empty while the exchange rate and the tariff do not enter trade, as before the rules",
    },
    Added {
        ty: "GameWorld",
        field: "decisions",
        why: "a record no rule reads, empty until the first month looks at the player's country",
    },
    Added {
        ty: "GameWorld",
        field: "civil",
        why: "no country had split but the listed pairs, whose war `WarState::colonial` keeps: \
              no war, no law refused and no movement for the land",
    },
    Added {
        ty: "GameWorld",
        field: "tension",
        why: "no state's tension was reckoned; the first month with the switch on reckons it",
    },
    Added {
        ty: "Wedge",
        field: "crossed",
        why: "a record for the screens no rule reads, empty until the first week written with it",
    },
    Added {
        ty: "ArrivalState",
        field: "needed",
        why: "no history yet: the first week starts the average at what it imports",
    },
];

/// Fields that only earlier saves have.
const RETIRED: &[Retired] = &[];

/// Fields and variants with another name in earlier saves.
const RENAMED: &[Renamed] = &[];

pub const CHANGES: Changes = Changes {
    added: ADDED,
    retired: RETIRED,
    renamed: RENAMED,
};
