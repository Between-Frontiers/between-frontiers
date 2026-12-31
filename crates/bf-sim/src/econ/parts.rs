//! Large works paid month by month (`Switches::works_in_parts`). A work that takes more than half
//! of what the fund has free in a month enters the queue with its first part; the rest waits in
//! [`Unpaid`] and is released as the months pay for it. Only what was released counts as
//! promised money (`monthly::committed`). The parts of the works under way come before any new
//! work and take at most half of the month's free money; one the fund cannot pay slows down.

use laplace_schelling::Fixed;

use super::catalogue::Catalogue;
use super::state::{Market, Project, Unpaid};

/// The months a work takes at least: `construction::MIN_WEEKS`.
pub const MIN_MONTHS: i64 = 6;
/// And the longest the fund spreads one over: past three years it waits for a richer month.
pub const MAX_MONTHS: i64 = 36;

/// A whole work in the unit of its shares: a thousand, so that a thirty-sixth of a work keeps six
/// digits (`Fixed` holds three after the point).
pub const WHOLE: i64 = 1000;

/// The share of the month's free money open to parts, and above which a work is large.
pub fn room(free: Fixed) -> Fixed {
    free.max(Fixed::ZERO).mul_ratio(1, 2)
}

/// Over how many months a work of `cost` is paid with `room` left for parts; `None` if it is not
/// large for a month with `free`, or too large for its room.
pub fn months(cost: Fixed, free: Fixed, room: Fixed) -> Option<i64> {
    if cost <= self::room(free) || cost.mul_ratio(1, MAX_MONTHS) > room {
        return None;
    }
    (MIN_MONTHS..=MAX_MONTHS).find(|n| cost.mul_ratio(1, *n) <= room)
}

/// What is still to be paid of a work, at the prices `monthly::committed` counts with.
pub fn cost(cat: &Catalogue, m: &Market, u: &Unpaid, loop_fix: bool) -> Fixed {
    let goods: Fixed = (u.goods.iter())
        .map(|(g, q)| {
            let g = usize::from(*g);
            *q * if loop_fix {
                cat.goods[g].base_price
            } else {
                m.price[g]
            }
        })
        .sum();
    goods
        + cat
            .construction
            .map_or(Fixed::ZERO, |cg| u.points * m.price[usize::from(cg)])
}

/// Splits a work paid over `months`: the goods and the points of the first, and the rest.
pub fn split(
    goods: Vec<(u16, Fixed)>,
    points: Fixed,
    months: i64,
) -> (Vec<(u16, Fixed)>, Fixed, Option<Unpaid>) {
    if months <= 1 {
        return (goods, points, None);
    }
    let first: Vec<(u16, Fixed)> = (goods.iter())
        .map(|&(g, q)| (g, q.mul_ratio(1, months)))
        .collect();
    let now = points.mul_ratio(1, months);
    let month = Fixed::from_ratio(WHOLE, months);
    let rest = Unpaid {
        points: points - now,
        goods: (goods.iter().zip(&first))
            .map(|(&(g, q), (_, f))| (g, q - *f))
            .collect(),
        share: Fixed::from_int(WHOLE) - month,
        month,
        waited: 0,
    };
    (first, now, Some(rest))
}

/// What the fund pays this month of one work under way: its place in the market's queue and the
/// share of the whole work, out of [`WHOLE`]; zero when there is nothing for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Part {
    pub at: usize,
    pub share: Fixed,
}

/// The month's parts of the works of `m`, in the order of its queue, out of `room`, which keeps
/// what they leave. `stopped`: the works on land the owner does not hold are paid nothing.
pub fn due(
    cat: &Catalogue,
    m: &Market,
    room: &mut Fixed,
    loop_fix: bool,
    stopped: impl Fn(usize) -> bool,
) -> Vec<Part> {
    let mut out = Vec::new();
    for (at, p) in m.queue.iter().enumerate() {
        let Some(u) = &p.unpaid else { continue };
        if stopped(p.region as usize) {
            continue;
        }
        let share = u.month.min(u.share);
        let price = cost(cat, m, u, loop_fix).mul_div(share, u.share);
        let paid = if price <= *room {
            share
        } else if *room > Fixed::ZERO {
            share.mul_div(*room, price)
        } else {
            Fixed::ZERO
        };
        *room = (*room - price.min(*room)).max(Fixed::ZERO);
        out.push(Part { at, share: paid });
    }
    out
}

/// Releases `share` of the whole work: its points join those the builders may deliver, and its
/// goods the month's orders.
pub fn release(p: &mut Project, share: Fixed, orders: &mut [Fixed]) {
    let Some(u) = &mut p.unpaid else { return };
    if share <= Fixed::ZERO {
        u.waited = u.waited.saturating_add(1);
        return;
    }
    u.waited = 0;
    // The last part takes what the roundings left.
    if share + Fixed::EPSILON * 64 >= u.share {
        p.left += u.points;
        for &(g, q) in &u.goods {
            orders[usize::from(g)] += q;
        }
        p.unpaid = None;
        return;
    }
    let points = u.points.mul_div(share, u.share);
    p.left += points;
    u.points -= points;
    for (g, q) in &mut u.goods {
        let now = q.mul_div(share, u.share);
        orders[usize::from(*g)] += now;
        *q -= now;
    }
    u.share -= share;
}

