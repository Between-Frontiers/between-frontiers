//! One weekly appropriation per treasury. The order book, payroll and deliveries all use
//! the same decision, made before prices move or any bonds are sold.

use super::{Fixed, Market, construction, fill, levers::WorkKey, milli, money, public};
use crate::game::GameWorld;
use laplace_schelling::hash::{HashState, StateHasher};
use serde::{Deserialize, Serialize};

#[cfg(test)]
mod tests;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BudgetState {
    pub countries: Vec<BudgetAccount>,
    pub lendable: Fixed,
    /// Fraction of a paid month, in war_economy.batches order.
    pub conversion_months: Vec<Fixed>,
}

/// The short forecast and the amounts carried between the weekly and monthly systems.
/// `due` records transfers already charged since the previous appropriation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BudgetAccount {
    pub recent: Fixed,
    pub starts: Fixed,
    pub pay: Fixed,
    pub room: Fixed,
    pub discretionary: Fixed,
    pub extras: Fixed,
    /// Last week's civilian purchases above the minimum, before market rationing.
    pub purchase_rule: Fixed,
    /// Total D3 reference before dividing civilian and armed forces orders.
    #[serde(default)]
    pub basket: Option<Fixed>,
    pub purchase_wanted: Fixed,
    pub purchase_funded: Fixed,
    pub unused_starts: Fixed,
    pub retool_paid: Fixed,
    pub retool_weeks: Fixed,
    pub due: Fixed,
    pub campaign: Fixed,
    pub reach: Fixed,
    pub relocation: Fixed,
    pub relocation_left: Fixed,
}

impl HashState for BudgetState {
    fn hash_state(&self, h: &mut StateHasher) {
        if self.countries.is_empty() {
            return;
        }
        h.section("budget_classes");
        self.lendable.hash_state(h);
        h.write_len(self.conversion_months.len());
        for x in &self.conversion_months {
            x.hash_state(h);
        }
        h.write_len(self.countries.len());
        for a in &self.countries {
            if let Some(basket) = a.basket {
                h.section("class_basket");
                basket.hash_state(h);
            }
            for x in [
                a.recent,
                a.starts,
                a.pay,
                a.room,
                a.discretionary,
                a.extras,
                a.purchase_rule,
                a.purchase_wanted,
                a.purchase_funded,
                a.unused_starts,
                a.retool_paid,
                a.retool_weeks,
                a.due,
                a.campaign,
                a.reach,
                a.relocation,
                a.relocation_left,
            ] {
                x.hash_state(h);
            }
        }
    }
}

impl BudgetAccount {
    /// The rule makes proposals only for starts not already waiting in the queue.
    pub(crate) fn unpromised(&self, m: &Market, price: Fixed) -> Fixed {
        let pending: Fixed = m
            .queue
            .iter()
            .filter(|p| p.public && p.left == p.points)
            .map(|p| p.left)
            .sum();
        self.starts * construction::MIN_WEEKS - pending * price
    }

    fn forecast(&self, long: Fixed) -> Fixed {
        self.recent.min(long).max(Fixed::ZERO)
    }
    fn observe(&mut self, revenue: Fixed) {
        self.recent += (revenue - self.recent) / 4;
    }
}

pub(super) fn allowed(m: &Market, home: Fixed, abroad: Fixed, bank: bool) -> Fixed {
    allowed_at(
        m,
        home,
        abroad,
        bank,
        m.levers.deficit_cap.unwrap_or(money::COMBINED_CAP),
    )
}

fn allowed_at(m: &Market, home: Fixed, abroad: Fixed, bank: bool, target: u16) -> Fixed {
    let mut l = m.levers;
    l.deficit_cap = Some(target);
    let cap = money::deficit_room_with(m, &l);
    let home = if bank { cap } else { home };
    match l.issuance_shares() {
        Some([h, local, fx]) => home.min(cap * h) + abroad.min(cap * (local + fx)),
        None => cap.min(home + abroad),
    }
    .min(cap)
}

#[derive(Default)]
struct Bills {
    debt: Fixed,
    payroll: Fixed,
    civil: Fixed,
    services: Fixed,
    military: Fixed,
    transport: Fixed,
    expansion: Fixed,
    retool: Fixed,
    war: bool,
}

