//! Government tab: laws. Drawn inside the government window (`government.rs`).
//!
//! Three columns: the law groups by area, each with its emblem and the law in force; the
//! alternatives of the chosen group in a table, what each does in columns; and, for the chosen law,
//! what it changes and how each interest group stands on it, over a foot that holds the act of
//! proposing it. On a narrow page the list folds into a button beside the title. There is no
//! ideology behind a stance: the group's weight on an effect times how far the law moves it, term by
//! term under the pointer.

use bf_i18n::{Arg, I18n};
use bf_sim::politics::Scope;
use bf_ui_kit::figures::{Bar, Cell, CompareRow, Head, Part, RankedBars, Sides, compare, sides};
use bf_ui_kit::tokens::space;
use bf_ui_kit::{Button, ink};
use egui::{Sense, Ui, Vec2};

use super::government::{Tab, TabContext};
use crate::forces_view::{JANUARIES, LawArmy};
use crate::keys::{self, id};
use crate::laws_view::{
    Blocked, Catalogue, EffectChange, LawsView, Reading, Stance, reading, unread,
};
use crate::sim::Snapshot;
use bf_sim::game::GameCommand;
use bf_sim::polity::Enactor;
use laplace_schelling::calendar::Date;

/// Width of the group list and of the stances column; the laws take the rest.
const GROUPS_W: f32 = 236.0;
const STANCES_W: f32 = 332.0;
/// The same on a page with room to spare, where the letters grow too.
const ROOMY_GROUPS_W: f32 = 284.0;
const ROOMY_STANCES_W: f32 = 428.0;
/// The page from which there is room to spare, and the width under which the list folds.
pub(super) const ROOMY: Vec2 = Vec2::new(1200.0, 640.0);
const NARROW_W: f32 = 980.0;
/// The foot of the chosen law: the sides of the change, and the act.
const SIDES_H: f32 = 56.0;
const ACT_H: f32 = 36.0;
/// What the act waits for, over it.
const NEEDS_H: f32 = 26.0;

/// What the player picked, kept per country while the game runs.
#[derive(Clone, Copy, Debug, Default)]
struct Picked {
    group: usize,
    law: Option<usize>,
    /// The list of groups is open in place of the laws, on a narrow page.
    listing: bool,
    /// Law proposed and the tick it was proposed on: pending until the simulation moves on.
    sent: Option<Sent>,
}

/// Where what the player picked for `tag` is kept.
fn picked_id(tag: &str) -> egui::Id {
    egui::Id::unique(("laws-tab", tag))
}

/// Whether the country's laws have the group `key`.
pub fn has_group(cx: &TabContext<'_>, key: &str) -> bool {
    Catalogue::shared()
        .and_then(|c| c.country(cx.tag, cx.snap.laws.as_deref()))
        .is_some_and(|view| (0..view.group_count()).any(|g| view.group_key(g) == key))
}

/// The movement for the insurance of the deposits: the level of the households' confidence at and
/// below which it grows, and its support, per mille. `None` without the law or the campaign.
pub fn deposit_movement(cx: &TabContext<'_>) -> Option<(i32, u16)> {
    let view = Catalogue::shared()?.country(cx.tag, cx.snap.laws.as_deref())?;
    let fear = bf_sim::politics::indicator_index("bank_fear")?;
    let (_, bound, support) = view.movement_for("deposit_insurance", fear)?;
    Some((-bound, support))
}

/// Picks the law group `key` for the next time the tab shows.
pub fn open_group(ctx: &egui::Context, cx: &TabContext<'_>, key: &str) {
    let Some(view) = Catalogue::shared().and_then(|c| c.country(cx.tag, cx.snap.laws.as_deref()))
    else {
        return;
    };
    if let Some(group) = (0..view.group_count()).find(|g| view.group_key(*g) == key) {
        ctx.data_mut(|d| {
            let picked = d.get_temp_mut_or_default::<Picked>(picked_id(cx.tag));
            picked.group = group;
            picked.law = None;
            picked.listing = false;
        });
    }
}

/// Picks `law`, of the law group `group`, for the next time the tab shows `tag`.
pub fn open_law(ctx: &egui::Context, tag: &str, group: usize, law: usize) {
    ctx.data_mut(|d| {
        let picked = d.get_temp_mut_or_default::<Picked>(picked_id(tag));
        picked.group = group;
        picked.law = Some(law);
        picked.listing = false;
    });
}

/// The law the player asked for that `snap` does not show yet.
pub fn sent(ctx: &egui::Context, tag: &str, snap: &Snapshot) -> Option<usize> {
    let picked = ctx.data(|d| d.get_temp::<Picked>(picked_id(tag)))?;
    picked.sent.filter(|s| !s.shown_by(snap)).map(|s| s.law)
}

/// A law whose order went: the tick shown then, and the commands it counted as applied.
#[derive(Clone, Copy, Debug)]
struct Sent {
    law: usize,
    tick: u64,
    applied: u64,
}

impl Sent {
    /// Whether `snap` shows what the order did: a later tick published while the order was on its
    /// way does not.
    fn shown_by(&self, snap: &Snapshot) -> bool {
        snap.tick > self.tick && snap.applied > self.applied
    }
}

fn asked_id() -> egui::Id {
    egui::Id::unique("laws-tab.asked")
}

/// [`open_group`] for a window that does not have the folder's context: the group is picked when
/// the tab shows.
pub fn ask_group(ctx: &egui::Context, key: &'static str) {
    ctx.data_mut(|d| d.insert_temp(asked_id(), key));
}

/// Whether a page `width` wide folds the list of groups.
pub fn narrow(width: f32) -> bool {
    width < NARROW_W
}

/// The button of the folded list, for the line of the folder's title.
pub fn title_button(ui: &mut Ui, i18n: &I18n, snap: &crate::sim::Snapshot, tag: &str) {
    let Some(view) = Catalogue::shared().and_then(|c| c.country(tag, snap.laws.as_deref())) else {
        return;
    };
    let id = picked_id(tag);
    let mut picked: Picked = ui.data(|d| d.get_temp(id)).unwrap_or_default();
    if picked.group < view.group_count() {
        list_button(ui, i18n, &view, &mut picked);
        ui.data_mut(|d| d.insert_temp(id, picked));
    }
}

