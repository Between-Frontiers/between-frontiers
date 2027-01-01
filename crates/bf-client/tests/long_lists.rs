//! Every list that may pass twenty items has a search, a filter, an order and a count
//! (`docs/design-rules.md`, L1), or finding a line in it is a word hunt.
//!
//! A scrolling area does not tell a long list from a long page, and many lists scroll with the page
//! they are on. So each file of `src/screens/` says here how many scrolling areas it opens and which
//! lists it draws that may be long. A new file, a new area or a list with tools that is not here
//! fails the test: declare it. What still lacks its tools is `Pending`, and [`PENDING`] only goes
//! down.

use std::collections::BTreeSet;
use std::path::Path;

/// Lists still without their tools.
const PENDING: usize = 2;

enum How {
    /// `ListTools::new("<name>", …)` in the same file.
    Tools,
    /// Tools of its own, older than `ListTools`; it calls `list_tools::count`.
    Own,
    /// It looks long and is not: why.
    Short(&'static str),
    /// Still to do: why, or who does it.
    Pending(&'static str),
}
use How::{Own, Pending, Short, Tools};

struct Page {
    file: &'static str,
    /// `ScrollArea::` and `dossier::scroll(` in the file.
    scrolls: usize,
    lists: &'static [(&'static str, How)],
}