#[derive(Default)]
struct Allocation {
    pay: Fixed,
    commitment: Fixed,
    room: Fixed,
    civil_min: Fixed,
    ongoing: Fixed,
    normal: Fixed,
    extra: Fixed,
    starts: Fixed,
    expansion: Fixed,
    retool: Fixed,
}

impl Bills {
    fn allocate(
        &self,
        revenue: Fixed,
        credit: Fixed,
        cash: Fixed,
        reserve: i64,
        works: Fixed,
    ) -> Allocation {
        let minimum = self.civil * milli(150);
        let committed = self.military
            + self.transport
            + if self.war {
                self.expansion + self.retool
            } else {
                Fixed::ZERO
            };
        let mandatory = self.payroll + self.services;
        let protected = mandatory + minimum + committed;
        let funds = revenue + credit - self.debt;
        let room = funds - protected;
        // Even an overdrawn treasury pays the full wage when taxes cover its
        // debt and mandatory bills. The remaining commitments still block new orders.
        let short = room < Fixed::ZERO && cash <= revenue * public::PAY_RESERVE_WEEKS;
        let pay = if short && revenue < self.debt + mandatory {
            fill(revenue - self.debt, protected).max(public::PAY_FLOOR)
        } else {
            Fixed::ONE
        };
        // Reserve the full mandatory bill before funding civilian minima and
        // military orders. A wage cut never creates room for more purchases.
        let commitment = if short {
            let available = (funds - mandatory).max(Fixed::ZERO);
            let due = minimum + committed;
            let share = fill(available, due);
            // Fixed rounds to nearest. Never round a ration above its credit.
            if share * due > available {
                share - Fixed::EPSILON
            } else {
                share
            }
        } else {
            Fixed::ONE
        };
        let mut left = room.max(Fixed::ZERO);
        if cash < Fixed::ZERO {
            left = left / 2;
        }
        // Factories already being converted have stopped producing. In peace
        // they draw on the ongoing works envelope, at war on military upkeep.
        let conversion = if self.war {
            Fixed::ZERO
        } else {
            self.retool.min(left)
        };
        left -= conversion;
        let ongoing = left.min(works);
        left -= ongoing;
        let normal = left.min((self.civil * public::GOODS_PER_PAYROLL - minimum).max(Fixed::ZERO));
        left -= normal;
        // S still includes the works under way. An idle part of the works
        // envelope stays with the treasury even when no new project fits.
        let extra = left.min((left + ongoing + conversion).mul_ratio(5, 7));
        let surplus =
            if room >= Fixed::ZERO && ongoing == works && (self.war || conversion == self.retool) {
                (cash - revenue * reserve).max(Fixed::ZERO) / construction::MIN_WEEKS
            } else {
                Fixed::ZERO
            };
        Allocation {
            pay,
            room,
            commitment,
            civil_min: minimum * commitment,
            ongoing,
            normal,
            extra,
            starts: left - extra + surplus,
            retool: if self.war {
                commitment
            } else {
                fill(conversion, self.retool)
            },
            expansion: if self.war {
                commitment
            } else {
                fill(extra, self.expansion)
            },
        }
    }
}

#[derive(Clone, Copy)]
enum Site {
    Queue(usize),
    Line(usize),
}

struct Work {
    site: Site,
    want: Fixed,
    left: Fixed,
    points: Fixed,
    priority: usize,
    crisis: bool,
}

/// Indices refer to the unchanged queue. Only public slots compete for a treasury grant.
#[derive(Default)]
struct Works {
    public: Vec<Work>,
    private: Vec<(usize, Fixed)>,
    lines: Vec<(usize, Fixed)>,
    ordered: bool,
    crisis_credit: Fixed,
}

impl Works {
    fn new(m: &Market, waiting: construction::Waiting<'_>, order: Option<&[WorkKey]>) -> Self {
        let mut out = Self {
            ordered: order.is_some(),
            ..Default::default()
        };
        for (i, p) in m.queue.iter().enumerate() {
            if construction::waits(p, waiting) {
                continue;
            }
            let want = waiting.want(p);
            if p.public {
                out.public.push(Work {
                    site: Site::Queue(i),
                    want,
                    left: p.left,
                    points: p.points,
                    priority: usize::MAX,
                    crisis: false,
                });
            } else {
                out.private.push((i, want));
            }
        }
        if let Some(order) = order {
            for (pos, key) in order.iter().enumerate() {
                if let Some(w) = out.public.iter_mut().find(|w| {
                    w.priority == usize::MAX
                        && matches!(w.site,Site::Queue(i) if WorkKey::of(&m.queue[i])==*key)
                }) {
                    w.priority = pos;
                }
            }
        }
        out
    }

