//! Application shell: shared resources and the screen state machine.

use bf_i18n::{I18n, Locale};
use egui::{Rect, Ui};

use crate::map::banks::Banks;
use crate::map::canals::Canal;
use crate::map::cities::{Cities, CityDef, Rivers};
use crate::map::ground::Ground;
use crate::map::landmark::{Models, MonumentsFile};
use crate::map::state_borders::StateBorders;
use crate::map::theatres::Layer;
use crate::map::vector::{self, Buffers, Mesh};
use crate::map::{MapData, MapView, gpu::MapGpu, read_ids};
use crate::paths::Paths;
use crate::saves::{self, Save};
use crate::screens::{self, Screen};
use crate::settings::Settings;
use crate::world::World;

/// Everything the screens share.
pub struct Shared {
    pub paths: Paths,
    pub settings: Settings,
    pub i18n: I18n,
    pub world: Option<World>,
    pub map: Option<MapData>,
    pub map_view: Option<MapView>,
    pub flags: crate::flags::Flags,
    /// Why the map or the scenario could not load; screens that need them show it.
    pub load_error: Option<String>,
    pub saves: Vec<Save>,
    /// The player's HUD layout, from the config folder.
    pub hud: crate::hud::Hud,
    /// Commands, the player's keys and key tips.
    pub keys: crate::keys::Keys,
    /// The keyboard editor, while it is open over the settings.
    pub key_editor: Option<crate::screens::keys_editor::State>,
    /// A scale change waiting for the player to keep it.
    pub scale_trial: Option<crate::ui_scale::Trial>,
    /// A window change waiting for the player to keep it, and the window to apply next frame.
    pub display_trial: Option<crate::display::Trial>,
    pub display_dirty: bool,
    /// A campaign was just started from the country choice and the key tips have never lit by
    /// themselves: they light once the map is in.
    pub first_tips: bool,
    /// The sea lens' layer, read the first time the lens opens (an error says why it could not),
    /// and its overlay on the GPU.
    pub sea: Option<Result<std::sync::Arc<crate::map::sea::SeaLayer>, String>>,
    pub sea_texture: Option<Vec<(egui::TextureHandle, egui::Rect)>>,
    /// The routes of the trade on the sea lens, with the thread that looks for their ways.
    pub trade_routes: Option<crate::map::trade_routes::TradeRoutes>,
    /// The map's owners changed (a border operation): the GPU side is built again next frame.
    pub map_gpu_dirty: bool,
    toast: Option<(String, f64)>,
}

impl Shared {
    pub fn tr(&self, id: &str) -> String {
        self.i18n.tr(id)
    }

    /// The map's owners, colours, borders and flags again, after the world's owners changed.
    pub fn rebuild_map(&mut self, ctx: &egui::Context) {
        let Some(world) = &self.world else { return };
        if let Some(map) = &mut self.map {
            map.rebuild_owners(world);
            if let Some(view) = &mut self.map_view {
                let lens = crate::map::lens::Lens::Political;
                view.set_palette(crate::map::lens::palette(world, lens, 0));
            }
        }
        self.flags = crate::flags::Flags::load(ctx, &self.paths.assets.join("flags"), world);
        self.map_gpu_dirty = true;
        self.name_newborn();
    }

    /// Gives the countries history did not make their names, in the language in use.
    fn name_newborn(&mut self) {
        let Some(world) = &self.world else { return };
        for (tag, n) in world.newborn_names(&self.i18n) {
            self.i18n
                .name_country(&tag, &n.name, &n.article, &n.capital);
        }
    }

    pub fn refresh_saves(&mut self) {
        self.saves = saves::list(&self.paths.saves());
    }

    pub fn set_locale(&mut self, locale: Locale) {
        match load_i18n(&self.paths, locale) {
            Ok(i18n) => {
                self.i18n = i18n;
                self.name_newborn();
                self.settings.locale = locale.code().to_owned();
                self.persist_settings();
            }
            Err(e) => log(&format!("language {locale}: {e}")),
        }
    }

    /// The interface scale the player chose.
    pub fn scale_choice(&self) -> crate::ui_scale::Choice {
        crate::ui_scale::Choice::of(self.settings.ui_scale, self.settings.ui_stream)
    }

