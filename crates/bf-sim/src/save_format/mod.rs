//! The world snapshot's format: the world and the keys of its catalogues, written by names
//! ([`laplace_schelling::named`]).
//!
//! ```text
//! | "BFWN" | named(Snapshot { catalog: Option<CatalogKeys>, world: GameWorld }) |
//! ```
//!
//! The keys of the catalogues the world indexes by position ([`catalog::CatalogKeys`]) let a
//! save outlive a technology added in the middle of the tree ([`catalog::fit`]).
//!
//! # Changing what the world saves
//!
//! A field may come, go or change its name in [`GameWorld`], in any part of it or in a command:
//! one line in [`CHANGES`] says so and why it does no harm. `tests/world_schema.rs` names the
//! lines that are missing. There is no version to raise and no layout to freeze. The steps are in
//! `docs/saves.pt-BR.md`.
//!
//! # The saves of before
//!
//! ```text
//! | "BFWD" | version: u32 LE | n: u32 LE | postcard(Option<CatalogKeys>): n bytes | postcard(GameWorld) |
//! ```
//!
//! Version 128 is the last of them: [`postcard_128`] reads it by its schema. The ones before it
//! go through the chain of frozen layouts in [`compat`]. Snapshots from before that header
//! (versions 0 to 6) start straight with the world's postcard, whose first byte is the length of
//! the scenario's name: never `B`. All of this only reads, and goes away before the release.

pub mod catalog;
mod changes;
pub mod compat;
mod postcard_128;
pub mod schema;

pub use catalog::{CatalogError, CatalogKeys};
pub use changes::CHANGES;

use laplace_schelling::named::{self, Differences};
use laplace_schelling::save::{SaveError, SaveFile, decode_snapshot, encode_snapshot, read_header};
use serde::{Deserialize, Serialize};

use crate::game::{GAME_ID, GameCommand, GameWorld};

/// Marks a snapshot written by names.
pub const NAMED_MAGIC: [u8; 4] = *b"BFWN";

/// Marks a snapshot in postcard, with a version.
pub const WORLD_MAGIC: [u8; 4] = *b"BFWD";

