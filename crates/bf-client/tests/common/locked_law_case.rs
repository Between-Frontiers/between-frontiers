//! The folder of the laws with a law the country lacks the technology for: a campaign's snapshot
//! with the lock written into it, since the campaign of the tests runs without `law_needs_tech`.
#![allow(dead_code)]

use std::sync::Arc;

use bf_client::hud::WindowPlace;
use bf_client::laws_view::Catalogue;
use bf_client::screens::Screen;
use bf_client::screens::government::{self, Sources, Tab, Window};
use bf_client::sim::Snapshot;
use bf_client::{App, ledger_view};
use bf_i18n::{I18n, Locale};
use bf_sim::research::Stage;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable, by};

/// The law that waits, its group and the technology it waits for.
pub const LAW: &str = "universal_secondary";
pub const TECH: &str = "mass_schooling";
const STAGE: Stage = Stage::Industrial;

pub struct Locked {
    snap: Snapshot,
    tag: String,
    i18n: I18n,
    data: bf_sim::data::GameData,
    window: Window,
    place: WindowPlace,
    signed: ledger_view::Signed,
    dressed: bool,
    /// What the folder answered so far.
    pub open_technology: Option<String>,
    pub commands: usize,
}

impl Locked {
    /// The folder of `tag` as `app`, in its campaign, last read it, with [`LAW`] locked.
    pub fn new(app: &App, root: &std::path::Path, tag: &str, locale: Locale) -> Self {
        let Screen::Game(game) = &app.screen else {
            panic!("not in a campaign");
        };
        let mut snap = game.snapshot();
        let live = snap.laws.as_mut().expect("the country's laws");
        let laws = Catalogue::shared().expect("the laws");
        let view = laws.country(tag, Some(&**live)).expect("the country");
        let law = (0..view.politics().laws.len())
            .find(|&l| view.law_key(l) == LAW)
            .expect("the law");
        Arc::make_mut(live)
            .locked
            .push((law as u16, TECH.into(), STAGE.key()));
        Self {
            snap,
            tag: tag.into(),
            i18n: I18n::load(&root.join("assets/i18n"), locale).expect("texts"),
            data: bf_sim::data::GameData::load(root).expect("game data"),
            window: Window {
                tab: Tab::Laws,
                ..Default::default()
            },
            place: WindowPlace::default(),
            signed: Default::default(),
            dressed: false,
            open_technology: None,
            commands: 0,
        }
    }

    pub fn draw(&mut self, ui: &mut egui::Ui) {
        // The fonts are there from the next frame on.
        if !std::mem::replace(&mut self.dressed, true) {
            bf_ui_kit::install(ui.ctx());
            ui.ctx().request_repaint();
            return;
        }
        // The whole window, over the margins of the harness, on the colour of the desk.
        let screen = ui.ctx().content_rect();
        let desk = ui.ctx().layer_painter(ui.layer_id());
        desk.rect_filled(screen, 0, egui::Color32::from_rgb(28, 46, 61));
        let res = government::show(
            ui,
            bf_client::hud::FolderRoom::new(screen, 0.0, None),
            Sources {
                i18n: &self.i18n,
                catalogue: &self.data.catalogue,
                world: None,
                snap: &self.snap,
                tag: Some(&self.tag),
                signed: &self.signed,
            },
            &mut self.window,
            &mut self.place,
        );
        self.open_technology = res.open_technology.or(self.open_technology.take());
        self.commands += res.commands.len();
    }
}

/// Presses the first button whose name starts with `part`.
pub fn press(h: &mut Harness<'_, Locked>, part: &str) {
    let find = |h: &Harness<'_, Locked>, act: fn(&egui_kittest::Node<'_>)| {
        let button = by()
            .role(egui::accesskit::Role::Button)
            .label_contains(part);
        let found = h.query_all(button).find(|n| {
            let label = n.accesskit_node().label();
            label.is_some_and(|l| l.starts_with(part))
        });
        act(&found.unwrap_or_else(|| panic!("no button {part:?}")));
    };
    find(h, |n| n.scroll_to_me());
    h.run_steps(20);
    find(h, |n| n.click());
    h.run_steps(8);
}
