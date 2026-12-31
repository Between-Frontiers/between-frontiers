//! The population's folder: how many the player's people are, how old, what they do, and,
//! folded until asked for, how they live, who they are and why they grow. It shows the country or
//! one of its states. Everything comes from [`crate::population::PopulationView`], read once a
//! month, and is drawn with the figures of the kit (`docs/design-rules.md`).

use bf_i18n::{Arg, I18n};
use bf_sim::demography::AGE_GROUPS;
use bf_ui_kit::figures::{
    self, Band, Bands, Bar, CompareRow, Dot, Group, NONE, RankedBars, Rows, Stat,
};
use bf_ui_kit::tokens::space;
use egui::Ui;

use super::list_tools::ListTools;
use crate::hud::FolderRoom;
use crate::keys;
use crate::population::{
    ClassTfr, CommunityLine, HouseholdLine, Part, PopulationView, Push, Road, Schooling, WaveEnd,
    WaveLine,
};
use crate::text::{country_name, share_text};
use crate::waiting;
use crate::world::World;

/// From this width on the parts stand in two columns: who the people are, and how they live.
const TWO_COLUMNS: f32 = 860.0;
/// Between the two.
const BETWEEN: f32 = space::XL;

#[derive(Default)]
pub struct Response {
    pub close: bool,
    /// The player finished moving or resizing the window.
    pub place_done: bool,
}

/// What the panel keeps between frames: the state it shows (`None`: the country).
#[derive(Clone, Copy, Debug, Default)]
pub struct Scope(pub Option<u16>);

/// A place in the panel a figure of the bar leads to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    /// The age pyramid of the whole country.
    Top,
    Rates,
}

impl Section {
    /// The part that opens on arrival.
    fn fold(self) -> Option<&'static str> {
        match self {
            Self::Top => None,
            Self::Rates => Some(RATES),
        }
    }
}

const STATES: &str = "population.states";
const HOUSEHOLDS: &str = "population.households";
const COMMUNITIES: &str = "population.communities";
const SCHOOLING: &str = "population.schooling";
const RATES: &str = "population.rates";
const WHY: &str = "population.why";
const ROADS: &str = "population.roads";

/// The first five-year groups of those of working age and of the old.
const WORKING: usize = 3;
const OLD: usize = 13;

/// Rows a list shows before it gathers the rest (C4).
const KEEP: usize = 8;

/// Draws the folder; `view` is `None` until the first day has passed. `to` is the section to scroll
/// to, over once shown.
pub fn show(
    ui: &mut Ui,
    room: FolderRoom,
    i18n: &I18n,
    view: Option<(&PopulationView, &World)>,
    scope: &mut Scope,
    to: &mut Option<Section>,
    place: &mut crate::hud::WindowPlace,
) -> Response {
    let (rect, moved) = super::window_frame(ui, i18n, "population", room, place, FolderRoom::SIZE);
    let mut close = false;
    super::region(ui, rect.shrink(space::XL), |ui| {
        ui.horizontal(|ui| {
            crate::forecast::noted(
                bf_ui_kit::title(ui, &i18n.tr("population-title")),
                i18n,
                crate::forecast::Closes::Month,
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let label = i18n.tr("population-close");
                let tip = keys::tip(ui.ctx(), &label, keys::id::BACK);
                let x = bf_ui_kit::close_button(ui, &label, &tip);
                close = x.clicked() || keys::single(ui, "population.close", 'X', x.rect);
            });
        });
        let Some((view, world)) = view else {
            bf_ui_kit::muted(ui, &i18n.tr("population-waiting"));
            return;
        };
        egui::ScrollArea::vertical()
            .id_salt("population-scroll")
            .auto_shrink([false, false])
            .show_viewport(ui, |ui, seen| {
                let sheet = Sheet { i18n, world, view };
                sheet.body(ui, scope, to, seen.height());
            });
    });
    if close {
        ui.ctx().data_mut(|d| d.remove::<Section>(arrival()));
    }
    let resized = super::window_grip(ui, "population", rect, place, FolderRoom::MIN);
    Response {
        close,
        place_done: moved || resized,
    }
}

/// Where the section the bar led to is kept while the panel is open.
fn arrival() -> egui::Id {
    egui::Id::unique("population-arrival")
}

fn month(i18n: &I18n, (year, month): (i32, u8)) -> String {
    i18n.tr_args(
        "population-month",
        &[
            ("month", Arg::String(i18n.tr(&format!("month-{month}")))),
            ("year", Arg::String(year.to_string())),
        ],
    )
}

/// The figures of the whole country add its colonies, which the bar above keeps apart: said by
/// name where there are any.
fn whole_country(i18n: &I18n, world: &World, view: &PopulationView) -> String {
    let colonies = world
        .countries
        .iter()
        .find(|c| c.tag() == view.tag)
        .is_some_and(crate::world::Country::has_colonies);
    i18n.tr(if colonies {
        "population-whole-empire"
    } else {
        "population-whole-country"
    })
}