/// Where a press on the page leads.
#[derive(Default)]
struct Leads {
    /// To the technology a law waits for, by its key.
    research: Option<String>,
    budget: bool,
    /// To the law on its way, which holds the place of the others.
    law: Option<usize>,
}

pub fn show(ui: &mut Ui, cx: &mut TabContext<'_>) {
    if let Some(key) = ui.data_mut(|d| d.remove_temp::<&'static str>(asked_id())) {
        open_group(ui.ctx(), cx, key);
    }
    let i18n = cx.i18n;
    let Some(view) = Catalogue::shared().and_then(|c| c.country(cx.tag, cx.snap.laws.as_deref()))
    else {
        bf_ui_kit::muted(ui, &i18n.tr("laws-missing"));
        return;
    };
    let id = picked_id(cx.tag);
    let mut picked: Picked = ui.data(|d| d.get_temp(id)).unwrap_or_default();
    if picked.group >= view.group_count() {
        picked = Picked::default();
    }
    picked.sent = picked.sent.filter(|s| !s.shown_by(cx.snap));
    let view = view.with_sent(picked.sent.map(|s| s.law));
    let law = picked
        .law
        .filter(|&l| view.law_group(l) == picked.group)
        .or_else(|| view.in_force(picked.group))
        .unwrap_or_else(|| view.laws_of(picked.group)[0]);

    let forces = cx.snap.forces.as_deref();
    let armies = forces.map_or(&[][..], |f| &f.by_law);
    // The men the budget pays today (OB1 A).
    let paid = forces.and_then(|f| f.budget.as_ref()).map(|b| b.afford);
    let army = armies.iter().find(|a| a.law == law).map(|a| (a, paid));

    // A little short of the window, so its own scroll bar never shows and steals width.
    let height = (ui.available_height() - space::SM).max(1.0);
    let width = ui.available_width();
    let on = width >= ROOMY.x && height >= ROOMY.y;
    let chosen = Chosen {
        i18n,
        view: &view,
        army,
        law,
        // A law asked for on one day is the one in force when the clock shows the next.
        starts: crate::text::date_short(i18n, cx.snap.date.next_day()),
        date: cx.snap.date,
    };
    let mut command = None;
    let mut leads = Leads::default();
    bf_ui_kit::roomy(ui, on, |ui| {
        ui.spacing_mut().item_spacing.x = space::LG;
        let slim = narrow(width);
        if slim && picked.listing {
            column(ui, "laws-groups", width, height, |ui| {
                listing(ui, i18n, &view, &mut picked);
            });
            return;
        }
        let (groups_w, stances_most) = if on {
            (ROOMY_GROUPS_W, ROOMY_STANCES_W)
        } else {
            (GROUPS_W, STANCES_W)
        };
        // Two gaps around each divider, and the dividers. The stances give up width first, then
        // the laws, down to what still reads.
        let (stances_w, laws_w) = if slim {
            let room = width - 2.0 * space::LG - 1.0;
            (room / 2.25, room - room / 2.25)
        } else {
            let room = width - groups_w - 4.0 * space::LG - 2.0;
            let stances_w = (room - 340.0).clamp(240.0, stances_most);
            (stances_w, (room - stances_w).max(240.0))
        };
        // On a narrow page the foot lies under both columns.
        let foot = chosen.foot_height(slim);
        let under = if foot > 0.0 { foot + space::SM } else { 0.0 };
        let page = if slim { height - under } else { height };
        ui.horizontal_top(|ui| {
            if !slim {
                column(ui, "laws-groups", groups_w, page, |ui| {
                    ui.spacing_mut().item_spacing.y = space::XXS;
                    for (category, groups) in view.categories() {
                        area(ui, i18n, &view, &mut picked, category, &groups);
                    }
                });
                divider_v(ui, page);
            }
            column(ui, "laws-laws", laws_w, page, |ui| {
                laws(
                    ui,
                    i18n,
                    &view,
                    armies,
                    law,
                    &mut picked,
                    &mut leads,
                    |ui| {
                        if let Some(v) = cx.view {
                            super::migration_law::show(ui, cx, v);
                        }
                    },
                );
            });
            divider_v(ui, page);
            let layout = egui::Layout::top_down(egui::Align::Min);
            ui.allocate_ui_with_layout(Vec2::new(stances_w, page), layout, |ui| {
                ui.set_width(stances_w);
                ui.spacing_mut().item_spacing.y = space::SM;
                let top = ui.cursor().top();
                chosen.title(ui);
                let taken = ui.cursor().top() - top + if slim { 0.0 } else { under };
                column(ui, "laws-stances", stances_w, page - taken, |ui| {
                    command = chosen.show(ui);
                });
                if !slim && foot > 0.0 {
                    command = (chosen.foot(ui, stances_w - space::MD, false, &mut leads))
                        .or(command.take());
                }
            });
        });
        if slim && foot > 0.0 {
            command = (chosen.foot(ui, width, true, &mut leads)).or(command.take());
        }
    });
    if let Some(command) = command {
        // A bill taken back asks for nothing.
        let asks = matches!(
            command,
            GameCommand::SetLaw { .. } | GameCommand::DecreeLaw { .. }
        );
        picked.sent = asks.then_some(Sent {
            law,
            tick: cx.snap.tick,
            applied: cx.snap.applied,
        });
        cx.commands.push(command);
    }
    if let Some(law) = leads.law {
        picked.group = view.law_group(law);
        picked.law = Some(law);
    }
    if leads.research.is_some() {
        *cx.open_technology = leads.research;
    }
    if leads.budget {
        *cx.goto = Some(Tab::Budget);
    }
    ui.data_mut(|d| d.insert_temp(id, picked));
}

pub(super) fn column(ui: &mut Ui, id: &str, width: f32, height: f32, add: impl FnOnce(&mut Ui)) {
    let layout = egui::Layout::top_down(egui::Align::Min);
    ui.allocate_ui_with_layout(Vec2::new(width, height), layout, |ui| {
        ui.set_width(width);
        ui.set_height(height);
        bf_ui_kit::dossier::scroll(ui, id, |ui| {
            ui.set_width(width - space::MD);
            ui.spacing_mut().item_spacing = Vec2::new(space::SM, space::SM);
            add(ui);
        });
    });
}

pub(super) fn divider_v(ui: &mut Ui, height: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(1.0, height), Sense::hover());
    ui.painter().rect_filled(rect, 0, ink(ui).border);
}

// ---------------------------------------------------------------------------------------------
// Column 1: categories and law groups