    fn add_line(&mut self, i: usize, w: &super::power_lines::LineWork) {
        if w.public {
            self.public.push(Work {
                site: Site::Line(i),
                want: w.want(),
                left: w.left,
                points: w.points,
                priority: usize::MAX,
                crisis: false,
            });
        } else {
            self.lines.push((i, w.want()));
        }
    }

    fn ongoing(&self, price: Fixed) -> Fixed {
        self.public
            .iter()
            .filter(|w| w.left < w.points)
            .map(|w| w.want * price)
            .sum()
    }

    fn fund(&mut self, mut ongoing: Fixed, mut starts: Fixed, price: Fixed) {
        // Stable ties keep arrival order. New projects never overtake a waiting predecessor.
        self.public.sort_by_key(|w| {
            (
                w.left == w.points,
                w.priority,
                if self.ordered || w.left == w.points || !w.points.is_positive() {
                    Fixed::ZERO
                } else {
                    w.left / w.points
                },
            )
        });
        let mut blocked = false;
        for w in &mut self.public {
            if !price.is_positive() {
                w.want = Fixed::ZERO;
                continue;
            }
            if w.left == w.points {
                let cost = (w.left / construction::MIN_WEEKS).max(Fixed::EPSILON) * price;
                // A crisis order can redirect funded extras, never raise the deficit cap.
                let supplement = if w.crisis {
                    self.crisis_credit
                } else {
                    Fixed::ZERO
                };
                if blocked || cost > starts + supplement || !(starts + supplement).is_positive() {
                    w.want = Fixed::ZERO;
                    blocked = true;
                } else {
                    self.crisis_credit -= (cost - starts).max(Fixed::ZERO);
                    starts = (starts - cost).max(Fixed::ZERO);
                }
            } else {
                let cost = w.want * price;
                if cost > ongoing {
                    w.want = ongoing / price;
                    ongoing = Fixed::ZERO;
                } else {
                    ongoing -= cost;
                }
            }
        }
    }

    fn total(&self) -> Fixed {
        self.public.iter().map(|w| w.want).sum::<Fixed>()
            + self
                .private
                .iter()
                .chain(&self.lines)
                .map(|&(_, q)| q)
                .sum::<Fixed>()
    }

    fn deliver_lines(
        &self,
        lines: &mut super::power_lines::PowerLinesState,
        share: Fixed,
    ) -> (Fixed, Fixed) {
        let mut paid = (Fixed::ZERO, Fixed::ZERO);
        for &(i, q) in &self.lines {
            let got = q * share;
            lines.works[i].left -= got;
            paid.0 += got;
        }
        for w in &self.public {
            if let Site::Line(i) = w.site {
                let got = w.want * share;
                lines.works[i].left -= got;
                paid.1 += got;
            }
        }
        paid
    }

    fn deliver(&self, m: &mut Market, share: Fixed, price: Fixed) -> construction::Delivery {
        let mut out = construction::Delivery {
            done: Vec::new(),
            private_cost: Fixed::ZERO,
            public_cost: Fixed::ZERO,
        };
        // The public queue takes its points in budget order, even under a physical shortage.
        let mut grants = self.public.iter().filter_map(|w| match w.site {
            Site::Queue(i) => Some((i, w.want)),
            _ => None,
        });
        let mut points = (grants.clone().map(|(_, q)| q).sum::<Fixed>()
            + self.private.iter().map(|&(_, q)| q).sum::<Fixed>())
            * share;
        let mut private = self.private.iter().copied().peekable();
        for slot in 0..m.queue.len() {
            if !points.is_positive() {
                break;
            }
            let next = if m.queue[slot].public {
                grants.next()
            } else {
                private.next_if(|(i, _)| *i == slot)
            };
            if let Some((i, want)) = next {
                let got = want.min(points);
                points -= got;
                m.queue[i].left -= got;
                if m.queue[i].public {
                    out.public_cost += got * price;
                } else {
                    out.private_cost += got * price;
                }
            }
        }
        m.queue.retain(|p| {
            if p.left <= Fixed::ZERO {
                out.done.push(p.clone());
                false
            } else {
                true
            }
        });
        out
    }
}