fn state_name(i18n: &I18n, world: &World, state: u16) -> String {
    world
        .states
        .get(usize::from(state).saturating_sub(1))
        .map_or_else(|| "—".into(), |s| crate::text::state_name(i18n, &s.def))
}

/// A row of a list, with the texts a [`Bar`] borrows.
#[derive(Default)]
struct Row {
    label: String,
    value: String,
    amount: Option<f64>,
    room: Option<f64>,
    aside: String,
    tip: String,
    picked: bool,
}

fn bars(rows: &[Row]) -> Vec<Bar<'_>> {
    rows.iter()
        .map(|r| Bar {
            label: &r.label,
            value: &r.value,
            amount: r.amount,
            room: r.room,
            aside: &r.aside,
            tip: &r.tip,
            picked: r.picked,
        })
        .collect()
}

/// The entry of `state` in a list by state.
fn of_state<T>(list: &[(u16, T)], state: u16) -> Option<&T> {
    list.iter().find(|(s, _)| *s == state).map(|(_, x)| x)
}

/// A part folded until asked for, with its key. Whether it is open.
fn part(ui: &mut Ui, path: &str, title: &str) -> bool {
    let mut fold = bf_ui_kit::collapse(ui, path, title);
    if keys::item(ui, 'Z', path.to_owned(), title, fold.rect) {
        fold.toggle(ui.ctx());
    }
    fold.open
}

/// The one line of help of a block, with the method under the pointer.
fn about(ui: &mut Ui, text: &str, tip: &str) {
    bf_ui_kit::noted(ui, tip, |ui| bf_ui_kit::small(ui, text));
}

/// What the panel shows, and in which language.
struct Sheet<'a> {
    i18n: &'a I18n,
    world: &'a World,
    view: &'a PopulationView,
}

