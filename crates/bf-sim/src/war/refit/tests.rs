//! The change week by week on the real catalogue, without the rest of the world: the men, the
//! equipment and the dates. `tests/generation_choice.rs` runs it in the game.

use std::sync::OnceLock;

use super::*;
use crate::data::GameData;
use crate::war::view::orders_view;

fn formation(elements: i64, classes: &[(u16, i64)]) -> Formation {
    Formation {
        unit: 0,
        generation: 1,
        elements: Fixed::from_int(elements),
        colonial: false,
        called_up: false,
        equipment: vec![(3, Fixed::from_int(elements * 10))],
        training: Fixed::ONE,
        raised: false,
        refit: (classes.iter())
            .map(|&(weeks, n)| Class {
                weeks,
                elements: Fixed::from_int(n),
            })
            .collect(),
    }
}

#[test]
fn a_class_that_ends_joins_the_trained_men_and_takes_its_equipment() {
    let mut c = CountryWar {
        formations: vec![formation(5, &[]), formation(4, &[(1, 1), (9, 3)])],
        ..CountryWar::default()
    };
    finish(&mut c);
    assert_eq!(c.formations[0].elements, Fixed::from_int(6));
    assert_eq!(c.formations[0].equipment, [(3, Fixed::from_int(60))]);
    assert_eq!(c.formations[1].elements, Fixed::from_int(3));
    assert_eq!(c.formations[1].refit.len(), 1);
    assert_eq!(c.formations[1].refit[0].weeks, 8);
}

#[test]
fn losses_come_off_every_class_alike() {
    let mut f = formation(4, &[(5, 2), (9, 6)]);
    settle(&mut f);
    assert_eq!(f.refit[0].elements, Fixed::from_int(1));
    assert_eq!(f.refit[1].elements, Fixed::from_int(3));
}

#[test]
fn a_class_lost_to_the_last_man_leaves_nothing() {
    let mut c = CountryWar {
        formations: vec![formation(0, &[(1, 2)])],
        ..CountryWar::default()
    };
    finish(&mut c);
    finish(&mut c);
    assert!(c.formations.iter().all(|f| f.elements.is_positive()));
}

#[test]
fn the_number_of_an_order_is_never_used_again() {
    let order = |ordered| ForceOrder {
        id: 0,
        unit: "cruiser".into(),
        generation: None,
        colonial: false,
        ordered: Fixed::from_int(ordered),
        delivered: Fixed::ZERO,
        built: Vec::new(),
        buying: Vec::new(),
        stalled: 0,
        replaces: false,
    };
    let mut c = CountryWar::default();
    c.enqueue(order(1));
    c.enqueue(order(2));
    c.queue.pop();
    c.enqueue(order(3));
    assert_eq!(c.queue.iter().map(|o| o.id).collect::<Vec<_>>(), [0, 2]);
}

/// The catalogue, and Brazil able to equip every generation of every type.
fn data() -> &'static (GameData, GameWorld, usize) {
    static DATA: OnceLock<(GameData, GameWorld, usize)> = OnceLock::new();
    DATA.get_or_init(|| {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut d = GameData::load(&root).unwrap_or_else(|e| panic!("{e}"));
        d.enable_forces();
        let mut w = d.new_world();
        let ci = w
            .countries
            .iter()
            .position(|(_, c)| c.tag == "BRA")
            .unwrap();
        for stage in &mut w.research.stage[ci] {
            *stage = crate::research::Stage::Diffused;
        }
        w.war.countries[ci] = CountryWar::default();
        (d, w, ci)
    })
}

/// An order in place of an older ship or aircraft takes no room under a treaty's cap
/// (`arms::cut_orders`, `CapRoom::of`): right only while no generation of a type outside the land
/// is of another category, whatever the good that tells armour.
#[test]
fn no_ship_or_aircraft_changes_category_with_the_generation() {
    let mut mil = Case::mil().clone();
    let goods: std::collections::BTreeSet<u16> = (mil.types.iter())
        .flat_map(|t| &t.generations)
        .flat_map(|g| g.equipment.iter().map(|(good, _)| *good))
        .collect();
    for good in goods {
        mil.armour_good = Some(good);
        for ty in 0..mil.types.len() as u16 {
            let t = &mil.types[usize::from(ty)];
            if t.domain == Domain::Land {
                continue;
            }
            let whole = category_at(&mil, ty, None);
            for g in 0..t.generations.len() as u8 {
                assert_eq!(category_at(&mil, ty, Some(g)), whole, "{} {g}", t.key);
            }
        }
    }
}

