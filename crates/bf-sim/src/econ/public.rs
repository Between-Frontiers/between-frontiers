//! The state's budget: taxes by class, payroll, purchases, public services and public works.
//!
//! See `docs/state.pt-BR.md` for the rules and their calibration.

use laplace_schelling::Fixed;
use rayon::prelude::*;

use super::catalogue::Catalogue;
use super::prof::{self, P};
use super::state::{Economy, Market, PUBLIC_CATEGORIES, Project, Region, TAX_CLASSES};
use super::{fill, milli};
use crate::slump::{ACCOUNT_MONTHS, Held, OrderedWork, WorksAccount};

/// Tax class of each profession (`TAX_CLASSES`): 0 lower, 1 middle, 2 upper.
pub const CLASS_OF: [usize; P] = {
    let mut c = [0; P];
    c[prof::SKILLED] = 1;
    c[prof::CLERK] = 1;
    c[prof::ENGINEER] = 1;
    c[prof::PROFESSIONAL] = 1;
    c[prof::CIVIL_SERVANT] = 1;
    c[prof::MANAGER] = 2;
    c[prof::CAPITALIST] = 2;
    c[prof::LANDOWNER] = 2;
    c
};

/// Public investment categories, in the order of `Budget::priority`.
pub const INFRASTRUCTURE: usize = 0;
pub mod admission;
pub const EDUCATION: usize = 1;
pub const HEALTH: usize = 2;
pub const HOUSING: usize = 3;
pub const RESEARCH: usize = 4;
pub const DEFAULT_PRIORITY: [u8; PUBLIC_CATEGORIES] = [3, 2, 2, 3, 2];
/// Highest weight a category takes.
pub const MAX_PRIORITY: u8 = 10;

/// Income tax by class, per mille: what states took in 1925 and in 1975, when the welfare
/// state was built. The rule moves linearly between them and stays after 1975.
const RATES_1925: [i64; TAX_CLASSES] = [50, 90, 150];
const RATES_1975: [i64; TAX_CLASSES] = [120, 220, 350];
/// Highest rate a class pays, by rule or by command.
pub const MAX_TAX: Fixed = milli(600);

pub fn historical_rates(year: i32) -> [Fixed; TAX_CLASSES] {
    let t = i64::from((year - 1925).clamp(0, 50));
    let mut out = [Fixed::ZERO; TAX_CLASSES];
    for c in 0..TAX_CLASSES {
        out[c] = milli(RATES_1925[c] + (RATES_1975[c] - RATES_1925[c]) * t / 50);
    }
    out
}

/// Public pay of a servant, soldier or priest: the average private wage times the profession's
/// wage weight, times this.
pub const PUBLIC_PAY: Fixed = milli(700);
/// The state buys goods (arms, paper, transport) worth this share of its payroll.
pub const GOODS_PER_PAYROLL: Fixed = milli(600);
/// Share of the surplus beyond twice the reserve spent each week.
const SURPLUS_SPENDING: Fixed = milli(100);
/// Weeks of revenue the treasury keeps before it starts public works.
pub const RESERVE_WEEKS: i64 = 13;
/// Revenue smoothing: a thirteenth of the gap each week.
pub const REVENUE_SMOOTHING: i64 = 13;
/// With the treasury in the red, purchases fall by the deficit's size in half-years of
/// revenue, down to this share.
const AUSTERITY_FLOOR: Fixed = milli(250);

/// Pupils a population asks for (school-age share) and hospital care per person per year.
pub const PUPILS_PER_PERSON: Fixed = milli(200);
pub const CARE_PER_PERSON: Fixed = milli(200);

/// Interest takes this share of revenue before purchases are cut, point for point.
const INTEREST_COMFORT: Fixed = milli(100);

/// Share of the planned purchases the state makes, given its balance (cash it could not
/// borrow) and the share of revenue its interest takes.
pub fn austerity(m: &Market) -> Fixed {
    if m.budget.revenue_avg <= Fixed::ZERO {
        return Fixed::ONE;
    }
    let depth = if m.treasury < Fixed::ZERO {
        -m.treasury / (m.budget.revenue_avg * 26)
    } else {
        Fixed::ZERO
    };
    let burden = (super::money::interest_share(m) - INTEREST_COMFORT).max(Fixed::ZERO);
    (Fixed::ONE - depth - burden).max(AUSTERITY_FLOOR)
}

/// Share of its pay and of its part of schools and hospitals the state can meet this week.
/// When cash falls below [`PAY_RESERVE_WEEKS`] of revenue it pays less, a quarter less for each
/// week of revenue short, down to [`PAY_FLOOR`]: servants paid in arrears, fees for what
/// the treasury no longer covers. Steep enough that the cash settles above zero, interest
/// included.
pub fn pay_share(m: &Market) -> Fixed {
    if let Some(pay) = m.budget.class_pay {
        return pay;
    }
    let reserve = m.budget.revenue_avg * PAY_RESERVE_WEEKS;
    if m.treasury >= reserve || m.budget.revenue_avg <= Fixed::ZERO {
        return Fixed::ONE;
    }
    let depth = (reserve - m.treasury) / (m.budget.revenue_avg * 4);
    (Fixed::ONE - depth).max(PAY_FLOOR)
}

/// Least share of its pay a treasury out of cash still meets.
///
/// Stopgap: 10 % lets a state whose servants and soldiers cost more than any tax its law allows
/// (China in 1925: payroll 30 % of GDP, revenue under 7 %) keep its cash above zero. The cause in
/// history was different: a party state lived off its own firms and forced grain purchases.
/// State firms now pay the treasury (`LawEffects::state_ownership`), but nothing yet makes a
/// revolutionary regime nationalize (phase 7, regime agendas); until then this floor holds.
pub const PAY_FLOOR: Fixed = milli(100);
/// Weeks of revenue under which the treasury starts paying in arrears.
pub const PAY_RESERVE_WEEKS: i64 = 8;

/// Money the state means to spend on goods this week. The budget rule: revenue plus the
/// deficit the debt rule allows (`money::deficit_room`), minus payroll, public services,
/// public works and interest; at least a share of its payroll, cut when the treasury could
/// not borrow or interest weighs. On top, a tenth of whatever the treasury holds beyond twice
/// its reserve. Off the result comes the technology it ordered (`tech_orders`), bought apart.
pub fn goods_budget(m: &Market) -> Fixed {
    goods_budget_with(m, &m.levers)
}

/// [`goods_budget`] with the levers `l` in place of the market's: what a government would spend
/// with them (the AI's military budget, `war::budget`, reads it before it fixes them).
pub fn goods_budget_with(m: &Market, l: &super::levers::Levers) -> Fixed {
    let b = &m.budget;
    // The AI and the forces read the same D3 reference as the civilian buyer.
    // Recomputing it from actual works would turn stalled projects into orders.
    if let Some(basket) = b.class_basket {
        return basket.mul_ratio(i64::from(l.purchases.unwrap_or(1000)), 1000);
    }
    // Beyond twice the reserve; spent only while the surplus is for spending (D4).
    let surplus = match l.surplus() {
        super::levers::SurplusUse::Spend => {
            (m.treasury - b.revenue_avg * (2 * l.reserve_weeks())).max(Fixed::ZERO)
        }
        super::levers::SurplusUse::Repay | super::levers::SurplusUse::Keep => Fixed::ZERO,
    };
    let planned = b.revenue_avg + super::money::deficit_room_with(m, l)
        - b.payroll
        - b.services
        - b.works
        - b.interest;
    let rule =
        (b.payroll * GOODS_PER_PAYROLL).max(planned) * austerity(m) + surplus * SURPLUS_SPENDING;
    // The level of purchases the government fixed over the rule's (D3).
    let level = match l.purchases {
        Some(v) => rule.mul_ratio(i64::from(v), 1000),
        None => rule,
    };
    if m.ordered_line == Fixed::ZERO {
        return level;
    }
    // Last, so that neither austerity nor the fixed level scales what the order costs. The
    // payroll's floor holds: what does not fit above it comes out of the cash.
    let floor = b.payroll * GOODS_PER_PAYROLL * austerity(m);
    (level - m.ordered_line).max(floor.min(level))
}

/// For the screen, before the first week closes: the week's accounts as the budget's rule would
/// make them today, from the revenue, the pay and the public services the seed already counted
/// (`setup::build`) and the interest of the debt in private hands. `None` once a week has closed.
/// The test is empty accounts, not the date: a country born in the middle of the game gets them
/// too, if it has a smoothed revenue, until its own first week closes.
/// Nothing in the simulation reads it, so it changes no result: the accounts in `m.budget` stay
/// empty until the first week writes them. It is the rule's number, not a real year's.
pub fn opening_accounts(m: &Market) -> Option<super::state::Budget> {
    let b = &m.budget;
    if b.revenue != Fixed::ZERO || b.goods != Fixed::ZERO || b.revenue_avg <= Fixed::ZERO {
        return None;
    }
    let mut shown = m.clone();
    shown.budget.revenue = b.revenue_avg;
    shown.budget.interest = super::money::weekly(m.money.debt_home, m.money.cost_local);
    shown.budget.debt = m.money.total_debt();
    // The week's purchases count the ordered technology's, which the rule buys apart.
    shown.budget.goods = goods_budget(&shown) + m.ordered;
    Some(shown.budget)
}