/// The last version of the world written in postcard. The list is closed: the format by names has
/// no versions.
///
/// 0. before the communities in the population;
/// 1. the communities;
/// 2. the border state;
/// 3. the ledger of debts between states;
/// 4. debts agreed by treaty (`DebtTerm::Agreement`) and the dissolution of a country
///    (`Operation::Dissolve`): variants added at the end of their enums, so a version 3 world
///    reads as a 4;
/// 5. research that costs (public works with research, a research priority in the laws);
/// 6. foreign capital (`GameWorld::foreign`);
/// 7. the influence state (`GameWorld::influence`);
/// 8. the treaty state (`GameWorld::treaties`: recognition between states);
/// 9. the armed forces (`GameWorld::war`);
/// 10. trade by pair (`Economy::trade`), the last field of the economy;
/// 11. schooling by cohort and level (`GameWorld::education`), the last field of the world;
/// 14. capital that crosses borders: the works paid from abroad and the reinvested earnings
///     (`ForeignState::building`, `retained`);
/// 15. the orders of forces (`CountryWar::queue`, `Formation::raised`);
/// 16. the record of each line of the ledger (`paid`, `written_off`, `status`, closed lines in
///     `Ledger::closed`) and the agreements signed in play (`TreatyState::agreements`);
/// 17. the independence state (`GameWorld::independence`);
/// 18. the budget's levers (`GameWorld::levers`), the last field of the world;
/// 20. crises and wars (`WarState::conflicts`). 19 was held for another PR and is never
///     written;
/// 21. the order of the public works and the works asked for (`LeversState::works_order`,
///     `requests`);
/// 22. the breaches of clauses in force and the causes they give (`TreatyState::breaches`,
///     `causes`);
/// 23. the calls of third parties to war (`Conflicts::calls`);
/// 24. the reputation of breaches (`TreatyState::reputation`, `reputation_on`);
/// 25. the negotiation table (`TreatyState::table`: proposals open and closed);
/// 26. the war on land (`WarState::fighting`: control, advance, postures, losses);
/// 29. the composition of the forces (`WarState::composition`);
/// 30. the tariff tables by good and partner, and last week's customs revenue
///     (`GameWorld::tariffs`), the last field of the world;
/// 31. the embargoes (`TariffState::embargoes`);
/// 32. the balance of payments (`GameWorld::payments`), the last field of the world;
/// 33. the generation of the armies (`Fighting::doctrine`);
/// 34. the colonial wars (`WarState::colonial`);
/// 35. the war at sea (`WarState::sea`);
/// 36. the reserves of settlement (`GameWorld::reserves`);
/// 37. the nuclear programmes (`WarState::nuclear`);
/// 38. the nuclear tests and the crisis rung (`NuclearState::tested`, `blocked`);
/// 39. the nuclear use (`NuclearState::taboo`, `last_use`, `dead`, `uses`);
/// 40. the fallout (`NuclearState::fallout`);
/// 41. the gold standard's regimes (`GameWorld::gold`);
/// 42. private capital (`GameWorld::capital`) and its lines in the balance of payments
///     (`payments::Lines::capital_in` to `capital_income_paid`);
/// 43. the stocks by market (`GameWorld::stocks`);
/// 44. the gold standard's monetary base (`gold::Standing::base_other`);
/// 45. the yearly series for the charts (`GameWorld::series`);
/// 46. the reserves by cohort (`WarState::reserve`);
/// 47. the reach of the mass media (`GameWorld::media`);
/// 48. scorched earth (`WarState`, #360);
/// 49. the movement against the war (`WarState::antiwar`, #362);
/// 50. the methods fixed, the state's levels and its open orders (`GameWorld::industry`), the
///     last field of the world.
/// 59. the support for the movement by community (`GameWorld::community_support`), now the
///     last field of the world.
/// 74. the self-rule granted by bond (`GameWorld::self_rule_grants`, I2), the last field of the
///     world.
/// 75. the historical entries (`GameWorld::history_entries`, H2), the last field of the world.
/// 76. the goods that settle apart in the metropole and the colonies (`GameWorld::split_goods`,
///     NLD1), the last field of the world.
/// 77. the historical pressure (`GameWorld::history_pressure`, H3), the last field of the world.
/// 78. the casus belli (`GameWorld::casus_belli`, H4), the last field of the world.
/// 79. the historical characters (`GameWorld::characters`, H7), the last field of the world.
/// 80. `Enactor::Led` (H7b), a variant at the end: a version 79 world reads as an 80.
/// 81. the demobilization in installments (`GameWorld::war_demob`, D1), the last field of the
///     world.
/// 82. the trades of the people in uniform (`GameWorld::called`), the last field of the world.
/// 83. the farms' own productivity (`GameWorld::farms`, OF1), the last field of the world.
/// 84. the years of the drive to rearm (`GameWorld::drive_years`, MB1), the last field of the
///     world.
/// 86. the plants that change method level by level (`GameWorld::switching`, TM1), the last field
///     of the world.
/// 87. who lost a living (`GameWorld::livelihood`, DEP1), the last field of the world.
/// 88. the share market (`GameWorld::shares`), the last field of the world.
/// 89. the mood of the share market (`GameWorld::mood`), the last field of the world.
/// 90. what the roundings leave out (`GameWorld::remainders`), the last field of the world.
/// 91. what the ended claims leave (`GameWorld::claim_memory`), the last field of the world.
/// 92. the tension of the agendas (`GameWorld::agenda_tension`), the last field of the world.
/// 93. what pays for the AI's rearmament in peace (`GameWorld::rearmament`), the last field of the world.
/// 94. what the land pays (`GameWorld::farm_pay`).
/// 95. the training standards of the armies (`GameWorld::training`).
/// 96. the rivalry of the great powers (`GameWorld::rivalry`), the last field of the world.
/// 97. the custom of small families (`GameWorld::family_custom`, NE1-B), the last field of the
///     world.
/// 98. the land of a farm level in each state (`GameWorld::farm_land`), the last field of the world.
/// 99. the monuments begun (`GameWorld::monuments`), the last field of the world.
/// 100. the pace of the tractor in each country (`GameWorld::tractors`), the last field of the
///      world.
/// 101. the folders of the player's government (`GameWorld::delegation`), the last field of the
///      world.
/// 102. the central bank by cause (`CentralBank::ByCause`): a variant added at the end of its
///      enum, so a version 101 world reads as a 102.
/// 103. the life of 1925 (`GameWorld::life_start`, VP1), the last field of the world.
/// 104. the defence folder (`delegation::Lever`, `Motive` and `RareAct`): variants added at the
///      end of their enums, so a version 103 world reads as a 104.
/// 105. the months of service and the conscription law in the defence folder: variants of the same
///      enums, at the end, so a version 104 world reads as a 105.
/// 106. the research focus and the public works in their folders: variants of the same enums, at
///      the end, so a version 105 world reads as a 106. With the folders already open, a focus
///      or weights set there are marked as the player's (`hand_set`).
/// 107. the productivity of industry and of services in each state (`GameWorld::sectors`).
/// 108. the treasury folder: variants of `delegation::Lever` at the end, so a version 107 world
///      reads as a 108. With the folders already open, a deficit cap or purchases set there are
///      marked as the player's (`treasury_hand_set`).
/// 109. the levels of mobilization (`GameWorld::mobilization`).
/// 110. what is kept only to be shown (`GameWorld::records`).
/// 111. the tension and the strikes in peace (`GameWorld::strikes`).
/// 112. what the sellers of the goods that clear apart got (`GameWorld::sales`).
/// 113. the player's contingents (`GameWorld::contingents`).
/// 114. `Enactor::Programme`, a variant at the end: a version 113 world reads as a 114.
/// 115. the power lines between states (`GameWorld::power_lines`).
/// 116. who governs each country (`GameWorld::governing`).
/// 117. the volunteers' part-time forces (`GameWorld::part_time`).
/// 118. the lines going up, what is asked of them and the player's requests
///      (`PowerLinesState::{works, asked, due, requests}`).
/// 119. the economic crisis of each country (`GameWorld::slump`).
/// 120. the men disbanded and not yet in the reserve (`GameWorld::discharged`).
/// 121. the journeys of the contingents (`Contingent::march`).
/// 122. the goals of men by theatre and who is out of them (`CountryContingents::goals`,
///      `Contingent::pinned`).
/// 123. the laws on their way (`GameWorld::bills`).
/// 124. what the player ordered against an economic crisis (`GameWorld::crisis_orders`).
/// 125. the decrees (`GameWorld::decrees`) and `Enactor::Overturned`, a variant at the end.
/// 126. the generations the player chooses and the men under refit (`CountryWar::choices`,
///      `Formation::refit`), and the numbers of the orders (`ForceOrder::id`,
///      `CountryWar::next_order`).
/// 127. the laws taking hold little by little (`GameWorld::rollouts`).
/// 128. the methods fixed state by state (`GameWorld::state_methods`).
///
/// Versions 12 and 13 were held for the orders and the independence PRs; 14 landed first, so
/// the orders came after it, and 12 and 13 were never written. 85 was held too, never written.
pub const WORLD_VERSION: u32 = 128;