/// The button that opens the list on a narrow page, with what is chosen in its name.
fn list_button(ui: &mut Ui, i18n: &I18n, view: &LawsView, picked: &mut Picked) {
    let area = i18n.tr(&format!("law-category-{}", view.category_of(picked.group)));
    let group = i18n.tr(&format!("law-group-{}", view.group_key(picked.group)));
    let button = Button::secondary(&format!("{area} · {group}"))
        .opens(picked.listing)
        .show(ui);
    if button.clicked() || keys::single(ui, "laws.list", 'A', button.rect) {
        picked.listing = !picked.listing;
    }
}

/// The groups of one area, under its name.
fn area(
    ui: &mut Ui,
    i18n: &I18n,
    view: &LawsView,
    picked: &mut Picked,
    category: &str,
    groups: &[usize],
) {
    if groups.is_empty() {
        return;
    }
    let law_name = |l: usize| i18n.tr(&format!("law-{}", view.law_key(l)));
    bf_ui_kit::gap(ui, space::XS);
    bf_ui_kit::caption(ui, &i18n.tr(&format!("law-category-{category}")));
    for &g in groups {
        let key = view.group_key(g);
        let name = i18n.tr(&format!("law-group-{key}"));
        let current = match view.in_force(g) {
            Some(l) => law_name(l),
            None => i18n.tr("laws-not-held"),
        };
        let next = view.laws_of(g).into_iter().find(|&l| view.is_pending(l));
        let next = next.map(law_name);
        let asked = asked(i18n, view, |law| view.law_group(law) == g);
        let row = bf_ui_kit::areas::Entry {
            key,
            title: &name,
            current: &current,
            next: next.as_deref(),
            asked: asked
                .as_ref()
                .map(|(share, tip)| (share.as_str(), tip.as_str())),
            selected: picked.group == g,
            held: view.in_force(g).is_some(),
        }
        .show(ui);
        if row.clicked() || keys::item(ui, 'H', format!("laws.group.{key}"), key, row.rect) {
            picked.group = g;
            picked.law = None;
            picked.listing = false;
        }
    }
}

/// The list open on a narrow page: the areas in their order, in three columns of like height.
fn listing(ui: &mut Ui, i18n: &I18n, view: &LawsView, picked: &mut Picked) {
    let all = view.categories();
    // The name of an area takes about half a row.
    let rows =
        |areas: &[(&str, Vec<usize>)]| areas.iter().map(|a| 1 + 2 * a.1.len()).sum::<usize>();
    let tallest =
        |&(a, b): &(usize, usize)| rows(&all[..a]).max(rows(&all[a..b])).max(rows(&all[b..]));
    let cuts = (0..=all.len()).flat_map(|a| (a..=all.len()).map(move |b| (a, b)));
    let (a, b) = cuts.min_by_key(tallest).unwrap_or_default();
    bf_ui_kit::columns_by(ui, &[1.0; 3], |cols| {
        for (ui, areas) in cols.iter_mut().zip([&all[..a], &all[a..b], &all[b..]]) {
            ui.spacing_mut().item_spacing.y = space::XXS;
            for (category, groups) in areas {
                area(ui, i18n, view, picked, category, groups);
            }
        }
    });
}

pub(super) fn movement_name(i18n: &I18n, view: &LawsView, kind: usize) -> String {
    i18n.tr(&format!("movement-{}", view.movement_key(kind)))
}

/// The movements that ask for a law that `of` picks and the country does not have: the support of the
/// strongest, and all of them in words.
fn asked(i18n: &I18n, view: &LawsView, of: impl Fn(usize) -> bool) -> Option<(String, String)> {
    let mut all: Vec<(u16, usize, usize)> = view
        .live()?
        .movements
        .iter()
        .filter_map(|(kind, m)| {
            let kind = usize::from(*kind);
            let law = view.asked_by(kind)?;
            let wanted = view.in_force(view.law_group(law)) != Some(law) && of(law);
            wanted.then_some((m.support, kind, law))
        })
        .collect();
    all.sort_by_key(|&(support, kind, _)| (std::cmp::Reverse(support), kind));
    let share = |v: u16| crate::text::pct_text(i18n, percent(i18n, i32::from(v)));
    let strongest = share(all.first()?.0);
    let lines: Vec<String> = all
        .iter()
        .map(|&(support, kind, law)| {
            let law = i18n.tr(&format!("law-{}", view.law_key(law)));
            i18n.tr_args(
                "laws-movement-tip",
                &[
                    ("movement", Arg::String(movement_name(i18n, view, kind))),
                    ("law", Arg::String(law)),
                    ("value", Arg::String(share(support))),
                ],
            )
        })
        .collect();
    Some((strongest, lines.join("\n")))
}

// ---------------------------------------------------------------------------------------------
// Column 2: the laws of the group