/// Weight per mille of the military goods in the state's basket: the rule's military share of
/// the goods budget (`data/economy/purchases.ron`).
pub fn military_weight(cat: &Catalogue) -> i64 {
    cat.state_basket
        .iter()
        .filter(|(g, _)| cat.military.get(*g as usize).copied().unwrap_or(false))
        .map(|(_, w)| *w)
        .sum()
}

/// The military share of the goods budget, per mille: the one the government fixed (D3), or the
/// rule's basket weight.
pub fn military_share(m: &Market, cat: &Catalogue) -> i64 {
    m.levers
        .military
        .map_or_else(|| military_weight(cat), i64::from)
}

/// The week's military ceiling: the goods budget times the military share (D3). What the forces
/// read (`docs/war.pt-BR.md`, "Forças em paz"); the civilian basket takes the rest.
pub fn military_room(m: &Market, cat: &Catalogue) -> Fixed {
    let mut levers = m.levers;
    if m.budget.class_pay.is_some() {
        // D3 increases are conditional on spare credit at appropriation time.
        // They cannot create a prior military commitment on the order book.
        levers.purchases = levers.purchases.map(|level| level.min(1000));
    }
    goods_budget_with(m, &levers)
        .max(Fixed::ZERO)
        .mul_ratio(military_share(m, cat), 1000)
}

/// The state basket's weights, per million, with the military share the government fixed (D3):
/// the civilian goods share `1000 − share` by their weights, the military goods `share`. `None`
/// on the rule, where the basket's own weights (per mille) hold.
pub fn fixed_basket(cat: &Catalogue, m: &Market) -> Option<Vec<(u16, i64)>> {
    fixed_basket_with(cat, m, None)
}

/// [`fixed_basket`]; with the peace dividend (`reference`: the military room's average of about a
/// year, DP1), the civilian goods do not take the week's dividend ([`peace_dividend`]): it goes
/// to the works and the taxes.
pub fn fixed_basket_with(
    cat: &Catalogue,
    m: &Market,
    reference: Option<Fixed>,
) -> Option<Vec<(u16, i64)>> {
    let share = i64::from(m.levers.military?);
    let budget = goods_budget(m);
    let freed = match reference {
        Some(r) if budget > Fixed::ZERO => {
            (peace_dividend(m, cat, r) * 1000 / budget).to_int_floor()
        }
        _ => 0,
    };
    let civil_part = (1000 - share - freed).max(0);
    let military = |g: u16| cat.military.get(g as usize).copied().unwrap_or(false);
    let (mut civil, mut armed) = (0i64, 0i64);
    for &(g, w) in &cat.state_basket {
        if military(g) {
            armed += w;
        } else {
            civil += w;
        }
    }
    Some(
        cat.state_basket
            .iter()
            .map(|&(g, w)| {
                let (part, total) = if military(g) {
                    (share, armed)
                } else {
                    (civil_part, civil)
                };
                (
                    g,
                    if total > 0 {
                        w * part * 1000 / total
                    } else {
                        0
                    },
                )
            })
            .collect(),
    )
}

/// The peace dividend (the owner's DP1, switch `peace_dividend`; `data/economy/dividend.ron`):
/// the fall of the military spending against the year before follows the government's agenda,
/// to the works and to lower taxes, and not to the basket of goods.
#[derive(Clone, Debug, serde::Deserialize)]
pub struct DividendRule {
    /// Per mille of the dividend for the public works (the rest lowers taxes), under an
    /// ownership law with no state ownership (`laissez_faire`) and under the others.
    pub works_market: i64,
    pub works_state: i64,
}

impl DividendRule {
    /// The works' share of the dividend, per mille, by the ownership law in force.
    pub fn works_share(&self, m: &Market) -> i64 {
        if m.laws.effects[0].state_ownership > Fixed::ZERO {
            self.works_state
        } else {
            self.works_market
        }
    }
}

/// The week's peace dividend: how far the week's military room fell under `reference`, its
/// average of about a year (`GameWorld::dividend`). Zero on the rule's military share, and with
/// the room rising.
pub fn peace_dividend(m: &Market, cat: &Catalogue, reference: Fixed) -> Fixed {
    if m.levers.military.is_none() {
        return Fixed::ZERO;
    }
    (reference - military_room(m, cat)).max(Fixed::ZERO)
}

/// Moves the dividend's reference a 52nd of the way to the week's military room (the first
/// week, all the way).
pub fn follow_military(m: &Market, cat: &Catalogue, reference: &mut Fixed) {
    let room = military_room(m, cat);
    if *reference == Fixed::ZERO {
        *reference = room;
    } else {
        *reference += (room - *reference).mul_ratio(1, 52);
    }
}

/// The tax rates for the year lowered by the taxes' part of the dividend: the cut is that part
/// over the revenue, so the taxes give up at most what the fall of the military spending pays.
pub fn dividend_taxes(m: &mut Market, cat: &Catalogue, rule: &DividendRule, reference: Fixed) {
    let revenue = m.budget.revenue_avg;
    if revenue <= Fixed::ZERO {
        return;
    }
    let taxes = peace_dividend(m, cat, reference).mul_ratio(1000 - rule.works_share(m), 1000);
    // Rounded down twice, so the revenue given up never passes the taxes' part.
    let cut = (i128::from(taxes.raw()) * 1000 / i128::from(revenue.raw())).min(1000);
    if cut <= 0 {
        return;
    }
    for r in &mut m.budget.tax_rates {
        let give = (i128::from(r.raw()) * cut / 1000) as i64;
        *r -= Fixed::from_raw(give);
    }
}

/// A month of the works' part of the dividend, for the public works' budget.
pub fn dividend_works(m: &Market, cat: &Catalogue, rule: &DividendRule, reference: Fixed) -> Fixed {
    peace_dividend(m, cat, reference)
        .mul_ratio(rule.works_share(m), 1000)
        .mul_ratio(52, 12)
}

/// Building indices the state works with.
pub struct PublicKinds {
    pub school: Option<usize>,
    /// Primary, secondary and higher education buildings.
    pub schools: [Option<usize>; 3],
    pub hospital: Option<usize>,
    pub housing: Option<usize>,
    pub laboratory: Option<usize>,
    /// Infrastructure the state builds when its output is scarce.
    pub infrastructure: Vec<usize>,
    pub construction: Option<u16>,
}

impl PublicKinds {
    pub fn new(cat: &Catalogue) -> Self {
        Self {
            school: cat.building("school"),
            schools: [
                cat.building("school"),
                cat.building("secondary_school"),
                cat.building("university"),
            ],
            hospital: cat.building("hospital"),
            housing: cat.building("urban_housing"),
            laboratory: cat.building("laboratory"),
            infrastructure: ["railway", "road_transport", "power_plant"]
                .iter()
                .filter_map(|k| cat.building(k))
                .collect(),
            construction: cat.construction,
        }
    }
}

impl PublicKinds {
    /// Every building the state builds, with its category (`INFRASTRUCTURE`…`RESEARCH`), each once.
    pub fn all(&self) -> Vec<(usize, usize)> {
        let mut out: Vec<(usize, usize)> = Vec::new();
        let mut add = |k: Option<usize>, c: usize| {
            if let Some(k) = k
                && !out.iter().any(|x| x.0 == k)
            {
                out.push((k, c));
            }
        };
        for &k in &self.infrastructure {
            add(Some(k), INFRASTRUCTURE);
        }
        add(self.school, EDUCATION);
        for k in self.schools {
            add(k, EDUCATION);
        }
        add(self.hospital, HEALTH);
        add(self.housing, HOUSING);
        add(self.laboratory, RESEARCH);
        out
    }

    /// The public category of building `kind`, if the state builds it.
    pub fn category_of(&self, kind: usize) -> Option<usize> {
        self.all().into_iter().find(|x| x.0 == kind).map(|x| x.1)
    }
}

/// The public works the government of market `mi` may start in region `ri` (D8, `AddWork`): each
/// building the state builds that research allows here, at its newest allowed method, with what
/// one level costs in construction points (the rule of the works, `level_points`). The same list
/// the screen offers and the tick checks a request against.
pub fn buildable_in(
    cat: &Catalogue,
    econ: &Economy,
    unlocks: &super::Unlocks<'_>,
    mi: usize,
    ri: usize,
) -> Vec<(usize, u8, Fixed)> {
    let kinds = PublicKinds::new(cat);
    let Some(cg) = kinds.construction else {
        return Vec::new();
    };
    let Some(r) = econ.regions.get(ri) else {
        return Vec::new();
    };
    if usize::from(r.market) != mi {
        return Vec::new();
    }
    let m = &econ.markets[mi];
    let mut out = Vec::new();
    for (kind, _) in kinds.all() {
        let b = &cat.buildings[kind];
        let Some(method) = (0..b.methods.len())
            .rev()
            .find(|&me| unlocks.method(cat, mi, kind, me))
        else {
            continue;
        };
        if level_output(cat, r, kind, method) <= Fixed::ZERO {
            continue;
        }
        let points = level_points(cat, kind, method, cg, super::plant_tfp(r, m, b));
        if points > Fixed::ZERO {
            out.push((kind, method as u8, points));
        }
    }
    out
}