/// A run of the change: a type's men by generation, a depot with everything or the money to buy.
struct Case {
    c: CountryWar,
    ty: u16,
    peace: PeaceRules,
    depot: bool,
    money: Fixed,
    composition: Option<(Fixed, Fixed)>,
}

const RICH: i64 = 1_000_000_000;

impl Case {
    /// `held` men (thousandths of an element) of `key` by generation, whole and trained.
    fn new(key: &str, held: &[(u8, i64)]) -> Self {
        let war = data().0.war.as_ref().unwrap();
        let ty = war.military.unit(key).unwrap();
        let formations = (held.iter())
            .map(|&(generation, men)| {
                let elements = Fixed::from_ratio(men, 1000);
                let per = &war.military.spec(ty, usize::from(generation)).equipment;
                Formation {
                    unit: ty,
                    generation,
                    elements,
                    colonial: false,
                    called_up: false,
                    equipment: per.iter().map(|(g, q)| (*g, *q * elements)).collect(),
                    training: Fixed::ONE,
                    raised: true,
                    refit: Vec::new(),
                }
            })
            .collect();
        Self {
            c: CountryWar {
                formations,
                ..CountryWar::default()
            },
            ty,
            peace: war.peace.clone().unwrap(),
            depot: false,
            money: Fixed::from_int(RICH),
            composition: None,
        }
    }

    fn mil() -> &'static Military {
        &data().0.war.as_ref().unwrap().military
    }

    fn ask(&mut self, generation: Option<u8>, pace: Pace) {
        let key = &Self::mil().types[usize::from(self.ty)].key;
        self.c.choice_mut(key).ask = Some((generation, pace));
    }

    /// A week as `Forces::country_week` runs it.
    fn week(&mut self) {
        let (_, world, ci) = data();
        super::super::system::train(Self::mil(), &mut self.c, Fixed::ONE);
        finish(&mut self.c);
        let w = Week {
            rule: self.peace.refit.as_ref().unwrap(),
            mil: Self::mil(),
            peace: &self.peace,
            world,
            ci: *ci,
            date: Date::new(1954, 1, 1),
            prices: &world.econ.markets[*ci].price,
            suspended: false,
        };
        w.read_asks(&mut self.c);
        if self.depot {
            self.c.depot = (0..w.prices.len() as u16)
                .map(|g| (g, Fixed::from_int(1_000_000)))
                .collect();
        }
        w.open(
            &mut self.c,
            self.money,
            self.composition,
            &mut CapRoom::default(),
        );
    }

    fn plan(&self, ask: Option<(Option<u8>, Pace)>) -> Result<Plan, Refusal> {
        let (d, world, ci) = data();
        let mut world = world.clone();
        world.war.countries[*ci] = self.c.clone();
        let _ = d;
        let setup = Setup {
            mil: Self::mil(),
            peace: &self.peace,
            arms: None,
            date: Date::new(1954, 1, 1),
        };
        plan(setup, &world, *ci, self.ty, ask)
    }

    fn men(&self) -> i64 {
        (self.c.formations.iter())
            .map(|f| (f.elements * 1000).to_int_floor())
            .sum()
    }

    fn older(&self, target: u8) -> Fixed {
        left_of(&self.c, self.ty, target)
    }

    fn in_refit(&self) -> Fixed {
        (self.c.formations.iter())
            .filter(|f| !f.refit.is_empty())
            .map(|f| f.elements)
            .sum()
    }

    /// Weeks until the last man enters, and until the last one is ready.
    fn run(&mut self, target: u8) -> (u32, u32) {
        let (mut entered, mut week) = (None, 0);
        loop {
            self.week();
            week += 1;
            assert!(week < 1000, "the change never ends");
            if !self.older(target).is_positive() {
                let e = *entered.get_or_insert(week);
                if !self.in_refit().is_positive() {
                    return (e, week);
                }
            }
        }
    }

    fn goods(&self) -> std::collections::BTreeMap<u16, Fixed> {
        let mut out = std::collections::BTreeMap::new();
        let held = self.c.formations.iter().flat_map(|f| &f.equipment);
        for (g, q) in held.chain(&self.c.depot) {
            *out.entry(*g).or_insert(Fixed::ZERO) += *q;
        }
        out
    }
}

