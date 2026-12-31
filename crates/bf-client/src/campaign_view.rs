//! The adult literacy campaign as the Agendas show it (`GameCommand::LiteracyCampaign`): what it
//! would teach and cost, or how the one under way goes. The month's figures come from the
//! simulation's own outlook (`demography::education::campaign_outlook`); what is added here is the
//! adults they are a part of and the sum over the campaign's years.

use std::sync::Arc;

use bf_sim::demography::education::{self, CampaignOutlook, EducationRules};
use bf_sim::game::GameWorld;
use laplace_schelling::calendar::Date;
use serde::{Deserialize, Serialize};

/// The Agendas offer a campaign from this share of the adults aged 15 to 49 who cannot read.
/// DESIGN VALUE of the screen, not a rule of the simulation, which takes the command at any
/// share: at a tenth, five years of campaign lift literacy by 2.3 points; at a twentieth, by 1.1.
pub const OFFERED_FROM: f64 = 0.10;

/// Adults aged 15 to 49.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Adults {
    /// Those who read and those who do not.
    pub all: i64,
    pub illiterate: i64,
}

impl Adults {
    /// Share of them who cannot read.
    pub fn cannot_read(self) -> f64 {
        if self.all > 0 {
            self.illiterate as f64 / self.all as f64
        } else {
            0.0
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct CampaignView {
    pub outlook: CampaignOutlook,
    /// Those of the country itself and those of its colonies: a campaign, and its cost, is for
    /// both.
    pub home: Adults,
    pub colonies: Adults,
    /// Years a campaign lasts by the rule.
    pub years: u8,
    /// Share of those who cannot read taught for good each year, 0–1.
    pub yearly: f64,
    /// GDP of the last full year.
    pub gdp: f64,
    /// Literacy of the whole country, colonies too, as `econ.history` records it each year.
    pub literacy: f64,
}

/// The adults of the ages a campaign teaches: the groups `campaign_outlook` counts, 15 to 49.
const TAUGHT: std::ops::RangeInclusive<usize> = education::ADULT..=9;

pub fn read(
    world: &GameWorld,
    rules: &EducationRules,
    price_of_schooling: f64,
    ci: usize,
) -> Option<CampaignView> {
    let outlook = education::campaign_outlook(world, rules, price_of_schooling, ci)?;
    let (mut home, mut colonies) = (Adults::default(), Adults::default());
    let (mut people, mut literate) = (0i64, 0.0);
    let schools = world.education.regions.iter();
    let regions = world.econ.regions.iter().zip(&world.demography.ages);
    for ((r, ages), s) in regions.zip(schools) {
        if usize::from(r.market) != ci {
            continue;
        }
        let part = if r.colony { &mut colonies } else { &mut home };
        part.all += ages[TAUGHT].iter().map(|n| (*n).max(0)).sum::<i64>();
        let by_age = &s.people(ages)[TAUGHT];
        part.illiterate += by_age.iter().map(|row| row[0]).sum::<i64>();
        let n = r.population();
        people += n;
        literate += r.literacy.to_f64_lossy() * n as f64;
    }
    Some(CampaignView {
        outlook,
        home,
        colonies,
        years: rules.campaign.years.min(200) as u8,
        yearly: f64::from(rules.campaign.reach * rules.campaign.durable),
        gdp: world.econ.markets.get(ci)?.gdp_last_year.to_f64_lossy(),
        literacy: if people > 0 {
            literate / people as f64
        } else {
            0.0
        },
    })
}

impl CampaignView {
    pub fn running(&self) -> bool {
        self.outlook.years_left > 0
    }

    /// The country's and the colonies' together, whom the campaign is for.
    pub fn all(&self) -> Adults {
        Adults {
            all: self.home.all + self.colonies.all,
            illiterate: self.outlook.illiterate,
        }
    }

    /// Share of the adults aged 15 to 49 who cannot read, the colonies too.
    pub fn cannot_read(&self) -> f64 {
        self.all().cannot_read()
    }

    /// Whether the Agendas list it: always under way, else where enough adults cannot read.
    pub fn listed(&self) -> bool {
        self.running() || self.cannot_read() >= OFFERED_FROM
    }

    /// The year under way, from 1.
    pub fn year(&self) -> u8 {
        (self.years + 1)
            .saturating_sub(self.outlook.years_left)
            .max(1)
    }

    /// Whether a school year has passed since it began: before the first January there is nothing
    /// to say of who learned.
    pub fn taught(&self) -> bool {
        self.running() && self.outlook.years_left < self.years
    }

    /// What the campaign's years add up to, in years like the first: each year finds fewer who
    /// cannot read, so five years are worth 4.5.
    fn worth(&self) -> f64 {
        (0..i32::from(self.years))
            .map(|k| (1.0 - self.yearly).powi(k))
            .sum()
    }

    /// About how many a whole campaign teaches for good.
    pub fn readers(&self) -> f64 {
        self.outlook.readers_per_year as f64 * self.worth()
    }

    /// About what a whole campaign costs.
    pub fn cost(&self) -> f64 {
        self.outlook.cost_per_year * self.worth()
    }
}

/// A campaign that ran its years: told in the month it ended.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ended {
    pub month: (i32, u8),
    /// Adults the last school year taught.
    pub taught: i64,
    /// The year it began, the literacy that year closed with, and today's.
    pub since: i32,
    pub before: Option<f64>,
    pub now: f64,
}

/// The player's campaign as this session saw it, read again when the month changes or a command
/// starts or stops one. The simulation keeps nothing of a campaign that ended: only who watched
/// it end knows, and a save opened later does not.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct CampaignTrack {
    player: Option<String>,
    month: (i32, u8),
    /// What `EducationState::campaigns` holds for the player.
    mark: u8,
    /// The same at the last reading outside January, when the school year counts a year down.
    before_january: u8,
    /// Read again from the world when missing.
    #[serde(skip)]
    pub view: Option<Arc<CampaignView>>,
    #[serde(default, with = "crate::watched::shared_option")]
    pub ended: Option<Arc<Ended>>,
}

impl CampaignTrack {
    /// `rules` and the base price of schooling; `None` without schooling.
    pub fn read(
        world: &GameWorld,
        player: Option<&str>,
        date: Date,
        rules: Option<(&EducationRules, f64)>,
        last: &Self,
    ) -> Self {
        let found = player.and_then(|t| world.countries.iter().position(|(_, c)| c.tag == t));
        let (Some(ci), Some((rules, price))) = (found, rules) else {
            return Self::default();
        };
        let mark = world.education.campaigns.get(ci).copied().unwrap_or(0);
        let month = (date.year, date.month);
        let same = last.player.as_deref() == player;
        if same && last.view.is_some() && (last.month, last.mark) == (month, mark) {
            return last.clone();
        }
        let view = read(world, rules, price, ci).map(Arc::new);
        let ended = if same {
            let taught = view.as_ref().map_or(0, |v| v.outlook.taught_last_year);
            // In its last year before January, gone in January, and the school year still taught:
            // it ran its years. One the player stopped is no news.
            let over = last.mark > 0
                && mark == 0
                && date.month == 1
                && last.before_january == 1
                && taught > 0;
            match &view {
                Some(v) if over => {
                    let since = date.year - i32::from(v.years);
                    let year = |h: &&bf_sim::econ::state::YearRecord| {
                        h.year == since && usize::from(h.market) == ci
                    };
                    Some(Arc::new(Ended {
                        month,
                        taught,
                        since,
                        before: (world.econ.history.iter())
                            .find(year)
                            .map(|h| h.literacy.to_f64_lossy()),
                        now: v.literacy,
                    }))
                }
                _ => last.ended.clone().filter(|e| e.month == month),
            }
        } else {
            None
        };
        Self {
            player: player.map(str::to_owned),
            month,
            mark,
            before_january: match (date.month, same) {
                (1, true) => last.before_january,
                (1, false) => 0,
                _ => mark,
            },
            view,
            ended,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view(illiterate: i64, years_left: u8) -> CampaignView {
        CampaignView {
            outlook: CampaignOutlook {
                years_left,
                illiterate,
                enrolled_per_year: illiterate / 4,
                readers_per_year: illiterate / 20,
                cost_per_year: 100.0,
                ..Default::default()
            },
            home: Adults {
                all: 1_000,
                illiterate,
            },
            colonies: Adults::default(),
            years: 5,
            yearly: 0.05,
            gdp: 0.0,
            literacy: 0.0,
        }
    }

    #[test]
    fn five_years_teach_less_than_five_times_one() {
        let v = view(400, 0);
        // 1 − 0.95⁵ = 22.6 % of those who cannot read.
        assert!((v.readers() - 400.0 * 0.2262).abs() < 0.1);
        assert!((v.cost() - 452.4).abs() < 0.1);
    }

    #[test]
    fn it_is_listed_from_a_tenth_or_under_way() {
        assert!(view(100, 0).listed());
        assert!(!view(99, 0).listed());
        assert!(view(99, 3).listed());
    }

    #[test]
    fn the_years_count_from_one_and_the_first_january_opens_the_second() {
        assert_eq!((view(1, 5).year(), view(1, 5).taught()), (1, false));
        assert_eq!((view(1, 4).year(), view(1, 4).taught()), (2, true));
        assert_eq!((view(1, 1).year(), view(1, 1).taught()), (5, true));
        assert!(!view(1, 0).taught());
    }
}