/// PROBE (BF_PARTS_OUT=PATH): year, month, state, kind, points, event, months or months waited,
/// cost. The power plants and the works paid in parts; the end (`fim`) only of those that started.
pub fn probe(
    date: laplace_schelling::Date,
    region: u32,
    kind: u16,
    points: Fixed,
    event: &str,
    more: &str,
) {
    use std::io::Write as _;
    use std::sync::{Mutex, OnceLock};
    type Out = Option<Mutex<(std::fs::File, std::collections::HashSet<(u32, u16, Fixed)>)>>;
    static OUT: OnceLock<Out> = OnceLock::new();
    let out = OUT.get_or_init(|| {
        let path = std::env::var_os("BF_PARTS_OUT")?;
        Some(Mutex::new((
            std::fs::File::create(path).expect("BF_PARTS_OUT"),
            Default::default(),
        )))
    });
    let Some(out) = out else { return };
    let (file, known) = &mut *out.lock().unwrap();
    let key = (region, kind, points);
    if event == "comeca" {
        known.insert(key);
    } else if event == "fim" && !known.contains(&key) {
        return;
    }
    writeln!(
        file,
        "{},{},{region},{kind},{:.3},{event},{more}",
        date.year,
        date.month,
        points.to_f64_lossy()
    )
    .unwrap();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn int(n: i64) -> Fixed {
        Fixed::from_int(n)
    }

    /// A work of 3600 points and 720 of good 0, paid over `months`, its first part released.
    fn work(months: i64) -> (Project, Vec<Fixed>) {
        let (goods, now, unpaid) = split(vec![(0, int(720))], int(3600), months);
        let p = Project {
            region: 0,
            kind: 0,
            method: 0,
            public: false,
            points: int(3600),
            left: now,
            unpaid,
        };
        (p, vec![goods[0].1])
    }

    #[test]
    fn only_a_large_work_is_spread_and_no_longer_than_three_years() {
        // Half of the month pays it: no parts.
        assert_eq!(months(int(50), int(100), int(50)), None);
        // Over half: the shortest time whose part fits.
        assert_eq!(months(int(60), int(100), int(50)), Some(6));
        assert_eq!(months(int(600), int(100), int(50)), Some(12));
        assert_eq!(months(int(1800), int(100), int(50)), Some(36));
        assert_eq!(months(int(1900), int(100), int(50)), None);
        // No room left, or no money at all.
        assert_eq!(months(int(60), int(100), Fixed::ZERO), None);
        assert_eq!(months(int(60), int(-5), Fixed::ZERO), None);
    }

    #[test]
    fn the_parts_add_up_to_the_whole_work() {
        for n in [6, 7, 11, 36] {
            let (mut p, mut orders) = work(n);
            let mut months = 1;
            while let Some(u) = &p.unpaid {
                let share = u.month.min(u.share);
                release(&mut p, share, &mut orders);
                months += 1;
            }
            assert_eq!(months, n, "months");
            assert_eq!(p.left, int(3600), "points over {n}");
            assert_eq!(orders[0], int(720), "goods over {n}");
        }
    }

    #[test]
    fn a_work_without_money_waits_and_goes_on() {
        let (mut p, mut orders) = work(6);
        let before = (p.left, orders.clone());
        release(&mut p, Fixed::ZERO, &mut orders);
        release(&mut p, Fixed::ZERO, &mut orders);
        assert_eq!((p.left, orders.clone()), before);
        assert_eq!(p.unpaid.as_ref().unwrap().waited, 2);
        let half = p.unpaid.as_ref().unwrap().month.mul_ratio(1, 2);
        release(&mut p, half, &mut orders);
        assert_eq!(p.unpaid.as_ref().unwrap().waited, 0);
        assert!(p.left > before.0 && p.left < before.0 * 2);
    }

    #[test]
    fn the_works_under_way_share_the_room_in_the_order_of_the_queue() {
        let cat = Catalogue {
            construction: None,
            ..Catalogue::default()
        };
        let mut m = Market::empty(1);
        m.price[0] = Fixed::ONE;
        let (first, _) = work(6);
        let (mut away, _) = work(6);
        away.region = 1;
        m.queue = vec![first.clone(), away, first];
        // 120 of goods a month each: the first is paid whole, the one on lost land nothing at
        // all, and the last gets the quarter left.
        let mut room = int(150);
        let parts = due(&cat, &m, &mut room, false, |ri| ri == 1);
        assert_eq!(parts.iter().map(|p| p.at).collect::<Vec<_>>(), [0, 2]);
        let month = Fixed::from_ratio(WHOLE, 6);
        assert_eq!(parts[0].share, month);
        let quarter = month.mul_ratio(1, 4);
        assert!((parts[1].share - quarter).abs() < Fixed::from_ratio(1, 100));
        assert!(room <= Fixed::from_ratio(1, 1000));
    }
}