/// The first format of the save's container written by names. The ones before hold a world in
/// postcard.
pub const NAMED_FORMAT: u32 = 4;

/// Why a snapshot does not read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WorldError {
    /// Written by a newer build than this one.
    Newer { found: u32, supported: u32 },
    /// The bytes do not decode as any known version.
    Malformed(SaveError),
}

impl std::fmt::Display for WorldError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            WorldError::Newer { found, supported } => write!(
                f,
                "world format {found} is newer than this build reads ({supported})"
            ),
            WorldError::Malformed(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for WorldError {}

/// What a snapshot holds. The name is part of the format, in the writer and in the reader.
#[derive(Serialize)]
#[serde(rename = "Snapshot")]
struct SnapshotRef<'a> {
    catalog: Option<&'a CatalogKeys>,
    world: &'a GameWorld,
}

#[derive(Deserialize)]
struct Snapshot {
    catalog: Option<CatalogKeys>,
    world: GameWorld,
}

/// The world, with the keys of the catalogues it was played with.
pub fn encode_world(
    world: &GameWorld,
    catalog: Option<&CatalogKeys>,
) -> Result<Vec<u8>, SaveError> {
    let body = named::to_vec(&SnapshotRef { catalog, world })
        .map_err(|e| SaveError::Encode(e.to_string()))?;
    let mut out = Vec::with_capacity(NAMED_MAGIC.len() + body.len());
    out.extend_from_slice(&NAMED_MAGIC);
    out.extend_from_slice(&body);
    Ok(out)
}

/// The world as version 128 wrote it, while its types are still those, and the technologies
/// ordered, which the tests that read the saves of before cut off themselves: the fields that came
/// after these, at the end of the world, are left out. It goes with those tests.
#[doc(hidden)]
pub fn encode_world_postcard(
    world: &GameWorld,
    catalog: Option<&CatalogKeys>,
) -> Result<Vec<u8>, SaveError> {
    let keys = encode_snapshot(&catalog)?;
    let mut body = encode_snapshot(world)?;
    let orders = encode_snapshot(&world.tech_orders)?;
    body.truncate(postcard_128::length(&body)? + orders.len());
    let mut out = Vec::with_capacity(12 + keys.len() + body.len());
    out.extend_from_slice(&WORLD_MAGIC);
    out.extend_from_slice(&WORLD_VERSION.to_le_bytes());
    let n = u32::try_from(keys.len()).map_err(|e| SaveError::Encode(e.to_string()))?;
    out.extend_from_slice(&n.to_le_bytes());
    out.extend_from_slice(&keys);
    out.extend_from_slice(&body);
    Ok(out)
}

