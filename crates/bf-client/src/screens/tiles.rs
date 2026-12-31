//! The blocks the country figures panel can show: each one an id kept in the HUD layout, an
//! icon, a name and where a click takes the player. The panel shows the blocks the player chose,
//! in their order: the first row large, the others compact.

use bf_ui_kit::Icon;

use super::population::Section;
use super::states_table as st;

/// Where a click on a block goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Open {
    Budget,
    Works,
    Money,
    Debt,
    Governing,
    Research,
    /// The country's own panel, which lists its area, its ranks and its subjects.
    Country,
    /// The population panel, scrolled to a section.
    Population(super::population::Section),
    /// The economy's table of states, the largest first by a column (`None`: by name).
    States(Option<usize>),
}

impl Open {
    /// Message id that says where the click leads.
    pub fn hint(self) -> &'static str {
        use super::population::Section;
        match self {
            Self::Budget => "tile-open-budget",
            Self::Works => "tile-open-works",
            Self::Money => "tile-open-money",
            Self::Debt => "tile-open-debt",
            Self::Governing => "tile-open-governing",
            Self::Research => "tile-open-research",
            Self::Country => "tile-open-country",
            Self::Population(Section::Top) => "tile-open-population",
            Self::Population(Section::Rates) => "tile-open-population-rates",
            Self::States(_) => "tile-open-states",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct TileDef {
    /// Id in the layout file.
    pub key: &'static str,
    pub icon: Icon,
    /// Message id of its name.
    pub name: &'static str,
    pub open: Option<Open>,
}

const fn t(key: &'static str, icon: Icon, name: &'static str, open: Option<Open>) -> TileDef {
    TileDef {
        key,
        icon,
        name,
        open,
    }
}

/// Every block, in the order the tray lists them.
pub const TILES: [TileDef; 26] = [
    // The figures the panel showed before it could be arranged, in their order. Four lead nowhere
    // yet: no window explains the quality of life, nor the country's shares of the world.
    t("quality", Icon::Heart, "bar-quality", None),
    t(
        "literacy",
        Icon::Book,
        "bar-literacy",
        Some(Open::States(Some(st::LITERACY))),
    ),
    t(
        "life",
        Icon::Hourglass,
        "bar-life",
        Some(Open::Population(Section::Rates)),
    ),
    t(
        "urban",
        Icon::City,
        "bar-urban",
        Some(Open::States(Some(st::URBAN))),
    ),
    t(
        "gdp-per-capita",
        Icon::Coin,
        "hud-per-capita",
        Some(Open::States(Some(st::INCOME))),
    ),
    t(
        "gdp",
        Icon::Chart,
        "bar-gdp",
        Some(Open::States(Some(st::GDP))),
    ),
    t(
        "population",
        Icon::People,
        "bar-population",
        Some(Open::Population(Section::Top)),
    ),
    t(
        "density",
        Icon::Density,
        "hud-density",
        Some(Open::States(Some(st::DENSITY))),
    ),
    t("area", Icon::Map, "hud-area", Some(Open::Country)),
    t("states", Icon::Grid, "hud-states", Some(Open::States(None))),
    t("gdp-share", Icon::Pie, "hud-gdp-share", None),
    t("pop-share", Icon::Globe, "hud-pop-share", None),
    t("rank-quality", Icon::Heart, "hud-rank-quality", None),
    t(
        "rank-population",
        Icon::People,
        "hud-rank-population",
        Some(Open::Country),
    ),
    t("subjects", Icon::Crown, "hud-subjects", Some(Open::Country)),
    // Figures the windows already show.
    t("treasury", Icon::Coins, "tile-treasury", Some(Open::Budget)),
    t("primary", Icon::Budget, "tile-primary", Some(Open::Budget)),
    t("balance", Icon::Coins, "tile-balance", Some(Open::Budget)),
    t("taxes", Icon::Coins, "tile-taxes", Some(Open::Budget)),
    t("debt", Icon::Chart, "tile-debt", Some(Open::Debt)),
    t(
        "inflation",
        Icon::Chart,
        "tile-inflation",
        Some(Open::Money),
    ),
    t(
        "policy-rate",
        Icon::Shield,
        "tile-policy-rate",
        Some(Open::Money),
    ),
    t(
        "legitimacy",
        Icon::Crown,
        "tile-legitimacy",
        Some(Open::Governing),
    ),
    t(
        "movements",
        Icon::People,
        "tile-movements",
        Some(Open::Governing),
    ),
    t("works", Icon::City, "tile-works", Some(Open::Works)),
    t(
        "research",
        Icon::Flask,
        "tile-research",
        Some(Open::Research),
    ),
];

/// The figures the map gives every country, in the order `top_bar::items` builds them.
pub const FIGURES: [&str; 15] = [
    "quality",
    "literacy",
    "life",
    "urban",
    "gdp-per-capita",
    "gdp",
    "population",
    "density",
    "area",
    "states",
    "gdp-share",
    "pop-share",
    "rank-quality",
    "rank-population",
    "subjects",
];

/// The blocks of a player who never arranged them: the panel as it always was, with the public
/// debt beside the GDP and, ahead of all, the week's primary result: whether what the player
/// decides pays for itself.
pub const DEFAULT: [&str; 15] = [
    "primary",
    "quality",
    "literacy",
    "life",
    "urban",
    "gdp-per-capita",
    "gdp",
    // The debt in sight: the owner looked for it and did not find the money tab. The ranks
    // left the default (still in the tray): the country's panel and the tips give them.
    "debt",
    "population",
    "density",
    "area",
    "states",
    "gdp-share",
    "pop-share",
    "subjects",
];

/// The figures out of a known whole, the only ones with a bar in the large row: years of life and
/// dollars have no ceiling to fill.
pub const SHARES: [&str; 3] = ["quality", "literacy", "urban"];

/// Blocks per row; the first row is the large one.
pub const COLS: usize = 5;
/// The most blocks the panel takes (four rows) and the fewest.
pub const MAX: usize = 20;
pub const MIN: usize = 1;

pub fn def(key: &str) -> Option<&'static TileDef> {
    TILES.iter().find(|t| t.key == key)
}

/// The sections of the overview panel, in their default order.
pub const SECTIONS: [(&str, Icon, &str); 3] = [
    ("works", Icon::City, "outliner-works"),
    ("research", Icon::Flask, "outliner-research"),
    ("pinned", Icon::Star, "outliner-pinned"),
];
