//! The game on the Laplace-Schelling engine: world state, commands, systems, sessions.
//!
//! Phase 0 has no economy yet. The world holds the scenario's countries as the simulation will
//! see them, the player's choice, and a yearly census of world totals. That is enough to run the
//! real tick, hash, save and replay path from the first campaign on.
//!
//! **Adding a field to `GameWorld` or to anything in it changes the save's format.** Raise
//! `save_format::WORLD_VERSION`, freeze the old layout in `save_format::compat`, write the
//! step from it, add it to the test of every version and bless the new schema: the steps are
//! in [`crate::save_format`] and in `docs/saves.pt-BR.md`.

use laplace_schelling::command::{CommandLog, Issuer, Stamped};
use laplace_schelling::hash::{HashState, StateHash, StateHasher, hash_of};
use laplace_schelling::named::Differences;
use laplace_schelling::save::{SaveError, SaveFile, SaveHeader};
use laplace_schelling::schedule::{Access, Cadence, Clock, ResourceId, Schedule, System, TickCtx};
use laplace_schelling::{Command, Date, Fixed, Id, Simulation, Table};
use serde::{Deserialize, Serialize};

use std::sync::Arc;

use crate::econ::Catalogue;
use crate::econ::refusal::{LineRefusal, Refused, WorkRefusal};
use crate::scenario::CountryDef;

/// Identifier written in every save; a save of another game is refused.
pub const GAME_ID: &str = "between-frontiers";
/// Issuer of commands from the local player.
pub const PLAYER: Issuer = 0;

/// Marker for country ids.
pub struct Country;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CountryState {
    pub tag: String,
    /// Metropole population.
    pub population: i64,
    /// Metropole GDP per capita, 2011 international dollars.
    pub gdp_per_capita: i64,
    pub colonial_population: i64,
    pub colonial_gdp_per_capita: i64,
}

impl CountryState {
    pub fn from_def(def: &CountryDef) -> Self {
        let (cp, cg) = def.colonies.as_ref().map_or((0, 0), |c| {
            (c.population as i64, i64::from(c.gdp_per_capita))
        });
        Self {
            tag: def.tag.clone(),
            population: def.population as i64,
            gdp_per_capita: i64::from(def.gdp_per_capita),
            colonial_population: cp,
            colonial_gdp_per_capita: cg,
        }
    }

    /// GDP of metropole and colonies, in dollars.
    pub fn total_gdp(&self) -> i64 {
        self.population * self.gdp_per_capita
            + self.colonial_population * self.colonial_gdp_per_capita
    }
}

impl HashState for CountryState {
    fn hash_state(&self, h: &mut StateHasher) {
        h.write_str(&self.tag);
        h.write_i64(self.population);
        h.write_i64(self.gdp_per_capita);
        h.write_i64(self.colonial_population);
        h.write_i64(self.colonial_gdp_per_capita);
    }
}

/// World totals taken on January 1st.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CensusRecord {
    pub date: Date,
    pub population: i64,
    pub gdp: i64,
}

