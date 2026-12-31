//! The campaign: map, top bar with date and speed, in-game menu.

use bf_ui_kit::{
    Button,
    tokens::{color, space},
};
use egui::{Rect, Sense, Ui};

use super::folders_rail::{self, Folder};
use super::government::Tab;
use super::{country_panel, pick::paint_tip, region, top_bar};
use crate::app::{Shared, Transition};
use crate::hud::PanelId;
use crate::keys::{self, id};
use crate::map::MapMode;
use crate::notices::Goto;
use crate::points::{self, Kind, Point, Reason};
use crate::save_writer::InFlight;
use crate::saves::{self, Save};
use crate::sim::{Command, NotSaved, SimHandle, Snapshot};
use crate::text::country_name;
use bf_sim::game::GameCommand;

pub struct State {
    save: Save,
    sim: SimHandle,
    selected: Option<usize>,
    /// The state clicked on the map (index into the map's states); its panel shows in the
    /// country panel's place, with its country above it.
    selected_state: Option<usize>,
    menu_open: bool,
    rules: bf_sim::game::Rules,
    /// The principal each 1925 debt between governments was signed with.
    signed: crate::ledger_view::Signed,
    research_open: bool,
    /// The population's folder is open.
    population_open: bool,
    /// What the player left in a folder when another took its place.
    shelf: Shelf,
    /// The sheet of keys (F1), over everything.
    keys_sheet: Option<super::keys_sheet::Sheet>,
    /// The key tips lit by themselves in the first campaign: the banner says what they are
    /// until they go out.
    tips_banner: bool,
    /// The key tips were on last frame: turning them on counts as a use of the shortcuts.
    hint_was: bool,
    /// The government window while it is open.
    government: Option<super::government::Window>,
    /// The journal window while it is open.
    journal: Option<super::journal::Window>,
    /// The influence window while it is open.
    influence: Option<super::influence::Window>,
    /// The economy window (buildings), while open.
    economy: Option<super::economy::Window>,
    /// The war window, while open.
    war: Option<super::war::Window>,
    /// What the side panel shows folded.
    fold: super::outliner::Fold,
    /// Arranging the HUD.
    edit: super::hud_edit::Edit,
    /// The folded map mode picker is open.
    lens_open: bool,
    /// The drawings over the map and their mode.
    pen: crate::pen::Pen,
    /// The sea lens' route and preview.
    sea: super::sea_lens::SeaView,
    /// The overview, folded into a button for want of room, is open.
    overview_open: bool,
    /// The state whose pyramid the population panel shows.
    population: super::population::Scope,
    /// The section the population panel scrolls to when it next shows.
    population_to: Option<super::population::Section>,
    research_camera: Option<super::research::TreeCamera>,
    /// Month the live map lenses were last coloured for.
    live_month: Option<(i32, u8)>,
    /// Figures the HUD shows, as last read from the simulation.
    live_figures: Option<std::sync::Arc<crate::live::LiveFigures>>,
    /// The influence and blocs the map was last coloured with.
    lens_seen: (
        Option<std::sync::Arc<crate::influence_view::InfluenceView>>,
        Option<std::sync::Arc<crate::blocs_view::BlocsView>>,
    ),
    /// The cancellation of a power line waiting for its second click on the map.
    line_cancel: Option<crate::lines_view::Border>,
    /// The power lines the map was last coloured with.
    power_seen: Option<std::sync::Arc<crate::power_view::PowerView>>,
    states_seen: Option<std::sync::Arc<crate::state_view::StatesView>>,
    /// The control of the wars the map was last coloured with.
    control_seen: Option<std::sync::Arc<crate::war_view::ControlView>>,
    /// What is being chosen on the map for a window, which waits for it (`map_pick`), and the
    /// windows that were open when it began: opening or closing one drops the choice.
    pick: Option<(super::map_pick::Pick, WindowsOpen)>,
    /// The lens of works, open over the map; and whether the simulation is reading for it.
    build: Option<super::build_lens::Lens>,
    /// The troops' screen, open over the map; and whether the simulation is reading for it.
    troops: Option<super::troops::Lens>,
    troops_asked: bool,
    /// The lens of trade, the same.
    trade: Option<super::trade_lens::Lens>,
    trade_asked: bool,
    /// The goal of the research just ordered, and whether it is the player's: shown until the
    /// simulation answers.
    focus_sent: Option<(Option<u16>, bool)>,
    build_asked: bool,
    /// The change of method the simulation is reading ahead, and when a screen last showed it.
    method_asked: Option<(crate::method_ahead_view::Ask, f64)>,
    /// The lens and the camera before a choice on the map, given back when it ends.
    lens_before_pick: Option<crate::map::lens::Lens>,
    camera_before_pick: Option<Option<crate::map::Camera>>,
    /// The sea zones lit by a choice on the map.
    zone_light: super::map_pick::ZoneLight,
    /// The menu of a right click on the map, while it is open.
    place_menu: Option<super::map_menu::Menu>,
    /// The line of the works last seen on the map, and how far down the window its row was.
    line_left: Option<(crate::lines_view::Border, f32)>,
    /// The end and the line chosen on the map, and the height of their card, when the map last
    /// made room for them.
    line_seen: (Option<usize>, Option<[usize; 2]>, u32),
    /// The two states of a power line to frame on the map at the next frame.
    frame_line: Option<[usize; 2]>,
    /// The lens of the power systems was on in the last frame: on coming in, the map goes to the
    /// player's largest system.
    on_systems: bool,
    /// Where the card of the line was drawn last.
    line_card: Option<Rect>,
    /// The open legend of the power systems moved the map off its nodes already.
    lens_clear: bool,
    /// States to frame on the map at the next frame (a front from the war window).
    frame_states: Option<Vec<u16>>,
    /// The monument whose place the map is to show.
    goto_monument: Option<String>,
    /// The fronts and the front being drawn the "Fronts" lens was last painted with.
    fronts_seen: FrontsSeen,
    /// The country the influence lens was last asked to look at.
    lens_focus: Option<String>,
    /// The demand draft last sent to be weighed.
    crisis_draft: Option<(String, bf_sim::treaty::Proposal)>,
    /// The proposal on the negotiation table, as last sent to be weighed.
    treaty_draft: Option<crate::treaty_view::Draft>,
    last_autosave: laplace_schelling::calendar::Date,
    /// Saves the simulation is writing while the interface keeps drawing.
    writing: Vec<Writing>,
    /// The name of a point being saved with a name, while its dialog is open.
    naming: Option<String>,
    /// The player was leaving and the campaign could not be saved, while the dialog that says so
    /// is open.
    unsaved: Option<Unsaved>,
    /// The campaign folder was found past the size that warns, this session.
    warned_size: bool,
    /// What was on the desk the frame before, for the sounds.
    sound: crate::sound::Watch,
    /// What the country was told, and the stack that shows it.
    notices: super::notices::Notices,
    /// `Settings::pause_urgent` as the simulation has it.
    pause_urgent: bool,
}

/// Where the player was going, and why the campaign was not saved first.
struct Unsaved {
    to: Leave,
    why: String,
}

/// The ways out of a campaign that save it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Leave {
    Menu,
    /// The country is gone: another has to be chosen.
    SwitchCountry,
}

/// A save the simulation is writing: its answer, and what to record once it is on disk.
struct Writing {
    answer: std::sync::mpsc::Receiver<Result<(), String>>,
    /// Also the campaign's current state: the date and time the campaign file then records.
    /// `None` when it is not, or when a later save superseded it.
    world: Option<(laplace_schelling::calendar::Date, u64)>,
    /// Text of the toast once written.
    announce: Option<String>,
}

impl State {
    /// Opens the campaign at once, in the calling thread (tests, tools). The game itself loads
    /// behind [`super::loading`].
    pub fn new(shared: &Shared, save: Save, ctx: &egui::Context) -> Result<Self, String> {
        let ready = super::loading::prepare(&shared.paths.data, save, ctx, |_| {})?;
        Ok(Self::on(ready))
    }

    /// The desk of a campaign that finished loading.
    pub fn on(ready: super::loading::Ready) -> Self {
        Self {
            last_autosave: ready.save.meta.date,
            writing: Vec::new(),
            naming: None,
            unsaved: None,
            warned_size: false,
            sound: Default::default(),
            notices: Default::default(),
            pause_urgent: true,
            save: ready.save,
            sim: ready.sim,
            selected: None,
            selected_state: None,
            menu_open: false,
            rules: ready.rules,
            signed: ready.signed,
            research_open: false,
            population_open: false,
            shelf: Shelf::default(),
            keys_sheet: None,
            tips_banner: false,
            hint_was: false,
            government: None,
            journal: None,
            influence: None,
            economy: None,
            war: None,
            fold: super::outliner::Fold::default(),
            edit: super::hud_edit::Edit::default(),
            lens_open: false,
            pen: Default::default(),
            sea: super::sea_lens::SeaView::default(),
            overview_open: false,
            population: Default::default(),
            population_to: None,
            research_camera: None,
            live_month: None,
            live_figures: None,
            lens_seen: (None, None),
            line_cancel: None,
            power_seen: None,
            states_seen: None,
            control_seen: None,
            pick: None,
            build: None,
            troops: None,
            troops_asked: false,
            trade: None,
            trade_asked: false,
            focus_sent: None,
            build_asked: false,
            method_asked: None,
            place_menu: None,
            lens_before_pick: None,
            camera_before_pick: None,
            zone_light: Default::default(),
            line_left: None,
            line_seen: (None, None, 0),
            frame_line: None,
            on_systems: false,
            line_card: None,
            lens_clear: false,
            frame_states: None,
            goto_monument: None,
            fronts_seen: (None, None),
            lens_focus: None,
            crisis_draft: None,
            treaty_draft: None,
        }
    }

    /// Takes the drawings on the map away, with the campaign they belong to.
    pub fn take_drawings(&mut self) -> super::loading::Drawings {
        (self.save.dir.clone(), std::mem::take(&mut self.pen))
    }

    /// Takes the drawings when they are this campaign's.
    pub fn keep_drawings(&mut self, (dir, pen): super::loading::Drawings) {
        if dir == self.save.dir {
            self.pen = pen;
        }
    }

    /// Pins or unpins a journal entry and records it with the campaign.
    fn toggle_pin(&mut self, shared: &mut Shared, id: &str, now: f64) {
        let pinned = &mut self.save.meta.pinned;
        match pinned.iter().position(|p| p == id) {
            Some(i) => {
                pinned.remove(i);
            }
            None => pinned.push(id.to_owned()),
        }
        if let Err(e) = saves::write(&self.save) {
            let msg = shared.i18n.tr_args(
                "saves-error-io",
                &[("error", bf_i18n::Arg::String(e.to_string()))],
            );
            shared.toast(msg, now);
        }
    }

    /// Which windows are open, by name (tests): "economy", "war", "influence", "government",
    /// "journal", "population", "keys-sheet", "research".
    pub fn open_windows(&self) -> Vec<&'static str> {
        let mut out = Vec::new();
        if self.economy.is_some() {
            out.push("economy");
        }
        if self.war.is_some() {
            out.push("war");
        }
        if self.influence.is_some() {
            out.push("influence");
        }
        if self.government.is_some() {
            out.push("government");
        }
        if self.journal.is_some() {
            out.push("journal");
        }
        if self.population_open {
            out.push("population");
        }
        if self.keys_sheet.is_some() {
            out.push("keys-sheet");
        }
        if self.research_open {
            out.push("research");
        }
        out
    }

    /// The sounds this frame asks for, against the one before.
    pub fn sounds(&mut self) -> Vec<crate::sound::Cue> {
        let mut windows = Vec::new();
        if let Some(w) = &self.government {
            windows.push(("government", w.tab as u8));
        }
        if let Some(w) = &self.economy {
            windows.push(("economy", w.tab as u8));
        }
        if let Some(w) = &self.war {
            windows.push(("war", w.tab as u8));
        }
        if let Some(w) = &self.influence {
            windows.push(("influence", w.side as u8));
        }
        if self.journal.is_some() {
            windows.push(("journal", 0));
        }
        if self.research_open {
            windows.push(("research", 0));
        }
        if self.population_open {
            windows.push(("population", 0));
        }
        let desk = crate::sound::Desk {
            windows,
            sheet: (self.selected, self.selected_state),
        };
        let arrived = self.notices.take_arrived();
        self.sound.look(desk, arrived)
    }

    /// The drawings over the map (tests).
    pub fn pen(&self) -> &crate::pen::Pen {
        &self.pen
    }

    /// The same, to put drawings there (tests).
    pub fn pen_mut(&mut self) -> &mut crate::pen::Pen {
        &mut self.pen
    }

    /// A window or the research screen covers the map. The window that asked for a choice on the
    /// map steps aside while it is made.
    fn map_covered(&self) -> bool {
        self.pick.is_none() && self.windows_open().contains(&true)
    }

    fn windows_open(&self) -> WindowsOpen {
        [
            self.war.is_some(),
            self.government.is_some(),
            self.journal.is_some(),
            self.influence.is_some(),
            self.economy.is_some(),
            self.research_open,
            self.population_open,
        ]
    }

    /// The windows a choice on the map is asked from and goes back to.
    fn pick_windows(&mut self) -> super::map_pick::Windows<'_> {
        super::map_pick::Windows {
            war: self.war.as_mut(),
            government: self.government.as_mut(),
            journal: self.journal.as_mut(),
            troops: self.troops.as_mut(),
        }
    }

    /// What is being chosen on the map, if anything (tests).
    pub fn map_pick(&self) -> Option<&super::map_pick::Pick> {
        self.pick.as_ref().map(|(p, _)| p)
    }

    /// The menu of a right click on the map, while it is open (tests).
    pub fn place_menu(&self) -> Option<&super::map_menu::Menu> {
        self.place_menu.as_ref()
    }

    /// Opens what a line of that menu leads to.
    fn open_from_menu(&mut self, opened: super::map_menu::Opened) {
        use super::map_menu::Opened;
        match opened {
            Opened::War(w) => self.show_war(w),
            Opened::Government(w) => self.show_government(w),
            Opened::Journal(w) => self.show_journal(w),
            Opened::Troops(lens) => self.start_troops(lens),
            Opened::Select { country, state } => {
                self.selected = Some(country);
                self.selected_state = state;
            }
        }
    }

    /// Opens the lens of works over the map, with `kind` chosen; the windows give way.
    pub fn start_build(&mut self, kind: Option<u16>) {
        self.put_away();
        self.selected = None;
        self.selected_state = None;
        self.place_menu = None;
        self.pen.leave();
        self.trade = None;
        self.build = Some(super::build_lens::Lens::new(kind));
    }

    /// Opens the lens of trade over the map; the windows give way.
    pub fn start_trade(&mut self) {
        self.start_build(None);
        self.build = None;
        self.trade = Some(super::trade_lens::Lens::default());
    }

    /// Everything the notices told in this session, the newest first (tests).
    pub fn notices_told(&self) -> Vec<crate::notices::Event> {
        let log = self.notices.reader.log();
        log.map(|t| t.event.clone()).collect()
    }

    /// Opens the lens of trade on the sheet of a country.
    pub fn start_trade_with(&mut self, tag: String) {
        self.start_trade();
        if let Some(lens) = &mut self.trade {
            lens.way = crate::trade_lens::Way::Deals;
            lens.country = Some(tag);
        }
    }

    /// The map mode of trade: opens its lens, or closes it.
    fn toggle_trade(&mut self) {
        if self.trade.take().is_none() {
            self.start_trade();
        }
        self.lens_open = false;
    }

    /// The lens of trade, while it is open (tests).
    pub fn trade_lens(&mut self) -> Option<&mut super::trade_lens::Lens> {
        self.trade.as_mut()
    }

    /// The lens of works, while it is open (tests).
    pub fn build_lens(&self) -> Option<&super::build_lens::Lens> {
        self.build.as_ref()
    }

    /// Opens the troops' screen over the map, as it was left where `lens` asks for nothing; the
    /// windows give way.
    pub fn start_troops(&mut self, lens: super::troops::Lens) {
        self.put_away();
        self.selected = None;
        self.selected_state = None;
        self.place_menu = None;
        self.pen.leave();
        let left = self.shelf.troops.take().unwrap_or_default();
        self.troops = Some(left.again(lens));
    }

    /// The troops' screen, while it is open (tests).
    pub fn troops(&self) -> Option<&super::troops::Lens> {
        self.troops.as_ref()
    }

    /// A screen lies over the map and keeps it in sight: the lens of works, of trade or the
    /// troops'.
    fn over_map(&self) -> bool {
        self.build.is_some() || self.trade.is_some() || self.troops.is_some()
    }

    /// The folder that is open: never more than one.
    pub fn open_folder(&self) -> Option<Folder> {
        if self.research_open {
            Some(Folder::Research)
        } else if let Some(w) = &self.government {
            Some(Folder::Government(w.tab))
        } else if self.journal.is_some() {
            Some(Folder::Agendas)
        } else if self.economy.is_some() {
            Some(Folder::Economy)
        } else if self.population_open {
            Some(Folder::Population)
        } else if self.war.is_some() {
            Some(Folder::War)
        } else if self.influence.is_some() {
            Some(Folder::Influence)
        } else {
            None
        }
    }

    /// Closes the folder that is open and keeps what was being made in it for when it opens again.
    /// A choice on the map and the lens of works end with it.
    fn put_away(&mut self) {
        self.pick = None;
        self.build = None;
        self.trade = None;
        self.research_open = false;
        self.population_open = false;
        // The orders of the government went before this: what it shows of them ends with them.
        if let Some(w) = &mut self.government {
            w.drafts.went(self.sim.sent());
        }
        self.shelf.keep(Shelf {
            government: self.government.take(),
            journal: self.journal.take(),
            influence: self.influence.take(),
            economy: self.economy.take(),
            war: self.war.take(),
            troops: self.troops.take(),
        });
    }

    /// Opens a folder in place of the one that is open, as the player left it: the rack, the keys,
    /// the figures of the bar and the links of the game all come here.
    fn open(&mut self, folder: Folder) {
        self.pick = None;
        self.build = None;
        self.shelf.troops = self.troops.take().or(self.shelf.troops.take());
        self.trade = None;
        // A way to the budget leads to its head, not to the page of the payroll left open in it.
        if let (Folder::Government(_), Some(w)) = (folder, &mut self.government) {
            w.payroll.open = false;
        }
        if self.open_folder() == Some(folder) {
            return;
        }
        self.put_away();
        match folder {
            Folder::Government(tab) => {
                let mut w = self.shelf.government.take().unwrap_or_default();
                w.tab = tab;
                w.payroll.open = false;
                self.government = Some(w);
            }
            Folder::Agendas => {
                self.journal = Some(self.shelf.journal.take().unwrap_or_default());
            }
            Folder::Economy => {
                self.economy = Some(self.shelf.economy.take().unwrap_or_default());
            }
            Folder::War => self.war = Some(self.shelf.war.take().unwrap_or_default()),
            Folder::Influence => {
                self.influence = Some(self.shelf.influence.take().unwrap_or_default());
            }
            Folder::Research => self.research_open = true,
            Folder::Population => self.population_open = true,
        }
    }

    /// The icon or the key of a folder: opens it, or closes it when it is the one open. While its
    /// choice on the map is being made, it comes back instead.
    fn toggle(&mut self, folder: Folder) {
        if self.open_folder() == Some(folder) && self.pick.is_none() {
            self.put_away();
        } else {
            self.open(folder);
        }
    }

    /// Opens the Agendas on what a link leads to.
    fn show_journal(&mut self, window: super::journal::Window) {
        self.put_away();
        self.journal = Some(window);
    }

    /// Opens a folder of the government made for a link.
    fn show_government(&mut self, window: super::government::Window) {
        self.put_away();
        self.government = Some(window);
    }

    /// Opens the war on what a link leads to.
    fn show_war(&mut self, window: super::war::Window) {
        self.put_away();
        self.war = Some(window);
    }

    /// Starts a choice on the map, as the button of a window does (tests start one here too). It
    /// needs that window open, to go back to.
    pub fn start_pick(&mut self, r: super::map_pick::Request, world: &crate::world::World) {
        let pick = super::map_pick::Pick::start(r, &self.sim.snapshot(), world);
        self.pick = Some((pick, self.windows_open()));
    }

    /// The war window, while it is open (tests).
    pub fn war_window(&self) -> Option<&super::war::Window> {
        self.war.as_ref()
    }

    /// The war window, opened when it is not (tests).
    pub fn war_window_mut(&mut self) -> &mut super::war::Window {
        self.war.get_or_insert_with(Default::default)
    }

    /// The government window, while it is open (tests).
    pub fn government_window(&self) -> Option<&super::government::Window> {
        self.government.as_ref()
    }

    /// The government window, opened when it is not (tests).
    pub fn government_window_mut(&mut self) -> &mut super::government::Window {
        self.government.get_or_insert_with(Default::default)
    }

    /// The journal window, while it is open (tests).
    pub fn journal_window(&self) -> Option<&super::journal::Window> {
        self.journal.as_ref()
    }

    /// The journal window, opened when it is not (tests).
    pub fn journal_window_mut(&mut self) -> &mut super::journal::Window {
        if self.journal.is_none() {
            self.open(Folder::Agendas);
        }
        self.journal.get_or_insert_with(Default::default)
    }

    /// Tab of the government window, while it is open.
    pub fn government_tab(&self) -> Option<super::government::Tab> {
        self.government.as_ref().map(|w| w.tab)
    }

    /// The column the economy window's table of states is sorted by, while the table is open
    /// (tests).
    pub fn states_sort(&self) -> Option<Option<usize>> {
        let w = self.economy.as_ref()?;
        (w.tab == super::economy::Tab::States).then_some(w.states.sort)
    }

    /// The country whose panel is picked, if any (tests).
    pub fn selected_country(&self) -> Option<usize> {
        self.selected
    }

    /// The economy window's tab and the building kind it opened, while it is open (tests).
    pub fn economy_tab(&self) -> Option<(super::economy::Tab, Option<u16>)> {
        self.economy.as_ref().map(|w| (w.tab, w.open))
    }

    /// The state picked on the map (index into the map's states), if any (tests).
    pub fn selected_state(&self) -> Option<usize> {
        self.selected_state
    }

    /// The government window's pending changes, while it is open (tests).
    pub fn government_drafts(&self) -> Option<&super::government::Drafts> {
        self.government.as_ref().map(|w| &w.drafts)
    }

    /// Selects a country (index into the map's countries), as a click on it does (tests).
    pub fn select(&mut self, country: Option<usize>) {
        self.selected = country;
        self.selected_state = None;
    }

    /// Selects a state (index into the map's states) and its owner, as a click on it does
    /// (tests).
    pub fn select_state(&mut self, world: &crate::world::World, state: usize) {
        self.selected = world.states.get(state).and_then(|s| s.owner);
        self.selected_state = self.selected.is_some().then_some(state);
    }

    /// The sea lens' route and preview (tests and commands set them).
    pub fn sea_view_mut(&mut self) -> &mut super::sea_lens::SeaView {
        &mut self.sea
    }

    /// What the simulation last published.
    pub fn snapshot(&self) -> crate::sim::Snapshot {
        self.sim.snapshot()
    }

    /// Whether a small dialog waits for an answer.
    fn dialog_open(&self) -> bool {
        self.naming.is_some() || self.unsaved.is_some()
    }

    /// Whether the snapshot shows every order given so far ([`SimHandle::settled`]).
    pub fn settled(&self) -> bool {
        self.sim.settled()
    }

    /// Writes an automatic restore point before a risky or irreversible decision, when the
    /// player's settings ask for it: the one door for every system that takes such a decision
    /// (a law, freeing territory, accepting an agreement; later war and treaties). Call it
    /// before sending the decision's command, so the point holds the world before it.
    pub fn restore_point_before(&mut self, shared: &Shared, reason: Reason) {
        if shared.settings.point_before_risk {
            self.write_point(Kind::Before(reason), None, None, false);
        }
    }

    /// Asks the simulation for a restore point (and the current state with it when `world`);
    /// the answer is read in [`Self::poll_writes`].
    fn write_point(
        &mut self,
        kind: Kind,
        name: Option<String>,
        announce: Option<String>,
        world: bool,
    ) {
        let id = if kind == Kind::Quick {
            points::QUICK.to_owned()
        } else {
            points::new_id(&self.save)
        };
        let date = self.sim.snapshot().date;
        let point = Point {
            id: id.clone(),
            kind,
            name,
            date,
            written: saves::now(),
            bytes: 0,
        };
        let mut paths = vec![points::save_path(&self.save, &id)];
        if world {
            // The current state first: a later manual save lands after it.
            paths.insert(0, self.save.dir.join(saves::WORLD_FILE));
        }
        let flight = InFlight::to(paths).with_point(self.save.clone(), point);
        let answer = self.sim.save_to(flight, self.save.meta.name.clone());
        self.writing.push(Writing {
            answer,
            world: world.then(|| (date, saves::now())),
            announce,
        });
    }

    /// Records what the simulation finished writing, in the order it was asked for: the date of an
    /// earlier save never takes the place of a later one's.
    fn poll_writes(&mut self, shared: &mut Shared, now: f64) {
        while let Some(first) = self.writing.first() {
            let result = match first.answer.try_recv() {
                Ok(r) => r,
                Err(std::sync::mpsc::TryRecvError::Empty) => return,
                Err(e) => Err(e.to_string()),
            };
            let w = self.writing.remove(0);
            self.finish(shared, now, w, result);
        }
    }

    /// Waits for every save in flight (before the campaign goes back to a point). False when one
    /// failed, which the notice explains.
    fn wait_writes(&mut self, shared: &mut Shared, now: f64) -> bool {
        let mut all = true;
        for w in std::mem::take(&mut self.writing) {
            let result = w
                .answer
                .recv_timeout(std::time::Duration::from_secs(60))
                .map_err(|e| e.to_string())
                .and_then(|r| r);
            all &= self.finish(shared, now, w, result);
        }
        all
    }

    /// Records what one save wrote. False when it failed, which the notice explains.
    fn finish(
        &mut self,
        shared: &mut Shared,
        now: f64,
        w: Writing,
        result: Result<(), String>,
    ) -> bool {
        let result = result.and_then(|()| {
            points::prune(&self.save, shared.settings.limits());
            if let Some((date, played)) = w.world {
                self.save.meta.date = date;
                self.save.meta.last_played = played;
                saves::write(&self.save).map_err(|e| e.to_string())?;
            }
            Ok(())
        });
        match result {
            Ok(()) => {
                if let Some(text) = w.announce {
                    shared.toast(text, now);
                }
                self.check_size(shared, now);
                true
            }
            Err(e) => {
                let msg = shared
                    .i18n
                    .tr_args("saves-error-io", &[("error", bf_i18n::Arg::String(e))]);
                shared.toast(msg, now);
                false
            }
        }
    }

    /// Warns once a session when the campaign folder passes the size the player set.
    fn check_size(&mut self, shared: &mut Shared, now: f64) {
        if self.warned_size {
            return;
        }
        let bytes = points::folder_bytes(&self.save.dir);
        if bytes > u64::from(shared.settings.warn_mb) * 1_000_000 {
            self.warned_size = true;
            let msg = shared.i18n.tr_args(
                "points-folder-large",
                &[
                    ("size", bf_i18n::Arg::String(mb(&shared.i18n, bytes))),
                    (
                        "limit",
                        bf_i18n::Arg::String(shared.settings.warn_mb.to_string()),
                    ),
                ],
            );
            shared.toast(msg, now);
        }
    }

    /// Goes back to the point `id`: writes where the player is now as a point (so the jump can
    /// be undone) and opens the campaign on the point, which becomes its state once open.
    fn go_back_to(&mut self, shared: &mut Shared, now: f64, id: &str) -> Option<Transition> {
        self.wait_writes(shared, now);
        // Where the player is becomes the campaign's state as well: it stays, should the point not
        // open. Without that, no going back.
        self.write_point(Kind::Before(Reason::Load), None, None, true);
        if !self.wait_writes(shared, now) {
            return None;
        }
        let mut save = self.save.clone();
        let name = (points::list(&save).into_iter().find(|p| p.id == id))
            .map(|p| {
                p.name
                    .clone()
                    .unwrap_or_else(|| super::saves::kind_label(shared, &p))
            })
            .unwrap_or_default();
        save.back_to = Some(id.to_owned());
        Some(Transition::Point(save, name))
    }

    /// Saves the campaign and waits for it and for every save in flight, so that nothing is cut
    /// halfway when the game ends. The error is why it could not be, in words.
    pub fn save_before_exit(&mut self, shared: &mut Shared, now: f64) -> Result<(), String> {
        self.write_world().map_err(|e| {
            let why = bf_i18n::Arg::String(why_unsaved(shared, e));
            shared.i18n.tr_args("saves-error-io", &[("error", why)])
        })?;
        self.wait_writes(shared, now);
        Ok(())
    }

    /// Leaves the campaign once it is saved. When it could not be, it stays open and a dialog asks
    /// ([`unsaved_dialog`]).
    fn leave(&mut self, shared: &mut Shared, now: f64, to: Leave) -> Option<Transition> {
        match self.write_world() {
            Ok(()) => {
                // Asked for before the world, so answered by now: a point that failed is told.
                self.wait_writes(shared, now);
                Some(self.gone(to))
            }
            Err(e) => {
                self.sim.send(Command::SetPaused(true));
                let why = why_unsaved(shared, e);
                self.unsaved = Some(Unsaved { to, why });
                None
            }
        }
    }

    fn gone(&self, to: Leave) -> Transition {
        match to {
            Leave::Menu => Transition::Menu,
            Leave::SwitchCountry => Transition::SwitchCountry(self.save.clone()),
        }
    }

    /// Saves the campaign's current state and waits for it. The campaign file takes the new date
    /// only with the world of that date in place.
    fn write_world(&mut self) -> Result<(), NotSaved> {
        let date = self.sim.snapshot().date;
        self.sim.save(
            self.save.dir.join(saves::WORLD_FILE),
            self.save.meta.name.clone(),
        )?;
        // Saves in flight were queued first: this one's world landed after theirs and won.
        for w in &mut self.writing {
            w.world = None;
        }
        self.save.meta.date = date;
        self.save.meta.last_played = saves::now();
        saves::write(&self.save).map_err(|e| NotSaved::Failed(e.to_string()))
    }

    /// Saves the campaign and says how it went.
    fn write(&mut self, shared: &mut Shared, now: f64) {
        match self.write_world() {
            Ok(()) => shared.toast(shared.tr("game-menu-saved"), now),
            Err(e) => {
                let why = bf_i18n::Arg::String(why_unsaved(shared, e));
                let msg = shared.i18n.tr_args("saves-error-io", &[("error", why)]);
                shared.toast(msg, now);
            }
        }
    }
}

