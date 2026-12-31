//! The tools every list that may pass twenty items has: search by name, filter, order and count
//! (`bf_ui_kit::list`), with their words and keys. A screen says what its items are called, how
//! they can be filtered and ordered, and gets back those to draw:
//!
//! ```ignore
//! let rows = ListTools::new("influence", rows)
//!     .filter(i18n.tr("list-influence-mostly"), |p| p.mostly)
//!     .sort(i18n.tr("list-influence-largest"), |a, b| b.top().total_cmp(&a.top()))
//!     .show(ui, i18n, |p| country_name(p));
//! ```
//!
//! `tests/long_lists.rs` asks every screen for the long lists it draws.

use std::cmp::Ordering;
use std::ops::Range;

use bf_i18n::{Arg, I18n};
use bf_ui_kit::list::{self, LONG, Order, State, Words, folded};
use egui::Ui;

use crate::keys;
use crate::world::World;

type Keep<'a, T> = Box<dyn Fn(&T) -> bool + 'a>;
type Compare<'a, T> = Box<dyn Fn(&T, &T) -> Ordering + 'a>;
type Name<'a, T> = Box<dyn Fn(&T) -> String + 'a>;

/// A list about to be drawn; see the module.
pub struct ListTools<'a, T> {
    id: &'static str,
    items: Vec<T>,
    own: Option<String>,
    filters: Vec<(String, Keep<'a, T>)>,
    sorts: Vec<(String, Compare<'a, T>)>,
    code: Option<Name<'a, T>>,
    always: bool,
    by_name: bool,
    in_popup: bool,
}

impl<'a, T> ListTools<'a, T> {
    /// `id` keeps what the player asked of the list, for as long as the game is open.
    pub fn new(id: &'static str, items: Vec<T>) -> Self {
        Self {
            id,
            items,
            own: None,
            filters: Vec::new(),
            sorts: Vec::new(),
            code: None,
            always: false,
            by_name: false,
            in_popup: false,
        }
    }

    /// One more choice of what to show; "everything" is always the first.
    pub fn filter(mut self, label: String, keep: impl Fn(&T) -> bool + 'a) -> Self {
        self.filters.push((label, Box::new(keep)));
        self
    }

    /// One more order; the list's own is always the first, and "A to Z" the last.
    pub fn sort(mut self, label: String, by: impl Fn(&T, &T) -> Ordering + 'a) -> Self {
        self.sorts.push((label, Box::new(by)));
        self
    }

    /// The name of the order the items come in, where "the game's" says too little.
    pub fn own(mut self, label: String) -> Self {
        self.own = Some(label);
        self
    }

    /// The list opens from A to Z instead of in an order of its own.
    pub fn by_name(mut self) -> Self {
        self.by_name = true;
        self
    }

    /// A short code that also finds the item, when typed whole: a country's tag.
    pub fn code(mut self, code: impl Fn(&T) -> String + 'a) -> Self {
        self.code = Some(Box::new(code));
        self
    }

    /// The tools stand over a short list too: where a search was there before.
    pub fn always(mut self) -> Self {
        self.always = true;
        self
    }

    /// The list is in a popup, where the menus are buttons that go to the next option.
    pub fn in_popup(mut self) -> Self {
        self.in_popup = true;
        self
    }

    /// Draws the tools where the list needs them, and gives the items to draw, in order. When the
    /// player's search leaves none, it says so and offers to clear it.
    pub fn show(self, ui: &mut Ui, i18n: &I18n, name: impl Fn(&T) -> String) -> Vec<T> {
        self.show_field(ui, i18n, name).0
    }

    /// [`Self::show`], with the search field for a screen that sends the keyboard there.
    pub fn show_field(
        self,
        ui: &mut Ui,
        i18n: &I18n,
        name: impl Fn(&T) -> String,
    ) -> (Vec<T>, Option<egui::Response>) {
        let Self {
            id,
            items,
            own,
            filters,
            sorts,
            code,
            always,
            by_name,
            in_popup,
        } = self;
        let total = items.len();
        let mut state = State::load(ui.ctx(), id);
        // A short list has no tools, but those in use stay until the player undoes them.
        if total == 0 || !(always || total > LONG || state != State::default()) {
            if by_name {
                return (
                    list::pick(items, &state, &name, |_| true, Order::Name),
                    None,
                );
            }
            return (items, None);
        }
        let shows: Vec<String> = std::iter::once(i18n.tr("list-tools-all"))
            .chain(filters.iter().map(|f| f.0.clone()))
            .collect();
        let az = i18n.tr("list-tools-name");
        let mut orders = vec![match own {
            _ if by_name => az.clone(),
            Some(own) => own,
            None => i18n.tr("list-tools-own"),
        }];
        orders.extend(sorts.iter().map(|s| s.0.clone()));
        if !by_name {
            orders.push(az);
        }
        let keep = |st: &State, t: &T| {
            let kept = match st.filter.checked_sub(1) {
                Some(k) => filters.get(k).is_none_or(|f| f.1(t)),
                None => true,
            };
            let q = st.query.trim();
            kept && (q.is_empty()
                || st.finds(&name(t))
                || code.as_ref().is_some_and(|c| folded(&c(t)) == folded(q)))
        };
        let placed = list::tools(
            ui,
            id,
            &mut state,
            &Words {
                search: &i18n.tr("list-tools-search"),
                show: &i18n.tr("list-tools-show"),
                sort: &i18n.tr("list-tools-sort"),
                turns: in_popup,
            },
            &shows,
            &orders,
            |st| {
                let left = items.iter().filter(|t| keep(st, t)).count();
                count(i18n, left, total)
            },
        );
        if keys::single(ui, &format!("list.{id}.search"), 'F', placed.search.rect) {
            placed.search.request_focus();
        }
        // The key of a menu goes to its next option.
        let mut typed = false;
        for (rect, what, letter, on, n) in [
            (placed.filter, "show", 'M', &mut state.filter, shows.len()),
            (placed.sort, "sort", 'O', &mut state.sort, orders.len()),
        ] {
            if let Some(rect) = rect
                && keys::single(ui, &format!("list.{id}.{what}"), letter, rect)
            {
                *on = (*on + 1) % n;
                typed = true;
            }
        }
        if typed {
            ui.ctx().request_repaint();
        }
        let order = match state.sort {
            0 if by_name => Order::Name,
            0 => Order::Own,
            k => match sorts.get(k - 1) {
                Some((_, by)) => Order::By(by.as_ref()),
                None => Order::Name,
            },
        };
        // `keep` has searched already.
        let left = list::pick(items, &State::default(), &name, |t| keep(&state, t), order);
        if left.is_empty() && none(ui, i18n, id, &i18n.tr("list-tools-none")) {
            state.clear();
            ui.ctx().request_repaint();
        }
        state.store(ui.ctx(), id);
        (left, Some(placed.search))
    }
}

/// Lines on a page of a list that goes in pages.
pub const PAGE: usize = 25;

/// The page where line `i` is.
pub fn page_of(i: usize) -> usize {
    i / PAGE
}

/// The bar of pages over a list of `total` lines, where one page does not hold them, and the lines
/// of the page in sight. A page the list no longer has gives way to its last.
pub fn pages(ui: &mut Ui, i18n: &I18n, id: &str, total: usize, page: &mut usize) -> Range<usize> {
    *page = (*page).min(page_of(total.saturating_sub(1)));
    // Before the bar: what it changes is drawn whole on the next frame.
    let shown = lines_of(*page, total);
    if total > PAGE {
        let placed = page_bar(ui, i18n, (id, "over"), total, page);
        let pages = page_of(total - 1);
        for (k, (rect, to)) in placed
            .into_iter()
            .zip([0, page.saturating_sub(1), *page + 1, pages])
            .enumerate()
        {
            let key = (k + 1).to_string();
            if keys::item(ui, 'D', format!("list.{id}.page.{key}"), &key, rect) {
                *page = to.min(pages);
                ui.ctx().request_repaint();
            }
        }
    }
    shown
}

/// [`pages`] for a list whose screen keeps no page of its own: the page lives as long as the window's
/// memory. `follow` is the line that has to be in sight (the one open or picked): the page goes to it
/// when it changes, and the player is free to turn pages after.
pub fn paged(
    ui: &mut Ui,
    i18n: &I18n,
    id: &str,
    total: usize,
    follow: Option<usize>,
) -> Range<usize> {
    let kept = egui::Id::unique(("list-paged", id));
    let (mut page, was): (usize, Option<usize>) = ui.data(|d| d.get_temp(kept)).unwrap_or_default();
    if follow != was
        && let Some(i) = follow
    {
        page = page_of(i);
    }
    let shown = pages(ui, i18n, id, total, &mut page);
    ui.data_mut(|d| d.insert_temp(kept, (page, follow)));
    shown
}

/// The same bar under the list, so as not to go back up; true when it changed the page.
pub fn pages_below(ui: &mut Ui, i18n: &I18n, id: &str, total: usize, page: &mut usize) -> bool {
    let before = *page;
    if total > PAGE {
        page_bar(ui, i18n, (id, "under"), total, page);
    }
    *page != before
}

fn lines_of(page: usize, total: usize) -> Range<usize> {
    (page * PAGE).min(total)..((page + 1) * PAGE).min(total)
}

fn page_bar(
    ui: &mut Ui,
    i18n: &I18n,
    id: (&str, &str),
    total: usize,
    page: &mut usize,
) -> [egui::Rect; 4] {
    let before = *page;
    let shown = lines_of(*page, total);
    let pages = page_of(total - 1) + 1;
    let text = |n: usize| Arg::String(n.to_string());
    let range = [
        ("from", text(shown.start + 1)),
        ("to", text(shown.end)),
        ("total", text(total)),
    ];
    let words = list::PageWords {
        range: &i18n.tr_args("list-pages-range", &range),
        tips: ["first", "previous", "next", "last"].map(|k| i18n.tr(&format!("list-pages-{k}"))),
        page: &i18n.tr("list-pages-page"),
        of: &i18n.tr_args("list-pages-of", &[("n", text(pages))]),
    };
    let placed = list::pages(ui, id, page, pages, &words);
    if *page != before {
        ui.ctx().request_repaint();
    }
    placed
}

/// How many of the `marked` the search or the filter leaves out of the list drawn (`shown` of them
/// are in it): they are still marked, and the player has to know.
pub fn marked_out_of_sight(ui: &mut Ui, i18n: &I18n, marked: usize, shown: usize) {
    let n = marked.saturating_sub(shown);
    if n > 0 {
        let n = [("n", Arg::Num(n as f64))];
        bf_ui_kit::warn(ui, &i18n.tr_args("list-states-hidden", &n));
    }
}

/// `what`, how many states and all their names: "Estados a ceder (2): Alsácia, Lorena". It takes
/// the keys that are sent, so that one the map does not know is still told.
pub fn every_state(i18n: &I18n, world: Option<&World>, what: String, keys: &[String]) -> String {
    let mut names: Vec<String> = keys
        .iter()
        .map(|k| {
            world
                .and_then(|w| w.states.iter().find(|s| s.def.key == *k))
                .map_or_else(|| k.clone(), |s| crate::text::state_name(i18n, &s.def))
        })
        .collect();
    names.sort_by_cached_key(|n| folded(n));
    i18n.tr_args(
        "list-states-all",
        &[
            ("what", Arg::String(what)),
            ("n", Arg::String(names.len().to_string())),
            ("names", Arg::String(names.join(", "))),
        ],
    )
}

/// "12 of 160".
pub fn count(i18n: &I18n, shown: usize, total: usize) -> String {
    i18n.tr_args(
        "list-tools-count",
        &[
            ("shown", Arg::Num(shown as f64)),
            ("total", Arg::Num(total as f64)),
        ],
    )
}

/// The place of the rows when the search or a filter leaves none; true when the player clears it.
pub fn none(ui: &mut Ui, i18n: &I18n, id: &str, text: &str) -> bool {
    let button = list::none(ui, text, &i18n.tr("list-tools-clear"));
    button.clicked() || keys::single(ui, &format!("list.{id}.clear"), 'L', button.rect)
}

/// Whether the list `id` shows `name` under its search: the map that picks the same items asks
/// it, so that both answer the search.
pub fn finds(ctx: &egui::Context, id: &str, name: &str) -> bool {
    State::load(ctx, id).finds(name)
}

/// What the player typed in the search of the list `id`, if anything.
pub fn query(ctx: &egui::Context, id: &str) -> Option<String> {
    let state = State::load(ctx, id);
    let q = state.query.trim();
    (!q.is_empty()).then(|| q.to_owned())
}

/// Whether the search or the filter of the list `id` may hide some of it.
pub fn narrows(ctx: &egui::Context, id: &str) -> bool {
    State::load(ctx, id).narrows()
}

/// Shows the whole list `id` again: before leading the player to one of its items.
pub fn clear(ctx: &egui::Context, id: &str) {
    let mut state = State::load(ctx, id);
    if state.narrows() {
        state.clear();
        state.store(ctx, id);
    }
}
