//! Picking another country by name, from the keyboard: the screens that act on a country (a
//! demand, a proposal at the negotiation table) take the one selected on the map, or the one
//! found here — a search field, the countries that match, a key tip on each, Enter for the
//! first. So the whole path from a demand to the peace needs no mouse.

use bf_i18n::I18n;
use bf_ui_kit::tokens::space;
use bf_ui_kit::{Button, ButtonSize};
use egui::Ui;

use super::map_pick;
use crate::flags::Flags;
use crate::keys;
use crate::text::{country_name, folded};
use crate::world::{Country, World};

/// Height of the flag of the country chosen.
const FLAG_H: f32 = 18.0;

/// The picker's state.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FindUi {
    pub open: bool,
    pub query: String,
}

/// The countries an action on another country may name: every one with land on the map but
/// `except` (the player's). The search lists these, and the choice on the map lights them.
pub fn listed<'a>(world: &'a World, except: &'a str) -> impl Iterator<Item = &'a Country> {
    world.countries.iter().filter(move |c| {
        c.tag() != except && !(c.states.is_empty() && c.colonial_states.is_empty())
    })
}

/// What [`row`] was asked.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Asked {
    /// The country found by name.
    pub tag: Option<String>,
    /// To choose on the map.
    pub on_map: bool,
}

/// The two ways to choose a country, side by side: by name (key `open_key`), and on the map, whose
/// button is the `n`th of its family (`map_key`). `except` is left out of both (the player's).
#[allow(clippy::too_many_arguments)]
pub fn row(
    ui: &mut Ui,
    i18n: &I18n,
    world: &World,
    except: &str,
    st: &mut FindUi,
    id: &str,
    open_key: char,
    (map_key, n): (&str, &str),
) -> Asked {
    let (tag, on_map) = bf_ui_kit::row2(
        ui,
        |ui| find(ui, i18n, world, except, st, id, open_key),
        |ui| map_pick::button_across(ui, i18n, map_key, n),
    );
    Asked { tag, on_map }
}

/// The country already chosen, in one line; with `change`, a link opens the choice again (key
/// `open_key`, the same as the search's).
pub fn chosen(
    ui: &mut Ui,
    i18n: &I18n,
    flag: Option<(&Flags, &World)>,
    tag: &str,
    change: Option<(&mut FindUi, &str, char)>,
) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = space::SM;
        if let Some((flags, world)) = flag
            && let Some(c) = world.countries.iter().find(|c| c.tag() == tag)
        {
            crate::flags::flag(ui, flags, c, FLAG_H);
        }
        bf_ui_kit::heading(ui, &country_name(i18n, tag));
        if let Some((st, id, open_key)) = change {
            let b = bf_ui_kit::link(ui, &i18n.tr("find-country-change"));
            if b.clicked() || keys::single(ui, &format!("{id}.find"), open_key, b.rect) {
                st.open = true;
                st.query.clear();
            }
        }
    });
}

/// A button that opens the search ("Choose a country…", key `open_key`), and the search while
/// open. Returns the tag picked, and closes.
fn find(
    ui: &mut Ui,
    i18n: &I18n,
    world: &World,
    except: &str,
    st: &mut FindUi,
    id: &str,
    open_key: char,
) -> Option<String> {
    if !st.open {
        let b = Button::secondary(&i18n.tr("find-country"))
            .size(ButtonSize::Small)
            .width(ui.available_width())
            .show(ui);
        if b.clicked() || keys::single(ui, &format!("{id}.find"), open_key, b.rect) {
            st.open = true;
            st.query.clear();
        }
        return None;
    }
    // By name in the interface language.
    let found = matching(
        listed(world, except).map(|c| (c.tag().to_owned(), country_name(i18n, c.tag()))),
        &st.query,
    );
    let mut picked = None;
    ui.horizontal(|ui| {
        let field = bf_ui_kit::text_field(ui, &mut st.query, 240.0);
        if !field.has_focus() && !field.lost_focus() {
            field.request_focus();
        }
        if field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            picked = found.first().map(|(t, _)| t.clone());
        }
        // Escape closes the search; a second one reaches the window.
        let escaped = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Escape));
        let close = Button::ghost(&i18n.tr("find-country-cancel"))
            .size(ButtonSize::Small)
            .show(ui);
        if escaped
            || close.clicked()
            || keys::single(ui, &format!("{id}.find.cancel"), 'V', close.rect)
        {
            st.open = false;
        }
    });
    bf_ui_kit::small(
        ui,
        &i18n.tr_args(
            "find-country-count",
            &[("n", bf_i18n::Arg::Num(found.len() as f64))],
        ),
    );
    egui::ScrollArea::vertical()
        .id_salt((id, "find"))
        .max_height(160.0)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(space::XS, space::XS);
                for (k, (tag, name)) in found.iter().enumerate() {
                    let b = Button::secondary(name).size(ButtonSize::Small).show(ui);
                    if b.clicked()
                        || keys::item(
                            ui,
                            'Z',
                            format!("{id}.find.{tag}"),
                            &(k + 1).to_string(),
                            b.rect,
                        )
                    {
                        picked = Some(tag.clone());
                    }
                }
            });
        });
    if picked.is_some() {
        st.open = false;
        st.query.clear();
    }
    picked
}

/// The countries (tag, name) a query finds, all of them, in the order of the alphabet. Accents and
/// capitals do not count: "Romenia" finds "Romênia", and "África do Sul" comes under A.
fn matching(
    countries: impl Iterator<Item = (String, String)>,
    query: &str,
) -> Vec<(String, String)> {
    let q = folded(query.trim());
    let mut found: Vec<(String, String)> = countries
        .filter(|(tag, name)| q.is_empty() || folded(name).contains(&q) || folded(tag) == q)
        .collect();
    found.sort_by_cached_key(|(_, name)| folded(name));
    found
}

#[cfg(test)]
mod tests {
    use super::matching;

    fn list(names: &[&str]) -> Vec<(String, String)> {
        names
            .iter()
            .enumerate()
            .map(|(k, n)| (format!("T{k:02}"), (*n).to_owned()))
            .collect()
    }

    #[test]
    fn a_query_without_accents_finds_the_country() {
        let all = list(&["Romênia", "Tchecoslováquia", "Peru"]);
        for (query, name) in [
            ("romenia", "Romênia"),
            ("SLOVAQUIA", "Tchecoslováquia"),
            ("t02", "Peru"),
        ] {
            let found = matching(all.clone().into_iter(), query);
            assert_eq!(found.len(), 1, "{query}");
            assert_eq!(found[0].1, name);
        }
    }

    #[test]
    fn the_whole_list_shows_and_an_accent_keeps_its_place() {
        let mut names = vec!["Zâmbia", "África do Sul", "Brasil"];
        names.extend(["Chile"; 60]);
        let found = matching(list(&names).into_iter(), "");
        assert_eq!(found.len(), names.len(), "no country left out");
        assert_eq!(found[0].1, "África do Sul");
        assert_eq!(found.last().unwrap().1, "Zâmbia");
    }
}