/// `migration` draws the migration law, under the laws of the group it adds to.
#[allow(clippy::too_many_arguments)]
fn laws(
    ui: &mut Ui,
    i18n: &I18n,
    view: &LawsView,
    armies: &[LawArmy],
    law: usize,
    picked: &mut Picked,
    leads: &mut Leads,
    migration: impl FnOnce(&mut Ui),
) {
    let group = view.law_group(law);
    let laws = view.laws_of(group);
    let current = view.in_force(group);
    let reach: Vec<Vec<Scope>> = laws.iter().map(|&l| view.scopes(l)).collect();
    let alike = alike(view, group);
    let apart = in_families(view.effects_apart(group));
    let mut heads: Vec<[String; 3]> = Vec::new();
    let mut texts: Vec<Vec<String>> = vec![Vec::new(); laws.len()];
    if !alike {
        heads.push([String::new(), i18n.tr("laws-col-scope"), String::new()]);
        for (row, reach) in texts.iter_mut().zip(&reach) {
            row.push(places(i18n, reach));
        }
    }
    if laws.iter().any(|&l| armies.iter().any(|a| a.law == l)) {
        let tip = i18n.tr("laws-army-note");
        heads.push([String::new(), i18n.tr("laws-army-size"), tip]);
        for (row, l) in texts.iter_mut().zip(&laws) {
            let army = armies.iter().find(|a| a.law == *l);
            row.push(army.map_or(String::new(), |a| i18n.int(a.target)));
        }
    }
    let members = |over: &str| {
        let of = |(e, _): &&(usize, Vec<i32>)| family(*e).is_some_and(|f| f.0 == over);
        apart.iter().filter(of).count()
    };
    for (effect, values) in &apart {
        let full = effect_name(i18n, *effect);
        let mut tip = format!("{full}\n{}", effect_base(i18n, *effect));
        let shared = view.shared(group, *effect);
        if shared {
            tip = format!("{tip}\n{}", i18n.tr("laws-own-tip"));
        }
        if unread(*effect) {
            tip = format!("{tip}\n{}", i18n.tr("laws-unread-tip"));
        }
        let mut head = match family(*effect).filter(|f| members(f.0) > 1) {
            Some((over, short)) => [i18n.tr(over), i18n.tr(short), tip],
            None => {
                let key = bf_sim::politics::effect_kind(*effect).key;
                // One more column than a few, and the whole name does not fit.
                let short = if shared && apart.len() > 4 && key == "church_privilege" {
                    Some("laws-short-church")
                } else {
                    short_name(*effect)
                };
                let name = short.map_or(full, |key| i18n.tr(key));
                let own = |name| i18n.tr_args("laws-own", &[("effect", Arg::String(name))]);
                [String::new(), if shared { own(name) } else { name }, tip]
            }
        };
        head[1] = marked(i18n, *effect, std::mem::take(&mut head[1]));
        heads.push(head);
        for (row, value) in texts.iter_mut().zip(values) {
            row.push(value_text(i18n, *effect, *value));
        }
    }
    let asks: Vec<Option<(String, String)>> = laws
        .iter()
        .map(|&l| asked(i18n, view, |law| law == l))
        .collect();
    let asked: Vec<Option<String>> = asks
        .iter()
        .map(|a| {
            let share = Arg::String(a.as_ref()?.0.clone());
            Some(i18n.tr_args("laws-asked", &[("value", share)]))
        })
        .collect();
    let needs: Vec<Option<[String; 2]>> = laws
        .iter()
        .map(|&l| {
            let locked = current != Some(l);
            view.lock(l)
                .filter(|_| locked)
                .map(|lock| needs_text(i18n, lock))
        })
        .collect();
    let words: Vec<[String; 2]> = laws
        .iter()
        .enumerate()
        .map(|(k, &l)| {
            let key = view.law_key(l);
            let mut tip = vec![i18n.tr(&format!("law-{key}-desc"))];
            tip.extend(asks[k].as_ref().map(|(_, all)| all.clone()));
            tip.extend(needs[k].as_ref().map(|[_, stage]| stage.clone()));
            [i18n.tr(&format!("law-{key}")), tip.join("\n")]
        })
        .collect();
    let seals: Vec<Option<String>> = laws.iter().map(|&l| standing(i18n, view, l)).collect();
    let cells: Vec<Vec<Cell<'_>>> = texts
        .iter()
        .map(|row| row.iter().map(|t| Cell::from(t.as_str())).collect())
        .collect();
    let rows: Vec<CompareRow<'_>> = laws
        .iter()
        .enumerate()
        .map(|(k, &l)| CompareRow {
            label: &words[k][0],
            cells: &cells[k],
            seal: seals[k].as_deref(),
            asked: asked[k].as_deref(),
            needs: needs[k].as_ref().map(|n| n[0].as_str()),
            picked: l == law,
            tip: &words[k][1],
        })
        .collect();
    let heads: Vec<Head<'_>> = heads
        .iter()
        .map(|[over, text, tip]| Head { over, text, tip })
        .collect();
    let table = compare(ui, &heads, &rows, true);
    for (k, rect) in table.rects {
        let key = view.law_key(laws[k]);
        let fired = keys::item(ui, 'Y', format!("laws.law.{key}"), key, rect);
        if table.pressed == Some(k) || fired {
            picked.group = group;
            picked.law = Some(laws[k]);
        }
    }
    if let Some(k) = table.link
        && let Some((tech, _)) = view.lock(laws[k])
    {
        leads.research = Some(tech.to_owned());
    }
    if view.group_key(group) == "taxation" {
        let link = bf_ui_kit::link(ui, &i18n.tr("laws-tax-rates"));
        leads.budget |= link.clicked() || keys::single(ui, "laws.budget", 'O', link.rect);
    }
    if view.group_key(group) == super::migration_law::GROUP {
        bf_ui_kit::gap(ui, space::SM);
        migration(ui);
    }
    let changes = view.changes_in(group);
    if !changes.is_empty() {
        bf_ui_kit::gap(ui, space::SM);
        bf_ui_kit::caption(ui, &i18n.tr("laws-history"));
        for (date, from, to, by) in changes {
            // The day the clock shows it in force, as the button said.
            let date = if matches!(by, Enactor::Command | Enactor::Overturned) {
                date.next_day()
            } else {
                date
            };
            let by = match by {
                Enactor::Command => i18n.tr("laws-by-command"),
                Enactor::Groups => i18n.tr("laws-by-groups"),
                Enactor::Programme(_) => i18n.tr("laws-by-programme"),
                Enactor::Overturned => i18n.tr("laws-by-overturned"),
                // H7b: a law the movement won led by a character names it.
                Enactor::Led(m, ch) if crate::characters_view::name_of(ch).is_some() => i18n
                    .tr_args(
                        "laws-by-led",
                        &[
                            (
                                "movement",
                                Arg::String(i18n.tr(&format!(
                                    "movement-{}",
                                    view.movement_key(usize::from(m))
                                ))),
                            ),
                            (
                                "name",
                                Arg::String(
                                    crate::characters_view::name_of(ch).unwrap_or_default(),
                                ),
                            ),
                        ],
                    ),
                Enactor::Movement(m) | Enactor::Led(m, _) => i18n.tr_args(
                    "laws-by-movement",
                    &[(
                        "movement",
                        Arg::String(
                            i18n.tr(&format!("movement-{}", view.movement_key(usize::from(m)))),
                        ),
                    )],
                ),
            };
            bf_ui_kit::small(
                ui,
                &i18n.tr_args(
                    "laws-history-line",
                    &[
                        ("date", Arg::String(crate::text::date_long(i18n, date))),
                        (
                            "from",
                            Arg::String(i18n.tr(&format!("law-{}", view.law_key(from)))),
                        ),
                        (
                            "to",
                            Arg::String(i18n.tr(&format!("law-{}", view.law_key(to)))),
                        ),
                        ("by", Arg::String(by)),
                    ],
                ),
            );
        }
    }
    if current.is_some()
        && let Some(source) = &view.source
    {
        bf_ui_kit::gap(ui, space::SM);
        let mut fold = bf_ui_kit::collapse(ui, "laws.source", &i18n.tr("laws-source"));
        if keys::single(ui, "laws.source", 'S', fold.rect) {
            fold.toggle(ui.ctx());
        }
        if fold.open {
            bf_ui_kit::small(ui, source);
        }
    }
}

