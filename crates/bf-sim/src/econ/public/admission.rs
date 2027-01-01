//! Read-only Soviet admissions probe. The measuring test advances the date before each tick.
use super::{Candidate, Catalogue, Fixed, Market, RESEARCH};
use std::fmt::Write;
use std::sync::{
    Mutex,
    atomic::{AtomicI32, Ordering},
};

pub static DATE: AtomicI32 = AtomicI32::new(0);
pub static MONTHS: Mutex<String> = Mutex::new(String::new());
pub static WEEKS: Mutex<String> = Mutex::new(String::new());
pub static GRANTS: Mutex<String> = Mutex::new(String::new());

pub fn date(mi: usize) -> i32 {
    if mi != 26 {
        return 0;
    }
    DATE.load(Ordering::Relaxed)
}

pub fn area(cat: &Catalogue, k: u16) -> usize {
    match cat.buildings[usize::from(k)].key.as_str() {
        "railway" | "road_transport" | "power_plant" => 0,
        "school" | "secondary_school" | "university" => 1,
        "hospital" => 2,
        "urban_housing" => 3,
        "laboratory" => 4,
        _ => 5,
    }
}

pub fn pending(cat: &Catalogue, m: &Market) -> [usize; 6] {
    let mut n = [0; 6];
    for p in &m.queue {
        if p.public && p.points == p.left {
            n[area(cat, p.kind)] += 1;
        }
    }
    n
}

#[derive(Default)]
pub(super) struct Decision {
    pub date: i32,
    pub area: usize,
    pub sites: usize,
    pub levels: i128,
    pub demand: i128,
    pub cap: usize,
    pub tested: usize,
    pub first: &'static str,
    pub cost: i64,
    pub at: i64,
    pub kind: usize,
    pub other_fits: usize,
    pub spent: i64,
    pub exception: usize,
    pub denials: usize,
    pub waiting: usize,
    pub queued: usize,
}

impl Decision {
    pub fn snapshot(
        date: i32,
        c: usize,
        list: &[Candidate],
        cap: usize,
        cat: &Catalogue,
        m: &Market,
    ) -> Self {
        let mut s = Self {
            date,
            area: c,
            cap,
            ..Self::default()
        };
        if date == 0 {
            return s;
        }
        for &(score, _, _, _, step) in list {
            if !score.is_positive() {
                continue;
            }
            s.sites += 1;
            // Infrastructure removes a candidate after one level. Other lists
            // subtract the step until the score is no longer positive.
            s.levels += if step.is_positive() {
                1 + i128::from(score.raw() - 1) / i128::from(step.raw())
            } else {
                1
            };
        }
        s.demand = if c == RESEARCH { cap as i128 } else { s.levels };
        for p in &m.queue {
            if p.public && area(cat, p.kind) == c {
                s.queued += 1;
                s.waiting += usize::from(p.left == p.points);
            }
        }
        s
    }
    pub fn refuse(&mut self, reason: &'static str, kind: usize, cost: Fixed, purse: Fixed) {
        self.denials += 1;
        if self.first.is_empty() {
            self.first = reason;
            self.kind = kind;
            self.cost = cost.raw();
            self.at = purse.raw();
        }
    }
    #[allow(clippy::too_many_arguments)]
    pub fn finish(
        &self,
        cat: &Catalogue,
        budget: Fixed,
        allocation: Fixed,
        left: Fixed,
        admitted: usize,
        all: usize,
        weight: i64,
        total: i64,
        credit: Fixed,
        starts: Fixed,
        reserve: Fixed,
        dividend: Fixed,
    ) {
        if self.date == 0 {
            return;
        }
        let unmet = (self.demand - admitted as i128).max(0);
        let why = if !self.first.is_empty() {
            self.first
        } else if self.demand == 0 {
            "no_request"
        } else if self.sites == 0 {
            "no_site"
        } else if !budget.is_positive() {
            "no_budget"
        } else if weight == 0 {
            "no_weight"
        } else if unmet == 0 {
            "fulfilled"
        } else if admitted >= self.cap {
            "level_cap"
        } else if all >= super::MAX_PUBLIC_BUILDS {
            "global_cap"
        } else {
            "no_site"
        };
        let name = if self.first.is_empty() {
            "-"
        } else {
            cat.buildings[self.kind].key.as_str()
        };
        writeln!(MONTHS.lock().unwrap(),"{},{},{},{},{},{},{},{},{},{},{},{why},{name},{},{},{},{},{},{},{},{},{},{},{weight},{total},{},{},{},{}",
            self.date,self.area,self.sites,self.levels,self.demand,self.cap,self.tested,admitted,self.denials,unmet,self.exception,
            self.cost,self.at,self.other_fits,self.spent,self.queued,self.waiting,budget.raw(),allocation.raw(),left.raw(),
            credit.raw(),starts.raw(),reserve.raw(),dividend.raw()).unwrap();
    }
}