/// The cause in the player's language, when it is the game's and not the system's.
fn why_unsaved(shared: &Shared, e: NotSaved) -> String {
    match e {
        NotSaved::Late => shared.tr("game-unsaved-late"),
        NotSaved::Failed(why) => why,
    }
}

pub fn show(state: &mut State, shared: &mut Shared, ui: &mut Ui, rect: Rect) -> Option<Transition> {
    let out = frame(state, shared, ui, rect);
    // Another screen takes the map: a choice under way ends, with the lens and the camera back.
    if out.is_some() {
        state.pick = None;
        let year = state.sim.snapshot().date.year;
        end_pick(state, shared, year);
    }
    out
}

/// Gives the lens and the camera of before a choice on the map back.
fn end_pick(state: &mut State, shared: &mut Shared, year: i32) {
    use crate::map::lens::Lens;
    state.zone_light = Default::default();
    let (Some(view), Some(world)) = (&mut shared.map_view, &shared.world) else {
        return;
    };
    let old = state.lens_before_pick.take();
    if old.is_some() || view.lens == Lens::Pick {
        super::lens_panel::choose(view, world, old.unwrap_or_default(), year);
    }
    if let Some(camera) = state.camera_before_pick.take() {
        view.camera = camera;
    }
}

fn frame(state: &mut State, shared: &mut Shared, ui: &mut Ui, rect: Rect) -> Option<Transition> {
    let mut out = None;
    let now = ui.input(|i| i.time);
    if state.pause_urgent != shared.settings.pause_urgent {
        state.pause_urgent = shared.settings.pause_urgent;
        state.sim.send(Command::PauseUrgent(state.pause_urgent));
    }
    // Asked before the snapshot is taken: true, then, of the snapshot itself.
    let settled = state.sim.settled();
    let answered = state.sim.answered();
    if let Some(w) = &mut state.government {
        w.orders.settled = settled;
    }
    if settled {
        state.focus_sent = None;
    }
    let snap = state.sim.snapshot();
    crate::forecast::Foreseen::keep(snap.foreseen, ui.ctx());
    snap.waiting.keep(ui.ctx());
    ask_method(ui.ctx(), state, snap.method_ahead.as_ref());
    crate::refusals::keep(ui.ctx(), &snap.dropped, snap.date);
    for seq in crate::waiting::taken_back(ui.ctx()) {
        state.sim.send(Command::Undo(seq));
    }

    // Automatic restore point on the interval's calendar boundary: the simulation writes it
    // (and the current state with it) while the interface keeps drawing.
    if points::due(shared.settings.autosave, state.last_autosave, snap.date)
        && !state.writing.iter().any(|w| w.world.is_some())
    {
        state.last_autosave = snap.date;
        state.write_point(Kind::Auto, None, None, true);
    }
    state.poll_writes(shared, now);

    let player = shared.world.as_ref().and_then(|w| {
        state
            .save
            .meta
            .player
            .as_ref()
            .and_then(|t| w.countries.iter().position(|c| c.tag() == t))
    });

    // The first campaign: the key tips light by themselves once the map is in, with a line
    // saying what they are; from then on the shortcuts' chip counts the player's uses.
    if shared.first_tips && shared.world.is_some() && shared.map.is_some() {
        shared.first_tips = false;
        shared.keys.set_hint_mode(true);
        state.tips_banner = true;
        state.hint_was = true;
        shared.settings.first_tips_done = true;
        shared.settings.shortcut_uses.get_or_insert(0);
        shared.persist_settings();
    }
    let hint = shared.keys.hint_mode();
    if hint && !state.hint_was {
        count_shortcut_use(shared);
    }
    if !hint {
        state.tips_banner = false;
    }
    state.hint_was = hint;

    // A choice on the map lives with the window that asked for it: another one opened, or that
    // one closed, drops it. What may be chosen follows the simulation.
    let windows_now = state.windows_open();
    if let Some((pick, windows)) = &mut state.pick {
        let kept = *windows == windows_now;
        match &shared.world {
            Some(world) if kept => {
                pick.refresh(&snap, world);
                pick.search(ui.ctx(), &shared.i18n, &snap, world);
            }
            _ => state.pick = None,
        }
    }
    let picking = state.pick.is_some();
    // The lenses of works and of trade give way to a window, to a choice on the map and to the
    // HUD's arranging.
    if state.windows_open().contains(&true) || picking || state.edit.on {
        state.build = None;
        state.trade = None;
    }
    if state.trade.is_none() && state.trade_asked {
        state.trade_asked = false;
        state.sim.send(Command::TradeAsk(None));
    }
    // The troops' screen waits for the choice on the map it asked for, and is there after it.
    if state.windows_open().contains(&true) || state.edit.on {
        let left = state.troops.take();
        state.shelf.troops = left.or(state.shelf.troops.take());
    }
    if state.troops.is_none() && state.troops_asked {
        state.troops_asked = false;
        state.sim.send(Command::TroopsAsk(None));
    }
    if state.build.is_none() && state.build_asked {
        state.build_asked = false;
        state.sim.send(Command::BuildAsk(None));
    }

    // Live map lenses: the world takes the simulation's figures; the map recolours once a
    // month, or at once when the lens opens. The HUD's country figures change with the month too.
    if let Some(world) = &mut shared.world {
        world.live_local = std::sync::Arc::clone(&snap.local);
        // New month, or the world lost its figures on a trip through another screen.
        let fresh = world.live.is_some() != snap.figures.is_some()
            || match (&snap.figures, &state.live_figures) {
                (Some(new), Some(old)) => !std::sync::Arc::ptr_eq(new, old),
                (new, old) => new.is_some() != old.is_some(),
            };
        if fresh {
            world.live = snap
                .figures
                .as_deref()
                .map(|f| crate::world::FigureTable::live(&world.countries, f));
            world.live_traded = snap
                .figures
                .as_ref()
                .map(|f| std::sync::Arc::clone(&f.traded))
                .unwrap_or_default();
            state.live_figures = snap.figures.clone();
        }
        world.live_influence = snap.lens_influence.clone();
        world.live_blocs = snap.blocs.clone();
        world.live_control = snap.control.clone();
        world.live_occupation = snap.occupation.clone();
        world.live_fronts = snap.fronts.clone();
        world.live_front_draft = state
            .troops
            .as_ref()
            .and_then(|w| w.fronts.draft.as_ref())
            .map(|d| (d.front, d.states.iter().copied().collect()));
        let live_pick = state.pick.as_ref().map(|(p, _)| p.live(&snap, world));
        let pick_new = live_pick != world.live_pick;
        world.live_pick = live_pick;
        world.live_gold = snap.gold_map.clone();
        world.live_states = snap.states.clone();
        world.live_power = snap.power.clone();
        let month = (snap.date.year, snap.date.month);
        let lens_data_new = !same(&snap.lens_influence, &state.lens_seen.0)
            || !same(&snap.blocs, &state.lens_seen.1)
            || !same(&snap.control, &state.control_seen);
        let fronts_new = !same(&snap.fronts, &state.fronts_seen.0)
            || world.live_front_draft != state.fronts_seen.1;
        if let Some(view) = &mut shared.map_view {
            use crate::map::lens::Lens;
            let live = match view.lens {
                // Read once a month, as the local goods: the regimes change at most once a week.
                Lens::Local(_) | Lens::Gold => state.live_month != Some(month),
                Lens::Influence { .. } | Lens::Blocs(_) | Lens::War => lens_data_new,
                // The occupied land is striped on it.
                Lens::Political => !same(&snap.control, &state.control_seen),
                Lens::Systems => !same(&snap.power, &state.power_seen),
                Lens::State(_) => !same(&snap.states, &state.states_seen),
                Lens::Fronts => fronts_new,
                Lens::Pick => pick_new,
                _ => false,
            };
            // A game without the lines has no lens of them (it may come from another game).
            if view.lens == Lens::Systems && snap.power.is_none() {
                super::lens_panel::choose(view, world, Lens::Political, snap.date.year);
            } else if live {
                view.set_palette(crate::map::lens::palette(world, view.lens, snap.date.year));
            }
            // The influence lens looks at the selected country, or the player's.
            let focus = matches!(view.lens, Lens::Influence { .. })
                .then(|| state.selected.or(player))
                .flatten()
                .and_then(|c| world.countries.get(c))
                .map(|c| c.tag().to_owned());
            if focus != state.lens_focus {
                state.lens_focus.clone_from(&focus);
                state.sim.send(crate::sim::Command::LensFocus(focus));
            }
        }
        state.lens_seen = (snap.lens_influence.clone(), snap.blocs.clone());
        state.control_seen = snap.control.clone();
        state.power_seen = snap.power.clone();
        state.states_seen = snap.states.clone();
        state.fronts_seen = (snap.fronts.clone(), world.live_front_draft.clone());
        state.live_month = Some(month);
    }
    // Border changes: owners, new countries, the map's colours and borders, the flags.
    if let (Some(owners), Some(world)) = (&snap.owners, &mut shared.world)
        && world.apply_borders(owners, &snap.newborn)
    {
        world.live = state
            .live_figures
            .as_deref()
            .map(|f| crate::world::FigureTable::live(&world.countries, f))
            .or(world.live.take());
        // The map was painted political again: a choice on it is painted at the next frame.
        (world.live_pick, world.live_build) = (None, None);
        shared.rebuild_map(ui.ctx());
        // Annexed, or beaten by a revolt: the choice of another country is needed now, not
        // offered (decision 4 of `docs/borders.pt-BR.md`).
        let gone = shared.world.as_ref().is_some_and(|w| {
            state.save.meta.player.as_ref().is_some_and(|tag| {
                w.countries
                    .iter()
                    .find(|c| c.tag() == tag)
                    .is_some_and(|c| c.states.is_empty() && c.colonial_states.is_empty())
            })
        });
        if gone && state.unsaved.is_none() {
            shared.toast(shared.tr("game-country-gone"), now);
            if let Some(out) = state.leave(shared, now, Leave::SwitchCountry) {
                return Some(out);
            }
        }
    }
    // Where the HUD's panels go: the player's layout resolved for this screen and the sizes the
    // panels ask for; worked out again only when one of them changes.
    let sizes = hud_sizes(state, shared, ui.ctx(), rect, player);
    let places = shared.hud.resolved(rect, &sizes).clone();
    let place = |p: PanelId| places.rect(p);
    // What the bars and panels at the foot of the screen keep clear of.
    let taken: Vec<Rect> = PanelId::ALL
        .into_iter()
        .filter_map(place)
        .chain(places.free)
        .collect();

    let map_rect = rect;
    let mut fold_lens = false;
    let mut to_trade = false;
    // The sea lens reads its layer the first time it opens.
    let sea_lens = shared
        .map_view
        .as_ref()
        .is_some_and(|v| v.lens == crate::map::lens::Lens::Sea);
    let pick_at_sea = state.pick.as_ref().is_some_and(|(p, _)| p.at_sea());
    let menu_at_sea = state.place_menu.as_ref().is_some_and(|m| m.at_sea());
    if (sea_lens || pick_at_sea || menu_at_sea) && shared.sea.is_none() {
        shared.sea = Some(load_sea(shared, ui.ctx()));
    }
    let zones = shared.sea.as_ref().and_then(|r| r.as_ref().ok()).cloned();
    let sea_layer = zones.clone().filter(|_| sea_lens);
    let sea_texture = shared.sea_texture.clone();
    // A choice on the map shows its own lens and frames what may be chosen; the lens and the
    // camera of before come back after it.
    if let Some((pick, _)) = &state.pick
        && let (Some(view), Some(world)) = (&mut shared.map_view, &shared.world)
    {
        use crate::map::lens::Lens;
        if view.lens != Lens::Pick {
            state.lens_before_pick = Some(view.lens);
            super::lens_panel::choose(view, world, Lens::Pick, snap.date.year);
        }
        if state.camera_before_pick.is_none() {
            state.camera_before_pick = Some(view.camera);
            state.frame_states = pick.frame(&snap);
        }
    } else if !picking {
        end_pick(state, shared, snap.date.year);
    }
    // The lens of works: its marks on the map, and the country in the room its panels leave.
    let build_places = (state.build.as_ref())
        .map(|lens| super::build_lens::places(rect, &taken, lens.strip_height(), lens.folded()));
    let build_queue = build_places.map(|p| p.queue);
    let trade_places = (state.trade.as_ref())
        .map(|lens| super::trade_lens::places(rect, &taken, lens.strip_height()));
    if let (Some(map), Some(view), Some(world)) =
        (&shared.map, &mut shared.map_view, &mut shared.world)
    {
        let marks = state.build.as_ref().map(|lens| {
            (snap.build.as_deref()).map_or_else(Default::default, |v| {
                super::build_lens::marks(&shared.i18n, v, lens.kind)
            })
        });
        view.show_build(world, map, marks, snap.date.year);
        let marks = state.trade.as_ref().zip(player).map(|(lens, home)| {
            (snap.trade_lens.as_deref()).map_or_else(Default::default, |v| {
                super::trade_lens::marks(&shared.i18n, v, lens, home)
            })
        });
        view.show_trade(world, marks, snap.date.year);
        if let (Some(lens), Some(cam)) = (&mut state.build, view.camera.as_mut())
            && lens.strip_height().is_some()
            && std::mem::take(&mut lens.to_frame)
            && let Some(c) = player.and_then(|p| world.countries.get(p))
        {
            let ids = c
                .states
                .iter()
                .filter_map(|&s| Some(world.states.get(s)?.def.id));
            if let Some(bounds) = map.states_bounds(&ids.collect()) {
                let room =
                    |folded| super::build_lens::places(rect, &taken, lens.strip_height(), folded);
                let whole = zoom_in(room(true).map, bounds, GROUND_ROUND);
                lens.measure(bounds.size() * whole, c.states.len());
                // A large country takes the room the list will leave.
                let clear =
                    super::build_lens::places(rect, &taken, lens.strip_height(), lens.large());
                frame_in(
                    cam,
                    map,
                    map_rect,
                    clear.map,
                    (bounds, LINE_CLOSEST),
                    GROUND_ROUND,
                );
            }
        }
    }
    // The troops' screen: the player's line in the room its panels leave.
    let troops_places = (state.troops.as_ref())
        .filter(|_| !picking)
        .map(|lens| super::troops::places(rect, &taken, lens.strip_height()));
    if let (Some(map), Some(view), Some(world)) =
        (&shared.map, &mut shared.map_view, &mut shared.world)
        && let (Some(lens), Some(places)) = (&mut state.troops, &troops_places)
        && lens.strip_height().is_some()
        && view.camera.is_some()
        && std::mem::take(&mut lens.to_frame)
    {
        use crate::map::lens::Lens;
        if !matches!(view.lens, Lens::Political | Lens::Fronts) {
            super::lens_panel::choose(view, world, Lens::Political, snap.date.year);
        }
        let line = snap.fronts.iter().flat_map(|v| &v.line).map(|l| l.state);
        let mut ids: std::collections::BTreeSet<u16> = line.collect();
        if ids.is_empty()
            && let Some(c) = player.and_then(|p| world.countries.get(p))
        {
            let own = c.states.iter();
            ids.extend(own.filter_map(|&s| Some(world.states.get(s)?.def.id)));
        }
        if let (Some(bounds), Some(cam)) = (map.states_bounds(&ids), view.camera.as_mut()) {
            let at = (bounds, LINE_CLOSEST);
            frame_in(cam, map, map_rect, places.map, at, GROUND_ROUND);
        }
    }
    let i18n = &shared.i18n;
    if let (Some(map), Some(view), Some(states)) =
        (&shared.map, &mut shared.map_view, state.frame_states.take())
    {
        let set: std::collections::BTreeSet<u16> = states.into_iter().collect();
        if let (Some(bounds), Some(cam)) = (map.states_bounds(&set), view.camera.as_mut()) {
            if view.lens == crate::map::lens::Lens::Systems {
                // Clear of the panels: what the figure counts is there to be read.
                let clear = above_card(clear_of(map_rect, &taken), map_rect);
                frame_in(
                    cam,
                    map,
                    map_rect,
                    clear,
                    (bounds, LINE_CLOSEST),
                    LINE_ROUND,
                );
            } else {
                cam.frame(map, map_rect.size(), bounds);
            }
        }
    }
    // Its two ends, not the whole states: some lie on both edges of the map.
    if let (Some(ends), Some(map), Some(view), Some(world)) = (
        state.frame_line.take(),
        &shared.map,
        &mut shared.map_view,
        &shared.world,
    )
        // The lens may not have been drawn yet, and with it the nodes laid.
        && let [Some(a), Some(b)] =
            ends.map(|s| crate::map::power_lines::stands(world, &view.cities, s))
        && let Some(cam) = view.camera.as_mut()
    {
        let clear = above_card(clear_of(map_rect, &taken), map_rect);
        frame_in(
            cam,
            map,
            map_rect,
            clear,
            (Rect::from_two_pos(a, b), LINE_CLOSEST),
            LINE_ROUND,
        );
        // Never so far that the line itself is left out.
        cam.zoom = cam.zoom.max(crate::map::power_lines::LINES_FROM);
    }
    if let (Some(key), Some(view), Some(world)) = (
        state.goto_monument.take(),
        &mut shared.map_view,
        &shared.world,
    ) && let Some(m) = world.monuments.iter().find(|m| m.key == key)
        && let Some((x, y)) = crate::world::project(&world.map.meta, m.position.0, m.position.1)
    {
        view.camera = Some(crate::map::Camera::at(egui::pos2(x, y), SITE_ZOOM));
    }
    // Drawing over the map waits while something else has it: a window, a choice on it, the menu,
    // the arranging of the HUD. The drawings stay in sight.
    let can_draw = !picking
        && !state.over_map()
        && !state.map_covered()
        && !state.menu_open
        && !state.edit.on
        && state.keys_sheet.is_none()
        && !state.dialog_open();
    let pen_active = state.pen.on && can_draw;
    // So does the menu of the right click, which closes with anything else open.
    if !can_draw || pen_active || state.lens_open {
        state.place_menu = None;
    }
    // Escape takes the keyboard from the text before the keys are read: it ends the text only.
    let writing = pen_active && state.pen.writing.is_some();
    if pen_active {
        shared.keys.use_layer(keys::Layer::Pen);
        super::pen::commands(ui.ctx(), &mut state.pen);
    } else {
        state.pen.commit_text();
    }
    // The choice on the map ended at this frame: by the click on its one place, or by the bar.
    let mut picked = false;
    let mut troops_out = super::troops::Shut::default();
    let mut from_desk = None;
    let mut trade = super::trade_lens::Shut::default();
    if let (Some(map), Some(view), Some(world)) = (&shared.map, &mut shared.map_view, &shared.world)
    {
        view.selected_owner = state.selected;
        // As the panel: the state's own is not shown while the country is edited.
        view.selected_state = state
            .selected_state
            .filter(|_| state.selected.is_some() && !state.edit.on)
            .and_then(|s| world.states.get(s))
            .map(|s| s.def.id);
        view.desk = crate::text::desk(&shared.i18n, snap.date);
        view.desk_answers = can_draw && !pen_active;
        view.covered = state.map_covered() || state.menu_open;
        let names = |c: usize| country_name(i18n, world.countries[c].tag());
        let mode = if pen_active {
            MapMode::Annotate {
                pan: state.pen.pans(),
            }
        } else {
            MapMode::Interactive
        };
        view.english = i18n.locale() == bf_i18n::Locale::En;
        front_words(i18n, world, &snap, view);
        garrison_words(i18n, world, view);
        // The troops' screen lays the places itself, beside their lines.
        view.fronts.bare = troops_places.is_some();
        let on_theatres = view.lens == crate::map::lens::Lens::Theatres;
        if on_theatres && let Some(t) = &world.theatres {
            let name = |(key, _): &(String, _)| super::lens_panel::theatre_name(i18n, key);
            view.theatre_names = t.list.iter().map(name).collect();
        }
        let on_systems = view.lens == crate::map::lens::Lens::Systems;
        if on_systems {
            map_words(i18n, world, view);
            view.wires.covered.clone_from(&taken);
            let lines = snap.works.as_deref().and_then(|w| w.lines.as_ref());
            view.wires.valid = (view.wires.from)
                .map_or_else(Vec::new, |from| super::lines_map::valid(lines, from));
            view.wires.toward = (view.wires.picked).and_then(|states| {
                super::lines_map::toward(world.live_power.as_deref()?, lines, states)
            });
            view.wires.unfit = (view.wires.picked)
                .is_some_and(|[a, b]| !super::lines_map::valid(lines, a).contains(&b));
            // Once, on coming in, unless it came to show a line.
            if !state.on_systems
                && !picking
                && view.wires.picked.is_none()
                && let Some(cam) = view.camera.as_mut()
            {
                state.on_systems = true;
                let largest = world.live_power.as_deref().map(|v| v.largest_at_home());
                let largest = largest.unwrap_or_default();
                let nodes: Vec<egui::Pos2> = (largest.iter())
                    .filter_map(|&s| crate::map::power_lines::stands(world, &view.cities, s))
                    .collect();
                if !nodes.is_empty() {
                    let clear = clear_of(map_rect, &taken);
                    let bounds = Rect::from_points(&nodes);
                    // The ground of its states is whole in the picture too.
                    let ids = largest
                        .iter()
                        .filter_map(|&s| Some(world.states.get(s)?.def.id));
                    let ground = map.states_bounds(&ids.collect()).unwrap_or(bounds);
                    let ground = ground.union(bounds);
                    let closest = zoom_in(clear, bounds, LINE_ROUND);
                    frame_in(cam, map, map_rect, clear, (ground, closest), GROUND_ROUND);
                }
            }
            state.on_systems |= view.wires.picked.is_some();
        } else {
            view.wires.choose_nothing();
            state.on_systems &= picking;
        }
        let response = view.show_sheet(ui, map_rect, map, world, &names, mode);
        from_desk = response.clicked_desk;
        let state_at = |id: u16| {
            let s = world
                .provinces
                .get(usize::from(id).checked_sub(1)?)?
                .state?;
            Some(world.states.get(s)?.def.id)
        };
        // The troops' screen stays open under a choice on the map, which then has the clicks.
        let building = state.over_map() && !picking;
        if building {
            // Its clicks are read below, and select nothing.
        } else if picking {
            // Choosing on the map: a click puts a lit place in or takes it out, and with one
            // place to choose it goes back to the window. It selects nothing else.
            if let (Some((pick, _)), Some(id)) = (&mut state.pick, response.clicked_province)
                && let Some(s) = world.provinces[id as usize - 1].state
                && let Some(place) = pick.place_at(world, s)
            {
                picked = pick.click(place);
            }
            if let (Some((pick, _)), Some(layer), Some(camera)) =
                (&mut state.pick, &zones, view.camera)
                && pick.at_sea()
            {
                let zone = |at: Option<egui::Pos2>| at.map_or(0, |t| u16::from(layer.zone_at(t)));
                if let place @ 1.. = zone(response.clicked_at) {
                    picked = pick.click(super::map_pick::Place::Zone(place));
                }
                let hovered = zone(response.hovered_at);
                state
                    .zone_light
                    .show(ui, map_rect, &camera, layer, pick, hovered);
                // The zone's name under the pointer, as a state's on land.
                if let Some(key) = usize::from(hovered)
                    .checked_sub(1)
                    .and_then(|z| layer.graph.file.zones.get(z))
                    .map(|z| &z.key)
                    && let Some(pos) = ui.input(|i| i.pointer.hover_pos())
                {
                    let invalid = !pick.valid.contains(&super::map_pick::Place::Zone(hovered));
                    paint_tip(
                        ui,
                        pos,
                        &i18n.tr(&format!("sea-zone-{key}")),
                        &i18n.tr(if invalid {
                            "pick-tip-invalid"
                        } else {
                            "pick-tip-zone"
                        }),
                        None,
                    );
                }
            }
        } else if let Some(front) = response.clicked_front {
            // A front on the map: its page of the troops' screen.
            let mut lens = super::troops::Lens::default();
            match front {
                crate::map::front_lines::Target::Front(id) => {
                    lens.open = Some(crate::troops_view::Spot::Front(id));
                }
                // No front there: choosing the states of a new one, the open ones already in.
                crate::map::front_lines::Target::Uncovered => {
                    lens.fronts.pick = response.front_enemy.clone().map(|enemy| {
                        let open: Vec<u16> = view.fronts.open_states(&enemy).collect();
                        let front = None;
                        let purpose = super::map_pick::Purpose::FrontStates { front, enemy };
                        super::map_pick::Request::states(purpose, open)
                    });
                }
            }
            state.start_troops(lens);
        } else if let (Some(id), Some(layer)) = (response.clicked_province, &sea_layer) {
            // On the sea lens a click picks the ends of a route, not a country.
            if let Some(s) = world.provinces[id as usize - 1].state {
                state.sea.pick(layer, world.states[s].def.id);
            }
        } else if let Some(key) = &response.clicked_monument
            && let Some(v) = snap.monuments.as_deref()
            && v.rows.iter().any(|r| r.key == *key)
        {
            // A monument of the player's: the same decision the Agendas open.
            state.show_journal(super::journal::Window {
                picked: Some(super::journal::MONUMENTS.to_owned()),
                ..Default::default()
            });
        } else if on_theatres
            && let Some(id) = response.clicked_province
            && let Some(t) = crate::map::theatres::chosen_by_click(
                world,
                world.provinces[id as usize - 1].state,
                view.selected_theatre,
            )
        {
            // On the theatres' lens the first click chooses the theatre; the next, inside it, goes
            // on to the country or the state.
            view.selected_theatre = Some(t);
        } else if let (Some(target), Some(power)) = (response.clicked_power, &world.live_power)
            && super::lines_map::click(target, power, &mut view.wires)
        {
            // A node or a line of the power systems: the card at the foot goes on from there.
            state.line_cancel = None;
        } else if let Some(id) = response.clicked_province {
            // A click picks the state, and its panel leads up to the country; from afar, the
            // country itself.
            let p = &world.provinces[id as usize - 1];
            state.selected = p.owner;
            state.selected_state = p.state.filter(|_| p.owner.is_some() && !response.far);
        }
        let date = format!(
            "{:04}-{:02}-{:02}",
            snap.date.year, snap.date.month, snap.date.day
        );
        let sea = match (&sea_layer, &sea_texture, view.camera) {
            (Some(layer), Some(texture), Some(camera)) if !state.research_open => {
                Some(super::sea_lens::Sources {
                    i18n,
                    world,
                    layer,
                    texture,
                    camera,
                    date: &date,
                    month: snap.date.month,
                    pointer: response.hovered_at.filter(|_| state.place_menu.is_none()),
                })
            }
            _ => None,
        };
        let route = sea
            .as_ref()
            .zip(sea_layer.as_ref())
            .and_then(|(src, layer)| {
                let routes = shared.trade_routes.get_or_insert_with(|| {
                    crate::map::trade_routes::TradeRoutes::new(
                        std::sync::Arc::clone(layer),
                        world.map.meta.clone(),
                        ui.ctx().clone(),
                    )
                });
                routes.follow(
                    world,
                    &view.cities,
                    layer,
                    snap.trade.as_ref(),
                    &snap.closed_trade,
                    &date,
                );
                super::sea_lens::show(ui, map_rect, rect, src, &mut state.sea, routes)
            });
        // Over all that is laid on the map, and under the player's own drawings.
        view.paint_table(ui, map_rect, map);
        // The lens of works: its panels lie on the table, over what is on it.
        if let (Some(lens), Some(places)) = (&mut state.build, &build_places) {
            let read = snap.build.as_deref();
            let hovered = response.hovered_province.and_then(state_at);
            let ask = lens.ask(hovered, read);
            if lens.sent.as_ref() != Some(&ask) {
                lens.sent = Some(ask.clone());
                state.build_asked = true;
                state.sim.send(Command::BuildAsk(Some(ask)));
            }
            // A click puts the lot in the queue; a still right click takes as many out of it.
            let put = response.clicked_province.and_then(state_at);
            let out = (response.still_click.as_ref())
                .and_then(|c| c.province)
                .and_then(state_at);
            for (at, takes) in [(put, false), (out, true)] {
                if let Some(order) = at.zip(read).and_then(|(at, v)| lens.click(v, at, takes)) {
                    state.sim.send(Command::Build(order));
                }
            }
            let src = super::build_lens::Sources {
                i18n,
                world,
                view: read,
                works: snap.works.as_deref(),
                date: snap.date,
                hovered: hovered.zip(ui.input(|i| i.pointer.hover_pos())),
            };
            let res = super::build_lens::show(ui, places, &src, lens);
            for order in res.orders {
                state.sim.send(Command::Build(order));
            }
            if res.arrival
                && let Some(tag) = snap.player.clone()
            {
                let order = GameCommand::SetWorksOrder { tag, order: None };
                state.sim.send(Command::Issue(order));
            }
            if res.research {
                state.open(Folder::Research);
            }
            if res.close {
                state.build = None;
            }
        }
        // The troops' screen, in the same way: a click on a line is a click on its place.
        if let (Some(lens), Some(places)) = (&mut state.troops, &troops_places) {
            let ask = lens.ask();
            if lens.sent != ask {
                lens.sent.clone_from(&ask);
                state.troops_asked = true;
                state.sim.send(Command::TroopsAsk(ask));
            }
            let clicked = response.clicked_front;
            let src = super::troops::Sources {
                i18n,
                world,
                map,
                view,
                map_rect,
                army: snap.fronts.as_ref().or(snap.army.as_ref()),
                war: snap.war.as_deref(),
                plans: snap.troops.as_deref(),
                date: snap.date,
                goals: state.rules.switches.theatre_goals,
                clicked: clicked.map(|t| (t, response.front_enemy.clone())),
                over: response.hovered_front,
            };
            troops_out = super::troops::show(ui, places, &src, lens);
        }
        if let (Some(lens), Some(places)) = (&mut state.trade, &trade_places) {
            state.trade_asked = true;
            trade = trade_over(
                ui,
                places,
                &snap,
                (i18n, world),
                lens,
                &state.sim,
                &response,
            );
        }
        if let Some(camera) = view.camera
            && !state.research_open
        {
            if pen_active {
                let now = ui.input(|i| i.time);
                state.pen.pointer(&response.pen, camera.zoom, now);
            }
            super::pen::paint(ui, map_rect, &camera, &mut state.pen);
            if pen_active {
                super::pen::text_field(ui, map_rect, &camera, i18n, &mut state.pen);
                super::pen::cursor(ui, map_rect, &camera, &state.pen, response.pen.hover);
            }
        }
        if let Some(src) = &sea {
            let mut taken = taken.clone();
            taken.extend(pen_active.then(|| super::pen::bar_place(rect, &taken)));
            let sea = &mut state.sea;
            let res = super::sea_lens::route_panel(ui, rect, &taken, src, sea, route.as_ref());
            if let Some(s) = res.toggle
                && !state.sea.closed.remove(&s)
            {
                state.sea.closed.insert(s);
            }
            if res.clear {
                state.sea.clear();
            }
        }
        let mut line_card = None;
        if on_systems && !picking && !state.map_covered() && !state.research_open {
            let mut taken = taken.clone();
            taken.extend(pen_active.then(|| super::pen::bar_place(rect, &taken)));
            // The ends the line could have, those the player does not see apart; the card adds
            // those under it.
            let ends = (view.camera.as_ref()).map_or_else(Vec::new, |cam| {
                (view.wires.valid.iter())
                    .filter_map(|&s| view.wires.place(s))
                    .map(|p| cam.to_screen(map_rect, p))
                    .collect()
            });
            let round = super::lines_map::NODE;
            let (seen, hidden): (Vec<_>, Vec<_>) = ends.into_iter().partition(|at| {
                map_rect.contains(*at) && !taken.iter().any(|r| r.expand(round).contains(*at))
            });
            let src = super::lines_map::Sources {
                works: snap.works.as_deref(),
                outside: hidden.len(),
                seen,
                i18n,
                world,
                lines: snap.works.as_deref().and_then(|w| w.lines.as_ref()),
                tag: state.save.meta.player.as_deref(),
                date: snap.date,
            };
            let waiting = &mut state.line_cancel;
            let res = super::lines_map::panel(ui, rect, &taken, &src, &mut view.wires, waiting);
            if let Some(c) = res.command {
                state.sim.send(Command::Issue(c));
            }
            if let Some(border) = res.open_works {
                state.open(Folder::Government(Tab::Works));
                if let Some(w) = &mut state.government {
                    // The row goes back to the height it was left at.
                    let left = state.line_left.filter(|l| l.0 == border);
                    w.works.lines.open_at(border, left.map(|l| l.1));
                }
            }
            if let Some(at) = res.order_plant {
                state.open(Folder::Government(Tab::Works));
                if let Some(w) = &mut state.government {
                    w.works.order_plant(snap.works.as_deref(), at);
                }
            }
            if res.open_research {
                state.open(Folder::Research);
            }
            line_card = res.card;
            state.line_card = res.card;
            if res.frame_ends
                && let (Some(cam), Some(from)) = (view.camera.as_mut(), view.wires.from)
            {
                let ends =
                    (view.wires.valid.iter().chain([&from])).filter_map(|&s| view.wires.place(s));
                let ends: Vec<egui::Pos2> = ends.collect();
                let panels: Vec<Rect> = taken.iter().copied().chain(res.card).collect();
                uncover(cam, map, map_rect, &panels, &ends);
                ui.ctx().request_repaint();
            }
            // The two ends come out from under the card and the panels, once for each choice and
            // height of the card; then the map is the player's again. One end alone moves nothing:
            // the second click must find the map where the first left it.
            let height = res.card.map_or(0.0, |r| r.height());
            let now = (view.wires.from, view.wires.picked, height as u32);
            if state.line_seen != now {
                state.line_seen = now;
                taken.extend(res.card);
                if let (Some(cam), Some(_), Some(ends)) =
                    (view.camera.as_mut(), res.card, view.wires.picked)
                {
                    let ends = ends.into_iter().filter_map(|s| view.wires.place(s));
                    uncover(cam, map, map_rect, &taken, &ends.collect::<Vec<_>>());
                }
            } else if let (Some(ends), Some(cam), None) =
                (view.wires.picked, &view.camera, &state.frame_line)
                && let [Some(a), Some(b)] = ends.map(|s| view.wires.place(s))
                && ![a, b]
                    .iter()
                    .any(|p| map_rect.contains(cam.to_screen(map_rect, *p)))
            {
                // The player went elsewhere on the map: the card has nothing to speak of.
                view.wires.choose_nothing();
                state.line_cancel = None;
            }
        }
        // A still right click opens the menu of the place, over the map alone.
        if can_draw
            && !state.lens_open
            && let Some(click) = &response.still_click
        {
            state.place_menu = super::map_menu::Menu::at(click, world);
            ui.ctx().request_repaint();
        }
        if response.clicked_sea && !picking && !building {
            if on_theatres {
                view.selected_theatre = None;
            }
            view.wires.choose_nothing();
            state.selected = None;
            state.selected_state = None;
        }
        // Nothing of the map shows through the research screen, and the menu of a place names it.
        let tips = !state.research_open && state.place_menu.is_none() && !building;
        // The card, the ends of the line and its course stay clear of the tips.
        let course = (view.wires.picked.filter(|_| on_systems))
            .map(|ends| ends.map(|s| view.wires.place(s)))
            .and_then(|[a, b]| Some((view.camera?, a?, b?)))
            .into_iter()
            .flat_map(|(cam, a, b)| {
                (1..8u8).map(move |i| {
                    let at = cam.to_screen(map_rect, a + (b - a) * (f32::from(i) / 8.0));
                    Rect::from_center_size(at, egui::Vec2::splat(20.0))
                })
            });
        let clear: Vec<Rect> = (view.wires.picked.into_iter().flatten())
            .chain(view.wires.from)
            .filter(|_| on_systems)
            .filter_map(|s| Some(view.camera?.to_screen(map_rect, view.wires.place(s)?)))
            .map(|p| Rect::from_center_size(p, egui::Vec2::splat(28.0)))
            .chain(line_card)
            .chain(course)
            .collect();
        let step = if on_systems && super::large(ui.ctx()) {
            2.0
        } else {
            0.0
        };
        let paint_tip = |ui: &Ui, pos, title: &str, detail: &str, extra: Option<&str>| {
            let clear = [&clear[..], &taken[..]];
            super::pick::paint_tip_clear(ui, pos, [title, detail], extra, clear, step);
        };
        let landmark = response.hovered_landmark.as_ref().filter(|_| !picking);
        if let Some(object) = response.hovered_desk {
            let muted = shared.settings.muted;
            if tips
                && let Some(label) = super::desk::label(i18n, object, &snap, muted)
                && let Some(pos) = ui.input(|i| i.pointer.hover_pos())
            {
                paint_tip(ui, pos, &label, "", None);
            }
        } else if tips && let (Some(m), Some(pos)) = (landmark, ui.input(|i| i.pointer.hover_pos()))
        {
            let (name, done) = super::lens_panel::landmark_tip(i18n, m);
            paint_tip(ui, pos, &name, &done, None);
        } else if tips
            && let Some(front) = response.hovered_front
            && let Some(pos) = ui.input(|i| i.pointer.hover_pos())
        {
            let (title, does) = match front {
                crate::map::front_lines::Target::Front(id) => {
                    let row = world.live_fronts.as_ref().and_then(|v| v.front(id));
                    let over = row.is_some_and(|f| f.states.is_empty());
                    let enemy = row.map_or("", |f| &f.enemy);
                    let enemy = bf_i18n::Arg::String(crate::text::with_article(i18n, enemy));
                    let title = i18n.tr_args("legend-fronts-front", &[("enemy", enemy)]);
                    (
                        title,
                        if over {
                            "tip-fronts-over"
                        } else {
                            "troops-front-click"
                        },
                    )
                }
                crate::map::front_lines::Target::Uncovered => {
                    (i18n.tr("tip-fronts-line"), "tip-fronts-line-click")
                }
            };
            paint_tip(ui, pos, &title, "", Some(&i18n.tr(does)));
        } else if tips
            && let Some(crate::map::power_lines::Target::Line(states)) = response.hovered_power
            && let Some(power) = &world.live_power
            && let Some(line) = power.line(states)
            && let Some(pos) = ui.input(|i| i.pointer.hover_pos())
        {
            let lines = snap.works.as_deref().and_then(|w| w.lines.as_ref());
            let words = super::lines_map::words(i18n, world, power, lines, line);
            paint_tip(ui, pos, &words.ends, &words.what, Some(&words.stands));
        } else if tips
            && let (Some(id), Some(pos)) = (
                response.hovered_province,
                ui.input(|i| i.pointer.hover_pos()),
            )
            && let Some((state_name, owner)) = world.place_name(i18n, id)
        {
            let extra = world.provinces[id as usize - 1].state.and_then(|s| {
                super::lens_panel::tooltip_line(i18n, world, s, view.lens, snap.date.year)
                    .or_else(|| super::lens_panel::zone_tip(i18n, world, view, s))
            });
            // Who holds it, with what garrison, on the maps that show the occupation.
            let held = matches!(
                view.lens,
                crate::map::lens::Lens::Political
                    | crate::map::lens::Lens::Fronts
                    | crate::map::lens::Lens::War
            )
            .then_some(world.live_occupation.as_deref())
            .flatten()
            .zip(world.provinces[id as usize - 1].state)
            .and_then(|(v, s)| v.state(world.states[s].def.id))
            .map(|s| super::occupation::tip(i18n, s, snap.date));
            let extra = match (extra, held) {
                (Some(e), Some(held)) => Some(format!("{e}\n{held}")),
                (extra, held) => extra.or(held),
            };
            // On a node, what the click does: with two under it, it only comes closer.
            let node = matches!(
                response.hovered_power,
                Some(crate::map::power_lines::Target::Node(_))
            );
            let parts = (view.camera.zip(response.hovered_at))
                .filter(|_| node)
                .and_then(|(cam, at)| view.parts(map_rect, &cam, map, at));
            let does = match (response.hovered_power, view.wires.from) {
                (Some(crate::map::power_lines::Target::Node(s)), Some(from)) if from != s => {
                    let there = world.live_power.as_ref().and_then(|v| v.line([from, s]));
                    if there.is_some() {
                        Some("tip-node-line")
                    } else {
                        view.wires.valid.contains(&s).then_some("tip-node-end")
                    }
                }
                (Some(crate::map::power_lines::Target::Node(s)), None) => (world.live_power)
                    .as_ref()
                    .is_some_and(|v| v.is_mine(s))
                    .then_some("tip-node-start"),
                _ => None,
            };
            let does = match parts {
                Some((states, _)) => {
                    let [a, b] = states.map(|s| {
                        let name = crate::text::state_name(i18n, &world.states[s].def);
                        bf_i18n::Arg::String(name)
                    });
                    Some(i18n.tr_args("tip-node-crowded", &[("a", a), ("b", b)]))
                }
                None => does.map(|key| i18n.tr(key)),
            };
            let extra = match (extra, does) {
                (Some(e), Some(does)) => Some(format!("{e}\n{does}")),
                (extra, _) => extra,
            };
            // The player knows whose their own states are.
            let own = on_systems && player.is_some() && owner == player;
            match owner.map(names) {
                // From afar the country; the state only with what the lens says of it.
                Some(country) if response.far => {
                    let of = extra.as_ref().map_or("", |_| state_name.as_str());
                    paint_tip(ui, pos, &country, of, extra.as_deref());
                }
                owner => {
                    let owner = match own {
                        true => String::new(),
                        false => owner.unwrap_or_else(|| i18n.tr("map-unowned")),
                    };
                    paint_tip(ui, pos, &state_name, &owner, extra.as_deref());
                }
            }
        }
        // The government and journal windows cover the map; the mode picker would show
        // through.
        if let Some(r) = place(PanelId::MapModes) {
            let folded = !shared.hud.layout.map_modes_open;
            let (strip, r) = match folded {
                true => super::lens_panel::split_strip(r, strip_lens(view, rect), folded_picker()),
                false => (None, r),
            };
            let mut power = strip.and_then(|r| super::lens_panel::strip(ui, r, i18n, world));
            let (r, pen_button) = split_pen_button(r);
            if super::pen::button(ui, pen_button, i18n, state.pen.on) && !state.edit.on {
                toggle_pen(state);
            }
            if shared.hud.layout.map_modes_open {
                // Kept open: the panel as it always was, with a link to fold it.
                let year = snap.date.year;
                let res = super::lens_panel::show(ui, r, i18n, world, view, year, Some(true));
                fold_lens |= res.toggle_pin;
                to_trade |= res.trade && !state.edit.on;
                power = res.power;
            } else {
                // Folded into a button; open, it shows the panel over the rest of the HUD,
                // further down.
                if super::lens_panel::button(ui, r, i18n, view.lens, state.lens_open)
                    && !state.edit.on
                {
                    toggle_lens_picker(state);
                }
            }
            if let Some(link) = power.filter(|_| !state.edit.on) {
                follow_power(state, &mut view.wires, link);
            }
        }
    }
    trade_done(state, trade);
    if to_trade {
        state.start_trade();
    }
    if let Some(go) = from_desk.and_then(|object| super::desk::go(object, &snap)) {
        open_from_desk(ui.ctx(), shared, state, &snap, go);
    }
    // The rack of folders, before the panels that may repeat their names.
    if let Some(r) = place(PanelId::Folders) {
        let now = state.open_folder();
        let open = |f: Folder| now == Some(f);
        let rack = folders_rail::rack(rack_room(shared, ui.ctx(), rect));
        let asked = folders_rail::show(ui, r, &shared.i18n, &rack, open);
        if let Some(folder) = asked.filter(|_| !state.edit.on) {
            state.toggle(folder);
        }
    }
    if fold_lens {
        shared.hud.layout.map_modes_open = false;
        shared.hud.changed();
        shared.persist_hud();
    }

    // Side panel under the country figures, above the map mode picker, while no window covers
    // the map.
    if keys::fired(ui.ctx(), id::OUTLINER) && state.open_folder().is_none() {
        state.fold.open = !state.fold.open;
    }
    if let Some(r) = place(PanelId::Outliner) {
        if places.folded.contains(&PanelId::Outliner) {
            // Folded for want of room: a button; open, the panel shows over the HUD, further
            // down.
            if super::outliner::folded_button(ui, r, &shared.i18n, state.overview_open)
                && !state.edit.on
            {
                state.overview_open = !state.overview_open;
            }
        } else {
            overview(state, shared, ui, r, &snap, now);
        }
    }

    // Top bar
    let tiles = shared.hud.layout.tiles();
    let bar_out = top_bar::show(
        ui,
        rect,
        top_bar::Places {
            corner: place(PanelId::Country),
            banner_only: places.folded.contains(&PanelId::Country),
            time: place(PanelId::Time),
        },
        &shared.i18n,
        shared.world.as_ref(),
        &shared.flags,
        player,
        top_bar::Extra {
            snap: &snap,
            tree: state.rules.tree.as_deref(),
            tiles: &tiles,
        },
    );
    if bar_out.open_country {
        state.selected = player;
        state.selected_state = None;
    }
    if bar_out.toggle_pause {
        state.sim.send(Command::SetPaused(!snap.paused));
    }
    if let Some(speed) = bar_out.speed {
        state.sim.send(Command::SetSpeed(speed));
    }
    if let Some(screen) = bar_out.open {
        open_from_tile(state, player, screen);
    }
    if bar_out.open_menu {
        state.menu_open = true;
        state.sim.send(Command::SetPaused(true));
    }

    // Country panel for the clicked country, or the clicked state's panel.
    let mut go_up = false;
    let mut open_history = false;
    let mut close_state: Option<(u32, u16, u16)> = None;
    let mut sale = None;
    let mut method = None;
    let mut occupation = None;
    if let (Some(country), Some(side)) = (
        state.selected.or(player.filter(|_| state.edit.on)),
        place(PanelId::CountryPanel),
    ) {
        super::frame(ui, side, "country-panel");
        ui.interact(
            side,
            ui.make_persistent_id("game-side"),
            Sense::click_and_drag(),
        );
        region(ui, side.shrink(space::XL), |ui| {
            // The name stays while the rest scrolls.
            let of_state = state.selected_state.filter(|_| !state.edit.on);
            match (of_state, &shared.world) {
                (Some(s), Some(world)) => {
                    go_up = super::state_panel::head(ui, &shared.i18n, world, &shared.flags, s);
                }
                _ => country_panel::head(shared, ui, country),
            }
            ui.add_space(space::XS);
            // Each country and each state keeps its own place in the list: a new one opens at the
            // top.
            egui::ScrollArea::vertical()
                .id_salt(("side-panel", country, state.selected_state))
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    // Room on the right for the scroll bar.
                    ui.set_max_width(ui.available_width() - SIDE_GUTTER);
                    let state_shown = match (state.selected_state, &shared.world) {
                        (Some(s), Some(world)) if !state.edit.on => {
                            let figures = snap.states.as_ref().and_then(|v| v.states.get(s));
                            let mine = world.states.get(s).and_then(|st| st.owner) == player;
                            let here = snap.occupation.as_deref().and_then(|v| {
                                Some(super::occupation::Here {
                                    view: v,
                                    at: v.state(world.states.get(s)?.def.id)?,
                                    date: snap.date,
                                    me: snap.player.as_deref(),
                                    war: snap.war.as_deref(),
                                    table: snap.treaty_table.as_deref(),
                                    orders: (snap.forces.as_deref())
                                        .is_some_and(|f| f.orders.is_some()),
                                })
                            });
                            let res = super::state_panel::show(
                                ui,
                                &shared.i18n,
                                world,
                                s,
                                figures,
                                snap.date.year,
                                mine,
                                snap.methods.as_deref().filter(|_| mine),
                                snap.sales.as_deref().filter(|_| mine),
                                here.as_ref(),
                            );
                            close_state = res.close_state;
                            sale = res.sale;
                            method = res.method;
                            occupation = res.occupation;
                            true
                        }
                        _ => false,
                    };
                    if !state_shown {
                        country_panel::show(shared, ui, country, snap.history.as_deref());
                        // Its historical agenda, the wars its people demand and what others
                        // have against it.
                        if let (Some(h), Some(world)) = (&snap.history, &shared.world) {
                            let tag = world.countries[country].tag();
                            open_history |= super::history::on_country(ui, &shared.i18n, h, tag);
                        }
                        // Its power, role and threat, and its hostility with the player
                        // (switch `relations`).
                        if let (Some(view), Some(world)) = (&snap.relations, &shared.world) {
                            super::relations::show(
                                ui,
                                &shared.i18n,
                                world,
                                view,
                                world.countries[country].tag(),
                                snap.player.as_deref(),
                            );
                        }
                        // Its trade by partner, with trade by pair on.
                        if let (Some(view), Some(world)) = (&snap.trade, &shared.world) {
                            super::trade::show(ui, &shared.i18n, world, view, country);
                        }
                    }
                });
        });
    }

    if go_up {
        state.selected_state = None;
    }
    if let Some(act) = method {
        method_act(ui.ctx(), state, act, snap.date.year);
    }
    if let Some(act) = occupation {
        occupation_act(state, ui.ctx(), &snap, act);
    }
    if open_history {
        open_track(state);
    }
    match (sale, snap.player.clone()) {
        (
            Some(super::state_sale::Act::Sell {
                region,
                kind,
                levels,
                floor,
            }),
            Some(tag),
        ) => {
            (state.sim).send(Command::Issue(GameCommand::SellStateLevels {
                tag,
                region,
                kind,
                levels,
                floor,
            }));
        }
        (Some(super::state_sale::Act::Law(law)), Some(_)) => {
            let go = super::desk::Go::Laws(Some(law));
            open_from_desk(ui.ctx(), shared, state, &snap, go);
        }
        _ => {}
    }
    // Closing the state's levels of a factory cannot be undone: a point to go back to first.
    if let (Some((region, kind, levels)), Some(tag)) = (close_state, snap.player.clone()) {
        state.restore_point_before(shared, Reason::CloseFactory);
        state
            .sim
            .send(Command::Issue(GameCommand::CloseStateLevels {
                tag,
                region,
                kind,
                levels,
            }));
    }

    // The shortcuts' chip: a click opens the sheet of keys; the pin keeps it for good.
    if let Some(r) = place(PanelId::Shortcuts) {
        let o = super::shortcuts_chip::show(ui, r, shared);
        if o.open_sheet && state.keys_sheet.is_none() {
            state.keys_sheet = Some(Default::default());
            count_shortcut_use(shared);
        }
        if o.toggle_pin {
            shared.settings.shortcut_chip_pinned = !shared.settings.shortcut_chip_pinned;
            shared.persist_settings();
        }
    }

    // The folded overview, open over the HUD; a click elsewhere folds it.
    if state.overview_open
        && places.folded.contains(&PanelId::Outliner)
        && let Some(r) = place(PanelId::Outliner)
    {
        let catcher = ui.interact(
            rect,
            ui.make_persistent_id("overview-outside"),
            Sense::click(),
        );
        let ctx = ui.ctx().clone();
        let fold = state.fold;
        let popup = lens_popup(
            r,
            |max_h| {
                let s = super::outliner::size(&ctx, &fold);
                egui::vec2(s.x, s.y.min(max_h))
            },
            rect,
            places.free,
        );
        keys::cover(ui, popup);
        overview(state, shared, ui, popup, &snap, now);
        if catcher.clicked() {
            state.overview_open = false;
        }
    } else if !places.folded.contains(&PanelId::Outliner) {
        state.overview_open = false;
    }

    // The drawing toolbar, between the panels at the bottom.
    if pen_active && state.pen.on {
        let bar = super::pen::bar_place(rect, &taken);
        super::pen::bar(ui, bar, &shared.i18n, &mut state.pen);
    }

    state.lens_clear &= state.lens_open;
    // The open map mode picker, over every panel of the HUD: a click anywhere else folds it.
    if state.lens_open
        && !shared.hud.layout.map_modes_open
        && let Some(r) = place(PanelId::MapModes)
        && let (Some(view), Some(world)) = (&mut shared.map_view, &shared.world)
    {
        let r = super::lens_panel::split_strip(r, strip_lens(view, rect), folded_picker()).1;
        let r = split_pen_button(r).0;
        let catcher = ui.interact(rect, ui.make_persistent_id("lens-outside"), Sense::click());
        let ctx = ui.ctx().clone();
        let lens = view.lens;
        let free = shared.hud.layout.free.map(|a| {
            let area = crate::hud::hud_area(&shared.hud.layout, rect);
            crate::hud::clamp_into(a.rect(area), area)
        });
        let popup = lens_popup(
            r,
            |max_h| super::lens_panel::size(&ctx, lens, max_h),
            rect,
            free,
        );
        // Open over the HUD: the tips of what it covers go.
        keys::cover(ui, popup);
        let res = super::lens_panel::show(
            ui,
            popup,
            &shared.i18n,
            world,
            view,
            snap.date.year,
            Some(false),
        );
        // Once, on opening: the nodes in sight come out from under the legend.
        if !std::mem::replace(&mut state.lens_clear, true)
            && lens == crate::map::lens::Lens::Systems
            && let (Some(map), Some(cam)) = (&shared.map, view.camera.as_mut())
        {
            let seen = |p: &egui::Pos2| map_rect.contains(cam.to_screen(map_rect, *p));
            let nodes: Vec<egui::Pos2> = view.wires.nodes_at_home().filter(seen).collect();
            let under = |p: &egui::Pos2| popup.contains(cam.to_screen(map_rect, *p));
            if nodes.iter().any(under) {
                uncover(cam, map, map_rect, &[popup], &nodes);
                ui.ctx().request_repaint();
            }
        }
        if res.chosen || res.power.is_some() || catcher.clicked() {
            state.lens_open = false;
        }
        if let Some(link) = res.power.clone() {
            follow_power(state, &mut view.wires, link);
        }
        if res.trade {
            state.start_trade();
        }
        if res.toggle_pin {
            state.lens_open = false;
            shared.hud.layout.map_modes_open = true;
            shared.hud.changed();
            shared.persist_hud();
        }
    }

    // Where every folder opens, beside the rack.
    let folder_room =
        crate::hud::FolderRoom::new(rect, top_bar::LEFT_BOTTOM, place(PanelId::Folders));

    // The player's population, read once a month.
    if state.population_open && !picking {
        let mut at = shared.hud.layout.folder(crate::hud::FOLDER);
        let view = snap.population.as_deref().zip(shared.world.as_ref());
        let res = super::population::show(
            ui,
            folder_room,
            &shared.i18n,
            view,
            &mut state.population,
            &mut state.population_to,
            &mut at,
        );
        keep_folder_place(shared, crate::hud::FOLDER, at, res.place_done);
        if res.close {
            state.population_open = false;
        }
    }

    // Research screen.
    let mut focus_sent = state.focus_sent;
    if state.research_open
        && let (Some(tree), Some(view)) = (&state.rules.tree, &snap.research)
    {
        let camera = state.research_camera.get_or_insert_with(|| {
            super::research::TreeCamera::new(super::research::current_era(snap.date.year))
        });
        let ordered = focus_sent.map(|(focus, taken)| {
            let mut v = view.clone();
            v.focus = focus;
            if let Some(f) = &mut v.folder {
                f.taken = taken;
            }
            v
        });
        let view = ordered.as_ref().unwrap_or(view);
        let mut at = shared.hud.layout.folder(crate::hud::FOLDER);
        let res = super::research::show(
            ui,
            (folder_room, &mut at),
            &shared.i18n,
            tree,
            &state.rules.catalogue,
            state.rules.war.as_ref().map(|(m, _)| m.as_ref()),
            view,
            camera,
        );
        keep_folder_place(shared, crate::hud::FOLDER, at, res.place_done);
        if res.close {
            state.research_open = false;
        }
        if res.programme {
            super::forces::open_programme_from_research(ui.ctx());
            state.open(Folder::Government(Tab::Forces));
        }
        if res.budget {
            state.open(Folder::Government(Tab::Budget));
        }
        if let Some(kind) = (res.build).and_then(|key| state.rules.catalogue.building(key)) {
            state.start_build(Some(kind as u16));
        }
        if let (Some(ask), Some(tag)) = (res.order, &state.save.meta.player) {
            state.sim.send(Command::Issue(GameCommand::OrderTechnology {
                tag: tag.clone(),
                tech: ask.tech,
                share: ask.terms.map(|t| t.0),
                priority: ask.terms.is_some_and(|t| t.1),
                site: None,
            }));
        }
        if let (true, Some(tag)) = (res.take, &state.save.meta.player) {
            focus_sent = Some((view.focus, true));
            state.sim.send(Command::Issue(GameCommand::TakeLever {
                tag: tag.clone(),
                lever: bf_sim::delegation::Lever::ResearchFocus,
            }));
        }
        if let (Some(focus), Some(tag)) = (res.focus, &state.save.meta.player) {
            focus_sent = Some((focus, focus.is_some()));
            state.sim.send(Command::Issue(GameCommand::SetResearch {
                tag: tag.clone(),
                tech: focus,
            }));
        }
    }
    state.focus_sent = focus_sent;

    // What the troops' screen ordered, now that the map is drawn.
    if let Some(states) = troops_out.frame {
        state.frame_states = Some(states);
    }
    // An act that leaves line uncovered: a point to come back to first.
    if troops_out.gap {
        state.restore_point_before(shared, Reason::Front);
    }
    for c in troops_out.commands {
        state.sim.send(Command::Issue(c));
    }
    if troops_out.close {
        state.troops = None;
    }
    if let (Some(enemy), Some(me)) = (troops_out.peace, snap.player.clone()) {
        let table = snap.treaty_table.as_deref();
        state.show_journal(super::journal::Window::peace(table, &me, &enemy));
    }

    // Choosing on the map: the bar in the window's place. The window comes back at the next frame,
    // so the key that ended the choice is not read by it too.
    let over_all =
        state.menu_open || state.edit.on || state.keys_sheet.is_some() || state.dialog_open();
    if let Some((pick, _)) = &state.pick
        && !over_all
    {
        let bar = super::map_pick::bar(ui, rect, &shared.i18n, &snap, pick, !state.lens_open);
        if bar.cancel {
            state.pick = None;
        } else {
            picked |= bar.done;
        }
    }
    if picked
        && let Some((pick, _)) = state.pick.take()
        && let Some(world) = &shared.world
    {
        super::map_pick::conclude(pick, &snap, world, state.pick_windows());
    }

    // The menu of the right click. At sea it waits a frame for the zones to be read.
    if let Some(menu) = &mut state.place_menu
        && let Some(world) = &shared.world
        && !(menu.at_sea() && shared.sea.is_none())
    {
        use super::map_menu::{self, Shown};
        let zones = zones.as_deref();
        let place = menu.place(zones);
        match map_menu::show(ui, rect, &shared.i18n, &snap, world, zones, menu) {
            Shown::Open => {}
            Shown::Closed => state.place_menu = None,
            Shown::Chosen(line) => {
                state.place_menu = None;
                if let Some(opened) = place.and_then(|p| map_menu::open(line, p, &snap, world)) {
                    state.open_from_menu(opened);
                }
            }
        }
    }

    // Government window.
    if let Some(window) = &mut state.government
        && !picking
        && !state.research_open
    {
        let size_key = window.tab.size_key();
        let mut gov_place = shared.hud.layout.folder(size_key);
        let res = super::government::show(
            ui,
            folder_room,
            super::government::Sources {
                i18n: &shared.i18n,
                catalogue: &state.rules.catalogue,
                world: shared.world.as_ref(),
                snap: &snap,
                tag: state.save.meta.player.as_deref(),
                signed: &state.signed,
            },
            window,
            &mut gov_place,
        );
        keep_folder_place(shared, size_key, gov_place, res.place_done);
        if res.open_research || res.open_technology.is_some() {
            state.open(Folder::Research);
        }
        if let (Some(key), Some(tree)) = (&res.open_technology, &state.rules.tree)
            && let Some(t) = tree.tech(key)
        {
            let era = super::research::current_era(snap.date.year);
            state
                .research_camera
                .get_or_insert_with(|| super::research::TreeCamera::new(era))
                .look_at(t);
        }
        if res.open_routes || res.open_war {
            state.open(Folder::War);
            if let Some(w) = &mut state.war {
                w.tab = Default::default();
                w.to_fronts = res.open_routes;
            }
        }
        if res.open_troops {
            state.start_troops(Default::default());
        }
        if res.open_forces_entry {
            state.show_journal(super::journal::Window {
                picked: Some("forces".to_owned()),
                ..Default::default()
            });
        }
        if let Some(id) = res.open_agenda {
            state.show_journal(super::journal::Window {
                picked: Some(id.to_owned()),
                ..Default::default()
            });
        }
        if res.open_monuments {
            state.show_journal(super::journal::Window {
                picked: Some(super::journal::MONUMENTS.to_owned()),
                ..Default::default()
            });
        }
        if let Some(good) = res.open_good {
            state.put_away();
            state.economy = Some(super::economy::Window {
                tab: super::economy::Tab::Goods,
                goods: super::goods_table::GoodsUi {
                    open: Some(good),
                    ..Default::default()
                },
                ..Default::default()
            });
        }
        if let Some(id) = res.open_agreement {
            state.show_journal(agreement(id));
        }
        // "Renegotiate" and the loans of the debt folder: the negotiation table, in the Agendas,
        // with the draft on it.
        if let Some(draft) = res.renegotiate.clone() {
            let revises = (draft.1.clauses.iter())
                .any(|c| matches!(c.kind, bf_sim::treaty::ClauseKind::ReviseDebt { .. }));
            state.show_journal(super::journal::Window {
                picked: Some(super::journal::TABLE.to_owned()),
                table: super::treaty_table::TableUi {
                    draft: Some(draft),
                    fixed: true,
                    title: Some(if revises {
                        "table-renegotiate-title"
                    } else {
                        "table-loan-title"
                    }),
                    ..Default::default()
                },
                ..Default::default()
            });
        }
        // Ships and aircraft disbanded leave service for good: a point to come back to first.
        if res
            .commands
            .iter()
            .any(|c| matches!(c, GameCommand::DisbandForces { .. }))
        {
            state.restore_point_before(shared, Reason::Disband);
        }
        if let Some(w) = &mut state.government {
            for c in std::mem::take(&mut w.orders.cancelled) {
                state.sim.send(Command::CancelOrders(c));
            }
        }
        for c in res.commands {
            if matches!(c, GameCommand::SetLaw { .. }) {
                state.restore_point_before(shared, Reason::Law);
            }
            // The nuclear test and the end of the programme: a point first.
            if matches!(
                c,
                GameCommand::NuclearTest { .. } | GameCommand::NuclearProgramme { share: None, .. }
            ) {
                state.restore_point_before(shared, Reason::War);
            }
            // Another level of mobilization moves men in or out of work for months.
            if matches!(c, GameCommand::SetMobilization { .. }) {
                state.restore_point_before(shared, Reason::War);
            }
            // Capital controls freeze every position abroad: a point first.
            if super::money_folder::moves_controls(&c, snap.government.as_deref()) {
                state.restore_point_before(shared, Reason::Exchange);
            }
            // Breaking an agreement's tariff clause on purpose (CT2): a point to go back to.
            if matches!(c, GameCommand::SetPartnerTariff { breach: true, .. }) {
                state.restore_point_before(shared, Reason::Treaty);
            }
            state.sim.send(Command::Issue(c));
        }
        if let Some(w) = &mut state.government {
            w.drafts.went(state.sim.sent());
        }
        if res.close {
            state.government = None;
        }
        if (state.government.as_mut()).is_some_and(|w| std::mem::take(&mut w.works.build)) {
            state.start_build(None);
        }
        if (state.government.as_mut()).is_some_and(|w| std::mem::take(&mut w.tariffs.map)) {
            state.start_trade();
        }
        // A power line of the works, seen on the map: its lens, with the line chosen.
        if let Some(shown) = (state.government.as_mut()).and_then(|w| w.works.lines.show.take())
            && let (Some(view), Some(world)) = (&mut shared.map_view, &shared.world)
        {
            let lens = crate::map::lens::Lens::Systems;
            super::lens_panel::choose(view, world, lens, snap.date.year);
            view.wires.choose_nothing();
            let ends = shown.states.map(|id| usize::from(id).saturating_sub(1));
            view.wires.picked = Some(ends);
            state.line_left = Some((shown.border, shown.at));
            state.frame_line = Some(ends);
            state.government = None;
        }
    }

    // Economy window.
    if state.economy.is_some()
        && !picking
        && !state.research_open
        && state.government.is_none()
        && state.journal.is_none()
    {
        let mut at = shared.hud.layout.folder(crate::hud::FOLDER);
        let res = super::economy::show(
            ui,
            folder_room,
            &shared.i18n,
            shared.world.as_ref(),
            snap.buildings.as_deref(),
            snap.methods.as_deref(),
            snap.goods.as_deref(),
            snap.works.as_deref(),
            player,
            state.economy.as_mut().expect("economy open"),
            &mut at,
        );
        keep_folder_place(shared, crate::hud::FOLDER, at, res.place_done);
        if let Some(act) = res.method {
            method_act(ui.ctx(), state, act, snap.date.year);
        }
        if res.close {
            state.economy = None;
        }
        // A state line: its panel, the window closed so the map shows.
        if let Some(id) = state.economy.as_mut().and_then(|w| w.goto.take())
            && let Some(world) = &shared.world
        {
            let s = usize::from(id).saturating_sub(1);
            state.selected = world.states.get(s).and_then(|st| st.owner);
            state.selected_state = state.selected.is_some().then_some(s);
            state.economy = None;
        }
        // What the goods tab leads to: the lens of works with the building picked, or the map of a local
        // good, the window closed so it shows.
        if let Some((kind, _)) = state.economy.as_mut().and_then(|w| w.build.take()) {
            state.start_build(Some(kind));
        }
        if let Some(good) = state.economy.as_mut().and_then(|w| w.tariff.take()) {
            state.economy = None;
            state.government = Some(super::government::Window {
                tab: super::government::Tab::Trade,
                tariffs: super::tariffs::TariffUi {
                    goods: super::tariff_goods::GoodsUi::on(good),
                    ..Default::default()
                },
                ..Default::default()
            });
        }
        if let Some(c) = state.economy.as_mut().and_then(|w| w.contract.take())
            && let Some(me) = snap.player.clone()
        {
            state.economy = None;
            state.show_journal(super::journal::Window {
                picked: Some(super::journal::TABLE.to_owned()),
                table: super::treaty_table::TableUi::supplying(&me, &c),
                ..Default::default()
            });
        }
        if let Some(good) = state.economy.as_mut().and_then(|w| w.lens.take())
            && let (Some(view), Some(world)) = (&mut shared.map_view, &shared.world)
        {
            let lens = crate::map::lens::Lens::Local(good);
            super::lens_panel::choose(view, world, lens, snap.date.year);
            state.economy = None;
        }
    }

    // Influence window.
    if state.influence.is_some()
        && !picking
        && !state.research_open
        && state.government.is_none()
        && state.journal.is_none()
    {
        let mut at = shared.hud.layout.folder(crate::hud::FOLDER);
        let res = super::influence::show(
            ui,
            folder_room,
            &shared.i18n,
            snap.influence.as_deref(),
            state.influence.as_mut().expect("influence open"),
            &mut at,
        );
        keep_folder_place(shared, crate::hud::FOLDER, at, res.place_done);
        if res.close {
            state.influence = None;
            state.economy = None;
            state.war = None;
        }
    }

    // War window.
    if state.war.is_some()
        && !picking
        && !state.research_open
        && state.government.is_none()
        && state.journal.is_none()
    {
        let mut at = shared.hud.layout.folder(crate::hud::FOLDER);
        if let Some(w) = &mut state.war {
            let table = snap.treaty_table.as_deref();
            let offers = table.iter().flat_map(|t| {
                (t.incoming.iter()).filter_map(|l| Some((l.from.clone(), l.peace(&t.me)?)))
            });
            w.offers = offers.collect();
            w.folders = snap.government.as_deref().is_some_and(|g| g.folders);
        }
        let res = super::war::show(
            ui,
            folder_room,
            &shared.i18n,
            shared.world.as_ref(),
            snap.war.as_deref(),
            snap.forces.as_deref().and_then(|f| f.army.as_ref()),
            snap.fronts.as_deref(),
            snap.fleet.as_deref(),
            state.war.as_mut().expect("war open"),
            &mut at,
        );
        keep_folder_place(shared, crate::hud::FOLDER, at, res.place_done);
        for c in res.commands {
            state.sim.send(Command::Issue(c));
        }
        if let Some(c) = res.nuclear_use {
            // A use cannot be undone: a point to come back to first.
            state.restore_point_before(shared, Reason::War);
            state.sim.send(Command::Issue(c));
        }
        // A state held: its panel, the window closed so the map shows.
        if let Some(id) = res.goto_state
            && let Some(world) = &shared.world
        {
            state.select_state(world, usize::from(id).saturating_sub(1));
            state.war = None;
        }
        if res.open_forces {
            state.open(Folder::Government(Tab::Forces));
        }
        if let Some(unit) = &res.open_unit {
            state.war = None;
            super::forces::open_unit(ui.ctx(), unit);
            state.open(Folder::Government(Tab::Forces));
        }
        // Peace goes through the negotiation table, in the Agendas, with the enemy fixed.
        if let (Some(enemy), Some(me)) = (res.peace, snap.player.clone()) {
            let table = snap.treaty_table.as_deref();
            state.show_journal(super::journal::Window::peace(table, &me, &enemy));
        } else if res.close {
            state.war = None;
        } else if res.troops {
            state.start_troops(Default::default());
        }
    }

    // Journal window.
    if state.journal.is_some() && !picking && !state.research_open && state.government.is_none() {
        let pinned = state.save.meta.pinned.clone();
        // The table of an agreement opens wider, at a size of its own.
        let two_sides = state.journal.as_ref().is_some_and(|w| w.two_sides());
        let size_key = if two_sides {
            crate::hud::FOLDER_WIDE
        } else {
            crate::hud::FOLDER
        };
        let mut journal_place = shared.hud.layout.folder(size_key);
        // A demand goes to the country selected on the map, when it is not the player's.
        let target = shared.world.as_ref().and_then(|w| {
            let c = w.countries.get(state.selected?)?;
            (Some(c.tag()) != snap.player.as_deref()).then(|| c.tag().to_owned())
        });
        let crises = super::journal::CrisisInput {
            view: snap.crises.as_deref(),
            draft: snap.crisis_draft.as_deref(),
            me: snap.player.as_deref(),
            target: target.as_deref(),
        };
        let table = super::journal::TableInput {
            view: snap.treaty_table.as_deref(),
            draft: snap.treaty_draft.as_deref(),
            flags: Some(&shared.flags),
            catalogue: state
                .rules
                .treaties
                .as_ref()
                .and_then(|t| t.clauses.as_deref()),
            today: Some(snap.date),
            agreements: snap.agreements.as_deref(),
            trade: snap.tariffs.as_deref(),
            monuments: snap.monuments.as_deref(),
            // No choice of regime counts before the first week closes.
            gold: (snap.government.as_deref())
                .filter(|_| !snap.foreseen.is_some_and(|f| f.accounts))
                .and_then(|g| g.gold.as_ref()),
            folder: snap.government.as_deref().and_then(|g| g.folder.as_ref()),
            war: snap.war.as_deref(),
            status: snap.status.as_deref(),
            forces: snap.forces.as_deref(),
            notices: Some(&state.notices.reader),
            tree: state.rules.tree.as_deref(),
        };
        let res = super::journal::show(
            ui,
            folder_room,
            &shared.i18n,
            shared.world.as_ref(),
            snap.journal.as_deref(),
            snap.liberation.as_deref(),
            snap.demands.as_deref(),
            snap.history.as_deref(),
            crises,
            table,
            &pinned,
            state.journal.as_mut().expect("journal open"),
            &mut journal_place,
        );
        if let (Some((states, tag, subject)), Some(by)) = (res.liberate, snap.player.clone()) {
            // Freeing land cannot be undone in the game: a point to go back to first.
            state.restore_point_before(shared, Reason::Liberate);
            state.sim.send(Command::Issue(GameCommand::Liberate {
                by,
                states,
                tag,
                subject,
            }));
        }
        if let Some((unit, answer)) = res.answer {
            // Some answers cannot be undone in the game: a point to go back to first.
            state.restore_point_before(shared, Reason::Demand);
            state
                .sim
                .send(Command::Issue(GameCommand::AnswerDemand { unit, answer }));
        }
        if let Some((unit, community)) = res.grant_status {
            // The status cannot be withdrawn: a point to go back to first.
            state.restore_point_before(shared, Reason::Status);
            state
                .sim
                .send(Command::Issue(GameCommand::GrantStatus { unit, community }));
        }
        keep_folder_place(shared, size_key, journal_place, res.place_done);
        for id in res.toggle_pin {
            state.toggle_pin(shared, &id, now);
        }
        // Denouncing an agreement's caps by type (AL6) breaks its clauses: a point first.
        if let (Some(agreement), Some(tag)) = (res.denounce_arms, snap.player.clone()) {
            state.restore_point_before(shared, Reason::Denounce);
            state
                .sim
                .send(Command::Issue(GameCommand::DenounceArms { tag, agreement }));
        }
        // Denouncing ends an agreement, or breaks it: a point to go back to first.
        if let (Some(agreement), Some(tag)) = (res.denounce, snap.player.clone()) {
            state.restore_point_before(shared, Reason::Denounce);
            state
                .sim
                .send(Command::Issue(GameCommand::Denounce { tag, agreement }));
        }
        // An embargo closes trade both ways from next week: a point to go back to first.
        if let (Some((enemy, on)), Some(tag)) = (res.scorch, snap.player.clone()) {
            // The order destroys what falls to the enemy: a point to come back to first.
            if on {
                state.restore_point_before(shared, Reason::Scorch);
            }
            state
                .sim
                .send(Command::Issue(GameCommand::SetScorchedEarth {
                    tag,
                    enemy,
                    on,
                }));
        }
        // Resettlement moves people for good and kills some: a point to come back to first.
        if let (Some(region), Some(tag)) = (res.resettle, snap.player.clone()) {
            state.restore_point_before(shared, Reason::Resettle);
            state
                .sim
                .send(Command::Issue(GameCommand::Resettle { tag, region }));
        }
        if let (Some((target, on)), Some(tag)) = (res.embargo, snap.player.clone()) {
            let c = GameCommand::Embargo { tag, target, on };
            if matches!(c, GameCommand::Embargo { on: true, .. }) {
                state.restore_point_before(shared, Reason::Embargo);
            }
            state.sim.send(Command::Issue(c));
        }
        // A monument takes years of the treasury's money: a point to go back to first.
        if let (Some(monument), Some(tag)) = (res.monument, snap.player.clone()) {
            state.restore_point_before(shared, Reason::Monument);
            let c = GameCommand::BuildMonument { tag, monument };
            state.sim.send(Command::Issue(c));
        }
        if let Some(key) = res.goto_monument {
            state.goto_monument = Some(key);
            state.journal = None;
        }
        // A change of exchange regime: a point to go back to first.
        if let (Some(choice), Some(tag)) = (res.gold, snap.player.clone()) {
            state.restore_point_before(shared, Reason::Exchange);
            state
                .sim
                .send(Command::Issue(GameCommand::SetGoldStandard { tag, choice }));
        }
        // Capital controls freeze every position abroad: a point first.
        if let (Some(on), Some(tag)) = (res.controls, snap.player.clone()) {
            state.restore_point_before(shared, Reason::Exchange);
            let c = GameCommand::SetCapitalControls { tag, on };
            state.sim.send(Command::Issue(c));
        }
        // Passing a treaty cap by type (AL3): every month above it is a breach. Where a secret one
        // is made is changed at will.
        for c in res.arms {
            if matches!(
                c,
                GameCommand::AllowArmsBreach { .. } | GameCommand::ConcealArmsBreach { .. }
            ) {
                state.restore_point_before(shared, Reason::Treaty);
            }
            state.sim.send(Command::Issue(c));
        }
        // The orders against the crisis are taken back at will: no point to go back to.
        if let (Some((works, hold_taxes)), Some(tag)) = (res.crisis_orders, snap.player.clone()) {
            let c = GameCommand::SetCrisisResponse {
                tag,
                works,
                hold_taxes,
            };
            state.sim.send(Command::Issue(c));
        }
        // A nuclear programme signed: a point to go back to first.
        if let (Some(share), Some(tag)) = (res.programme, snap.player.clone()) {
            state.restore_point_before(shared, Reason::Programme);
            let share = Some(share);
            state
                .sim
                .send(Command::Issue(GameCommand::NuclearProgramme { tag, share }));
        }
        if let (Some(law), Some(tag)) = (res.law, snap.player.clone()) {
            state.restore_point_before(shared, Reason::Law);
            state
                .sim
                .send(Command::Issue(GameCommand::SetLaw { tag, law }));
        }
        if let (Some(act), Some(tag)) = (res.refuse_offer, snap.player.clone()) {
            state
                .sim
                .send(Command::Issue(GameCommand::RefuseOffer { tag, act }));
        }
        // The land of an offer: its panel, the window closed so the map shows.
        if let Some(s) = res.goto_state
            && let Some(world) = &shared.world
        {
            state.select_state(world, s);
            state.journal = None;
        }
        // The proposal on the negotiation table, too.
        if res.treaty_draft != state.treaty_draft {
            state.treaty_draft.clone_from(&res.treaty_draft);
            state
                .sim
                .send(Command::TreatyDraft(res.treaty_draft.clone()));
        }
        if let (Some(sent), Some(tag)) = (res.treaty, snap.player.clone()) {
            use super::treaty_table::Sent;
            match sent {
                Sent::Propose(to, proposal) => {
                    // The other side may sign it on Monday: a point to go back to first.
                    state.restore_point_before(shared, Reason::Treaty);
                    state.sim.send(Command::Issue(GameCommand::ProposeTreaty {
                        tag,
                        to,
                        proposal,
                    }));
                }
                Sent::Answer(id, answer) => {
                    // Accepting signs it; a counter may be accepted on Monday.
                    if !matches!(answer, bf_sim::treaty_table::ProposalAnswer::Refuse) {
                        state.restore_point_before(shared, Reason::Treaty);
                    }
                    state.sim.send(Command::Issue(GameCommand::AnswerProposal {
                        tag,
                        id,
                        answer,
                    }));
                }
            }
        }
        // The demand being drafted is weighed by the simulation thread.
        if res.draft != state.crisis_draft {
            state.crisis_draft.clone_from(&res.draft);
            state.sim.send(Command::CrisisDraft(res.draft.clone()));
        }
        if let Some(tag) = snap.player.clone() {
            // Demanding and declaring start what cannot be undone: a point to go back to first.
            if let Some((target, demand)) = res.crisis_demand {
                state.restore_point_before(shared, Reason::War);
                state.sim.send(Command::Issue(GameCommand::Demand {
                    tag: tag.clone(),
                    target,
                    demand,
                    weeks: None,
                }));
            }
            if let Some((crisis, accept)) = res.crisis_answer {
                state.restore_point_before(shared, Reason::War);
                state.sim.send(Command::Issue(GameCommand::AnswerCrisis {
                    tag: tag.clone(),
                    crisis,
                    accept,
                }));
            }
            if let Some((war, honour)) = res.call_answer {
                // Honoured, the country enters a war; refused, the breach is on the record.
                state.restore_point_before(shared, Reason::War);
                state.sim.send(Command::Issue(GameCommand::AnswerCall {
                    tag: tag.clone(),
                    war,
                    honour,
                }));
            }
            if let Some((crisis, war)) = res.declare {
                state.restore_point_before(shared, Reason::War);
                state
                    .sim
                    .send(Command::Issue(GameCommand::Declare { tag, crisis, war }));
            }
        }
        if let (Some(on), Some(tag)) = (res.mobilize, state.save.meta.player.clone()) {
            // Mobilizing moves men out of work for months: a point to come back to first.
            state.restore_point_before(shared, Reason::War);
            state
                .sim
                .send(Command::Issue(GameCommand::Mobilize { tag, on }));
        }
        if let (Some(on), Some(tag)) = (res.literacy, state.save.meta.player.clone()) {
            state
                .sim
                .send(Command::Issue(GameCommand::LiteracyCampaign { tag, on }));
        }
        if let (Some(months), Some(tag)) = (res.service_months, state.save.meta.player.clone()) {
            // A longer service keeps men out of work for years: a point to come back to first.
            state.restore_point_before(shared, Reason::Service);
            state
                .sim
                .send(Command::Issue(GameCommand::SetServiceMonths {
                    tag,
                    months,
                }));
        }
        if res.open_war {
            state.open(Folder::War);
        }
        if let Some(screen) = res.open {
            state.open(match screen {
                crate::journal::Screen::Budget => Folder::Government(Tab::Budget),
                crate::journal::Screen::Money => Folder::Government(Tab::Money),
                crate::journal::Screen::Debt => Folder::Government(Tab::Ledger),
                crate::journal::Screen::Laws => Folder::Government(Tab::Laws),
                crate::journal::Screen::Forces => Folder::Government(Tab::Forces),
                crate::journal::Screen::Works => Folder::Government(Tab::Works),
                crate::journal::Screen::Trade => Folder::Government(Tab::Trade),
                crate::journal::Screen::Research => Folder::Research,
            });
        }
        if res.close {
            state.journal = None;
            state.influence = None;
            state.economy = None;
            state.war = None;
        }
    }

    // A window asked for a choice on the map: it steps aside from the next frame on.
    if let Some(r) = super::map_pick::asked(state.pick_windows())
        && let Some(world) = &shared.world
    {
        state.start_pick(r, world);
    }

    // HUD panels and presets, in and out of the edit mode; the map lenses, folded or not.
    if !state.menu_open {
        let ctx = ui.ctx().clone();
        let mut changed = false;
        if keys::fired(&ctx, id::HUD_EDIT_BLOCKS) {
            super::hud_edit::edit_blocks(&mut state.edit, super::hud_edit::Blocks::Country);
        }
        if keys::fired(&ctx, id::HUD_EDIT_SECTIONS) {
            super::hud_edit::edit_blocks(&mut state.edit, super::hud_edit::Blocks::Overview);
        }
        if keys::fired(&ctx, id::LENS_PICKER) && !shared.hud.layout.map_modes_open {
            toggle_lens_picker(state);
        }
        if keys::fired(&ctx, id::LENS_KEEP_OPEN) {
            shared.hud.layout.map_modes_open = !shared.hud.layout.map_modes_open;
            state.lens_open = false;
            changed = true;
        }
        if keys::fired(&ctx, id::MODE_TRADE) {
            state.toggle_trade();
        } else if let (Some(view), Some(world)) = (&mut shared.map_view, &shared.world)
            && let Some(mode) = id::MODES.iter().position(|c| keys::fired(&ctx, c))
        {
            // Another mode takes the place of the lens of trade.
            state.trade = None;
            let lens = super::lens_panel::mode_lens(mode, view.lens);
            super::lens_panel::choose(view, world, lens, snap.date.year);
        }
        for (p, cmd) in PanelId::ALL.into_iter().zip(id::HUD_PANELS) {
            if keys::fired(&ctx, cmd) {
                crate::hud::toggle_panel(&mut shared.hud, p);
                changed = true;
            }
        }
        for (p, cmd) in crate::hud::Preset::CHOICES.into_iter().zip(id::HUD_PRESETS) {
            if keys::fired(&ctx, cmd) {
                crate::hud::apply_preset(&mut shared.hud, p);
                changed = true;
            }
        }
        if changed {
            shared.persist_hud();
        }
    }

    // The notices, over the windows: what they tell of does not wait for one to close.
    let proposals = state.rules.switches.ai_agreements;
    state.notices.look(&snap, answered, proposals);
    let asking = state.keys_sheet.is_some() || state.naming.is_some();
    let away = state.research_open || state.over_map();
    // These have no place for the stack, but an answer that is due does not wait for them.
    let busy = picking || away;
    if !busy
        && state.government.is_none()
        && let Some(entry) = state.journal.as_ref().and_then(|w| w.picked.as_deref())
    {
        state.notices.reader.see_entry(entry);
    }
    let hidden = state.menu_open || state.edit.on || asking || (busy && !state.notices.stands());
    if let Some(time) = place(PanelId::Time).filter(|_| !hidden && player.is_some()) {
        // Nor the public queue, with the lens of works open.
        let panel = build_queue
            .or_else(|| place(PanelId::CountryPanel).filter(|_| state.selected.is_some()));
        let dock = super::notices::dock(rect, place(PanelId::Country), time, panel);
        let src = super::notices::Source {
            i18n: &shared.i18n,
            world: shared.world.as_ref(),
            tree: state.rules.tree.as_deref(),
        };
        let calm = shared.settings.reduce_motion;
        let country = place(PanelId::Country);
        (state.notices).keep_to(super::notices::room(rect, dock, country, panel));
        let bars = country.into_iter().chain([time]).collect();
        (state.notices).keep_off(bars, super::window_drawn(ui.ctx()));
        if let Some(to) = state.notices.show(ui, dock, &src, calm, busy) {
            let ctx = ui.ctx().clone();
            follow(state, &ctx, &snap, shared.world.as_ref(), to);
        }
    }

    // Arranging the HUD: over everything but the in-game menu; the other keys wait.
    if keys::fired(ui.ctx(), id::HUD_EDIT) && !state.menu_open {
        toggle_hud_edit(state);
    }
    if state.edit.on && !state.menu_open {
        let res = super::hud_edit::show(
            ui,
            rect,
            &shared.i18n,
            &shared.paths.config.clone(),
            &mut shared.hud,
            &sizes,
            &mut state.edit,
        );
        if res.save {
            shared.persist_hud();
        }
        if let Some(m) = res.message {
            shared.toast(m, now);
        }
        if keys::fired(ui.ctx(), id::BACK) {
            super::hud_edit::toggle(&mut state.edit);
        }
        return out;
    }

    // Keyboard: every key arrives as a command.
    let ctx = ui.ctx().clone();
    // The sheet of keys answers Back first, and F1 opens or closes it from anywhere.
    let sheet_back = state.keys_sheet.is_some() && keys::fired(&ctx, id::BACK);
    if sheet_back {
        state.keys_sheet = None;
    } else if keys::fired(&ctx, id::KEYS_SHEET) {
        state.keys_sheet = match state.keys_sheet {
            Some(_) => None,
            None => {
                count_shortcut_use(shared);
                Some(Default::default())
            }
        };
    }
    let fired = |cmd: &str| keys::fired(&ctx, cmd) && !(sheet_back && cmd == id::BACK);
    if state.unsaved.is_some() {
        // The dialog waits for its answer.
    } else if !state.menu_open {
        // The key of the government opens its first folder, and closes any of them.
        if fired(id::GOVERNMENT) {
            let open = state.government.as_ref().map(|w| w.tab);
            state.toggle(Folder::Government(open.unwrap_or_default()));
        }
        for folder in folders_rail::ALL {
            if fired(folder.command()) {
                state.toggle(folder);
            }
        }
        if fired(id::PEN) && can_draw {
            toggle_pen(state);
        }
        if fired(id::COUNTRY) {
            state.selected = player;
            state.selected_state = None;
        }
        if fired(id::PAUSE) {
            state.sim.send(Command::SetPaused(!snap.paused));
        }
        if fired(id::SPEED_DOWN) {
            state
                .sim
                .send(Command::SetSpeed(snap.speed.saturating_sub(1).max(1)));
        }
        if fired(id::SPEED_UP) {
            state.sim.send(Command::SetSpeed((snap.speed + 1).min(5)));
        }
        if let Some(s) = id::SPEEDS.iter().position(|c| fired(c)) {
            state.sim.send(Command::SetSpeed(s as u8 + 1));
        }
        if fired(id::MENU) {
            state.menu_open = true;
            state.sim.send(Command::SetPaused(true));
        } else if fired(id::BACK) {
            if state.notices.is_open() {
                state.notices.close();
            } else if state.lens_open {
                state.lens_open = false;
            } else if state.place_menu.is_some() {
                state.place_menu = None;
            } else if let Some(lens) = &mut state.trade {
                // A list open over it, then the sheet of a country, close first.
                if !egui::Popup::is_any_open(ui.ctx()) && !lens.back() {
                    state.trade = None;
                }
            } else if state.build.is_some() {
                // A list open over it closes itself first.
                if !egui::Popup::is_any_open(ui.ctx()) {
                    state.build = None;
                }
            } else if state.troops.is_some() && !picking {
                // One level up at a time: a list open over it, what waits for an answer, the
                // place open, and then the screen.
                if !egui::Popup::is_any_open(ui.ctx())
                    && !state.troops.as_mut().is_some_and(|l| l.back())
                {
                    state.troops = None;
                }
            } else if picking {
                // The bar over the map reads Escape itself.
            } else if pen_active {
                if !writing {
                    state.pen.leave();
                }
            } else if state.research_open {
                state.research_open = false;
            } else if state.government.as_mut().is_some_and(|w| w.escape()) {
                // Up from the payroll to the budget.
            } else if state.population_open {
                state.population_open = false;
            } else if state.government.is_some() {
                state.government = None;
            } else if egui::Popup::is_any_open(ui.ctx()) {
                // A list open over a window closes itself.
            } else if state.journal.as_mut().is_some_and(|w| w.escape()) {
                // Up from a decision to the agendas.
            } else if state.economy.as_mut().is_some_and(|w| w.escape()) {
                // Up from the page of a method to the buildings.
            } else if state.journal.is_some()
                || state.influence.is_some()
                || state.economy.is_some()
            {
                state.journal = None;
                state.influence = None;
                state.economy = None;
                state.war = None;
            } else if state.war.is_some() {
                state.war = None;
            } else if let Some(view) = (shared.map_view.as_mut()).filter(|v| v.wires.chosen()) {
                // The choice of a power line, before what was selected under it.
                view.wires.choose_nothing();
                state.line_cancel = None;
            } else if state.selected_state.is_some() {
                // Up from the state to its country.
                state.selected_state = None;
            } else if state.selected.is_some() {
                state.selected = None;
                state.selected_state = None;
            } else {
                state.menu_open = true;
                state.sim.send(Command::SetPaused(true));
            }
        }
    } else if fired(id::BACK) || fired(id::MENU) {
        state.menu_open = false;
    }
    if fired(id::SAVE) && state.unsaved.is_none() {
        state.write(shared, now);
    }
    if !state.dialog_open() {
        if fired(id::QUICK_SAVE) {
            quick_save(state, shared);
        }
        if fired(id::QUICK_LOAD) {
            out = out.or_else(|| quick_load(state, shared, now));
        }
        if fired(id::SAVE_NAMED) {
            state.naming = Some(default_point_name(shared, &state.save, &snap));
            state.menu_open = false;
        }
    }
    if fired(id::SETTINGS) || fired(id::KEYS) {
        state.menu_open = false;
        if fired(id::KEYS) {
            shared.key_editor = Some(super::keys_editor::State::default());
        }
        out = Some(Transition::Settings);
    }

    // In-game menu
    if state.menu_open {
        ui.painter().rect_filled(rect, 0, color::SCRIM);
        let panel = Rect::from_center_size(rect.center(), egui::vec2(360.0, 400.0));
        keys::cover(ui, rect);
        super::frame(ui, panel, "game-menu");
        ui.interact(
            rect,
            ui.make_persistent_id("menu-block"),
            Sense::click_and_drag(),
        );
        region(ui, panel.shrink(space::XL), |ui| {
            ui.spacing_mut().item_spacing.y = space::SM;
            ui.vertical_centered(|ui| bf_ui_kit::title(ui, &shared.tr("game-menu")));
            bf_ui_kit::gap(ui, space::SM);
            let resume = Button::primary(&shared.tr("game-menu-resume"))
                .width(f32::INFINITY)
                .show(ui);
            if resume.clicked() || keys::single(ui, "menu.resume", 'R', resume.rect) {
                state.menu_open = false;
            }
            let save = Button::secondary(&shared.tr("game-menu-save"))
                .width(f32::INFINITY)
                .show(ui);
            if keys::pressed(ui, id::SAVE, &save) {
                state.write(shared, now);
            }
            bf_ui_kit::columns(ui, 2, |cols| {
                let quick = Button::secondary(&shared.tr("game-menu-quick-save"))
                    .width(f32::INFINITY)
                    .show(&mut cols[0]);
                let quick = quick.on_hover_text(keys::tip(
                    cols[0].ctx(),
                    &shared.tr("game-menu-quick-save"),
                    id::QUICK_SAVE,
                ));
                if keys::pressed(&cols[0], id::QUICK_SAVE, &quick) {
                    quick_save(state, shared);
                }
                let has_quick = points::save_path(&state.save, points::QUICK).is_file();
                let load = Button::secondary(&shared.tr("game-menu-quick-load"))
                    .width(f32::INFINITY)
                    .enabled(has_quick)
                    .show(&mut cols[1]);
                let load = load.on_hover_text(keys::tip(
                    cols[1].ctx(),
                    &shared.tr("game-menu-quick-load"),
                    id::QUICK_LOAD,
                ));
                if has_quick && keys::pressed(&cols[1], id::QUICK_LOAD, &load) {
                    out = quick_load(state, shared, now);
                }
            });
            let named = Button::secondary(&shared.tr("game-menu-save-named"))
                .width(f32::INFINITY)
                .show(ui);
            if keys::pressed(ui, id::SAVE_NAMED, &named) {
                state.naming = Some(default_point_name(shared, &state.save, &snap));
                state.menu_open = false;
            }
            let hud = Button::secondary(&shared.tr("game-menu-hud"))
                .width(f32::INFINITY)
                .show(ui);
            if keys::pressed(ui, id::HUD_EDIT, &hud) {
                state.menu_open = false;
                toggle_hud_edit(state);
            }
            let settings = Button::secondary(&shared.tr("menu-settings"))
                .width(f32::INFINITY)
                .show(ui);
            if keys::pressed(ui, id::SETTINGS, &settings) {
                state.menu_open = false;
                out = Some(Transition::Settings);
            }
            let exit = Button::ghost(&shared.tr("game-menu-exit"))
                .width(f32::INFINITY)
                .show(ui);
            if exit.clicked() || keys::single(ui, "menu.exit", 'Q', exit.rect) {
                state.menu_open = false;
                out = state.leave(shared, now, Leave::Menu);
            }
        });
    }
    // Saving with a name: a small dialog over the map.
    if let Some(mut name) = state.naming.take() {
        let mut keep = true;
        dialog(ui, rect, "save-named", egui::vec2(420.0, 200.0), |ui| {
            bf_ui_kit::heading(ui, &shared.tr("points-name-title"));
            let field = bf_ui_kit::text_field(ui, &mut name, ui.available_width());
            if !field.has_focus() && !field.lost_focus() {
                field.request_focus();
            }
            let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            ui.horizontal(|ui| {
                let ok = Button::primary(&shared.tr("points-name-save")).show(ui);
                let cancel = Button::ghost(&shared.tr("points-name-cancel")).show(ui);
                if (ok.clicked() || enter) && !name.trim().is_empty() {
                    let text = shared.i18n.tr_args(
                        "points-saved-named",
                        &[("name", bf_i18n::Arg::String(name.trim().to_owned()))],
                    );
                    state.write_point(Kind::Manual, Some(name.trim().to_owned()), Some(text), true);
                    keep = false;
                }
                if cancel.clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    keep = false;
                }
            });
        });
        if keep {
            state.naming = Some(name);
        }
    }
    if let Some(unsaved) = state.unsaved.take() {
        out = unsaved_dialog(state, shared, ui, rect, unsaved).or(out);
    }
    if state.tips_banner && shared.keys.hint_mode() {
        super::shortcuts_chip::banner(ui, rect, shared);
    }
    if let Some(mut sheet) = state.keys_sheet.take()
        && super::keys_sheet::show(ui, rect, shared, &mut sheet)
    {
        state.keys_sheet = Some(sheet);
    }
    out
}