/// Whether the laws of the group all act on the same people: the table has no column for it then.
fn alike(view: &LawsView, group: usize) -> bool {
    let laws = view.laws_of(group);
    laws.iter().all(|&l| view.scopes(l) == view.scopes(laws[0]))
}

/// Whom the law acts on: "metropole and colonies".
fn places(i18n: &I18n, scopes: &[Scope]) -> String {
    let of = |s: &Scope| {
        i18n.tr(match s {
            Scope::Metropole => "laws-in-metropole",
            Scope::Targeted => "laws-in-targeted",
            Scope::Colonies => "laws-in-colonies",
        })
    };
    crate::text::and_list(i18n, scopes.iter().map(of).collect())
}

/// How the law stands: in force, proposed, aimed at some communities.
fn standing(i18n: &I18n, view: &LawsView, law: usize) -> Option<String> {
    let mut all = Vec::new();
    if view.in_force(view.law_group(law)) == Some(law) {
        all.push(i18n.tr("laws-in-force"));
    } else if view.is_pending(law) {
        all.push(i18n.tr("laws-pending"));
    }
    if view.is_targeted(law) {
        all.push(i18n.tr("laws-targeted"));
    }
    (!all.is_empty()).then(|| all.join(" · "))
}

fn effect_name(i18n: &I18n, effect: usize) -> String {
    let key = bf_sim::politics::effect_kind(effect).key;
    i18n.tr(&format!("law-effect-{key}"))
}

/// What the effect's number is measured on.
fn effect_base(i18n: &I18n, effect: usize) -> String {
    let key = bf_sim::politics::effect_kind(effect).key;
    i18n.tr(&format!("law-effect-base-{key}"))
}

/// The name of an effect, with the mark of one that no rule of the simulation reads yet.
fn marked(i18n: &I18n, effect: usize, name: String) -> String {
    if unread(effect) {
        i18n.tr_args("laws-unread", &[("effect", Arg::String(name))])
    } else {
        name
    }
}

/// The head an effect shares with others of its kind in a table, and its own under it.
fn family(effect: usize) -> Option<(&'static str, &'static str)> {
    Some(match bf_sim::politics::effect_kind(effect).key {
        "tax_cap_lower" => ("laws-over-tax-cap", "laws-under-lower"),
        "tax_cap_middle" => ("laws-over-tax-cap", "laws-under-middle"),
        "tax_cap_upper" => ("laws-over-tax-cap", "laws-under-upper"),
        "school_enrolment_target" => ("laws-over-enrolment", "laws-under-primary"),
        "secondary_enrolment_target" => ("laws-over-enrolment", "laws-under-secondary"),
        "tertiary_enrolment_target" => ("laws-over-enrolment", "laws-under-tertiary"),
        "state_ownership" => ("laws-over-state-firms", "laws-under-ownership"),
        "state_profit_to_treasury" => ("laws-over-state-firms", "laws-under-profit"),
        "state_investment_share" => ("laws-over-state-share", "laws-under-investment"),
        "research_state_share" => ("laws-over-state-share", "laws-under-research"),
        "migration_within_state" => ("laws-over-migration", "laws-under-within"),
        "migration_between_states" => ("laws-over-migration", "laws-under-between"),
        _ => return None,
    })
}

/// A name of two or three words for the head of a column; the whole one is in its tip.
fn short_name(effect: usize) -> Option<&'static str> {
    Some(match bf_sim::politics::effect_kind(effect).key {
        "foreign_investment" => "laws-short-foreign",
        "research_priority" => "laws-short-research",
        "health_state_share" => "laws-short-hospitals",
        "education_state_share" => "laws-short-schools",
        "landowner_rent" => "laws-short-rent",
        "frontier_access" => "laws-short-frontier",
        "union_bargaining" => "laws-short-bargaining",
        _ => return None,
    })
}

/// What a law waits for, in words that lead there, and the stage it asks for.
fn needs_text(i18n: &I18n, (tech, stage): (&str, &str)) -> [String; 2] {
    let tech = Arg::String(i18n.tr(&format!("tech-{tech}")));
    let stage = Arg::String(i18n.tr(&format!("tech-stage-{stage}")));
    [
        i18n.tr_args("laws-needs", &[("tech", tech)]),
        i18n.tr_args("laws-needs-stage", &[("stage", stage)]),
    ]
}

/// The effects in their order, those of one family together where the first of them comes.
fn in_families(all: Vec<(usize, Vec<i32>)>) -> Vec<(usize, Vec<i32>)> {
    let over = |e: usize| family(e).map(|f| f.0);
    let mut firsts: Vec<(usize, Option<&str>)> = Vec::new();
    for &(e, _) in &all {
        if over(e).is_none() || firsts.iter().all(|f| f.1 != over(e)) {
            firsts.push((e, over(e)));
        }
    }
    let mut out = all;
    out.sort_by_key(|(e, _)| {
        let same = |f: &(usize, Option<&str>)| f.0 == *e || (f.1.is_some() && f.1 == over(*e));
        (firsts.iter().position(same), *e)
    });
    out
}

// ---------------------------------------------------------------------------------------------
// Column 3: the chosen law, its comparison with the law in force, and the stances

/// The land army in peace the chosen conscription law asks for, and how far the next Januaries
/// take it (1a, `peace_army_by_class`). `paid`: the men the budget pays today.
fn law_army(ui: &mut Ui, i18n: &I18n, a: &LawArmy, paid: Option<i64>) {
    bf_ui_kit::gap(ui, space::XS);
    bf_ui_kit::caption(ui, &i18n.tr("forces-by-class"));
    let januaries = [("januaries", Arg::Num(JANUARIES as f64))];
    for (name, men) in [
        (i18n.tr("forces-by-class-here"), a.here),
        (i18n.tr("laws-army-target"), a.target),
        (i18n.tr("forces-by-class-next"), a.next),
        (i18n.tr_args("laws-army-later", &januaries), a.later),
    ] {
        bf_ui_kit::stat_row(ui, &name, &i18n.int(men));
    }
    bf_ui_kit::small(ui, &i18n.tr("laws-army-note"));
    if let Some(paid) = paid.filter(|&p| p < a.next.max(a.later)) {
        let men = [("men", Arg::String(i18n.int(paid)))];
        bf_ui_kit::small(ui, &i18n.tr_args("laws-army-budget", &men));
    }
}