/// Levels of building `kind` the deposits (a mine, a well), the open land (a farm) or the coast
/// (a port, `Catalogue::lacks_coast`) of `r` allow by `year`; `i64::MAX` for a building that
/// needs none of them.
pub fn level_ceiling(cat: &Catalogue, kind: usize, r: &Region, year: i32) -> i64 {
    let b = &cat.buildings[kind];
    if cat.lacks_coast(kind, r.state) {
        0
    } else if let Some(res) = b.resource {
        r.deposits
            .iter()
            .filter(|d| d.0 == res && d.1 <= year)
            .map(|d| d.2)
            .sum::<i64>()
    } else if let Some(farm) = b.farm {
        r.land
            .iter()
            .filter(|l| l.0 == farm)
            .map(|l| l.1)
            .sum::<i64>()
    } else {
        i64::MAX
    }
}

/// A level of `kind` (not a public service: a plant the state builds itself, the enrichment of
/// a nuclear programme) in region `ri` of market `mi`: its newest method known there and its
/// cost in points; `None` when no method is known or the region is not the market's.
pub fn state_plant_in(
    cat: &Catalogue,
    econ: &Economy,
    unlocks: &super::Unlocks<'_>,
    mi: usize,
    ri: usize,
    kind: usize,
) -> Option<(usize, u8, Fixed)> {
    let cg = PublicKinds::new(cat).construction?;
    let r = econ.regions.get(ri)?;
    if usize::from(r.market) != mi {
        return None;
    }
    let b = cat.buildings.get(kind)?;
    let method = (0..b.methods.len())
        .rev()
        .find(|&me| unlocks.method(cat, mi, kind, me))?;
    let points = level_points(
        cat,
        kind,
        method,
        cg,
        super::plant_tfp(r, &econ.markets[mi], b),
    );
    (points > Fixed::ZERO).then_some((kind, method as u8, points))
}

/// Units a level of `kind` makes in a year here, at full staff (first output).
pub fn level_output(cat: &Catalogue, r: &Region, kind: usize, method: usize) -> Fixed {
    let b = &cat.buildings[kind];
    b.methods[method]
        .outputs
        .first()
        .map_or(Fixed::ZERO, |(_, q)| *q * r.tfp_for(b) * 52)
}

/// What the plants of `kind` here make in a year, as they are staffed.
pub fn yearly_output(cat: &Catalogue, r: &Region, kind: usize) -> Fixed {
    r.plants
        .iter()
        .filter(|p| p.kind as usize == kind)
        .map(|p| level_output(cat, r, kind, p.method as usize) * p.levels * p.staffing)
        .sum()
}

/// Share of the region's need a public service meets, 0–1.
pub fn coverage(cat: &Catalogue, r: &Region, kind: Option<usize>, per_person: Fixed) -> Fixed {
    let Some(kind) = kind else {
        return Fixed::ZERO;
    };
    fill(
        yearly_output(cat, r, kind),
        per_person * r.population().max(1),
    )
}

/// Construction points a level of `kind` built with `method` costs, in points at the base price of
/// construction: a level of the building's first method (`monthly::level_capital`), times the
/// method's share where the building declares capital by method (`Method::capital`) and the works
/// follow it (`Catalogue::works_by_method`).
pub fn level_points(
    cat: &Catalogue,
    kind: usize,
    method: usize,
    construction: u16,
    tfp: Fixed,
) -> Fixed {
    let first = super::monthly::level_capital(cat, kind, 0, tfp);
    let level = match cat.buildings[kind].methods[method].capital {
        Some(share) if cat.works_by_method => first * share,
        _ => first,
    };
    level / cat.goods[construction as usize].base_price
}

/// Most public works a country starts in a month.
pub const MAX_PUBLIC_BUILDS: usize = 200;
/// `game::Switches::schools_on_account`: months of the education share a school may cost and still
/// start (design value). The state pays the works as they advance, and what is left to pay holds
/// back the education share of the next months, not the other categories'.
pub const SCHOOL_MONTHS: i64 = 24;
/// Infrastructure is built when its output trades this far above its base price.
pub const SCARCE_PRICE: Fixed = milli(1100);

/// What the treasury of market `mi` may put this week or month (`weeks`) into new machines for the
/// state's levels (`Switches::state_levels_obey`): the rule of its works, the cash above the reserve
/// and the works already promised, and what it may borrow for works in that time.
pub fn machines_cash(
    cat: &Catalogue,
    world: &crate::game::GameWorld,
    mi: usize,
    loop_fix: bool,
    weeks: Fixed,
) -> Fixed {
    let m = &world.econ.markets[mi];
    let promised = cat.construction.map_or(Fixed::ZERO, |cg| {
        let price = if loop_fix {
            cat.goods[usize::from(cg)].base_price
        } else {
            m.price[usize::from(cg)]
        };
        let works: Fixed = m.queue.iter().filter(|p| p.public).map(|p| p.left).sum();
        works * price + world.power_lines.promised(&world.econ, mi, true) * m.price[usize::from(cg)]
    });
    let reserve = m.budget.revenue_avg * m.levers.reserve_weeks();
    let borrow = super::money::borrowing_room(m).mul_div(weeks * 12, Fixed::from_int(52));
    (m.treasury - reserve - promised + borrow).max(Fixed::ZERO)
}

/// Public works each country starts this month, from the treasury above its reserve.
/// `wage_floor`: the floor of a small market's wage (`game::Switches::small_market_wage_floor`).
/// `on_account`: a school the month's share cannot pay whole starts on the next months' shares
/// (`game::Switches::schools_on_account`).
#[allow(clippy::too_many_arguments)]
pub fn public_works(
    cat: &Catalogue,
    econ: &Economy,
    unlocks: &super::Unlocks<'_>,
    schools: Option<&[[i64; 3]]>,
    wage_floor: bool,
    stopped: Option<&[bool]>,
    loop_fix: bool,
    dividend: Option<(&DividendRule, &[Fixed])>,
    on_account: bool,
    orders: Option<(&crate::slump::OrdersState, &super::gold::GoldState)>,
    budgets: &[super::budget::BudgetAccount],
) -> (Vec<Project>, Vec<AccountStep>) {
    let kinds = PublicKinds::new(cat);
    let Some(cg) = kinds.construction else {
        return (Vec::new(), Vec::new());
    };
    let mut by_market: Vec<Vec<usize>> = vec![Vec::new(); econ.markets.len()];
    for (ri, r) in econ.regions.iter().enumerate() {
        // The state does not build where it does not hold the land (`occupied_works`).
        if stopped.is_some_and(|s| s[ri]) {
            continue;
        }
        by_market[r.market as usize].push(ri);
    }
    let wages = super::monthly::market_wages(econ, wage_floor);
    let lists: Vec<(Vec<Project>, Option<AccountStep>)> = econ
        .markets
        .par_iter()
        .enumerate()
        .map(|(mi, m)| {
            market_works(
                cat,
                econ,
                &kinds,
                cg,
                mi,
                m,
                &by_market[mi],
                unlocks,
                schools,
                wages[mi],
                loop_fix,
                dividend.map(|(rule, refs)| (rule, refs.get(mi).copied().unwrap_or(Fixed::ZERO))),
                on_account,
                orders.and_then(|(o, g)| Some((o.countries.get(mi)?, g.short(mi)))),
                budgets.get(mi),
            )
        })
        .collect();
    let (mut works, mut accounts) = (Vec::new(), Vec::new());
    for (list, account) in lists {
        works.extend(list);
        accounts.extend(account);
    }
    (works, accounts)
}

/// The month's step of the works ordered against a crisis: the market, its account after it, and
/// what those works were paid since the last.
pub type AccountStep = (usize, WorksAccount, Fixed);

/// The works of `queue` that the order began (`WorksAccount::works`), as they are now, and which
/// of the queue they are. What is gone from it was finished, unless its land changed hands.
pub(super) struct OwnWorks {
    pub(super) in_queue: Vec<bool>,
    works: Vec<OrderedWork>,
    /// Points the building trade delivered them since they were last read.
    delivered: Fixed,
}

pub(super) fn own_works(
    econ: &Economy,
    mi: usize,
    queue: &[Project],
    account: &WorksAccount,
) -> OwnWorks {
    let mut own = OwnWorks {
        in_queue: vec![false; queue.len()],
        works: Vec::new(),
        delivered: Fixed::ZERO,
    };
    for w in &account.works {
        let at = (0..queue.len()).find(|&i| {
            let p = &queue[i];
            !own.in_queue[i]
                && p.public
                && (p.region, p.kind, p.method, p.points) == (w.region, w.kind, w.method, w.points)
                && p.left <= w.left
        });
        if let Some(i) = at {
            own.in_queue[i] = true;
            own.delivered += w.left - queue[i].left;
            own.works.push(OrderedWork {
                left: queue[i].left,
                ..*w
            });
        } else if usize::from(econ.regions[w.region as usize].market) == mi {
            // A month has five weeks at most, each with a part of the points.
            let most = w.points.mul_ratio(5, super::construction::MIN_WEEKS);
            own.delivered += w.left.min(most);
        }
    }
    own
}