/// The header of a snapshot in postcard and its world's bytes.
pub struct Split<'a> {
    pub version: u32,
    /// The catalogues' keys; `None` when the header could not hold them (a newer version) or
    /// the writer had no catalogue.
    pub catalog: Option<CatalogKeys>,
    pub body: &'a [u8],
}

/// The header of a snapshot in postcard; `None` for one without it, or written by names.
pub fn split(bytes: &[u8]) -> Option<Split<'_>> {
    let rest = bytes.strip_prefix(&WORLD_MAGIC)?;
    let (v, rest) = rest.split_at_checked(4)?;
    let version = u32::from_le_bytes(v.try_into().ok()?);
    if version > WORLD_VERSION {
        return Some(Split {
            version,
            catalog: None,
            body: rest,
        });
    }
    let (n, rest) = rest.split_at_checked(4)?;
    let n = usize::try_from(u32::from_le_bytes(n.try_into().ok()?)).ok()?;
    let (keys, body) = rest.split_at_checked(n)?;
    Some(Split {
        version,
        catalog: decode_snapshot::<Option<CatalogKeys>>(keys).ok().flatten(),
        body,
    })
}

/// A snapshot read into today's types.
pub struct Decoded {
    pub world: GameWorld,
    /// The keys of the catalogues it was written with, when it has them.
    pub catalog: Option<CatalogKeys>,
    /// The entries of [`CHANGES`] it went through. With none, the world is the one that was saved.
    pub differences: Differences,
}

/// Decodes a snapshot written by names, or in postcard by any version up to [`WORLD_VERSION`].
pub fn decode(bytes: &[u8]) -> Result<Decoded, WorldError> {
    let malformed = |e: SaveError| WorldError::Malformed(e);
    let mut out = if let Some(body) = bytes.strip_prefix(&NAMED_MAGIC) {
        let (s, differences) = named::from_slice::<Snapshot>(body, &CHANGES)
            .map_err(|e| malformed(SaveError::Malformed(format!("snapshot: {e}"))))?;
        Decoded {
            world: s.world,
            catalog: s.catalog,
            differences,
        }
    } else if let Some(s) = split(bytes) {
        if s.version > WORLD_VERSION {
            return Err(WorldError::Newer {
                found: s.version,
                supported: WORLD_VERSION,
            });
        }
        let (world, differences) = migrate(s.version, s.body).map_err(malformed)?;
        Decoded {
            world,
            catalog: s.catalog,
            differences,
        }
    } else if bytes.starts_with(&WORLD_MAGIC) {
        return Err(malformed(SaveError::Truncated));
    } else {
        let (world, differences) = decode_legacy(bytes).map_err(malformed)?;
        Decoded {
            world,
            catalog: None,
            differences,
        }
    };
    let w = &mut out.world;
    // The markets carry a copy of the levers, not saved.
    w.levers.sync(&mut w.econ.markets);
    w.confidence.sync(&mut w.econ.markets);
    w.tech_orders.sync(&mut w.econ.markets);
    w.exchange.arrival.sync(&mut w.econ.markets);
    // So do the regions of their farms' productivity.
    w.farms.sync(&mut w.econ.regions);
    w.farm_land.sync(&mut w.econ.regions);
    w.sectors.sync(&mut w.econ.regions);
    Ok(out)
}

/// The world of [`decode`].
pub fn decode_world(bytes: &[u8]) -> Result<GameWorld, WorldError> {
    decode(bytes).map(|d| d.world)
}

/// Reads the world of version `v` and steps it up to today's types.
pub fn migrate(v: u32, body: &[u8]) -> Result<(GameWorld, Differences), SaveError> {
    if v == WORLD_VERSION {
        return postcard_128::read(body);
    }
    migrate_older(v, body).map(|w| (w, Differences::default()))
}