/// A small sheet over the map that takes the clicks, and its content.
fn dialog(ui: &mut Ui, rect: Rect, name: &str, size: egui::Vec2, add: impl FnOnce(&mut Ui)) {
    ui.painter().rect_filled(rect, 0, color::SCRIM);
    let panel = Rect::from_center_size(rect.center(), size);
    keys::cover(ui, rect);
    super::frame(ui, panel, name);
    let block = ui.make_persistent_id((name, "block"));
    ui.interact(rect, block, Sense::click_and_drag());
    region(ui, panel.shrink(space::XL), |ui| {
        ui.spacing_mut().item_spacing.y = space::MD;
        add(ui);
    });
}

/// The campaign could not be saved on the way out: try again, go without it, or stay.
fn unsaved_dialog(
    state: &mut State,
    shared: &mut Shared,
    ui: &mut Ui,
    rect: Rect,
    unsaved: Unsaved,
) -> Option<Transition> {
    let now = ui.input(|i| i.time);
    let (mut again, mut go, mut stay) = (false, false, false);
    dialog(ui, rect, "unsaved", egui::vec2(520.0, 240.0), |ui| {
        bf_ui_kit::heading(ui, &shared.tr("game-unsaved-title"));
        let why = bf_i18n::Arg::String(unsaved.why.clone());
        let text = shared.i18n.tr_args("game-unsaved-text", &[("error", why)]);
        bf_ui_kit::small_in(ui, &text, 5);
        ui.horizontal(|ui| {
            again = Button::primary(&shared.tr("game-unsaved-again"))
                .show(ui)
                .clicked();
            go = Button::secondary(&shared.tr("game-unsaved-go"))
                .show(ui)
                .clicked();
            stay = Button::ghost(&shared.tr("game-unsaved-stay"))
                .show(ui)
                .clicked();
        });
        stay |= ui.input(|i| i.key_pressed(egui::Key::Escape));
    });
    if again {
        return state.leave(shared, now, unsaved.to);
    }
    if go {
        return Some(state.gone(unsaved.to));
    }
    if !stay {
        state.unsaved = Some(unsaved);
    }
    None
}

