//! A campaign being opened: its folder on the desk, with the stages of the work as they are done.
//! Reading the data, the world and the first figures take a thread of their own
//! ([`prepare`]), so the frame goes on being drawn; the stages are the real ones, and nothing
//! says how far along one is.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::{Duration, Instant};

use bf_i18n::Arg;
use bf_sim::game::{GameCommand, Session};
use bf_ui_kit::dossier::{self, Folder, StepMark};
use bf_ui_kit::tokens::space;
use egui::{Rect, Ui, vec2};
use laplace_schelling::save::read_file;

use super::game;
use crate::app::{Shared, Transition};
use crate::points;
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
    /// The first month on a copy, for the accounts the campaign has not closed.
    Month,
    /// The first reading of the figures the screens show.
    Figures,
    /// A new campaign's first save.
    File,
}

impl Stage {
    const NEW: &'static [Self] = &[
        Self::Data,
        Self::World,
        Self::Month,
        Self::Figures,
        Self::File,
    ];
    const SAVED: &'static [Self] = &[Self::Data, Self::Save, Self::Figures];

    /// Its text; done and still to come have their own, `-done` and `-next` after it.
    fn key(self) -> &'static str {
        match self {
            Self::Data => "loading-data",
            Self::World => "loading-world",
            Self::Save => "loading-save",
            Self::Month => "loading-month",
            Self::Figures => "loading-figures",
            Self::File => "loading-file",
        }
    }

    fn of(save: &Save) -> &'static [Self] {
        match saves::world(save) {
            saves::World::New => Self::NEW,
            _ => Self::SAVED,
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
/// country was just chosen). One already played whose world is gone does not open: a new world
/// would take the lost one's place. `at` hears each stage as it begins.
pub fn prepare(
    data_dir: &Path,
    mut save: Save,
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
    // The campaign may have been left with a save still on its way to the disk.
    crate::save_writer::settle(&save.dir).map_err(|e| e.to_string())?;
    let path = save.dir.join(saves::WORLD_FILE);
    let point = match save.back_to.take() {
        Some(id) => {
            let point = points::list(&save).into_iter().find(|p| p.id == id);
            Some(point.ok_or_else(|| format!("no restore point {id}"))?)
        }
        None => None,
    };
    let new = match saves::world(&save) {
        _ if point.is_some() => false,
        saves::World::New => true,
        saves::World::Saved => false,
        saves::World::Missing => return Err(format!("{} is missing", path.display())),
    };
    let root = data_dir.parent().ok_or("data folder has no parent")?;
    let data = saves::game_data(root, &save.meta)?;
    // Read once: it takes seconds on a slow machine.
    let read = data.rules();
    let rules = Some(read.clone());
    done(Stage::Data);

    let mut watched = None;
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
        let from = (point.as_ref()).map_or(path.clone(), |p| points::save_path(&save, &p.id));
        let bytes = read_file(&from).map_err(|e| e.to_string())?;
        let mut session = Session::load(&bytes, 0, rules.clone()).map_err(|e| e.to_string())?;
        watched = crate::watched::Watched::read(session.state_hash(), &from);
        match point {
            // It opened: only now does it take the place of the world of before.
            Some(p) => points::put_back(&mut save, &bytes, &p).map_err(|e| e.to_string())?,
            None => crate::save_writer::read_back(&path, &session),
        }
        // Another country chosen on the campaigns screen ("⋯ → Jogar com outro país").
        if let Some(tag) = &save.meta.player
            && session.player() != Some(tag.as_str())
        {
            session.submit(GameCommand::SwitchCountry { tag: tag.clone() });
        }
        done(Stage::Save);
        session
    };

    // A save opened before its first accounts closed needs them too: there the month is part of
    // the first figures, for the list of stages is written before the save is read.
    at(if new { Stage::Month } else { Stage::Figures });
    let forecast = match &rules {
        Some(r) => crate::forecast::Forecast::of(&session, r)?,
        None => None,
    };
    if new {
        done(Stage::Month);
        at(Stage::Figures);
    }
    let repaint = ctx.clone();
    let extras = crate::sim::Extras {
        diplomacy: data.diplomacy.clone().map(std::sync::Arc::new),
        focus: None,
        draft: None,
        treaty_draft: None,
        build: None,
        trade: None,
        built: 0,
<<<<<<< HEAD
        method: None,
=======
        troops: None,
>>>>>>> ui/troops
        forecast,
        watched,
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
        sim.save(path, save.meta.name.clone())
            .map_err(|e| e.to_string())?;
        save.meta.started = true;
        saves::write(&save).map_err(|e| e.to_string())?;
        done(Stage::File);
    } else if !save.meta.started {
        // A campaign of before the mark. Should this fail, its next save writes it.
        save.meta.started = true;
        let _ = saves::write(&save);
    }
    Ok(Ready {
        save,
        sim,
        rules: read,
        signed,
        took,
    })
}