/// The candidate with the highest score, ties by region then kind: thread-independent.
fn best_of(list: &[Candidate]) -> Option<usize> {
    (0..list.len()).max_by(|&a, &b| {
        list[a]
            .0
            .cmp(&list[b].0)
            .then(list[b].1.cmp(&list[a].1))
            .then(list[b].2.cmp(&list[a].2))
    })
}

/// A public work worth doing: score, region, kind, method, need one level meets.
type Candidate = (Fixed, usize, usize, u8, Fixed);

#[allow(clippy::too_many_arguments)]
fn market_works(
    cat: &Catalogue,
    econ: &Economy,
    kinds: &PublicKinds,
    cg: u16,
    mi: usize,
    m: &Market,
    regions: &[usize],
    unlocks: &super::Unlocks<'_>,
    schools: Option<&[[i64; 3]]>,
    wage: Fixed,
    loop_fix: bool,
    dividend: Option<(&DividendRule, Fixed)>,
    on_account: bool,
    order: Option<(&crate::slump::Response, bool)>,
    account: Option<&super::budget::BudgetAccount>,
) -> (Vec<Project>, Option<AccountStep>) {
    let price = m.price[cg as usize];
    // The public works already promised; at the construction's base price with the loop's fix
    // (`Switches::construction_loop_fix`), as the private fund counts its goods.
    let committed_price = if loop_fix {
        cat.goods[cg as usize].base_price
    } else {
        price
    };
    // The works ordered against a crisis are beyond the usual ones: they hold none of these back.
    let own = order.map(|(o, _)| own_works(econ, mi, &m.queue, &o.account));
    let usual = |i: usize| own.as_ref().is_none_or(|o| !o.in_queue[i]);
    let committed: Fixed = (m.queue.iter().enumerate())
        .filter(|(i, p)| p.public && usual(*i))
        .map(|(_, p)| p.left * committed_price)
        .sum();
    let reserve = m.budget.revenue_avg * m.levers.reserve_weeks();
    // Cash above the reserve, plus what the state may borrow for works while debt and rates
    // are low.
    // The works' part of the peace dividend (DP1) is the works' own, above the reserve's rule.
    let dividend = dividend.map_or(Fixed::ZERO, |(d, r)| dividend_works(m, cat, d, r));
    let mut budget = match account {
        // The weekly plan already pays for works under way. Only queued starts
        // compete with this month's candidates for the remaining 26-week envelope.
        Some(a) => {
            a.starts * super::construction::MIN_WEEKS
                - m.queue
                    .iter()
                    .enumerate()
                    .filter(|(i, p)| p.public && p.left == p.points && usual(*i))
                    .map(|(_, p)| p.left * price)
                    .sum::<Fixed>()
        }
        None => m.treasury - reserve - committed + super::money::borrowing_room(m) + dividend,
    };
    let on_account = on_account && account.is_none();
    // What is left to pay of a school on account holds back the education's share alone, by purse
    // (home, colonies): the other categories share the budget as if it were not promised. Such a
    // school goes up alone; where several do, each was paid whole by its month's share, and they
    // are promised like any other work.
    let mut held = [Fixed::ZERO; 2];
    if on_account {
        let mut schools = (m.queue.iter().enumerate())
            .filter(|(i, p)| {
                p.public && usual(*i) && kinds.category_of(p.kind as usize) == Some(EDUCATION)
            })
            .map(|(_, p)| p);
        if let (Some(p), None) = (schools.next(), schools.next()) {
            let colony = econ.regions[p.region as usize].colony;
            held[usize::from(colony)] = p.left * committed_price;
            budget += held[usize::from(colony)];
        }
    }
    if (budget <= Fixed::ZERO && order.is_none()) || regions.is_empty() {
        return (Vec::new(), None);
    }
    // Levels already queued, by region and kind.
    let queued = |ri: usize, kind: usize| -> i64 {
        m.queue
            .iter()
            .filter(|p| p.region as usize == ri && p.kind as usize == kind)
            .count() as i64
    };
    // Candidates per category: (score, region, kind, method, need met by one level).
    let mut cands: [Vec<Candidate>; PUBLIC_CATEGORIES] = std::array::from_fn(|_| Vec::new());
    // Schools by level, with schooling by cohort: the places each level needs to reach its law's
    // target (`demography::education::places_needed`), scored by the money they lack, so that
    // the three levels compete within the category by what they cost.
    if let Some(needs) = schools {
        for (l, kind) in kinds.schools.iter().enumerate() {
            let Some(kind) = *kind else { continue };
            let price = cat.buildings[kind].methods[0]
                .outputs
                .first()
                .map_or(Fixed::ONE, |(g, _)| cat.goods[*g as usize].base_price);
            for &ri in regions {
                let r = &econ.regions[ri];
                let per_level = level_output(cat, r, kind, 0);
                if per_level <= Fixed::ZERO {
                    continue;
                }
                let have = yearly_output(cat, r, kind) + per_level * queued(ri, kind);
                let gap = Fixed::from_int(needs.get(ri).map_or(0, |n| n[l])) - have;
                if gap > Fixed::ZERO {
                    cands[EDUCATION].push((gap * price, ri, kind, 0, per_level));
                }
            }
        }
    }
    for (cat_ix, kind, per_person) in [
        (EDUCATION, kinds.school, PUPILS_PER_PERSON),
        (HEALTH, kinds.hospital, CARE_PER_PERSON),
    ] {
        let Some(kind) = kind else { continue };
        if cat_ix == EDUCATION && schools.is_some() {
            continue;
        }
        for &ri in regions {
            let r = &econ.regions[ri];
            let per_level = level_output(cat, r, kind, 0);
            if per_level <= Fixed::ZERO {
                continue;
            }
            let have = yearly_output(cat, r, kind) + per_level * queued(ri, kind);
            let gap = per_person * r.population() - have;
            if gap > Fixed::ZERO {
                cands[cat_ix].push((gap, ri, kind, 0, per_level));
            }
        }
    }
    if let Some(kind) = kinds.housing {
        for &ri in regions {
            let r = &econ.regions[ri];
            let per_level = super::migration::housing_per_level(cat, r, kind);
            let gap = super::migration::housing_gap(cat, r, kind) - per_level * queued(ri, kind);
            if gap > Fixed::ZERO && per_level > Fixed::ZERO {
                cands[HOUSING].push((gap, ri, kind, 0, per_level));
            }
        }
    }
    let national = unlocks.tech.map_or_else(
        || vec![false; cat.local.len()],
        |(tree, research)| {
            super::local::national(cat, Some(tree), research, econ.markets.len()).swap_remove(mi)
        },
    );
    for &kind in &kinds.infrastructure {
        let b = &cat.buildings[kind];
        let Some((good, _)) = b.methods[0].outputs.first() else {
            continue;
        };
        let g = *good as usize;
        // A good that clears state by state is built where the state lacks it.
        let local = super::local::local_output(cat, kind).filter(|&li| !national[li]);
        if local.is_none() && m.price[g] < cat.goods[g].base_price * SCARCE_PRICE {
            continue;
        }
        let Some(method) = (0..b.methods.len())
            .rev()
            .find(|&mi2| unlocks.method(cat, mi, kind, mi2))
        else {
            continue;
        };
        // Where people are and the building is scarce.
        for &ri in regions {
            let r = &econ.regions[ri];
            let levels = r
                .plants
                .iter()
                .filter(|p| p.kind as usize == kind)
                .map(|p| p.levels)
                .sum::<i64>()
                + queued(ri, kind);
            let score = match local {
                Some(li) => {
                    let Some(l) = r.local.get(li) else { continue };
                    let unmet = l.demand * (Fixed::ONE - l.buy);
                    if unmet <= Fixed::ZERO {
                        continue;
                    }
                    unmet * cat.goods[g].base_price / (queued(ri, kind) + 1)
                }
                None => Fixed::from_int(r.population() / 1000) / (levels + 1),
            };
            cands[INFRASTRUCTURE].push((score, ri, kind, method as u8, Fixed::ZERO));
        }
    }
    let research_levels = research_candidates(
        cat, econ, kinds, mi, regions, unlocks, &queued, &mut cands, wage,
    );
    let weights: Vec<i64> = (0..PUBLIC_CATEGORIES)
        .map(|c| {
            // The school going up keeps its share when no state asks for another.
            let paying = c == EDUCATION && held[0] + held[1] > Fixed::ZERO;
            if cands[c].is_empty() && !paying {
                0
            } else {
                i64::from(m.budget.priority[c])
            }
        })
        .collect();
    let total: i64 = weights.iter().sum();
    if total == 0 && order.is_none() {
        return (Vec::new(), None);
    }
    let level_cap = |c: usize| match c {
        // Infrastructure: a few levels where the score is highest; services: fill the largest
        // gaps first, one level at a time.
        INFRASTRUCTURE => (regions.len() / 4).max(1),
        RESEARCH => research_levels,
        _ => MAX_PUBLIC_BUILDS,
    };
    let spare = order.map(|_| cands.clone());
    let colonial = colonial_purse(econ, m, regions);
    let mut out = Vec::new();
    let probe_date = admission::date(mi);
    for c in 0..PUBLIC_CATEGORIES {
        let mut probe =
            admission::Decision::snapshot(probe_date, c, &cands[c], level_cap(c), cat, m);
        let report = |d: &admission::Decision, allocation, rest, started, all| {
            if probe_date != 0 {
                d.finish(
                    cat,
                    budget,
                    allocation,
                    rest,
                    started,
                    all,
                    weights[c],
                    total,
                    super::money::borrowing_room(m),
                    account.map_or(Fixed::ZERO, |a| a.starts),
                    m.treasury - reserve,
                    dividend,
                );
            }
        };
        if weights[c] == 0 || budget <= Fixed::ZERO {
            report(&probe, Fixed::ZERO, Fixed::ZERO, 0, out.len());
            continue;
        }
        let mut money = budget.mul_ratio(weights[c], total);
        // Public services in the colonies (schools, hospitals: any category whose buildings
        // make a public good) come out of the colony's own revenue, less what the colonial law
        // sends home and what serves the colonizers; the metropole's revenue stays at home
        // (`docs/state.pt-BR.md`, "Orçamento colonial").
        let services = cands[c].iter().any(|x| public_service(cat, x.2));
        let mut colony_money = if services {
            let m_col = money * colonial.share;
            money -= m_col;
            m_col * colonial.natives
        } else {
            Fixed::ZERO
        };
        if c == EDUCATION {
            // A colony's school is held from the metropole's money only without a colonial purse.
            if services {
                money -= held[0];
                colony_money -= held[1];
            } else {
                money -= held[0] + held[1];
            }
        }
        let allocation = money + colony_money;
        let list = &mut cands[c];
        let cap = level_cap(c);
        let mut started = 0;
        while started < cap && out.len() < MAX_PUBLIC_BUILDS {
            let Some(best) = best_of(list) else {
                break;
            };
            let (score, ri, kind, method, per_level) = list[best];
            if score <= Fixed::ZERO {
                break;
            }
            let r = &econ.regions[ri];
            let tfp = super::plant_tfp(r, &econ.markets[r.market as usize], &cat.buildings[kind]);
            let points = level_points(cat, kind, usize::from(method), cg, tfp);
            let cost = points * price;
            let purse = if services && r.colony {
                &mut colony_money
            } else {
                &mut money
            };
            probe.tested += 1;
            if points <= Fixed::ZERO {
                probe.refuse("no_points", kind, cost, *purse);
                break;
            }
            // One school at a time: the next waits until this one is up.
            let school = |k: usize| kinds.category_of(k) == Some(EDUCATION);
            let on_account = on_account
                && c == EDUCATION
                && *purse > Fixed::ZERO
                && cost <= *purse * SCHOOL_MONTHS
                && !out.iter().any(|p: &Project| school(p.kind as usize))
                && !(m.queue.iter().enumerate())
                    .any(|(i, p)| p.public && usual(i) && school(p.kind as usize));
            if cost > *purse && !on_account {
                if probe_date != 0 {
                    if probe.first.is_empty() {
                        for &(value, place, k, me, _) in list.iter() {
                            if !value.is_positive() {
                                continue;
                            }
                            let other = &econ.regions[place];
                            if services && other.colony != r.colony {
                                continue;
                            }
                            let t = super::plant_tfp(
                                other,
                                &econ.markets[other.market as usize],
                                &cat.buildings[k],
                            );
                            let q = level_points(cat, k, usize::from(me), cg, t);
                            probe.other_fits += usize::from(q.is_positive() && q * price <= *purse);
                        }
                    }
                    probe.refuse("area_budget", kind, cost, *purse);
                }
                if !services {
                    break;
                }
                // This purse is spent: its regions wait, the other purse goes on.
                let colony = r.colony;
                for x in list.iter_mut() {
                    if econ.regions[x.1].colony == colony {
                        x.0 = Fixed::ZERO;
                    }
                }
                continue;
            }
            if probe_date != 0 {
                probe.spent += cost.raw();
                probe.exception += usize::from(cost > *purse);
            }
            *purse -= cost;
            out.push(Project {
                region: ri as u32,
                kind: kind as u16,
                method,
                public: true,
                points,
                left: points,
            });
            started += 1;
            if c == INFRASTRUCTURE {
                list.swap_remove(best);
            } else {
                list[best].0 = score - per_level;
            }
        }
        report(&probe, allocation, money + colony_money, started, out.len());
    }
    let step = order.zip(own).zip(spare).map(|(((o, short), own), cands)| {
        let paid = own.delivered * price;
        let left = |c: usize| {
            let begun = |p: &&Project| kinds.category_of(p.kind as usize) == Some(c);
            level_cap(c).saturating_sub(out.iter().filter(begun).count())
        };
        let caps = std::array::from_fn(left);
        let of = OrderMonth {
            cat,
            econ,
            m,
            cg,
            price,
            caps,
            short,
        };
        let (new, account) = of.begin(o, own.works, cands, &out);
        out.extend(new);
        (mi, account, paid)
    });
    (out, step)
}

