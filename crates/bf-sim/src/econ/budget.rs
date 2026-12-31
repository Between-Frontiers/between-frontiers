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
        h.write_len(self.countries.len());
        for a in &self.countries {
            for x in [
                a.recent,
                a.starts,
                a.pay,
                a.room,
                a.discretionary,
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
    let mut l = m.levers;
    l.deficit_cap.get_or_insert(money::COMBINED_CAP);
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
    war: bool,
}

#[derive(Default)]
struct Allocation {
    pay: Fixed,
    room: Fixed,
    civil_min: Fixed,
    ongoing: Fixed,
    normal: Fixed,
    extra: Fixed,
    starts: Fixed,
    expansion: Fixed,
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
                self.expansion
            } else {
                Fixed::ZERO
            };
        let protected = self.payroll + self.services + minimum + committed;
        let funds = revenue + credit - self.debt;
        let room = funds - protected;
        let pay = if room < Fixed::ZERO && cash <= revenue * public::PAY_RESERVE_WEEKS {
            fill(revenue - self.debt, protected).max(public::PAY_FLOOR)
        } else {
            Fixed::ONE
        };
        let mut left = room.max(Fixed::ZERO);
        if cash < Fixed::ZERO {
            left = left / 2;
        }
        let ongoing = left.min(works);
        left -= ongoing;
        let normal = left.min((self.civil * public::GOODS_PER_PAYROLL - minimum).max(Fixed::ZERO));
        left -= normal;
        let extra = left.mul_ratio(5, 7);
        let surplus = if room >= Fixed::ZERO && ongoing == works {
            (cash - revenue * reserve).max(Fixed::ZERO) / construction::MIN_WEEKS
        } else {
            Fixed::ZERO
        };
        Allocation {
            pay,
            room,
            civil_min: minimum * pay,
            ongoing,
            normal,
            extra,
            starts: left - extra + surplus,
            expansion: if self.war {
                pay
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
        for w in &mut self.public {
            // The separate crisis order pays only while a lender backs it.
            if w.crisis && self.crisis_credit.is_positive() {
                let cost = w.want * price;
                if cost <= self.crisis_credit {
                    self.crisis_credit -= cost;
                    continue;
                }
            }
            if !price.is_positive() {
                w.want = Fixed::ZERO;
                continue;
            }
            if w.left == w.points {
                let cost = (w.left / construction::MIN_WEEKS).max(Fixed::EPSILON) * price;
                if cost > starts || !starts.is_positive() {
                    w.want = Fixed::ZERO;
                    starts = Fixed::ZERO;
                } else {
                    starts -= cost;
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
    expansion: Fixed,
    forces: Vec<(u16, Fixed)>,
    additions: Vec<(u16, Fixed)>,
}

impl Plan {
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
    pub(super) fn admin(&mut self, want: Fixed, price: Fixed) -> Fixed {
        if !price.is_positive() {
            return Fixed::ZERO;
        }
        let ordered = want.min(self.extras / price);
        self.civil -= ordered * price;
        ordered
    }
    pub(super) fn armament(&self) -> Fixed {
        self.expansion
    }
    pub(super) fn close(self, world: &mut GameWorld, mi: usize) {
        let mut account = self.account;
        account.observe(world.econ.markets[mi].budget.revenue);
        world.budget_classes.countries[mi] = account;
        // Forces read these quantities next week, before applying physical shortages.
        if let Some(c) = world.war.countries.get_mut(mi) {
            c.orders = self.forces;
            for (_, q) in &mut c.repair {
                *q *= account.pay;
            }
            for (_, q) in c
                .upgrade
                .iter_mut()
                .chain(c.queue.iter_mut().flat_map(|o| &mut o.buying))
            {
                *q *= self.expansion;
            }
        }
        if let Some(p) = world
            .war
            .nuclear
            .programmes
            .iter_mut()
            .find(|p| usize::from(p.country) == mi)
        {
            for (_, q) in p.buying.iter_mut().chain(&mut p.research) {
                *q *= self.expansion;
            }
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
    for (mi, (m, p)) in markets.iter().zip(&mut plans).enumerate() {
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
        p.bills.debt = m.budget.interest + a.due;
        p.bills.war = crate::war::budget::at_war(world, mi);
        if let Some(c) = world.war.countries.get(mi) {
            // Orders are needs_of plus the depot and the equipment of new formations.
            for &(g, q) in c
                .upgrade
                .iter()
                .chain(c.queue.iter().flat_map(|o| &o.buying))
            {
                crate::war::system::add_goods(&mut p.additions, g, q);
            }
            for &(g, q) in &c.orders {
                let added = p
                    .additions
                    .iter()
                    .find(|x| x.0 == g)
                    .map_or(Fixed::ZERO, |x| x.1.min(q));
                let price = m.price[g as usize];
                p.bills.expansion += added * price;
                p.bills.military += (q - added) * price;
                p.forces.push((g, q - added));
            }
        }
        if let Some(prog) = world.war.nuclear.of(mi as u16) {
            p.bills.expansion += prog
                .buying
                .iter()
                .map(|&(g, q)| q * m.price[g as usize])
                .sum::<Fixed>();
        }
        p.bills.expansion += world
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
        p.credit = allowed(m, households + pool, foreign, bank);
        if p.works.public.iter().any(|w| w.crisis) && !world.gold.short(mi) {
            let leave = money::crisis_room(m, world.crisis_orders.of(mi).works).mul_ratio(12, 52);
            p.works.crisis_credit = if bank {
                leave
            } else {
                leave.min((households + pool + foreign - p.credit).max(Fixed::ZERO))
            };
        }
    }
    if cat.power_lines.is_some() {
        for (i, w) in world.power_lines.works.iter().enumerate() {
            if let Some(mi) = super::power_lines::one_hand(world, w.a, w.b) {
                plans[mi].works.add_line(i, w);
            }
        }
    }
    for (m, p) in markets.iter().zip(&mut plans) {
        let price = cat.construction.map_or(Fixed::ONE, |g| m.price[g as usize]);
        let a = &mut p.account;
        let revenue = a.forecast(m.budget.revenue_avg);
        let grant = p.bills.allocate(
            revenue,
            p.credit,
            m.treasury,
            m.levers.reserve_weeks(),
            p.works.ongoing(price) + a.relocation,
        );
        a.due = Fixed::ZERO;
        a.pay = grant.pay;
        a.room = grant.room;
        a.relocation_left = a.relocation.min(grant.ongoing);
        a.relocation = Fixed::ZERO;
        a.starts = grant.starts;
        if grant.room < Fixed::ZERO {
            p.works.crisis_credit = Fixed::ZERO;
        }
        p.works
            .fund(grant.ongoing - a.relocation_left, grant.starts, price);
        p.expansion = grant.expansion;
        for (g, q) in &mut p.forces {
            let extra = p
                .additions
                .iter()
                .find(|x| x.0 == *g)
                .map_or(Fixed::ZERO, |x| x.1);
            *q = *q * grant.pay + extra * grant.expansion;
        }
        let expansion = if p.bills.war {
            Fixed::ZERO
        } else {
            p.bills.expansion * grant.expansion
        };
        let extra = (grant.extra - expansion).max(Fixed::ZERO);
        let campaign = a.campaign.mul_ratio(12, 52);
        a.reach = fill(extra, campaign);
        let purchases = grant.normal + (extra - campaign).max(Fixed::ZERO);
        let discretionary = purchases
            .mul_ratio(i64::from(m.levers.purchases.unwrap_or(1000)), 1000)
            .min(purchases);
        p.civil = grant.civil_min + discretionary;
        a.discretionary = discretionary + expansion + campaign * a.reach;
        p.extras = (discretionary - grant.normal).max(Fixed::ZERO);
    }
    plans
}