#[derive(Default)]
pub(super) struct Plan {
    bills: Bills,
    idle: Fixed,
    people: i64,
    works: Works,
    account: BudgetAccount,
    civil: Fixed,
    extras: Fixed,
    credit: Fixed,
    rule_credit: Fixed,
    player_order: bool,
    military_share: i64,
    military_additions: Fixed,
    dividend: Fixed,
    commitment: Fixed,
    expansion: Fixed,
    retool: Fixed,
    forces: Vec<(u16, Fixed)>,
    additions: Vec<Fixed>,
}

impl Plan {
    fn set_credit(&mut self, m: &Market, home: Fixed, abroad: Fixed, bank: bool) {
        self.credit = allowed(m, home, abroad, bank);
        // Reuse the same measured capacity and D9 split for the 100% reference.
        self.rule_credit = if m
            .levers
            .deficit_cap
            .is_some_and(|cap| cap > money::COMBINED_CAP)
        {
            allowed_at(m, home, abroad, bank, money::COMBINED_CAP).min(self.credit)
        } else {
            self.credit
        };
    }

    fn allocate(&mut self, m: &Market, price: Fixed) {
        let a = &mut self.account;
        let revenue = a.forecast(m.budget.revenue_avg);
        let works = self.works.ongoing(price) + a.relocation;
        let allocate = |credit| {
            self.bills
                .allocate(revenue, credit, m.treasury, m.levers.reserve_weeks(), works)
        };
        let grant = allocate(self.credit);
        a.due = Fixed::ZERO;
        a.pay = grant.pay;
        a.room = grant.room;
        a.relocation_left = a.relocation.min(grant.ongoing);
        a.relocation = Fixed::ZERO;
        a.starts = grant.starts;
        a.extras = grant.extra;
        let expansion = if self.bills.war {
            Fixed::ZERO
        } else {
            self.bills.expansion * grant.expansion
        };
        let mut extra = (grant.extra - expansion).max(Fixed::ZERO);
        let available = self.works.crisis_credit.min(extra);
        self.works.crisis_credit = available;
        self.works
            .fund(grant.ongoing - a.relocation_left, grant.starts, price);
        extra -= available - self.works.crisis_credit;
        let campaign = a.campaign.mul_ratio(12, 52);
        a.reach = if campaign.is_positive() {
            fill(extra, campaign)
        } else {
            Fixed::ZERO
        };
        // D5 funds commitments, normal goods and both works envelopes first.
        // Only the increase in uncommitted extras over the default appropriation
        // can finance a D3 request above 100%. Never reclaim unused starts.
        let available_extra = (extra - campaign).max(Fixed::ZERO);
        let spare = if self.credit > self.rule_credit {
            let regular = allocate(self.rule_credit);
            (grant.extra - regular.extra)
                .max(Fixed::ZERO)
                .min(self.credit - self.rule_credit)
                .min(available_extra)
        } else {
            Fixed::ZERO
        };
        // D3 divides the entire basket. The forces have already drawn on it,
        // so reserve only the unspent part of their share. Neither that money
        // nor the peace dividend is a standing order for civilian goods.
        let armed =
            self.bills.military * grant.commitment + self.military_additions * grant.expansion;
        let routine = available_extra - spare;
        let basket = grant.civil_min + grant.normal + routine + armed;
        a.basket = Some(basket);
        let reserved = (basket.mul_ratio(self.military_share, 1000) - armed).max(Fixed::ZERO);
        let civil_extra = (routine - reserved - self.dividend).max(Fixed::ZERO);
        a.purchase_rule = grant.normal + civil_extra;
        a.purchase_wanted = a
            .purchase_rule
            .mul_ratio(i64::from(m.levers.purchases.unwrap_or(1000)), 1000);
        let mut discretionary = a.purchase_wanted.min(a.purchase_rule + spare);
        if !self.player_order && !self.bills.war && discretionary > grant.normal {
            // Split receipts by the same 5:2 rule before works draw their share.
            // Works, including crisis orders, may borrow. Stalling one cannot
            // release its unspent credit for a routine civilian purchase.
            let mut receipts = (grant.room - self.credit).max(Fixed::ZERO);
            if m.treasury < Fixed::ZERO {
                receipts = receipts / 2;
            }
            let extra = (receipts - grant.normal).max(Fixed::ZERO).mul_ratio(5, 7);
            discretionary = discretionary.min(grant.normal + extra);
        }
        a.purchase_funded = discretionary;
        self.civil = grant.civil_min + discretionary;
        let new_works: Fixed = self
            .works
            .public
            .iter()
            .filter(|w| w.left == w.points)
            .map(|w| w.want * price)
            .sum();
        a.unused_starts = (grant.starts - new_works).max(Fixed::ZERO);
        a.discretionary = discretionary + expansion + campaign * a.reach + new_works;
        self.extras = (discretionary - grant.normal).max(Fixed::ZERO);
        self.fund_forces(&grant);
    }