/// The month of the works ordered against a crisis (switch `crisis_works`).
struct OrderMonth<'a> {
    cat: &'a Catalogue,
    econ: &'a Economy,
    m: &'a Market,
    cg: u16,
    price: Fixed,
    /// Levels each category may still begin this month.
    caps: [usize; PUBLIC_CATEGORIES],
    /// On gold, under the legal cover ([`super::gold::GoldState::short`]).
    short: bool,
}

impl OrderMonth<'_> {
    /// Begins what the leave put by pays whole, and gives the account after it. Each time the
    /// category furthest behind its weight takes its best work, and only one that can build counts:
    /// what a work too dear for the month leaves waits for the next. `usual` are the works the
    /// rule began this month, out of `cands`, which are those before it.
    fn begin(
        &self,
        r: &crate::slump::Response,
        works: Vec<OrderedWork>,
        mut cands: [Vec<Candidate>; PUBLIC_CATEGORIES],
        usual: &[Project],
    ) -> (Vec<Project>, WorksAccount) {
        let mut a = WorksAccount {
            works,
            ..r.account.clone()
        };
        let mut new = Vec::new();
        if r.orders.works == 0 {
            return (new, a);
        }
        // The lenders' brakes hold what was put by too: leave they would not back now is gone.
        let month = super::money::crisis_room(self.m, r.orders.works);
        let most = month * ACCOUNT_MONTHS as i64;
        a.room = (a.room + month).min(most);
        if month <= Fixed::ZERO {
            a.held = Held::Lenders;
            return (new, a);
        }
        // Nor is any kept while the gold is short: else a week at the legal cover would begin at
        // once all that the months under it put by.
        if self.short {
            a.room = Fixed::ZERO;
            a.held = Held::Gold;
            return (new, a);
        }
        let queued: Fixed = a.works.iter().map(|w| w.left * self.price).sum();
        if queued > most {
            a.held = Held::Queue;
            return (new, a);
        }
        for (c, list) in cands.iter_mut().enumerate() {
            // The colonies' services are paid by the colonies (`colonial_purse`), not by this.
            list.retain(|x| !(public_service(self.cat, x.2) && self.econ.regions[x.1].colony));
            for p in usual {
                begin_one(list, c, p.region as usize, usize::from(p.kind));
            }
        }
        let mut caps = self.caps;
        while new.len() + usual.len() < MAX_PUBLIC_BUILDS {
            let next = (0..PUBLIC_CATEGORIES)
                .filter(|&c| self.m.budget.priority[c] > 0 && caps[c] > 0)
                .filter_map(|c| {
                    let x = cands[c][best_of(&cands[c])?];
                    let points = self.points(&x);
                    let cost = points * self.price;
                    // A work dearer than all that may be put by would hold the others for ever.
                    let can = x.0 > Fixed::ZERO && points > Fixed::ZERO && cost <= most;
                    let behind = a.begun[c] / i64::from(self.m.budget.priority[c]);
                    can.then_some((behind, c, x, points, cost))
                })
                .min_by_key(|&(behind, c, ..)| (behind, c));
            let Some((_, c, (_, ri, kind, method, _), points, cost)) = next else {
                a.held = Held::Nothing;
                return (new, a);
            };
            if cost > a.room {
                break;
            }
            a.room -= cost;
            a.begun[c] += cost;
            caps[c] -= 1;
            begin_one(&mut cands[c], c, ri, kind);
            a.works.push(OrderedWork {
                region: ri as u32,
                kind: kind as u16,
                method,
                points,
                left: points,
            });
            new.push(Project {
                region: ri as u32,
                kind: kind as u16,
                method,
                public: true,
                points,
                left: points,
            });
        }
        a.held = Held::Saving;
        (new, a)
    }

    fn points(&self, &(_, ri, kind, method, _): &Candidate) -> Fixed {
        let r = &self.econ.regions[ri];
        let market = &self.econ.markets[r.market as usize];
        let tfp = super::plant_tfp(r, market, &self.cat.buildings[kind]);
        level_points(self.cat, kind, usize::from(method), self.cg, tfp)
    }
}