impl HashState for CensusRecord {
    fn hash_state(&self, h: &mut StateHasher) {
        self.date.hash_state(h);
        h.write_i64(self.population);
        h.write_i64(self.gdp);
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameWorld {
    pub scenario: String,
    pub player: Option<Id<Country>>,
    pub countries: Table<Country, CountryState>,
    pub census: Vec<CensusRecord>,
    /// Markets, regions, pops and plants; empty when the game runs without an economy.
    #[serde(default)]
    pub econ: crate::econ::Economy,
    /// Stage of every technology in every country; empty without the research data.
    #[serde(default)]
    pub research: crate::research::ResearchState,
    /// Laws in force, interest groups and movements of every country; empty without the
    /// politics data.
    #[serde(default)]
    pub politics: crate::polity::PoliticsState,
    /// Age pyramids, vital rates and migration links; empty without an economy.
    #[serde(default)]
    pub demography: crate::demography::DemographyState,
    /// Border operations queued and run, and the subjects' overlords once one ran.
    #[serde(default)]
    pub borders: crate::borders::BordersState,
    /// Plants built by foreign funds, by cohort, and the expropriations; empty until foreign
    /// capital moves (`docs/foreign-capital.pt-BR.md`).
    #[serde(default)]
    pub foreign: crate::foreign_stakes::ForeignState,
    /// Goodwill between countries and the influence map of the month; empty without the rules of
    /// influence.
    #[serde(default)]
    pub influence: crate::influence::InfluenceState,
    /// Recognition between states (and, as they enter the tick, agreements and breaches);
    /// empty without the treaty data.
    #[serde(default)]
    pub treaties: crate::treaty::TreatyState,
    /// Armed forces of every country; empty without the military data (`docs/war.pt-BR.md`,
    /// "Forças em paz").
    #[serde(default)]
    pub war: crate::war::WarState,
    /// Schooling by cohort and level and the adult literacy campaigns (`demography::education`).
    #[serde(default)]
    pub education: crate::demography::education::EducationState,
    /// Colonial units and their independence movements (`docs/borders.pt-BR.md`, section 11);
    /// empty when independence by movement is off.
    #[serde(default)]
    pub independence: crate::borders::independence::IndependenceState,
    /// What each government fixed over the budget's rule (`econ::levers`); empty while every
    /// country follows the rule. Each market carries a copy (`Market::levers`).
    #[serde(default)]
    pub levers: crate::econ::levers::LeversState,
    /// The governments' tariff tables by good and partner, and last week's customs revenue
    /// (`econ::customs::TariffState`, owner's decisions CT1 to CT3); empty while every country
    /// follows the historical rule.
    #[serde(default)]
    pub tariffs: crate::econ::customs::TariffState,
    /// The balance of payments by country: goods, services, income, transfers and the financial
    /// account, by week and year (`econ::payments`). A record: no rule reads it, and the hash
    /// leaves it out.
    #[serde(default)]
    pub payments: crate::econ::payments::PaymentsState,
    /// Each country's reserves, gold and foreign exchange, and what settlement moved
    /// (`econ::payments::settle`, `Switches::payments_settle`); empty while it is off.
    #[serde(default)]
    pub reserves: crate::econ::payments::ReservesState,
    /// Each country's exchange regime under the gold standard and the record of its changes
    /// (`econ::gold`, `Switches::gold_standard`); empty while it is off.
    #[serde(default)]
    pub gold: crate::econ::gold::GoldState,
    /// The private claims across borders and each country's capital controls (`econ::capital`,
    /// `Switches::capital_follows_rate`); empty while it is off.
    #[serde(default)]
    pub capital: crate::econ::capital::CapitalState,
    /// Each market's stock of the storable goods (`econ::stock`, `Switches::market_stock`);
    /// empty while it is off.
    #[serde(default)]
    pub stocks: crate::econ::stock::StockState,
    /// Yearly series for the charts (`econ::series`): a record, out of the hash.
    #[serde(default)]
    pub series: crate::econ::series::SeriesState,
    /// The reach of the mass media (`media`, `Switches::media`); empty while it is off.
    #[serde(default)]
    pub media: crate::media::MediaState,
    /// The methods the governments fixed and the levels the state owns (`econ::industry`);
    /// empty while nobody fixed or built anything.
    #[serde(default)]
    pub industry: crate::econ::industry::IndustryState,
    /// The peace dividend's reference by market (`econ::public::follow_military`, switch
    /// `peace_dividend`): the military room's average of about a year. Empty while it is off.
    #[serde(default)]
    pub dividend: Vec<Fixed>,
    /// The treaty caps by type the players confirmed passing and the denunciations still to
    /// price (`war::arms`, switch `arms_by_type`); empty while nobody did either.
    #[serde(default)]
    pub arms: crate::war::arms::ArmsState,
    /// The support for the independence movement by community in every colonial unit
    /// (`borders::independence`, switch `community_support`); empty while it is off.
    #[serde(default)]
    pub community_support: crate::borders::independence::CommunityState,
    /// The war economy (`war::conversion`, switch `war_economy`): the levels in conversion and
    /// converted, and the shares the governments fixed; empty while nothing converted.
    #[serde(default)]
    pub war_economy: crate::war::conversion::WarEconomyState,
    /// The grievances of the neutrals harmed by a blockade (`war::grievance`, switch
    /// `blockade_grievance`, NB1); empty while it is off.
    #[serde(default)]
    pub grievance: crate::war::grievance::GrievanceState,
    /// AL10: where each country keeps its secret breach abroad (`war::arms::ArmsAbroad`, switch
    /// `arms_abroad`); empty while nobody moved one.
    #[serde(default)]
    pub arms_abroad: crate::war::arms::ArmsAbroad,
    /// FN1b: the transport the army ordered in each region last week
    /// (`war::supply_path::ArmyTransport`, switch `army_transport`); empty out of war.
    #[serde(default)]
    pub army_transport: crate::war::supply_path::ArmyTransport,
    /// FN19a: what the AI remembers of each country's unemployment and devaluation on gold
    /// (`econ::gold::AiMemory`, switch `ai_currency`); empty while the switch is off.
    #[serde(default)]
    pub ai_currency: crate::econ::gold::AiMemory,
    /// FN8: what each country remembers of its wars (`war::memory::WarMemory`, switch
    /// `war_memory`); empty while the switch is off.
    #[serde(default)]
    pub war_memory: crate::war::memory::WarMemory,
    /// FN7: the resistance in each occupied region (`war::resistance::ResistanceState`,
    /// switch `occupation_resistance`); empty while the switch is off.
    #[serde(default)]
    pub occupation_resistance: crate::war::resistance::ResistanceState,
    /// IU1 and IU2: the player's war levers in place of the rules (`war::levers::WarLevers`);
    /// empty while no government set one.
    #[serde(default)]
    pub war_levers: crate::war::levers::WarLevers,
    /// FN4: the ships' and aircraft's cohorts (`war::aging::ForceAges`, switch `force_aging`);
    /// empty while the switch is off.
    #[serde(default)]
    pub force_ages: crate::war::aging::ForceAges,
    /// FN5: the warhead caps the players set (`GameCommand::WarheadCap`), (country, cap),
    /// sorted; read with the switch `warhead_cap`.
    #[serde(default)]
    pub warhead_caps: Vec<(u16, u32)>,
    /// C1: the series the confidence system will read (`econ::confidence_series`), by month and
    /// by year. A record only: nothing reads it and the hash leaves it out.
    #[serde(default)]
    pub confidence_series: crate::econ::confidence_series::ConfidenceSeries,
    /// C2: what each market's investment fund owes the savers (`econ::private_debt`, switch
    /// `private_debt`); empty while it is off.
    #[serde(default)]
    pub private_debt: crate::econ::private_debt::PrivateDebtState,
    /// C3: the confidence of each market (`econ::confidence`, switch `confidence`); empty while
    /// it is off.
    #[serde(default)]
    pub confidence: crate::econ::confidence::ConfidenceState,
    /// I2 (`Switches::self_rule_by_bond`): the self-rule each owner granted, by the bond of its
    /// units (`data/borders/colonial_bonds.ron`), in the order granted; empty while it is off.
    #[serde(default)]
    pub self_rule_grants: Vec<(u16, crate::scenario::SubjectKind)>,
    /// H2: the historical entries of `data/history/entries.ron` in the run
    /// (`history_entries`, switch `history_entries`); empty while it is off.
    #[serde(default)]
    pub history_entries: crate::history_entries::EntriesState,
    /// NLD1 (`econ::split`, `Switches::split_nontradeables`): by region, the split goods
    /// (`Catalogue::split` order) as its part of the market, metropole or colonies, saw them
    /// last week; a price of zero where the good does not settle apart. Empty off, and for a
    /// region of a market without colonies.
    #[serde(default)]
    pub split_goods: Vec<Vec<crate::econ::state::LocalGood>>,
    /// H3: the historical pressure's factor of each country's movements (`history_pressure`,
    /// switch `history_pressure`); empty while it is off.
    #[serde(default)]
    pub history_pressure: crate::history_pressure::PressureState,
    /// H4: the casus belli gathered each month and the grudge against a demand without one
    /// (`war::casus_belli`, switch `casus_belli`); empty while it is off.
    #[serde(default)]
    pub casus_belli: crate::war::casus_belli::CasusBelliState,
    /// H7: the historical characters of `data/history/characters.ron` and the head of government
    /// of each country (`characters`, switch `characters`); empty while it is off.
    #[serde(default)]
    pub characters: crate::characters::CharactersState,
    /// D1: the installment of each country bringing its reservists home (`war::demob`, switch
    /// `demob_follows_war`); empty while it is off and in peace.
    #[serde(default)]
    pub war_demob: crate::war::demob::DemobState,
    /// The people in uniform by the trade they left, by region (`econ::called`, switch
    /// `call_up_from_all`); empty while it is off. Written with the economy (`ECON`).
    #[serde(default)]
    pub called: crate::econ::called::CalledState,
    /// Farms' productivity relative to the rest of their state's economy (`econ::farms`, switch
    /// `farm_productivity_seed`); empty while it is off. Written with the economy (`ECON`).
    #[serde(default)]
    pub farms: crate::econ::farms::FarmsState,
    /// How many Januaries in a row each country's drive to rearm has been high or low
    /// (`war::mobilise`, switch `law_by_years`); empty while it is off. Written with the politics
    /// (`POLITY`).
    #[serde(default)]
    pub drive_years: crate::war::mobilise::DriveYears,
    /// The levels waiting for the equipment of a new method (`econ::switching`, switch
    /// `switch_by_level`); empty while it is off. Written with the economy (`ECON`).
    #[serde(default)]
    pub switching: crate::econ::switching::SwitchingState,
    /// Who lost a job or an income from the land, by region (`econ::livelihood`, switch
    /// `lost_living` or `laid_off_wait`); empty while both are off. Written with the economy (`ECON`).
    #[serde(default)]
    pub livelihood: crate::econ::livelihood::LivelihoodState,
    /// The share market of each country (`econ::shares`, switch `share_market`); empty while it
    /// is off. Written with the confidence.
    #[serde(default)]
    pub shares: crate::econ::shares::SharesState,
    /// The mood of the share market and its chart (`econ::mood`, switch `market_mood`); empty
    /// while it is off. Written with the confidence; the hash leaves the chart out.
    #[serde(default)]
    pub mood: crate::econ::mood::MoodState,
    /// The fractions of a birth and of a death each region's last month left
    /// (`crate::remainders`, switch `carry_vital_rest`); empty while it is off. Written with the
    /// demography.
    #[serde(default)]
    pub remainders: crate::remainders::Remainders,
    /// What the claims that ended leave in the hostility, month by month (`crate::claim_memory`,
    /// switch `claim_fades`); empty while it is off. Written with the war.
    #[serde(default)]
    pub claim_memory: crate::claim_memory::ClaimMemory,
    /// The tension the agendas make between two countries, month by month (`crate::agenda_tension`,
    /// switch `agenda_tension`); empty while it is off. Written with the war.
    #[serde(default)]
    pub agenda_tension: crate::agenda_tension::AgendaTension,
    /// What pays for the AI's rearmament in peace beyond the other purchases (`crate::war::rearm`,
    /// switch `peace_budget_gap`); empty while it is off. Written with the economy.
    #[serde(default)]
    pub rearmament: crate::war::rearm::Rearmament,
    /// What the land pays in each country, followed over a year (`econ::farm_pay`, switch
    /// `farm_wage_picks_method`); empty while it is off. Written with the economy (`ECON`).
    #[serde(default)]
    pub farm_pay: crate::econ::farm_pay::FarmPay,
    /// The training each army reaches and holds (`crate::war::training`, switch `training_by_class`);
    /// empty while it is off. Written with the war.
    #[serde(default)]
    pub training: crate::war::training::Standards,
    /// The rivalry between two great powers, year by year (`crate::rivalry`, switch `power_rivalry`);
    /// empty while it is off. Written with the war.
    #[serde(default)]
    pub rivalry: crate::rivalry::Rivalry,
    /// The custom of small families in each region, in `demography::CUSTOM_WHOLE`ths (switch
    /// `fertility_custom`); empty while it is off.
    #[serde(default)]
    pub family_custom: Vec<i32>,
    /// The land of a farm level in each state (`econ::farm_land`, switch `farm_by_land`); empty
    /// while it is off. Written with the economy (`ECON`).
    #[serde(default)]
    pub farm_land: crate::econ::farm_land::FarmLand,
    /// The monuments begun in the game (`crate::monuments`, switch `monuments`); empty while it is
    /// off. Written with the economy (`ECON`).
    #[serde(default)]
    pub monuments: crate::monuments::MonumentsState,
    /// How many farms of each country may still take up the tractor (`econ::tractor`, switch
    /// `tractor_pace_by_gain`); empty while it is off. Written with the economy (`ECON`).
    #[serde(default)]
    pub tractors: crate::econ::tractor::Tractors,
    /// What the folders of the player's government remember (`crate::delegation`, switch
    /// `folder_delegation`); empty while it is off or nobody plays. Written with the economy
    /// (`ECON`).
    #[serde(default)]
    pub delegation: crate::delegation::Delegation,
    /// What the life of 1925 still adds to (takes from, if negative) the health of each region, in
    /// `demography::LIFE_WHOLE`ths (switch `life_start_1925`); empty while it is off.
    #[serde(default)]
    pub life_start: Vec<i32>,
    /// The productivity of industry and of services in each state (`econ::sectors`, switch
    /// `trades_by_census`); empty while it is off. Written with the economy (`ECON`).
    #[serde(default)]
    pub sectors: crate::econ::sectors::Sectors,
    /// The level of mobilization of each country at war or mobilized (`war::levels`, switch
    /// `mobilization_levels`); empty while it is off.
    #[serde(default)]
    pub mobilization: crate::war::levels::LevelState,
    /// What is kept only to be shown (`crate::records`): no rule reads it and the hash leaves it
    /// out.
    #[serde(default)]
    pub records: crate::records::Records,
    /// The tension and the strikes in peace of each country (`crate::strikes`, switch
    /// `peace_strikes`); empty while it is off. Written with the economy (`ECON`).
    #[serde(default)]
    pub strikes: crate::strikes::StrikeState,
    /// What the sellers of the goods that clear apart got last week, and what the treasury took
    /// for the sales to close (`econ::sales`, switch `seller_gets_what_was_paid`); empty while it
    /// is off.
    #[serde(default)]
    pub sales: crate::econ::sales::SalesState,
    /// The player's land army in contingents, by theatre (`crate::war::contingents`, switch
    /// `contingents`); empty while it is off, and without a player. Written with the forces
    /// (`WAR`).
    #[serde(default)]
    pub contingents: crate::war::contingents::ContingentsState,
    /// The power lines between states (`econ::power_lines`, switch `power_lines`); empty while it is
    /// off. Written with the economy (`ECON`).
    #[serde(default)]
    pub power_lines: crate::econ::power_lines::PowerLinesState,
    /// Who governs each country (`crate::governing`, switch `who_governs`); empty while it is off.
    /// Written with the politics (`POLITY`).
    #[serde(default)]
    pub governing: crate::governing::GoverningState,
    /// RV4: the part-time forces of the countries of volunteers (`crate::war::reserve`, switch
    /// `volunteer_reserve`); empty while it is off. Written with the forces (`WAR`).
    #[serde(default)]
    pub part_time: crate::war::reserve::PartTimeState,
    /// The economic crisis of each country (`crate::slump`, switch `economic_crisis`); empty while
    /// it is off. Written by `slump::SLUMP`.
    #[serde(default)]
    pub slump: crate::slump::SlumpState,
    /// Men the player disbanded since the last week of the forces, which empties it
    /// (`crate::war::reserve`, switch `disbanded_to_cohorts`). Written with the forces (`WAR`).
    #[serde(default)]
    pub discharged: Vec<crate::war::reserve::Discharged>,
    /// The laws the player asked for and still on their way (`crate::bills`, switch
    /// `law_takes_time`); empty while it is off. Written with the politics (`POLITY`).
    #[serde(default)]
    pub bills: crate::bills::BillsState,
    /// What the player ordered against the open crisis (`crate::slump::Orders`, switch
    /// `crisis_works`); empty with nothing ordered. Written by the command and by `slump::SLUMP`.
    #[serde(default)]
    pub crisis_orders: crate::slump::OrdersState,
    /// The laws in force by the player's decree and what they cost (`crate::decrees`, switch
    /// `rule_by_decree`); empty while it is off. Written with the politics (`POLITY`).
    #[serde(default)]
    pub decrees: crate::decrees::DecreesState,
    /// Who sits with the player's government and what it promised for votes (`crate::house`, switch
    /// `laws_need_votes`); empty while it is off. Written with the politics (`POLITY`).
    #[serde(default)]
    pub house: crate::house::HouseState,
    /// How much of each country already lives under each law of the subjects that take hold little
    /// by little (`crate::rollout`, switch `laws_take_hold`): only what is on its way, empty while
    /// it is off. Written with the politics (`POLITY`).
    #[serde(default)]
    pub rollouts: crate::rollout::RolloutState,
    /// The methods the governments fixed state by state (`econ::industry`, switch
    /// `fixed_methods`), ahead of `industry`'s; empty while nobody fixes one.
    #[serde(default)]
    pub state_methods: crate::econ::industry::StateMethods,
    /// The technologies the states ordered and the practices' public programmes
    /// (`crate::tech_orders`, switch `tech_orders`); empty while nobody asks for one. Written with
    /// the research (`RESEARCH`).
    #[serde(default)]
    pub tech_orders: crate::tech_orders::TechOrders,
    /// The real exchange rate each market's trade follows and its smoothed external balance
    /// (`econ::exchange`); empty while its two switches are off.
    #[serde(default)]
    pub exchange: crate::econ::exchange::ExchangeState,
    /// The player's decisions that weigh and how the country stood after them
    /// (`crate::decisions`); empty without a player. A record: read by nothing, out of the hash.
    #[serde(default)]
    pub decisions: crate::decisions::DecisionsState,
    /// The civil wars of any country, the laws refused and the land movement by state
    /// (`crate::war::civil_any`, switch `civil_war_any`); empty while it is off. Written with the
    /// politics (`POLITY`) and the war (`WAR`).
    #[serde(default)]
    pub civil: crate::war::civil_any::CivilState,
    /// The tension of each state (`crate::tension`, switch `state_tension`); empty while it is off.
    /// Written by `tension::TENSION`.
    #[serde(default)]
    pub tension: crate::tension::TensionState,
    /// The levels the states have on sale (`econ::state_sales`, switch `state_sales`); empty while
    /// nothing is.
    #[serde(default)]
    pub state_sales: crate::econ::state_sales::StateSales,
    /// What the supply contracts send each week (`econ::supply`, switch `supply_contracts`); empty
    /// while none is in force.
    #[serde(default)]
    pub supply: crate::econ::supply::SupplyState,
    /// Weekly spending limits carried across cadences. Empty without budget_classes.
    #[serde(default)]
    pub budget_classes: crate::econ::budget::BudgetState,
}

impl HashState for GameWorld {
    fn hash_state(&self, h: &mut StateHasher) {
        h.section("scenario");
        h.write_str(&self.scenario);
        h.section("player");
        self.player.hash_state(h);
        h.section("countries");
        self.countries.hash_state(h);
        h.section("census");
        self.census.hash_state(h);
        h.section("economy");
        self.econ.hash_state(h);
        h.section("research");
        self.research.hash_state(h);
        // Old worlds without politics keep their hash.
        if !self.politics.is_empty() {
            h.section("politics");
            self.politics.hash_state(h);
        }
        // Worlds without an economy keep their hash.
        if !self.demography.is_empty() {
            h.section("demography");
            self.demography.hash_state(h);
        }
        // Worlds where no border operation ever ran keep their hash.
        if !self.borders.is_empty() {
            h.section("borders");
            self.borders.hash_state(h);
        }
        // Worlds where no foreign capital ever moved keep their hash.
        if !self.foreign.is_empty() {
            h.section("foreign");
            self.foreign.hash_state(h);
        }
        // Worlds where nobody holds influence keep their hash.
        if !self.influence.is_empty() {
            h.section("influence");
            self.influence.hash_state(h);
        }
        // Worlds without treaty data keep their hash.
        if !self.treaties.is_empty() {
            h.section("treaties");
            self.treaties.hash_state(h);
        }
        // Worlds without forces keep their hash.
        if !self.war.is_empty() {
            h.section("war");
            self.war.hash_state(h);
        }
        // Worlds without schooling keep their hash.
        if !self.education.is_empty() {
            h.section("education");
            self.education.hash_state(h);
        }
        // Worlds without colonial units keep their hash.
        if !self.independence.is_empty() {
            h.section("independence");
            self.independence.hash_state(h);
        }
        // Worlds where every country follows the budget's rule keep their hash.
        if !self.levers.is_empty() {
            h.section("levers");
            self.levers.hash_state(h);
        }
        // Worlds where every country keeps the historical tariff keep their hash.
        if !self.tariffs.is_empty() {
            h.section("tariffs");
            self.tariffs.hash_state(h);
        }
        // `payments` is a record of what moved, out of the hash while no rule reads it. With
        // settlement on, the reserves are state, and so is the week of the balance the next
        // settlement reads.
        if !self.reserves.is_empty() {
            h.section("reserves");
            self.reserves.hash_state(h);
            h.write_u64(self.payments.markets.len() as u64);
            for p in &self.payments.markets {
                p.week.hash_state(h);
            }
        }
        // Worlds where the gold standard never ran keep their hash.
        if !self.gold.is_empty() {
            h.section("gold");
            self.gold.hash_state(h);
        }
        // Worlds where private capital never moved keep their hash.
        if !self.capital.is_empty() {
            h.section("capital");
            self.capital.hash_state(h);
        }
        // Worlds without the media keep their hash.
        if !self.media.is_empty() {
            h.section("media");
            self.media.hash_state(h);
        }
        // Worlds that never kept a stock keep their hash.
        if !self.stocks.is_empty() {
            h.section("stocks");
            self.stocks.hash_state(h);
        }
        // Worlds where the market chooses every method keep their hash.
        if !self.industry.is_empty() {
            h.section("industry");
            self.industry.hash_state(h);
        }
        // Worlds without the peace dividend keep their hash.
        if !self.dividend.is_empty() {
            h.section("dividend");
            for r in &self.dividend {
                r.hash_state(h);
            }
        }
        // Worlds without private debt keep their hash.
        if !self.private_debt.is_empty() {
            h.section("private_debt");
            self.private_debt.hash_state(h);
        }
        // Worlds without the confidence keep their hash.
        if !self.confidence.is_empty() {
            h.section("confidence");
            self.confidence.hash_state(h);
        }
        // Worlds without self-rule granted by bond keep their hash.
        if !self.self_rule_grants.is_empty() {
            h.section("self_rule_grants");
            h.write_len(self.self_rule_grants.len());
            for (o, k) in &self.self_rule_grants {
                h.write_u16(*o);
                h.write_u8(k.clone() as u8);
            }
        }
        // Worlds without historical entries keep their hash.
        if !self.history_entries.is_empty() {
            h.section("history_entries");
            self.history_entries.hash_state(h);
        }
        // Worlds that do not split the goods that do not travel keep their hash.
        if !self.split_goods.is_empty() {
            h.section("split_goods");
            self.split_goods.hash_state(h);
        }
        // Worlds without the historical pressure keep their hash.
        if !self.history_pressure.is_empty() {
            h.section("history_pressure");
            self.history_pressure.hash_state(h);
        }
        // Worlds without the casus belli keep their hash.
        if !self.casus_belli.is_empty() {
            h.section("casus_belli");
            self.casus_belli.hash_state(h);
        }
        // Worlds without characters keep their hash.
        if !self.characters.is_empty() {
            h.section("characters");
            self.characters.hash_state(h);
        }
        // Worlds where no country demobilizes in installments keep their hash.
        if !self.war_demob.is_empty() {
            h.section("war_demob");
            self.war_demob.hash_state(h);
        }
        // Worlds that do not record the soldiers' trades keep their hash.
        if !self.called.is_empty() {
            h.section("called");
            self.called.hash_state(h);
        }
        // Worlds without the farms' own productivity keep their hash.
        if !self.farms.is_empty() {
            h.section("farms");
            self.farms.hash_state(h);
        }
        // Worlds whose laws do not wait for the years keep their hash.
        if !self.drive_years.is_empty() {
            h.section("drive_years");
            self.drive_years.hash_state(h);
        }
        // Worlds with no switch under way keep their hash.
        if !self.switching.is_empty() {
            h.section("switching");
            self.switching.hash_state(h);
        }
        // Worlds that do not count who lost a living keep their hash.
        if !self.livelihood.is_empty() {
            h.section("livelihood");
            self.livelihood.hash_state(h);
        }
        // Worlds without the share market keep their hash.
        if !self.shares.is_empty() {
            h.section("shares");
            self.shares.hash_state(h);
        }
        // Worlds without the mood keep their hash.
        if !self.mood.is_empty() {
            h.section("mood");
            self.mood.hash_state(h);
        }
        // Worlds that drop what the roundings leave out keep their hash.
        if !self.remainders.is_empty() {
            h.section("remainders");
            self.remainders.hash_state(h);
        }
        // Worlds that keep none keep their hash.
        if !self.claim_memory.is_empty() {
            h.section("claim_memory");
            self.claim_memory.hash_state(h);
        }
        // Worlds that keep none keep their hash.
        if !self.agenda_tension.is_empty() {
            h.section("agenda_tension");
            self.agenda_tension.hash_state(h);
        }
        // Worlds that keep none keep their hash.
        if !self.rearmament.is_empty() {
            h.section("rearmament");
            self.rearmament.hash_state(h);
        }
        // Worlds whose farms read the country's average pay keep their hash.
        if !self.farm_pay.is_empty() {
            h.section("farm_pay");
            self.farm_pay.hash_state(h);
        }
        // Worlds that keep none keep their hash.
        if !self.training.is_empty() {
            h.section("training");
            self.training.hash_state(h);
        }
        // Worlds that keep none keep their hash.
        if !self.rivalry.is_empty() {
            h.section("rivalry");
            self.rivalry.hash_state(h);
        }
        // Worlds without the custom of small families keep their hash.
        if !self.family_custom.is_empty() {
            h.section("family_custom");
            self.family_custom.hash_state(h);
        }
        // Worlds whose farm levels hold the catalogue's land keep their hash.
        if !self.farm_land.is_empty() {
            h.section("farm_land");
            self.farm_land.hash_state(h);
        }
        // Worlds where no monument was begun keep their hash.
        if !self.monuments.is_empty() {
            h.section("monuments");
            self.monuments.hash_state(h);
        }
        // Worlds without a pace for the tractor keep their hash.
        if !self.tractors.is_empty() {
            h.section("tractors");
            self.tractors.hash_state(h);
        }
        // Worlds without a folder delegated keep their hash.
        if !self.delegation.is_empty() {
            h.section("delegation");
            self.delegation.hash_state(h);
        }
        // Worlds that start at the life of the rule keep their hash.
        if !self.life_start.is_empty() {
            h.section("life_start");
            self.life_start.hash_state(h);
        }
        // Worlds whose industry and services share one productivity keep their hash.
        if !self.sectors.is_empty() {
            h.section("sectors");
            self.sectors.hash_state(h);
        }
        // Worlds without the levels of mobilization keep their hash.
        if !self.mobilization.is_empty() {
            h.section("mobilization");
            self.mobilization.hash_state(h);
        }
        // Worlds without strikes in peace keep their hash.
        if !self.strikes.is_empty() {
            h.section("strikes");
            self.strikes.hash_state(h);
        }
        // Worlds where the seller gets its own state's price keep their hash.
        if !self.sales.is_empty() {
            h.section("sales");
            self.sales.hash_state(h);
        }
        // Worlds without contingents keep their hash.
        if !self.contingents.is_empty() {
            h.section("contingents");
            self.contingents.hash_state(h);
        }
        // Worlds without power lines keep their hash.
        if !self.power_lines.is_empty() {
            h.section("power_lines");
            self.power_lines.hash_state(h);
        }
        // Worlds where the governments have no groups keep their hash.
        if !self.governing.is_empty() {
            h.section("governing");
            self.governing.hash_state(h);
        }
        if !self.part_time.is_empty() {
            h.section("part_time");
            self.part_time.hash_state(h);
        }
        // Worlds that read no economic crisis keep their hash.
        if !self.slump.is_empty() {
            h.section("slump");
            self.slump.hash_state(h);
        }
        if !self.discharged.is_empty() {
            h.section("discharged");
            self.discharged.hash_state(h);
        }
        if !self.bills.is_empty() {
            h.section("bills");
            self.bills.hash_state(h);
        }
        if !self.crisis_orders.is_empty() {
            h.section("crisis_orders");
            self.crisis_orders.hash_state(h);
        }
        if !self.decrees.is_empty() {
            h.section("decrees");
            self.decrees.hash_state(h);
        }
        if !self.house.is_empty() {
            h.section("house");
            self.house.hash_state(h);
        }
        if !self.rollouts.is_empty() {
            h.section("rollouts");
            self.rollouts.hash_state(h);
        }
        self.budget_classes.hash_state(h);
        if !self.state_methods.is_empty() {
            h.section("state_methods");
            self.state_methods.hash_state(h);
        }
        if !self.tech_orders.is_empty() {
            h.section("tech_orders");
            self.tech_orders.hash_state(h);
        }
        // Worlds where the exchange rate and trade do not meet keep their hash.
        if !self.exchange.is_empty() {
            h.section("exchange");
            self.exchange.hash_state(h);
        }
        if !self.civil.is_empty() {
            h.section("civil");
            self.civil.hash_state(h);
        }
        if !self.tension.is_empty() {
            h.section("tension");
            self.tension.hash_state(h);
        }
        if !self.state_sales.is_empty() {
            h.section("state_sales");
            self.state_sales.hash_state(h);
        }
        if !self.supply.is_empty() {
            h.section("supply");
            self.supply.hash_state(h);
        }
        // Worlds where nobody touched the caps by type keep their hash.
        if !self.arms.is_empty() {
            h.section("arms");
            self.arms.hash_state(h);
        }
        // Worlds without the support by community keep their hash.
        if !self.community_support.is_empty() {
            h.section("community_support");
            self.community_support.hash_state(h);
        }
        // Worlds where nothing converted keep their hash.
        if !self.war_economy.is_empty() {
            h.section("war_economy");
            self.war_economy.hash_state(h);
        }
        // Worlds without a grievance keep their hash.
        if !self.grievance.is_empty() {
            h.section("grievance");
            self.grievance.hash_state(h);
        }
        // Worlds without a breach abroad keep their hash.
        if !self.arms_abroad.is_empty() {
            h.section("arms_abroad");
            self.arms_abroad.hash_state(h);
        }
        // Worlds where the army orders no transport keep their hash.
        if !self.army_transport.is_empty() {
            h.section("army_transport");
            self.army_transport.hash_state(h);
        }
        // Worlds without the AI's currency rule keep their hash.
        if !self.ai_currency.is_empty() {
            h.section("ai_currency");
            self.ai_currency.hash_state(h);
        }
        // Worlds without a memory of war keep their hash.
        if !self.war_memory.is_empty() {
            h.section("war_memory");
            self.war_memory.hash_state(h);
        }
        // Worlds without the resistance as a movement keep their hash.
        if !self.occupation_resistance.is_empty() {
            h.section("occupation_resistance");
            self.occupation_resistance.hash_state(h);
        }
        // Worlds where no government set a war lever keep their hash.
        if !self.war_levers.is_empty() {
            h.section("war_levers");
            self.war_levers.hash_state(h);
        }
        // Worlds without the forces' ages or a warhead cap keep their hash.
        if !self.force_ages.is_empty() {
            h.section("force_ages");
            self.force_ages.hash_state(h);
        }
        if !self.warhead_caps.is_empty() {
            h.section("warhead_caps");
            h.write_len(self.warhead_caps.len());
            for (c, n) in &self.warhead_caps {
                h.write_u16(*c);
                h.write_u32(*n);
            }
        }
    }
}

impl GameWorld {
    /// `men` with a training, just disbanded by country `ci`, wait for the week's reserve.
    fn discharge(&mut self, ci: usize, men: impl IntoIterator<Item = (u64, Fixed)>) {
        let country = ci as u16;
        self.discharged
            .extend(
                men.into_iter()
                    .map(|(men, training)| crate::war::reserve::Discharged {
                        country,
                        men,
                        training,
                    }),
            );
    }

    /// The contingents of country `tag`, if it has them.
    fn contingents_of(
        &mut self,
        tag: &str,
    ) -> Option<&mut crate::war::contingents::CountryContingents> {
        let ci = self.countries.iter().position(|(_, c)| c.tag == tag)?;
        self.contingents.of_mut(ci as u16)
    }

    pub fn from_scenario<'a>(
        scenario: &str,
        countries: impl IntoIterator<Item = &'a CountryDef>,
    ) -> Self {
        Self {
            scenario: scenario.to_owned(),
            player: None,
            countries: Table::from_vec(countries.into_iter().map(CountryState::from_def).collect()),
            census: Vec::new(),
            econ: crate::econ::Economy::default(),
            research: crate::research::ResearchState::default(),
            politics: crate::polity::PoliticsState::default(),
            borders: crate::borders::BordersState::default(),
            foreign: Default::default(),
            influence: Default::default(),
            education: Default::default(),
            independence: Default::default(),
            levers: Default::default(),
            tariffs: Default::default(),
            payments: Default::default(),
            reserves: Default::default(),
            gold: Default::default(),
            capital: Default::default(),
            stocks: Default::default(),
            series: Default::default(),
            media: Default::default(),
            industry: Default::default(),
            dividend: Vec::new(),
            arms: Default::default(),
            community_support: Default::default(),
            war_economy: Default::default(),
            grievance: Default::default(),
            arms_abroad: Default::default(),
            army_transport: Default::default(),
            ai_currency: Default::default(),
            war_memory: Default::default(),
            occupation_resistance: Default::default(),
            war_levers: Default::default(),
            force_ages: Default::default(),
            warhead_caps: Default::default(),
            confidence_series: Default::default(),
            private_debt: Default::default(),
            confidence: Default::default(),
            self_rule_grants: Default::default(),
            history_entries: Default::default(),
            split_goods: Default::default(),
            history_pressure: Default::default(),
            casus_belli: Default::default(),
            characters: Default::default(),
            war_demob: Default::default(),
            called: Default::default(),
            farms: Default::default(),
            drive_years: Default::default(),
            switching: Default::default(),
            livelihood: Default::default(),
            shares: Default::default(),
            mood: Default::default(),
            remainders: Default::default(),
            claim_memory: Default::default(),
            agenda_tension: Default::default(),
            rearmament: Default::default(),
            farm_pay: Default::default(),
            training: Default::default(),
            rivalry: Default::default(),
            family_custom: Default::default(),
            farm_land: Default::default(),
            monuments: Default::default(),
            tractors: Default::default(),
            delegation: Default::default(),
            life_start: Default::default(),
            sectors: Default::default(),
            mobilization: Default::default(),
            records: Default::default(),
            strikes: Default::default(),
            sales: Default::default(),
            contingents: Default::default(),
            power_lines: Default::default(),
            governing: Default::default(),
            part_time: Default::default(),
            slump: Default::default(),
            discharged: Default::default(),
            bills: Default::default(),
            crisis_orders: Default::default(),
            decrees: Default::default(),
            house: Default::default(),
            rollouts: Default::default(),
            state_methods: Default::default(),
            tech_orders: Default::default(),
            exchange: Default::default(),
            decisions: Default::default(),
            civil: Default::default(),
            tension: Default::default(),
            state_sales: Default::default(),
            supply: Default::default(),
            budget_classes: Default::default(),
            demography: crate::demography::DemographyState::default(),
            treaties: Default::default(),
            war: crate::war::WarState::default(),
        }
    }

    pub fn country_by_tag(&self, tag: &str) -> Option<Id<Country>> {
        self.countries
            .iter()
            .find(|(_, c)| c.tag == tag)
            .map(|(id, _)| id)
    }

    pub fn player_tag(&self) -> Option<&str> {
        self.player
            .and_then(|id| self.countries.get(id))
            .map(|c| c.tag.as_str())
    }
}

/// What players (and later the AI) can do. Phase 0: choose the country.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum GameCommand {
    /// Takes control of a country; an unknown tag is a no-op.
    ChoosePlayer { tag: String },
    /// Calls up the country's reserve (`on`) or sends it home; the forces system carries it out
    /// over the weeks of `reserve.call_up_weeks`.
    Mobilize { tag: String, on: bool },
    /// Orders `elements` of unit type `unit` (key in `units.ron`; thousands of men on land, ships
    /// at sea, aircraft in the air), in the colonies or at home. The forces system pays it from
    /// the military budget right after the needs (`war::ForceOrder`). Unknown tags, zero
    /// elements and countries without forces are no-ops.
    OrderForces {
        tag: String,
        unit: String,
        elements: u32,
        colonial: bool,
    },
    /// Cancels the country's order of number `order` (`ForceOrder::id`): what it built goes to
    /// the depot, the men it raised stay. A no-op when that order already left the queue.
    CancelOrder { tag: String, order: u32 },
    /// Sets the posture of the country's front against `enemy`: attack (`true`) or hold. The
    /// AI's postures are worked out each week (G5); the player's default is to hold.
    SetPosture {
        tag: String,
        enemy: String,
        attack: bool,
    },
    /// Disbands `elements` whole elements of the country's formation at `formation` (its index in
    /// `CountryWar::formations`, as the forces tab lists them): ships and aircraft leave service,
    /// land elements go home. Their equipment goes to the depot; the men of a raised land
    /// formation (an order's) join the reserve. The peace army's land formations come back to
    /// the size in peace the next January. Called-up reservists are sent home by `Mobilize`.
    DisbandForces {
        tag: String,
        formation: u32,
        elements: u32,
    },
    /// Demands of `target` the clauses of `demand` (`side_a` must be `tag`, `side_b` the target),
    /// to be answered within `weeks` (the rules' deadline when `None`). A demand without a
    /// cause is allowed and recorded (W1). No-op without forces, between countries at war, or
    /// when a crisis between them is open.
    Demand {
        tag: String,
        target: String,
        demand: crate::treaty::Proposal,
        weeks: Option<u16>,
    },
    /// The target of crisis `crisis` accepts (carried out as a treaty) or refuses.
    AnswerCrisis {
        tag: String,
        crisis: u32,
        accept: bool,
    },
    /// The side that demanded, refused, declares war (`true`) or backs down (`false`).
    Declare { tag: String, crisis: u32, war: bool },
    /// The player, called to war `war` by an agreement in force (W4), honours the call and goes
    /// to war (`true`) or does not, a breach of the clause unless it stands suspended.
    AnswerCall { tag: String, war: u32, honour: bool },
    /// Points the country's research at a technology (index in the tree), or back to choosing
    /// by itself with `None`. Unknown tags and indices are no-ops.
    SetResearch { tag: String, tech: Option<u16> },
    /// Sets the income tax of each class (lower, middle, upper) in thousandths, capped at
    /// `econ::public::MAX_TAX`; `None` hands the rates back to the historical rule.
    SetTaxRates {
        tag: String,
        rates: Option<[u16; crate::econ::state::TAX_CLASSES]>,
    },
    /// Weights of public investment (infrastructure, education, health, urban housing), each
    /// capped at `econ::public::MAX_PRIORITY`. All zero stops new public works.
    SetPublicPriority {
        tag: String,
        weights: [u8; crate::econ::state::PUBLIC_CATEGORIES],
    },
    /// Opens or restricts moving house inside the country (internal passports).
    SetMigrationLaw {
        tag: String,
        law: crate::econ::migration::MigrationLaw,
    },
    /// Fixes the central bank's rate, in thousandths a year (50 is 5 %), capped at
    /// `econ::money::MAX_RATE`; `None` hands it back to the Taylor rule.
    SetPolicyRate { tag: String, rate: Option<u16> },
    /// Who the central bank answers to: the historical rule, its own rule, or the treasury.
    SetCentralBank {
        tag: String,
        bank: crate::econ::money::CentralBank,
    },
    /// Asks for a law (index in `politics::Politics::laws`) in place of the one in force in its
    /// group. The politics system enacts it on the same day; unknown tags and laws, and colonial
    /// laws for a country without colonies, are no-ops.
    SetLaw { tag: String, law: u16 },
    /// The issuer plays `tag` from now on (any time, any country of the world: the one born of
    /// its own revolt, a subject it set free, an heir). Session state: the world does not change
    /// and the hash neither; the command is in the log so that a save and a replay know who
    /// played what and when. An unknown tag is refused by the session.
    SwitchCountry { tag: String },
    /// A border operation (`borders::op`): run at the end of the day by the `borders` system,
    /// refused there with a reason when it does not apply. Issued by tests, tools and, later,
    /// treaties and peace; a player only frees its own land ([`GameCommand::Liberate`]).
    Borders { op: crate::borders::Operation },
    /// Country `by` frees some of its states as a new country (the catalogue's tag when the
    /// states are its core, `tag` when given, a generic one otherwise), independent or its subject.
    /// Who may issue it for `by` is the session's business: the simulation checks only that the
    /// states are `by`'s and that `by` keeps at least one.
    Liberate {
        by: String,
        states: Vec<String>,
        tag: Option<String>,
        subject: bool,
    },
    /// Starts (`on`) or stops the adult literacy campaign of a country, a budget programme of
    /// `data/economy/literacy_campaign.ron`'s years and cost (`demography::education`). The
    /// screen asks the player to confirm. Unknown tags are no-ops. Last in the list: saved
    /// command logs keep their variants' places.
    LiteracyCampaign { tag: String, on: bool },
    /// The answer of a player metropole to the demand of colonial unit `unit` (the candidate's
    /// tag): self-rule, a dominion, independence by agreement, or a refusal. Acted on the same
    /// day by the `independence` system; an answer to no pending demand is a no-op.
    AnswerDemand {
        unit: String,
        answer: crate::borders::independence::Answer,
    },
    /// Fixes the servants and the clergy per thousand people (`econ::levers`, D1), cut to their
    /// floor and ceiling; `None` hands the payroll back to the rule. Unknown tags are no-ops.
    SetPayroll {
        tag: String,
        per_mille: Option<[u16; 2]>,
    },
    /// Fixes public pay over the private wage, in thousandths (the rule is 700; D2).
    SetPublicPay { tag: String, per_mille: Option<u16> },
    /// Fixes the tariff of `goods` at `per_mille` thousandths, or with `None` hands them back
    /// to the historical rule (owner's decision CT1; the screen sends a whole category at once).
    /// Unknown tags are no-ops.
    SetGoodsTariff {
        tag: String,
        goods: Vec<u16>,
        per_mille: Option<u16>,
    },
    /// Imposes (`on`) or lifts an embargo of `tag` on `target`: trade between the two is closed
    /// both ways while it stands (owner's decision CT6). Unknown tags are no-ops.
    Embargo {
        tag: String,
        target: String,
        on: bool,
    },
    /// Adds `per_mille` thousandths of points to the tariff of every good for `partner`
    /// (negative: a preference), or with `None` drops them (CT2). The agreements in force still
    /// cap the result (`trade::tariff_by`) unless `breach`: then every tariff clause `tag` gives
    /// `partner` in an agreement in force (customs union, preference, cap) is broken
    /// (`TreatyState::record_breach`, a test failed), worth the points on last year's imports
    /// from the partner; the general reputation weighs it and the clause no longer holds the
    /// tariff between them. Unknown tags are no-ops.
    SetPartnerTariff {
        tag: String,
        partner: String,
        per_mille: Option<i16>,
        breach: bool,
    },
    /// Fixes the weeks of revenue the treasury keeps and what its surplus is for (D4).
    SetTreasury {
        tag: String,
        reserve_weeks: Option<u16>,
        surplus: Option<crate::econ::levers::SurplusUse>,
    },
    /// Fixes the year's deficit for purchases, in thousandths of GDP (D5).
    SetDeficitCap {
        tag: String,
        per_mille_gdp: Option<u16>,
    },
    /// Fixes the state's purchases (D3): `goods`, the goods budget over the rule's, per mille;
    /// `military`, the military share of it, per mille. Each `None` hands its part back to the
    /// rule. The forces read the ceiling (`econ::public::military_room`).
    SetStatePurchases {
        tag: String,
        goods: Option<u16>,
        military: Option<u16>,
    },
    /// Fixes where the treasury issues its new bonds (D9): the shares, per mille, sold at home,
    /// abroad in the country's own currency and abroad in dollars (scaled to add up to 1000).
    /// The market still decides who buys: each place buys what it can, a place that does not buy
    /// leaves its share unsold, and lenders abroad take local bonds only up to the share they
    /// accept. `None` hands the issue back to the rule.
    SetIssuance {
        tag: String,
        shares: Option<[u16; 3]>,
    },
    /// Fixes the order of the country's public works (D8): the points of each week go to them in
    /// this order; works not listed follow, in arrival order. `None` hands the order back to
    /// arrival. Private works keep their places (owner's decision O2).
    SetWorksOrder {
        tag: String,
        order: Option<Vec<crate::econ::levers::WorkKey>>,
    },
    /// Asks for a public work of building `kind` in state `region` (D8). The investment system
    /// queues it at the start of the next month if the state may build it there
    /// (`econ::public::buildable_in`), at the rule's cost; otherwise it is dropped.
    AddWork { tag: String, region: u32, kind: u16 },
    /// Takes a public work out of the queue (D8); the points already paid are lost.
    CancelWork {
        tag: String,
        work: crate::econ::levers::WorkKey,
    },
    /// Puts a proposal on the negotiation table (`treaty_table`): `tag` is side A, `to` side B.
    /// Refused silently when an identical one was refused in the last six months.
    ProposeTreaty {
        tag: String,
        to: String,
        proposal: crate::treaty::Proposal,
    },
    /// `tag` answers proposal `id` addressed to it.
    AnswerProposal {
        tag: String,
        id: u32,
        answer: crate::treaty_table::ProposalAnswer,
    },
    /// `tag` denounces agreement `agreement`: by its notice, or now as a breach.
    Denounce { tag: String, agreement: u32 },
    /// `tag` fixes the composition of its army: land men on wheels and on tracks, per mille
    /// (each at most 1,000, together at most 1,000); `None` returns to the historical rule. The
    /// infantry converts toward it a class of equipment a year (`docs/war.pt-BR.md`,
    /// "Composição das forças").
    SetComposition {
        tag: String,
        composition: Option<[u16; 2]>,
    },
    /// `tag`, the metropole of colonial war `war`, orders `men` to the colony, landed by its ports
    /// a week's capacity at a time and never past the cap; `None` returns to the AI's rule (the
    /// cover of O3). `docs/war.pt-BR.md`, "Guerra colonial".
    SetExpedition {
        tag: String,
        war: u32,
        men: Option<u64>,
    },
    /// `tag` sets its nuclear programme at `share` per mille of its GDP a year (N1), or ends it
    /// with `None` (or 0). The forces cap it at the programme rule's `max_share`
    /// (`docs/war.pt-BR.md`, "Arma nuclear na escada de crise").
    NuclearProgramme { tag: String, share: Option<u16> },
    /// `tag` tests a nuclear weapon (N3): its arsenal is known to all from then on. Checked the
    /// next week against the warheads it holds; without one, nothing happens.
    NuclearTest { tag: String },
    /// `tag` launches `warheads` on `target`, a country it is at war with (step 4; N5–N7):
    /// counterforce or countervalue. Carried out the next week by the forces, with what its
    /// launchers can carry.
    NuclearUse {
        tag: String,
        target: String,
        mode: crate::war::nuclear_use::Mode,
        warheads: u32,
    },
    /// The gold standard (PO6, `econ::gold`): adhere at the prewar parity or the day's exchange
    /// rate, float, or hold the day's rate behind exchange control; `None` hands the regime back
    /// to the rule (the AI's return). Carried out at the next economy week; a no-op while the
    /// rule is off, or for `Prewar` without a prewar parity in the data. Sim side only: the
    /// screen comes with slice 5.
    SetGoldStandard {
        tag: String,
        choice: Option<crate::econ::gold::GoldChoice>,
    },
    /// On gold, how the country meets a cover below the floor (PO6): by the rule (leaves),
    /// defending (holds with the rate until the reserves run out) or devaluing (moves the
    /// parity). A no-op while the rule is off.
    SetGoldPosture {
        tag: String,
        posture: crate::econ::gold::Posture,
    },
    /// Capital controls (PO5, `econ::capital`): with them on, the country neither lends abroad
    /// nor borrows from abroad, its claims both ways are frozen, income is still paid, and its
    /// premium rises. The choice holds over the rule (controls while holding a parity behind
    /// exchange control). A no-op while the rule is off. Sim side only: the screen comes with
    /// slice 5.
    SetCapitalControls { tag: String, on: bool },
    /// Lengthens or shortens the country's military service (`war::reserve`, switch
    /// `reserve_cohorts`): months, within the rule's bounds. The army in peace follows from the
    /// next January, and the class that leaves for the reserve with it. A no-op while the rule
    /// is off.
    SetServiceMonths { tag: String, months: u16 },
    /// Gives (`on`) or withdraws the order of scorched earth of `tag` against `enemy`
    /// (`war::scorch`, switch `scorched_earth`): what falls to the enemy's side burns. From the
    /// Agendas, in two steps, with a restore point. Unknown tags are no-ops.
    SetScorchedEarth {
        tag: String,
        enemy: String,
        on: bool,
    },
    /// A public work the session checked as the player asked for it (`AddWork` with the rules at
    /// hand, `econ::monthly::accept_one`): it joins the country's queue as it is issued. The
    /// screens issue `AddWork`; the session logs this in its place.
    QueueWork {
        tag: String,
        work: crate::econ::state::Project,
    },