    fn forces_of(&mut self, c: &crate::war::CountryWar, prices: &[Fixed]) {
        for &(g, q) in &c.orders {
            let existing = if self.bills.war {
                q
            } else {
                crate::war::system::held(&c.maintenance.0, g).min(q)
            };
            let added = q - existing;
            self.bills.military += existing * prices[g as usize];
            let cost = added * prices[g as usize];
            self.bills.expansion += cost;
            self.military_additions += cost;
            self.forces.push((g, existing));
            self.additions.push(added);
        }
    }

    fn fund_forces(&mut self, grant: &Allocation) {
        self.commitment = grant.commitment;
        self.expansion = grant.expansion;
        self.retool = grant.retool;
        for ((_, q), &extra) in self.forces.iter_mut().zip(&self.additions) {
            *q = *q * grant.commitment + extra * grant.expansion;
        }
    }

    pub(super) fn transport(&self, q: Fixed) -> Fixed {
        q * self.commitment
    }

    pub(super) fn basket(&self) -> Option<Fixed> {
        self.account.basket
    }

    pub(super) fn pay(&self) -> Fixed {
        self.account.pay
    }
    pub(super) fn want(&self) -> Fixed {
        self.works.total()
    }
    pub(super) fn deliver(
        &self,
        m: &mut Market,
        share: Fixed,
        price: Fixed,
    ) -> construction::Delivery {
        self.works.deliver(m, share, price)
    }
    pub(super) fn lines(
        &self,
        lines: &mut super::power_lines::PowerLinesState,
        share: Fixed,
    ) -> (Fixed, Fixed) {
        self.works.deliver_lines(lines, share)
    }
    pub(super) fn orders(
        &self,
        cat: &super::Catalogue,
        m: &Market,
        exists: &[bool],
    ) -> (Vec<(u16, Fixed)>, usize) {
        let basket = || {
            cat.state_basket
                .iter()
                .filter(|(g, _)| exists[*g as usize] && !cat.military[*g as usize])
        };
        let weight = basket().map(|(_, w)| *w).sum::<i64>().max(1);
        let mut orders: Vec<_> = basket()
            .map(|&(g, w)| (g, self.civil.mul_ratio(w, weight) / m.price[g as usize]))
            .collect();
        let first = orders.len();
        orders.extend_from_slice(&self.forces);
        (orders, first)
    }
    /// Computers replace other extras, so the office cannot spend the same money twice.
    pub(super) fn admin(&mut self, want: Fixed, price: Fixed) -> (Fixed, Fixed) {
        if !price.is_positive() || !want.is_positive() {
            return (Fixed::ZERO, Fixed::ZERO);
        }
        let ordered = want.min(self.extras / price);
        self.civil -= ordered * price;
        (ordered, fill(ordered, want))
    }

    /// Laboratory orders between the two military baskets are funded separately.
    pub(super) fn fund_orders(
        &self,
        orders: &mut [(u16, Fixed)],
        programme_len: usize,
        retool_from: usize,
    ) {
        let (before, conversion) = orders.split_at_mut(retool_from);
        for (_, q) in &mut before[..programme_len] {
            *q *= self.expansion;
        }
        for (_, q) in conversion {
            *q *= self.retool;
        }
    }