    /// Applies a scale at once, on trial: it goes back after a few seconds unless kept (a
    /// command calls this).
    pub fn try_scale(&mut self, choice: crate::ui_scale::Choice, now: f64) {
        let previous = match self.scale_trial {
            Some(t) => t.previous,
            None => self.scale_choice(),
        };
        if choice == previous {
            self.scale_trial = None;
        } else {
            self.scale_trial = Some(crate::ui_scale::Trial {
                previous,
                deadline: now + crate::ui_scale::TRIAL_SECONDS,
            });
        }
        (self.settings.ui_scale, self.settings.ui_stream) = choice.store();
        if self.scale_trial.is_none() {
            self.persist_settings();
        }
    }

    /// Keeps the scale on trial and writes it.
    pub fn keep_scale(&mut self) {
        self.scale_trial = None;
        self.persist_settings();
    }

    /// Puts back the scale that was in use before the trial.
    pub fn revert_scale(&mut self) {
        if let Some(t) = self.scale_trial.take() {
            (self.settings.ui_scale, self.settings.ui_stream) = t.previous.store();
        }
    }

    /// One step up (`+1`) or down from the scale in use now (a command calls this).
    pub fn step_scale(&mut self, ppp: f32, dir: i32, now: f64) {
        self.try_scale(crate::ui_scale::step(ppp, dir), now);
    }

    /// Switches the stream interface on (full HD) or back to the automatic scale (a command
    /// calls this).
    pub fn toggle_stream_scale(&mut self, now: f64) {
        use crate::ui_scale::{Choice, StreamTarget};
        let next = match self.scale_choice() {
            Choice::Stream(_) => Choice::Auto,
            _ => Choice::Stream(StreamTarget::Hd),
        };
        self.try_scale(next, now);
    }

    /// Applies a window at once, on trial: it goes back after a few seconds unless kept.
    pub fn try_display(&mut self, d: crate::display::Display, now: f64) {
        let previous = self
            .display_trial
            .map_or(self.settings.display, |t| t.previous);
        self.display_trial = (d != previous).then_some(crate::display::Trial {
            previous,
            deadline: now + crate::display::TRIAL_SECONDS,
        });
        self.settings.display = d;
        self.display_dirty = true;
        if self.display_trial.is_none() {
            self.persist_settings();
        }
    }

    /// Keeps the window on trial and writes it.
    pub fn keep_display(&mut self) {
        self.display_trial = None;
        self.persist_settings();
    }

    /// Puts back the window that was in use before the trial.
    pub fn revert_display(&mut self) {
        if let Some(t) = self.display_trial.take() {
            self.settings.display = t.previous;
            self.display_dirty = true;
        }
    }

    /// Full screen on or off (F11, Alt+Enter): applied and written at once, as a key the player
    /// pressed on purpose; off goes back to the windowed mode.
    pub fn toggle_fullscreen(&mut self) {
        use crate::display::Mode;
        self.display_trial = None;
        self.settings.display.mode = if self.settings.display.mode == Mode::Fullscreen {
            Mode::Windowed
        } else {
            Mode::Fullscreen
        };
        self.display_dirty = true;
        self.persist_settings();
    }

    pub fn persist_settings(&self) {
        // A scale or a window on trial is not written until kept.
        let mut settings = self.settings.clone();
        if let Some(t) = self.scale_trial {
            (settings.ui_scale, settings.ui_stream) = t.previous.store();
        }
        if let Some(t) = self.display_trial {
            settings.display = t.previous;
        }
        if let Err(e) = settings.save(&self.paths.settings_file()) {
            log(&format!("settings: {e}"));
        }
    }

    /// Writes the HUD layout to the config folder.
    pub fn persist_hud(&self) {
        if let Err(e) = self.hud.layout.save(&crate::hud::file(&self.paths.config)) {
            log(&format!("hud layout: {e}"));
        }
    }

    pub fn toast(&mut self, text: String, now: f64) {
        self.toast = Some((text, now + 2.5));
    }

    /// The notice on screen. It is painted, not laid out, so the tests read it here.
    pub fn toasted(&self) -> Option<&str> {
        self.toast.as_ref().map(|t| t.0.as_str())
    }
}

fn load_i18n(paths: &Paths, locale: Locale) -> Result<I18n, bf_i18n::LoadError> {
    I18n::load(&paths.assets.join("i18n"), locale)
}