/// The player used the shortcuts (the key tips turned on, the sheet opened): counted from the
/// first campaign on, so the chip fades after a few.
fn count_shortcut_use(shared: &mut Shared) {
    if let Some(n) = &mut shared.settings.shortcut_uses
        && *n < super::shortcuts_chip::FADE_AFTER
    {
        *n += 1;
        shared.persist_settings();
    }
}

/// The quick save: the campaign's state and the quick slot, replaced each time.
fn quick_save(state: &mut State, shared: &Shared) {
    let text = shared.tr("points-saved-quick");
    state.write_point(Kind::Quick, None, Some(text), true);
}

/// Goes back to the quick save, if there is one.
fn quick_load(state: &mut State, shared: &mut Shared, now: f64) -> Option<Transition> {
    if !points::save_path(&state.save, points::QUICK).is_file() {
        shared.toast(shared.tr("points-no-quick"), now);
        return None;
    }
    state.go_back_to(shared, now, points::QUICK)
}

/// What the name field starts with: the country and the date.
fn default_point_name(shared: &Shared, save: &Save, snap: &crate::sim::Snapshot) -> String {
    let date = crate::text::date_long(&shared.i18n, snap.date);
    match &save.meta.player {
        Some(tag) => format!("{} · {date}", country_name(&shared.i18n, tag)),
        None => date,
    }
}

