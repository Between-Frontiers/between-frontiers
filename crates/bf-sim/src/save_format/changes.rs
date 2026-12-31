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
        ty: "ExchangeState",
        field: "capital",
        why: "empty while the external balance does not move the exchange rate, as before the rule",
    },
    Added {
        ty: "GameWorld",
        field: "decisions",
        why: "a record no rule reads, empty until the first month looks at the player's country",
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