    /// The same order and delivery ratios as the treasury's goods bill. A week
    /// without any order counts as zero progress, including during shortages.
    pub(super) fn record_conversion(&mut self, orders: &[(u16, Fixed)], m: &Market) {
        if !self.bills.retool.is_positive() {
            return;
        }
        let mut cost = Fixed::ZERO;
        let mut paid = Fixed::ZERO;
        for &(g, q) in orders {
            let i = usize::from(g);
            cost += q * m.price[i];
            paid += q * m.buy_ratio[i] * m.price[i];
        }
        self.account.retool_weeks += Fixed::ONE;
        if cost.is_positive() {
            self.account.retool_paid += self.retool * fill(paid, cost);
        }
    }
    // Forces read these quantities next week, before applying physical shortages.
    fn close_forces(self, c: &mut crate::war::CountryWar) {
        c.orders = self.forces;
        let (_, repair) = std::mem::take(&mut c.maintenance);
        for (g, q) in &mut c.repair {
            let kept = crate::war::system::held(&repair, *g).min(*q);
            *q = kept * self.commitment + (*q - kept) * self.expansion;
        }
        for (_, q) in c
            .upgrade
            .iter_mut()
            .chain(c.queue.iter_mut().flat_map(|o| &mut o.buying))
        {
            *q *= self.expansion;
        }
    }