const fn page(file: &'static str, scrolls: usize, lists: &'static [(&'static str, How)]) -> Page {
    Page {
        file,
        scrolls,
        lists,
    }
}

const PAGES: &[Page] = &[
    page(
        "agreements.rs",
        0,
        &[
            ("agreements", Tools),
            ("agreements-ended", Tools),
            ("breaches", Tools),
            ("agreements-exits", Tools),
            ("reputations", Tools),
        ],
    ),
    page(
        "build_lens.rs",
        3,
        &[
            ("buildings", Own),
            ("works under way", Own),
            (
                "a menu of the lens",
                Short("orders, sectors, and the states with works"),
            ),
        ],
    ),
    page("country_find.rs", 1, &[("countries", Own)]),
    page("crisis.rs", 1, &[("demand-states", Tools)]),
    page("defence_table.rs", 0, &[("force-types", Tools)]),
    page("economy.rs", 1, &[("buildings", Own)]),
    page("embargo.rs", 0, &[("embargoes", Tools)]),
    page(
        "fleet.rs",
        0,
        &[("fleet-zones", Tools), ("fleet-coast", Tools)],
    ),
    page(
        "fronts.rs",
        1,
        &[("front-states", Tools), ("front-objective", Tools)],
    ),
    page(
        "game.rs",
        1,
        &[(
            "the panel of a country or a state",
            Short("a page of figures"),
        )],
    ),
    page(
        "goods_table.rs",
        2,
        &[
            ("goods", Own),
            (
                "the open good",
                Short("the makers and takers of one good, cut in the code"),
            ),
        ],
    ),
    page(
        "government.rs",
        1,
        &[(
            "the pages of the folder",
            Short("each page declares its own"),
        )],
    ),
    page(
        "history.rs",
        0,
        &[
            ("history-entries", Tools),
            ("history-agendas", Tools),
            ("characters", Tools),
        ],
    ),
    page(
        "influence.rs",
        3,
        &[
            ("influence", Tools),
            ("one pair", Short("the detail of a pair of countries")),
        ],
    ),
    page(
        "journal.rs",
        16,
        &[
            ("agendas", Tools),
            (
                "one agenda",
                Short("a page of text and at most a handful of choices"),
            ),
        ],
    ),
    page(
        "keys_editor.rs",
        2,
        &[
            ("keys", Tools),
            ("one command", Short("the keys of a command")),
        ],
    ),
    page("keys_sheet.rs", 1, &[("keys-sheet", Tools)]),
    page(
        "law_votes.rs",
        0,
        &[(
            "groups to win for a bill",
            Short("at most the eight interest groups of the catalogue"),
        )],
    ),
    page(
        "laws.rs",
        1,
        &[(
            "options of a law",
            Short("a law has fewer than ten options"),
        )],
    ),
    page("ledger.rs", 0, &[("ledger", Tools)]),
    page(
        "lens_panel.rs",
        2,
        &[
            (
                "lenses",
                Short("grouped by family, one family open at a time"),
            ),
            ("blocs of the legend", Short("cut in the code")),
        ],
    ),
    page("liberate.rs", 2, &[("liberate", Tools)]),
    page(
        "loans.rs",
        0,
        &[("loan-lend", Tools), ("loan-borrow", Tools)],
    ),
    page(
        "method_sheet.rs",
        1,
        &[(
            "goods of the method",
            Short("what one building takes and makes"),
        )],
    ),
    page("monuments.rs", 0, &[("monuments", Tools)]),
    page(
        "mood_chart.rs",
        1,
        &[("countries compared", Short("at most twelve"))],
    ),
    page("notices.rs", 0, &[("notices", Tools)]),
    page("orders.rs", 1, &[("orders", Tools)]),
    page(
        "outliner.rs",
        1,
        &[(
            "what goes on",
            Short("the works, the research and what the player pinned"),
        )],
    ),
    page(
        "pick.rs",
        2,
        &[
            ("pick-countries", Tools),
            ("the country picked", Short("a page of figures")),
        ],
    ),
    page(
        "population.rs",
        1,
        &[
            ("population-states", Tools),
            ("waves", Tools),
            ("waves-ended", Tools),
        ],
    ),
    page(
        "relations.rs",
        0,
        &[("truces", Tools), ("causes-of-war", Tools)],
    ),
    page(
        "research_order.rs",
        1,
        &[(
            "the order",
            Short("one technology and the terms of its order"),
        )],
    ),
    page(
        "resettle.rs",
        0,
        &[("resettle", Tools), ("resettle-orders", Tools)],
    ),
    page(
        "saves.rs",
        4,
        &[
            ("campaigns", Tools),
            ("points", Tools),
            ("rules of a new campaign", Short("a page of choices")),
        ],
    ),
    page(
        "scorch.rs",
        0,
        &[("scorch-regions", Tools), ("scorch-burned", Tools)],
    ),
    page(
        "settings.rs",
        1,
        &[("settings", Short("a page of choices"))],
    ),
    page("states_table.rs", 1, &[("states", Own)]),
    page(
        "status.rs",
        3,
        &[("status-units", Tools), ("status-lines", Tools)],
    ),
    page("tariff_goods.rs", 0, &[("tariff by good", Own)]),
    page("tariffs.rs", 0, &[("tariff-partners", Tools)]),
    page(
        "trade_lens.rs",
        3,
        &[
            ("goods", Own),
            ("countries", Own),
            (
                "the sheet of a country",
                Short("figures and a handful of actions"),
            ),
        ],
    ),
    page(
        "treaty_sheet.rs",
        5,
        &[
            ("clause-states", Tools),
            (
                "the states of the proposal by name",
                Short("the running text of what is sent"),
            ),
            ("clauses", Short("fewer than ten in each drawer")),
            (
                "the sheet and its summary",
                Short("what the player put in the proposal"),
            ),
        ],
    ),
    page("supply_terms.rs", 1, &[("supply-goods", Tools)]),
    page(
        "troops.rs",
        6,
        &[
            // The sheet scrolls whole on a low screen; the list inside filters, sorts and pages.
            ("the divisions of a group", Own),
            (
                "places, destinations and those on their way",
                Short("a line for each front, home and the reserve"),
            ),
            (
                "the orders to confirm and the sheet of a place",
                Short("a handful of figures and groups"),
            ),
        ],
    ),
    page(
        "war.rs",
        4,
        &[
            (
                "wars ended",
                Short("the last three (`war_view::ENDED_KEPT`)"),
            ),
            (
                "the pages of the window",
                Short("each page declares its own"),
            ),
        ],
    ),
    page(
        "works.rs",
        0,
        &[
            (
                "building to raise",
                Pending("redone with the lens of construction"),
            ),
            (
                "state to build in",
                Pending("redone with the lens of construction"),
            ),
        ],
    ),
    page("works_queue.rs", 0, &[("works under way", Own)]),
];

/// Files that draw no list which may pass twenty items: pages of figures, bars, forms, drawings on
/// the map, and lists cut in the code.
const NO_LONG_LIST: &[&str] = &[
    "agenda_decisions.rs",
    "budget.rs",
    "campaign.rs",
    "country_panel.rs",
    "debt.rs",
    "defence_folder.rs",
    "defence_strip.rs",
    "demand.rs",
    "desk.rs",
    "economic_crisis.rs",
    "folder_offer.rs",
    "folders_overview.rs",
    "folders_rail.rs",
    "forces.rs",
    "gold.rs",
    "gold_decision.rs",
    "gov_ui.rs",
    "governing.rs",
    "hud_edit.rs",
    "issuance.rs",
    "law_decree.rs",
    "law_hold.rs",
    "law_term.rs",
    "levers.rs",
    "lines_map.rs",
    "list_tools.rs",
    "loading.rs",
    "map_menu.rs",
    "map_pick.rs",
    "menu.rs",
    "methods.rs",
    "migration_law.rs",
    "mod.rs",
    "money.rs",
    "money_folder.rs",
    "nuclear.rs",
    "occupation.rs",
    "payroll.rs",
    "pen.rs",
    "primary.rs",
    "propaganda.rs",
    "research.rs",
    "research_folder.rs",
    "research_queue.rs",
    "research_way.rs",
    "sea_lens.rs",
    "seek.rs",
    "shortcuts_chip.rs",
    "state_panel.rs",
    "state_sale.rs",
    "tax_folder.rs",
    "tech_unlocks.rs",
    "tiles.rs",
    "top_bar.rs",
    "trade.rs",
    "trade_folder.rs",
    "treasury_folder.rs",
    "treaty_meter.rs",
    "treaty_table.rs",
    "war_economy.rs",
    "works_folder.rs",
    "works_lines.rs",
    "works_order.rs",
    "works_weights.rs",
];

/// A source without comments, tests and white space, so that a line break hides nothing.
fn code(path: &Path) -> String {
    std::fs::read_to_string(path)
        .unwrap()
        .split("#[cfg(test)]")
        .next()
        .unwrap()
        .lines()
        .map(|l| l.split("//").next().unwrap())
        .flat_map(|l| l.chars().filter(|c| !c.is_whitespace()))
        .collect()
}

/// The names given to `ListTools::new("…"`.
fn tools_of(code: &str) -> BTreeSet<String> {
    code.split("ListTools::new(\"")
        .skip(1)
        .map(|rest| rest.split('"').next().unwrap().to_owned())
        .collect()
}

#[test]
fn every_long_list_has_its_tools() {
    let screens = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/screens");
    let files: BTreeSet<String> = std::fs::read_dir(&screens)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|f| f.ends_with(".rs"))
        .collect();
    assert!(files.len() > 50, "only {} sources read", files.len());
    let mut wrong = Vec::new();
    let mut seen = BTreeSet::new();
    let declared = PAGES.iter().map(|p| p.file);
    for file in declared.chain(NO_LONG_LIST.iter().copied()) {
        if !seen.insert(file) {
            wrong.push(format!("{file} is declared twice"));
        }
        if !files.contains(file) {
            wrong.push(format!("{file} is declared and is not there"));
        }
    }
    for file in &files {
        if !seen.contains(file.as_str()) {
            wrong.push(format!("{file} does not say which long lists it draws"));
            continue;
        }
        let code = code(&screens.join(file));
        let page = PAGES.iter().find(|p| p.file == file);
        let scrolls =
            code.matches("ScrollArea::").count() + code.matches("dossier::scroll(").count();
        let expected = page.map_or(0, |p| p.scrolls);
        if scrolls != expected {
            wrong.push(format!(
                "{file} opens {scrolls} scrolling areas, {expected} declared: does the new one \
                 hold a list that may pass twenty items?"
            ));
        }
        let lists = page.map_or(&[][..], |p| p.lists);
        let used = tools_of(&code);
        for (name, how) in lists {
            let fault = match how {
                Tools => (!used.contains(*name)).then_some("no ListTools of this name"),
                Own => (!code.contains("list_tools::count(")).then_some("no count"),
                Short(why) | Pending(why) => why.is_empty().then_some("no reason"),
            };
            if let Some(fault) = fault {
                wrong.push(format!("{file}, {name}: {fault}"));
            }
        }
        for name in &used {
            if !lists
                .iter()
                .any(|(n, how)| n == name && matches!(how, Tools))
            {
                wrong.push(format!("{file}: ListTools {name:?} is not declared"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn the_lists_without_tools_only_go_down() {
    let left: Vec<String> = PAGES
        .iter()
        .flat_map(|p| p.lists.iter().map(move |l| (p.file, l)))
        .filter_map(|(file, (name, how))| match how {
            Pending(why) => Some(format!("{file}, {name}: {why}")),
            _ => None,
        })
        .collect();
    assert!(
        left.len() == PENDING,
        "{} lists without tools, {PENDING} kept. More: give the new one its tools (`ListTools`). \
         Fewer: lower PENDING.\n{}",
        left.len(),
        left.join("\n")
    );
}

/// Two lists of one name would share what the player searched.
#[test]
fn each_list_has_a_name_of_its_own() {
    let mut names = BTreeSet::new();
    for (name, how) in PAGES.iter().flat_map(|p| p.lists) {
        if matches!(how, Tools) {
            assert!(names.insert(name), "two lists are called {name:?}");
        }
    }
}