fn log(msg: &str) {
    eprintln!("between-frontiers: {msg}");
}

/// Screen changes requested by a screen.
pub enum Transition {
    Menu,
    Settings,
    Saves,
    /// Choose the country of a new campaign.
    Pick(Save),
    /// Choose another country to play in a saved campaign (the campaigns' "⋯" menu, or the game
    /// when the player's country no longer exists).
    SwitchCountry(Save),
    /// Open a campaign.
    Game(Save),
    /// Open a campaign on one of its points, by the name the player knows it by.
    Point(Save, String),
    /// The campaign being loaded is ready, or could not be opened.
    Opened(Result<Box<screens::game::State>, String>),
    Quit,
}

pub struct App {
    pub shared: Shared,
    pub screen: Screen,
    pub sound: crate::sound::Mixer,
    /// The system leaves the window's bar to the game ([`crate::window_bar`]).
    pub own_bar: bool,
    /// The system took the pointer to move or resize the window, and will not say it was let go.
    let_go: bool,
    leaving: Leaving,
}

/// The window asked to close.
#[derive(Default)]
enum Leaving {
    #[default]
    No,
    /// The campaign could not be written, for this reason: the player says what to do.
    Asks(String),
    /// The player closes without writing it.
    Anyway,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, paths: Paths) -> Self {
        bf_ui_kit::install(&cc.egui_ctx);
        let settings = Settings::load(&paths.settings_file());
        let i18n = load_i18n(&paths, settings.locale())
            .or_else(|_| load_i18n(&paths, Locale::PtBr))
            .unwrap_or_else(|e| {
                log(&format!("i18n: {e}"));
                I18n::from_sources(Locale::PtBr, []).expect("empty bundle")
            });

        let paths_config = paths.config.clone();
        let (keys, notes) = crate::keys::Keys::load(Some(paths.keys_file()));
        for n in notes {
            log(&n);
        }
        let mut shared = Shared {
            keys,
            key_editor: None,
            paths,
            settings,
            i18n,
            world: None,
            map: None,
            map_view: None,
            flags: Default::default(),
            load_error: None,
            saves: Vec::new(),
            hud: crate::hud::Hud::new(crate::hud::Layout::load(&crate::hud::file(&paths_config))),
            scale_trial: None,
            display_trial: None,
            // The window opens as saved (`main.rs` builds the viewport from the settings): no
            // command at the first frame, which would also resize a test harness.
            display_dirty: false,
            first_tips: false,
            sea: None,
            sea_texture: None,
            trade_routes: None,
            map_gpu_dirty: false,
            toast: None,
        };
        shared.refresh_saves();
        match load_world(&shared.paths) {
            Ok((world, map, mesh, cities)) => {
                if let Some(rs) = &cc.wgpu_render_state {
                    let gpu = {
                        let vector = mesh.map(|m| Buffers::new(&rs.device, &rs.queue, m));
                        MapGpu::new(&rs.device, &rs.queue, rs.target_format, &map, vector)
                    };
                    rs.renderer.write().callback_resources.insert(gpu);
                }
                let mut view = MapView::new(&map);
                view.show_labels = shared.settings.map_labels;
                view.relief_strength = if shared.settings.map_relief { 1.0 } else { 0.0 };
                view.ground = shared.settings.map_ground;
                view.vector = shared.settings.map_vector;
                view.table = shared.settings.map_table;
                view.tilt = shared.settings.map_tilt;
                view.cities = cities;
                shared.map_view = Some(view);
                shared.flags = crate::flags::Flags::load(
                    &cc.egui_ctx,
                    &shared.paths.assets.join("flags"),
                    &world,
                );
                shared.map = Some(map);
                shared.world = Some(world);
            }
            Err(e) => {
                log(&e);
                shared.load_error = Some(e);
            }
        }
        let sound = crate::sound::Mixer::new(crate::sound::output(&shared.paths.assets));
        Self {
            shared,
            screen: Screen::Menu,
            sound,
            own_bar: crate::window_bar::left_to_us(),
            let_go: false,
            leaving: Leaving::No,
        }
    }

    /// The map without the choices and the owners of the campaign being left.
    fn clear_desk(&mut self, ctx: &egui::Context) {
        let shared = &mut self.shared;
        if let Some(view) = &mut shared.map_view {
            view.camera = None;
            view.selected_owner = None;
            view.selected_state = None;
        }
        if let Some(routes) = &mut shared.trade_routes {
            routes.forget();
        }
        // Outside a campaign the scenario's figures stand; a campaign reads its own again.
        let owners_changed = shared
            .world
            .as_ref()
            .is_some_and(|w| w.owners_seen != 0 || w.countries.len() != w.scenario_countries);
        if let Some(world) = &mut shared.world {
            world.clear_live();
            world.reset_owners();
        }
        if owners_changed {
            shared.rebuild_map(ctx);
        }
    }

    /// Opens a campaign behind the loading screen: the work goes to a thread of its own and the
    /// frame goes on being drawn. `point` is the name of the point it goes back to, if it does.
    pub fn load(&mut self, save: Save, point: Option<String>, ctx: &egui::Context) {
        self.clear_desk(ctx);
        // The campaign being left goes first: two worlds need not fit in memory.
        let drawings = match std::mem::replace(&mut self.screen, Screen::Menu) {
            Screen::Game(mut old) => Some(old.take_drawings()),
            _ => None,
        };
        let state = screens::loading::State::start(&self.shared, save, point, drawings, ctx);
        self.screen = Screen::Loading(Box::new(state));
    }

    /// Changes the screen at once; a campaign is loaded before it returns (tests, tools).
    pub fn apply(&mut self, transition: Transition, ctx: &egui::Context) {
        self.clear_desk(ctx);
        let shared = &mut self.shared;
        self.screen = match transition {
            Transition::Menu => {
                shared.refresh_saves();
                Screen::Menu
            }
            Transition::Settings => {
                let back = std::mem::replace(&mut self.screen, Screen::Menu);
                Screen::Settings(Box::new(back))
            }
            Transition::Saves => {
                shared.refresh_saves();
                Screen::Saves(Box::new(screens::saves::State::new(shared)))
            }
            Transition::Pick(save) => Screen::Pick(screens::pick::State::new(save)),
            Transition::SwitchCountry(save) => {
                let state = screens::pick::State::switching(save, shared);
                shared.rebuild_map(ctx);
                Screen::Pick(state)
            }
            Transition::Game(save) | Transition::Point(save, _) => {
                let opened = screens::game::State::new(shared, save, ctx).map(|mut state| {
                    // Another point of the same campaign: the drawings on the map stay.
                    if let Screen::Game(old) = &mut self.screen {
                        state.keep_drawings(old.take_drawings());
                    }
                    Box::new(state)
                });
                opened_screen(shared, opened, ctx)
            }
            Transition::Opened(opened) => opened_screen(shared, opened, ctx),
            Transition::Quit => {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                return;
            }
        };
    }

    /// What the frame asked to be heard, or changed on the desk. Nothing in the background.
    fn play_sounds(&mut self, ctx: &egui::Context) {
        let mut asked = bf_ui_kit::sound::take(ctx);
        if let Screen::Game(state) = &mut self.screen {
            asked.extend(state.sounds());
        }
        let (now, focused) = ctx.input(|i| (i.time, i.focused));
        if focused {
            let amplitude = crate::sound::effects_amplitude(&self.shared.settings);
            self.sound.frame(&asked, now, amplitude);
        }
    }

    fn paint_toast(&mut self, ui: &Ui, screen: Rect) {
        let now = ui.input(|i| i.time);
        let Some((text, until)) = &self.shared.toast else {
            return;
        };
        if now > *until {
            self.shared.toast = None;
            return;
        }
        ui.ctx().request_repaint();
        let painter = ui.painter();
        let galley = painter.layout_no_wrap(
            text.clone(),
            bf_ui_kit::theme::sans_medium(bf_ui_kit::tokens::size::BODY),
            bf_ui_kit::tokens::color::TEXT,
        );
        let r = Rect::from_center_size(
            egui::pos2(screen.center().x, screen.bottom() - 64.0),
            galley.size() + egui::vec2(36.0, 20.0),
        );
        painter.rect(
            r,
            bf_ui_kit::tokens::radius::MD,
            bf_ui_kit::tokens::color::SURFACE_RAISED,
            egui::Stroke::new(1.0, bf_ui_kit::tokens::color::ACCENT.gamma_multiply(0.6)),
            egui::StrokeKind::Inside,
        );
        painter.galley(
            r.center() - galley.size() / 2.0,
            galley,
            bf_ui_kit::tokens::color::TEXT,
        );
    }
}