/// The chosen law, as the right of the page shows it.
struct Chosen<'a> {
    i18n: &'a I18n,
    view: &'a LawsView,
    army: Option<(&'a LawArmy, Option<i64>)>,
    law: usize,
    /// The day it would be in force, written; the law that takes time has the month of its vote.
    starts: String,
    date: Date,
}

impl Chosen<'_> {
    fn in_force(&self) -> bool {
        self.view.in_force(self.view.law_group(self.law)) == Some(self.law)
    }

    /// Whether the country has a law of this group to change.
    fn held(&self) -> bool {
        self.view.in_force(self.view.law_group(self.law)).is_some()
    }

    /// How much of the page [`Self::foot`] keeps at the bottom: nothing for the law in force, which
    /// has nothing to act on.
    fn foot_height(&self, narrow: bool) -> f32 {
        if self.in_force() {
            return 0.0;
        }
        let act = match self.view.propose(self.law) {
            Err(Blocked::NeedsTech(..) | Blocked::Busy(_)) => ACT_H + NEEDS_H,
            _ => ACT_H,
        };
        let act = match self.view.decree(self.law) {
            Some(_) => act + space::XS + ACT_H,
            None => act,
        };
        match (self.held(), narrow) {
            (true, true) => SIDES_H.max(act),
            (true, false) => SIDES_H + space::SM + act,
            (false, _) => act,
        }
    }

    /// What stays in view over the rest: the name of the law and what it says.
    fn title(&self, ui: &mut Ui) {
        let key = self.view.law_key(self.law);
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = space::XXS;
            bf_ui_kit::heading(ui, &self.i18n.tr(&format!("law-{key}")));
            bf_ui_kit::small_in(ui, &self.i18n.tr(&format!("law-{key}-desc")), 2);
        });
    }

    /// What the law does and how it would be voted; a promise made for its votes.
    fn show(&self, ui: &mut Ui) -> Option<GameCommand> {
        let (i18n, view, law) = (self.i18n, self.view, self.law);
        super::law_hold::show(ui, i18n, view, law, self.date);
        let asked = super::law_term::show(ui, i18n, view, law, self.date);
        super::law_decree::show(ui, i18n, view, law, self.date);
        // What the law in force does is in the table.
        let current = view.in_force(view.law_group(law));
        if let Some(current) = current.filter(|&c| c != law) {
            ui.scope(|ui| {
                ui.spacing_mut().item_spacing.y = space::XXS;
                self.changes(ui, current);
                // The law in force asks for a technology the country lacks: no way back for now.
                if let Some((tech, stage)) = view.lock(current) {
                    let at = [
                        ("tech", Arg::String(i18n.tr(&format!("tech-{tech}")))),
                        (
                            "stage",
                            Arg::String(i18n.tr(&format!("tech-stage-{stage}"))),
                        ),
                    ];
                    bf_ui_kit::small(ui, &i18n.tr_args("laws-no-way-back", &at));
                }
            });
        }
        if let Some((army, paid)) = self.army {
            law_army(ui, i18n, army, paid);
            bf_ui_kit::gap(ui, space::XS);
        }
        if self.held() {
            group_sides(ui, i18n, view, &view.stances(law), self.in_force());
        }
        // Where every option holds in the same places, the law in force says it for all.
        let reach = view.scopes(law);
        let said = current.is_some_and(|c| c != law);
        if !said && alike(view, view.law_group(law)) && !reach.is_empty() {
            let at = [("where", Arg::String(places(i18n, &reach)))];
            bf_ui_kit::gap(ui, space::XS);
            bf_ui_kit::small(ui, &i18n.tr_args("laws-holds-in", &at));
        }
        asked
    }

    /// Every effect the change moves, in the order of the table.
    fn changes(&self, ui: &mut Ui, current: usize) {
        let (i18n, view, law) = (self.i18n, self.view, self.law);
        let name = i18n.tr(&format!("law-{}", view.law_key(current)));
        let tip = [
            i18n.tr_args("laws-changes-from", &[("law", Arg::String(name))]),
            i18n.tr("laws-effects-inert"),
        ];
        noted_caption(ui, &i18n.tr("laws-changes"), &tip.join("\n"));
        let mut changes = view.changes(law);
        if changes.is_empty() {
            bf_ui_kit::small(ui, &i18n.tr("laws-changes-none"));
        }
        let table = in_families(view.effects_apart(view.law_group(law)));
        changes.sort_by_key(|c| table.iter().position(|(e, _)| *e == c.effect));
        for c in &changes {
            let full = effect_name(i18n, c.effect);
            // As the heads of the table say it.
            let mut name = family(c.effect).map_or(full.clone(), |(over, part)| {
                let words = [
                    ("over", Arg::String(i18n.tr(over))),
                    ("part", Arg::String(i18n.tr(part))),
                ];
                // The whole head does not fit a line, and the law is of the tax.
                let cap = over == "laws-over-tax-cap";
                let key = ["laws-changes-part", "laws-changes-cap"][usize::from(cap)];
                i18n.tr_args(key, &words)
            });
            // Another law in force moves the same effect: the number is not the one in the table.
            if view.politics().law_effect(law, c.effect) != c.to {
                name = i18n.tr_args("laws-changes-all", &[("effect", Arg::String(name))]);
            }
            let name = marked(i18n, c.effect, name);
            let mut tip = effect_base(i18n, c.effect);
            if family(c.effect).is_some() {
                tip = format!("{full}\n{tip}");
            }
            if !matches!(reading(c.effect, c.to), Reading::Multiplier(_)) {
                tip = format!("{tip}\n{}", i18n.tr("laws-points-tip"));
            }
            if unread(c.effect) {
                tip = format!("{tip}\n{}", i18n.tr("laws-unread-tip"));
            }
            bf_ui_kit::stat_line(ui, &name, &change_text(i18n, c), &tip);
        }
    }

    /// What stays at the bottom: who prefers which law, and the act. Returns the command when the
    /// player proposes the law.
    fn foot(
        &self,
        ui: &mut Ui,
        width: f32,
        narrow: bool,
        leads: &mut Leads,
    ) -> Option<GameCommand> {
        let size = Vec2::new(width, self.foot_height(narrow));
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        let line = egui::Stroke::new(1.0, ink(ui).border);
        ui.painter()
            .hline(rect.x_range(), rect.top() - space::XS, line);
        let act = match (self.held(), narrow) {
            (false, _) => rect,
            (true, true) => {
                let x = rect.center().x;
                let over = rect.with_max_x(x - space::MD);
                super::region(ui, over, |ui| self.sides(ui));
                rect.with_min_x(x)
            }
            (true, false) => {
                let over = rect.with_max_y(rect.top() + SIDES_H);
                super::region(ui, over, |ui| self.sides(ui));
                rect.with_min_y(over.bottom() + space::SM)
            }
        };
        super::region(ui, act, |ui| self.act(ui, leads))
    }

    fn sides(&self, ui: &mut Ui) {
        let i18n = self.i18n;
        let Some(b) = LawsView::balance(&self.view.stances(self.law)) else {
            return;
        };
        let share = |v: u32| crate::text::pct_text(i18n, percent(i18n, v as i32));
        let words = [
            (i18n.tr("laws-sides-lose"), share(b.against), b.against),
            (
                i18n.tr("laws-sides-even"),
                share(b.indifferent),
                b.indifferent,
            ),
            (i18n.tr("laws-sides-gain"), share(b.for_), b.for_),
        ];
        let voted = self.view.term(self.law).is_some();
        let tip = i18n.tr(["laws-sides-tip", "bill-sides-tip"][usize::from(voted)]);
        let part = |k: usize| Part {
            label: &words[k].0,
            value: &words[k].1,
            amount: f64::from(words[k].2),
            tip: &tip,
        };
        ui.add_space(space::XS);
        sides(ui, &[part(0), part(1), part(2)]);
    }

    fn act(&self, ui: &mut Ui, leads: &mut Leads) -> Option<GameCommand> {
        let asked = self.ask(ui, leads);
        let decree = self.view.decree(self.law).filter(|_| {
            bf_ui_kit::gap(ui, space::XS);
            super::law_decree::button(ui, self.i18n, self.view, self.law)
        });
        decree.or(asked)
    }

    fn ask(&self, ui: &mut Ui, leads: &mut Leads) -> Option<GameCommand> {
        let i18n = self.i18n;
        // A law that takes time says when it is voted, the others when they are in force.
        let vote = self.view.vote(self.law, self.date);
        let on = match vote {
            Some(month) => crate::text::month_year(i18n, month),
            None => self.starts.clone(),
        };
        let on = [("date", Arg::String(on))];
        let voted = usize::from(vote.is_some());
        let (text, sealed) = match self.view.propose(self.law) {
            Ok(command) => {
                let label = i18n.tr_args(["laws-propose", "bill-propose"][voted], &on);
                let button = Button::primary(&label).width(f32::INFINITY).show(ui);
                let tip = keys::tip(ui.ctx(), &label, id::PROPOSE_LAW);
                let button = button.on_hover_text(tip);
                let done = keys::pressed(ui, id::PROPOSE_LAW, &button)
                    || keys::fired(ui.ctx(), id::PROPOSE_LAW);
                return done.then_some(command);
            }
            Err(Blocked::InForce) => return None,
            Err(Blocked::NeedsTech(tech, stage)) => {
                ui.spacing_mut().item_spacing.y = space::XS;
                let [text, tip] = needs_text(i18n, (tech, stage));
                let link = bf_ui_kit::link_plain(ui, &text);
                if link.clicked() || keys::single(ui, "laws.research", 'E', link.rect) {
                    leads.research = Some(tech.to_owned());
                }
                link.on_hover_text(bf_ui_kit::tooltip_text(&tip));
                Button::secondary(&i18n.tr("laws-propose-shut"))
                    .width(f32::INFINITY)
                    .enabled(false)
                    .show(ui);
                return None;
            }
            Err(Blocked::Underway) => {
                let withdraw = i18n.tr("bill-withdraw");
                let button = Button::secondary(&withdraw);
                let button = button.width(f32::INFINITY).show(ui);
                let done = button.clicked() || keys::single(ui, "laws.withdraw", 'R', button.rect);
                button.on_hover_text(bf_ui_kit::tooltip_text(&i18n.tr("bill-withdraw-tip")));
                return done.then(|| GameCommand::WithdrawBill {
                    tag: self.view.tag.clone(),
                });
            }
            Err(Blocked::Busy(other)) => {
                ui.spacing_mut().item_spacing.y = space::XS;
                let name = i18n.tr(&format!("law-{}", self.view.law_key(other)));
                let text = i18n.tr_args("bill-busy", &[("law", Arg::String(name))]);
                let link = bf_ui_kit::link_plain(ui, &text);
                if link.clicked() || keys::single(ui, "laws.underway", 'E', link.rect) {
                    leads.law = Some(other);
                }
                link.on_hover_text(bf_ui_kit::tooltip_text(&i18n.tr("bill-busy-tip")));
                Button::secondary(&i18n.tr("laws-propose-shut"))
                    .width(f32::INFINITY)
                    .enabled(false)
                    .show(ui);
                return None;
            }
            Err(Blocked::Resting(until)) => {
                let until = crate::text::month_year(i18n, (until.year, until.month));
                let until = [("date", Arg::String(until))];
                (i18n.tr_args("bill-resting", &until), false)
            }
            Err(Blocked::Pending) => (
                i18n.tr_args(["laws-proposed", "bill-proposed"][voted], &on),
                true,
            ),
            Err(Blocked::NotHeld) => (i18n.tr("laws-propose-not-held"), false),
        };
        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
            if sealed {
                bf_ui_kit::badge_large(ui, &text, bf_ui_kit::Tone::Accent);
            } else {
                bf_ui_kit::small(ui, &text);
            }
        });
        None
    }
}