    pub(super) fn close(self, world: &mut GameWorld, mi: usize) {
        let mut account = self.account;
        account.observe(world.econ.markets[mi].budget.revenue);
        world.budget_classes.countries[mi] = account;
        if let Some(p) = world
            .war
            .nuclear
            .programmes
            .iter_mut()
            .find(|p| usize::from(p.country) == mi)
        {
            p.fund(self.expansion);
        }
        if let Some(c) = world.war.countries.get_mut(mi) {
            self.close_forces(c);
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn plans<'a>(
    world: &GameWorld,
    cat: &super::Catalogue,
    year: i32,
    wages: &[Fixed],
    soldiers: impl Fn(&super::Region) -> Fixed,
    supplies: impl Iterator<Item = &'a [Fixed]>,
    waiting: impl Fn(usize) -> construction::Waiting<'a>,
    transport: Option<(usize, usize)>,
    national: &[Vec<bool>],
    tech_orders: bool,
    peace_dividend: bool,
) -> Vec<Plan> {
    let markets = &world.econ.markets;
    let mut plans: Vec<Plan> = markets.iter().map(|_| Plan::default()).collect();
    let mut people = 0;
    for (r, supply) in world.econ.regions.iter().zip(supplies) {
        let mi = usize::from(r.market);
        let m = &markets[mi];
        let p = &mut plans[mi];
        for pop in &r.pops {
            p.people += pop.size;
            people += pop.size;
            p.idle += money::idle_savings(pop);
        }
        let wage = |i: usize| {
            wages[mi]
                * super::WAGE_WEIGHT[i]
                * m.levers.public_pay()
                * super::workers(r.pops[i].size)
        };
        let civil = wage(super::prof::CIVIL_SERVANT) + wage(super::prof::CLERGY);
        p.bills.civil += civil;
        p.bills.payroll += civil + wage(super::prof::SOLDIER) * soldiers(r);
        for &g in &cat.public_goods {
            let g = g as usize;
            p.bills.services += supply[g] * m.price[g] * m.laws.effects[0].public_share(g);
        }
    }
    if let Some((g, li)) = transport {
        for &(ri, q) in &world.army_transport.orders {
            if let Some(r) = world.econ.regions.get(ri as usize) {
                let mi = r.market as usize;
                if !national[mi][li] {
                    plans[mi].bills.transport += q * markets[mi].price[g];
                }
            }
        }
    }
    let eligible = |i: usize| {
        markets[i].money.excluded_until <= year
            && !world.capital.controls.get(i).copied().unwrap_or(false)
    };
    let borrowers: Fixed = (0..markets.len())
        .filter(|&i| eligible(i))
        .map(|i| markets[i].gdp_last_year)
        .sum();
    let income = markets.iter().map(|m| m.gdp_last_year).sum::<Fixed>() / people.max(1);
    let player = crate::delegation::player(world);
    for (mi, (m, p)) in markets.iter().zip(&mut plans).enumerate() {
        p.player_order = player == Some(mi)
            && m.levers.purchases.is_some()
            && crate::delegation::taken(world, mi, crate::delegation::Lever::Purchases);
        p.works = Works::new(m, waiting(mi), world.levers.order(mi));
        if let Some(a) = world
            .crisis_orders
            .account(mi)
            .filter(|a| !a.works.is_empty())
        {
            let crisis = public::own_works(&world.econ, mi, &m.queue, a);
            for w in &mut p.works.public {
                if let Site::Queue(i) = w.site {
                    w.crisis = crisis.in_queue[i];
                }
            }
        }
        let a = world
            .budget_classes
            .countries
            .get(mi)
            .copied()
            .unwrap_or(BudgetAccount {
                recent: m.budget.revenue_avg,
                ..Default::default()
            });
        p.account = a;
        p.military_share = public::military_share(m, cat);
        if peace_dividend && let Some(&reference) = world.dividend.get(mi) {
            p.dividend = public::peace_dividend(m, cat, reference);
        }
        p.bills.debt = m.budget.interest + a.due;
        // Orders already placed at laboratories and the weekly share of research
        // programmes are paid by the market and Research respectively.
        if tech_orders {
            p.bills.services += m.ordered;
        }
        p.bills.war = crate::war::budget::at_war(world, mi);
        if let Some(c) = world.war.countries.get(mi) {
            p.forces_of(c, &m.price);
        }
        if let Some(prog) = world.war.nuclear.of(mi as u16) {
            p.bills.expansion += prog
                .buying
                .iter()
                .map(|&(g, q)| q * m.price[g as usize])
                .sum::<Fixed>();
        }
        p.bills.retool = world
            .war_economy
            .retool
            .get(mi)
            .copied()
            .unwrap_or_default()
            .max(Fixed::ZERO);
        let (households, pool) =
            money::home_capacity(m, p.idle, m.gdp_last_year / p.people.max(1), income);
        let foreign = if eligible(mi) && borrowers.is_positive() {
            world
                .budget_classes
                .lendable
                .mul_div(m.gdp_last_year, borrowers)
        } else {
            Fixed::ZERO
        };
        let bank = m.money.subordinate(year)
            && !world
                .gold
                .countries
                .get(mi)
                .is_some_and(|s| s.regime == super::gold::Regime::Gold);
        p.set_credit(m, households + pool, foreign, bank);
        if p.works.public.iter().any(|w| w.crisis) && !world.gold.short(mi) {
            p.works.crisis_credit =
                money::crisis_room(m, world.crisis_orders.of(mi).works).mul_ratio(12, 52);
        }
    }
    if cat.power_lines.is_some() {
        for (i, w) in world.power_lines.works.iter().enumerate() {
            if let Some(mi) = super::power_lines::one_hand(world, w.a, w.b) {
                plans[mi].works.add_line(i, w);
            }
        }
    }
    for (mi, (m, p)) in markets.iter().zip(&mut plans).enumerate() {
        let price = cat.construction.map_or(Fixed::ONE, |g| m.price[g as usize]);
        p.allocate(m, price);
        let date = public::admission::date(mi);
        if date != 0 {
            use std::fmt::Write;
            let mut totals = [[0usize; 5]; 7];
            let mut blocked = false;
            // Inspect the ordered grants, after Works::fund and before delivery.
            for w in p.works.public.iter().filter(|w| w.left == w.points) {
                let c = match w.site {
                    Site::Queue(i) => public::admission::area(cat, m.queue[i].kind),
                    Site::Line(_) => 6,
                };
                let row = &mut totals[c];
                row[0] += 1;
                if w.want.is_positive() {
                    row[1] += 1;
                } else if !price.is_positive() {
                    row[4] += 1;
                } else if blocked {
                    row[3] += 1;
                } else {
                    blocked = true;
                    row[2] += 1;
                }
            }
            let mut record = public::admission::GRANTS.lock().unwrap();
            for (area, [asked, granted, denied, held, invalid]) in totals.into_iter().enumerate() {
                writeln!(
                    record,
                    "{date},{area},{asked},{granted},{denied},{held},{invalid},{},{},{},{},{},{}",
                    p.credit.raw(),
                    p.account.room.raw(),
                    p.account.starts.raw(),
                    p.account.unused_starts.raw(),
                    p.account.pay.raw(),
                    p.account.discretionary.raw()
                )
                .unwrap();
            }
        }
    }
    plans
}