/// Megabytes, one decimal, in the player's language.
pub fn mb(i18n: &bf_i18n::I18n, bytes: u64) -> String {
    i18n.decimal(bytes as f64 / 1e6, 1)
}

/// The lens of trade over the map: its clicks, its panels, and the orders it gives.
fn trade_over(
    ui: &mut Ui,
    places: &super::trade_lens::Places,
    snap: &Snapshot,
    (i18n, world): (&bf_i18n::I18n, &crate::world::World),
    lens: &mut super::trade_lens::Lens,
    sim: &SimHandle,
    response: &crate::map::MapResponse,
) -> super::trade_lens::Shut {
    let read = snap.trade_lens.as_deref();
    let owner_at = |id: u16| world.provinces.get(usize::from(id).checked_sub(1)?)?.owner;
    let hovered = response.hovered_province.and_then(owner_at);
    if let Some(c) = response.clicked_province.and_then(owner_at)
        && let Some(line) = read.and_then(|v| v.countries.iter().find(|l| l.country == c))
    {
        lens.pick(&line.tag);
    }
    let ask = lens.ask();
    if lens.sent.as_ref() != Some(&ask) {
        lens.sent = Some(ask.clone());
        sim.send(Command::TradeAsk(Some(ask)));
    }
    let home = read.and_then(|v| world.countries.iter().position(|c| c.tag() == v.tag));
    let hostility = |c: usize| {
        let (me, it) = (u16::try_from(home?).ok()?, u16::try_from(c).ok()?);
        Some(snap.relations.as_ref()?.measures.hostility(me, it))
    };
    let reputation = |tag: &str| {
        let a = snap.agreements.as_deref().filter(|a| a.reputation_on)?;
        let line = a.reputation.iter().find(|l| l.tag == tag);
        let Some(l) = line.filter(|l| l.general > 0.0 && l.gdp > 0.0) else {
            return Some(i18n.tr("trade-lens-reputation-clean"));
        };
        let share = bf_i18n::Arg::String(i18n.decimal(100.0 * l.general / l.gdp, 1));
        Some(i18n.tr_args("trade-lens-reputation", &[("share", share)]))
    };
    let folder = (snap.government.as_deref())
        .and_then(|g| g.folder.as_ref())
        .is_some_and(|f| !f.points_taken);
    let src = super::trade_lens::Sources {
        i18n,
        world,
        view: read,
        deals: snap.deals.as_deref(),
        tariffs: snap.tariffs.as_deref(),
        hostility: &hostility,
        reputation: &reputation,
        folder,
        hovered: hovered.zip(ui.input(|i| i.pointer.hover_pos())),
    };
    super::trade_lens::show(ui, places, &src, lens)
}