    /// Fixes the method every plant of building `kind` in the country runs (`econ::industry`,
    /// owner's decisions M1 and M2), or with `None` hands it back to the market. Refused under
    /// the `laissez_faire` ownership law; handing back is always allowed.
    SetMethod {
        tag: String,
        kind: u16,
        method: Option<u8>,
    },
    /// Draws a front of the player's (switch `fronts`, FR1): `front` replaces that front's
    /// states, `None` makes a new one against `enemy`. A state leaves the front it was in; a state
    /// taken out of every front stands empty (FR8).
    DrawFront {
        tag: String,
        front: Option<u32>,
        enemy: String,
        states: Vec<u16>,
    },
    /// Deletes a front: its stretch of the line stands empty and its divisions are sent nowhere.
    DeleteFront { tag: String, front: u32 },
    /// Sends divisions to a front, to the reserve or nowhere (FR2); they spend weeks in transit
    /// by the distance by rail (FR10).
    SendDivisions {
        tag: String,
        divisions: Vec<u32>,
        to: crate::war::fronts::Place,
    },
    /// Sets the enemy state a front aims at (FR3), or none.
    SetFrontObjective {
        tag: String,
        front: u32,
        state: Option<u16>,
    },
    /// Sets the posture of a front: attack (`true`) or hold.
    SetFrontPosture {
        tag: String,
        front: u32,
        attack: bool,
    },
    /// Closes `levels` of the state's levels of building `kind` in state `region`
    /// (`econ::industry`, owner's decision E2): the plant loses them and the treasury their
    /// profit or loss. The private levels stay.
    CloseStateLevels {
        tag: String,
        region: u32,
        kind: u16,
        levels: u16,
    },
    /// `QueueWork` for a factory of the state's own (`econ::industry`, `state_industry` on): the
    /// work joins the queue and its order is opened, so that the level is the state's when it
    /// is done. The screens issue `AddWork`.
    QueueStateWork {
        tag: String,
        work: crate::econ::state::Project,
    },
    /// `SendDivisions` as the session logs it with the rules at hand: each division with the
    /// weeks of its transit worked out at the click (FR10), so the order holds whole at once and
    /// the screens read the weeks from the world. The screens issue `SendDivisions`.
    SendDivisionsTimed {
        tag: String,
        /// (division, weeks of transit, counted as the weekly step counts them).
        divisions: Vec<(u32, u16)>,
        to: crate::war::fronts::Place,
    },
    /// GC7: the country `tag` resettles the rural people of `region`, a state of a colonial
    /// war's unit it owns and holds, into guarded villages (`war::resettle`). A rare decision of
    /// the Agendas; carried out by the colonial war's weekly step, with `Switches::resettlement`.
    Resettle { tag: String, region: u32 },
    /// MD4: the country `tag` fixes its paid propaganda, in millionths of GDP a year, or puts it
    /// back on the historical rule (`None`: nothing beyond the laws). Spent out of the state's
    /// civilian goods (`media::buy_propaganda`); kept and without effect unless
    /// `Switches::media` and `Switches::media_effects` are on.
    SetPropaganda {
        tag: String,
        per_million_gdp: Option<u16>,
    },
    /// AL3: the country `tag` goes past the treaty caps of `category` (a category by type): the
    /// second step of the confirmation an order above the cap asks for, as a rare decision with
    /// a restore point. Without it the player's orders stay within the cap (`war::arms`).
    AllowArmsBreach {
        tag: String,
        category: crate::treaty::ArmsCategory,
    },
    /// AL6: the country `tag` denounces the caps by type it gives in agreement `agreement`: they
    /// fall at once, a breach of each clause (`war::arms::denounce`). A rare decision of the
    /// Agendas, in two steps with a restore point.
    DenounceArms { tag: String, agreement: u32 },
    /// Task force `force` of `tag`'s navy (MF1; switch `fleet_missions`): its share of each type
    /// of ship, per mille (unit type key), and its mission (`war::sea::FleetOrder`). An empty
    /// share takes it off; the ships no task force takes follow the natural rule.
    SetFleetMission {
        tag: String,
        force: u16,
        share: Vec<(String, u16)>,
        mission: crate::war::sea::FleetOrder,
    },
    /// AL5: the country `tag` goes past the treaty caps of `category` in secret (`war::arms`,
    /// `Switches::arms_secret`): the third choice of the confirmation an order above the cap asks
    /// for. The breach leaves evidence; found, it costs the months it was hidden.
    ConcealArmsBreach {
        tag: String,
        category: crate::treaty::ArmsCategory,
    },
    /// The metropole grants the citizen's status to community `community` (by id) of colonial
    /// unit `unit` (CM3, `docs/borders.pt-BR.md` section 12): the community loses its cause and
    /// gains a loyal organization (CM4). Acted on the next January 2nd by the `independence`
    /// system, with `community_support` on; otherwise it waits.
    GrantStatus { unit: String, community: u16 },
    /// EG1: the country `tag` fixes the share of the civilian sources' levels its war economy
    /// converts, per mille, at war or not, or puts it back on the historical rule (`None`). The
    /// way back follows the rule (`war::conversion`); kept and without effect unless
    /// `Switches::war_economy` is on.
    SetWarEconomy { tag: String, share: Option<u16> },
    /// AL10: the country `tag` keeps its secret breaches on the territory of `host`, which gives
    /// it a military cooperation clause (`Switches::arms_abroad`), or (`None`) brings them home.
    /// A host without the clause in force is refused; kept and without effect with the switch
    /// off.
    ArmsAbroad { tag: String, host: Option<String> },
    /// IU1: `tag` fixes the share of each state's transport its army may take for the routes to
    /// its fronts, per mille (at most 1,000); `None` returns to the rule's `requisition`
    /// (`docs/war.pt-BR.md`, "Suprimento: o que chega à frente").
    SetRequisition { tag: String, share: Option<u16> },
    /// FN5: `tag` stops its warhead order at `cap` warheads held (`None`: no cap). Read with the
    /// switch `warhead_cap`; the programme's money for the stock is then not spent.
    WarheadCap { tag: String, cap: Option<u32> },
    /// IU2: `tag`'s government orders ships and aircraft each January by the threat ratio, as a
    /// country without a player does (FN17, `war::ai_orders::AiOrderRule::share_of`), or stops
    /// (`docs/war.pt-BR.md`, "Encomendar pela ameaça"). Kept and without effect with the switch
    /// `threat_orders` off.
    SetThreatOrders { tag: String, on: bool },
    /// FN6: `tag`'s government fixes the share of its military budget that goes to the staff
    /// school, per mille, or returns it to the rule (`None`; `docs/war.pt-BR.md`, "Escola de
    /// estado-maior"). Kept and without effect with the switch `officer_school` off.
    SetOfficerSchool { tag: String, share: Option<u16> },
    /// The country `tag` builds the monument `monument` (key of `data/history/monuments.ron`) in
    /// its state (`crate::monuments`): a rare decision of the Agendas. The session checks it and
    /// logs `QueueMonument`; nothing without `Switches::monuments`.
    BuildMonument { tag: String, monument: String },
    /// `BuildMonument` as the session logs it, checked at the click and with the work that joins
    /// the queue. The screens issue `BuildMonument`.
    QueueMonument {
        tag: String,
        monument: String,
        work: crate::econ::state::Project,
    },
    /// The country `tag` hands a lever it took back to its folder (`delegation::Lever`): the value
    /// it had chosen is dropped and the folder's rule decides again from the next week.
    ReturnLever {
        tag: String,
        lever: crate::delegation::Lever,
    },
    /// The country `tag` takes a lever from its folder at the value it has; for the levers whose
    /// values do not tell whose they are (`delegation::Delegation::taken`).
    TakeLever {
        tag: String,
        lever: crate::delegation::Lever,
    },
    /// The country `tag` refuses a rare act its folder proposed (`delegation::Offer`). It signs
    /// one with the command of the act itself.
    RefuseOffer {
        tag: String,
        act: crate::delegation::RareAct,
    },
    /// The folders look at the player's country before its first order (`delegation::open`). The
    /// session logs it ahead of that order, with `Switches::folder_delegation` on; no screen does.
    OpenFolders,
    /// The folders look at a country nobody played until now, with every lever delegated
    /// (`delegation::open_delegated`). The session logs it right after the `ChoosePlayer` or
    /// `SwitchCountry` that gave the campaign its first player, with `Switches::folder_delegation`
    /// on, and refuses it otherwise; no screen does.
    OpenFoldersDelegated,
    /// The country `tag` mobilizes at `level` (`war::levels`): 0, the army in service, to 3, the
    /// whole reserve. The forces system calls the men up or sends them home over the weeks that
    /// follow. With `Switches::mobilization_levels` off, any level above 0 is `Mobilize`.
    SetMobilization { tag: String, level: u8 },
    /// The government of the country `tag` answers the strike under way (`crate::strikes`):
    /// concedes, waits or represses. Nothing without a strike, or once it conceded or repressed.
    AnswerStrike {
        tag: String,
        answer: crate::strikes::StrikeAnswer,
    },
    /// Joins contingents of one place into `into`, which keeps its number and name
    /// (`crate::war::contingents`, switch `contingents`, as the five below). Those on a front or
    /// on their way refuse, as they do to be split or regrouped.
    MergeContingents {
        tag: String,
        contingents: Vec<u32>,
        into: u32,
    },
    /// Cuts each contingent into `parts` equal ones.
    SplitContingents {
        tag: String,
        contingents: Vec<u32>,
        parts: u8,
    },
    /// Puts contingents of one place together and cuts them into `parts` equal ones.
    RegroupContingents {
        tag: String,
        contingents: Vec<u32>,
        parts: u8,
    },
    /// Disbands contingents: the equipment goes to the depot and the men of the orders to the
    /// reserve; reservists called up stay. The peace army comes back to its size in January.
    DisbandContingents { tag: String, contingents: Vec<u32> },
    /// Names a contingent; `None` takes the name off.
    NameContingent {
        tag: String,
        contingent: u32,
        name: Option<String>,
    },
    /// The size of the contingents made from now on, in thousands of men
    /// (`war::contingents::SIZES`).
    SetContingentSize { tag: String, size: u32 },
    /// Asks the government to string a power line between regions `a` and `b`, neighbours of the
    /// country, or to add circuits to the one there (`econ::line_works::order`, switch
    /// `power_lines`). It begins the day after, or is dropped if the country may not string it.
    BuildLine {
        tag: String,
        a: u32,
        b: u32,
        class: u8,
        circuits: u16,
    },
    /// Gives up the government's line going up between `a` and `b`, or only asked for; the points
    /// already paid are lost.
    CancelLine { tag: String, a: u32, b: u32 },
    /// Sends contingents to another theatre, or to join one there (`crate::war::moves`, switch
    /// `contingent_moves`; dropped without it). The weekly step finds the way, by land or sea, and
    /// the weeks. One that already left refuses; one that has not is sent anew, or stays if sent
    /// to where it stands.
    MoveContingents {
        tag: String,
        contingents: Vec<u32>,
        to: crate::war::moves::Destination,
    },
    /// The men wanted in a theatre (`crate::war::goals`, switch `theatre_goals`; dropped without
    /// it): the weekly step sends contingents there, or back to the capital's theatre. `None`
    /// takes the goal off, zero empties the theatre.
    SetTheatreGoal {
        tag: String,
        theatre: u8,
        men: Option<u32>,
    },
    /// Keeps contingents out of the goals' orders, or lets them in again (switch
    /// `theatre_goals`; dropped without it).
    PinContingents {
        tag: String,
        contingents: Vec<u32>,
        on: bool,
    },
    /// Takes back the bill of the country (`crate::bills`, switch `law_takes_time`). Nothing fell,
    /// so its subject does not rest. A no-op without one.
    WithdrawBill { tag: String },
    /// What the government does against the open economic crisis (`slump::Orders`, switch
    /// `crisis_works`): public works beyond the rule, per mille of GDP a year, and the year's tax
    /// rise held. A no-op with no crisis open; both end with it.
    SetCrisisResponse {
        tag: String,
        works: u16,
        hold_taxes: bool,
    },
    /// Puts a law in force before any vote (`crate::decrees`, switch `rule_by_decree`). A no-op
    /// without an emergency about the subject or the law of emergency powers.
    DecreeLaw { tag: String, law: u16 },
    /// The generation the country's type `unit` changes to and how fast (`war::refit`, switch
    /// `generation_choice`); `None`: always the newest it can equip. Read in the week; a no-op
    /// where `refit::check` refuses it.
    SetGeneration {
        tag: String,
        unit: String,
        generation: Option<u8>,
        pace: crate::war::refit::Pace,
    },
    /// [`GameCommand::SetMethod`] for one state (`region`) or, with `None`, the whole country, which
    /// clears what was fixed for the kind state by state. `method: None` hands it back: a state to
    /// the country's order, the country to the owners. `public` says the kind is a public building,
    /// which the government may fix under any ownership law: `Session::submit_as` fills it from the
    /// catalogue, whatever was sent, and turns a `SetMethod` of a public building into this one.
    FixMethod {
        tag: String,
        region: Option<u32>,
        kind: u16,
        method: Option<u8>,
        public: bool,
    },
    /// Orders technology `tech` at `share` of GDP a year (hundredths of a thousandth: 50 is 0.05 %),
    /// or opens a public programme for a practice, whose price the rule sets; `None` ends either.
    /// `Session::submit_as` checks it (`tech_orders::OrdersSetup::may`) and sets a programme's share
    /// to 0, which is how it is told from an order. `site`: the state of the pioneer plant.
    OrderTechnology {
        tag: String,
        tech: u16,
        share: Option<u16>,
        priority: bool,
        site: Option<u16>,
    },
    /// Puts `levels` more of the state's levels of `kind` in `region` on sale (`econ::state_sales`),
    /// at no less than `floor` thousandths of what a level costs to put up again, or changes the
    /// sale open there; no level ends it. What was sold stays sold.
    SellStateLevels {
        tag: String,
        region: u32,
        kind: u16,
        levels: u16,
        floor: u16,
    },
    /// Promises interest group `group` the concession `offer` for its votes on the bill on its way
    /// (`crate::house`, switch `laws_need_votes`), or with `None` takes the offer back. It binds
    /// when the bill passes. A no-op without a bill, or where `house::HouseSetup::offers` does not
    /// list it.
    NegotiateLaw {
        tag: String,
        group: u16,
        offer: Option<crate::house::Concession>,
    },
    /// Takes interest group `group` into the government at its price (`on`), or sends a partner
    /// away (`crate::house`, switch `laws_need_votes`). Sent away while something is owed to it,
    /// the word is broken.
    SetPartner { tag: String, group: u16, on: bool },
}

/// Fixes the method of `kind` in the whole country `ci`, or hands it back to the owners: either way
/// no state of it keeps one of its own.
fn fix_in_country(world: &mut GameWorld, ci: usize, kind: u16, method: Option<u8>) {
    world.industry.set_method(ci, kind, method);
    let regions = &world.econ.regions;
    (world.state_methods.rows).retain(|&(r, k, _)| {
        k != kind || (regions.get(r as usize)).is_none_or(|x| usize::from(x.market) != ci)
    });
}

/// Changes the levers of the country `tag` (`econ::levers`); unknown tags are no-ops.
/// `by` breaks every tariff clause it gives `partner` in the agreements in force (CT2): worth the
/// points on a year's imports from the partner (`Economy::yearly_exports`), a test failed.
fn break_tariff_clauses(
    world: &mut GameWorld,
    date: Date,
    (by, bi): (&str, usize),
    (partner, pi): (&str, usize),
    per_mille: Option<i16>,
) {
    use crate::treaty::ClauseKind;
    let bought = world.econ.yearly_exports(pi, bi);
    let value =
        bought * laplace_schelling::Fixed::from_ratio(i64::from(per_mille.unwrap_or(0)), 1000);
    let clauses: Vec<(u32, usize)> = world
        .treaties
        .agreements
        .iter()
        .flat_map(|a| {
            a.kept.iter().enumerate().filter_map(move |(i, c)| {
                let tariff = matches!(
                    c.kind,
                    ClauseKind::CustomsUnion
                        | ClauseKind::TariffPreference { .. }
                        | ClauseKind::TariffCap { rate: Some(_) }
                );
                (tariff && a.side(&c.giver).contains(&by) && a.side(&c.receiver).contains(&partner))
                    .then_some((a.id, i))
            })
        })
        .collect();
    for (agreement, clause) in clauses {
        world.treaties.record_breach(
            agreement,
            clause,
            by,
            value,
            date,
            crate::treaty::BreachCause::TestFailed,
        );
    }
}

fn set_levers(world: &mut GameWorld, tag: &str, f: impl FnOnce(&mut crate::econ::levers::Levers)) {
    let Some(ci) = world.countries.iter().position(|(_, c)| c.tag == tag) else {
        return;
    };
    world.levers.set(&mut world.econ.markets, ci, f);
}

/// The player is about to set `lever` of the country `tag`, now at what `of` reads, to `to`: a new
/// value makes it the player's, and none hands it back to its folder. The same value changes
/// nothing: the command may carry it along with another lever's.
fn hand(
    world: &mut GameWorld,
    tag: &str,
    lever: crate::delegation::Lever,
    to: Option<u16>,
    of: impl Fn(&crate::econ::levers::Levers) -> Option<u16>,
) {
    let Some(ci) = world.countries.iter().position(|(_, c)| c.tag == tag) else {
        return;
    };
    if of(&world.levers.of(ci)) == to {
        return;
    }
    if to.is_some() {
        crate::delegation::set_by_hand(world, ci, lever);
    } else {
        crate::delegation::unset_by_hand(world, ci, lever);
    }
}

