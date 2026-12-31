//! The navy's task forces (MF1–MF6, `docs/war.pt-BR.md`, "Missões da frota"; switch
//! `fleet_missions`), for the war window's "Navy" tab: the ships by type, each task force with
//! its ships of each type, its mission, where it is and its voyage (MF2), and what a mission may
//! name: the zones of the country's ports and its own gateway, each enemy and its gateway, and
//! the enemy's coastal states with the zones of their ports (MF4). Read when the forces or the
//! week change.

use bf_sim::game::GameWorld;
use bf_sim::war::Domain;
use bf_sim::war::catalogue::Military;
use bf_sim::war::sea::{FleetMission, SeaSetup, TaskForce};

/// A task force as the screen shows it: the enemy its mission names, by tag.
#[derive(Clone, Debug, PartialEq)]
pub struct ForceLine {
    pub force: TaskForce,
    /// The ships it has now, by type key.
    pub ships: Vec<(String, i64)>,
    pub enemy: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FleetScreen {
    /// The player's tag.
    pub me: String,
    /// At war with someone: the missions act only at war.
    pub at_war: bool,
    /// A war of the country's began in the last [`NEW_WAR_WEEKS`]: the time to give the task
    /// forces in port a mission.
    pub new_war: bool,
    /// The ships by type key, the most first.
    pub ships: Vec<(String, i64)>,
    pub forces: Vec<ForceLine>,
    /// Zones a mission may name: its ports' and its own gateway, and each enemy's gateway.
    pub zones: Vec<u16>,
    pub own_gateway: Option<u16>,
    /// Each enemy: tag, its gateway zone.
    pub enemies: Vec<(String, Option<u16>)>,
    /// The enemy's coastal states: (state id, owner tag, the zones of its ports).
    pub coast: Vec<(u16, String, Vec<u16>)>,
    /// Zone keys by id (`sea-zone-<key>`), for the names.
    pub zone_keys: Vec<String>,
    /// What it was read from.
    pub signature: Signature,
}

/// The weeks after a declaration while the overview asks for the missions.
const NEW_WAR_WEEKS: i64 = 8;

/// What the navy's screen is read from: the week, the country's wars and its task forces.
pub type Signature = (i64, Vec<u32>, Vec<TaskForce>);

/// The wars of country `c`.
fn wars_of(world: &GameWorld, c: u16) -> impl Iterator<Item = &bf_sim::war::WarOn> {
    let wars = world.war.conflicts.wars.iter();
    wars.filter(move |w| w.side_a.contains(&c) || w.side_b.contains(&c))
}

pub fn signature(world: &GameWorld, c: u16, days: i64) -> Signature {
    (
        days / 7,
        wars_of(world, c).map(|w| w.id).collect(),
        bf_sim::war::sea::forces_of(world, c).cloned().collect(),
    )
}

/// The player's navy, or `None` without the missions, a sea graph or ships.
pub fn read(
    world: &GameWorld,
    me: &str,
    sea: &SeaSetup,
    military: &Military,
    days: i64,
) -> Option<FleetScreen> {
    if !sea.missions {
        return None;
    }
    let ci = world.countries.iter().position(|(_, c)| c.tag == me)?;
    let c = ci as u16;
    let cw = world.war.countries.get(ci)?;
    let mut ships: Vec<(String, i64)> = Vec::new();
    for f in &cw.formations {
        let Some(t) = military.types.get(usize::from(f.unit)) else {
            continue;
        };
        if t.domain != Domain::Sea {
            continue;
        }
        let n = f.elements.to_int_floor();
        match ships.iter_mut().find(|(k, _)| *k == t.key) {
            Some(e) => e.1 += n,
            None => ships.push((t.key.clone(), n)),
        }
    }
    ships.retain(|(_, n)| *n > 0);
    ships.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    let tag = |i: u16| {
        world
            .countries
            .iter()
            .nth(usize::from(i))
            .map_or_else(String::new, |(_, c)| c.tag.clone())
    };
    let d = laplace_schelling::calendar::Date::from_days(days);
    let date = format!("{:04}-{:02}-{:02}", d.year, d.month, d.day);
    let v = bf_sim::war::sea::fleet_view(sea, world, c, &date);
    let enemies: Vec<(String, Option<u16>)> =
        v.gateways.iter().map(|&(e, g)| (tag(e), g)).collect();
    let mut zones: Vec<u16> = v.ports.clone();
    zones.extend(v.own_gateway);
    zones.extend(v.gateways.iter().filter_map(|g| g.1));
    for f in &v.forces {
        zones.extend(f.at);
        zones.extend(f.mission.zone());
    }
    zones.sort_unstable();
    zones.dedup();
    // The enemies' coastal states, with the zones of their ports (MF4).
    let enemy_idx: Vec<u16> = v.gateways.iter().map(|g| g.0).collect();
    let mut coast = Vec::new();
    for r in world
        .econ
        .regions
        .iter()
        .filter(|r| enemy_idx.contains(&r.market))
    {
        let ports: Vec<u16> = sea.graph.ports_of(r.state).iter().map(|p| p.0).collect();
        if !ports.is_empty() {
            coast.push((r.state, tag(r.market), ports));
        }
    }
    let mut of_forces = bf_sim::war::sea::ships_of_forces(military, world, c);
    Some(FleetScreen {
        me: me.to_owned(),
        at_war: !v.gateways.is_empty(),
        new_war: wars_of(world, c).any(|w| {
            let (y, m, day) = w.since;
            let since = laplace_schelling::calendar::Date::new(y, m, day).to_days();
            days - since < NEW_WAR_WEEKS * 7
        }),
        ships,
        forces: v
            .forces
            .into_iter()
            .map(|f| {
                let enemy = match f.mission {
                    FleetMission::Blockade { enemy } | FleetMission::AttackTrade { enemy, .. } => {
                        Some(tag(enemy))
                    }
                    _ => None,
                };
                let ships = of_forces.iter_mut().find(|(id, _)| *id == f.id);
                let ships = ships.map(|(_, s)| std::mem::take(s)).unwrap_or_default();
                ForceLine {
                    ships: ships.into_iter().map(|(k, n)| (k, n as i64)).collect(),
                    force: f,
                    enemy,
                }
            })
            .collect(),
        zones,
        own_gateway: v.own_gateway,
        enemies,
        coast,
        zone_keys: sea.graph.file.zones.iter().map(|z| z.key.clone()).collect(),
        signature: signature(world, c, days),
    })
}

impl FleetScreen {
    /// The task forces in port, or on their way back to it, that a war found without a mission.
    pub fn idle(&self) -> Vec<u16> {
        let waiting = |t: &TaskForce| t.mission == FleetMission::InPort && t.at.is_none();
        let forces = self.forces.iter().map(|f| &f.force);
        let idle = forces.filter(|t| self.new_war && waiting(t));
        idle.map(|t| t.id).collect()
    }

    /// At war only with countries without a coast: no mission reaches them.
    pub fn out_of_reach(&self) -> bool {
        self.at_war && self.enemies.iter().all(|(_, gateway)| gateway.is_none())
    }

    /// The ships of type `key` that no task force but `force` has.
    pub fn free_for(&self, key: &str, force: u16) -> i64 {
        let of = |list: &[(String, i64)]| list.iter().find(|(k, _)| k == key).map_or(0, |x| x.1);
        let others = self.forces.iter().filter(|f| f.force.id != force);
        (of(&self.ships) - others.map(|f| of(&f.ships)).sum::<i64>()).max(0)
    }

    /// The key of zone `id` (1-based), for `sea-zone-<key>`.
    pub fn zone_key(&self, id: u16) -> Option<&str> {
        self.zone_keys
            .get(usize::from(id).checked_sub(1)?)
            .map(String::as_str)
    }
}
