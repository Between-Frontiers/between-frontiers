//! `--levels-out`: on each 1 January, from the start, the levels of every type of industry in every
//! state. The yearly series (`history`) has the levels by country only.

use std::fmt::Write;

use bf_sim::data::GameData;
use bf_sim::game::GameWorld;

const GROUPS: [&str; 3] = ["heavy_industry", "light_industry", "military_industry"];

pub struct Log(String);

impl Default for Log {
    fn default() -> Self {
        Self("year,country,colony,state,building,group,levels,running\n".into())
    }
}

impl Log {
    /// One row by state and type, its methods together. `running` counts each level by the share
    /// of its jobs filled and of its capacity in use.
    pub fn year(&mut self, data: &GameData, w: &GameWorld, year: i32) {
        let tags: Vec<&str> = w.countries.iter().map(|(_, c)| c.tag.as_str()).collect();
        let buildings = &data.catalogue.buildings;
        for r in &w.econ.regions {
            let key = data.map.states.iter().find(|s| s.id == r.state);
            let key = key.map_or("?", |s| s.key.as_str());
            let tag = tags.get(usize::from(r.market)).copied().unwrap_or("?");
            let mut sums = vec![(0i64, 0.0f64); buildings.len()];
            for p in &r.plants {
                let s = &mut sums[usize::from(p.kind)];
                s.0 += p.levels;
                s.1 += p.levels as f64 * p.staffing.to_f64_lossy() * p.utilization.to_f64_lossy();
            }
            for (b, (levels, running)) in buildings.iter().zip(sums) {
                if levels > 0 && GROUPS.contains(&b.group.as_str()) {
                    let _ = writeln!(
                        self.0,
                        "{year},{tag},{},{key},{},{},{levels},{running:.2}",
                        u8::from(r.colony),
                        b.key,
                        b.group
                    );
                }
            }
        }
    }

    pub fn write(&self, path: &str) -> Result<(), String> {
        std::fs::write(path, &self.0).map_err(|e| format!("{path}: {e}"))
    }
}
