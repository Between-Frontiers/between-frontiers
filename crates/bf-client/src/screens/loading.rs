//! A campaign being opened: its folder on the desk, with the stages of the work as they are done.
//! Reading the data, the world and the first figures take a thread of their own
//! ([`prepare`]), so the frame goes on being drawn; the stages are the real ones, and nothing
//! says how far along one is.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::{Duration, Instant};

use bf_sim::game::{GameCommand, Session};
use bf_ui_kit::dossier::{self, Folder, StepMark};
use bf_ui_kit::icons::Icon;
use bf_ui_kit::tokens::space;
use egui::{Rect, Ui, vec2};

use super::game;
use crate::app::{Shared, Transition};
use crate::saves::{self, Save};
use crate::sim::SimHandle;

/// The stages of the work, in the order they are done.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// The game's data files.
    Data,
    /// A new world from them.
    World,
    /// The world of a saved campaign, instead.
    Save,
    /// The first reading of the figures the screens show.
    Figures,
    /// A new campaign's first save.
    File,
}

impl Stage {
    const NEW: &'static [Self] = &[Self::Data, Self::World, Self::Figures, Self::File];
    const SAVED: &'static [Self] = &[Self::Data, Self::Save, Self::Figures];

    fn key(self) -> &'static str {
        match self {
            Self::Data => "loading-data",
            Self::World => "loading-world",
            Self::Save => "loading-save",
            Self::Figures => "loading-figures",
            Self::File => "loading-file",
        }
    }

    fn of(save: &Save) -> &'static [Self] {
        if save.dir.join(saves::WORLD_FILE).is_file() {
            Self::SAVED
        } else {
            Self::NEW
        }
    }
}

/// The drawings on the map and the folder of the campaign they belong to.
pub type Drawings = (PathBuf, crate::pen::Pen);

/// What a campaign's screen starts from.
pub struct Ready {
    pub save: Save,
    pub sim: SimHandle,
    pub rules: bf_sim::game::Rules,
    pub signed: crate::ledger_view::Signed,
    /// How long each stage took.
    pub took: Vec<(Stage, Duration)>,
}

/// Opens the campaign's engine save, or starts the simulation when the campaign has none yet (a
/// country was just chosen). `at` hears each stage as it begins.
pub fn prepare(
    data_dir: &Path,
    save: Save,
    ctx: &egui::Context,
    at: impl Fn(Stage),
) -> Result<Ready, String> {
    let mut took: Vec<(Stage, Duration)> = Vec::new();
    let mut since = Instant::now();
    let mut done = |stage| {
        took.push((stage, since.elapsed()));
        since = Instant::now();
    };
    at(Stage::Data);
    let path = save.dir.join(saves::WORLD_FILE);
    let root = data_dir.parent().ok_or("data folder has no parent")?;
    let data = saves::game_data(root, &save.meta)?;
    let rules = Some(data.rules());
    done(Stage::Data);

    let new = !path.is_file();
    let session = if new {
        at(Stage::World);
        let mut session = Session::new(
            data.new_world(),
            save.meta.seed,
            save.meta.date,
            0,
            rules.clone(),
        );
        if let Some(tag) = &save.meta.player {
            session.submit(GameCommand::ChoosePlayer { tag: tag.clone() });
        }
        done(Stage::World);
        session
    } else {
        at(Stage::Save);
        let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
        let mut session = Session::load(&bytes, 0, rules.clone()).map_err(|e| e.to_string())?;
        // Another country chosen on the campaigns screen ("⋯ → Jogar com outro país").
        if let Some(tag) = &save.meta.player
            && session.player() != Some(tag.as_str())
        {
            session.submit(GameCommand::SwitchCountry { tag: tag.clone() });
        }
        done(Stage::Save);
        session
    };

    at(Stage::Figures);
    let repaint = ctx.clone();
    let extras = crate::sim::Extras {
        diplomacy: data.diplomacy.clone().map(std::sync::Arc::new),
        focus: None,
        draft: None,
        treaty_draft: None,
        relations: rules
            .as_ref()
            .filter(|r| r.switches.relations || r.switches.ai_budget)
            .and_then(|_| data.relations_setup())
            .map(|setup| std::sync::Arc::new((setup, data.community_table.clone()))),
    };
    let sim = SimHandle::start(session, rules, extras, move || repaint.request_repaint());
    let signed = crate::ledger_view::signed_1925(&data);
    done(Stage::Figures);

    if new {
        at(Stage::File);
        sim.save(path, save.meta.name.clone())?;
        done(Stage::File);
    }
    Ok(Ready {
        save,
        sim,
        rules: data.rules(),
        signed,
        took,
    })
}