impl Sheet<'_> {
    fn tr(&self, key: &str) -> String {
        self.i18n.tr(key)
    }

    fn with(&self, key: &str, args: &[(&'static str, String)]) -> String {
        let args: Vec<(&str, Arg)> = args
            .iter()
            .map(|(k, v)| (*k, Arg::String(v.clone())))
            .collect();
        self.i18n.tr_args(key, &args)
    }

    fn count(&self, key: &str, n: usize) -> String {
        self.i18n.tr_args(key, &[("n", Arg::Num(n as f64))])
    }

    fn people(&self, n: i64) -> String {
        self.i18n.compact(n as f64)
    }

    fn share(&self, share: f64) -> String {
        share_text(self.i18n, share, 1)
    }

    fn per_mille(&self, v: f64) -> String {
        format!("{} ‰", self.i18n.decimal(v, 1))
    }

    /// [`Self::per_mille`], with the sign of what comes in too.
    fn net(&self, v: f64) -> String {
        let sign = if v > 0.0 { "+" } else { "" };
        format!("{sign}{}", self.per_mille(v))
    }

    fn years(&self, n: f64) -> String {
        self.with("population-years", &[("n", self.i18n.decimal(n, 1))])
    }

    fn profession(&self, prof: usize) -> String {
        let key = bf_sim::economy::PROFESSIONS
            .get(prof)
            .copied()
            .unwrap_or("?");
        self.tr(&format!("profession-{key}"))
    }

    fn body(&self, ui: &mut Ui, scope: &mut Scope, to: &mut Option<Section>, height: f32) {
        let view = self.view;
        let to = to.take();
        if let Some(section) = to {
            ui.ctx().data_mut(|d| d.insert_temp(arrival(), section));
            if let Some(path) = section.fold() {
                bf_ui_kit::open_fold(ui.ctx(), path);
            }
        }
        let arrived = ui.ctx().data(|d| d.get_temp::<Section>(arrival()));
        let mut top = None;
        let mut arrive = |ui: &Ui, at: Section| {
            if arrived == Some(at) {
                top = Some(ui.cursor().top());
            }
            if to == Some(at) {
                ui.scroll_to_cursor_animation(
                    Some(egui::Align::TOP),
                    egui::style::ScrollAnimation::none(),
                );
            }
        };
        arrive(ui, Section::Top);
        ui.spacing_mut().item_spacing.y = space::SM;
        let across = ui.spacing().item_spacing.x;
        // A state the country lost since.
        if scope.0.is_some_and(|s| of_state(&view.states, s).is_none()) {
            scope.0 = None;
        }
        bf_ui_kit::muted(
            ui,
            &self.with(
                "population-subtitle",
                &[
                    ("country", country_name(self.i18n, &view.tag)),
                    ("month", month(self.i18n, view.month)),
                ],
            ),
        );
        let who = |ui: &mut Ui, scope: &mut Scope| {
            self.place(ui, scope);
            self.numbers(ui, *scope);
            bf_ui_kit::divider(ui);
            self.ages(ui, *scope);
            self.classes(ui, *scope);
        };
        let mut how = |ui: &mut Ui, scope: Scope| {
            self.households(ui, scope);
            self.communities(ui, scope);
            self.schooling(ui, scope);
            arrive(ui, Section::Rates);
            self.rates(ui);
            self.why(ui, scope);
            self.roads(ui);
        };
        if ui.available_width() >= TWO_COLUMNS {
            ui.spacing_mut().item_spacing.x = BETWEEN;
            ui.columns(2, |c| {
                for ui in c.iter_mut() {
                    ui.spacing_mut().item_spacing.x = across;
                }
                who(&mut c[0], scope);
                how(&mut c[1], *scope);
            });
        } else {
            who(ui, scope);
            bf_ui_kit::divider(ui);
            how(ui, *scope);
        }
        // The section the bar led to can reach the top, whatever is folded under it.
        if let Some(top) = top {
            ui.add_space((height - (ui.cursor().top() - top)).max(0.0));
        }
    }

    /// The country or the state shown, and the list to pick another.
    fn place(&self, ui: &mut Ui, scope: &mut Scope) {
        let whole = whole_country(self.i18n, self.world, self.view);
        match scope.0 {
            None => {
                bf_ui_kit::heading(ui, &whole);
            }
            Some(s) => {
                bf_ui_kit::heading(ui, &state_name(self.i18n, self.world, s));
                let back = bf_ui_kit::link(ui, &whole);
                let typed = keys::item(ui, 'Z', "population.whole".into(), &whole, back.rect);
                if back.clicked() || typed {
                    scope.0 = None;
                }
            }
        }
        let states = &self.view.states;
        if states.len() < 2 || !part(ui, STATES, &self.tr("population-pick-state")) {
            return;
        }
        let total: i64 = self.view.pyramid.iter().sum();
        let of = |k: usize| states[k].1.iter().sum::<i64>();
        let name = |k: usize| state_name(self.i18n, self.world, states[k].0);
        let mut by_people: Vec<usize> = (0..states.len()).collect();
        by_people.sort_by_key(|&k| std::cmp::Reverse(of(k)));
        let shown = ListTools::new("population-states", by_people.clone())
            .own(self.tr("population-sort-people"))
            .show(ui, self.i18n, |k| name(*k));
        // What was searched or put in another order is all in sight, with nothing folded.
        let keep = if shown == by_people {
            KEEP
        } else {
            shown.len()
        };
        let rows: Vec<Row> = (shown.iter())
            .map(|&k| Row {
                label: name(k),
                value: self.people(of(k)),
                amount: Some(of(k) as f64),
                tip: self.share(of(k) as f64 / total.max(1) as f64),
                picked: scope.0 == Some(states[k].0),
                ..Default::default()
            })
            .collect();
        let rest = |left: &[usize]| {
            let people = left.iter().map(|&i| of(shown[i])).sum();
            (
                self.count("population-other-states", left.len()),
                self.people(people),
            )
        };
        let list = self.ranked(ui, "population.states.rest", &rows, keep, &rest, true);
        for (i, rect) in list.rects {
            let state = states[shown[i]].0;
            let id = format!("population.state.{state}");
            if keys::item(ui, 'Z', id, &rows[i].label, rect) || list.pressed == Some(i) {
                scope.0 = Some(state);
            }
        }
    }

    /// The first `keep` rows, and the others in a line that opens, also by key.
    fn ranked(
        &self,
        ui: &mut Ui,
        path: &str,
        rows: &[Row],
        keep: usize,
        rest: &dyn Fn(&[usize]) -> (String, String),
        clicks: bool,
    ) -> Rows {
        let bars = bars(rows);
        let mut list = RankedBars::new(path, &bars).rest(keep, rest);
        if clicks {
            // The places to pick come in the order the player asked for.
            list = list.clicks().as_given();
        }
        let mut out = list.show(ui);
        if let Some(fold) = &mut out.rest
            && keys::item(ui, 'Z', path.to_owned(), path, fold.rect)
        {
            fold.toggle(ui.ctx());
        }
        out
    }

    fn numbers(&self, ui: &mut Ui, scope: Scope) {
        let view = self.view;
        let known = || view.parts.iter().filter(|p| !p.terms.is_empty());
        let people: f64 = known().map(|p| p.people as f64).sum();
        // The mean of the metropole and the colonies, by their people.
        let mean = |f: &dyn Fn(&Part) -> f64| {
            (people > 0.0).then(|| known().map(|p| f(p) * p.people as f64).sum::<f64>() / people)
        };
        let ages = scope
            .0
            .and_then(|s| of_state(&view.states, s))
            .unwrap_or(&view.pyramid);
        let total = self.i18n.compact_short(ages.iter().sum::<i64>() as f64);
        let children = match scope.0 {
            None => mean(&|p| p.rates.tfr),
            Some(s) => of_state(&view.state_classes, s)
                .filter(|l| !l.is_empty())
                .map(|l| l.iter().map(|c| c.share * c.tfr).sum()),
        };
        let children = children.map_or_else(|| NONE.into(), |v| self.i18n.decimal(v, 2));
        let names =
            ["population-people", "population-growth", "population-tfr"].map(|k| self.tr(k));
        let mut stats = vec![Stat::new(&names[0], &total)];
        let births = mean(&|p| p.rates.births);
        let deaths = mean(&|p| p.rates.deaths);
        let moved = mean(&|p| p.rates.migration);
        let (growth, sum) = match (births, deaths, moved) {
            (Some(b), Some(d), Some(m)) => {
                let year = (b - d + m) / 10.0;
                let text = crate::text::pct_text(self.i18n, self.i18n.decimal(year, 1));
                let sign = if year >= 0.05 { "+" } else { "" };
                let sum = self.with(
                    "population-growth-tip",
                    &[
                        ("births", self.per_mille(b)),
                        ("deaths", self.per_mille(d)),
                        ("migration", self.net(m)),
                    ],
                );
                (format!("{sign}{text}"), sum)
            }
            _ => (NONE.into(), self.tr("population-no-data")),
        };
        // The simulation keeps the rates by country, not by state.
        if scope.0.is_none() {
            stats.push(Stat::new(&names[1], &growth).tip(&sum));
        }
        stats.push(Stat::new(&names[2], &children));
        figures::summary(ui, &stats);
    }

    /// The three ages of life as shares, then the pyramid with the people of each. A state has the
    /// outline of its country, at the state's size.
    fn ages(&self, ui: &mut Ui, scope: Scope) {
        let view = self.view;
        let title = self.tr("population-pyramid");
        bf_ui_kit::noted(ui, &self.tr("population-no-sexes"), |ui| {
            bf_ui_kit::heading(ui, &title)
        });
        let state = scope.0.and_then(|s| of_state(&view.states, s));
        let ages = state.unwrap_or(&view.pyramid);
        let total = ages.iter().sum::<i64>().max(1) as f64;
        let of = [0..WORKING, WORKING..OLD, OLD..AGE_GROUPS].map(|r| ages[r].iter().sum::<i64>());
        let names = [
            "population-ages-young",
            "population-ages-working",
            "population-ages-old",
        ]
        .map(|k| self.tr(k));
        let shares = of.map(|n| self.share(n as f64 / total));
        let counts = of.map(|n| self.people(n));
        let parts: [figures::Part<'_>; 3] = std::array::from_fn(|k| figures::Part {
            label: &names[k],
            value: &shares[k],
            amount: of[k] as f64,
            tip: "",
        });
        figures::share_bar(ui, &parts);

        let schooling = match scope.0 {
            None => view.schooling.as_ref(),
            Some(s) => of_state(&view.state_schooling, s),
        };
        let texts: Vec<(String, String)> = (0..AGE_GROUPS)
            .map(|g| {
                let label = if g == AGE_GROUPS - 1 {
                    format!("{}+", g * 5)
                } else {
                    format!("{}–{}", g * 5, g * 5 + 4)
                };
                let mut tip = format!(
                    "{} · {}",
                    self.people(ages[g]),
                    self.share(ages[g] as f64 / total)
                );
                // Below 15 the schooling is still to come.
                if let Some(s) = schooling.filter(|_| g >= WORKING) {
                    let all = s.by_age[g].iter().sum::<i64>();
                    for (n, key) in s.by_age[g].iter().zip(LEVEL_KEYS) {
                        if *n > 0 {
                            let share = self.share(*n as f64 / all as f64);
                            tip.push_str(&format!("\n{}: {share}", self.tr(key)));
                        }
                    }
                }
                (label, tip)
            })
            .collect();
        let bands: Vec<Band<'_>> = texts
            .iter()
            .enumerate()
            .map(|(g, (label, tip))| Band {
                label,
                amount: ages[g] as f64,
                tip,
                group: usize::from(g >= WORKING) + usize::from(g >= OLD),
                picked: false,
            })
            .collect();
        let groups: [Group<'_>; 3] = std::array::from_fn(|k| Group {
            label: &names[k],
            value: &counts[k],
        });
        let country = view.pyramid.iter().sum::<i64>().max(1) as f64;
        let outline: Option<Vec<f64>> = state.map(|_| {
            view.pyramid
                .iter()
                .map(|&n| n as f64 * total / country)
                .collect()
        });
        Bands {
            bands: &bands,
            groups: &groups,
            outline: outline.as_deref(),
            upward: true,
            clicks: false,
        }
        .show(ui);
        if state.is_some() {
            bf_ui_kit::small(ui, &self.tr("population-outline-country"));
        }
    }

    fn class_lines(&self, scope: Scope) -> &[ClassTfr] {
        match scope.0 {
            None => &self.view.classes,
            Some(s) => of_state(&self.view.state_classes, s).map_or(&[], |l| l),
        }
    }

    fn classes(&self, ui: &mut Ui, scope: Scope) {
        bf_ui_kit::heading(ui, &self.tr("population-classes"));
        let lines = self.class_lines(scope);
        if lines.is_empty() {
            bf_ui_kit::muted(ui, &self.tr("population-by-class-wait"));
            return;
        }
        let rows: Vec<Row> = lines
            .iter()
            .map(|l| Row {
                label: self.profession(l.prof),
                value: self.share(l.share),
                amount: Some(l.share),
                ..Default::default()
            })
            .collect();
        let rest = |left: &[usize]| {
            (
                self.count("population-other-classes", left.len()),
                self.share(left.iter().map(|&k| lines[k].share).sum()),
            )
        };
        self.ranked(ui, "population.classes.rest", &rows, 5, &rest, false);
    }

    /// How the households live, by class: the essential needs they meet, the worst off first.
    fn households(&self, ui: &mut Ui, scope: Scope) {
        let lines: &[HouseholdLine] = match scope.0 {
            None => &self.view.households,
            Some(s) => of_state(&self.view.state_households, s).map_or(&[], |l| l),
        };
        if lines.is_empty() || !part(ui, HOUSEHOLDS, &self.tr("population-households")) {
            return;
        }
        let spend = self.tr(if self.view.spend_spare {
            "population-households-spend-all"
        } else {
            "population-households-spend-capped"
        });
        about(
            ui,
            &self.tr("population-households-lead"),
            &format!("{}\n{spend}", self.tr("population-households-note")),
        );
        let pct = |v: f64| share_text(self.i18n, v, 0);
        let rows: Vec<Row> = lines
            .iter()
            .map(|l| {
                let name = self.profession(l.prof);
                let weeks = l
                    .cash_weeks
                    .map_or_else(|| NONE.into(), |w| self.i18n.decimal(w, 0));
                Row {
                    tip: self.with(
                        "population-households-tip",
                        &[
                            ("name", name.clone()),
                            ("people", self.people(l.people)),
                            ("weeks", weeks),
                            ("luxury", pct(l.met[3])),
                        ],
                    ),
                    label: name,
                    value: pct(l.met[0]),
                    amount: Some(l.met[0].clamp(0.0, 1.0)),
                    room: Some(1.0),
                    aside: self.with(
                        "population-households-money",
                        &[("n", self.i18n.int(l.income.round() as i64))],
                    ),
                    ..Default::default()
                }
            })
            .collect();
        let rest = |left: &[usize]| {
            let people: i64 = left.iter().map(|&k| lines[k].people).sum();
            let met: f64 = left
                .iter()
                .map(|&k| lines[k].met[0] * lines[k].people as f64)
                .sum();
            (
                self.count("population-other-classes", left.len()),
                pct(met / people.max(1) as f64),
            )
        };
        self.ranked(ui, "population.households.rest", &rows, KEEP, &rest, false);
        if !part(
            ui,
            "population.households.numbers",
            &self.tr("population-numbers"),
        ) {
            return;
        }
        let heads = [
            "population-households-saved",
            "population-households-daily",
            "population-households-comfort",
        ]
        .map(|k| self.tr(k));
        let texts: Vec<[String; 3]> = lines
            .iter()
            .map(|l| [l.saved, l.met[1], l.met[2]].map(pct))
            .collect();
        let cells: Vec<[figures::Cell<'_>; 3]> = texts
            .iter()
            .map(|t| std::array::from_fn(|k| t[k].as_str().into()))
            .collect();
        let table: Vec<CompareRow<'_>> = rows
            .iter()
            .zip(&cells)
            .map(|(r, cells)| CompareRow {
                label: &r.label,
                cells,
                seal: None,
                asked: None,
                needs: None,
                picked: false,
                tip: &r.tip,
            })
            .collect();
        figures::compare(
            ui,
            &heads.each_ref().map(|h| h.as_str().into()),
            &table,
            false,
        );
    }

    /// Who lives here: the largest communities (culture and religion), and everyone else.
    fn communities(&self, ui: &mut Ui, scope: Scope) {
        if !part(ui, COMMUNITIES, &self.tr("population-communities")) {
            return;
        }
        let lines: &[CommunityLine] = match scope.0 {
            None => &self.view.communities,
            Some(s) => of_state(&self.view.state_communities, s).map_or(&[], |l| l),
        };
        if lines.is_empty() {
            bf_ui_kit::muted(ui, &self.tr("population-communities-wait"));
            return;
        }
        about(
            ui,
            &self.tr("population-communities-short"),
            &self.tr("population-communities-note"),
        );
        let rows: Vec<Row> = lines
            .iter()
            .filter_map(|l| {
                let (culture, religion) = l.keys.as_ref()?;
                Some(Row {
                    label: self.with(
                        "community",
                        &[
                            ("culture", self.tr(&format!("culture-{culture}"))),
                            ("religion", self.tr(&format!("religion-{religion}"))),
                        ],
                    ),
                    value: self.share(l.share),
                    amount: Some(l.share),
                    tip: self.people(l.people),
                    ..Default::default()
                })
            })
            .collect();
        RankedBars::new(COMMUNITIES, &bars(&rows)).show(ui);
        // The view sums them: they are no community to rank among the others.
        for l in lines.iter().filter(|l| l.keys.is_none()) {
            let name = self.tr("population-communities-rest");
            bf_ui_kit::stat_row(ui, &name, &self.share(l.share));
        }
    }

    /// Schooling: who reads, in the title; then what the adults reached, the pupils of each level
    /// and the jobs that wait for graduates.
    fn schooling(&self, ui: &mut Ui, scope: Scope) {
        if self.view.schooling.is_none() {
            return;
        }
        let s: Option<&Schooling> = match scope.0 {
            None => self.view.schooling.as_ref(),
            Some(s) => of_state(&self.view.state_schooling, s),
        };
        let literate = s.map_or_else(|| NONE.into(), |s| self.share(s.literacy));
        let title = self.with("population-schooling", &[("literate", literate)]);
        if !part(ui, SCHOOLING, &title) {
            return;
        }
        let Some(s) = s else {
            bf_ui_kit::muted(ui, &self.tr("population-no-data"));
            return;
        };
        about(
            ui,
            &self.tr("population-schooling-short"),
            &self.tr("population-schooling-note"),
        );
        // Read from the data until the simulation's own is born, when a campaign can start.
        if let Some(day) = waiting::counts_from(ui.ctx(), waiting::Order::Literacy) {
            let day = crate::text::date_long(self.i18n, day);
            bf_ui_kit::small(
                ui,
                &self.with("population-schooling-start", &[("day", day)]),
            );
        }
        let levels: [i64; 5] =
            std::array::from_fn(|k| s.by_age[WORKING..].iter().map(|g| g[k]).sum());
        let adults = levels.iter().sum::<i64>().max(1) as f64;
        let names = LEVEL_KEYS.map(|k| self.tr(k));
        let shares = levels.map(|n| self.share(n as f64 / adults));
        let counts = levels.map(|n| self.people(n));
        let parts: [figures::Part<'_>; 5] = std::array::from_fn(|k| figures::Part {
            label: &names[k],
            value: &shares[k],
            amount: levels[k] as f64,
            tip: &counts[k],
        });
        figures::share_bar(ui, &parts);
        let years = self.years(s.mean_years);
        bf_ui_kit::stat_row(ui, &self.tr("population-mean-years"), &years);

        bf_ui_kit::small(ui, &self.tr("population-pupils"));
        for (l, key) in [
            "population-pupils-primary",
            "population-pupils-secondary",
            "population-pupils-tertiary",
        ]
        .iter()
        .enumerate()
        {
            let share = self.share(s.enrolment[l]);
            let pupils = self.people(s.pupils[l]);
            figures::meter(ui, &self.tr(key), &share, Some(s.enrolment[l]), &pupils);
        }
        if s.missing_graduates.iter().any(|n| *n > 0) {
            bf_ui_kit::small(ui, &self.tr("population-missing-graduates"));
            let rows: Vec<Row> = s
                .missing_graduates
                .iter()
                .zip(&names[2..])
                .map(|(n, name)| Row {
                    label: name.clone(),
                    value: self.people(*n),
                    amount: Some(*n as f64),
                    ..Default::default()
                })
                .collect();
            RankedBars::new("population.missing", &bars(&rows)).show(ui);
        }
    }

    /// The rates of the country, side by side where it has colonies.
    fn rates(&self, ui: &mut Ui) {
        if !part(ui, RATES, &self.tr("population-rates")) {
            return;
        }
        bf_ui_kit::small(ui, &self.tr("population-rates-when"));
        let parts = &self.view.parts;
        let split = parts.len() > 1;
        // What a line reads of a part; without a month of figures there is none.
        let cells = |f: &dyn Fn(&Part) -> Option<String>| -> Vec<String> {
            let of = |p: &Part| f(p).unwrap_or_else(|| NONE.into());
            parts.iter().map(of).collect()
        };
        let known = |f: &dyn Fn(&Part) -> String| -> Vec<String> {
            cells(&|p| (!p.terms.is_empty()).then(|| f(p)))
        };
        let mut lines: Vec<(&str, Vec<String>, String)> = Vec::new();
        // One part has these in the numbers at the top.
        if split {
            lines.push((
                "population-people",
                cells(&|p| Some(self.people(p.people))),
                String::new(),
            ));
            lines.push((
                "population-tfr",
                known(&|p| self.i18n.decimal(p.rates.tfr, 2)),
                String::new(),
            ));
        }
        lines.push((
            "population-life",
            known(&|p| self.years(p.rates.life)),
            String::new(),
        ));
        lines.push((
            "population-births",
            known(&|p| self.per_mille(p.rates.births)),
            String::new(),
        ));
        lines.push((
            "population-deaths",
            known(&|p| self.per_mille(p.rates.deaths)),
            String::new(),
        ));
        lines.push((
            "population-migration",
            known(&|p| self.net(p.rates.migration)),
            String::new(),
        ));
        if parts.iter().any(|p| p.vacancy.is_some()) {
            let note = parts
                .iter()
                .filter_map(|p| Some((p, p.vacancy?)))
                .map(|(p, v)| {
                    let note = self.with(
                        "population-vacancy-note",
                        &[
                            ("empty", self.people(v.empty)),
                            ("places", self.people(v.places)),
                            ("share", self.share(v.empty as f64 / v.places as f64)),
                        ],
                    );
                    match split {
                        true => format!("{}: {note}", self.part_name(p)),
                        false => note,
                    }
                })
                .collect::<Vec<_>>()
                .join("\n");
            let pull = cells(&|p| {
                let v = p.vacancy?;
                Some(format!("× {}", self.i18n.decimal(v.pull, 2)))
            });
            lines.push(("population-vacancy", pull, note));
        }
        if !split {
            for (key, values, tip) in &lines {
                let name = self.tr(key);
                let value = values.first().map_or(NONE, String::as_str);
                if tip.is_empty() {
                    bf_ui_kit::stat_row(ui, &name, value);
                } else {
                    bf_ui_kit::noted(ui, tip, |ui| bf_ui_kit::stat_row_label(ui, &name, value));
                }
            }
            return;
        }
        let heads: Vec<String> = parts.iter().map(|p| self.part_name(p)).collect();
        let heads: Vec<figures::Head<'_>> = heads.iter().map(|h| h.as_str().into()).collect();
        let names: Vec<String> = lines.iter().map(|l| self.tr(l.0)).collect();
        let cells: Vec<Vec<figures::Cell<'_>>> = lines
            .iter()
            .map(|l| l.1.iter().map(|t| t.as_str().into()).collect())
            .collect();
        let rows: Vec<CompareRow<'_>> = lines
            .iter()
            .zip(&names)
            .zip(&cells)
            .map(|((l, label), cells)| CompareRow {
                label,
                cells,
                seal: None,
                asked: None,
                needs: None,
                picked: false,
                tip: &l.2,
            })
            .collect();
        figures::compare(ui, &heads, &rows, false);
    }

    fn part_name(&self, part: &Part) -> String {
        self.tr(if part.colony {
            "population-colonies"
        } else {
            "population-metropole"
        })
    }

    /// Children per woman by class, then the causes the simulation weighs.
    fn why(&self, ui: &mut Ui, scope: Scope) {
        if !part(ui, WHY, &self.tr("population-why")) {
            return;
        }
        let lines = self.class_lines(scope);
        if !lines.is_empty() {
            about(
                ui,
                &self.tr("population-by-class"),
                &self.tr("population-by-class-note"),
            );
            let texts: Vec<(String, String, String)> = lines
                .iter()
                .map(|l| {
                    (
                        self.profession(l.prof),
                        self.i18n.decimal(l.tfr, 2),
                        self.share(l.share),
                    )
                })
                .collect();
            if texts.iter().all(|t| t.1 == texts[0].1) {
                bf_ui_kit::stat_row(ui, &self.tr("population-all-classes"), &texts[0].1);
            } else {
                let dots: Vec<Dot<'_>> = lines
                    .iter()
                    .zip(&texts)
                    .map(|(l, (label, value, tip))| Dot {
                        label,
                        value,
                        amount: l.tfr,
                        tip,
                    })
                    .collect();
                let mean: f64 = lines.iter().map(|l| l.share * l.tfr).sum();
                figures::dots(ui, &dots, Some((&self.tr("population-mean"), mean)));
            }
        }
        let split = self.view.parts.len() > 1;
        for p in &self.view.parts {
            if split {
                bf_ui_kit::heading(ui, &self.part_name(p));
            }
            if p.terms.is_empty() {
                bf_ui_kit::muted(ui, &self.tr("population-no-data"));
                continue;
            }
            let score: f64 = p.terms.iter().map(|t| t.contribution).sum();
            let score = [("score", self.i18n.decimal(score, 2))];
            about(
                ui,
                &self.with("population-why-lead", &score),
                &self.tr("population-why-note"),
            );
            let mut rows: Vec<Row> = p
                .terms
                .iter()
                .map(|t| {
                    let key = t.key.replace('_', "-");
                    let value = self.i18n.decimal(t.value, 2);
                    let cause = [("value", value.clone())];
                    let cause = self.with(&format!("population-cause-{key}"), &cause);
                    let sum = self.with(
                        "population-term-sum",
                        &[("value", value), ("weight", self.i18n.decimal(t.weight, 2))],
                    );
                    Row {
                        label: self.tr(&format!("population-term-{key}")),
                        value: self.i18n.decimal(t.contribution, 2),
                        amount: Some(t.contribution),
                        tip: format!("{cause}\n{sum}"),
                        ..Default::default()
                    }
                })
                .collect();
            // A cause the simulation weighs but does not show, and one it does not model yet.
            for (key, why) in [
                ("population-term-land", "population-hidden"),
                ("population-term-religion", "population-no-net-measure"),
            ] {
                rows.push(Row {
                    label: format!("{} ({})", self.tr(key), self.tr(why)),
                    value: NONE.into(),
                    ..Default::default()
                });
            }
            RankedBars::new(WHY, &bars(&rows)).show(ui);
        }
    }

    fn roads(&self, ui: &mut Ui) {
        if !part(ui, ROADS, &self.tr("population-roads")) {
            return;
        }
        let list = |ui: &mut Ui, head: &str, note: &str, roads: &[Road]| {
            about(ui, &self.tr(head), &self.tr(note));
            if roads.is_empty() {
                bf_ui_kit::muted(ui, &self.tr("population-none"));
            }
            let rows: Vec<Row> = roads
                .iter()
                .map(|r| {
                    let arrived = [("n", self.people(r.arrived))];
                    Row {
                        label: country_name(self.i18n, &r.tag),
                        value: self.people(r.people),
                        amount: Some(r.people as f64),
                        tip: self.with("population-arrived", &arrived),
                        ..Default::default()
                    }
                })
                .collect();
            RankedBars::new(head, &bars(&rows)).show(ui);
        };
        let view = self.view;
        list(
            ui,
            "population-immigrants",
            "population-immigrants-note",
            &view.immigrants,
        );
        list(
            ui,
            "population-emigrants",
            "population-emigrants-note",
            &view.emigrants,
        );
        bf_ui_kit::heading(ui, &self.tr("population-waves"));
        if view.waves.is_empty() {
            bf_ui_kit::muted(ui, &self.tr("population-no-waves"));
        }
        let open = ListTools::new("waves", view.waves.iter().collect());
        self.waves(ui, open);
        if !view.ended.is_empty()
            && part(ui, "population.ended", &self.tr("population-waves-ended"))
        {
            let ended = ListTools::new("waves-ended", view.ended.iter().collect());
            self.waves(ui, ended);
        }
    }

    /// Waves of migration, a line each: those that come in, those that leave.
    fn waves(&self, ui: &mut Ui, list: ListTools<'_, &WaveLine>) {
        let me = self.view.tag.clone();
        let mine = me.clone();
        let list = list
            .filter(self.tr("population-waves-in"), move |w| w.to == me)
            .filter(self.tr("population-waves-out"), move |w| w.from == mine)
            .sort(self.tr("population-sort-people"), |a, b| {
                b.people.cmp(&a.people)
            })
            .sort(self.tr("population-waves-latest"), |a, b| {
                b.since.cmp(&a.since)
            })
            .show(ui, self.i18n, |w| wave_line(self.i18n, w));
        for w in list {
            bf_ui_kit::small(ui, &wave_line(self.i18n, w));
        }
    }
}