impl Command<GameWorld> for GameCommand {
    fn apply(&self, ctx: &TickCtx, world: &mut GameWorld) {
        crate::decisions::ordered(world, self, ctx.date);
        match self {
            GameCommand::ChoosePlayer { tag } => {
                if let Some(id) = world.country_by_tag(tag) {
                    world.player = Some(id);
                    if let Some(ci) = crate::delegation::player(world) {
                        crate::delegation::moved_to(world, ci);
                    }
                }
            }
            GameCommand::SetResearch { tag, tech } => {
                let Some(ci) = world.countries.iter().position(|(_, c)| c.tag == *tag) else {
                    return;
                };
                let r = &world.research;
                let known = r.stage.get(ci).map_or(0, Vec::len);
                if ci < r.focus.len() && tech.is_none_or(|t| usize::from(t) < known) {
                    // A technology chosen is the player's (`delegation`); none, the folder's.
                    let lever = crate::delegation::Lever::ResearchFocus;
                    if tech.is_some() {
                        crate::delegation::set_by_hand(world, ci, lever);
                    } else {
                        crate::delegation::unset_by_hand(world, ci, lever);
                    }
                    world.research.focus[ci] = *tech;
                }
            }
            GameCommand::SetTaxRates { tag, rates } => {
                let Some(ci) = world.countries.iter().position(|(_, c)| c.tag == *tag) else {
                    return;
                };
                let Some(m) = world.econ.markets.get_mut(ci) else {
                    return;
                };
                let b = &mut m.budget;
                match rates {
                    Some(rates) => {
                        b.tax_auto = false;
                        for (r, v) in b.tax_rates.iter_mut().zip(rates) {
                            *r = Fixed::from_raw(i64::from(*v)).min(crate::econ::public::MAX_TAX);
                        }
                        crate::econ::public::cap_taxes(m);
                    }
                    None => {
                        b.tax_auto = true;
                        let base = crate::econ::public::historical_rates(ctx.date.year);
                        for (r, v) in b.tax_rates.iter_mut().zip(base) {
                            *r = (v * b.adjust).min(crate::econ::public::MAX_TAX);
                        }
                        crate::econ::public::cap_taxes(m);
                    }
                }
            }
            GameCommand::SetMigrationLaw { tag, law } => {
                let Some(ci) = world.countries.iter().position(|(_, c)| c.tag == *tag) else {
                    return;
                };
                if let Some(m) = world.econ.markets.get_mut(ci) {
                    m.laws.migration = *law;
                }
            }
            GameCommand::SetPolicyRate { tag, rate } => {
                let Some(ci) = world.countries.iter().position(|(_, c)| c.tag == *tag) else {
                    return;
                };
                if let Some(m) = world.econ.markets.get_mut(ci) {
                    m.money.rate_command = rate.map(|r| {
                        crate::econ::money::pct(i64::from(r)).min(crate::econ::money::MAX_RATE)
                    });
                }
            }
            GameCommand::SetCentralBank { tag, bank } => {
                let Some(ci) = world.countries.iter().position(|(_, c)| c.tag == *tag) else {
                    return;
                };
                if !bank.fixed() {
                    crate::econ::bank::leave_to_rule(world, ci);
                } else if let Some(m) = world.econ.markets.get_mut(ci) {
                    m.money.bank = *bank;
                }
            }
            GameCommand::SetGoldStandard { tag, choice } => {
                let Some(ci) = world.countries.iter().position(|(_, c)| c.tag == *tag) else {
                    return;
                };
                if let Some(st) = world.gold.countries.get_mut(ci) {
                    // A devaluation chooses no regime.
                    if *choice != Some(crate::econ::gold::GoldChoice::Devalue) {
                        st.chosen = choice.is_some();
                    }
                    st.pending = *choice;
                }
                crate::delegation::regime_chosen(world, ci);
            }
            GameCommand::SetCapitalControls { tag, on } => {
                let Some(ci) = world.countries.iter().position(|(_, c)| c.tag == *tag) else {
                    return;
                };
                if let Some(c) = world.capital.chosen.get_mut(ci) {
                    *c = Some(*on);
                }
            }
            GameCommand::SetGoldPosture { tag, posture } => {
                let Some(ci) = world.countries.iter().position(|(_, c)| c.tag == *tag) else {
                    return;
                };
                if let Some(st) = world.gold.countries.get_mut(ci) {
                    st.posture = *posture;
                }
            }
            GameCommand::ReturnLever { tag, lever } => {
                let Some(ci) = world.countries.iter().position(|(_, c)| c.tag == *tag) else {
                    return;
                };
                crate::delegation::give_back(world, ci, *lever);
            }
            GameCommand::TakeLever { tag, lever } => {
                let Some(ci) = world.countries.iter().position(|(_, c)| c.tag == *tag) else {
                    return;
                };
                crate::delegation::take(world, ci, *lever);
            }
            GameCommand::RefuseOffer { tag, act } => {
                let Some(ci) = world.countries.iter().position(|(_, c)| c.tag == *tag) else {
                    return;
                };
                crate::delegation::refuse(world, ci, *act);
            }
            GameCommand::OpenFolders => crate::delegation::open(world),
            GameCommand::OpenFoldersDelegated => crate::delegation::open_delegated(world),
            GameCommand::SetScorchedEarth { tag, enemy, on } => {
                let find = |t: &str| world.countries.iter().position(|(_, c)| c.tag == t);
                if let (Some(c), Some(e)) = (find(tag), find(enemy))
                    && c != e
                {
                    world.war.scorch.set(c as u16, e as u16, *on);
                }
            }
            GameCommand::SetServiceMonths { tag, months } => {
                let Some(ci) = world.countries.iter().position(|(_, c)| c.tag == *tag) else {
                    return;
                };
                let ci = ci as u16;
                if let Ok(i) = world
                    .war
                    .reserve
                    .countries
                    .binary_search_by_key(&ci, |c| c.country)
                {
                    // The forces system keeps it within the rule's bounds; 0 is not a length.
                    world.war.reserve.countries[i].service_months = (*months).max(1);
                    crate::delegation::set_by_hand(
                        world,
                        usize::from(ci),
                        crate::delegation::Lever::ServiceMonths,
                    );
                }
            }
            GameCommand::Mobilize { tag, on } => {
                let Some(ci) = world.countries.iter().position(|(_, c)| c.tag == *tag) else {
                    return;
                };
                if let Some(c) = world.war.countries.get_mut(ci) {
                    c.mobilized = *on;
                }
                // With the levels, the whole reserve or none of it.
                if world.mobilization.of(ci as u16).is_some() {
                    let level = if *on { crate::war::levels::TOP } else { 0 };
                    world.mobilization.set(ci as u16, level);
                }
            }
            GameCommand::SetMobilization { tag, level } => {
                let Some(ci) = world.countries.iter().position(|(_, c)| c.tag == *tag) else {
                    return;
                };
                if let Some(c) = world.war.countries.get_mut(ci) {
                    let level = (*level).min(crate::war::levels::TOP);
                    c.mobilized = level > 0;
                    world.mobilization.set(ci as u16, level);
                }
            }
            GameCommand::AnswerStrike { tag, answer } => {
                if let Some(ci) = world.countries.iter().position(|(_, c)| c.tag == *tag) {
                    world.strikes.answer(ci, *answer);
                }
            }
            // An order the contingents refuse does nothing: the screen asks first (`check_*`).
            GameCommand::MergeContingents {
                tag,
                contingents,
                into,
            } => {
                if let Some(cc) = world.contingents_of(tag) {
                    let _ = cc.merge(contingents, *into);
                }
            }
            GameCommand::SplitContingents {
                tag,
                contingents,
                parts,
            } => {
                if let Some(cc) = world.contingents_of(tag) {
                    let _ = cc.split(contingents, *parts);
                }
            }
            GameCommand::RegroupContingents {
                tag,
                contingents,
                parts,
            } => {
                if let Some(cc) = world.contingents_of(tag) {
                    let _ = cc.regroup(contingents, *parts);
                }
            }
            GameCommand::DisbandContingents { tag, contingents } => {
                let Some(ci) = world.countries.iter().position(|(_, c)| c.tag == *tag) else {
                    return;
                };
                if let Some(cc) = world.contingents.of_mut(ci as u16)
                    && let Some(cw) = world.war.countries.get_mut(ci)
                {
                    let home = crate::war::contingents::disband(cw, cc, contingents);
                    world.discharge(ci, home);
                }
            }
            GameCommand::MoveContingents {
                tag,
                contingents,
                to,
            } => {
                if let Some(cc) = world.contingents_of(tag) {
                    let _ = cc.send(contingents, *to);
                }
            }
            GameCommand::SetTheatreGoal { tag, theatre, men } => {
                if let Some(cc) = world.contingents_of(tag) {
                    cc.set_goal(*theatre, *men);
                }
            }
            GameCommand::PinContingents {
                tag,
                contingents,
                on,
            } => {
                if let Some(cc) = world.contingents_of(tag) {
                    cc.pin(contingents, *on);
                }
            }
            GameCommand::NameContingent {
                tag,
                contingent,
                name,
            } => {
                if let Some(cc) = world.contingents_of(tag) {
                    cc.name(*contingent, name.as_deref());
                }
            }
            GameCommand::SetContingentSize { tag, size } => {
                if let Some(cc) = world.contingents_of(tag) {
                    cc.set_size(*size);
                }
            }
            GameCommand::BuildLine {
                tag,
                a,
                b,
                class,
                circuits,
            } => {
                let Some(ci) = world.countries.iter().position(|(_, c)| c.tag == *tag) else {
                    return;
                };
                // Without the switch nobody reads the request.
                if world.power_lines.opened {
                    (world.power_lines.requests).push(crate::econ::power_lines::LineRequest {
                        market: ci as u16,
                        a: *a.min(b),
                        b: *a.max(b),
                        class: *class,
                        circuits: *circuits,
                    });
                }
            }
            GameCommand::WithdrawBill { tag } => {
                if let Some(ci) = world.countries.iter().position(|(_, c)| c.tag == *tag) {
                    world.bills.withdraw(ci);
                }
            }
            GameCommand::SetCrisisResponse {
                tag,
                works,
                hold_taxes,
            } => {
                if let Some(ci) = world.countries.iter().position(|(_, c)| c.tag == *tag)
                    && world.slump.open(ci)
                {
                    let orders = crate::slump::Orders {
                        works: (*works).min(crate::slump::WORKS_MILLE),
                        hold_taxes: *hold_taxes,
                    };
                    world.crisis_orders.set(ci, orders);
                }
            }
            GameCommand::DecreeLaw { tag, law } => {
                if let Some(ci) = world.countries.iter().position(|(_, c)| c.tag == *tag) {
                    world.decrees.asked = vec![(ci as u16, *law)];
                }
            }
            GameCommand::NegotiateLaw { tag, group, offer } => {
                if let Some(ci) = world.countries.iter().position(|(_, c)| c.tag == *tag) {
                    let ask = match offer {
                        Some(o) => crate::house::Ask::Offer(*group, *o),
                        None => crate::house::Ask::Retract(*group),
                    };
                    world.house.asked.push((ci as u16, ask));
                }
            }
            GameCommand::SetPartner { tag, group, on } => {
                if let Some(ci) = world.countries.iter().position(|(_, c)| c.tag == *tag) {
                    let ask = if *on {
                        crate::house::Ask::Invite(*group)
                    } else {
                        crate::house::Ask::Dismiss(*group)
                    };
                    world.house.asked.push((ci as u16, ask));
                }
            }
            GameCommand::SetGeneration {
                tag,
                unit,
                generation,
                pace,
            } => {
                if let Some(ci) = world.countries.iter().position(|(_, c)| c.tag == *tag)
                    && let Some(c) = world.war.countries.get_mut(ci)
                {
                    c.choice_mut(unit).ask = Some((*generation, *pace));
                }
            }
            GameCommand::CancelLine { tag, a, b } => {
                let Some(ci) = world.countries.iter().position(|(_, c)| c.tag == *tag) else {
                    return;
                };
                let border = (*a.min(b), *a.max(b));
                // One asked for today has no work yet: the request itself goes.
                (world.power_lines.requests)
                    .retain(|q| (q.a, q.b) != border || usize::from(q.market) != ci);
                let regions = &world.econ.regions;
                world.power_lines.works.retain(|w| {
                    (w.a, w.b) != border
                        || !w.public
                        || usize::from(regions[w.a as usize].market) != ci
                });
            }
            GameCommand::OrderForces {
                tag,
                unit,
                elements,
                colonial,
            } => {
                let Some(ci) = world.countries.iter().position(|(_, c)| c.tag == *tag) else {
                    return;
                };
                if *elements == 0 {
                    return;
                }
                if let Some(c) = world.war.countries.get_mut(ci) {
                    c.enqueue(crate::war::ForceOrder {
                        id: 0,
                        unit: unit.clone(),
                        generation: None,
                        colonial: *colonial,
                        ordered: Fixed::from_int(i64::from(*elements)),
                        delivered: Fixed::ZERO,
                        built: Vec::new(),
                        buying: Vec::new(),
                        stalled: 0,
                        replaces: false,
                    });
                }
            }
            GameCommand::SetExpedition { tag, war, men } => {
                if let Some(ci) = world.countries.iter().position(|(_, c)| c.tag == *tag)
                    && let Some(c) = world
                        .war
                        .colonial
                        .iter_mut()
                        .find(|c| c.war == *war && c.owner as usize == ci && !c.peace)
                {
                    c.wanted = *men;
                }
            }
            GameCommand::WarheadCap { tag, cap } => {
                if let Some(ci) = world.countries.iter().position(|(_, c)| c.tag == *tag) {
                    let caps = &mut world.warhead_caps;
                    let ci = ci as u16;
                    match (caps.binary_search_by_key(&ci, |(c, _)| *c), cap) {
                        (Ok(i), Some(n)) => caps[i].1 = *n,
                        (Ok(i), None) => {
                            caps.remove(i);
                        }
                        (Err(i), Some(n)) => caps.insert(i, (ci, *n)),
                        (Err(_), None) => {}
                    }
                }
            }
            GameCommand::NuclearTest { tag } => {
                if world.war.is_empty() {
                    return;
                }
                if let Some(ci) = world.countries.iter().position(|(_, c)| c.tag == *tag) {
                    let r = &mut world.war.nuclear.test_requests;
                    if !r.contains(&(ci as u16)) {
                        r.push(ci as u16);
                    }
                }
            }
            GameCommand::NuclearUse {
                tag,
                target,
                mode,
                warheads,
            } => {
                if world.war.is_empty() || *warheads == 0 {
                    return;
                }
                let at = |t: &str| world.countries.iter().position(|(_, c)| c.tag == t);
                if let (Some(by), Some(on)) = (at(tag), at(target)) {
                    world.war.nuclear.uses.push(crate::war::nuclear_use::Use {
                        by: by as u16,
                        target: on as u16,
                        mode: *mode,
                        warheads: *warheads,
                        answer: false,
                    });
                }
            }
            GameCommand::NuclearProgramme { tag, share } => {
                if world.war.is_empty() {
                    return;
                }
                let ci = world.countries.iter().position(|(_, c)| c.tag == *tag);
                if let Some(ci) = ci {
                    let d = ctx.date;
                    world.war.nuclear.set(
                        ci as u16,
                        share.map(|s| s.min(1000)),
                        (d.year, d.month, d.day),
                    );
                    crate::delegation::programme_set(world, ci);
                }
            }
            GameCommand::SetComposition { tag, composition } => {
                if let Some(ci) = world.countries.iter().position(|(_, c)| c.tag == *tag) {
                    world.war.composition.set(ci as u16, *composition);
                }
            }
            GameCommand::SetRequisition { tag, share } => {
                if let Some(ci) = world.countries.iter().position(|(_, c)| c.tag == *tag) {
                    world.war_levers.set_requisition(ci as u16, *share);
                }
            }
            GameCommand::SetThreatOrders { tag, on } => {
                let ci = world.countries.iter().position(|(_, c)| c.tag == *tag);
                if let Some(ci) = ci {
                    world.war_levers.set_threat_orders(ci as u16, *on);
                    // With the folders on, the lever is the defence folder's or the player's.
                    let lever = crate::delegation::Lever::ArmsOrders;
                    if *on {
                        crate::delegation::unset_by_hand(world, ci, lever);
                    } else {
                        crate::delegation::set_by_hand(world, ci, lever);
                    }
                }
            }
            GameCommand::SetOfficerSchool { tag, share } => {
                if let Some(ci) = world.countries.iter().position(|(_, c)| c.tag == *tag) {
                    world.war_levers.set_officer_school(ci as u16, *share);
                }
            }
            GameCommand::CancelOrder { tag, order } => {
                let Some(ci) = world.countries.iter().position(|(_, c)| c.tag == *tag) else {
                    return;
                };
                if let Some(c) = world.war.countries.get_mut(ci)
                    && let Some(at) = c.queue.iter().position(|o| o.id == *order)
                {
                    let o = c.queue.remove(at);
                    for (g, q) in o.built {
                        crate::war::add_goods(&mut c.depot, g, q);
                    }
                }
            }
            GameCommand::SetPosture { tag, enemy, attack } => {
                let index = |t: &str| world.countries.iter().position(|(_, c)| c.tag == t);
                if let (Some(me), Some(e)) = (index(tag), index(enemy))
                    && world.war.conflicts.at_war(me as u16, e as u16)
                {
                    world.war.fighting.set_posture(me as u16, e as u16, *attack);
                    // With the fronts drawn (`Switches::fronts`) the order of the war tab holds on
                    // every front against that enemy; `SetFrontPosture` sets one of them after.
                    if let Some(cf) = world.war.fronts.of_mut(me as u16) {
                        for f in cf.fronts.iter_mut().filter(|f| f.enemy == e as u16) {
                            f.attack = *attack;
                        }
                    }
                }
            }
            GameCommand::DrawFront {
                tag,
                front,
                enemy,
                states,
            } => {
                let index = |t: &str| world.countries.iter().position(|(_, c)| c.tag == t);
                if let (Some(me), Some(e)) = (index(tag), index(enemy)) {
                    // A new front takes the war tab's order against its enemy.
                    let attack = world
                        .war
                        .fighting
                        .posture(me as u16, e as u16)
                        .unwrap_or(false);
                    if let Some(cf) = world.war.fronts.of_mut(me as u16) {
                        let new = front.is_none_or(|id| cf.front(id).is_none());
                        let id = cf.draw(*front, e as u16, states);
                        if new && let Some(f) = cf.fronts.iter_mut().find(|f| f.id == id) {
                            f.attack = attack;
                        }
                    }
                }
            }
            GameCommand::DeleteFront { tag, front } => {
                if let Some(me) = world.countries.iter().position(|(_, c)| c.tag == *tag)
                    && let Some(cf) = world.war.fronts.of_mut(me as u16)
                {
                    cf.delete(*front);
                    if let Some(cc) = world.contingents.of_mut(me as u16) {
                        cc.front_deleted(*front);
                    }
                }
            }
            GameCommand::SendDivisions { tag, divisions, to } => {
                if let Some(me) = world.countries.iter().position(|(_, c)| c.tag == *tag)
                    && let Some(cf) = world.war.fronts.of_mut(me as u16)
                {
                    match world.contingents.of_mut(me as u16) {
                        Some(cc) if cf.takes(*to) => cc.order(divisions, *to, &[]),
                        Some(_) => {}
                        None => cf.order(divisions, *to),
                    }
                }
            }
            GameCommand::Resettle { tag, region } => {
                crate::war::resettle::order(world, tag, *region);
            }
            GameCommand::SetFleetMission {
                tag,
                force,
                share,
                mission,
            } => {
                crate::war::sea::set_mission(world, tag, *force, share, mission, None);
            }
            GameCommand::AllowArmsBreach { tag, category } => {
                if let Some(ci) = world.countries.iter().position(|(_, c)| c.tag == *tag)
                    && category.by_type()
                {
                    world.arms.allow(ci as u16, *category);
                }
            }
            GameCommand::DenounceArms { tag, agreement } => {
                crate::war::arms::denounce(world, tag, *agreement);
            }
            GameCommand::ArmsAbroad { tag, host } => {
                let index = |t: &str| {
                    world
                        .countries
                        .iter()
                        .position(|(_, c)| c.tag == t)
                        .map(|i| i as u16)
                };
                if let Some(ci) = index(tag) {
                    match host.as_deref().map(index) {
                        None => world.arms_abroad.set(ci, None),
                        Some(Some(h)) if crate::war::arms::cooperates(world, h, ci) => {
                            world.arms_abroad.set(ci, Some(h));
                        }
                        Some(_) => {}
                    }
                }
            }
            GameCommand::ConcealArmsBreach { tag, category } => {
                if let Some(ci) = world.countries.iter().position(|(_, c)| c.tag == *tag)
                    && category.by_type()
                {
                    world.arms.allow(ci as u16, *category);
                    let key = (ci as u16, *category);
                    if let Err(i) = world.arms.secret.binary_search(&key) {
                        world.arms.secret.insert(i, key);
                    }
                }
            }
            GameCommand::SetPropaganda {
                tag,
                per_million_gdp,
            } => {
                if let Some(mi) = world.countries.iter().position(|(_, c)| c.tag == *tag) {
                    world.media.set_propaganda(mi, *per_million_gdp);
                }
            }
            GameCommand::SendDivisionsTimed { tag, divisions, to } => {
                if let Some(me) = world.countries.iter().position(|(_, c)| c.tag == *tag)
                    && let Some(cf) = world.war.fronts.of_mut(me as u16)
                {
                    let ids: Vec<u32> = divisions.iter().map(|d| d.0).collect();
                    if let Some(cc) = world.contingents.of_mut(me as u16) {
                        if cf.takes(*to) {
                            cc.order(&ids, *to, divisions);
                        }
                        return;
                    }
                    cf.order(&ids, *to);
                    for d in &mut cf.divisions {
                        if d.transit == u16::MAX
                            && let Some(&(_, w)) = divisions.iter().find(|x| x.0 == d.id)
                        {
                            d.transit = w;
                            d.from = None;
                        }
                    }
                }
            }
            GameCommand::SetFrontObjective { tag, front, state } => {
                if let Some(me) = world.countries.iter().position(|(_, c)| c.tag == *tag)
                    && let Some(cf) = world.war.fronts.of_mut(me as u16)
                    && let Some(f) = cf.fronts.iter_mut().find(|f| f.id == *front)
                {
                    f.objective = *state;
                }
            }
            GameCommand::SetFrontPosture { tag, front, attack } => {
                if let Some(me) = world.countries.iter().position(|(_, c)| c.tag == *tag)
                    && let Some(cf) = world.war.fronts.of_mut(me as u16)
                    && let Some(f) = cf.fronts.iter_mut().find(|f| f.id == *front)
                {
                    f.attack = *attack;
                }
            }
            GameCommand::DisbandForces {
                tag,
                formation,
                elements,
            } => {
                let Some(ci) = world.countries.iter().position(|(_, c)| c.tag == *tag) else {
                    return;
                };
                if let Some(c) = world.war.countries.get_mut(ci) {
                    let home = crate::war::disband(c, *formation as usize, *elements);
                    world.discharge(ci, home);
                }
            }
            GameCommand::Demand {
                tag,
                target,
                demand,
                weeks,
            } => {
                let index = |t: &str| world.countries.iter().position(|(_, c)| c.tag == t);
                let (Some(by), Some(to)) = (index(tag), index(target)) else {
                    return;
                };
                if demand.side_a != [tag.clone()] || demand.side_b != [target.clone()] {
                    return;
                }
                // Nothing is asked of a country without land, nor in its name.
                if crate::extinct::first_gone(world, [tag, target]).is_some() {
                    return;
                }
                crate::war::crisis::open_crisis(
                    world,
                    by as u16,
                    to as u16,
                    demand.clone(),
                    *weeks,
                );
            }
            GameCommand::AnswerCrisis {
                tag,
                crisis,
                accept,
            } => {
                let me = world.countries.iter().position(|(_, c)| c.tag == *tag);
                if let Some(k) = world
                    .war
                    .conflicts
                    .crises
                    .iter_mut()
                    .find(|k| k.id == *crisis && Some(k.target as usize) == me)
                    && k.stage == crate::war::Stage::Waiting
                {
                    k.stage = if *accept {
                        crate::war::Stage::Accepted
                    } else {
                        crate::war::Stage::Refused
                    };
                }
            }
            GameCommand::Declare { tag, crisis, war } => {
                let me = world.countries.iter().position(|(_, c)| c.tag == *tag);
                crate::war::crisis_decide(world, *crisis, me, *war, ctx.date);
            }
            GameCommand::AnswerCall { tag, war, honour } => {
                let me = world.countries.iter().position(|(_, c)| c.tag == *tag);
                if let Some(me) = me {
                    crate::war::third::answer(world, *war, me as u16, *honour, ctx.date);
                }
            }
            GameCommand::SetLaw { tag, law } => {
                let Some(ci) = world.countries.iter().position(|(_, c)| c.tag == *tag) else {
                    return;
                };
                if ci < world.politics.laws.len() {
                    world.politics.request(ci as u16, *law);
                    crate::delegation::law_asked(world, ci, *law);
                }
            }
            // The switch moves the control: the new country is the player's (crises, the
            // treaties' table, the front's posture and third parties answer to it), and the
            // country left goes back to the AI's rules from the next week: its postures and its
            // expedition orders are dropped.
            GameCommand::SwitchCountry { tag } => {
                let Some(id) = world.country_by_tag(tag) else {
                    return;
                };
                let index = |id| {
                    world
                        .countries
                        .iter()
                        .position(|(x, _)| x == id)
                        .map(|i| i as u16)
                };
                let left = world.player.filter(|old| *old != id).and_then(index);
                world.player = Some(id);
                if let Some(ci) = crate::delegation::player(world) {
                    crate::delegation::moved_to(world, ci);
                }
                if let Some(old) = left {
                    world.war.fighting.postures.retain(|(c, _, _)| *c != old);
                    for c in world.war.colonial.iter_mut().filter(|c| c.owner == old) {
                        c.wanted = None;
                    }
                    // Nobody there answers for what the player ordered.
                    if world.tech_orders.of_country(old) {
                        world.tech_orders.forget(usize::from(old));
                        world.tech_orders.sync(&mut world.econ.markets);
                    }
                }
            }
            GameCommand::SetPayroll { tag, per_mille } => {
                let v = *per_mille;
                set_levers(world, tag, |l| l.payroll = v);
            }
            GameCommand::SetPublicPay { tag, per_mille } => {
                let v = *per_mille;
                set_levers(world, tag, |l| l.public_pay = v);
            }
            GameCommand::SetGoodsTariff {
                tag,
                goods,
                per_mille,
            } => {
                if let Some(ci) = world.countries.iter().position(|(_, c)| c.tag == *tag) {
                    let t = world.tariffs.table_mut(ci);
                    for &g in goods {
                        t.set_good(g, *per_mille);
                    }
                }
            }
            GameCommand::Embargo { tag, target, on } => {
                let pos = |t: &str| world.countries.iter().position(|(_, c)| c.tag == t);
                if let (Some(a), Some(b)) = (pos(tag), pos(target))
                    && a != b
                    && let (Ok(a), Ok(b)) = (u16::try_from(a), u16::try_from(b))
                {
                    world.tariffs.set_embargo(a, b, *on);
                    crate::delegation::embargo_set(world, usize::from(a), b, *on);
                }
            }
            GameCommand::SetPartnerTariff {
                tag,
                partner,
                per_mille,
                breach,
            } => {
                let pos = |t: &str| world.countries.iter().position(|(_, c)| c.tag == t);
                if let (Some(ci), Some(pi)) = (pos(tag), pos(partner))
                    && ci != pi
                    && let Ok(p) = u16::try_from(pi)
                {
                    crate::delegation::set_by_hand(
                        world,
                        ci,
                        crate::delegation::Lever::PartnerTariffs,
                    );
                    world.tariffs.table_mut(ci).set_partner(p, *per_mille);
                    if *breach && per_mille.is_some_and(|v| v > 0) {
                        break_tariff_clauses(world, ctx.date, (tag, ci), (partner, pi), *per_mille);
                    }
                }
            }
            GameCommand::SetTreasury {
                tag,
                reserve_weeks,
                surplus,
            } => {
                let (w, s) = (*reserve_weeks, *surplus);
                set_levers(world, tag, |l| {
                    l.reserve_weeks = w;
                    l.surplus = s;
                });
            }
            GameCommand::SetDeficitCap { tag, per_mille_gdp } => {
                let v = *per_mille_gdp;
                hand(world, tag, crate::delegation::Lever::DeficitCap, v, |l| {
                    l.deficit_cap
                });
                set_levers(world, tag, |l| l.deficit_cap = v);
            }
            GameCommand::SetStatePurchases {
                tag,
                goods,
                military,
            } => {
                let (g, mil) = (*goods, *military);
                // Of the two, the one the player changed is theirs (`delegation`); the other
                // stays where it is, with whoever has it.
                hand(
                    world,
                    tag,
                    crate::delegation::Lever::MilitaryShare,
                    mil,
                    |l| l.military,
                );
                hand(world, tag, crate::delegation::Lever::Purchases, g, |l| {
                    l.purchases
                });
                set_levers(world, tag, |l| {
                    l.purchases = g;
                    l.military = mil;
                });
            }
            GameCommand::SetIssuance { tag, shares } => {
                let v = *shares;
                set_levers(world, tag, |l| l.issuance = v);
            }
            GameCommand::SetWorksOrder { tag, order } => {
                let Some(ci) = world.countries.iter().position(|(_, c)| c.tag == *tag) else {
                    return;
                };
                if ci < world.econ.markets.len() {
                    world.levers.set_order(ci, order.clone());
                }
            }
            GameCommand::AddWork { tag, region, kind } => {
                let Some(ci) = world.countries.iter().position(|(_, c)| c.tag == *tag) else {
                    return;
                };
                let theirs = world
                    .econ
                    .regions
                    .get(*region as usize)
                    .is_some_and(|r| usize::from(r.market) == ci);
                // A railway or a road on land it holds (OC1): the daily `WorkRequests` queue it
                // with the occupier's works on, and drop it with them off.
                let held = !theirs && crate::econ::occupier::occupies(world, ci, *region);
                if theirs || held {
                    world
                        .levers
                        .requests
                        .push(crate::econ::levers::WorkRequest {
                            market: ci as u16,
                            region: *region,
                            kind: *kind,
                        });
                }
            }
            GameCommand::CancelWork { tag, work } => {
                let Some(ci) = world.countries.iter().position(|(_, c)| c.tag == *tag) else {
                    return;
                };
                let Some(m) = world.econ.markets.get_mut(ci) else {
                    return;
                };
                // Of works alike, the last: the first is the furthest on.
                if let Some(i) = m
                    .queue
                    .iter()
                    .rposition(|p| p.public && crate::econ::levers::WorkKey::of(p) == *work)
                {
                    m.queue.remove(i);
                    world.monuments.cancel(work.region, work.kind);
                    // A state factory cancelled: its order goes with it (`econ::industry`).
                    world.industry.take_order(work.region, work.kind);
                }
            }
            GameCommand::SetMethod { tag, kind, method } => {
                let Some(ci) = world.countries.iter().position(|(_, c)| c.tag == *tag) else {
                    return;
                };
                let Some(m) = world.econ.markets.get(ci) else {
                    return;
                };
                if method.is_some() && !crate::econ::industry::may_fix(&m.laws.effects[0]) {
                    return;
                }
                fix_in_country(world, ci, *kind, *method);
            }
            GameCommand::FixMethod {
                tag,
                region,
                kind,
                method,
                public,
            } => {
                let Some(ci) = world.countries.iter().position(|(_, c)| c.tag == *tag) else {
                    return;
                };
                let Some(m) = world.econ.markets.get(ci) else {
                    return;
                };
                let may = *public || crate::econ::industry::may_fix(&m.laws.effects[0]);
                if method.is_some() && !may {
                    return;
                }
                let Some(r) = *region else {
                    fix_in_country(world, ci, *kind, *method);
                    return;
                };
                let theirs = (world.econ.regions.get(r as usize))
                    .is_some_and(|x| usize::from(x.market) == ci);
                if theirs {
                    world.state_methods.set(r, *kind, *method);
                }
            }
            GameCommand::OrderTechnology {
                tag,
                tech,
                share,
                priority,
                site,
            } => {
                let Some(ci) = world.countries.iter().position(|(_, c)| c.tag == *tag) else {
                    return;
                };
                let Some(share) = *share else {
                    world.tech_orders.stop(ci, *tech);
                    world.tech_orders.sync(&mut world.econ.markets);
                    return;
                };
                world.tech_orders.give(crate::tech_orders::TechOrder {
                    country: ci as u16,
                    tech: *tech,
                    share,
                    priority: *priority,
                    since: (ctx.date.year, ctx.date.month, ctx.date.day),
                    site: *site,
                    ..Default::default()
                });
                world.tech_orders.sync(&mut world.econ.markets);
            }
            GameCommand::CloseStateLevels {
                tag,
                region,
                kind,
                levels,
            } => {
                let Some(ci) = world.countries.iter().position(|(_, c)| c.tag == *tag) else {
                    return;
                };
                let ri = *region as usize;
                let Some(r) = world.econ.regions.get_mut(ri) else {
                    return;
                };
                if usize::from(r.market) != ci {
                    return;
                }
                let n = i64::from(*levels).min(world.industry.state_level(ri, *kind));
                if n <= 0 {
                    return;
                }
                // Under an order the state's levels are first those that run it.
                let order = crate::econ::industry::state_order_in(
                    &world.industry,
                    &world.state_methods,
                    r,
                    ri,
                    *kind,
                );
                let first = r.plants.iter().find(|p| p.kind == *kind).map(|p| p.method);
                if let Some(to) = order.or(first) {
                    let split =
                        crate::econ::industry::state_split(&r.plants, *kind, n, to, |p| p.levels);
                    for (i, shut) in split {
                        r.plants[i].levels -= shut;
                    }
                }
                world.industry.add_state_level(ri, *kind, -n);
            }
            GameCommand::SellStateLevels {
                tag,
                region,
                kind,
                levels,
                floor,
            } => {
                let Some(ci) = world.countries.iter().position(|(_, c)| c.tag == *tag) else {
                    return;
                };
                let ri = *region as usize;
                let theirs =
                    (world.econ.regions.get(ri)).is_some_and(|r| usize::from(r.market) == ci);
                if !theirs {
                    return;
                }
                let own = world.industry.state_level(ri, *kind);
                let levels = i64::from(*levels).min(own);
                (world.state_sales).ask(ci as u16, *region, *kind, levels, *floor);
            }
            GameCommand::LiteracyCampaign { tag, on } => {
                // Without schooling (the rule off) there is nothing to teach with.
                if world.education.regions.is_empty() {
                    return;
                }
                let Some(ci) = world.countries.iter().position(|(_, c)| c.tag == *tag) else {
                    return;
                };
                let c = &mut world.education.campaigns;
                if c.len() <= ci {
                    c.resize(ci + 1, 0);
                }
                // The demography turns the start mark into the campaign's years.
                c[ci] = if *on {
                    crate::demography::education::CAMPAIGN_STARTS
                } else {
                    0
                };
            }
            GameCommand::ProposeTreaty { tag, to, proposal } => {
                // Neither a tag that names nobody nor a country without land.
                let gone = crate::treaty_table::proposal_gone(world, tag, to, proposal);
                if tag != to && gone.is_none() && proposal.side_a == [tag.clone()] {
                    let date = ctx.date;
                    world
                        .treaties
                        .table
                        .propose(tag, to, proposal.clone(), date);
                }
            }
            GameCommand::AnswerProposal { tag, id, answer } => {
                world
                    .treaties
                    .table
                    .answers
                    .push((*id, tag.clone(), answer.clone()))
            }
            GameCommand::Denounce { tag, agreement } => world
                .treaties
                .table
                .denounce
                .push((*agreement, tag.clone())),
            GameCommand::SetWarEconomy { tag, share } => {
                if let Some(ci) = world.countries.iter().position(|(_, c)| c.tag == *tag) {
                    world.war_economy.set(ci, *share);
                }
            }
            GameCommand::GrantStatus { unit, community } => world
                .community_support
                .grants
                .push((unit.clone(), *community)),
            GameCommand::AnswerDemand { unit, answer } => {
                world.independence.answers.push((unit.clone(), *answer))
            }
            GameCommand::Borders { op } => world.borders.pending.push(op.clone()),
            GameCommand::Liberate {
                by,
                states,
                tag,
                subject,
            } => world
                .borders
                .pending
                .push(crate::borders::Operation::Secede {
                    from: by.clone(),
                    states: states.clone(),
                    tag: tag.clone().unwrap_or_default(),
                    overlord: subject.then(|| by.clone()),
                    // Freeing one's own land: the old owner signs the creation.
                    signatories: vec![by.clone()],
                    terms: Default::default(),
                }),
            GameCommand::QueueWork { tag, work } | GameCommand::QueueStateWork { tag, work } => {
                let Some(ci) = world.countries.iter().position(|(_, c)| c.tag == *tag) else {
                    return;
                };
                let theirs = world
                    .econ
                    .regions
                    .get(work.region as usize)
                    .is_some_and(|r| usize::from(r.market) == ci);
                if theirs && let Some(m) = world.econ.markets.get_mut(ci) {
                    m.queue.push(crate::econ::state::Project {
                        public: true,
                        ..work.clone()
                    });
                    if matches!(self, GameCommand::QueueStateWork { .. }) {
                        world.industry.add_order(work.region, work.kind);
                    }
                }
            }
            // The session logs it as `QueueMonument`; without its rules there is no work to queue.
            GameCommand::BuildMonument { .. } => {}
            GameCommand::QueueMonument {
                tag,
                monument,
                work,
            } => {
                let theirs = world
                    .econ
                    .regions
                    .get(work.region as usize)
                    .and_then(|r| world.countries.iter().nth(usize::from(r.market)))
                    .is_some_and(|(_, c)| c.tag == *tag);
                if theirs {
                    crate::monuments::queue(world, monument, work.clone(), ctx.date);
                }
            }
            GameCommand::SetPublicPriority { tag, weights } => {
                let Some(ci) = world.countries.iter().position(|(_, c)| c.tag == *tag) else {
                    return;
                };
                crate::delegation::set_by_hand(world, ci, crate::delegation::Lever::WorksWeights);
                if let Some(m) = world.econ.markets.get_mut(ci) {
                    for (p, w) in m.budget.priority.iter_mut().zip(weights) {
                        *p = (*w).min(crate::econ::public::MAX_PRIORITY);
                    }
                }
            }
        }
    }
}