/// A data file that may not exist yet; a file that exists but does not parse is logged.
fn read_optional<T: serde::de::DeserializeOwned>(path: &std::path::Path) -> Option<T> {
    let text = std::fs::read_to_string(path).ok()?;
    match ron::from_str(&text) {
        Ok(v) => Some(v),
        Err(e) => {
            log(&format!("{}: {e}", path.display()));
            None
        }
    }
}

/// The cities and the landmarks; without their files the map goes without them.
fn load_cities(paths: &Paths, rivers: Rivers, world: &mut World) -> Cities {
    let (models, wrong) = Models::load(&paths.assets.join("map/models"));
    for e in wrong {
        log(&e);
    }
    let defs: Vec<CityDef> = read_optional(&paths.data.join("map/cities.ron")).unwrap_or_default();
    let people = read_optional(&paths.data.join("scenario/1925/population.ron"));
    world.places = crate::newborn::places(people.as_ref(), &defs);
    let mut cities = Cities::new(defs, rivers, models, world);
    if let Some(file) = read_optional::<MonumentsFile>(&paths.data.join("history/monuments.ron")) {
        world.monuments.clone_from(&file.monuments);
        cities.add_all(file.monuments, world);
    }
    cities
}

type Loaded = (World, MapData, Option<Mesh>, Cities);