/// A caption with what explains the block under the pointer.
fn noted_caption(ui: &mut Ui, text: &str, tip: &str) {
    bf_ui_kit::noted(ui, tip, |ui| bf_ui_kit::caption(ui, text));
}

fn clout_text(i18n: &I18n, s: &Stance) -> String {
    s.clout.map_or(bf_ui_kit::figures::NONE.into(), |c| {
        crate::text::pct_text(i18n, percent(i18n, i32::from(c)))
    })
}

/// Which law each group prefers, or how it stands on the one in force: a bar as long as the group is
/// strong, on the side of its stance. The order and the scale are the same for every law; those who do
/// not care are in one line that opens.
fn group_sides(ui: &mut Ui, i18n: &I18n, view: &LawsView, stances: &[Stance], in_force: bool) {
    let care = stances.iter().filter(|s| s.total != 0).count();
    let [hint, less, more, none] = if in_force {
        [
            "laws-stances-hint",
            "laws-stance-against",
            "laws-stance-for",
            "laws-stances-none-in-force",
        ]
    } else {
        [
            "laws-stances-hint-change",
            "laws-sides-lose",
            "laws-sides-gain",
            "laws-stances-none",
        ]
    }
    .map(|key| i18n.tr(key));
    let title = i18n.tr("laws-stances");
    if care == 0 {
        noted_caption(ui, &title, &hint);
        bf_ui_kit::small(ui, &none);
        return;
    }
    let texts: Vec<[String; 4]> = stances
        .iter()
        .map(|s| {
            [
                i18n.tr(&format!("ig-{}", view.interest_group_key(s.group))),
                clout_text(i18n, s),
                points(i18n, s.total),
                stance_tip(i18n, view, s),
            ]
        })
        .collect();
    let bars: Vec<Bar<'_>> = stances
        .iter()
        .zip(&texts)
        .map(|(s, [label, aside, value, tip])| Bar {
            label,
            value,
            amount: s.clout.map(|c| f64::from(c) * s.total.signum() as f64),
            aside,
            tip,
            ..Default::default()
        })
        .collect();
    let most = stances.iter().filter_map(|s| s.clout).max().unwrap_or(0);
    let aside = i18n.tr("laws-col-clout");
    let heads = Sides {
        title: &title,
        tip: &hint,
        less: &less,
        more: &more,
        aside: &aside,
    };
    let write = |rest: &[usize]| {
        let n = [("n", Arg::Num(rest.len() as f64))];
        (i18n.tr_args("laws-indifferent", &n), String::new())
    };
    let shown = RankedBars::new("laws.indifferent", &bars)
        .sides(f64::from(most.max(1)), heads)
        .rest(care, &write)
        .show(ui);
    if let Some(mut fold) = shown.rest
        && keys::single(ui, "laws.indifferent", 'I', fold.rect)
    {
        fold.toggle(ui.ctx());
    }
}