const COUNTRIES: ResourceId = ResourceId(0);
const CENSUS: ResourceId = ResourceId(1);

/// Records world population and GDP every January 1st.
pub struct Census;

impl System<GameWorld> for Census {
    type Changes = CensusRecord;

    fn name(&self) -> &'static str {
        "census"
    }

    fn cadence(&self) -> Cadence {
        Cadence::Yearly { month: 1, day: 1 }
    }

    fn access(&self) -> Access {
        Access::new()
            .read(COUNTRIES)
            .read(crate::econ::week::ECON)
            .write(CENSUS)
    }

    fn compute(&self, ctx: &TickCtx, world: &GameWorld) -> CensusRecord {
        let (population, gdp) = if world.econ.regions.is_empty() {
            world.countries.iter().fold((0i64, 0i64), |(p, g), (_, c)| {
                (p + c.population + c.colonial_population, g + c.total_gdp())
            })
        } else {
            (
                world.econ.regions.iter().map(|r| r.population()).sum(),
                world
                    .econ
                    .markets
                    .iter()
                    .map(|m| m.gdp_last_year.to_int_round())
                    .sum(),
            )
        };
        CensusRecord {
            date: ctx.date,
            population,
            gdp,
        }
    }

    fn apply(&self, _ctx: &TickCtx, record: CensusRecord, world: &mut GameWorld) {
        world.census.push(record);
    }
}

/// The systems of the game. Without a catalogue only the census runs (tools and old tests).
/// What the rules need besides the world: the economy catalogue and the technology tree.
#[derive(Clone)]
pub struct Rules {
    pub catalogue: Arc<Catalogue>,
    pub tree: Option<Arc<crate::research::TechTree>>,
    /// Laws, interest groups and movements; without them politics stands still.
    pub politics: Option<Arc<crate::politics::Politics>>,
    /// The community catalogue; without it the population carries no communities.
    pub communities: Option<Arc<crate::demography::communities::CommunityTable>>,
    /// Map, catalogue of countries and scenario the border operations read; without them border
    /// commands wait in the queue.
    pub borders: Option<Arc<crate::borders::BorderRules>>,
    /// Which subjects their overlord defends (`Switches::overlord_defends`); `None` off.
    pub overlord_defends: Option<Arc<crate::borders::OverlordDefence>>,
    /// The votes at the end of a ward's term (`Switches::ward_vote`); `None` off.
    pub ward_votes: Option<Arc<crate::borders::vote::WardVotes>>,
    /// Rules of influence (`data/diplomacy/influence.ron`); without them nobody holds any.
    pub influence: Option<Arc<crate::influence::InfluenceSetup>>,
    /// The unit catalogue and how the forces sit in peace; without them no forces run.
    pub war: Option<(Arc<crate::war::Military>, Arc<crate::war::PeaceRules>)>,
    /// The AI's military budget by the threat (`Switches::ai_budget`, with forces and
    /// `relations`): its rule and what the relations' measures need.
    pub ai_budget: Option<Arc<crate::war::budget::BudgetSetup>>,
    /// IA15: conscription, service and research by the military budget (`Switches::ai_mobilise`,
    /// with `ai_budget`).
    pub ai_mobilise: Option<Arc<crate::war::mobilise::MobiliseSetup>>,
    /// Crises and declaration (slice B): their rules and the clause catalogue that carries out
    /// a demand accepted. Only with forces.
    pub crisis: Option<Arc<crate::war::CrisisSetup>>,
    /// The war on land (slice C): the map's neighbours and the states' depth. Only with forces
    /// and `Switches::war`.
    pub fight: Option<Arc<crate::war::fight::FightSetup>>,
    /// Distances for the freight of trade; without them trade pays no freight.
    pub trade: Option<Arc<crate::econ::trade::Geography>>,
    /// Customs duties (`Switches::customs_duties`): each country's 1925 gap; without them the
    /// tariff collects nothing.
    pub duties: Option<Arc<crate::econ::customs::Duties>>,
    /// Rules that change everyone's results, each off by default until a PR of its own
    /// switches it on.
    pub switches: Switches,
    /// Schooling of 1925 and the literacy campaign; without them literacy follows the yearly rule
    /// of the economy.
    pub education: Option<Arc<crate::demography::education::EducationRules>>,
    /// Children per woman of 1925 (`Switches::fertility_start_1925`).
    pub fertility_1925: Option<Arc<crate::demography::FertilityStart>>,
    /// Life expectancy of 1925 (`Switches::life_start_1925`).
    pub life_1925: Option<Arc<crate::demography::LifeStart>>,
    /// Children per woman before the fall, by state id less one
    /// (`Switches::fertility_before_fall`).
    pub fertility_before_fall: Option<Arc<Vec<Fixed>>>,
    /// Independence by movement (`data/borders/independence.ron`); without it colonies only
    /// grow their movement.
    pub independence: Option<Arc<crate::borders::independence::IndependenceSetup>>,
    /// What the monthly step of the agreements reads (`treaty_system`): the yearly loss of the
    /// reputation and the laws that are forms of government. With `clause_tests` or
    /// `reputation`.
    pub treaties: Option<Arc<crate::treaty_system::TreatySetup>>,
    /// Settlement in money and reserves (`Switches::payments_settle`): the 1925 reserves and
    /// the share of new gold that goes to them; without it trade settles nothing.
    pub settle: Option<Arc<crate::econ::payments::SettleRules>>,
    /// The gold standard (`Switches::gold_standard`, with `payments_settle`): the 1925 regimes
    /// and the cover rule; without it every currency floats.
    pub gold: Option<Arc<crate::econ::gold::GoldRules>>,
    /// Private capital that follows the returns (`Switches::capital_follows_rate`, with
    /// `payments_settle`); without it only government bonds cross borders.
    pub capital: Option<Arc<crate::econ::capital::CapitalRules>>,
    /// The household fuel the countryside gathers (`Switches::household_biomass`).
    pub biomass: Option<Arc<crate::econ::biomass::BiomassRules>>,
    /// The state's offices with computers (`Switches::computer_efficiency` with
    /// `fiscal_capacity`).
    pub admin: Option<Arc<crate::econ::admin::AdminRules>>,
    /// The reach of the mass media (`Switches::media`).
    pub media: Option<Arc<crate::media::MediaRules>>,
    /// The peace dividend (`Switches::peace_dividend`, DP1).
    pub dividend: Option<Arc<crate::econ::public::DividendRule>>,
    /// The treaty caps by type in force (`Switches::arms_by_type`, `war::arms`).
    pub arms: Option<Arc<crate::war::arms::ArmsRules>>,
    /// The war economy (`Switches::war_economy`, `war::conversion`).
    pub war_economy: Option<Arc<crate::war::conversion::WarEconomyRules>>,
    /// The strategic AI's crisis and war in shadow (`Switches::shadow_ai`): it only records.
    pub shadow: Option<Arc<crate::shadow::ShadowSetup>>,
    /// IA13: the AI's crises and wars by the shadow's thresholds (`Switches::ai_crisis`).
    pub ai_crisis: Option<Arc<crate::shadow::ShadowSetup>>,
    /// IA17: the AI's nuclear ladder (`Switches::ai_nuclear`).
    pub ai_nuclear: Option<Arc<crate::war::nuclear_ai::NuclearAiSetup>>,
    /// EP1: the AI's tariffs and embargoes as a weapon (`Switches::ai_economic_pressure`).
    pub pressure: Option<Arc<crate::pressure::PressureSetup>>,
    /// The folders of the player's government (`Switches::folder_delegation`): how they offer a
    /// devaluation, as the AI does (`ai_currency`).
    pub folders: Option<Option<crate::econ::gold::AiCurrency>>,
    /// NB1: the grievance of the neutrals harmed by a blockade (`Switches::blockade_grievance`).
    pub grievance: Option<crate::war::grievance::GrievanceRules>,
    /// FN8: the memory of war (`Switches::war_memory`).
    pub war_memory: Option<crate::war::memory::MemoryRules>,
    /// IA16: the AI's alliances against a common enemy (`Switches::ai_alliance`).
    pub ai_alliance: Option<Arc<crate::alliance::AllianceSetup>>,
    /// The tariff preferences offered inside a bond (`Switches::tariff_offers`).
    pub tariff_offers: Option<Arc<crate::preference::OfferSetup>>,
    /// The supply contracts the AI proposes (`Switches::supply_contracts` with `negotiation`).
    pub supply_offers: Option<Arc<crate::treaty::ClauseCatalogue>>,
    /// FN16: the AI leaves a defence it would not honour (`Switches::ai_denounce`).
    pub ai_denounce: Option<Arc<crate::alliance::AllianceSetup>>,
    /// FN11: the AI enters a war under way without a duty (`Switches::ai_join_war`).
    pub ai_join: Option<Arc<crate::shadow::ShadowSetup>>,
    /// TG1: the metropole's rival helps the new country of a colonial war
    /// (`Switches::rival_aid`).
    pub rival_aid: Option<Arc<crate::war::rival_aid::RivalAidSetup>>,
    /// DT1: the pairs of neighbouring states the central banks' rule reads
    /// (`Switches::central_bank_by_cause`).
    pub bank_borders: Option<Arc<Vec<(u16, u16)>>>,
    /// FN18: the lost territory feeds politics (`Switches::lost_territory`).
    pub lost_territory: Option<Arc<crate::relations::LostSetup>>,
    /// C2: private debt as a stock (`Switches::private_debt`).
    pub private_debt: Option<Arc<crate::econ::private_debt::PrivateDebtRule>>,
    /// The exchange rate and foreign trade (`Switches::exchange_moves_trade` and
    /// `balance_moves_exchange`).
    pub exchange: Option<crate::econ::exchange::ExchangeRules>,
    /// C3: the confidence (`Switches::confidence`).
    pub confidence: Option<Arc<crate::econ::confidence::ConfidenceRule>>,
    /// The share market (`Switches::share_market`).
    pub shares: Option<Arc<crate::econ::shares::ShareRule>>,
    /// The mood of the share market (`Switches::market_mood`).
    pub mood: Option<Arc<crate::econ::mood::MoodRule>>,
    /// H2: the historical entries that measure (`Switches::history_entries`).
    pub history_entries: Option<Arc<crate::history_entries::EntriesSetup>>,
    /// The monuments built by decision (`Switches::monuments`).
    pub monuments: Option<Arc<crate::monuments::MonumentsSetup>>,
    /// The strikes in peace (`Switches::peace_strikes`).
    pub strikes: Option<Arc<crate::strikes::StrikeSetup>>,
    /// The tension of each state (`Switches::state_tension`).
    pub tension: Option<Arc<crate::tension::TensionSetup>>,
    /// The governments' programmes (`Switches::government_programmes`).
    pub programmes: Option<Arc<crate::programmes::ProgrammesSetup>>,
    /// Who governs (`Switches::who_governs`).
    pub governing: Option<Arc<crate::governing::GoverningSetup>>,
    /// The laws that take time (`Switches::law_takes_time`).
    pub bills: Option<Arc<crate::bills::BillsSetup>>,
    /// Ruling by decree (`Switches::rule_by_decree`).
    pub decrees: Option<Arc<crate::decrees::DecreesSetup>>,
    /// The laws that take hold little by little (`Switches::laws_take_hold`).
    pub rollout: Option<Arc<crate::rollout::RolloutSetup>>,
    /// The technologies the state orders (`Switches::tech_orders`).
    pub tech_orders: Option<Arc<crate::tech_orders::OrdersSetup>>,
    /// H3: the historical pressure (`Switches::history_pressure`).
    pub history_pressure: Option<Arc<crate::history_pressure::PressureSetup>>,
    /// H4: the casus belli and the cost of a demand without one (`Switches::casus_belli`).
    pub casus_belli: Option<Arc<crate::war::casus_belli::CasusBelliSetup>>,
    /// RV2: what an ended claim leaves in the hostility (`Switches::claim_fades`).
    pub claim_memory: Option<Arc<crate::claim_memory::ClaimMemorySetup>>,
    /// GV1: the tension of the agendas that rearm (`Switches::agenda_tension`).
    pub agenda_tension: Option<Arc<crate::agenda_tension::TensionSetup>>,
    /// GF1: the rivalry of the great powers (`Switches::power_rivalry`).
    pub rivalry: Option<Arc<crate::rivalry::RivalrySetup>>,
    /// The agendas whose dates the records keep (`crate::records`, with
    /// `Switches::history_agendas`).
    pub recorded_agendas: Option<Arc<crate::agendas::AgendasSetup>>,
    /// H7: the historical characters, without effect (`Switches::characters`).
    pub characters: Option<Arc<crate::characters::CharactersSetup>>,
    /// Which of the player's decisions are recorded (`crate::decisions`).
    pub decisions: Option<Arc<crate::decisions::DecisionRules>>,
}

