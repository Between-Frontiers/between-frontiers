//! The sheet of keys (F1): every command with its keys, by screen, with a search. Read only;
//! the keys change in the settings' keyboard editor. Built from the same registry the keys run
//! on, so it never says a key the game does not answer.

use bf_i18n::Arg;
use bf_ui_kit::theme::{sans, sans_semibold};
use bf_ui_kit::tokens::{color, size, space};
use egui::{Rect, Sense, Ui};

use super::list_tools::{self, ListTools};
use crate::app::Shared;
use crate::keys::{self, Category, chord_label, id};

/// The open sheet.
#[derive(Clone, Debug, Default)]
pub struct Sheet {
    /// It was drawn once: what was searched the time before is gone.
    begun: bool,
}

/// One command on the sheet: its name and its keys, as printed on the board.
pub struct Row {
    pub category: Category,
    pub name: String,
    pub keys: Vec<String>,
}

/// Every command that has a key, by category, in the registry's order.
pub fn rows(shared: &Shared) -> Vec<Row> {
    let layout = shared.keys.config().layout;
    let mut out = Vec::new();
    for category in Category::ALL {
        for def in shared.keys.registry().all() {
            if def.category != category {
                continue;
            }
            let keys: Vec<String> = shared
                .keys
                .keys_of(def.id)
                .iter()
                .map(|c| chord_label(*c, layout, &shared.i18n))
                .collect();
            if keys.is_empty() {
                continue;
            }
            let name = shared.i18n.tr(&def.name_key());
            out.push(Row {
                category,
                name,
                keys,
            });
        }
    }
    out
}

/// Draws the sheet over `screen`; false when the player closed it.
pub fn show(ui: &mut Ui, screen: Rect, shared: &Shared, sheet: &mut Sheet) -> bool {
    let i18n = &shared.i18n;
    let mut open = true;
    ui.painter().rect_filled(screen, 0, color::SCRIM);
    keys::cover(ui, screen);
    let size = egui::vec2(
        (screen.width() - 2.0 * space::XL).min(720.0),
        (screen.height() - 2.0 * space::XL).min(820.0),
    );
    let panel = Rect::from_center_size(screen.center(), size);
    let block = ui.interact(
        screen,
        ui.make_persistent_id("keys-sheet-block"),
        Sense::click(),
    );
    if block.clicked()
        && !ui
            .input(|i| i.pointer.interact_pos())
            .is_some_and(|p| panel.contains(p))
    {
        open = false;
    }
    super::sheet(ui, panel, "keys-sheet");
    super::region(ui, panel.shrink(space::XL), |ui| {
        ui.spacing_mut().item_spacing.y = space::SM;
        ui.horizontal(|ui| {
            bf_ui_kit::title(ui, &i18n.tr("keys-sheet-title"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let label = i18n.tr("keys-sheet-close");
                let tip = keys::tip(ui.ctx(), &label, id::BACK);
                if bf_ui_kit::close_button(ui, &label, &tip).clicked() {
                    open = false;
                }
            });
        });
        let editor = keys::shortcut(ui.ctx(), id::KEYS).unwrap_or_default();
        bf_ui_kit::small(
            ui,
            &i18n.tr_args("keys-sheet-basis", &[("editor", Arg::String(editor))]),
        );
        // Each opening starts from the whole sheet.
        let opening = !std::mem::replace(&mut sheet.begun, true);
        if opening {
            list_tools::clear(ui.ctx(), "keys-sheet");
        }
        let mut tools = ListTools::new("keys-sheet", rows(shared)).always();
        for category in Category::ALL {
            tools = tools.filter(i18n.tr(category.name_key()), move |r| {
                r.category == category
            });
        }
        let (rows, field) =
            tools.show_field(ui, i18n, |r| format!("{} {}", r.name, r.keys.join(" ")));
        // The search takes the keyboard on opening, and only then: once Escape has left it, the
        // next one closes the sheet.
        if let Some(field) = field.filter(|_| opening) {
            field.request_focus();
        }
        egui::ScrollArea::vertical()
            .id_salt("keys-sheet-rows")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let width = ui.available_width();
                for category in Category::ALL {
                    let mut of = rows.iter().filter(|r| r.category == category).peekable();
                    if of.peek().is_none() {
                        continue;
                    }
                    ui.add_space(space::SM);
                    ui.label(
                        egui::RichText::new(i18n.tr(category.name_key()))
                            .font(sans_semibold(size::LABEL))
                            .color(color::ACCENT),
                    );
                    for row in of {
                        ui.horizontal(|ui| {
                            ui.set_width(width);
                            ui.label(
                                egui::RichText::new(&row.name)
                                    .font(sans(size::SMALL))
                                    .color(color::TEXT),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.label(
                                        egui::RichText::new(row.keys.join(" · "))
                                            .font(sans_semibold(size::SMALL))
                                            .color(color::TEXT_MUTED),
                                    );
                                },
                            );
                        });
                    }
                }
            });
    });
    open
}