fn load_world(paths: &Paths) -> Result<Loaded, String> {
    let map_dir = paths.assets.join("map");
    let mut world = World::load(
        &map_dir.join("provinces.ron"),
        &paths.data.join("scenario/1925/countries.ron"),
    )
    .map_err(|e| e.to_string())?;
    let (w, h, ids) = read_ids(&map_dir.join("provinces.png")).map_err(|e| e.to_string())?;
    if (w, h) != (world.map.meta.width, world.map.meta.height) {
        return Err(format!(
            "provinces.png is {w}×{h}, provinces.ron says {}×{}",
            world.map.meta.width, world.map.meta.height
        ));
    }
    world.locate_capitals(&ids);
    let mut rivers = crate::map::cities::Rivers::default();
    let scenario = paths.data.join("scenario/1925");
    let deposits = read_optional(&scenario.join("deposits.ron"));
    let land = read_optional(&scenario.join("land.ron"));
    world.attach_resources(deposits, land);
    world.candidates = read_optional::<bf_sim::borders::CandidatesFile>(
        &paths.data.join("borders/candidates.ron"),
    )
    .map(|f| f.countries)
    .unwrap_or_default();
    world.clauses = read_optional(&paths.data.join("diplomacy/clauses.ron"));
    if let Err(e) = world.load_theatres(&paths.data.join("map/theatres.ron")) {
        log(&format!("{e}; the map goes without theatres"));
    }
    let relief = crate::map::Relief::load(&map_dir.join("relief.png"))
        .unwrap_or_else(crate::map::Relief::flat);
    let mut map = MapData::build(&world, w, h, ids, relief);
    match crate::map::forest::Forest::load(
        &map_dir.join("forest.png"),
        &world,
        w,
        h,
        &map.ids,
        &map.state_of,
    ) {
        Ok(f) => map.forest = Some(f),
        Err(e) => log(&format!("forest.png: {e}; the map goes without woods")),
    }
    let mesh = match load_vector(&map_dir.join("provinces.arcs"), &map) {
        Ok((v, mut mesh, arcs)) => {
            map.vector = Some(v);
            map.theatres = Layer::new(&world, &map, Some(&arcs));
            map.borders = Some(StateBorders::new(&map.state_of, &arcs));
            let canals: Vec<Canal> =
                read_optional(&paths.data.join("map/canals.ron")).unwrap_or_default();
            let file = map_dir.join("rivers.arcs");
            if let Err(e) =
                add_rivers(&file, &canals, &world, &mut map, &mut mesh).map(|r| rivers = r)
            {
                log(&format!("rivers.arcs: {e}; the map goes without rivers"));
            }
            Some(mesh)
        }
        Err(e) => {
            log(&format!("provinces.arcs: {e}; the borders stay in steps"));
            map.theatres = Layer::new(&world, &map, None);
            None
        }
    };
    let cities = load_cities(paths, rivers, &mut world);
    Ok((world, map, mesh, cities))
}