impl Rules {
    /// The month of the research, as the simulation runs it; the screen of the state's orders asks it
    /// what comes without one (`research_system::Research::alone`).
    pub fn research(&self) -> Option<crate::research_system::Research> {
        Some(crate::research_system::Research {
            cat: Arc::clone(&self.catalogue),
            tree: Arc::clone(self.tree.as_ref()?),
            wage_floor: self.switches.small_market_wage_floor,
            foreign_technique: self.switches.foreign_technique,
            programme: self.fight.as_ref().and_then(|f| f.programme.clone()),
            orders: self.tech_orders.clone(),
        })
    }
}

pub use crate::switches::Switches;

use crate::access::Typed;
pub use crate::foreign_capital::CapitalDiag;

pub fn schedule(threads: usize, rules: Option<Rules>) -> Schedule<GameWorld> {
    schedule_with_diag(threads, rules, CapitalDiag::default())
}

/// [`schedule`] with the diagnostics of capital across borders a study asks for
/// (`docs/foreign-capital.pt-BR.md`, section 10): not a rule, not in the save.
pub fn schedule_with_diag(
    threads: usize,
    rules: Option<Rules>,
    diag: CapitalDiag,
) -> Schedule<GameWorld> {
    let mut s = Schedule::new(threads);
    s.add(Census);
    let research = rules.as_ref().and_then(Rules::research);
    if let Some(Rules {
        // Read by the world itself (`Session::new`), not by a system.
        overlord_defends: _,
        ward_votes,
        catalogue: cat,
        tree,
        politics,
        communities,
        borders,
        influence,
        war,
        ai_budget,
        ai_mobilise,
        trade,
        duties,
        switches,
        education,
        fertility_1925,
        life_1925,
        fertility_before_fall,
        independence,
        crisis,
        treaties,
        fight,
        settle,
        gold,
        capital,
        biomass,
        admin,
        media,
        dividend,
        arms,
        war_economy,
        shadow,
        ai_crisis,
        ai_nuclear,
        pressure,
        folders,
        grievance,
        war_memory,
        ai_alliance,
        tariff_offers,
        supply_offers,
        ai_denounce,
        ai_join,
        rival_aid,
        bank_borders,
        lost_territory,
        private_debt,
        exchange,
        confidence,
        shares,
        mood,
        history_entries,
        monuments,
        strikes,
        tension,
        programmes,
        governing,
        bills,
        decrees,
        rollout,
        tech_orders,
        history_pressure,
        casus_belli,
        claim_memory,
        agenda_tension,
        rivalry,
        recorded_agendas,
        characters,
        decisions,
    }) = rules
    {
        // H2: the historical entries measure; they write only their own record.
        if let Some(setup) = history_entries {
            s.add(crate::history_entries::EntriesMonth { setup });
        }
        // H3: the open entries' factor on their movements, read by the politics next month.
        if let Some(setup) = history_pressure {
            s.add(crate::history_pressure::PressureMonth { setup });
        }
        // H4: the casus belli of the month and the cost of the demands without one.
        if let Some(setup) = casus_belli {
            s.add(crate::war::casus_belli::CasusBelliMonth { setup });
        }
        // RV2: what the ended claims leave in the hostility.
        if let Some(setup) = claim_memory {
            s.add(crate::claim_memory::ClaimMemoryMonth { setup });
        }
        // GV1: the tension of the agendas that rearm.
        if let Some(setup) = agenda_tension {
            s.add(crate::agenda_tension::AgendaTensionMonth { setup });
        }
        // GF1: the rivalry of the great powers.
        if let Some(setup) = rivalry {
            s.add(crate::rivalry::RivalryMonth { setup });
        }
        // What is kept only to be shown: the armies and the agendas.
        if war.is_some() || recorded_agendas.is_some() {
            s.add(crate::records::RecordsMonth {
                military: war.as_ref().map(|(m, _)| Arc::clone(m)),
                agendas: recorded_agendas,
            });
        }
        // The player's decisions and what came after them.
        if let Some(rules) = decisions {
            s.add(crate::decisions::DecisionsMonth {
                rules,
                catalogue: Arc::clone(&cat),
                borders: borders.clone(),
                duties: duties.clone(),
            });
        }
        // H7: the characters appear and die; they write only their own record.
        if let Some(setup) = characters.clone() {
            s.add(crate::characters::CharactersMonth { setup });
        }
        // The AI's crisis and war in shadow: reads the world, writes only its record.
        if let Some(setup) = shadow {
            s.add(crate::shadow::ShadowMonth { setup });
        }
        // IA17: the AI's nuclear ladder.
        if let Some(setup) = ai_nuclear {
            s.add(crate::war::nuclear_ai::AiNuclear { setup });
        }
        // EP1: the AI's tariffs and embargoes as a weapon.
        if let Some(setup) = pressure {
            s.add(crate::pressure::AiPressure { setup });
        }
        // The folders of the player's government.
        if let Some(ai) = folders {
            s.add(crate::delegation::FolderWeek { ai });
        }
        // NB1: the grievance of the neutrals harmed by a blockade.
        if let Some(rules) = grievance {
            // MF5b: the military counts the raiders' submarines.
            let mil = rules
                .sunk
                .as_ref()
                .and(war.as_ref())
                .map(|(m, _)| Arc::clone(m));
            s.add(crate::war::grievance::GrievanceMonth { rules, mil });
        }
        // FN8: the memory of war.
        if let Some(rules) = war_memory {
            s.add(Typed(crate::war::memory::MemoryMonth { rules }));
        }
        // IA13: the AI demands, escalates and declares (`Switches::ai_crisis`).
        if let Some(setup) = ai_crisis {
            s.add(crate::shadow::AiCrisis { setup });
        }
        // IA16: the AI's alliances against a common enemy (`Switches::ai_alliance`).
        if let Some(setup) = ai_alliance {
            s.add(crate::alliance::AiAlliance { setup });
        }
        // The tariff preferences inside a bond (`Switches::tariff_offers`).
        if let Some(setup) = tariff_offers {
            s.add(crate::preference::TariffOffers { setup });
        }
        // The supply contracts who is short of a good asks for (`Switches::supply_contracts`).
        if let Some(clauses) = supply_offers {
            s.add(crate::supply_offer::SupplyOffers { clauses });
        }
        // FN16: the AI leaves a defence it would not honour (`Switches::ai_denounce`).
        if let Some(setup) = ai_denounce {
            s.add(crate::denounce::AiDenounce { setup });
        }
        // FN11: the AI enters a war under way without a duty (`Switches::ai_join_war`).
        if let Some(setup) = ai_join {
            s.add(crate::war::join::AiJoin { setup });
        }
        // TG1: the metropole's rival helps the new country (`Switches::rival_aid`).
        if let Some(setup) = rival_aid {
            s.add(crate::war::rival_aid::RivalAid { setup });
        }
        if let Some(p) = &politics {
            let civil = (fight.as_ref())
                .and_then(|f| f.colonial.as_ref())
                .and_then(|k| k.civil.clone());
            s.add(
                crate::polity::PoliticsSystem::new(Arc::clone(p), Arc::clone(&cat))
                    .with_media(media.clone().filter(|_| switches.media_effects))
                    .with_lost_territory(lost_territory.clone())
                    .with_own_plot(switches.own_plot_is_work)
                    .with_lost_living(switches.lost_living)
                    .with_regime_contrast(switches.regime_contrast)
                    .with_plan_reinvests(switches.plan_reinvests)
                    .with_legitimacy_at_home(switches.legitimacy_at_home)
                    // H7b: the characters' effects.
                    .with_characters(characters.clone())
                    .with_strikes(strikes.clone())
                    .with_programmes(programmes)
                    .with_governing(governing)
                    .with_bills(bills)
                    .with_decrees(decrees)
                    .with_rollout(rollout)
                    .with_civil(civil),
            );
        }
        if let (Some(setup), Some((military, peace))) = (ai_mobilise, &war) {
            s.add(crate::war::mobilise::AiMobilise {
                setup,
                mil: Arc::clone(military),
                peace: Arc::clone(peace),
                cat: Arc::clone(&cat),
                politics: politics.clone(),
                tree: tree.clone(),
                combat: fight.is_some(),
            });
        }
        // The levels of mobilization read the great powers.
        let budget_relations = ai_budget.clone();
        if let (Some(setup), Some((military, peace))) = (ai_budget, &war) {
            s.add(crate::war::budget::AiBudget {
                setup,
                mil: Arc::clone(military),
                peace: Arc::clone(peace),
                cat: Arc::clone(&cat),
                communities: communities.clone(),
                combat: fight.is_some(),
                folders: switches.folder_delegation,
            });
        }
        // FN9: the table reads the end of the war from the war's support rules.
        let end_years = fight
            .as_ref()
            .and_then(|f| f.conduct.as_ref())
            .map_or(0, |k| k.rules.support.end_years);
        // OB1b: the week pays the conscripts by the same rule the cap reads.
        let conscripts = war
            .as_ref()
            .filter(|(_, peace)| peace.conscript_pay.is_some())
            .map(|(mil, peace)| {
                Arc::new(crate::war::conscript::ConscriptPay {
                    mil: Arc::clone(mil),
                    peace: Arc::clone(peace),
                    politics: politics.clone(),
                })
            });
        if let Some((military, peace)) = war {
            let mut forces = crate::war::Forces::new(
                Arc::clone(&cat),
                Arc::clone(&military),
                peace,
                politics.clone(),
                crisis,
                fight,
            );
            forces.arms = arms.clone();
            forces.budget_classes = switches.budget_classes;
            forces.folders = switches.folder_delegation;
            forces.relations = budget_relations;
            forces.communities = communities.clone();
            s.add(forces);
            // The caps by type in force (`Switches::arms_by_type`): denunciations and the test.
            if let Some(rules) = &arms {
                s.add(crate::war::arms::ArmsWeek {
                    rules: Arc::clone(rules),
                    military,
                });
            }
        }
        // The tension of each state (`Switches::state_tension`).
        if let Some(setup) = tension {
            s.add(crate::tension::TensionMonth { setup });
        }
        // The strikes in peace: before the week that runs the plants without the strikers.
        if let Some(setup) = &strikes {
            s.add(crate::strikes::StrikeWeek {
                setup: Arc::clone(setup),
            });
        }
        // The orders of technology: before the week that delivers what they buy.
        if let (Some(setup), Some(tree)) = (&tech_orders, &tree) {
            s.add(crate::tech_orders::OrdersWeek {
                setup: Arc::clone(setup),
                tree: Arc::clone(tree),
            });
        }
        // The supply contracts: what each is due this week, before the week that sends it.
        if switches.supply_contracts && switches.trade_by_pair {
            s.add(crate::supply_deal::SupplyWeek {
                goods: Arc::clone(&cat),
            });
        }
        s.add(crate::econ::week::Week {
            tech_orders: tech_orders.is_some(),
            supply_contracts: switches.supply_contracts && switches.trade_by_pair,
            by_level: switches.switch_by_level,
            tractor: switches.tractor_pace_by_gain,
            peace_dividend: switches.peace_dividend,
            budget_classes: switches.budget_classes,
            annual_compound: switches.annual_rate_compound,
            rate_by_law: switches.folder_delegation,
            default_needs_debt: switches.default_needs_debt,
            cat: Arc::clone(&cat),
            tree: tree.clone(),
            geo: trade.filter(|_| switches.trade_by_pair),
            by_pair: switches.trade_by_pair,
            treaty_tariffs: switches.treaties_in_force && switches.trade_by_pair,
            duties,
            union_services: switches.union_services && switches.trade_by_pair,
            war_closes: switches.war && switches.trade_by_pair,
            gross: switches.trade_gross && switches.trade_by_pair,
            secession_trade: switches.secession_trade
                && switches.trade_gross
                && switches.trade_by_pair,
            wage_floor: switches.small_market_wage_floor,
            // The week reads the stakes whenever a rule can make them: the funds abroad, or the
            // colony's plants at independence.
            foreign_flow: switches.foreign_flow || switches.foreign_contract,
            keep_profit: diag.keep_profit,
            remit_cap: diag.remit_cap,
            home_payout: diag.home_payout,
            local_payout: diag.local_payout
                || (switches.capital_local_payout && switches.foreign_flow),
            fiscal_capacity: switches.fiscal_capacity,
            wage_by_scarcity: switches.wage_by_scarcity,
            fear_keeps_money: switches.fear_keeps_money,
            basics_by_own_goods: switches.basics_by_own_goods,
            state_firm_profit_once: switches.state_firm_profit_once,
            state_levels_obey: switches.state_levels_on(),
            treasury_builds_own: switches.treasury_builds_on(),
            orders_trade: switches.market_orders_trade,
            forces_trade: switches.forces_orders_trade && switches.trade_by_pair,
            gold: gold.filter(|_| switches.gold_standard && switches.payments_settle),
            capital: capital.filter(|_| switches.capital_follows_rate && switches.payments_settle),
            settle: settle.filter(|_| switches.payments_settle),
            stock: switches.market_stock,
            biomass,
            admin,
            occupied_works: switches.occupied_works,
            occupier_works: switches.occupier_works,
            state_industry: switches.state_industry,
            media: media.clone(),
            war_economy: war_economy.clone(),
            army_transport: switches.army_transport && switches.supply_path && switches.war,
            private_debt,
            exchange,
            arrival: switches.arrival_price && switches.trade_by_pair,
            split: switches.split_nontradeables,
            split_buyers: switches.split_state_buyers && switches.split_nontradeables,
            conscripts,
            monuments: monuments.clone(),
            raise_years: strikes.as_ref().map_or(0, |s| s.rules.answers.raise_years),
            paid_is_got: switches.seller_gets_what_was_paid,
        });
        // The war economy (EG1): civilian plants convert to the military goods and back.
        if let Some(rules) = &war_economy {
            s.add(crate::war::conversion::WarEconomy {
                cat: Arc::clone(&cat),
                rules: Arc::clone(rules),
            });
        }
        s.add(crate::econ::monthly::Labour {
            cat: Arc::clone(&cat),
            jobs_follow_use: switches.jobs_follow_use,
            laid_off_wait: switches.laid_off_wait,
            colony_distance: switches.colony_migration_distance,
            colony_one_road: switches.colony_one_road,
            soldiers_follow: switches.demob_follows_war,
            to_vacancy: switches.migration_to_vacancy,
            savings_follow: switches.savings_follow_people,
            from_all: switches.call_up_from_all,
            lost_living: switches.lost_living,
            own_food: switches.own_food_is_income,
            farm_pay: switches
                .farm_wage_picks_method
                .then_some(crate::econ::monthly::WageFloor(
                    switches.small_market_wage_floor,
                )),
        });
        // C3a: the confidence reads the banking laws (`Switches::banking_law`).
        let insurance = politics.clone().filter(|_| switches.banking_law);
        s.add(
            crate::demography::Demography::new(Arc::clone(&cat), politics)
                .with_communities(communities)
                .with_education(education)
                .with_vacancy_pull(switches.migration_to_vacancy)
                .with_hospital_needs_school(switches.hospital_needs_school)
                .with_vital_rest(switches.carry_vital_rest)
                .with_small_schooling_steps(switches.mothers_schooling_step)
                .with_custom(switches.fertility_custom)
                .with_fertility_start(fertility_1925)
                .with_life_start(life_1925)
                .with_before_fall(fertility_before_fall),
        );
        // The works the governments asked for enter the queue the next day (D8).
        s.add(crate::econ::monthly::WorkRequests {
            cat: Arc::clone(&cat),
            tree: tree.clone(),
            occupied_works: switches.occupied_works,
            occupier_works: switches.occupier_works,
            state: state_rule(&switches),
            own_input: switches.own_input_fix,
            input_loss: switches.method_by_input_loss,
        });
        // The AI's monuments, before the public works spend what the treasury has to spare.
        if let (Some(setup), Some(construction)) = (monuments, cat.construction) {
            s.add(crate::monuments::MonumentsMonth {
                setup,
                construction,
            });
        }
        s.add(crate::econ::monthly::Investment {
            family_hours: switches.family_hours_unpaid && switches.new_level_family_hours,
            put_back: switches.farm_levels_put_back,
            hand_farms: switches.hand_farms_last,
            state_levels: switches.state_levels_on(),
            treasury_builds_own: switches.treasury_builds_on(),
            by_level: switches.switch_by_level,
            tractor: switches.tractor_pace_by_gain,
            cat: Arc::clone(&cat),
            tree: tree.clone(),
            wage_floor: switches.small_market_wage_floor,
            foreign_flow: switches.foreign_flow,
            capital_brake: switches.capital_brake,
            local_payout: switches.capital_local_payout && switches.foreign_flow,
            host_share_risk: switches.host_share_risk && switches.foreign_flow,
            by_gap: switches.capital_by_gap && switches.foreign_flow,
            no_crowding: diag.no_crowding,
            no_release: diag.no_release,
            occupied_works: switches.occupied_works,
            occupier_works: switches.occupier_works,
            fixed_methods: switches.fixed_methods,
            state_industry: switches.state_industry,
            loop_fix: switches.construction_loop_fix,
            schools_on_account: switches.schools_on_account,
            crisis_works: switches.crisis_works,
            fear_keeps: switches.fear_keeps_money,
            dividend: dividend.clone(),
            own_input: switches.own_input_fix,
            input_loss: switches.method_by_input_loss,
            private_default: confidence.is_some() && !diag.no_private_default,
            scarcity: switches.wage_by_scarcity,
            builder_from_goods: switches.builder_from_goods,
        });
        // The state's levels on sale, the day before the fund's new works.
        if switches.state_sales && switches.state_industry {
            s.add(crate::econ::state_sales::StateSalesMonth {
                rule: crate::econ::state_sales::SaleRule::new(
                    Arc::clone(&cat),
                    tree.clone(),
                    &switches,
                ),
            });
        }
        // C3: the confidence, on the 1st, before the investment.
        if let Some(rule) = confidence {
            s.add(crate::econ::confidence::ConfidenceMonth {
                rule,
                insurance,
                opts: crate::econ::confidence::Options {
                    pull: switches.contagion_pull,
                    deadband: switches.confidence_deadband,
                },
                by_loans: switches.contagion_by_loans,
                needs_states: switches.fear_needs_states,
                shares,
                mood,
            });
        }
        if switches.economic_crisis {
            s.add(crate::slump::SlumpMonth {
                cat: Arc::clone(&cat),
            });
        }
        if let Some(research) = research {
            s.add(research);
        }
        let borders = borders.map(|b| {
            if switches.foreign_contract {
                Arc::new(b.with_colonial_plants(&cat))
            } else {
                b
            }
        });
        if switches.tractor_pace_by_gain {
            // Before the switches of the month, which spend the quotas it opens.
            s.add(crate::econ::tractor::TractorPace {
                cat: Arc::clone(&cat),
                wage_floor: switches.small_market_wage_floor,
            });
        }
        if switches.gradual_switches {
            // Before `Yearly`, which with this on keeps the methods the plants have.
            s.add(crate::econ::yearly::MethodSwitches {
                rule: crate::econ::yearly::SwitchRule::new(
                    Arc::clone(&cat),
                    tree.clone(),
                    &switches,
                ),
            });
        }
        let rule = crate::econ::yearly::SwitchRule::new(Arc::clone(&cat), tree.clone(), &switches);
        if rule.weekly_orders {
            s.add(crate::econ::yearly::OrderedMethods { rule });
        }
        if switches.power_lines {
            s.add(crate::econ::line_works::LineRequests {
                cat: Arc::clone(&cat),
                tree: tree.clone(),
            });
            s.add(crate::econ::line_works::LineWorks {
                cat: Arc::clone(&cat),
                tree: tree.clone(),
                loop_fix: switches.construction_loop_fix,
                fear_keeps: switches.fear_keeps_money,
            });
        }
        s.add(crate::econ::yearly::Yearly {
            cat,
            tree,
            wage_floor: switches.small_market_wage_floor,
            foreign_contract: switches.foreign_contract,
            media,
            fixed_methods: switches.fixed_methods,
            loop_fix: switches.construction_loop_fix,
            fear_keeps: switches.fear_keeps_money,
            dividend,
            own_input: switches.own_input_fix,
            input_loss: switches.method_by_input_loss,
            scarcity: switches.wage_by_scarcity,
            gradual: switches.gradual_switches,
            last_plant_upkeep: switches.last_plant_upkeep,
            farm_gap: switches.farm_gap_closes,
            by_level: switches.switch_by_level,
            tractor: switches.tractor_pace_by_gain,
            family_hours: switches.family_hours_unpaid,
            real_loss: switches.switch_by_real_loss,
            if_sold: switches.staple_farms_switch_if_sold,
            nuclear_capital: switches.nuclear_capital,
            taxes_climb_back: switches.taxes_climb_back,
            taxes_come_down: switches.taxes_come_down,
            crisis_works: switches.crisis_works,
            hand_farms: switches.hand_farms_last,
            bank_borders,
        });
        // The agreements in force: tribute paid and tested, terms run out (off by default).
        if let Some(setup) = treaties {
            if let (true, Some(cat)) = (switches.negotiation, setup.clauses.clone()) {
                // RV3c: the AI proposes to buy and sell land (`Switches::land_price`).
                if switches.land_price && switches.land_not_for_sale {
                    s.add(crate::land_offers::LandOffers {
                        clauses: Arc::clone(&cat),
                    });
                }
                // AD1: the AI asks its creditors for relief (`Switches::debtor_asks_relief`).
                if switches.debtor_asks_relief && switches.relief_small_loss {
                    s.add(crate::relief_ask::ReliefAsks {
                        clauses: Arc::clone(&cat),
                    });
                }
                s.add(crate::treaty_table::TableWeek {
                    cat,
                    own_victory: switches.ai_peace,
                    // FN9: read from the war's support rules (0 with the switch off).
                    end_years,
                });
            }
            if switches.clause_tests
                || switches.reputation
                || switches.treaty_terms
                || switches.signed_treaties_enter
                || switches.annuity_steps
            {
                s.add(crate::treaty_system::TreatyMonth {
                    setup,
                    tests: switches.clause_tests,
                    terms: switches.treaty_terms,
                });
            }
        }
        // Last in the day: an operation sees the day's results and the next day sees its own.
        if let Some(setup) = influence {
            s.add(crate::influence::InfluenceSystem { setup });
        }
        if let Some(setup) = independence {
            s.add(crate::borders::independence::IndependenceSystem { setup });
        }
        if let Some(votes) = ward_votes {
            s.add(crate::borders::vote::WardVoteMonth { votes });
        }
        if let Some(rules) = borders {
            s.add(crate::borders::op::Borders { rules });
        }
    }
    s
}