/// The owner's case: Brazil's tanks of 1954, 1,439 men in the first generation and 4,561 in the
/// second. The old rule had men in the first one fifty years later.
#[test]
fn the_tanks_of_1954_end_on_the_date_of_the_preview() {
    for (pace, enter) in [(Pace::Normal, 75), (Pace::Fast, 25)] {
        let mut k = Case::new("armor", &[(0, 1439), (1, 4561)]);
        let men = k.men();
        let plan = k.plan(Some((Some(1), pace))).unwrap();
        k.ask(Some(1), pace);
        let (entered, ready) = k.run(1);
        println!(
            "{pace:?}: entered {entered}, ready {ready}, preview {:?}",
            plan.weeks
        );
        assert!((entered as i64 - enter).abs() <= 1, "{pace:?}: {entered}");
        assert!((ready as i64 - i64::from(plan.weeks.unwrap())).abs() <= 1);
        assert!((k.men() - men).abs() <= 1, "nobody is lost");
        assert_eq!(k.c.formations.len(), 1, "they are one formation again");
        assert!(k.c.choices[0].run.is_none());
    }
}

/// 655 men, alone or in a big type, still go in classes of the least size.
#[test]
fn a_handful_of_men_ends_too() {
    for (rest, most) in [(0, 40), (300_000, 40)] {
        let mut k = Case::new("infantry", &[(0, 655), (1, rest)]);
        k.c.formations.retain(|f| f.elements.is_positive());
        k.ask(Some(1), Pace::Normal);
        let (entered, ready) = k.run(1);
        println!("655 men beside {rest}: entered {entered}, ready {ready}");
        assert!(entered <= most, "{entered} weeks");
    }
}

/// The pace's years bound any size: the whole type entered in them.
#[test]
fn a_whole_army_enters_in_the_years_of_the_pace() {
    for (pace, years) in [(Pace::Normal, 8), (Pace::Fast, 2)] {
        let mut k = Case::new("infantry", &[(0, 300_000)]);
        k.ask(None, pace);
        let newest = Case::mil().types[usize::from(k.ty)].generations.len() as u8 - 1;
        let (entered, _) = k.run(newest);
        assert!(
            (entered as i64 - years * 52).abs() <= 1,
            "{pace:?}: {entered}"
        );
    }
}

/// The first generation goes straight to the third; the men in the change are those the preview
/// says, and lose the part of their training the rule says.
#[test]
fn the_first_goes_straight_to_the_third() {
    let mut k = Case::new("armor", &[(0, 10_000)]);
    let plan = k.plan(Some((Some(2), Pace::Fast))).unwrap();
    k.ask(Some(2), Pace::Fast);
    let mut most = Fixed::ZERO;
    for week in 0..60 {
        k.week();
        assert!(k.c.formations.iter().all(|f| f.generation != 1));
        most = most.max(k.in_refit());
        if week == 0 {
            let f = k.c.formations.iter().find(|f| !f.refit.is_empty()).unwrap();
            assert_eq!(f.training, Fixed::from_ratio(700, 1000));
        }
    }
    println!("at once {most}, preview {}", plan.together);
    assert!((most - plan.together).abs() <= Fixed::from_ratio(1, 10));
}

/// Nothing appears and nothing vanishes: what the new generation does not use is in the depot.
#[test]
fn the_equipment_is_conserved() {
    let mut k = Case::new("armor", &[(0, 2000)]);
    let before = k.goods();
    k.ask(Some(2), Pace::Fast);
    for _ in 0..120 {
        k.week();
    }
    for (g, q) in k.goods() {
        assert!(
            (q - before.get(&g).copied().unwrap_or(Fixed::ZERO)).abs() < Fixed::from_ratio(1, 1000),
            "good {g}"
        );
    }
}

/// Held: no class opens, and the one under way ends.
#[test]
fn holding_only_opens_no_more_classes() {
    let mut k = Case::new("armor", &[(0, 5000)]);
    k.ask(Some(1), Pace::Fast);
    for _ in 0..5 {
        k.week();
    }
    k.ask(Some(1), Pace::Hold);
    k.week();
    let (old, under) = (k.older(1), k.in_refit());
    assert!(old.is_positive() && under.is_positive());
    for _ in 0..30 {
        k.week();
    }
    assert_eq!(k.older(1), old);
    assert!(!k.in_refit().is_positive());
    assert_eq!(k.c.choices[0].blocked, Some(Block::Held));
}

/// A class that began ends in its generation; the new choice counts the type again.
#[test]
fn a_new_choice_holds_for_the_next_classes() {
    let mut k = Case::new("armor", &[(0, 5000)]);
    k.ask(Some(1), Pace::Fast);
    for _ in 0..5 {
        k.week();
    }
    k.ask(Some(2), Pace::Fast);
    k.week();
    let of = |k: &Case, g: u8| -> Fixed {
        (k.c.formations.iter())
            .filter(|f| f.generation == g && !f.refit.is_empty())
            .map(|f| f.elements)
            .sum()
    };
    assert!(of(&k, 1).is_positive() && of(&k, 2).is_positive());
    k.run(2);
    assert_eq!(k.c.formations.len(), 1);
    assert_eq!(k.c.formations[0].generation, 2);
}