enum News {
    At(Stage),
    Done(Result<Box<Ready>, String>),
}

pub struct State {
    save: Save,
    stages: &'static [Stage],
    now: usize,
    news: Receiver<News>,
    drawings: Option<Drawings>,
}

/// The stack of the loading thread: what the main thread, which used to do this work, has.
const STACK: usize = 8 << 20;

impl State {
    pub fn start(
        shared: &Shared,
        save: Save,
        drawings: Option<Drawings>,
        ctx: &egui::Context,
    ) -> Self {
        let (tell, news) = channel();
        let (dir, ctx, going) = (shared.paths.data.clone(), ctx.clone(), save.clone());
        let work = move || {
            let ready = prepare(&dir, going, &ctx, |stage| {
                let _ = tell.send(News::At(stage));
                ctx.request_repaint();
            });
            let _ = tell.send(News::Done(ready.map(Box::new)));
            ctx.request_repaint();
        };
        // Without the thread its channel closes, and the first frame says so.
        let _ = std::thread::Builder::new()
            .name("loading".into())
            .stack_size(STACK)
            .spawn(work);
        Self {
            stages: Stage::of(&save),
            save,
            now: 0,
            news,
            drawings,
        }
    }

    /// The end of the work, once there.
    fn hear(&mut self, stopped: impl Fn() -> String) -> Option<Transition> {
        loop {
            match self.news.try_recv() {
                Ok(News::At(stage)) => {
                    self.now = self.stages.iter().position(|s| *s == stage).unwrap_or(0);
                }
                Ok(News::Done(ready)) => {
                    return Some(Transition::Opened(ready.map(|ready| {
                        let mut state = game::State::on(*ready);
                        if let Some(drawings) = self.drawings.take() {
                            state.keep_drawings(drawings);
                        }
                        Box::new(state)
                    })));
                }
                Err(TryRecvError::Empty) => return None,
                Err(TryRecvError::Disconnected) => {
                    return Some(Transition::Opened(Err(stopped())));
                }
            }
        }
    }
}

const FOLDER_W: f32 = 600.0;
const FOLDER_H: f32 = 336.0;
const FLAG_H: f32 = 40.0;
/// The drawing of the sheets going into the folder.
const FILING: egui::Vec2 = vec2(168.0, 168.0);

pub fn show(state: &mut State, shared: &mut Shared, ui: &mut Ui, rect: Rect) -> Option<Transition> {
    let out = state.hear(|| shared.tr("loading-stopped"));
    super::backdrop_map(shared, ui, rect, 0.2);
    let folder = Folder::of(super::centered(rect, vec2(FOLDER_W, FOLDER_H)));
    folder.paint(ui);
    super::mark_frame(ui, folder.card, "loading");
    dossier::icon_tab(ui, folder.tabs, Icon::Globe);
    let i18n = &shared.i18n;
    super::region(ui, folder.page(), |ui| {
        ui.spacing_mut().item_spacing.y = space::XXS;
        let country = state.save.meta.player.as_ref().and_then(|tag| {
            let world = shared.world.as_ref()?;
            world.countries.iter().find(|c| c.tag() == tag)
        });
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = space::MD;
            if let Some(country) = country {
                crate::flags::flag(ui, &shared.flags, country, FLAG_H);
            }
            ui.vertical(|ui| {
                let title = country.map_or_else(
                    || state.save.meta.name.clone(),
                    |c| crate::text::country_name(i18n, c.tag()),
                );
                dossier::stamped_title(ui, &title);
                let date = crate::text::date_long(i18n, state.save.meta.date);
                let line = if country.is_some() {
                    format!("{} · {date}", state.save.meta.name)
                } else {
                    date
                };
                bf_ui_kit::small(ui, &line);
            });
        });
        bf_ui_kit::divider(ui);
        bf_ui_kit::gap(ui, space::SM);
        let time = ui.input(|i| i.time);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = space::XL;
            dossier::filing(ui, FILING, time);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = space::SM;
                bf_ui_kit::gap(ui, space::SM);
                for (k, stage) in state.stages.iter().enumerate() {
                    let mark = match k.cmp(&state.now) {
                        std::cmp::Ordering::Less => StepMark::Done,
                        std::cmp::Ordering::Equal => StepMark::Now,
                        std::cmp::Ordering::Greater => StepMark::Next,
                    };
                    dossier::step(ui, &i18n.tr(stage.key()), mark, time);
                }
            });
        });
    });
    ui.ctx().request_repaint();
    out
}