/// A level of `kind` began in `region`: infrastructure goes to another place, a service has one
/// level less to fill.
fn begin_one(list: &mut Vec<Candidate>, category: usize, region: usize, kind: usize) {
    let Some(i) = list.iter().position(|x| (x.1, x.2) == (region, kind)) else {
        return;
    };
    if category == INFRASTRUCTURE {
        list.swap_remove(i);
    } else {
        let (score, met) = (list[i].0, list[i].4);
        list[i].0 = score - met;
    }
}

/// Whether `kind` is a public service: its first output is a public good (`Catalogue::
/// public_goods`), which the state buys and pays by the laws. Its works in the colonies come out
/// of the colonial purse.
pub fn public_service(cat: &Catalogue, kind: usize) -> bool {
    cat.buildings[kind].methods.first().is_some_and(|m| {
        m.outputs
            .first()
            .is_some_and(|(g, _)| cat.public_goods.contains(g))
    })
}

/// How a country's public works money divides between metropole and colonies.
pub struct ColonialPurse {
    /// Colonies' share of the income tax base (incomes × class rates × collection).
    pub share: Fixed,
    /// Of the colonies' part, the share left for the natives' schools and hospitals: what the
    /// colonial law neither sends home (`colonial_tribute`) nor spends on the colonizers
    /// (`discrimination`).
    pub natives: Fixed,
}

/// The colonial purse of market `m` over its `regions`. Zero share without colonies.
pub fn colonial_purse(econ: &Economy, m: &Market, regions: &[usize]) -> ColonialPurse {
    let (mut all, mut col) = (Fixed::ZERO, Fixed::ZERO);
    for &ri in regions {
        let r = &econ.regions[ri];
        let collection = m.laws.of(r).tax_collection;
        let base: Fixed = r
            .pops
            .iter()
            .enumerate()
            .map(|(p, pop)| pop.income * m.budget.tax_rates[CLASS_OF[p]])
            .sum::<Fixed>()
            * collection;
        all += base;
        if r.colony {
            col += base;
        }
    }
    let share = if all > Fixed::ZERO {
        fill(col, all)
    } else {
        Fixed::ZERO
    };
    let law = &m.laws.effects[1];
    let natives = ((Fixed::ONE - law.colonial_tribute) * (Fixed::ONE - law.discrimination))
        .clamp(Fixed::ZERO, Fixed::ONE);
    ColonialPurse { share, natives }
}

/// Share of its revenue the state wants spent on research at the default priority, before
/// the law's `research_priority` (`docs/research.pt-BR.md`, "Pesquisa que custa").
pub const STATE_RESEARCH_SHARE: Fixed = milli(10);

/// How close a country's industry is to the world's: of the technologies someone makes at
/// scale, the share it makes too. Firms at the frontier must invent; firms far behind copy.
/// One without a technology tree.
pub fn frontier(unlocks: &super::Unlocks<'_>, mi: usize) -> Fixed {
    let Some((_, research)) = unlocks.tech else {
        return Fixed::ONE;
    };
    let Some(mine) = research.stage.get(mi) else {
        return Fixed::ONE;
    };
    let industrial = crate::research::Stage::Industrial;
    let (mut world, mut here) = (0i64, 0i64);
    for (t, firsts) in research.firsts.iter().enumerate() {
        if firsts[industrial as usize] != 0 || mine.get(t).is_some_and(|s| *s >= industrial) {
            world += 1;
            if mine.get(t).is_some_and(|s| *s >= industrial) {
                here += 1;
            }
        }
    }
    if world == 0 {
        Fixed::ONE
    } else {
        Fixed::from_ratio(here, world)
    }
}

/// Research a country wants in a year, in value at base prices: what its firms want (the value
/// each building group adds times the group's research intensity, times how close it is to
/// the frontier) and what its state wants (revenue times `STATE_RESEARCH_SHARE`, times one plus
/// the law's priority, times the player's weight against the default).
pub fn research_target(
    cat: &Catalogue,
    econ: &Economy,
    mi: usize,
    frontier: Fixed,
) -> (Fixed, Fixed) {
    let m = &econ.markets[mi];
    let mut firms = Fixed::ZERO;
    // Colonies do not research: their firms' research and their laboratories are the
    // metropole's business, and the colony gets technique by imitation.
    for r in econ
        .regions
        .iter()
        .filter(|r| r.market as usize == mi && !r.colony)
    {
        for p in &r.plants {
            let b = &cat.buildings[p.kind as usize];
            let Some(&k) = cat.research_intensity.get(usize::from(b.group_ix)) else {
                continue;
            };
            if k <= Fixed::ZERO || p.levels <= 0 {
                continue;
            }
            firms += super::monthly::base_value_added(cat, p.kind as usize, p.method as usize)
                * super::plant_tfp(r, m, b)
                * p.levels
                * p.staffing
                * 52
                * k;
        }
    }
    let firms = firms * frontier;
    let laws = &m.laws.effects[0];
    let weight = Fixed::from_ratio(
        i64::from(m.budget.priority[RESEARCH]),
        i64::from(DEFAULT_PRIORITY[RESEARCH].max(1)),
    );
    let state = m.budget.revenue_avg.max(Fixed::ZERO)
        * 52
        * STATE_RESEARCH_SHARE
        * (Fixed::ONE + laws.research_priority)
        * weight;
    (firms, state)
}

/// What the country paid for research last week: the treasury's part and the firms' (out of
/// the investment pool), as `econ::week` charges them.
pub fn research_spending(cat: &Catalogue, m: &Market) -> (Fixed, Fixed) {
    research_spending_of(m, cat.research)
}

/// [`research_spending`] with the research good's index (`Catalogue::research`).
pub fn research_spending_of(m: &Market, research: Option<u16>) -> (Fixed, Fixed) {
    let Some(g) = research.map(usize::from) else {
        return (Fixed::ZERO, Fixed::ZERO);
    };
    let cost = m.supply[g] * m.sell_ratio[g] * m.price[g];
    let state = cost * m.laws.effects[0].public_share(g) * pay_share(m);
    (state, cost - state)
}

/// Laboratories to start: the levels that close the gap between the research the country wants
/// and what its laboratories make, placed where engineers and professionals live and are not
/// yet at a bench. Returns the most levels to start.
#[allow(clippy::too_many_arguments)]
fn research_candidates(
    cat: &Catalogue,
    econ: &Economy,
    kinds: &PublicKinds,
    mi: usize,
    regions: &[usize],
    unlocks: &super::Unlocks<'_>,
    queued: &dyn Fn(usize, usize) -> i64,
    cands: &mut [Vec<Candidate>; PUBLIC_CATEGORIES],
    wage: Fixed,
) -> usize {
    let (Some(kind), Some(good)) = (kinds.laboratory, cat.research) else {
        return 0;
    };
    let (firms, state) = research_target(cat, econ, mi, frontier(unlocks, mi));
    let _ = good;
    // A researcher costs what the country pays an engineer this month, plus his instruments at
    // today's prices: a rich country pays dear, a poor one cheap (`research_level_cost`).
    let cost = research_level_cost(cat, econ, mi, kind, wage);
    if cost <= Fixed::ZERO {
        return 0;
    }
    let want = (firms + state) / cost;
    let mut have = Fixed::ZERO;
    let bench: i64 = cat.buildings[kind].methods[0].workers;
    for &ri in regions {
        let r = &econ.regions[ri];
        if r.colony {
            continue;
        }
        let levels = r
            .plants
            .iter()
            .filter(|p| p.kind as usize == kind)
            .map(|p| p.levels)
            .sum::<i64>()
            + queued(ri, kind);
        have += Fixed::from_int(levels);
        let free = super::workers(r.pops[prof::ENGINEER].size + r.pops[prof::PROFESSIONAL].size)
            - levels * bench;
        if free > 0 {
            cands[RESEARCH].push((Fixed::from_int(free), ri, kind, 0, Fixed::from_int(bench)));
        }
    }
    let gap = want - have;
    if gap <= Fixed::ZERO {
        return 0;
    }
    (gap.to_int_floor() + 1).clamp(0, MAX_PUBLIC_BUILDS as i64) as usize
}

/// What a level of laboratory costs market `mi` in a year at today's prices: its staff at the
/// country's market wage (weighted by profession, as plants pay) and its instruments at market
/// prices.
pub fn research_level_cost(
    cat: &Catalogue,
    econ: &Economy,
    mi: usize,
    kind: usize,
    wage: Fixed,
) -> Fixed {
    let m = &econ.markets[mi];
    let method = &cat.buildings[kind].methods[0];
    // The instruments, like any plant's inputs, scale with the productivity of the place:
    // the population-weighted mean over the metropole.
    let b = &cat.buildings[kind];
    let (mut weighted, mut people) = (Fixed::ZERO, 0i64);
    for r in econ
        .regions
        .iter()
        .filter(|r| r.market as usize == mi && !r.colony)
    {
        weighted += super::plant_tfp(r, m, b) * r.population();
        people += r.population();
    }
    let tfp = if people > 0 {
        weighted / people
    } else {
        Fixed::ONE
    };
    let instruments: Fixed = method
        .inputs
        .iter()
        .map(|(g, q)| *q * m.price[*g as usize])
        .sum::<Fixed>()
        * tfp;
    (wage * method.job_weight + instruments) * 52
}