fn load_vector(
    path: &std::path::Path,
    map: &MapData,
) -> Result<(vector::VectorMap, Mesh, bf_map::Arcs), String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let arcs = bf_map::Arcs::from_bytes(&bytes).map_err(|e| e.to_string())?;
    if (arcs.width, arcs.height, u32::from(arcs.provinces))
        != (map.width, map.height, map.province_count)
    {
        return Err("made for another map".into());
    }
    let (map, mesh) = vector::build(&arcs)?;
    Ok((map, mesh, arcs))
}

fn add_rivers(
    path: &std::path::Path,
    canals: &[Canal],
    world: &World,
    map: &mut MapData,
    mesh: &mut Mesh,
) -> Result<Rivers, String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let mut rivers = bf_map::Arcs::from_bytes(&bytes).map_err(|e| e.to_string())?;
    if (rivers.width, rivers.height) != (map.width, map.height) {
        return Err("made for another map".into());
    }
    crate::map::canals::add(&mut rivers, canals, &world.map.meta);
    Mesh::round_courses(&mut rivers);
    let banks = Banks::build(world, &rivers, map.width, &map.ids, &map.state_of);
    mesh.add_rivers(&rivers, &banks)?;
    // The farms by the rivers are no longer spread over the land.
    map.ground = Ground::build(
        world,
        map.width,
        map.height,
        &map.ids,
        &map.state_of,
        &banks.placed,
    );
    Ok(Rivers::new(&rivers))
}

/// The campaign's screen, or the campaigns with the cause when it could not be opened.
fn opened_screen(
    shared: &mut Shared,
    opened: Result<Box<screens::game::State>, String>,
    ctx: &egui::Context,
) -> Screen {
    match opened {
        Ok(state) => Screen::Game(state),
        Err(e) => {
            let now = ctx.input(|i| i.time);
            let msg = shared
                .i18n
                .tr_args("saves-error-load", &[("error", bf_i18n::Arg::String(e))]);
            shared.toast(msg, now);
            shared.refresh_saves();
            Screen::Saves(Box::new(screens::saves::State::new(shared)))
        }
    }
}

impl App {
    /// The window has the game's own bar: not in full screen, nor without a border.
    pub fn bar_shown(&self) -> bool {
        self.own_bar && self.shared.settings.display.mode == crate::display::Mode::Windowed
    }