/// Without money no class enters, unless the depot has the equipment.
#[test]
fn the_depot_pays_what_the_budget_does_not() {
    let mut k = Case::new("armor", &[(0, 5000)]);
    k.money = Fixed::ZERO;
    k.ask(Some(1), Pace::Fast);
    k.week();
    assert!(!k.in_refit().is_positive());
    assert_eq!(k.c.choices[0].blocked, Some(Block::Money));
    k.depot = true;
    k.week();
    assert!(k.in_refit().is_positive());
    assert_eq!(k.c.choices[0].blocked, None);
}

/// The composition the player fixed has no room on tracks: the mechanized stay on wheels, and the
/// reason is said.
#[test]
fn a_fixed_composition_stops_the_tracks() {
    let mut k = Case::new("mechanized", &[(0, 5000)]);
    k.composition = Some((Fixed::ZERO, Fixed::ZERO));
    k.ask(Some(1), Pace::Fast);
    k.week();
    assert!(!k.in_refit().is_positive());
    assert_eq!(k.c.choices[0].blocked, Some(Block::Composition));
}

/// What the command and the preview refuse.
#[test]
fn what_is_refused() {
    let k = Case::new("armor", &[(0, 1000), (1, 1000)]);
    let ask = |k: &Case, g| k.plan(Some((Some(g), Pace::Normal))).map(|_| ());
    assert_eq!(ask(&k, 0), Err(Refusal::Older));
    assert_eq!(ask(&k, 9), Err(Refusal::Unknown));
    assert_eq!(ask(&k, 1), Ok(()));
    let missiles = Case::new("ballistic_missile", &[]);
    assert_eq!(ask(&missiles, 0), Err(Refusal::NoRefit));
    let mut off = Case::new("armor", &[(0, 1000)]);
    off.peace.refit = None;
    assert_eq!(ask(&off, 1), Err(Refusal::Off));
    let mut ships = Case::new("destroyer", &[(0, 9000)]);
    assert_eq!(ask(&ships, 1), Ok(()));
    ships.peace.aging = None;
    assert_eq!(ask(&ships, 1), Err(Refusal::NoRefit));
}

/// The preview of a new element costs what the screen of the orders says.
#[test]
fn the_preview_costs_what_the_order_says() {
    let (d, world, ci) = data();
    let war = d.war.as_ref().unwrap();
    let prices = &world.econ.markets[*ci].price;
    let v = orders_view(
        world,
        &d.catalogue,
        &war.military,
        war.peace.as_ref().unwrap(),
        *ci,
        false,
    )
    .unwrap();
    for o in &v.offers {
        let g = o.generation.unwrap();
        assert_eq!(
            equipment_cost(&war.military, prices, o.unit, None, g),
            o.equipment
        );
    }
}

/// The fast pace at sea: half of the older ships ordered each January, and each one that arrives
/// takes the oldest out.
#[test]
fn ships_are_replaced_one_for_one() {
    let mut k = Case::new("destroyer", &[(0, 9000)]);
    let (_, world, ci) = data();
    k.ask(Some(1), Pace::Fast);
    let peace = k.peace.clone();
    let w = Week {
        rule: peace.refit.as_ref().unwrap(),
        mil: Case::mil(),
        peace: &peace,
        world,
        ci: *ci,
        date: Date::new(1954, 1, 1),
        prices: &world.econ.markets[*ci].price,
        suspended: false,
    };
    w.read_asks(&mut k.c);
    w.hasten(&mut k.c);
    assert_eq!(k.c.queue.len(), 1);
    assert_eq!(k.c.queue[0].ordered, Fixed::from_int(5));
    assert!(k.c.queue[0].replaces);
    // Five arrive.
    join_formation(
        &mut k.c,
        (k.ty, 1, false, false),
        Fixed::from_int(5),
        Fixed::ZERO,
        Vec::new(),
    );
    k.c.queue.clear();
    replaced(Case::mil(), &mut k.c, k.ty, 1, Fixed::from_int(5));
    assert_eq!(standing(&k.c, k.ty), Fixed::from_int(9));
    assert_eq!(k.older(1), Fixed::from_int(4));
    assert_eq!(k.c.choices[0].renewed, Fixed::from_int(5));
    // The next January orders the rest, and no more.
    w.hasten(&mut k.c);
    w.hasten(&mut k.c);
    let ordered: Fixed = k.c.queue.iter().map(|o| o.ordered).sum();
    assert_eq!(ordered, Fixed::from_int(4));
}
