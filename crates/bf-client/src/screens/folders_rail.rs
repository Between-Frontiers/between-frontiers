//! The folders standing in a rack at the left edge: an icon for each window of the game, in four
//! groups, which opens it alone over the map.

use bf_i18n::I18n;
use bf_ui_kit::{Icon, dossier};
use egui::{Rect, Ui, Vec2, pos2, vec2};

use super::government::Tab;
use crate::keys::{self, id};

/// What a folder of the rack opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Folder {
    Government(Tab),
    Agendas,
    Economy,
    Research,
    Population,
    /// The war and the influence have no folder in the rack, and open as the others do.
    War,
    Influence,
}

/// The rack from top to bottom: who governs, the money, what is produced, the people and the
/// forces.
pub const GROUPS: [&[Folder]; 4] = [
    &[
        Folder::Government(Tab::Governing),
        Folder::Government(Tab::Laws),
        Folder::Agendas,
    ],
    &[
        Folder::Government(Tab::Budget),
        Folder::Government(Tab::Money),
        Folder::Government(Tab::Ledger),
    ],
    &[
        Folder::Economy,
        Folder::Government(Tab::Works),
        Folder::Government(Tab::Trade),
        Folder::Research,
    ],
    &[Folder::Population, Folder::Government(Tab::Forces)],
];

/// Every folder, those the rack does not hold last.
pub const ALL: [Folder; 14] = [
    Folder::Government(Tab::Governing),
    Folder::Government(Tab::Laws),
    Folder::Agendas,
    Folder::Government(Tab::Budget),
    Folder::Government(Tab::Money),
    Folder::Government(Tab::Ledger),
    Folder::Economy,
    Folder::Government(Tab::Works),
    Folder::Government(Tab::Trade),
    Folder::Research,
    Folder::Population,
    Folder::Government(Tab::Forces),
    Folder::War,
    Folder::Influence,
];

impl Folder {
    /// The command that opens it.
    pub fn command(self) -> &'static str {
        match self {
            Folder::Government(tab) => tab.command(),
            Folder::Agendas => id::JOURNAL,
            Folder::Economy => id::ECONOMY,
            Folder::Research => id::RESEARCH,
            Folder::Population => id::POPULATION,
            Folder::War => id::WAR,
            Folder::Influence => id::INFLUENCE,
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            Folder::Government(tab) => tab.icon(),
            Folder::Agendas => Icon::Book,
            Folder::Economy => Icon::Factory,
            Folder::Research => Icon::Flask,
            Folder::Population => Icon::People,
            Folder::War => Icon::Shield,
            Folder::Influence => Icon::Globe,
        }
    }

    pub fn label_key(self) -> &'static str {
        match self {
            Folder::Government(tab) => tab.label_key(),
            Folder::Agendas => "bar-journal",
            Folder::Economy => "bar-economy",
            Folder::Research => "bar-research",
            Folder::Population => "bar-population-panel",
            Folder::War => "war-title",
            Folder::Influence => "influence-title",
        }
    }

    /// One line on what is in it.
    pub fn tip_key(self) -> &'static str {
        match self {
            Folder::Government(tab) => tab.tip_key(),
            Folder::Agendas => "folder-agendas",
            Folder::Economy => "folder-economy",
            Folder::Research => "folder-research-tip",
            Folder::Population => "folder-population",
            Folder::War => "war-title",
            Folder::Influence => "influence-title",
        }
    }
}

const WIDTH: f32 = 44.0;
/// A folder is as tall as the screen leaves room for, between these.
const TALLEST: f32 = 40.0;
const SHORTEST: f32 = 32.0;
const GAP: f32 = 4.0;
/// Between two groups.
const GROUP_GAP: f32 = 12.0;
/// Between two columns: an open folder is pulled out into it.
const COLUMN_GAP: f32 = dossier::RACK_PULL + GAP;

/// How the rack stands: each folder's place, from the rack's corner, and the size of it all.
#[derive(Clone, Debug, PartialEq)]
pub struct Rack {
    places: Vec<(Folder, Rect)>,
    pub size: Vec2,
}

/// The groups in one column, or in two where the shortest folders do not fit in `room` points of
/// height.
pub fn rack(room: f32) -> Rack {
    let one = [&GROUPS[..]];
    let two = [&GROUPS[..2], &GROUPS[2..]];
    if column(&one, room) >= SHORTEST {
        stand(&one, room)
    } else {
        stand(&two, room)
    }
}