/// The Agendas on the agreements in force, at the one of this id.
fn agreement(id: u32) -> super::journal::Window {
    super::journal::Window {
        picked: Some(super::journal::AGREEMENTS.to_owned()),
        agreements: super::agreements::AgreementsUi {
            sought: Some(id),
            ..Default::default()
        },
        ..Default::default()
    }
}

/// What the lens of trade asked for outside it: the table of partners, the negotiation table with
/// the agreement on it, the embargo decision, the clause to break.
fn trade_done(state: &mut State, asked: super::trade_lens::Shut) {
    if let Some(id) = asked.agreement {
        state.show_journal(agreement(id));
        return;
    }
    for c in asked.commands {
        state.sim.send(Command::Issue(c));
    }
    if asked.close {
        state.trade = None;
    }
    if asked.to_table || asked.breach.is_some() {
        state.show_government(super::government::Window {
            tab: Tab::Trade,
            tariffs: super::tariffs::TariffUi {
                picked: asked.breach.iter().map(|(t, _)| t.clone()).collect(),
                confirm: asked.breach,
                to_partners: true,
                ..Default::default()
            },
            ..Default::default()
        });
    }
    let agenda = if let Some(draft) = asked.propose {
        super::journal::Window {
            picked: Some(super::journal::TABLE.to_owned()),
            table: super::treaty_table::TableUi {
                draft: Some(draft),
                fixed: true,
                drawer: super::treaty_table::Drawer::Trade,
                ..Default::default()
            },
            ..Default::default()
        }
    } else if let Some((tag, lift)) = asked.embargo {
        super::journal::Window {
            picked: Some(super::journal::EMBARGO.to_owned()),
            embargo: super::embargo::EmbargoUi {
                target: (!lift).then(|| tag.clone()),
                lift: lift.then_some(tag),
                ..Default::default()
            },
            ..Default::default()
        }
    } else {
        return;
    };
    state.show_journal(agenda);
}