const LEVEL_KEYS: [&str; 5] = [
    "population-level-none",
    "population-level-reads",
    "population-level-primary",
    "population-level-secondary",
    "population-level-tertiary",
];

fn wave_line(i18n: &I18n, w: &WaveLine) -> String {
    let cause = match w.cause {
        Push::Land => "population-push-land",
        Push::Hunger => "population-push-hunger",
        Push::Poverty => "population-push-poverty",
        Push::Frontier => "population-push-frontier",
        Push::Chain => "population-push-chain",
    };
    let mut args = vec![
        ("from", Arg::String(country_name(i18n, &w.from))),
        ("to", Arg::String(country_name(i18n, &w.to))),
        ("since", Arg::String(w.since.0.to_string())),
        ("people", Arg::String(i18n.compact(w.people as f64))),
        ("cause", Arg::String(i18n.tr(cause))),
    ];
    match w.ended {
        None => i18n.tr_args("population-wave", &args),
        Some(((until, _), end)) => {
            let end = match end {
                WaveEnd::PressureEased => "population-end-eased",
                WaveEnd::DoorClosed => "population-end-closed",
                WaveEnd::Full => "population-end-full",
                WaveEnd::NoPull => "population-end-no-pull",
                WaveEnd::Border => "population-end-border",
            };
            args.push(("until", Arg::String(until.to_string())));
            args.push(("count", Arg::Num(f64::from(w.count))));
            args.push(("end", Arg::String(i18n.tr(end))));
            i18n.tr_args("population-wave-ended", &args)
        }
    }
}