enum News {
    At(Stage),
    Done(Result<Box<Ready>, String>),
}

/// What the player asked for.
enum Asked {
    New,
    Continue,
    /// Back to a point, by its name.
    Back(String),
}

pub struct State {
    save: Save,
    asked: Asked,
    since: Instant,
    /// For the tests and the prints: the screen stays, at this stage and after this time.
    pub held: Option<(usize, Duration)>,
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
        point: Option<String>,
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
        let stages = Stage::of(&save);
        Self {
            asked: match point {
                Some(name) => Asked::Back(name),
                None if stages == Stage::NEW => Asked::New,
                None => Asked::Continue,
            },
            since: Instant::now(),
            held: None,
            stages,
            save,
            now: 0,
            news,
            drawings,
        }
    }

    /// The end of the work, once there.
    fn hear(&mut self, stopped: impl Fn() -> String) -> Option<Transition> {
        if let Some((stage, _)) = self.held {
            self.now = stage;
            return None;
        }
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
/// As tall as the drawing and the stages ask for.
const FOLDER_H: f32 = 296.0;
const FLAG_H: f32 = 40.0;
/// The drawing of the sheets going into the folder.
const FILING: egui::Vec2 = vec2(136.0, 136.0);
/// A short opening shows no sheet that would only flash: it comes after this time, in this long.
const SHOWN_AFTER: Duration = Duration::from_millis(500);
const SHOWN_IN: Duration = Duration::from_millis(200);
/// From here on, how long it has taken.
const TIMED_AFTER: Duration = Duration::from_secs(3);

/// The line under the country: what was asked for, and the date the campaign stands at.
fn asked(i18n: &bf_i18n::I18n, state: &State) -> String {
    let (key, name) = match &state.asked {
        Asked::New => ("loading-new", &state.save.meta.name),
        Asked::Continue => ("loading-continue", &state.save.meta.name),
        Asked::Back(point) => ("loading-back", point),
    };
    let line = i18n.tr_args(key, &[("name", Arg::String(name.clone()))]);
    let date = crate::text::date_long(i18n, state.save.meta.date);
    // The name a point is offered already ends with its date.
    if name.contains(&date) {
        line
    } else {
        format!("{line} · {date}")
    }
}

pub fn show(state: &mut State, shared: &mut Shared, ui: &mut Ui, rect: Rect) -> Option<Transition> {
    let mut out = state.hear(|| shared.tr("loading-stopped"));
    // The engine tells a damaged file in English; the campaigns have the same cause in words.
    if let Some(Transition::Opened(Err(why))) = &mut out {
        if let Some(id) = &state.save.back_to {
            match saves::readable_file(&points::save_path(&state.save, id)) {
                saves::Readable::Damaged(_) => *why = shared.tr("loading-point-damaged"),
                saves::Readable::Newer { .. } => *why = shared.tr("loading-point-newer"),
                _ => {}
            }
        } else {
            match saves::readable(&state.save) {
                saves::Readable::Damaged(cause) => *why = shared.tr(cause),
                saves::Readable::Missing => *why = shared.tr("saves-cause-missing"),
                _ => {}
            }
        }
    }
    super::backdrop_map(shared, ui, rect, 0.2);
    ui.ctx().request_repaint();
    let taken = state.held.map_or_else(|| state.since.elapsed(), |h| h.1);
    let Some(shown) = taken.checked_sub(SHOWN_AFTER) else {
        return out;
    };
    let shown = shown.div_duration_f32(SHOWN_IN).min(1.0);
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
        ui.multiply_opacity(shown);
        sheet(state, shared, ui, rect, taken);
    });
    out
}

fn sheet(state: &State, shared: &Shared, ui: &mut Ui, rect: Rect, taken: Duration) {
    let folder = Folder::of(super::centered(rect, vec2(FOLDER_W, FOLDER_H)));
    folder.paint(ui);
    super::mark_frame(ui, folder.card, "loading");
    dossier::blank_tab(ui, folder.tabs);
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
                bf_ui_kit::small(ui, &asked(i18n, state));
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
                    let (mark, form) = match k.cmp(&state.now) {
                        std::cmp::Ordering::Less => (StepMark::Done, "-done"),
                        std::cmp::Ordering::Equal => (StepMark::Now, ""),
                        std::cmp::Ordering::Greater => (StepMark::Next, "-next"),
                    };
                    let text = i18n.tr(&format!("{}{form}", stage.key()));
                    dossier::step(ui, &text, mark, time);
                }
                if taken >= TIMED_AFTER {
                    let seconds = Arg::Num(taken.as_secs() as f64);
                    bf_ui_kit::small(ui, &i18n.tr_args("loading-time", &[("seconds", seconds)]));
                }
            });
        });
    });
}