/// Does what a click on an object of the table asks for.
fn open_from_desk(
    ctx: &egui::Context,
    shared: &mut Shared,
    state: &mut State,
    snap: &crate::sim::Snapshot,
    go: super::desk::Go,
) {
    use super::desk::Go;
    match go {
        Go::Folder(tab) => state.open(Folder::Government(tab)),
        Go::Laws(law) => {
            if let (Some(law), Some(tag)) = (law, &snap.player)
                && let Some(view) = crate::laws_view::Catalogue::shared()
                    .and_then(|c| c.country(tag, snap.laws.as_deref()))
            {
                let law = usize::from(law);
                super::laws::open_law(ctx, tag, view.law_group(law), law);
            }
            state.open(Folder::Government(Tab::Laws));
        }
        Go::Agendas(picked) => {
            state.show_journal(super::journal::Window {
                picked,
                ..Default::default()
            });
        }
        Go::Pen => toggle_pen(state),
        Go::Sound => {
            shared.settings.muted = !shared.settings.muted;
            shared.persist_settings();
        }
    }
}

/// Turns the HUD edit mode on or off; the windows close so every panel shows (a command calls
/// this).
pub fn toggle_hud_edit(state: &mut State) {
    super::hud_edit::toggle(&mut state.edit);
    state.lens_open = false;
    if state.edit.on {
        state.put_away();
    }
}

/// Room the country panel leaves on the right for its scroll bar.
const SIDE_GUTTER: f32 = 12.0;
/// How near the map comes to show the place of a monument.
const SITE_ZOOM: f32 = 40.0;

/// The height the rack of folders has between the country's figures and the folded map modes: the
/// same with a window open, which hides those, so that the folders keep their size.
fn rack_room(shared: &Shared, ctx: &egui::Context, screen: Rect) -> f32 {
    let figures = top_bar::corner_size(shared.hud.layout.tiles().len()).y + crate::hud::GAP * 2.0;
    let modes = super::lens_panel::folded_size(
        (shared.map_view.as_ref())
            .map_or(crate::map::lens::Lens::Political, |v| strip_lens(v, screen)),
        (true, super::large(ctx)),
        folded_picker(),
    );
    screen.height() - figures.max(top_bar::LEFT_BOTTOM) - modes.y - crate::hud::GAP * 2.0
}

/// The size each panel of the HUD asks for now; a panel not on screen asks for none.
fn hud_sizes(
    state: &State,
    shared: &Shared,
    ctx: &egui::Context,
    screen: Rect,
    player: Option<usize>,
) -> std::collections::BTreeMap<PanelId, egui::Vec2> {
    let mut out = std::collections::BTreeMap::new();
    let editing = state.edit.on;
    // The lens of works takes the room of the panels, as a window does.
    let window = state.map_covered() || state.over_map();
    if player.is_some() {
        out.insert(
            PanelId::Country,
            top_bar::corner_size(shared.hud.layout.tiles().len()),
        );
    }
    out.insert(PanelId::Time, top_bar::time_size(screen));
    // The rack stays beside every folder; a choice on the map and the lens of works take its room.
    let rack = folders_rail::rack(rack_room(shared, ctx, screen)).size;
    let folders = state.pick.is_none() && !state.over_map();
    if editing || (player.is_some() && folders) {
        out.insert(PanelId::Folders, rack);
    }
    // The windows cover the map; the mode picker and the overview would show through.
    if let Some(view) = &shared.map_view
        && (editing || !window)
    {
        out.insert(
            PanelId::MapModes,
            if shared.hud.layout.map_modes_open {
                // Kept open, it may take most of the screen's height; the list scrolls past it.
                with_pen_button(super::lens_panel::size(
                    ctx,
                    view.lens,
                    screen.height() - top_bar::LEFT_BOTTOM - crate::hud::GAP * 2.0,
                ))
            } else {
                super::lens_panel::folded_size(
                    strip_lens(view, screen),
                    (
                        (shared.world.as_ref()).is_some_and(|w| {
                            let zoom = view.camera.as_ref().map_or(1.0, |c| c.zoom);
                            super::lens_panel::strip_strokes(w, zoom)
                        }),
                        super::large(ctx),
                    ),
                    folded_picker(),
                )
            },
        );
    }
    if editing || !window {
        out.insert(PanelId::Outliner, super::outliner::size(ctx, &state.fold));
    }
    // A window covers the country panel too: it would show through the window's edge. The
    // selection stays (a demand goes to the country picked), only the panel waits.
    // So it does while a choice is made on the map, which then has the room.
    let waits = window || state.pick.is_some();
    if (state.selected.is_some() && !waits) || (editing && player.is_some()) {
        out.insert(
            PanelId::CountryPanel,
            egui::vec2(
                380.0,
                (screen.height() - top_bar::RIGHT_BOTTOM - space::LG).max(240.0),
            ),
        );
    }
    if super::shortcuts_chip::shown(shared) && (editing || !window) {
        out.insert(PanelId::Shortcuts, super::shortcuts_chip::size(shared, ctx));
    }
    out
}

/// Keeps where the player left a folder, for all of them, and the size it was given under `size`;
/// writes the layout once the move ends.
fn keep_folder_place(shared: &mut Shared, size: &str, place: crate::hud::WindowPlace, done: bool) {
    if shared.hud.layout.folder(size) != place {
        shared.hud.layout.set_folder(size, place);
    }
    if done {
        shared.persist_hud();
    }
}

/// Opens the screen a block of the country figures reads from.
fn open_from_tile(state: &mut State, player: Option<usize>, open: super::tiles::Open) {
    use super::tiles::Open;
    let budget = |tab| Folder::Government(tab);
    match open {
        Open::Budget => state.open(budget(Tab::Budget)),
        Open::Works => state.open(budget(Tab::Works)),
        Open::Money => state.open(budget(Tab::Money)),
        Open::Debt => state.open(budget(Tab::Ledger)),
        Open::Governing => state.open(budget(Tab::Governing)),
        Open::Research => state.open(Folder::Research),
        // Its panel is over the map, clear of folders.
        Open::Country => {
            state.put_away();
            state.selected = player;
            state.selected_state = None;
        }
        Open::Population(section) => {
            // The figures of the bar are the whole country's.
            state.open(Folder::Population);
            state.population = super::population::Scope(None);
            state.population_to = Some(section);
        }
        // The bar counts the metropole, and so does the table it opens.
        Open::States(sort) => {
            state.open(Folder::Economy);
            if let Some(w) = &mut state.economy {
                w.tab = super::economy::Tab::States;
                w.place = super::economy::Place::Metropole;
                w.search.clear();
                w.states = super::states_table::StatesUi {
                    sort,
                    ascending: false,
                };
            }
        }
    }
}

/// Hands the screens the change of method read a year ahead, and the simulation what they ask for:
/// it stops reading a moment after the last screen that showed it.
fn ask_method(
    ctx: &egui::Context,
    state: &mut State,
    read: Option<&std::sync::Arc<crate::method_ahead_view::AheadView>>,
) {
    use crate::method_ahead_view as ahead;
    const KEPT: f64 = 2.0;
    ahead::keep(ctx, read);
    let now = ctx.input(|i| i.time);
    let before = state.method_asked.map(|(ask, _)| ask);
    match ahead::wanted(ctx) {
        Some(ask) => state.method_asked = Some((ask, now)),
        None if state.method_asked.is_some_and(|(_, at)| now - at > KEPT) => {
            state.method_asked = None;
        }
        None => {}
    }
    let after = state.method_asked.map(|(ask, _)| ask);
    if before != after {
        state.sim.send(Command::MethodAsk(after));
    }
}

/// What a click on the symbol of a production method asks for.
fn method_act(ctx: &egui::Context, state: &mut State, act: super::methods::Act, year: i32) {
    let key = match act {
        super::methods::Act::Command(c) => {
            state.sim.send(Command::Issue(c));
            return;
        }
        super::methods::Act::Ownership => {
            super::laws::ask_group(ctx, "ownership");
            state.open(Folder::Government(Tab::Laws));
            return;
        }
        super::methods::Act::Sheet(ask) => {
            // From a panel over the map too: the folder opens on the page.
            state.open(Folder::Economy);
            if let Some(w) = &mut state.economy {
                w.sheet = Some(super::method_sheet::Sheet::new(ask));
            }
            return;
        }
        super::methods::Act::Build(kind) => {
            state.start_build(Some(kind));
            return;
        }
        super::methods::Act::Research(key) => key,
    };
    state.open(Folder::Research);
    if let Some(t) = state.rules.tree.as_ref().and_then(|tree| tree.tech(&key)) {
        let era = super::research::current_era(year);
        state
            .research_camera
            .get_or_insert_with(|| super::research::TreeCamera::new(era))
            .look_at(t);
    }
}

/// Turns the drawing over the map on or off (a command calls this).
pub fn toggle_pen(state: &mut State) {
    if state.pen.on {
        state.pen.leave();
    } else {
        state.pen.on = true;
        state.lens_open = false;
    }
}

/// The map mode picker's place with room for the drawing button on its right: both are the
/// map's.
fn with_pen_button(picker: egui::Vec2) -> egui::Vec2 {
    egui::vec2(
        picker.x + space::SM + super::pen::BUTTON,
        picker.y.max(super::pen::BUTTON),
    )
}

/// The folded picker and the drawing button, side by side.
fn folded_picker() -> egui::Vec2 {
    with_pen_button(super::lens_panel::BUTTON)
}

/// The lens whose strip stands over the folded picker. On a small screen the one of the systems
/// makes way for the card of the line being chosen.
fn strip_lens(view: &crate::map::MapView, screen: Rect) -> crate::map::lens::Lens {
    if view.wires.on_line() && super::lines_map::narrow(screen) {
        return crate::map::lens::Lens::Political;
    }
    view.lens
}

/// Room left round the ends of a power line, and round the states a figure of the power systems
/// leads to, in points.
const LINE_ROUND: f32 = 80.0;
/// Room left round the ground of the largest system when the lens opens.
const GROUND_ROUND: f32 = 24.0;
/// Room at the foot of the map for the card of the line.
const LINE_CARD: f32 = 220.0;

/// `clear` without the room of the card at the foot of the map.
fn above_card(mut clear: Rect, map: Rect) -> Rect {
    let top = map.bottom() - LINE_CARD.min(map.height() * 0.4);
    clear.max.y = clear.max.y.min(top.max(clear.min.y));
    clear
}

/// The part of the map no panel covers: each panel takes the side that costs the least.
fn clear_of(map: Rect, panels: &[Rect]) -> Rect {
    let mut left = map;
    for p in panels {
        let p = p.expand(crate::hud::GAP);
        if !left.intersects(p) {
            continue;
        }
        let cuts = [
            Rect::from_min_max(egui::pos2(p.right(), left.top()), left.max),
            Rect::from_min_max(left.min, egui::pos2(p.left(), left.bottom())),
            Rect::from_min_max(egui::pos2(left.left(), p.bottom()), left.max),
            Rect::from_min_max(left.min, egui::pos2(left.right(), p.top())),
        ];
        let area = |r: &Rect| r.width().max(0.0) * r.height().max(0.0);
        if let Some(best) = (cuts.into_iter()).max_by(|a, b| area(a).total_cmp(&area(b))) {
            left = best;
        }
    }
    left
}

/// The zoom that shows `bounds`, in texels, in `clear` with `round` points about it.
fn zoom_in(clear: Rect, bounds: Rect, round: f32) -> f32 {
    let room = (clear.size() - egui::Vec2::splat(2.0 * round)).max(egui::Vec2::splat(80.0));
    let size = bounds.size().max(egui::Vec2::splat(1.0));
    (room.x / size.x).min(room.y / size.y).min(LINE_CLOSEST)
}

/// Frames `bounds`, in texels, in the part `clear` of the map, with `round` points about it, no
/// closer than `closest`.
fn frame_in(
    cam: &mut crate::map::Camera,
    map: &crate::map::MapData,
    view: Rect,
    clear: Rect,
    (bounds, closest): (Rect, f32),
    round: f32,
) {
    let zoom = zoom_in(clear, bounds, round).min(closest);
    cam.look_at(bounds.center(), zoom);
    cam.clamp(map, view.size());
    let off = (clear.center() - view.center()) / cam.zoom;
    cam.look_at(bounds.center() - off, cam.zoom);
    cam.clamp(map, view.size());
}