/// The worlds of before version 128.
fn migrate_older(v: u32, body: &[u8]) -> Result<GameWorld, SaveError> {
    use compat::*;
    let v11: V11 = match v {
        0 => v10_to_v11(v9_to_v10(v8_to_v9(v7_to_v8(v6_to_v7(v5_to_v6(v2_to_v5(
            v1_to_v2(v0_to_v1(decode_snapshot(body)?)),
        ))))))),
        1 => v10_to_v11(v9_to_v10(v8_to_v9(v7_to_v8(v6_to_v7(v5_to_v6(v2_to_v5(
            v1_to_v2(decode_snapshot(body)?),
        ))))))),
        2 => v10_to_v11(v9_to_v10(v8_to_v9(v7_to_v8(v6_to_v7(v5_to_v6(v2_to_v5(
            decode_snapshot(body)?,
        ))))))),
        // Version 3 lacks only enum variants added at the end since: its bytes read as 4.
        3 | 4 => v10_to_v11(v9_to_v10(v8_to_v9(v7_to_v8(v6_to_v7(v5_to_v6(v4_to_v5(
            decode_snapshot(body)?,
        ))))))),
        5 => v10_to_v11(v9_to_v10(v8_to_v9(v7_to_v8(v6_to_v7(v5_to_v6(
            decode_snapshot(body)?,
        )))))),
        6 => v10_to_v11(v9_to_v10(v8_to_v9(v7_to_v8(v6_to_v7(decode_snapshot(
            body,
        )?))))),
        7 => v10_to_v11(v9_to_v10(v8_to_v9(v7_to_v8(decode_snapshot(body)?)))),
        8 => v10_to_v11(v9_to_v10(v8_to_v9(decode_snapshot(body)?))),
        9 => v10_to_v11(v9_to_v10(decode_snapshot(body)?)),
        10 => v10_to_v11(decode_snapshot(body)?),
        11 => decode_snapshot(body)?,
        14 => return Ok(v15_to_v16(v14_to_v15(decode_snapshot(body)?))),
        15 => return Ok(v15_to_v16(decode_snapshot(body)?)),
        16 => return Ok(v16_to_v17(decode_snapshot(body)?)),
        17 => return Ok(v17_to_v18(decode_snapshot(body)?)),
        18 => return Ok(v18_to_v20(decode_snapshot(body)?)),
        20 => return Ok(v20_to_v21(decode_snapshot(body)?)),
        21 => return Ok(v21_to_v22(decode_snapshot(body)?)),
        22 => return Ok(v22_to_v23(decode_snapshot(body)?)),
        23 => return Ok(v23_to_v24(decode_snapshot(body)?)),
        24 => return Ok(v24_to_v25(decode_snapshot(body)?)),
        25 => return Ok(v25_to_v26(decode_snapshot(body)?)),
        26 => return Ok(v26_to_v27(decode_snapshot(body)?)),
        27 => return Ok(v27_to_v28(decode_snapshot(body)?)),
        28 => return Ok(v28_to_v29(decode_snapshot(body)?)),
        29 => return Ok(v29_to_v30(decode_snapshot(body)?)),
        30 => return Ok(v30_to_v31(decode_snapshot(body)?)),
        31 => return Ok(v31_to_v32(decode_snapshot(body)?)),
        32 => return Ok(v32_to_v33(decode_snapshot(body)?)),
        33 => return Ok(v33_to_v34(decode_snapshot(body)?)),
        34 => return Ok(v34_to_v35(decode_snapshot(body)?)),
        35 => return Ok(v35_to_v36(decode_snapshot(body)?)),
        36 => return Ok(v36_to_v37(decode_snapshot(body)?)),
        37 => return Ok(v37_to_v38(decode_snapshot(body)?)),
        38 => return Ok(v38_to_v39(decode_snapshot(body)?)),
        39 => return Ok(v39_to_v40(decode_snapshot(body)?)),
        40 => return Ok(v40_to_v41(decode_snapshot(body)?)),
        41 => return Ok(v41_to_v42(decode_snapshot(body)?)),
        42 => return Ok(v42_to_v43(decode_snapshot(body)?)),
        43 => return Ok(v43_to_v44(decode_snapshot(body)?)),
        44 => return Ok(v44_to_v45(decode_snapshot(body)?)),
        45 => return Ok(v45_to_v46(decode_snapshot(body)?)),
        46 => return Ok(v46_to_v47(decode_snapshot(body)?)),
        47 => return Ok(v47_to_v48(decode_snapshot(body)?)),
        48 => return Ok(v48_to_v49(decode_snapshot(body)?)),
        49 => return Ok(v49_to_v50(decode_snapshot(body)?)),
        50 => return Ok(v50_to_v51(decode_snapshot(body)?)),
        51 => return Ok(v51_to_v52(decode_snapshot(body)?)),
        52 => return Ok(v52_to_v53(decode_snapshot(body)?)),
        53 => return Ok(v53_to_v54(decode_snapshot(body)?)),
        54 => return Ok(v54_to_v55(decode_snapshot(body)?)),
        55 => return Ok(v55_to_v56(decode_snapshot(body)?)),
        56 => return Ok(v56_to_v57(decode_snapshot(body)?)),
        57 => return Ok(v57_to_v58(decode_snapshot(body)?)),
        58 => return Ok(v58_to_v59(decode_snapshot(body)?)),
        59 => return Ok(v59_to_v60(decode_snapshot(body)?)),
        60 => return Ok(v60_to_v61(decode_snapshot(body)?)),
        61 => return Ok(v61_to_v62(decode_snapshot(body)?)),
        62 => return Ok(v62_to_v63(decode_snapshot(body)?)),
        63 => return Ok(v63_to_v64(decode_snapshot(body)?)),
        64 => return Ok(v64_to_v65(decode_snapshot(body)?)),
        65 => return Ok(v65_to_v66(decode_snapshot(body)?)),
        66 => return Ok(v66_to_v67(decode_snapshot(body)?)),
        67 => return Ok(v67_to_v68(decode_snapshot(body)?)),
        68 => return Ok(v68_to_v69(decode_snapshot(body)?)),
        69 => return Ok(v69_to_v70(decode_snapshot(body)?)),
        70 => return Ok(v70_to_v71(decode_snapshot(body)?)),
        71 => return Ok(v71_to_v72(decode_snapshot(body)?)),
        72 => return Ok(v72_to_v73(decode_snapshot(body)?)),
        73 => return Ok(v73_to_v74(decode_snapshot(body)?)),
        74 => return Ok(v74_to_v75(decode_snapshot(body)?)),
        75 => return Ok(v75_to_v76(decode_snapshot(body)?)),
        76 => return Ok(v76_to_v77(decode_snapshot(body)?)),
        77 => return Ok(v77_to_v78(decode_snapshot(body)?)),
        78 => return Ok(v78_to_v79(decode_snapshot(body)?)),
        // 79 → 80 only adds `Enactor::Led` (H7b): a version 79 body reads as an 80.
        79 | 80 => return Ok(v80_to_v81(decode_snapshot(body)?)),
        81 => return Ok(v81_to_v82(decode_snapshot(body)?)),
        82 => return Ok(v82_to_v83(decode_snapshot(body)?)),
        83 => return Ok(v83_to_v84(decode_snapshot(body)?)),
        84 => return Ok(v84_to_v86(decode_snapshot(body)?)),
        86 => return Ok(v86_to_v87(decode_snapshot(body)?)),
        87 => return Ok(v87_to_v88(decode_snapshot(body)?)),
        88 => return Ok(v88_to_v89(decode_snapshot(body)?)),
        89 => return Ok(v89_to_v90(decode_snapshot(body)?)),
        90 => return Ok(v90_to_v91(decode_snapshot(body)?)),
        91 => return Ok(v91_to_v92(decode_snapshot(body)?)),
        92 => return Ok(v92_to_v93(decode_snapshot(body)?)),
        93 => return Ok(v93_to_v94(decode_snapshot(body)?)),
        94 => return Ok(v94_to_v95(decode_snapshot(body)?)),
        95 => return Ok(v95_to_v96(decode_snapshot(body)?)),
        96 => return Ok(v96_to_v97(decode_snapshot(body)?)),
        97 => return Ok(v97_to_v98(decode_snapshot(body)?)),
        98 => return Ok(v98_to_v99(decode_snapshot(body)?)),
        99 => return Ok(v99_to_v100(decode_snapshot(body)?)),
        100 => return Ok(v100_to_v101(decode_snapshot(body)?)),
        101 | 102 => {
            let w = hand_set(v102_to_v103(decode_snapshot(body)?));
            return Ok(treasury_hand_set(w));
        }
        103..=105 => {
            let w = hand_set(v106_to_v107(decode_snapshot(body)?));
            return Ok(treasury_hand_set(w));
        }
        106 => return Ok(treasury_hand_set(v106_to_v107(decode_snapshot(body)?))),
        107 => return Ok(treasury_hand_set(v108_to_v109(decode_snapshot(body)?))),
        108 => return Ok(v108_to_v109(decode_snapshot(body)?)),
        109 => return Ok(v109_to_v110(decode_snapshot(body)?)),
        110 => return Ok(v110_to_v111(decode_snapshot(body)?)),
        111 => return Ok(v111_to_v112(decode_snapshot(body)?)),
        112 => return Ok(v112_to_v113(decode_snapshot(body)?)),
        // 113 → 114 only added `Enactor::Programme`: a version 113 body reads as a 114.
        113 | 114 => return Ok(v114_to_v115(decode_snapshot(body)?)),
        115 => return Ok(v115_to_v116(decode_snapshot(body)?)),
        116 => return Ok(v116_to_v117(decode_snapshot(body)?)),
        117 => return Ok(v117_to_v118(decode_snapshot(body)?)),
        118 => return Ok(v118_to_v119(decode_snapshot(body)?)),
        119 => return Ok(v119_to_v120(decode_snapshot(body)?)),
        120 => return Ok(v120_to_v121(decode_snapshot(body)?)),
        121 => return Ok(v121_to_v122(decode_snapshot(body)?)),
        122 => return Ok(v122_to_v123(decode_snapshot(body)?)),
        123 => return Ok(v123_to_v124(decode_snapshot(body)?)),
        124 => return Ok(v124_to_v125(decode_snapshot(body)?)),
        125 => return Ok(v125_to_v126(decode_snapshot(body)?)),
        126 => return Ok(v126_to_v127(decode_snapshot(body)?)),
        127 => return Ok(v127_to_v128(decode_snapshot(body)?)),
        _ => return Err(SaveError::Malformed(format!("unknown world version {v}"))),
    };
    Ok(v15_to_v16(v14_to_v15(v11_to_v14(v11))))
}