/// Who the group is, and its stance term by term: the weight times how far the effect moves.
fn stance_tip(i18n: &I18n, view: &LawsView, s: &Stance) -> String {
    let key = view.interest_group_key(s.group);
    let total = [("value", Arg::String(points(i18n, s.total)))];
    let mut lines = vec![
        i18n.tr_args("laws-stance-line", &total),
        i18n.tr(&format!("ig-{key}-desc")),
    ];
    for t in &s.terms {
        // Or the term alone.
        let sum = if t.weight == 0 {
            points(i18n, t.value)
        } else {
            format!(
                "{} × {} = {}",
                signed_int(t.weight.into()),
                points(i18n, t.delta.into()),
                points(i18n, t.value)
            )
        };
        lines.push(format!("{}: {sum}", effect_name(i18n, t.effect)));
    }
    lines.join("\n")
}

// ---------------------------------------------------------------------------------------------
// Numbers

/// An effect's value in words: a ceiling, a share or a multiplier.
fn value_text(i18n: &I18n, effect: usize, value: i32) -> String {
    match reading(effect, value) {
        Reading::NoCap => i18n.tr("laws-value-no-cap"),
        Reading::Cap(v) => i18n.tr_args(
            "laws-value-cap",
            &[("value", Arg::String(percent(i18n, v)))],
        ),
        Reading::Share(v) => i18n.tr_args(
            "laws-value-share",
            &[("value", Arg::String(percent(i18n, v)))],
        ),
        Reading::Multiplier(v) => i18n.tr_args(
            "laws-value-multiplier",
            &[(
                "value",
                Arg::String(i18n.decimal(f64::from(v) / 1000.0, if v % 100 == 0 { 1 } else { 2 })),
            )],
        ),
    }
}

/// What an effect becomes and how far it moved: "25 % (+20 p.p.)".
fn change_text(i18n: &I18n, c: &EffectChange) -> String {
    let to = value_text(i18n, c.effect, c.to);
    let (key, name, change) = match (reading(c.effect, c.from), reading(c.effect, c.to)) {
        (Reading::NoCap, _) | (_, Reading::NoCap) => (
            "laws-change-from",
            "from",
            value_text(i18n, c.effect, c.from),
        ),
        (Reading::Multiplier(a), Reading::Multiplier(b)) => {
            let sign = if b < a { "−" } else { "+" };
            let d = (b - a).abs();
            let digits = if d % 100 == 0 { 1 } else { 2 };
            let d = i18n.decimal(f64::from(d) / 1000.0, digits);
            ("laws-change-times", "change", format!("{sign}{d}"))
        }
        _ => (
            "laws-change-points",
            "change",
            points(i18n, i64::from(c.to - c.from)),
        ),
    };
    i18n.tr_args(
        key,
        &[("value", Arg::String(to)), (name, Arg::String(change))],
    )
}

/// Per mille as a percentage, with a decimal only when it has one.
pub(super) fn percent(i18n: &I18n, per_mille: i32) -> String {
    let digits = usize::from(per_mille % 10 != 0);
    let s = i18n.decimal(f64::from(per_mille.abs()) / 10.0, digits);
    if per_mille < 0 { format!("−{s}") } else { s }
}

/// A stance or a term in points: weight × percentage points, signed.
pub(super) fn points(i18n: &I18n, per_mille: i64) -> String {
    let digits = usize::from(per_mille % 10 != 0);
    let s = i18n.decimal(per_mille.unsigned_abs() as f64 / 10.0, digits);
    match per_mille.signum() {
        1 => format!("+{s}"),
        -1 => format!("−{s}"),
        _ => s,
    }
}

fn signed_int(v: i64) -> String {
    match v.signum() {
        1 => format!("+{v}"),
        -1 => format!("−{}", v.unsigned_abs()),
        _ => "0".into(),
    }
}
