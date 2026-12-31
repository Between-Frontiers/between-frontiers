//! Design system of Between Frontiers over egui.
//!
//! Screens never call raw egui widgets: they use the components here, which apply the tokens.
//! That keeps egui's global style from leaking from one screen into another.

pub mod ahead;
pub mod areas;
pub mod balance;
pub mod brand;
pub mod build;
pub mod components;
pub mod dossier;
pub mod figures;
pub mod flow;
pub mod icons;
pub mod list;
pub mod methods;
pub mod months;
pub mod notice_stack;
pub mod orders;
pub mod palette;
pub mod polity;
pub mod seals;
pub mod sides;
pub mod sound;
pub mod surface;
pub mod tables;
pub mod texture;
pub mod theme;
pub mod tokens;
pub mod tree;
pub mod trend;
pub mod troops;
pub mod window;
pub mod window_bar;

pub use components::*;
pub use figures::{Fold, Stat, collapse, open_fold, seal};
pub use flow::{Flow, paint_flow};
pub use icons::{
    Icon, close_button, close_mark, fold_mark, icon, icon_button, paint_icon, tool_button,
};
pub use surface::{figure, ink, larger, lettered, on_paper, one_line, roomy, row_height, sized};
pub use theme::install;
pub use trend::Trend;
pub use window::{TitlePath, WindowSize, row2};