pub type GameSim = Simulation<GameWorld, GameCommand>;

/// A running campaign: the simulation and the commands applied before it was last loaded.
pub struct Session {
    pub sim: GameSim,
    earlier: Vec<Stamped<GameCommand>>,
    /// The country each issuer plays, by [`GameCommand::ChoosePlayer`] and
    /// [`GameCommand::SwitchCountry`]: session state, not the world's (the simulation never
    /// reads it, so a switch does not change the hash). Rebuilt from the command log on load.
    players: std::collections::BTreeMap<Issuer, String>,
    /// Keys of the catalogues the rules index by position, written with every save.
    catalog: Option<crate::save_format::CatalogKeys>,
    adapted: Differences,
    /// What checks a work the player asks for (`AddWork` → `QueueWork`); without rules the
    /// request waits for the daily `WorkRequests`.
    works: Option<WorkRules>,
    /// What checks a monument the player asks for (`BuildMonument` → `QueueMonument`).
    monuments: Option<Arc<crate::monuments::MonumentsSetup>>,
    /// What works out the weeks of a division sent (`SendDivisions` → `SendDivisionsTimed`);
    /// without it the weekly step works them out.
    fronts: Option<FrontsTransit>,
    /// `Switches::folder_delegation`: the first order of a campaign opens the folders before it
    /// (`OpenFolders`), or the lever it sets would not be marked as the player's.
    folders: bool,
    /// What an order may wait for in the first weeks ([`Session::counts_from`]).
    waits: crate::order_dates::Waits,
    /// The player's orders the last checks refused, for the screen; never the world's.
    refused: Vec<Refused>,
}

/// All that a save holds of a [`Session`], copied by [`Session::copy`].
pub struct CampaignCopy {
    game_version: String,
    label: String,
    seed: u64,
    clock: Clock,
    world: GameWorld,
    catalog: Option<crate::save_format::CatalogKeys>,
    log: CommandLog<GameCommand>,
    applied: Vec<u64>,
    next_seq: u64,
}

impl CampaignCopy {
    /// Hashes the world and writes it by names.
    pub fn save_file(self) -> Result<SaveFile<GameCommand>, SaveError> {
        let mut header = SaveHeader::new(
            GAME_ID,
            &self.game_version,
            self.seed,
            self.clock,
            hash_of(&self.world),
        );
        header.label = self.label;
        Ok(SaveFile {
            header,
            snapshot: crate::save_format::encode_world(&self.world, self.catalog.as_ref())?,
            log: self.log,
            applied: self.applied,
            next_seq: self.next_seq,
            differences: Differences::default(),
        })
    }
}

/// The most refusals kept for a screen that never asks for them.
const REFUSED_KEPT: usize = 64;

/// The rules and map the weeks of transit of a division sent read (`war::fronts::transit_weeks`).
struct FrontsTransit {
    rules: Arc<crate::war::fronts::FrontRules>,
    fight: Arc<crate::war::fight::FightSetup>,
}

impl FrontsTransit {
    fn of(rules: &Rules) -> Option<Self> {
        let fight = rules.fight.clone()?;
        Some(Self {
            rules: fight.fronts.clone()?,
            fight,
        })
    }

    /// `SendDivisions` with each division's weeks, as the weekly step would count them: the
    /// step lowers every transit by a week before it works out those of the divisions just sent,
    /// so a division sent now arrives a week after the reckoning by rail.
    fn timed(
        &self,
        world: &GameWorld,
        tag: &str,
        divisions: &[u32],
        to: crate::war::fronts::Place,
    ) -> Option<GameCommand> {
        use crate::war::fronts::Place;
        let me = world.countries.iter().position(|(_, c)| c.tag == tag)?;
        let cf = world.war.fronts.of(me as u16)?;
        if to == Place::Idle {
            return None;
        }
        if let Place::Front(f) = to
            && cf.front(f).is_none()
        {
            return None;
        }
        // The weekly step finds the way of a contingent's journey; `war::moves::Net::forecast`
        // tells its weeks before that.
        if self.fight.moves.is_some() && world.contingents.of(me as u16).is_some() {
            return None;
        }
        let capital = self.fight.capitals.get(tag).copied();
        if let (Some(cc), Some(theatres)) = (
            world.contingents.of(me as u16),
            self.fight.theatres.as_deref(),
        ) {
            let ground = crate::war::contingents::Ground {
                theatres,
                rules: &self.rules,
                centre_km: &self.fight.centre_km,
                capital,
                moves: None,
            };
            let bases = ground.bases(world, me as u16);
            let stand = to.into();
            let timed = cc
                .list
                .iter()
                .filter(|c| divisions.contains(&c.id) && c.stand != stand)
                .map(|c| {
                    let from = c.from.unwrap_or(c.stand);
                    let w = ground.weeks(cf, &bases, c, from, stand);
                    (c.id, w.saturating_add(1))
                })
                .collect();
            return Some(GameCommand::SendDivisionsTimed {
                tag: tag.to_owned(),
                divisions: timed,
                to,
            });
        }
        let timed = cf
            .divisions
            .iter()
            .filter(|d| divisions.contains(&d.id) && d.place != to)
            .map(|d| {
                let from = d.from.unwrap_or(d.place);
                let w = crate::war::fronts::transit_weeks(
                    &self.rules,
                    cf,
                    &self.fight.centre_km,
                    capital,
                    from,
                    to,
                );
                (d.id, w.saturating_add(1))
            })
            .collect();
        Some(GameCommand::SendDivisionsTimed {
            tag: tag.to_owned(),
            divisions: timed,
            to,
        })
    }
}

/// The catalogue, tree and switch a work asked for is checked with.
struct WorkRules {
    cat: Arc<Catalogue>,
    tree: Option<Arc<crate::research::TechTree>>,
    occupied_works: bool,
    /// `Switches::occupier_works` (OC1).
    occupier_works: bool,
    /// The state's factories (`Switches::state_industry`).
    state: Option<crate::econ::monthly::StateRule>,
    /// `Switches::tech_orders`.
    tech_orders: Option<Arc<crate::tech_orders::OrdersSetup>>,
    /// `Switches::state_levels_obey`.
    state_levels: bool,
    /// `Switches::state_sales`.
    sales: bool,
}

impl Rules {
    /// Hands the world the rules that a command reads from it. They are not state: neither saved
    /// nor hashed, so a session takes them as it starts, new or loaded.
    fn mark(&self, world: &mut GameWorld) {
        if !self.switches.budget_classes && !world.budget_classes.countries.is_empty() {
            // A profile change must take effect before the first monthly or military order.
            world.budget_classes = Default::default();
            for m in &mut world.econ.markets {
                m.budget.class_pay = None;
            }
        }
        world.borders.defence = self.overlord_defends.clone();
        let crisis = self.war.as_ref().and(self.crisis.as_ref());
        world.war.ai_calls = crisis.is_some_and(|c| c.rules.ai_honour.is_some());
    }
}

impl WorkRules {
    fn of(rules: &Rules) -> Self {
        Self {
            cat: Arc::clone(&rules.catalogue),
            tree: rules.tree.clone(),
            occupied_works: rules.switches.occupied_works,
            occupier_works: rules.switches.occupier_works,
            state: state_rule(&rules.switches),
            tech_orders: rules.tech_orders.clone(),
            state_levels: rules.switches.state_levels_on(),
            sales: rules.switches.state_sales && rules.switches.state_industry,
        }
    }

    /// The share an order of `tech` goes in with (0 for a practice's programme), or `None` when
    /// `tag` may not ask for it now.
    fn order(&self, world: &GameWorld, tag: &str, tech: u16, share: u16) -> Option<u16> {
        use crate::tech_orders::Form;
        let (setup, tree) = (self.tech_orders.as_deref()?, self.tree.as_deref()?);
        let c = world.countries.iter().position(|(_, c)| c.tag == tag)?;
        match setup.may(world, tree, c, usize::from(tech)).ok()? {
            Form::Programme => Some(0),
            Form::Order => {
                let least = crate::tech_orders::LEAST_SHARE.min(setup.rule.max_share);
                (share > 0).then(|| share.clamp(least, setup.rule.max_share))
            }
        }
    }

    /// Whether `kind` is a public building (`Building::public`).
    fn public(&self, kind: u16) -> bool {
        (self.cat.buildings.get(usize::from(kind))).is_some_and(|b| b.public)
    }

    /// Whether the country `tag` owns a level of `kind` that an order may reach under any law
    /// (`Switches::state_levels_obey`), in `region` or anywhere.
    fn owns(&self, world: &GameWorld, tag: &str, region: Option<u32>, kind: u16) -> bool {
        let Some(ci) = world.countries.iter().position(|(_, c)| c.tag == tag) else {
            return false;
        };
        let own = |ri: usize| {
            usize::from(world.econ.regions[ri].market) == ci
                && world.industry.state_level(ri, kind) > 0
        };
        self.state_levels
            && match region {
                Some(r) => (r as usize) < world.econ.regions.len() && own(r as usize),
                None => (0..world.industry.state_levels.len()).any(own),
            }
    }

    /// An order for a method of `kind` that nothing would obey, with the reason to show: the
    /// ownership law leaves the method to the owners, and the state owns no level there.
    fn method_refused(&self, world: &GameWorld, command: &GameCommand) -> Option<Refused> {
        let GameCommand::FixMethod {
            tag,
            region,
            kind,
            method: Some(_),
            public: false,
        } = command
        else {
            return None;
        };
        let ci = world.countries.iter().position(|(_, c)| c.tag == *tag)?;
        let laws = &world.econ.markets.get(ci)?.laws.effects[0];
        let free = self.state_levels && !laws.is_neutral() && !crate::econ::industry::may_fix(laws);
        free.then_some(Refused::Method {
            region: *region,
            kind: *kind,
        })
    }

    /// The work `tag` asks for in `region`, as the daily `WorkRequests` would queue it now, or why
    /// it would not.
    fn check(
        &self,
        world: &GameWorld,
        year: i32,
        tag: &str,
        region: u32,
        kind: u16,
    ) -> Result<(crate::econ::state::Project, bool), WorkRefusal> {
        let ci = world.countries.iter().position(|(_, c)| c.tag == tag);
        let ci = ci.ok_or(WorkRefusal::Foreign)?;
        let stopped = self
            .occupied_works
            .then(|| crate::econ::construction::stopped(world))
            .flatten();
        let is_stopped = |ri: usize| stopped.as_ref().is_some_and(|s| s[ri]);
        let unlocks =
            crate::econ::Unlocks::new(&self.cat, year, self.tree.as_deref(), &world.research);
        crate::econ::monthly::accept_one(
            &self.cat,
            world,
            &unlocks,
            year,
            &is_stopped,
            &[],
            &[],
            &crate::econ::levers::WorkRequest {
                market: ci as u16,
                region,
                kind,
            },
            self.state.as_ref(),
            self.occupied_works && self.occupier_works,
        )
    }

    /// Why the line `command` asks for would not begin; `None` when it would, by what is known now.
    fn line_refused(&self, world: &GameWorld, command: &GameCommand) -> Option<Refused> {
        let GameCommand::BuildLine {
            tag,
            a,
            b,
            class,
            circuits,
        } = command
        else {
            return None;
        };
        let ci = world.countries.iter().position(|(_, c)| c.tag == *tag)?;
        let (a, b) = (*a.min(b), *a.max(b));
        let ask = crate::econ::power_lines::LineRequest {
            market: ci as u16,
            a,
            b,
            class: *class,
            circuits: *circuits,
        };
        match crate::econ::line_works::order(&self.cat, self.tree.as_deref(), world, &ask) {
            // Before the lines open the order waits for its day.
            Ok(_) | Err(LineRefusal::NotYet) => None,
            Err(why) => Some(Refused::Line { a, b, why }),
        }
    }

    /// Whether `tag` asks for a work on foreign land it holds, with the occupier's works on
    /// (OC1): it goes to the daily `WorkRequests` as asked, which queue it in the occupier's
    /// queue.
    fn abroad(&self, world: &GameWorld, tag: &str, region: u32) -> bool {
        self.occupied_works
            && self.occupier_works
            && world
                .countries
                .iter()
                .position(|(_, c)| c.tag == tag)
                .is_some_and(|ci| crate::econ::occupier::occupies(world, ci, region))
    }
}

/// The state's factories, when `state_industry` is on.
pub fn state_rule(switches: &Switches) -> Option<crate::econ::monthly::StateRule> {
    switches
        .state_industry
        .then_some(crate::econ::monthly::StateRule {
            fixed_methods: switches.fixed_methods,
            wage_floor: switches.small_market_wage_floor,
            tractor: switches.tractor_pace_by_gain,
            state_levels: switches.state_levels_on(),
        })
}

#[derive(Debug)]
pub enum LoadError {
    Save(SaveError),
    /// The save's technologies, goods or buildings no longer match the game's catalogues.
    Catalog(crate::save_format::CatalogError),
    /// The world was written in a newer format than this build reads.
    Newer {
        found: u32,
        supported: u32,
        /// Version of the game that wrote it.
        written_by: String,
    },
    /// The snapshot decoded, but its hash is not the one recorded when it was written.
    HashMismatch {
        recorded: StateHash,
        actual: StateHash,
    },
}

impl std::fmt::Display for LoadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LoadError::Save(e) => write!(f, "{e}"),
            LoadError::Catalog(e) => write!(f, "{e}"),
            LoadError::Newer {
                found,
                supported,
                written_by,
            } => write!(
                f,
                "written by version {written_by} in world format {found}; this build reads up to {supported}"
            ),
            LoadError::HashMismatch { recorded, actual } => {
                write!(
                    f,
                    "state hash {actual} differs from the recorded {recorded}"
                )
            }
        }
    }
}

impl std::error::Error for LoadError {}

pub use crate::save_format::decode_world;

impl Session {
    pub fn new(
        world: GameWorld,
        seed: u64,
        start: Date,
        threads: usize,
        rules: Option<Rules>,
    ) -> Self {
        Self::new_with_diag(world, seed, start, threads, rules, CapitalDiag::default())
    }

    /// [`Session::new`] with the diagnostics of capital across borders a study asks for.
    pub fn new_with_diag(
        mut world: GameWorld,
        seed: u64,
        start: Date,
        threads: usize,
        rules: Option<Rules>,
        diag: CapitalDiag,
    ) -> Self {
        let catalog = rules.as_ref().map(crate::save_format::CatalogKeys::of);
        let works = rules.as_ref().map(WorkRules::of);
        let monuments = rules.as_ref().and_then(|r| r.monuments.clone());
        let fronts = rules.as_ref().and_then(FrontsTransit::of);
        let folders = rules.as_ref().is_some_and(|r| r.switches.folder_delegation);
        let waits = (rules.as_ref()).map_or_else(Default::default, crate::order_dates::Waits::of);
        if let Some(r) = &rules {
            r.mark(&mut world);
        }
        Self {
            sim: Simulation::new(world, seed, start, schedule_with_diag(threads, rules, diag)),
            earlier: Vec::new(),
            players: Default::default(),
            catalog,
            adapted: Differences::default(),
            works,
            monuments,
            fronts,
            folders,
            waits,
            refused: Vec::new(),
        }
    }

    pub fn world(&self) -> &GameWorld {
        self.sim.world()
    }

    pub fn clock(&self) -> Clock {
        self.sim.clock()
    }

    pub fn state_hash(&self) -> StateHash {
        hash_of(self.sim.world())
    }

    /// Issues `command` for the local player. Freeing land is refused (dropped) unless the
    /// land is the player's own country (decision 3 of `docs/borders.pt-BR.md`); the simulation
    /// itself only checks that the states are `by`'s.
    pub fn submit(&mut self, command: GameCommand) {
        self.submit_as(PLAYER, command);
    }

    /// Issues `command` for `issuer` (a player slot of a multiplayer server).
    pub fn submit_as(&mut self, issuer: Issuer, command: GameCommand) {
        // A work asked for is checked now and joins the queue at once, as a line the player can
        // move or cancel; one the state may not build there is dropped, as the daily check would,
        // and so is a line, with the reason kept for the screen (`Session::take_refused`).
        let command = match (&command, &self.works) {
            (GameCommand::BuildLine { .. }, Some(w)) => {
                if let Some(why) = w.line_refused(self.sim.world(), &command) {
                    self.refuse(issuer, why);
                    return;
                }
                command
            }
            (GameCommand::AddWork { tag, region, kind }, Some(w)) => {
                let year = self.sim.clock().date.year;
                match w.check(self.sim.world(), year, tag, *region, *kind) {
                    // The day's check queues it with the occupier's.
                    Ok(_) if w.abroad(self.sim.world(), tag, *region) => command,
                    Ok((work, false)) => GameCommand::QueueWork {
                        tag: tag.clone(),
                        work,
                    },
                    Ok((work, true)) => GameCommand::QueueStateWork {
                        tag: tag.clone(),
                        work,
                    },
                    Err(why) => {
                        let (region, kind) = (*region, *kind);
                        self.refuse(issuer, Refused::Work { region, kind, why });
                        return;
                    }
                }
            }
            _ => command,
        };
        let Some(command) = self.method_order(command) else {
            return;
        };
        let why = (self.works.as_ref()).and_then(|w| w.method_refused(self.sim.world(), &command));
        if let Some(why) = why {
            self.refuse(issuer, why);
            return;
        }
        let command = match command {
            GameCommand::SellStateLevels { .. }
                if !(self.works.as_ref()).is_some_and(|w| w.sales) =>
            {
                return;
            }
            // Off, a save may still keep an order: nothing touches it, nor what it cost.
            GameCommand::OrderTechnology { .. }
                if !(self.works.as_ref()).is_some_and(|w| w.tech_orders.is_some()) =>
            {
                return;
            }
            GameCommand::OrderTechnology {
                tag,
                tech,
                share: Some(share),
                priority,
                site,
            } => {
                let world = self.sim.world();
                let share = (self.works.as_ref()).and_then(|w| w.order(world, &tag, tech, share));
                if share.is_none() {
                    return;
                }
                GameCommand::OrderTechnology {
                    tag,
                    tech,
                    share,
                    priority,
                    site,
                }
            }
            command => command,
        };
        // A monument asked for is checked now and its work joins the queue at once.
        let command = match &command {
            GameCommand::BuildMonument { tag, monument } => {
                let world = self.sim.world();
                let work = self.monuments.as_ref().and_then(|s| {
                    let ci = world.countries.iter().position(|(_, c)| c.tag == *tag)?;
                    let m = s.monument(monument)?;
                    let region = s.check(world, self.sim.clock().date.year, ci, m).ok()?;
                    Some(s.work(m, region))
                });
                let Some(work) = work else {
                    return;
                };
                GameCommand::QueueMonument {
                    tag: tag.clone(),
                    monument: monument.clone(),
                    work,
                }
            }
            _ => command,
        };
        // Without the journeys nobody would carry it out.
        if matches!(command, GameCommand::MoveContingents { .. })
            && self.fronts.as_ref().is_none_or(|f| f.fight.moves.is_none())
        {
            return;
        }
        if matches!(
            command,
            GameCommand::SetTheatreGoal { .. } | GameCommand::PinContingents { .. }
        ) && (self.fronts.as_ref())
            .and_then(|f| f.fight.moves.as_ref())
            .is_none_or(|m| !m.goals)
        {
            return;
        }
        // A division sent gets its weeks of transit now, so the screens read them at the click.
        let command = match (&command, &self.fronts) {
            (GameCommand::SendDivisions { tag, divisions, to }, Some(f)) => f
                .timed(self.sim.world(), tag, divisions, *to)
                .unwrap_or(command),
            _ => command,
        };
        match &command {
            GameCommand::Liberate { by, .. } if self.player_of(issuer) != Some(by.as_str()) => {
                return;
            }
            GameCommand::ChoosePlayer { tag } | GameCommand::SwitchCountry { tag } => {
                if self.world().country_by_tag(tag).is_none() {
                    return;
                }
                self.players.insert(issuer, tag.clone());
            }
            // The world does not know the switch: this is where it is refused.
            GameCommand::OpenFoldersDelegated
                if !self.folders || !crate::delegation::unopened(self.sim.world()) =>
            {
                return;
            }
            _ => {}
        }
        // Until its first player, the AI set every lever of the country taken.
        let first_player = self.world().player.is_none()
            && matches!(
                command,
                GameCommand::ChoosePlayer { .. } | GameCommand::SwitchCountry { .. }
            );
        if self.folders
            && crate::delegation::unopened(self.sim.world())
            && !matches!(command, GameCommand::OpenFoldersDelegated)
        {
            self.sim.submit(issuer, GameCommand::OpenFolders);
        }
        match self.counts_from(&command) {
            Some(day) => self.queue_for(issuer, day, command),
            None => {
                self.sim.submit(issuer, command);
            }
        }
        if self.folders && first_player {
            self.sim.submit(issuer, GameCommand::OpenFoldersDelegated);
        }
        // A decision holds at once, even paused (`Simulation::apply_due`): the world after the
        // next tick is the same, and the screens show it now. With more than one issuer the
        // commands wait for their tick, so that each tick applies them in key order.
        if self.players.keys().all(|&i| i == issuer) {
            self.sim.apply_due();
        }
    }