/// Before version 106 no folder held the research focus nor the weights of the public works of the
/// country the folders looked at, so what is set there is the player's.
fn hand_set(w: GameWorld) -> GameWorld {
    use crate::delegation::Lever::{ResearchFocus, WorksWeights};
    let Some(ci) = w.delegation.country.map(usize::from) else {
        return w;
    };
    let focus = w.research.focus.get(ci).copied().flatten().is_some();
    let weights = w
        .econ
        .markets
        .get(ci)
        .is_some_and(|m| m.budget.priority != crate::econ::public::DEFAULT_PRIORITY);
    mark(w, [(focus, ResearchFocus), (weights, WorksWeights)])
}

/// Before version 108 no folder held the deficit cap nor the purchases of the country the folders
/// looked at, so what is fixed there is the player's.
fn treasury_hand_set(w: GameWorld) -> GameWorld {
    use crate::delegation::Lever::{DeficitCap, Purchases};
    let Some(ci) = w.delegation.country.map(usize::from) else {
        return w;
    };
    let l = w.levers.of(ci);
    let (cap, goods) = (l.deficit_cap.is_some(), l.purchases.is_some());
    mark(w, [(cap, DeficitCap), (goods, Purchases)])
}

/// Marks as the player's the levers that are set.
fn mark(mut w: GameWorld, levers: [(bool, crate::delegation::Lever); 2]) -> GameWorld {
    for (set, lever) in levers {
        if set && !w.delegation.taken.contains(&lever) {
            w.delegation.taken.push(lever);
        }
    }
    w
}

