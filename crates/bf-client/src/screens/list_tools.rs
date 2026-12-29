//! The tools every list that may pass twenty items has: search by name, filter, order and count
//! (`bf_ui_kit::list`), with their words and keys. A screen says what its items are called, how
//! they can be filtered and ordered, and gets back those to draw:
//!
//! ```ignore
//! let rows = ListTools::new("influence", rows)
//!     .filter(i18n.tr("influence-filter-ours"), |p| p.ours)
//!     .sort(i18n.tr("influence-sort-most"), |a, b| b.top().total_cmp(&a.top()))
//!     .show(ui, i18n, |p| country_name(p));
//! ```
//!
//! `tests/long_lists.rs` asks every screen for the long lists it draws.

use std::cmp::Ordering;

use bf_i18n::{Arg, I18n};
use bf_ui_kit::list::{self, LONG, Order, State, Words};
use egui::Ui;

use crate::keys;

type Keep<'a, T> = Box<dyn Fn(&T) -> bool + 'a>;
type Compare<'a, T> = Box<dyn Fn(&T, &T) -> Ordering + 'a>;

/// A list about to be drawn; see the module.
pub struct ListTools<'a, T> {
    id: &'static str,
    items: Vec<T>,
    own: Option<String>,
    filters: Vec<(String, Keep<'a, T>)>,
    sorts: Vec<(String, Compare<'a, T>)>,
    always: bool,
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
            always: false,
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

    /// The tools stand over a short list too: where a search was there before.
    pub fn always(mut self) -> Self {
        self.always = true;
        self
    }

    /// Draws the tools where the list needs them, and gives the items to draw, in order. When the
    /// player's search leaves none, it says so and offers to clear it.
    pub fn show(self, ui: &mut Ui, i18n: &I18n, name: impl Fn(&T) -> String) -> Vec<T> {
        let Self {
            id,
            items,
            own,
            filters,
            sorts,
            always,
        } = self;
        let total = items.len();
        let mut state = State::load(ui.ctx(), id);
        // A short list has no tools, but those in use stay until the player undoes them.
        if total == 0 || !(always || total > LONG || state != State::default()) {
            return items;
        }
        let shows: Vec<String> = std::iter::once(i18n.tr("list-tools-all"))
            .chain(filters.iter().map(|f| f.0.clone()))
            .collect();
        let orders: Vec<String> = std::iter::once(own.unwrap_or_else(|| i18n.tr("list-tools-own")))
            .chain(sorts.iter().map(|s| s.0.clone()))
            .chain([i18n.tr("list-tools-name")])
            .collect();
        let keep = |st: &State, t: &T| match st.filter.checked_sub(1) {
            Some(k) => filters.get(k).is_none_or(|f| f.1(t)),
            None => true,
        };
        let placed = list::tools(
            ui,
            id,
            &mut state,
            &Words {
                search: &i18n.tr("list-tools-search"),
                show: &i18n.tr("list-tools-show"),
                sort: &i18n.tr("list-tools-sort"),
            },
            &shows,
            &orders,
            |st| {
                let left = items
                    .iter()
                    .filter(|t| keep(st, t) && (!searches(st) || st.finds(&name(t))))
                    .count();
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
            0 => Order::Own,
            k => match sorts.get(k - 1) {
                Some((_, by)) => Order::By(by.as_ref()),
                None => Order::Name,
            },
        };
        let left = list::pick(items, &state, &name, |t| keep(&state, t), order);
        if left.is_empty() && none(ui, i18n, id, &i18n.tr("list-tools-none")) {
            state.clear();
            ui.ctx().request_repaint();
        }
        state.store(ui.ctx(), id);
        left
    }
}

fn searches(state: &State) -> bool {
    !state.query.trim().is_empty()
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
