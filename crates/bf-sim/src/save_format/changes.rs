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
        field: "budget_classes",
        why: "no weekly appropriations existed and the old spending rule remains the default",
    },
    Added {
        ty: "GameWorld",
        field: "tech_orders",
        why: "no state ordered a technology before the orders existed",
    },
    Added {
        ty: "Fighting",
        field: "battles",
        why: "no save had an open battle: the switch was off in every profile until they were saved",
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
        ty: "WarMemory",
        field: "peaces",
        why: "how a country stood when it left a war was lost at the peace; the first month with the \
              switch on starts the record",
    },
    Added {
        ty: "GameWorld",
        field: "tension",
        why: "no state's tension was reckoned; the first month with the switch on reckons it",
    },
    Added {
        ty: "GameWorld",
        field: "state_sales",
        why: "no state had levels on sale before it could sell them",
    },
    Added {
        ty: "Budget",
        field: "state_sales",
        why: "no treasury was paid for a level before the sales existed",
    },
    Added {
        ty: "GameWorld",
        field: "supply",
        why: "no supply contract was in force before they existed",
    },
    Added {
        ty: "Market",
        field: "contracted",
        why: "no good left a market under contract before they existed",
    },
    Added {
        ty: "Unit",
        field: "seized",
        why: "no unit remembered an occupation before the rule that reads it",
    },
    Added {
        ty: "WarMemory",
        field: "apart",
        why: "who broke away in a war was not kept; the first month with the switch on writes down \
              the wars under way",
    },
    Added {
        ty: "GameWorld",
        field: "house",
        why: "no house voted the laws; the first day with the switch on seats the player's",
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