/// Bounds of the fiscal correction.
const ADJUST_FLOOR: Fixed = milli(600);
pub const ADJUST_CEILING: Fixed = milli(2200);

/// The tax rule for the coming year: the historical rates times the fiscal correction. It
/// answers to the cost of the debt: a step up when interest takes more than 12 % of revenue,
/// two when it takes more than a quarter or the treasury could not borrow (cash below zero),
/// and a step down with little debt, cheap interest and cash half again above the reserve.
///
/// With `climb_back` (`Switches::taxes_climb_back`, ES1, docs/tax-floor.pt-BR.md) a cut is not for
/// good. The cash is held against the revenue this economy gives at the historical rates, so a cut,
/// which lowers the revenue, does not call for the next one; and once the cash is back at the
/// reserve the correction climbs a step a year to the historical rates.
///
/// With `come_down` (`Switches::taxes_come_down`, docs/tax-floor.pt-BR.md, section 6) a rise is not
/// for good either: above the historical rates, with little debt and cheap interest, cash at the
/// reserve (a week short of it counts) is enough for a step down, which stops at the historical
/// rates. Public works spend what is above the reserve, so the cash hovers at it and seldom reaches
/// the line of the ordinary cut.
pub fn yearly_taxes(m: &mut Market, year: i32, climb_back: bool, come_down: bool) {
    let interest = super::money::interest_share(m);
    let debt_ratio = if m.gdp_last_year > Fixed::ZERO {
        m.budget.debt / m.gdp_last_year
    } else {
        Fixed::ZERO
    };
    let b = &mut m.budget;
    let yearly = b.revenue_avg * 52;
    if yearly > Fixed::ZERO {
        let full = if climb_back && b.adjust < Fixed::ONE {
            yearly / b.adjust.max(ADJUST_FLOOR)
        } else {
            yearly
        };
        let step = if interest > milli(250) || m.treasury < Fixed::ZERO {
            milli(100)
        } else if interest > milli(120) {
            milli(50)
        } else if interest < milli(40)
            && debt_ratio < milli(400)
            && m.treasury > full.mul_ratio(3, 8)
        {
            -milli(50)
        } else if climb_back
            && b.adjust < Fixed::ONE
            && m.treasury <= full.mul_ratio(RESERVE_WEEKS, 52)
        {
            milli(50).min(Fixed::ONE - b.adjust)
        } else if come_down
            && b.adjust > Fixed::ONE
            && interest < milli(40)
            && debt_ratio < milli(400)
            && m.treasury >= full.mul_ratio(RESERVE_WEEKS - 1, 52)
        {
            -milli(50).min(b.adjust - Fixed::ONE)
        } else {
            Fixed::ZERO
        };
        b.adjust = (b.adjust + step).clamp(ADJUST_FLOOR, ADJUST_CEILING);
    }
    if b.tax_auto {
        let base = historical_rates(year);
        for c in 0..TAX_CLASSES {
            b.tax_rates[c] = (base[c] * b.adjust).min(MAX_TAX);
        }
        cap_taxes(m);
    } else {
        lower_to_caps(m);
    }
}

/// The taxes before the year's rule, for the order that holds them during a crisis
/// (`slump::Orders::hold_taxes`).
pub struct TaxesHeld {
    adjust: Fixed,
    rates: [Fixed; TAX_CLASSES],
    indirect: Fixed,
}

impl TaxesHeld {
    pub fn of(m: &Market) -> Self {
        Self {
            adjust: m.budget.adjust,
            rates: m.budget.tax_rates,
            indirect: m.budget.indirect_rate,
        }
    }

    /// Takes back what the rule raised; what it cut stays cut.
    pub fn hold(&self, m: &mut Market) {
        let b = &mut m.budget;
        b.adjust = b.adjust.min(self.adjust);
        for (r, before) in b.tax_rates.iter_mut().zip(self.rates) {
            *r = (*r).min(before);
        }
        b.indirect_rate = b.indirect_rate.min(self.indirect);
    }
}

/// Holds the class rates under the ceilings the taxation law sets.
///
/// What the ceilings cut is not lost: states held to low income taxes lived off duties and
/// excises. The mean cut across the three classes becomes a tax on consumption
/// (`Budget::indirect_rate`), at most [`INDIRECT_CEILING`]; it falls on what the pops buy, so
/// those who save pay less.
pub fn cap_taxes(m: &mut Market) {
    let (rates, indirect) = capped_rates(m.laws.effects[0].tax_caps, m.budget.tax_rates);
    m.budget.tax_rates = rates;
    m.budget.indirect_rate = indirect;
}

/// The laws in force changed, or were read again: rates already under the ceilings stay as they are,
/// with the tax on consumption that took what was cut before; what is cut now is added to it.
/// [`cap_taxes`] is for new rates: on these it would find nothing to cut and end that tax.
pub fn lower_to_caps(m: &mut Market) {
    let before = m.budget.indirect_rate;
    cap_taxes(m);
    let b = &mut m.budget;
    b.indirect_rate = (before + b.indirect_rate).min(INDIRECT_CEILING);
}

/// The class rates `rates` under the ceilings `caps`, and the tax on consumption that takes what
/// they cut ([`cap_taxes`]).
pub fn capped_rates(
    caps: [Fixed; TAX_CLASSES],
    mut rates: [Fixed; TAX_CLASSES],
) -> ([Fixed; TAX_CLASSES], Fixed) {
    let mut cut = Fixed::ZERO;
    for (r, cap) in rates.iter_mut().zip(caps) {
        let capped = (*r).min(cap);
        cut += *r - capped;
        *r = capped;
    }
    (rates, (cut / TAX_CLASSES as i64).min(INDIRECT_CEILING))
}

/// The rates to fix by hand (`GameCommand::SetTaxRates`) for the taxes in force to stay as they
/// are, the one on consumption with them: the class rates alone are what the ceilings `caps` left,
/// and fixing those would end it. What was cut goes over the ceiling of the highest classes that
/// are at theirs, first the highest. With no class at its ceiling (a law that has just raised them)
/// there is nowhere to put it, and the rates come as they are.
pub fn whole_rates(b: &super::state::Budget, caps: [Fixed; TAX_CLASSES]) -> [Fixed; TAX_CLASSES] {
    let mut cut = b.indirect_rate * TAX_CLASSES as i64;
    let mut rates = b.tax_rates;
    for (r, cap) in rates.iter_mut().zip(caps).rev() {
        if *r == cap {
            let over = cut.min(MAX_TAX - *r).max(Fixed::ZERO);
            *r += over;
            cut -= over;
        }
    }
    rates
}

/// Highest tax on consumption: the highest rate the historical rule ever asks of the lower
/// class (1975), which pays mostly through what it buys. Derived from the scenario; tariffs on
/// trade come with borders (phase 4).
pub const INDIRECT_CEILING: Fixed = milli(RATES_1975[0]);

#[cfg(test)]
mod tests {
    use super::*;

    /// Fixing what is in force changes nothing, under every tax law's ceilings and in every year of
    /// the rule; raising one class never lowers what is asked of consumption.
    #[test]
    fn the_whole_rates_give_back_the_taxes_in_force() {
        for caps in [[150, 100, 80], [250, 250, 250], [200, 350, 500]] {
            let caps = caps.map(milli);
            for year in [1925, 1950, 1975] {
                let mut m = Market::empty(0);
                m.laws.effects[0].tax_caps = caps;
                m.budget.tax_rates = historical_rates(year);
                cap_taxes(&mut m);
                let now = (m.budget.tax_rates, m.budget.indirect_rate);
                let whole = whole_rates(&m.budget, caps);
                assert_eq!(capped_rates(caps, whole), now, "{caps:?} {year}");
                for c in 0..TAX_CLASSES {
                    let mut more = whole;
                    more[c] += milli(10);
                    let (rates, indirect) = capped_rates(caps, more);
                    assert!(indirect >= now.1, "{caps:?} {year} {c}");
                    assert!(rates.iter().zip(now.0).all(|(r, was)| *r >= was));
                }
            }
        }
    }

    #[test]
    fn rates_rise_until_1975_and_stay() {
        let r25 = historical_rates(1925);
        let r50 = historical_rates(1950);
        let r75 = historical_rates(1975);
        for c in 0..TAX_CLASSES {
            assert!(r25[c] < r50[c] && r50[c] < r75[c]);
            assert!(r25[c] <= r25[TAX_CLASSES - 1], "the rich pay the most");
        }
        assert_eq!(historical_rates(2025), r75);
        assert_eq!(historical_rates(1900), r25);
    }

