//! What only who watched the campaign knows, kept beside its engine save: the treasury's weeks,
//! the economic crisis that opened or closed, the literacy campaign that ended. The save holds
//! none of it, for the simulation forgets it.
//!
//! A small file next to each `.lss` (`world.track`, `points/<id>.track`), tied to that save by the
//! hash of its state. Without it, or with one of another state, the save opens as it always did;
//! failing to write it never fails the save.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use laplace_schelling::StateHash;
use serde::{Deserialize, Serialize};

use crate::budget_weeks::BudgetWeeks;
use crate::campaign_view::CampaignTrack;
use crate::sim::SlumpTrack;

const EXT: &str = "track";

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Watched {
    #[serde(default, with = "shared")]
    pub(crate) weeks: Arc<BudgetWeeks>,
    #[serde(default)]
    pub(crate) slump: SlumpTrack,
    #[serde(default)]
    pub(crate) campaign: CampaignTrack,
}

/// An `Arc` written as what it holds: `serde`'s own needs a feature that changes the whole build.
mod shared {
    use super::*;
    use serde::{Deserializer, Serializer};

    pub fn serialize<T: Serialize, S: Serializer>(x: &Arc<T>, s: S) -> Result<S::Ok, S::Error> {
        T::serialize(x, s)
    }

    pub fn deserialize<'de, T: Deserialize<'de>, D: Deserializer<'de>>(
        d: D,
    ) -> Result<Arc<T>, D::Error> {
        T::deserialize(d).map(Arc::new)
    }
}

/// The same for one that may be missing.
pub(crate) mod shared_option {
    use super::*;
    use serde::{Deserializer, Serializer};

    pub fn serialize<T: Serialize, S: Serializer>(
        x: &Option<Arc<T>>,
        s: S,
    ) -> Result<S::Ok, S::Error> {
        x.as_deref().serialize(s)
    }

    pub fn deserialize<'de, T: Deserialize<'de>, D: Deserializer<'de>>(
        d: D,
    ) -> Result<Option<Arc<T>>, D::Error> {
        Ok(Option::<T>::deserialize(d)?.map(Arc::new))
    }
}

#[derive(Serialize, Deserialize)]
struct Kept {
    hash: StateHash,
    watched: Watched,
}

/// The file beside the engine save `world`.
pub fn beside(world: &Path) -> PathBuf {
    world.with_extension(EXT)
}

impl Watched {
    /// Writes it beside each of `worlds`, saves of the state with this hash.
    pub fn write(self, hash: StateHash, worlds: &[&Path]) -> std::io::Result<()> {
        let kept = Kept {
            hash,
            watched: self,
        };
        let text = ron::to_string(&kept).map_err(std::io::Error::other)?;
        for world in worlds {
            let path = beside(world);
            let tmp = path.with_extension("track-tmp");
            std::fs::write(&tmp, &text)?;
            std::fs::rename(tmp, path)?;
        }
        Ok(())
    }

    /// What was kept beside `world`, whose state has this hash.
    pub fn read(hash: StateHash, world: &Path) -> Option<Self> {
        let text = std::fs::read_to_string(beside(world)).ok()?;
        let kept: Kept = ron::from_str(&text).ok()?;
        (kept.hash == hash).then_some(kept.watched)
    }
}

/// Takes the file of `from` along with its save, or the one `to` had away.
pub(crate) fn carry(from: &Path, to: &Path) {
    let to = beside(to);
    if std::fs::copy(beside(from), &to).is_err() {
        let _ = std::fs::remove_file(to);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_of_another_state_is_left_alone() {
        let dir = std::env::temp_dir().join(format!("bf-watched-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let world = dir.join("world.lss");
        let (a, b) = (StateHash([1; 32]), StateHash([2; 32]));
        Watched::default().write(a, &[&world]).unwrap();
        assert!(Watched::read(a, &world).is_some());
        assert!(Watched::read(b, &world).is_none());
        std::fs::write(beside(&world), "(hash: ").unwrap();
        assert!(Watched::read(a, &world).is_none());
        // A point without the file takes away the one of the state before.
        carry(&dir.join("points.lss"), &world);
        assert!(!beside(&world).exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