    /// The window was asked to close, by its button or by the system: the campaign is written
    /// first, as by the game menu's exit. When it could not be, the window stays and asks
    /// ([`Self::ask_to_leave`]). With no campaign open there is nothing to write.
    fn close_requested(&mut self, ctx: &egui::Context) {
        let asked = ctx.input(|i| i.viewport().close_requested());
        if !asked || matches!(self.leaving, Leaving::Anyway) {
            return;
        }
        let now = ctx.input(|i| i.time);
        let mut screen = &mut self.screen;
        while let Screen::Settings(back) = screen {
            screen = back;
        }
        if let Screen::Game(state) = screen
            && !state.leave(&mut self.shared, now)
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            let why = self.shared.toast.take().map(|t| t.0).unwrap_or_default();
            self.leaving = Leaving::Asks(why);
        }
    }

    /// The campaign could not be written: write it again, close without it, or go on playing.
    fn ask_to_leave(&mut self, ui: &mut Ui, screen: Rect) {
        use crate::keys;
        use bf_ui_kit::tokens::{color, space};
        let Leaving::Asks(why) = &self.leaving else {
            return;
        };
        let i18n = &self.shared.i18n;
        ui.painter().rect_filled(screen, 0, color::SCRIM);
        let size = egui::vec2(520.0, 250.0).min(screen.size() - egui::Vec2::splat(32.0));
        let panel = Rect::from_center_size(screen.center(), size);
        keys::cover(ui, screen);
        bf_ui_kit::paint_overlay(ui, panel);
        screens::mark_frame(ui, panel, "leave");
        let block = ui.make_persistent_id("leave-block");
        ui.interact(screen, block, egui::Sense::click_and_drag());
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(panel.shrink(space::XL)));
        let ui = &mut child;
        ui.spacing_mut().item_spacing.y = space::MD;
        bf_ui_kit::heading(ui, &i18n.tr("leave-title"));
        bf_ui_kit::body(ui, why);
        bf_ui_kit::body(ui, &i18n.tr("leave-means"));
        let mut next = None;
        ui.horizontal_wrapped(|ui| {
            let again = bf_ui_kit::Button::primary(&i18n.tr("leave-again")).show(ui);
            if again.clicked() || keys::single(ui, "leave.again", 'T', again.rect) {
                next = Some((Leaving::No, true));
            }
            let anyway = bf_ui_kit::Button::danger(&i18n.tr("leave-anyway")).show(ui);
            if anyway.clicked() || keys::single(ui, "leave.anyway", 'F', anyway.rect) {
                next = Some((Leaving::Anyway, true));
            }
            let stay = bf_ui_kit::Button::ghost(&i18n.tr("leave-stay")).show(ui);
            if stay.clicked() || keys::single(ui, "leave.stay", 'J', stay.rect) {
                next = Some((Leaving::No, false));
            }
        });
        if let Some((leaving, close)) = next {
            self.leaving = leaving;
            if close {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }

    fn frame(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        apply_scale(ui.ctx(), self.shared.scale_choice());
        if std::mem::take(&mut self.shared.display_dirty) {
            crate::display::apply(ui.ctx(), self.shared.settings.display, self.own_bar);
        }
        if std::mem::take(&mut self.shared.map_gpu_dirty)
            && let (Some(rs), Some(map)) = (frame.wgpu_render_state(), &self.shared.map)
        {
            let resources = &mut rs.renderer.write().callback_resources;
            let vector = resources.get::<MapGpu>().and_then(MapGpu::vector);
            resources.insert(MapGpu::new(
                &rs.device,
                &rs.queue,
                rs.target_format,
                map,
                vector,
            ));
        }
        let screen = ui.max_rect();
        ui.painter()
            .rect_filled(screen, 0, bf_ui_kit::tokens::color::BACKDROP);
        self.shared.keys.begin_frame(ui.ctx(), &self.shared.i18n);
        let transition = screens::show(&mut self.screen, &mut self.shared, ui, screen);
        self.ask_to_leave(ui, screen);
        self.shared
            .keys
            .end_frame(ui.ctx(), &self.shared.i18n, screen);
        self.paint_toast(ui, screen);
        self.scale_controls(ui, screen);
        if let Some(t) = transition {
            let ctx = ui.ctx().clone();
            match t {
                Transition::Game(save) => self.load(save, None, &ctx),
                Transition::Point(save, name) => self.load(save, Some(name), &ctx),
                t => self.apply(t, &ctx),
            }
            ctx.request_repaint();
        }
        self.play_sounds(ui.ctx());
    }
}

impl eframe::App for App {
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        if !self.own_bar {
            return;
        }
        raw.safe_area_insets = Some(crate::window_bar::insets(self.bar_shown()));
        if std::mem::take(&mut self.let_go)
            && let Some(pos) = ctx.pointer_latest_pos()
        {
            raw.events.push(egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: ctx.input(|i| i.modifiers),
            });
        }
    }

    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        self.close_requested(ui.ctx());
        if !self.bar_shown() {
            self.frame(ui, frame);
            return;
        }
        let body = ui.ctx().content_rect();
        ui.scope_builder(egui::UiBuilder::new().max_rect(body), |ui| {
            ui.set_clip_rect(body);
            self.frame(ui, frame);
        });
        self.let_go = crate::window_bar::show(ui, &self.shared.i18n);
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        bf_ui_kit::tokens::color::BACKDROP.to_normalized_gamma_f32()
    }
}

/// Sets the zoom so that a point takes the pixels the scale asks for, on the screen as it is
/// now: a new resolution or a moved window take a new scale the next frame.
pub fn apply_scale(ctx: &egui::Context, choice: crate::ui_scale::Choice) {
    let ppp_now = ctx.pixels_per_point();
    let size = ctx.content_rect().size() * ppp_now;
    let native = ctx.native_pixels_per_point().unwrap_or(1.0);
    let ppp = crate::ui_scale::pixels_per_point(choice, (size.x, size.y), native);
    let zoom = ppp / native;
    if (ctx.zoom_factor() - zoom).abs() > 1e-3 {
        ctx.set_zoom_factor(zoom);
    }
}