    #[test]
    fn the_cost_of_debt_raises_the_rule_and_a_surplus_lowers_it() {
        let mut m = Market::empty(0);
        m.budget.revenue_avg = Fixed::from_int(100);
        m.budget.interest = Fixed::from_int(15);
        yearly_taxes(&mut m, 1950, false, false);
        assert_eq!(m.budget.adjust, milli(1050));
        assert!(m.budget.tax_rates[0] > historical_rates(1950)[0]);
        // Cash it could not borrow counts twice.
        m.budget.interest = Fixed::ZERO;
        m.treasury = Fixed::from_int(-10);
        yearly_taxes(&mut m, 1950, false, false);
        assert_eq!(m.budget.adjust, milli(1150));
        m.treasury = Fixed::from_int(5000);
        yearly_taxes(&mut m, 1950, false, false);
        yearly_taxes(&mut m, 1950, false, false);
        yearly_taxes(&mut m, 1950, false, false);
        assert_eq!(m.budget.adjust, milli(1000));
        // Rates the player set are kept.
        m.budget.tax_auto = false;
        m.budget.tax_rates = [milli(10); TAX_CLASSES];
        yearly_taxes(&mut m, 1960, false, false);
        assert_eq!(m.budget.tax_rates, [milli(10); TAX_CLASSES]);
    }

    /// ES1: a cut stops when the cash no longer covers the historical revenue, and is taken back a
    /// step a year once the cash is at the reserve; without the rule it stays.
    #[test]
    fn a_tax_rise_comes_down() {
        let after = |adjust: Fixed, cash: i64, interest: i64, debt: i64, come_down: bool| {
            let mut m = Market::empty(0);
            m.gdp_last_year = Fixed::from_int(20_000);
            m.budget.revenue_avg = Fixed::from_int(100);
            m.budget.interest = Fixed::from_int(interest);
            m.budget.debt = Fixed::from_int(debt);
            m.budget.adjust = adjust;
            m.treasury = Fixed::from_int(cash);
            yearly_taxes(&mut m, 1960, false, come_down);
            m.budget.adjust
        };
        // Cash at the reserve, 13 weeks of 100: only the switch brings the rise down.
        assert_eq!(after(milli(1300), 1300, 0, 0, false), milli(1300));
        assert_eq!(after(milli(1300), 1300, 0, 0, true), milli(1250));
        // It stops at the historical rates and does nothing below them.
        assert_eq!(after(milli(1020), 1300, 0, 0, true), Fixed::ONE);
        assert_eq!(after(Fixed::ONE, 1300, 0, 0, true), Fixed::ONE);
        assert_eq!(after(milli(800), 1300, 0, 0, true), milli(800));
        assert_eq!(after(milli(1300), 1200, 0, 0, true), milli(1250));
        // Cash more than a week short of the reserve, dear interest or a large debt hold the rise.
        assert_eq!(after(milli(1300), 1199, 0, 0, true), milli(1300));
        assert_eq!(after(milli(1300), 1300, 5, 0, true), milli(1300));
        assert_eq!(after(milli(1300), 1300, 0, 8_000, true), milli(1300));
    }

    #[test]
    fn a_tax_cut_climbs_back() {
        let run = |climb: bool| {
            let mut m = Market::empty(0);
            m.budget.revenue_avg = Fixed::from_int(100);
            m.treasury = Fixed::from_int(2100); // 40 % of a year of revenue
            let mut seen = Vec::new();
            for y in 0..12 {
                yearly_taxes(&mut m, 1980 + y, climb, false);
                // The revenue follows the rates; the cash falls to 24 % of it after four years.
                m.budget.revenue_avg = Fixed::from_int(100) * m.budget.adjust;
                if y == 3 {
                    m.treasury = Fixed::from_int(1250);
                }
                seen.push(m.budget.adjust.raw());
            }
            seen
        };
        assert_eq!(run(false)[..5], [950, 900, 850, 800, 800]);
        assert_eq!(run(false)[11], 800);
        // 2,100 is above 3/8 of the historical 5,200 every year, not only of the shrunken revenue.
        let on = run(true);
        assert_eq!(on[..4], [950, 900, 850, 800]);
        assert_eq!(on[4..9], [850, 900, 950, 1000, 1000]);
        assert_eq!(on[11], 1000, "never above the historical rates");
        // Between the two lines nothing moves.
        let mut m = Market::empty(0);
        m.budget.adjust = milli(800);
        m.budget.revenue_avg = Fixed::from_int(80);
        m.treasury = Fixed::from_int(1800); // 43 % of the revenue, 35 % of the historical one
        yearly_taxes(&mut m, 1990, true, false);
        assert_eq!(m.budget.adjust, milli(800));
        yearly_taxes(&mut m, 1990, false, false);
        assert_eq!(m.budget.adjust, milli(750));
    }

    #[test]
    fn purchases_shrink_in_deficit() {
        let mut m = Market::empty(0);
        m.budget.revenue_avg = Fixed::from_int(100);
        m.budget.payroll = Fixed::from_int(100);
        assert_eq!(goods_budget(&m), Fixed::from_int(60));
        m.treasury = Fixed::from_int(-1300);
        assert_eq!(goods_budget(&m), Fixed::from_int(30));
        m.treasury = Fixed::from_int(-100_000);
        assert_eq!(goods_budget(&m), Fixed::from_int(15));
        // Interest above a tenth of revenue cuts purchases too.
        m.treasury = Fixed::ZERO;
        m.budget.interest = Fixed::from_int(30);
        assert_eq!(goods_budget(&m), Fixed::from_int(48));
    }

    /// The rule as it was before the orders, to the last digit, without one; with one, the line
    /// comes off whole whatever the level the government fixed, down to the payroll's floor.
    #[test]
    fn an_ordered_technology_comes_off_the_purchases_last() {
        let int = Fixed::from_int;
        for cash in [-1300, 0, 777, 9000] {
            for (payroll, interest) in [(0, 0), (37, 3), (100, 30)] {
                for fixed in [None, Some(500), Some(1500)] {
                    let mut m = Market::empty(0);
                    m.budget.revenue_avg = int(100);
                    m.budget.payroll = int(payroll);
                    m.budget.interest = int(interest);
                    m.treasury = int(cash);
                    m.levers.purchases = fixed;
                    let l = &m.levers;
                    let b = &m.budget;
                    let planned = b.revenue_avg + crate::econ::money::deficit_room_with(&m, l)
                        - b.payroll
                        - b.services
                        - b.works
                        - b.interest;
                    let over = (m.treasury - b.revenue_avg * (2 * l.reserve_weeks())).max(int(0));
                    let floor = b.payroll * GOODS_PER_PAYROLL;
                    let old = floor.max(planned) * austerity(&m) + over * SURPLUS_SPENDING;
                    let old = fixed.map_or(old, |v| old.mul_ratio(i64::from(v), 1000));
                    assert_eq!(goods_budget(&m), old);

                    m.ordered = int(4);
                    m.ordered_line = int(5);
                    let least = (floor * austerity(&m)).min(old);
                    assert_eq!(goods_budget(&m), (old - int(5)).max(least));
                }
            }
        }
    }

    #[test]
    fn pay_falls_below_the_reserve_and_stops_at_the_floor() {
        let mut m = Market::empty(0);
        m.budget.revenue_avg = Fixed::from_int(100);
        m.treasury = Fixed::from_int(800);
        assert_eq!(pay_share(&m), Fixed::ONE);
        // Two weeks of revenue short of the reserve: half pay.
        m.treasury = Fixed::from_int(600);
        assert_eq!(pay_share(&m), milli(500));
        m.treasury = Fixed::from_int(-10_000);
        assert_eq!(pay_share(&m), PAY_FLOOR);
    }

    fn region(colony: bool, income: i64) -> Region {
        let mut pops = super::super::state::empty_pops();
        pops[prof::PEASANT].income = Fixed::from_int(income);
        Region {
            market: 0,
            colony,
            pops,
            plants: Vec::new(),
            literacy: Fixed::ZERO,
            deposits: Vec::new(),
            land: Vec::new(),
            frontier: Vec::new(),
            wild_km2: [0; 2],
            cleared_km2: [0; 2],
            pioneer_km2: Fixed::ZERO,
            subsistence: Fixed::ZERO,
            tfp: Fixed::ONE,
            tfp_start: Fixed::ONE,
            farm_tfp: Fixed::ZERO,
            farm_land: Fixed::ZERO,
            trade_tfp: [Fixed::ZERO; 2],
            state: 0,
            neighbours: Vec::new(),
            local: Vec::new(),
        }
    }

    #[test]
    fn colonies_pay_for_their_own_schools_less_what_the_law_takes() {
        let mut m = Market::empty(0);
        m.budget.tax_rates = [milli(100); TAX_CLASSES];
        let econ = Economy {
            regions: vec![region(false, 300), region(true, 100)],
            markets: Vec::new(),
            world_price: Vec::new(),
            history: Vec::new(),
            ledger: Default::default(),
            trade: Default::default(),
        };
        // No colonial law: a quarter of the tax base, all of it for the natives.
        let p = colonial_purse(&econ, &m, &[0, 1]);
        assert_eq!(p.share, milli(250));
        assert_eq!(p.natives, Fixed::ONE);
        // Indirect rule: a fifth sent home, 30 % for the colonizers.
        m.laws.effects[1].colonial_tribute = milli(200);
        m.laws.effects[1].discrimination = milli(300);
        let p = colonial_purse(&econ, &m, &[0, 1]);
        assert_eq!(p.natives, milli(560));
        // Without colonies, nothing.
        assert_eq!(colonial_purse(&econ, &m, &[0]).share, Fixed::ZERO);
    }
}