/// A snapshot written before the header: the version is not written, so the layouts are tried
/// newest first. Postcard reads a prefix and ignores the rest, so a layout with fewer fields
/// would read a newer snapshot wrongly; and a newer layout reads an older snapshot only with
/// its missing tail of empty lists padded in (one zero byte each).
fn decode_legacy(bytes: &[u8]) -> Result<(GameWorld, Differences), SaveError> {
    let first = migrate(WORLD_VERSION, bytes);
    if first.is_ok() {
        return first;
    }
    // This build's world cut short of its tail of empty lists, before any older layout: since
    // the economy gained its trade state, an older layout would misread its bytes.
    let pad = |k: usize| {
        let mut p = bytes.to_vec();
        p.resize(bytes.len() + k, 0);
        p
    };
    for k in 1..=8 {
        if let Ok(w) = migrate(WORLD_VERSION, &pad(k)) {
            return Ok(w);
        }
    }
    for v in [9, 8, 7, 6, 5, 4, 2] {
        if let Ok(w) = migrate(v, bytes) {
            return Ok(w);
        }
    }
    // Version 1 (no border state), and the ledger written before the border state on some
    // branches: read with the border state's empty lists padded in.
    for k in 1..=8 {
        let padded = pad(k);
        for v in [9, 8, 7, 6, 5, 4, 2] {
            if let Ok(w) = migrate(v, &padded) {
                return Ok(w);
            }
        }
    }
    migrate(0, bytes).or(first)
}

/// What the campaign list shows of a save without loading it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SaveInfo {
    /// Version of the game that wrote it.
    pub game_version: String,
    /// Version of the world's postcard; `None` when it has none (written by names, or before the
    /// versions).
    pub world_version: Option<u32>,
}

impl SaveInfo {
    /// This build reads it.
    pub fn readable(&self) -> bool {
        self.world_version.is_none_or(|v| v <= WORLD_VERSION)
    }
}