impl App {
    /// The scale commands, on any screen, and the bar that asks to keep a new scale.
    fn scale_controls(&mut self, ui: &mut Ui, screen: Rect) {
        use crate::keys::{self, id};
        use bf_ui_kit::tokens::space;
        let ctx = ui.ctx().clone();
        let now = ctx.input(|i| i.time);
        let ppp = ctx.pixels_per_point();
        if keys::fired(&ctx, id::UI_SCALE_UP) {
            self.shared.step_scale(ppp, 1, now);
        }
        if keys::fired(&ctx, id::UI_SCALE_DOWN) {
            self.shared.step_scale(ppp, -1, now);
        }
        if keys::fired(&ctx, id::UI_STREAM) {
            self.shared.toggle_stream_scale(now);
        }
        if keys::fired(&ctx, id::FULLSCREEN) {
            self.shared.toggle_fullscreen();
        }
        self.display_controls(ui, screen, now);
        let Some(trial) = self.shared.scale_trial else {
            return;
        };
        let left = (trial.deadline - now).max(0.0);
        if left <= 0.0 {
            self.shared.revert_scale();
            return;
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(250));
        let card = Rect::from_center_size(
            egui::pos2(screen.center().x, screen.top() + 140.0),
            egui::vec2(460.0_f32.min(screen.width() - 32.0), 96.0),
        );
        bf_ui_kit::paint_overlay(ui, card);
        ui.interact(
            card,
            ui.make_persistent_id("scale-trial"),
            egui::Sense::click_and_drag(),
        );
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(card.shrink(space::LG)));
        let ui = &mut child;
        ui.spacing_mut().item_spacing.y = space::SM;
        bf_ui_kit::body(
            ui,
            &self.shared.i18n.tr_args(
                "settings-ui-scale-keep-ask",
                &[("seconds", bf_i18n::Arg::Num(left.ceil()))],
            ),
        );
        ui.horizontal(|ui| {
            if bf_ui_kit::Button::primary(&self.shared.tr("settings-ui-scale-keep"))
                .size(bf_ui_kit::ButtonSize::Small)
                .show(ui)
                .clicked()
            {
                self.shared.keep_scale();
            }
            if bf_ui_kit::Button::ghost(&self.shared.tr("settings-ui-scale-revert"))
                .size(bf_ui_kit::ButtonSize::Small)
                .show(ui)
                .clicked()
            {
                self.shared.revert_scale();
            }
        });
    }
}

impl App {
    /// The bar that asks to keep a new window, and its countdown.
    fn display_controls(&mut self, ui: &mut Ui, screen: Rect, now: f64) {
        use bf_ui_kit::tokens::space;
        let Some(trial) = self.shared.display_trial else {
            return;
        };
        let left = (trial.deadline - now).max(0.0);
        if left <= 0.0 {
            self.shared.revert_display();
            return;
        }
        let ctx = ui.ctx().clone();
        ctx.request_repaint_after(std::time::Duration::from_millis(250));
        let card = Rect::from_center_size(
            egui::pos2(screen.center().x, screen.top() + 140.0),
            egui::vec2(460.0_f32.min(screen.width() - 32.0), 96.0),
        );
        bf_ui_kit::paint_overlay(ui, card);
        ui.interact(
            card,
            ui.make_persistent_id("display-trial"),
            egui::Sense::click_and_drag(),
        );
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(card.shrink(space::LG)));
        let ui = &mut child;
        ui.spacing_mut().item_spacing.y = space::SM;
        bf_ui_kit::body(
            ui,
            &self.shared.i18n.tr_args(
                "settings-display-keep-ask",
                &[("seconds", bf_i18n::Arg::Num(left.ceil()))],
            ),
        );
        ui.horizontal(|ui| {
            let keep = bf_ui_kit::Button::primary(&self.shared.tr("settings-ui-scale-keep"))
                .size(bf_ui_kit::ButtonSize::Small)
                .show(ui);
            if keep.clicked() || crate::keys::single(ui, "display.keep", 'K', keep.rect) {
                self.shared.keep_display();
            }
            let back = bf_ui_kit::Button::ghost(&self.shared.tr("settings-ui-scale-revert"))
                .size(bf_ui_kit::ButtonSize::Small)
                .show(ui);
            if back.clicked() || crate::keys::single(ui, "display.revert", 'V', back.rect) {
                self.shared.revert_display();
            }
        });
    }
}