/// Moves the map as little as it takes for `ends`, in texels, to stand clear of `panels`, and away
/// from them when they do not fit; nothing where they already are.
fn uncover(
    cam: &mut crate::map::Camera,
    map: &crate::map::MapData,
    view: Rect,
    panels: &[Rect],
    ends: &[egui::Pos2],
) {
    let clear = clear_of(view, panels);
    // A small screen has not that room to give, and the ends must stay apart.
    let round = LINE_ROUND.min(clear.height() / 4.0);
    let hidden = |p: &egui::Pos2| {
        let at = cam.to_screen(view, *p);
        !view.shrink(round).contains(at) || panels.iter().any(|r| r.expand(round).contains(at))
    };
    if !ends.iter().any(hidden) {
        return;
    }
    let bounds = Rect::from_points(ends);
    let room = (clear.size() - egui::Vec2::splat(2.0 * round)).max(egui::Vec2::splat(40.0));
    let fits = (room.x / bounds.width().max(1.0)).min(room.y / bounds.height().max(1.0));
    let zoom = cam.zoom.min(fits.max(crate::map::power_lines::LINES_FROM));
    let off = (clear.center() - view.center()) / zoom;
    cam.look_at(bounds.center() - off, zoom);
    cam.clamp(map, view.size());
}

/// How near the map comes to show one line.
const LINE_CLOSEST: f32 = 4.0;

/// What the counters of the fronts say on the map.
fn front_words(
    i18n: &bf_i18n::I18n,
    world: &crate::world::World,
    snap: &crate::sim::Snapshot,
    view: &mut crate::map::MapView,
) {
    use crate::fronts_view::{Arrival, days_until, week_read};
    use bf_i18n::Arg;
    let fighting = |tag: &str| {
        let war = snap.war.as_ref()?;
        let mut fronts = war.wars.iter().flat_map(|w| &w.fronts);
        fronts.find(|f| f.enemy == tag)
    };
    let read = crate::text::date_short(i18n, week_read(snap.date));
    view.fronts.words = (world.live_fronts.iter())
        .flat_map(|v| v.fronts.iter().map(move |f| (v, f)))
        .map(|(v, f)| {
            let coming: Vec<_> = (v.divisions.iter())
                .filter(|d| d.place == bf_sim::war::contingents::Stand::Front(f.id))
                .filter(|d| d.moving() && d.arrival != Arrival::NoWay)
                .collect();
            let coming = (!coming.is_empty()).then(|| {
                let men: u64 = coming.iter().map(|d| d.men).sum();
                let men = ("men", Arg::String(i18n.compact(men as f64)));
                let weeks = coming.iter().map(|d| match d.arrival {
                    Arrival::In { weeks, .. } => Some(weeks),
                    _ => None,
                });
                // Without a date for one of them there is none to say for all.
                let Some(weeks) = weeks.collect::<Option<Vec<u16>>>() else {
                    return i18n.tr_args("fronts-map-coming", &[men]);
                };
                let last = weeks.iter().max().copied().unwrap_or_default();
                let key = if weeks.iter().all(|w| *w == last) {
                    "fronts-map-coming-in"
                } else {
                    "fronts-map-coming-within"
                };
                let days = ("days", Arg::Num(days_until(snap.date, last) as f64));
                i18n.tr_args(key, &[men, days])
            });
            let others = f.others.iter().map(|(_, tag)| tag);
            let enemies = std::iter::once(&f.enemy).chain(others).map(|tag| {
                // The war window's men across this front's states; not known until a week is
                // read there.
                let mut there = (fighting(tag).into_iter())
                    .flat_map(|e| &e.segments)
                    .filter(|s| f.states.contains(&s.ours))
                    .map(|s| s.men[1])
                    .peekable();
                let known = there.peek().is_some();
                let men: f64 = there.sum();
                let words = if known {
                    (i18n.int(men.round() as i64), Some(read.clone()))
                } else {
                    ("?".to_owned(), None)
                };
                (tag.clone(), words)
            });
            // With no line left, all its men stand on the land they took.
            let over = f.states.is_empty();
            let there = if over {
                v.men_at(bf_sim::war::contingents::Stand::Front(f.id))
            } else {
                f.men
            };
            let words = crate::map::front_lines::Words {
                men: i18n.int(there as i64),
                coming: if over {
                    Some(i18n.tr("fronts-map-over"))
                } else {
                    coming
                },
                enemies: enemies.collect(),
            };
            (f.id, words)
        })
        .collect();
}

/// The marks of the garrisons: one for each occupied state, the worst kept first, and from afar one
/// for each country's land held by another.
fn garrison_words(
    i18n: &bf_i18n::I18n,
    world: &crate::world::World,
    view: &mut crate::map::MapView,
) {
    use crate::map::garrison_marks::Mark;
    use crate::occupation_view::{Garrisoned, StateOccupation};
    let ink = &mut view.garrisons;
    let Some(v) = world.live_occupation.as_deref() else {
        (ink.near, ink.far) = Default::default();
        return;
    };
    let mark = |of: &[&StateOccupation]| {
        // Those taken this week have no garrison posted yet: they do not make the rest look short.
        let posted = of.iter().filter(|s| s.garrisoned() != Garrisoned::Coming);
        let (kept, need) = posted.fold((0, 0), |a, s| (a.0 + s.kept, a.1 + s.need));
        let coming = of.iter().all(|s| s.garrisoned() == Garrisoned::Coming);
        Mark {
            states: of.iter().map(|s| s.state).collect(),
            garrisoned: if coming {
                Garrisoned::Coming
            } else {
                Garrisoned::of(kept, need)
            },
            men: if coming {
                String::new()
            } else {
                super::occupation::men(i18n, kept)
            },
        }
    };
    let mut near: Vec<&StateOccupation> = v.states.iter().collect();
    near.sort_by_key(|s| (std::cmp::Reverse(s.garrisoned()), std::cmp::Reverse(s.need)));
    ink.near = near.iter().map(|s| mark(&[*s])).collect();
    let mut lands: std::collections::BTreeMap<(&str, &str), Vec<&StateOccupation>> =
        Default::default();
    for s in &v.states {
        lands.entry((&s.owner, &s.by)).or_default().push(s);
    }
    ink.far = lands.values().map(|l| mark(l)).collect();
}

/// What the marks of the power systems say, written again when the month's figures or the language
/// change.
fn map_words(i18n: &bf_i18n::I18n, world: &crate::world::World, view: &mut crate::map::MapView) {
    let words = &mut view.wires.words;
    let same = match (&words.of, &world.live_power) {
        (Some(a), Some(b)) => std::sync::Arc::ptr_eq(a, b),
        (None, None) => true,
        _ => false,
    };
    if same && words.english == view.english && !words.names.is_empty() {
        return;
    }
    let name = |s: &crate::world::State| crate::text::state_name(i18n, &s.def);
    let names: Vec<String> = world.states.iter().map(name).collect();
    let met = (world.live_power.iter())
        .flat_map(|v| v.shortages().map(move |(s, used)| (v, s, used)))
        .filter(|(v, s, _)| v.home().is_none() || v.is_mine(*s))
        .map(|(v, s, used)| {
            let key = match v.of.get(s).copied().flatten() {
                Some(_) => "map-short-system",
                None => "map-short-state",
            };
            let args = [
                (
                    "met",
                    bf_i18n::Arg::String(super::lens_panel::met_text(i18n, used.met)),
                ),
                (
                    "lack",
                    bf_i18n::Arg::String(super::works_lines::gwh(
                        i18n,
                        used.demand * (1.0 - used.met),
                    )),
                ),
            ];
            (s, i18n.tr_args(key, &args))
        })
        .collect();
    let ours = |v: &crate::power_view::PowerView, s: &crate::power_view::System| {
        s.states.iter().any(|&s| v.is_mine(s))
    };
    let systems = (world.live_power.iter())
        .flat_map(|v| v.systems.iter().filter(|s| ours(v, s)))
        .map(|s| (s.head, names[s.head].clone()))
        .collect();
    let systems: std::collections::HashMap<usize, String> = systems;
    let title = |(head, name): (&usize, &String)| {
        let name = [("name", bf_i18n::Arg::String(name.clone()))];
        (*head, i18n.tr_args("map-system-name", &name))
    };
    *words = crate::map::power_lines::Words {
        titles: systems.iter().map(title).collect(),
        systems,
        english: view.english,
        names,
        preview: i18n.tr("map-line-preview"),
        met,
        of: world.live_power.clone(),
    };
}

/// Goes where a figure of the power systems leads.
fn follow_power(
    state: &mut State,
    wires: &mut crate::map::power_lines::Wires,
    link: super::lens_panel::PowerLink,
) {
    match link {
        super::lens_panel::PowerLink::Frame { states, marked } => {
            state.frame_states = Some(states);
            wires.choose_nothing();
            wires.marked = marked;
        }
        super::lens_panel::PowerLink::Works => state.open(Folder::Government(Tab::Works)),
    }
}

/// The picker's own rectangle and the drawing button's, at its foot.
fn split_pen_button(r: Rect) -> (Rect, Rect) {
    let side = super::pen::BUTTON;
    let button = Rect::from_min_size(r.max - egui::Vec2::splat(side), egui::Vec2::splat(side));
    let picker = Rect::from_min_max(r.min, egui::pos2(button.left() - space::SM, r.max.y));
    (picker, button)
}

/// Opens or closes the folded map mode picker (a command calls this).
pub fn toggle_lens_picker(state: &mut State) {
    state.lens_open = !state.lens_open;
}

/// Where the open picker goes, beside its button: above or below it and aligned on its left or
/// right edge, whichever way leaves room for the most of the panel (its size for a height is
/// `size_for`), then toward the middle of the screen. Never off the screen and never in the
/// free area when a way out of it exists.
pub fn lens_popup(
    button: Rect,
    size_for: impl Fn(f32) -> egui::Vec2,
    screen: Rect,
    free: Option<Rect>,
) -> Rect {
    let margin = crate::hud::GAP;
    let gap = space::SM;
    let up_room = button.top() - gap - (screen.top() + margin);
    let down_room = screen.bottom() - margin - (button.bottom() + gap);
    // Toward the middle first, for ties.
    let up_first = button.center().y > screen.center().y;
    let left_first = button.center().x <= screen.center().x;
    let width = size_for(screen.height()).x;
    let fit_x = |x: f32| x.clamp(screen.left(), (screen.right() - width).max(screen.left()));
    // Columns: aligned on the button's left or right edge; when the free area is in the way,
    // also beside the free area, as a last resort.
    let mut columns: Vec<(f32, bool, usize)> = Vec::new();
    for (j, left) in [left_first, !left_first].into_iter().enumerate() {
        let x = if left {
            button.left()
        } else {
            button.right() - width
        };
        columns.push((fit_x(x), true, j));
    }
    if let Some(f) = free {
        for x in [f.left() - margin - width, f.right() + margin] {
            if x >= screen.left() && x + width <= screen.right() {
                columns.push((x, false, 2));
            }
        }
    }
    let mut ways = Vec::new();
    for (k, up) in [up_first, !up_first].into_iter().enumerate() {
        for &(x, aligned, j) in &columns {
            // A free area in the column cuts the room on that side.
            let column = egui::Rangef::new(x, x + width);
            let mut room = if up { up_room } else { down_room };
            if let Some(f) = free
                && f.x_range().intersects(column)
            {
                if up && f.bottom() <= button.top() {
                    room = room.min(button.top() - gap - f.bottom() - margin);
                } else if !up && f.top() >= button.bottom() {
                    room = room.min(f.top() - margin - button.bottom() - gap);
                }
            }
            if room <= 0.0 {
                continue;
            }
            let size = size_for(room);
            let y = if up {
                button.top() - gap - size.y
            } else {
                button.bottom() + gap
            };
            let r = crate::hud::clamp_into(Rect::from_min_size(egui::pos2(x, y), size), screen);
            let clear = free.is_none_or(|f| !f.intersects(r));
            // Clear of the free area first, then beside the button, then the most height, then
            // toward the middle.
            let pref = 10 - (k * 3 + j) as i32;
            ways.push((r, (clear, aligned, r.height().round() as i32, pref)));
        }
    }
    // Last resort, when the free area takes the button's column and its side: just under the
    // free area, wherever the panel fits across.
    if let Some(f) = free {
        let y = f.bottom() + margin;
        let room = screen.bottom() - margin - y;
        if room > 0.0 {
            let size = size_for(room);
            let x = fit_x(if left_first {
                button.left()
            } else {
                button.right() - size.x
            });
            let r = crate::hud::clamp_into(Rect::from_min_size(egui::pos2(x, y), size), screen);
            let clear = !f.intersects(r);
            ways.push((r, (clear, false, r.height().round() as i32, -1)));
        }
    }
    let best = ways.into_iter().max_by_key(|(_, key)| *key);
    best.map(|(r, _)| r).unwrap_or_else(|| {
        crate::hud::clamp_into(
            Rect::from_min_size(button.min, size_for(screen.height())),
            screen,
        )
    })
}

/// Opens the Agendas on the historical track.
fn open_track(state: &mut State) {
    state.show_journal(super::journal::Window {
        to_history: true,
        ..Default::default()
    });
}

/// The overview panel in `r`, and what its clicks open.
fn overview(
    state: &mut State,
    shared: &mut Shared,
    ui: &mut Ui,
    r: Rect,
    snap: &crate::sim::Snapshot,
    now: f64,
) {
    let sections = shared.hud.layout.overview();
    let res = super::outliner::show(
        ui,
        r,
        super::outliner::Sources {
            i18n: &shared.i18n,
            world: shared.world.as_ref(),
            catalogue: &state.rules.catalogue,
            tree: state.rules.tree.as_deref(),
            snap,
            pinned: &state.save.meta.pinned,
            sections: &sections,
        },
        &mut state.fold,
    );
    if res.open_budget {
        // The side panel's works open the works tab; the full queue is there.
        state.open(Folder::Government(Tab::Works));
    }
    if res.open_research || res.open_technology.is_some() {
        state.open(Folder::Research);
    }
    if let Some(t) = res.open_technology {
        look_at_tech(state, snap.date.year, t);
    }
    if let Some(picked) = res.open_journal {
        state.show_journal(super::journal::Window {
            picked,
            ..Default::default()
        });
    }
    if let Some(id) = res.unpin {
        state.toggle_pin(shared, &id, now);
    }
}

/// Opens what the panel of an occupied state leads to. Nothing is ordered here.
fn occupation_act(
    state: &mut State,
    ctx: &egui::Context,
    snap: &crate::sim::Snapshot,
    act: super::occupation::Act,
) {
    use super::occupation::Act;
    match act {
        Act::Order(unit, count) => {
            super::forces::open_order(ctx, unit, count);
            state.open(Folder::Government(Tab::Forces));
        }
        Act::Queue => {
            super::forces::open_queue(ctx);
            state.open(Folder::Government(Tab::Forces));
        }
        Act::War => state.show_war(super::war::Window::default()),
        Act::Peace(enemy) => {
            if let Some(me) = &snap.player {
                let table = snap.treaty_table.as_deref();
                state.show_journal(super::journal::Window::peace(table, me, &enemy));
            }
        }
    }
}

/// Opens what a notice leads to. Windows only: nothing is ordered or answered here.
fn follow(
    state: &mut State,
    ctx: &egui::Context,
    snap: &crate::sim::Snapshot,
    world: Option<&crate::world::World>,
    to: Goto,
) {
    let entry = |state: &mut State, picked: String, confirm: Option<String>| {
        state.show_journal(super::journal::Window {
            picked: Some(picked),
            confirm,
            ..Default::default()
        });
    };
    let folder = |state: &mut State, tab: Tab| state.open(Folder::Government(tab));
    if to != Goto::Nowhere {
        state.build = None;
        let left = state.troops.take();
        state.shelf.troops = left.or(state.shelf.troops.take());
        state.trade = None;
    }
    match to {
        Goto::Entry(id) => entry(state, id, None),
        Goto::War => {
            state.open(Folder::War);
        }
        // The panel of the state, with it in sight: the windows give way.
        Goto::State(id) => {
            if let Some(world) = world {
                state.put_away();
                state.select_state(world, usize::from(id).saturating_sub(1));
                state.frame_states = Some(vec![id]);
            }
        }
        Goto::Garrison => {
            let v = snap.occupation.as_deref().zip(snap.player.as_deref());
            let o = v.and_then(|(v, me)| v.occupier(me));
            let act = match o.and_then(|o| Some((o.unit.clone()?, o.missing()))) {
                Some((unit, n)) if n > 0 => super::occupation::Act::Order(unit, n),
                _ => super::occupation::Act::Queue,
            };
            occupation_act(state, ctx, snap, act);
        }
        Goto::Fleet => {
            state.open(Folder::War);
            if let Some(w) = &mut state.war {
                w.tab = super::war::Tab::Fleet;
            }
        }
        Goto::Supplies => {
            super::forces::open_page(ctx, super::forces::Page::Supplies);
            folder(state, Tab::Forces);
        }
        // With the levels of mobilization, the forces tab decides what the journal did.
        Goto::Mobilize if snap.forces.as_deref().is_some_and(|f| f.levels.is_some()) => {
            super::forces::open_page(ctx, super::forces::Page::People);
            folder(state, Tab::Forces);
        }
        // IU3: the forces' agenda with the mobilization asked; the click there confirms it.
        Goto::Mobilize => entry(state, "forces".into(), Some("forces".into())),
        Goto::Money => folder(state, Tab::Money),
        Goto::Debt => folder(state, Tab::Ledger),
        Goto::Budget => folder(state, Tab::Budget),
        Goto::Payroll => {
            folder(state, Tab::Budget);
            if let Some(w) = &mut state.government {
                w.payroll.open = true;
            }
        }
        Goto::Works => folder(state, Tab::Works),
        Goto::Line(a, b) => {
            folder(state, Tab::Works);
            if let Some(w) = &mut state.government {
                w.works.lines.open_at((a, b), None);
            }
        }
        Goto::Laws => folder(state, Tab::Laws),
        Goto::Trade(tag) => state.start_trade_with(tag),
        Goto::History => {
            open_track(state);
        }
        Goto::Research => {
            state.open(Folder::Research);
        }
        Goto::Tech(t) => {
            state.open(Folder::Research);
            look_at_tech(state, snap.date.year, t);
        }
        Goto::Nowhere => {}
    }
}

/// The research opens on technology `t`.
fn look_at_tech(state: &mut State, year: i32, t: u16) {
    let era = super::research::current_era(year);
    (state.research_camera)
        .get_or_insert_with(|| super::research::TreeCamera::new(era))
        .look_at(usize::from(t));
}

/// Reads the sea lens' layer and uploads its overlay; why not, when it cannot.
fn load_sea(
    shared: &mut Shared,
    ctx: &egui::Context,
) -> Result<std::sync::Arc<crate::map::sea::SeaLayer>, String> {
    let mut layer = crate::map::sea::load(&shared.paths.assets)?;
    if let Some(world) = &shared.world {
        layer.place_straits(|id| {
            let s = world.states.get(usize::from(id).checked_sub(1)?)?;
            Some(egui::pos2(s.def.center.0, s.def.center.1))
        });
    }
    shared.sea_texture = Some(layer.textures(ctx));
    Ok(std::sync::Arc::new(layer))
}

/// The fronts and the front being drawn the "Fronts" lens was last painted with.
type FrontsSeen = (
    Option<std::sync::Arc<crate::fronts_view::FrontsView>>,
    Option<(Option<u32>, Vec<u16>)>,
);

/// Which windows are open: war, government, journal, influence, economy, research,
/// population.
type WindowsOpen = [bool; 7];

/// The same shared value, or both absent.
fn same<T>(a: &Option<std::sync::Arc<T>>, b: &Option<std::sync::Arc<T>>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => std::sync::Arc::ptr_eq(a, b),
        (a, b) => a.is_none() && b.is_none(),
    }
}

/// What the player left in each folder when another took its place: a list searched, an agreement
/// half written, a front half drawn.
#[derive(Default)]
struct Shelf {
    government: Option<super::government::Window>,
    journal: Option<super::journal::Window>,
    influence: Option<super::influence::Window>,
    economy: Option<super::economy::Window>,
    war: Option<super::war::Window>,
    troops: Option<super::troops::Lens>,
}

impl Shelf {
    /// Keeps the folder just closed. One that a link opened over something half made, and that has
    /// nothing half made itself, does not take its place.
    fn keep(&mut self, left: Shelf) {
        if let Some(w) = left.journal
            && (w.half_made() || !self.journal.as_ref().is_some_and(|k| k.half_made()))
        {
            self.journal = Some(w);
        }
        if let Some(w) = left.war
            && (w.half_made() || !self.war.as_ref().is_some_and(|k| k.half_made()))
        {
            self.war = Some(w);
        }
        self.government = left.government.or(self.government.take());
        self.influence = left.influence.or(self.influence.take());
        self.economy = left.economy.or(self.economy.take());
        self.troops = left.troops.or(self.troops.take());
    }
}