/// The height of a folder for the tallest of `columns` to take `room`.
fn column(columns: &[&[&[Folder]]], room: f32) -> f32 {
    let fit = |groups: &&[&[Folder]]| {
        let folders: usize = groups.iter().map(|g| g.len()).sum();
        let between = (groups.len() - 1) as f32;
        let gaps = GAP * ((folders - groups.len()) as f32) + GROUP_GAP * between;
        (room - gaps) / folders as f32
    };
    columns.iter().map(fit).fold(f32::INFINITY, f32::min)
}

fn stand(columns: &[&[&[Folder]]], room: f32) -> Rack {
    let folder = vec2(
        WIDTH,
        column(columns, room).floor().clamp(SHORTEST, TALLEST),
    );
    let mut places = Vec::new();
    let mut size = Vec2::ZERO;
    for (i, groups) in columns.iter().enumerate() {
        let x = (WIDTH + COLUMN_GAP) * i as f32;
        let mut y = 0.0;
        for (j, group) in groups.iter().enumerate() {
            if j > 0 {
                y += GROUP_GAP - GAP;
            }
            for f in *group {
                places.push((*f, Rect::from_min_size(pos2(x, y), folder)));
                y += folder.y + GAP;
            }
        }
        size = size.max(vec2(x + WIDTH + dossier::RACK_PULL, y - GAP));
    }
    Rack { places, size }
}

/// Draws the rack at `rect`; the folder asked for, if any.
pub fn show(
    ui: &mut Ui,
    rect: Rect,
    i18n: &I18n,
    rack: &Rack,
    open: impl Fn(Folder) -> bool,
) -> Option<Folder> {
    super::mark_frame(ui, rect, "folders");
    let mut asked = None;
    for (folder, at) in &rack.places {
        let at = at.translate(rect.min.to_vec2());
        let name = i18n.tr(folder.label_key());
        let button = dossier::rack_folder(ui, at, folder.icon(), &name, open(*folder));
        let tip = format!(
            "{}\n{}",
            keys::tip(ui.ctx(), &name, folder.command()),
            i18n.tr(folder.tip_key())
        );
        let button = button.on_hover_text(bf_ui_kit::tooltip_text(&tip));
        if keys::pressed(ui, folder.command(), &button) {
            asked = Some(*folder);
        }
    }
    asked
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_window_has_one_folder_and_an_icon_of_its_own() {
        let all: Vec<Folder> = GROUPS.concat();
        assert_eq!(all.len(), Tab::ALL.len() + 4);
        for tab in Tab::ALL {
            assert!(all.contains(&Folder::Government(tab)), "{tab:?}");
        }
        for (i, a) in all.iter().enumerate() {
            for b in &all[i + 1..] {
                assert_ne!(a.icon(), b.icon(), "{a:?} {b:?}");
                assert_ne!(a.command(), b.command(), "{a:?} {b:?}");
            }
        }
    }

    #[test]
    fn the_rack_takes_the_height_it_is_given() {
        let tall = rack(874.0);
        assert_eq!(tall.places[0].1.height(), TALLEST);
        assert_eq!(tall.size.x, WIDTH + dossier::RACK_PULL);
        for room in [334.0, 454.0, 514.0, 694.0, 874.0] {
            let r = rack(room);
            assert_eq!(r.places.len(), 12);
            assert!(r.size.y <= room, "{room}: {:?}", r.size);
            let whole = Rect::from_min_size(egui::Pos2::ZERO, r.size);
            for (i, (f, at)) in r.places.iter().enumerate() {
                assert!(whole.contains_rect(*at), "{room} {f:?}: {at:?}");
                assert!(at.height() >= SHORTEST, "{room} {f:?}: {at:?}");
                for (g, other) in &r.places[i + 1..] {
                    assert!(!at.intersects(*other), "{room}: {f:?} over {g:?}");
                }
            }
        }
        // 1280 × 720, with the strip of the power systems over the map modes: still one column.
        assert_eq!(rack(454.0).size.x, tall.size.x);
        assert!(rack(334.0).size.x > tall.size.x, "two columns");
    }
}