    fn refuse(&mut self, issuer: Issuer, what: Refused) {
        if issuer == PLAYER {
            if self.refused.len() >= REFUSED_KEPT {
                self.refused.remove(0);
            }
            self.refused.push(what);
        }
    }

    /// The orders of the local player refused as they were given, since the last call.
    pub fn take_refused(&mut self) -> Vec<Refused> {
        std::mem::take(&mut self.refused)
    }

    /// An order about a method as the session takes it: whether the building is public is the
    /// catalogue's to say, not the sender's, and a `SetMethod` of a public one becomes a
    /// `FixMethod`; so does one for a kind the state owns levels of (`Switches::state_levels_obey`),
    /// which obey as a public building does. `None` for a method the building does not have. Other
    /// commands pass as they are.
    fn method_order(&self, command: GameCommand) -> Option<GameCommand> {
        match command {
            GameCommand::SetMethod { tag, kind, method }
                if (self.works.as_ref()).is_some_and(|w| {
                    w.state_levels && usize::from(kind) < w.cat.buildings.len()
                }) =>
            {
                self.method_order(GameCommand::FixMethod {
                    tag,
                    region: None,
                    kind,
                    method,
                    public: false,
                })
            }
            GameCommand::SetMethod { tag, kind, method }
                if self.works.as_ref().is_some_and(|w| w.public(kind)) =>
            {
                Some(GameCommand::FixMethod {
                    tag,
                    region: None,
                    kind,
                    method,
                    public: true,
                })
            }
            GameCommand::FixMethod {
                tag,
                region,
                kind,
                method,
                ..
            } => {
                let w = self.works.as_ref()?;
                let b = w.cat.buildings.get(usize::from(kind))?;
                let public = b.public || w.owns(self.sim.world(), &tag, region, kind);
                (method.is_none_or(|m| usize::from(m) < b.methods.len())).then_some(
                    GameCommand::FixMethod {
                        tag,
                        region,
                        kind,
                        method,
                        public,
                    },
                )
            }
            command => Some(command),
        }
    }

    /// The day an order given now counts from; `None` when it counts at once. The one place that
    /// knows it: a screen that offers the order says this day.
    pub fn counts_from(&self, command: &GameCommand) -> Option<Date> {
        let read;
        let command = match command {
            GameCommand::SetMethod { .. } | GameCommand::FixMethod { .. } => {
                read = self.method_order(command.clone())?;
                &read
            }
            _ => command,
        };
        crate::order_dates::counts_from(self.world(), self.clock().date, self.waits, command)
    }

    /// Queues `command` for the start of `day`, in the place of the same choice made before.
    fn queue_for(&mut self, issuer: Issuer, day: Date, command: GameCommand) {
        let before: Vec<u64> = (self.sim.pending().iter())
            .filter(|p| p.issuer == issuer && p.tick > self.sim.clock().tick)
            .filter(|p| crate::order_dates::replaces(&command, &p.command))
            .map(|p| p.seq)
            .collect();
        for seq in before {
            self.sim.cancel(issuer, seq);
        }
        let now = self.sim.clock();
        let days = (day.to_days() - now.date.to_days()).max(0) as u64;
        self.sim.submit_at(issuer, now.tick + days, command);
    }

    /// The orders of the local player that wait for their day, the first to count first.
    pub fn waiting(&self) -> Vec<crate::order_dates::Dated> {
        let now = self.sim.clock();
        (self.sim.pending().iter())
            .filter(|p| p.issuer == PLAYER && p.tick > now.tick)
            .map(|p| crate::order_dates::Dated {
                seq: p.seq,
                from: Date::from_days(now.date.to_days() + (p.tick - now.tick) as i64),
                command: p.command.clone(),
            })
            .collect()
    }

    /// Takes back an order of [`Session::waiting`]. `false` when its day has come.
    pub fn undo(&mut self, seq: u64) -> bool {
        let waits = self.waiting().iter().any(|d| d.seq == seq);
        waits && self.sim.cancel(PLAYER, seq).is_some()
    }

    /// The country the local player plays now.
    pub fn player(&self) -> Option<&str> {
        self.player_of(PLAYER)
    }

    /// The country `issuer` plays now; for a save older than the switch, the world's choice.
    pub fn player_of(&self, issuer: Issuer) -> Option<&str> {
        self.players.get(&issuer).map(String::as_str).or_else(|| {
            (issuer == PLAYER)
                .then(|| self.world().player_tag())
                .flatten()
        })
    }

    /// Every command of the campaign: applied before the last load, applied since (those issued
    /// since the last tick among them), and queued for the next tick.
    pub fn history(&self) -> CommandLog<GameCommand> {
        let mut log = CommandLog::new();
        for entry in self
            .earlier
            .iter()
            .chain(self.sim.log().entries())
            .chain(self.sim.pending())
        {
            log.push(entry.clone());
        }
        log
    }

    /// Encodes a save: snapshot of the world now, plus the full command history.
    pub fn save(&self, game_version: &str, label: &str) -> Result<Vec<u8>, SaveError> {
        self.save_file(game_version, label)?.encode()
    }

    /// [`Self::save`] before the container is compressed.
    pub fn save_file(
        &self,
        game_version: &str,
        label: &str,
    ) -> Result<SaveFile<GameCommand>, SaveError> {
        self.copy(game_version, label).save_file()
    }

    /// A whole copy of the campaign as it is now, for another thread to write while this one
    /// goes on. Copying is the only part of a save the simulation waits for.
    pub fn copy(&self, game_version: &str, label: &str) -> CampaignCopy {
        CampaignCopy {
            game_version: game_version.to_owned(),
            label: label.to_owned(),
            seed: self.sim.seed(),
            clock: self.clock(),
            world: self.sim.world().clone(),
            catalog: self.catalog.clone(),
            log: self.history(),
            applied: self.sim.applied_now(),
            next_seq: self.sim.next_seq(),
        }
    }

    /// The changes of the types ([`crate::save_format::CHANGES`]) that the save this session was
    /// loaded from went through. With none, it goes on exactly where the campaign stopped.
    pub fn adapted(&self) -> &Differences {
        &self.adapted
    }

    /// Restores a campaign and checks the snapshot against its recorded hash.
    pub fn load(bytes: &[u8], threads: usize, rules: Option<Rules>) -> Result<Self, LoadError> {
        Self::load_with_diag(bytes, threads, rules, CapitalDiag::default())
    }

    /// [`Session::load`] with the diagnostics of capital across borders a study asks for.
    pub fn load_with_diag(
        bytes: &[u8],
        threads: usize,
        rules: Option<Rules>,
        diag: CapitalDiag,
    ) -> Result<Self, LoadError> {
        let mut file: SaveFile<GameCommand> =
            SaveFile::decode(bytes, GAME_ID, &crate::save_format::CHANGES)
                .map_err(LoadError::Save)?;
        let crate::save_format::Decoded {
            mut world,
            catalog: saved,
            differences: mut adapted,
        } = crate::save_format::decode(&file.snapshot).map_err(|e| match e {
            crate::save_format::WorldError::Newer { found, supported } => LoadError::Newer {
                found,
                supported,
                written_by: file.header.game_version.clone(),
            },
            crate::save_format::WorldError::Malformed(SaveError::Malformed(why)) => {
                LoadError::Save(SaveError::Malformed(format!(
                    "{why} (written by version {})",
                    file.header.game_version
                )))
            }
            crate::save_format::WorldError::Malformed(e) => LoadError::Save(e),
        })?;
        let actual = hash_of(&world);
        // A field that came or went may count in the hash: the recorded one is of the world with
        // the types of then, and only checks a world that is still the same.
        if adapted.is_exact() && actual != file.header.state_hash {
            return Err(LoadError::HashMismatch {
                recorded: file.header.state_hash,
                actual,
            });
        }
        // The commands are not in the hash; what changed in them counts for the session.
        adapted.merge(std::mem::take(&mut file.differences));
        // The world indexes technologies, goods and buildings by position: fit it to today's
        // catalogues (by key when the save has them) or refuse it here, never in play.
        if let Some(r) = &rules {
            crate::save_format::catalog::fit(&mut world, saved.as_ref(), r)
                .map_err(LoadError::Catalog)?;
        }
        let catalog = rules.as_ref().map(crate::save_format::CatalogKeys::of);
        let works = rules.as_ref().map(WorkRules::of);
        let monuments = rules.as_ref().and_then(|r| r.monuments.clone());
        let fronts = rules.as_ref().and_then(FrontsTransit::of);
        let folders = rules.as_ref().is_some_and(|r| r.switches.folder_delegation);
        let waits = (rules.as_ref()).map_or_else(Default::default, crate::order_dates::Waits::of);
        if let Some(r) = &rules {
            r.mark(&mut world);
            // An order kept by a save the switch is off for buys nothing.
            if r.tech_orders.is_none() {
                for m in &mut world.econ.markets {
                    m.ordered = Fixed::ZERO;
                    m.ordered_line = Fixed::ZERO;
                }
            }
        }
        number_old_cancels(&mut file, &world);
        // The countries annexed before the switch leave the table and the agreements now.
        if (rules.as_ref()).is_some_and(|r| r.switches.gone_countries_leave) {
            crate::extinct::sweep(&mut world, file.header.clock.date);
        }
        let mut sim = Simulation::resume(
            world,
            file.header.seed,
            file.header.clock,
            schedule_with_diag(threads, rules, diag),
        );
        // Commands stamped for ticks not yet run go back into the queue, but for those the
        // snapshot already holds (applied as issued, `Session::submit_as`).
        sim.replay_applied(&file.log, &file.applied);
        sim.number_from(file.next_seq);
        let earlier = file
            .log
            .entries()
            .iter()
            .filter(|e| e.tick < file.header.clock.tick)
            .cloned()
            .collect();
        let mut players = std::collections::BTreeMap::new();
        for e in file.log.entries() {
            if let GameCommand::ChoosePlayer { tag } | GameCommand::SwitchCountry { tag } =
                &e.command
            {
                players.insert(e.issuer, tag.clone());
            }
        }
        Ok(Self {
            sim,
            earlier,
            players,
            catalog,
            adapted,
            works,
            monuments,
            fronts,
            folders,
            waits,
            refused: Vec::new(),
        })
    }
}

/// Before version 126 `CancelOrder` named an order by its place in the queue, not by its number.
/// Those still waiting for their tick (more than one issuer, or a save of before
/// [`SaveFile::applied`]) take here the number of the order they would have found: each reads the
/// queue as the commands before it leave it. A place with no order gets a number no order has.
fn number_old_cancels(file: &mut SaveFile<GameCommand>, world: &GameWorld) {
    let version = if file.snapshot.starts_with(&crate::save_format::NAMED_MAGIC) {
        u32::MAX
    } else {
        crate::save_format::split(&file.snapshot).map_or(0, |s| s.version)
    };
    let clock = file.header.clock;
    let waits = |e: &Stamped<GameCommand>| {
        e.tick > clock.tick || (e.tick == clock.tick && !file.applied.contains(&e.seq))
    };
    let cancels = |e: &Stamped<GameCommand>| matches!(e.command, GameCommand::CancelOrder { .. });
    if version >= 126 || !(file.log.entries().iter()).any(|e| waits(e) && cancels(e)) {
        return;
    }
    let mut then = world.clone();
    let mut log = CommandLog::new();
    // The log is in the order the commands are applied.
    for entry in file.log.entries() {
        let mut entry = entry.clone();
        if waits(&entry) {
            if let GameCommand::CancelOrder { tag, order } = &mut entry.command {
                *order = (then.countries.iter())
                    .position(|(_, c)| c.tag == *tag)
                    .and_then(|ci| then.war.countries.get(ci)?.queue.get(*order as usize))
                    .map_or(u32::MAX, |o| o.id);
            }
            let ctx = TickCtx {
                tick: entry.tick,
                date: clock.date,
                seed: file.header.seed,
                stream: entry.seq,
            };
            entry.command.apply(&ctx, &mut then);
        }
        log.push(entry);
    }
    file.log = log;
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::scenario::Status;
    use laplace_schelling::save::encode_snapshot;

    /// A save of version 125 with cancellations still waiting: each names a place in the queue as
    /// the ones before it leave it. It loads with the orders those places held, and the numbers go
    /// on from there without repeating one.
    #[test]
    fn an_old_save_cancels_the_orders_its_places_named() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut data = crate::data::GameData::load(&root).unwrap();
        data.enable_forces();
        let start = Date::new(1925, 1, 1);
        let gbr = |w: &GameWorld| {
            w.countries
                .iter()
                .position(|(_, c)| c.tag == "GBR")
                .unwrap()
        };
        let queue = |s: &Session| -> Vec<(u32, String)> {
            (s.world().war.countries[gbr(s.world())].queue.iter())
                .map(|o| (o.id, o.unit.clone()))
                .collect()
        };
        let order = |unit: &str| GameCommand::OrderForces {
            tag: "GBR".into(),
            unit: unit.into(),
            elements: 2,
            colonial: false,
        };
        let cancel = |place| GameCommand::CancelOrder {
            tag: "GBR".into(),
            order: place,
        };
        let mut s = Session::new(data.new_world(), 1925, start, 1, Some(data.rules()));
        for unit in ["cruiser", "destroyer", "submarine"] {
            s.submit(order(unit));
        }
        let world = s.world();
        // The world as version 125 wrote it: the same but for the war.
        #[derive(Serialize)]
        struct War125<'a>(
            #[serde(serialize_with = "crate::war::state::v124::war")] &'a crate::war::WarState,
        );
        let (now, war) = (
            encode_snapshot(world).unwrap(),
            encode_snapshot(&world.war).unwrap(),
        );
        let mut at = now
            .windows(war.len())
            .enumerate()
            .filter(|(_, w)| *w == war);
        let (from, _) = at.next().expect("the war is in the world");
        assert!(at.next().is_none());
        let mut snapshot = crate::save_format::WORLD_MAGIC.to_vec();
        snapshot.extend(125u32.to_le_bytes());
        snapshot.extend(0u32.to_le_bytes());
        snapshot.extend(&now[..from]);
        snapshot.extend(encode_snapshot(&War125(&world.war)).unwrap());
        snapshot.extend(&now[from + war.len()..]);
        // The clock has not moved: what `applied` lists is in the snapshot, the rest waits.
        let mut log = s.history();
        let applied: Vec<u64> = log.entries().iter().map(|e| e.seq).collect();
        let waiting = [
            // The cruiser, then the submarine, which moved up to the second place.
            cancel(0),
            cancel(1),
            // No order there: nobody leaves.
            cancel(5),
            order("carrier"),
            // The carrier just ordered.
            cancel(1),
            order("cruiser"),
        ];
        let first = applied.iter().max().unwrap() + 1;
        let next_seq = first + waiting.len() as u64;
        for (seq, command) in (first..).zip(waiting) {
            log.push(Stamped {
                tick: s.clock().tick,
                issuer: PLAYER,
                seq,
                command,
            });
        }
        let bytes = SaveFile {
            header: SaveHeader::new(GAME_ID, "old", 1925, s.clock(), s.state_hash()),
            snapshot,
            log,
            applied,
            next_seq,
            differences: Differences::default(),
        }
        .encode_postcard()
        .unwrap();
        let mut back = Session::load(&bytes, 1, Some(data.rules())).unwrap();
        assert_eq!(queue(&back), queue(&s), "nothing applied by the load");
        // Saved again before its tick, in this version: the numbers are not read as places.
        let again = back.save("test", "").unwrap();
        let mut again = Session::load(&again, 1, Some(data.rules())).unwrap();
        for s in [&mut back, &mut again] {
            s.sim.apply_due();
            // 3 was the carrier's.
            assert_eq!(queue(s), [(1, "destroyer".into()), (4, "cruiser".into())]);
        }
        // Loaded once more, the next number is still a new one.
        let bytes = back.save("test", "").unwrap();
        let mut back = Session::load(&bytes, 1, Some(data.rules())).unwrap();
        back.submit(cancel(4));
        back.submit(order("submarine"));
        assert_eq!(
            queue(&back),
            [(1, "destroyer".into()), (5, "submarine".into())]
        );
    }

    fn def(tag: &str, population: u64) -> CountryDef {
        CountryDef {
            tag: tag.into(),
            color: (0, 0, 0),
            status: Status::Sovereign,
            government: "presidential_republic".into(),
            capital_lon_lat: (0.0, 0.0),
            capital_state: None,
            population,
            gdp_per_capita: 1_000,
            source: String::new(),
            literacy: None,
            life_expectancy: None,
            urbanization: None,
            social_source: String::new(),
            colonies: None,
            flag: None,
        }
    }

    fn session(threads: usize) -> Session {
        let defs = [def("BRA", 30_000_000), def("ARG", 10_000_000)];
        let mut s = Session::new(
            GameWorld::from_scenario("1925", &defs),
            42,
            Date::new(1925, 1, 1),
            threads,
            None,
        );
        s.submit(GameCommand::ChoosePlayer { tag: "BRA".into() });
        s
    }

    #[test]
    fn choosing_the_player_and_counting_the_world() {
        let mut s = session(1);
        s.sim.run_until(Date::new(1927, 1, 2));
        assert_eq!(s.world().player_tag(), Some("BRA"));
        assert_eq!(s.world().census.len(), 3);
        assert_eq!(s.world().census[0].population, 40_000_000);
        assert_eq!(s.world().census[0].gdp, 40_000_000_000);
    }

    #[test]
    fn save_load_keeps_the_state_and_the_history() {
        let mut s = session(2);
        s.sim.run_until(Date::new(1926, 6, 1));
        let bytes = s.save("test", "BRA").unwrap();
        let mut loaded = Session::load(&bytes, 1, None).unwrap();
        assert_eq!(loaded.state_hash(), s.state_hash());
        assert_eq!(loaded.clock(), s.clock());
        assert_eq!(loaded.history().len(), 1);
        // Both continue identically.
        s.sim.run_until(Date::new(1930, 1, 2));
        loaded.sim.run_until(Date::new(1930, 1, 2));
        assert_eq!(loaded.state_hash(), s.state_hash());
    }

    /// A command issued before the next tick (the player's choice on the first day, a law
    /// changed while paused) is in the save and applies after the load.
    #[test]
    fn a_save_keeps_the_commands_not_yet_applied() {
        let mut s = session(2);
        let bytes = s.save("test", "first day").unwrap();
        let mut loaded = Session::load(&bytes, 1, None).unwrap();
        assert_eq!(loaded.history().len(), 1);
        s.sim.run_until(Date::new(1925, 3, 1));
        loaded.sim.run_until(Date::new(1925, 3, 1));
        assert_eq!(loaded.world().player_tag(), Some("BRA"));
        assert_eq!(loaded.state_hash(), s.state_hash());
    }

    /// A session where taxes can be set by command (two empty markets).
    fn taxed(threads: usize) -> Session {
        let mut s = session(threads);
        s.sim.run_until(Date::new(1925, 1, 2));
        let mut world = s.world().clone();
        world.econ.markets = vec![crate::econ::Market::empty(0), crate::econ::Market::empty(0)];
        let mut s = Session::new(world, 42, Date::new(1925, 1, 2), threads, None);
        s.submit(GameCommand::ChoosePlayer { tag: "BRA".into() });
        s
    }

    fn rates(r: [u16; 3]) -> GameCommand {
        GameCommand::SetTaxRates {
            tag: "BRA".into(),
            rates: Some(r),
        }
    }

    /// A command holds as it is issued, even paused, and the world after the next tick is the
    /// one it would be had the command waited for the tick.
    #[test]
    fn a_command_holds_at_once_and_the_next_tick_is_the_same() {
        let mut now = taxed(1);
        let mut waits = taxed(1);
        now.submit(rates([30, 80, 900]));
        assert!(
            !now.world().econ.markets[0].budget.tax_auto,
            "at once, paused"
        );
        waits.sim.submit(PLAYER, rates([30, 80, 900]));
        assert!(waits.world().econ.markets[0].budget.tax_auto);
        for s in [&mut now, &mut waits] {
            s.sim.run_until(Date::new(1925, 2, 1));
        }
        assert_eq!(now.state_hash(), waits.state_hash());
        assert_eq!(now.history(), waits.history());
    }

    /// A save made right after a command, with a second command of the same tick issued after
    /// the save: the load holds the first without applying it twice, and both runs agree.
    #[test]
    fn a_save_right_after_a_command_loads_with_it_once() {
        let mut s = taxed(1);
        s.submit(rates([30, 80, 900]));
        let bytes = s.save("test", "after a command").unwrap();
        let mut loaded = Session::load(&bytes, 1, None).unwrap();
        assert_eq!(loaded.state_hash(), s.state_hash());
        assert_eq!(loaded.history(), s.history());
        for x in [&mut s, &mut loaded] {
            x.submit(rates([50, 100, 400]));
            x.sim.run_until(Date::new(1925, 3, 1));
        }
        assert_eq!(loaded.state_hash(), s.state_hash());
        assert_eq!(loaded.history(), s.history());
        assert_eq!(
            loaded.world().econ.markets[0].budget.tax_rates,
            s.world().econ.markets[0].budget.tax_rates
        );
    }

    #[test]
    fn taxes_public_priorities_and_money_by_command() {
        use crate::econ::{Market, public};
        let mut s = session(1);
        s.sim.run_until(Date::new(1925, 1, 2));
        let mut world = s.world().clone();
        world.econ.markets = vec![Market::empty(0), Market::empty(0)];
        let mut s = Session::new(world, 42, Date::new(1925, 1, 2), 1, None);
        s.submit(GameCommand::SetTaxRates {
            tag: "BRA".into(),
            rates: Some([30, 80, 900]),
        });
        s.submit(GameCommand::SetPublicPriority {
            tag: "ARG".into(),
            weights: [0, 9, 99, 1, 4],
        });
        s.submit(GameCommand::SetMigrationLaw {
            tag: "ARG".into(),
            law: crate::econ::migration::MigrationLaw::Restricted,
        });
        s.submit(GameCommand::SetTaxRates {
            tag: "XXX".into(),
            rates: Some([1, 1, 1]),
        });
        s.submit(GameCommand::SetPolicyRate {
            tag: "BRA".into(),
            rate: Some(65_000),
        });
        s.submit(GameCommand::SetCentralBank {
            tag: "ARG".into(),
            bank: crate::econ::money::CentralBank::Autonomous,
        });
        s.sim.run_until(Date::new(1925, 1, 4));
        let bra = &s.world().econ.markets[0].budget;
        assert!(!bra.tax_auto);
        assert_eq!(
            bra.tax_rates,
            [Fixed::from_raw(30), Fixed::from_raw(80), public::MAX_TAX]
        );
        assert_eq!(
            s.world().econ.markets[1].budget.priority,
            [0, 9, public::MAX_PRIORITY, 1, 4]
        );
        assert_eq!(
            s.world().econ.markets[1].laws.migration,
            crate::econ::migration::MigrationLaw::Restricted
        );
        assert_eq!(
            s.world().econ.markets[0].money.rate_command,
            Some(crate::econ::money::MAX_RATE)
        );
        assert_eq!(
            s.world().econ.markets[1].money.bank,
            crate::econ::money::CentralBank::Autonomous
        );
        s.submit(GameCommand::SetTaxRates {
            tag: "BRA".into(),
            rates: None,
        });
        s.sim.run_until(Date::new(1925, 1, 6));
        let bra = &s.world().econ.markets[0].budget;
        assert!(bra.tax_auto);
        assert_eq!(bra.tax_rates, public::historical_rates(1925));
    }

    #[test]
    fn refuses_a_tampered_snapshot() {
        let s = session(1);
        let mut bytes = s.save("test", "").unwrap();
        let n = bytes.len();
        bytes[n / 2] ^= 0xFF;
        assert!(Session::load(&bytes, 1, None).is_err());
    }
}
