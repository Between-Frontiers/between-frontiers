//! What a component or a screen asks to be heard. The kit knows no audio: the request waits in
//! egui's memory until the client takes it at the end of the frame.

use egui::{Context, Id};

/// A sound of the desk, the one that wins a shared frame first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Cue {
    /// A war or a demand against the player, or news that asks for a look.
    Alert,
    /// A folder is opened on the table.
    FolderOpen,
    /// The last folder is closed.
    FolderClose,
    /// Another folder or tab, with one already open.
    Tab,
    /// A sheet laid on the table: a country's or a state's.
    Sheet,
}

impl Cue {
    pub const ALL: [Cue; 5] = [
        Cue::Alert,
        Cue::FolderOpen,
        Cue::FolderClose,
        Cue::Tab,
        Cue::Sheet,
    ];
}

fn slot() -> Id {
    Id::unique("bf-sound-cues")
}

/// Asks for a sound in this frame.
pub fn ask(ctx: &Context, cue: Cue) {
    ctx.data_mut(|d| d.get_temp_mut_or_default::<Vec<Cue>>(slot()).push(cue));
}

/// What was asked since the last call, for the one who plays it.
pub fn take(ctx: &Context) -> Vec<Cue> {
    ctx.data_mut(|d| d.remove_temp::<Vec<Cue>>(slot()))
        .unwrap_or_default()
}