/// Reads what a save says of itself, without its world.
pub fn inspect(bytes: &[u8]) -> Result<SaveInfo, SaveError> {
    let (format, header) = read_header(bytes, GAME_ID)?;
    let world_version = if format < NAMED_FORMAT {
        let file: SaveFile<GameCommand> = SaveFile::decode(bytes, GAME_ID, &CHANGES)?;
        split(&file.snapshot).map(|s| s.version)
    } else {
        None
    };
    Ok(SaveInfo {
        game_version: header.game_version,
        world_version,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use laplace_schelling::hash::hash_of;

    fn world() -> GameWorld {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        crate::data::GameData::load(&root).unwrap().new_world()
    }

    #[test]
    fn a_world_reads_back_the_same() {
        let w = world();
        let bytes = encode_world(&w, None).unwrap();
        let back = decode(&bytes).unwrap();
        assert!(back.differences.is_exact());
        assert_eq!(hash_of(&back.world), hash_of(&w));
        assert!(encode_world(&back.world, None).unwrap() == bytes);
    }

    /// The memory a save's lists may take is far from what a world's do.
    #[test]
    fn a_world_reads_in_a_tenth_of_the_memory_allowed() {
        let bytes = laplace_schelling::named::to_vec(&world()).unwrap();
        let tenth = laplace_schelling::named::MAX_MEMORY / 10;
        laplace_schelling::named::from_slice_within::<GameWorld>(&bytes, &CHANGES, tenth).unwrap();
    }

    #[test]
    fn version_128_reads_by_its_schema_and_a_newer_one_is_refused() {
        let w = world();
        let keys = CatalogKeys {
            techs: vec!["radio".into()],
            ..Default::default()
        };
        let bytes = encode_world_postcard(&w, Some(&keys)).unwrap();
        assert_eq!(split(&bytes).map(|s| s.version), Some(WORLD_VERSION));
        let back = decode(&bytes).unwrap();
        assert_eq!(back.catalog, Some(keys));
        assert_eq!(hash_of(&back.world), hash_of(&w));
        // The same value the old reader gave, in every field.
        let whole = encode_snapshot(&w).unwrap();
        assert!(encode_snapshot(&back.world).unwrap() == whole);
        // A snapshot without the header reads as before.
        assert_eq!(whole[0], w.scenario.len() as u8);
        assert_eq!(hash_of(&decode_world(&whole).unwrap()), hash_of(&w));
        let mut newer = bytes.clone();
        newer[4..8].copy_from_slice(&(WORLD_VERSION + 1).to_le_bytes());
        assert_eq!(
            decode_world(&newer).err(),
            Some(WorldError::Newer {
                found: WORLD_VERSION + 1,
                supported: WORLD_VERSION
            })
        );
        for cut in [10, 40, bytes.len() / 2] {
            assert!(decode(&bytes[..cut]).is_err(), "cut at {cut}");
        }
        // The schema reads to the end of what version 128 had. Fields added since then at the end
        // of the world come after it, so the last byte it needs is looked for, not assumed.
        let (mut refused, mut read) = (bytes.len() / 2, bytes.len());
        while read - refused > 1 {
            let cut = (refused + read) / 2;
            match decode(&bytes[..cut]) {
                Ok(_) => read = cut,
                Err(_) => refused = cut,
            }
        }
        let least = decode(&bytes[..read]).unwrap();
        assert_eq!(hash_of(&least.world), hash_of(&back.world), "cut at {read}");
    }

    /// The stage of a crisis and that of a technology are two types: version 128's schema had only
    /// the second, and a crisis under way did not read.
    #[test]
    fn a_crisis_of_version_128_keeps_its_stage() {
        use crate::war::{Crisis, Stage};
        let mut w = world();
        let stages = [Stage::Waiting, Stage::Refused, Stage::Accepted];
        for (id, stage) in (1..).zip(stages) {
            w.war.conflicts.crises.push(Crisis {
                id,
                by: 0,
                target: 1,
                demand: crate::treaty::Proposal {
                    side_a: vec!["BRA".into()],
                    side_b: vec!["ARG".into()],
                    clauses: Vec::new(),
                    term_years: None,
                    notice_years: 0,
                },
                weeks_left: 3,
                stage,
                casus_belli: false,
            });
        }
        let old = encode_world_postcard(&w, None).unwrap();
        for bytes in [old, encode_world(&w, None).unwrap()] {
            let back = decode(&bytes).unwrap().world;
            assert_eq!(back.war.conflicts.crises, w.war.conflicts.crises);
            assert_eq!(hash_of(&back), hash_of(&w));
        }
    }

    /// Unlike the test above, this one goes on when the types change: the world it reads is of
    /// 2025, with lists cut short, and not one to simulate.
    #[test]
    fn a_world_written_by_version_128_reads() {
        let bytes = include_bytes!("../../tests/schema/world-v128.postcard");
        let (w, _) = migrate(WORLD_VERSION, bytes).unwrap();
        assert!(w.player.is_some());
        assert!(!w.countries.is_empty());
        let named = named::to_vec(&w).unwrap();
        let (back, differences) = named::from_slice::<GameWorld>(&named, &CHANGES).unwrap();
        assert!(differences.is_exact());
        assert!(named::to_vec(&back).unwrap() == named);
    }
}
