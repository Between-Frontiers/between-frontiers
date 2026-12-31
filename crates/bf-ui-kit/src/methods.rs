//! The production methods, engraved, and the strip that shows those of a building: one symbol each,
//! with how it stands in the country or in one state.

use egui::{
    Color32, ImageSource, Rect, Response, Sense, Shape, Stroke, Ui, include_image, pos2, vec2,
};

use crate::icons::{Icon, paint_icon};
use crate::surface::{figure, ink, sized};
use crate::theme::sans;
use crate::tokens::{radius, size, space};

/// The engraving of a method, by its key in the catalogue. `None` for any other key.
pub fn source(key: &str) -> Option<ImageSource<'static>> {
    Some(match key {
        "ai_assisted_research" => {
            include_image!("../../../assets/icons/methods/ai_assisted_research.svg")
        }
        "ai_tutored_campus" => {
            include_image!("../../../assets/icons/methods/ai_tutored_campus.svg")
        }
        "all_metal" => include_image!("../../../assets/icons/methods/all_metal.svg"),
        "animal_haulage" => include_image!("../../../assets/icons/methods/animal_haulage.svg"),
        "arsenal" => include_image!("../../../assets/icons/methods/arsenal.svg"),
        "assembly_line" => include_image!("../../../assets/icons/methods/assembly_line.svg"),
        "automatic_exchange" => {
            include_image!("../../../assets/icons/methods/automatic_exchange.svg")
        }
        "automatic_loom" => include_image!("../../../assets/icons/methods/automatic_loom.svg"),
        "automation" => include_image!("../../../assets/icons/methods/automation.svg"),
        "axe_and_saw" => include_image!("../../../assets/icons/methods/axe_and_saw.svg"),
        "bakelite" => include_image!("../../../assets/icons/methods/bakelite.svg"),
        "basic_oxygen" => include_image!("../../../assets/icons/methods/basic_oxygen.svg"),
        "blast_furnace_open_hearth" => {
            include_image!("../../../assets/icons/methods/blast_furnace_open_hearth.svg")
        }
        "break_bulk" => include_image!("../../../assets/icons/methods/break_bulk.svg"),
        "cable_tool" => include_image!("../../../assets/icons/methods/cable_tool.svg"),
        "canning" => include_image!("../../../assets/icons/methods/canning.svg"),
        "catalytic_cracking" => {
            include_image!("../../../assets/icons/methods/catalytic_cracking.svg")
        }
        "centrifuge" => include_image!("../../../assets/icons/methods/centrifuge.svg"),
        "chainsaw" => include_image!("../../../assets/icons/methods/chainsaw.svg"),
        "chemical_synthesis" => {
            include_image!("../../../assets/icons/methods/chemical_synthesis.svg")
        }
        "classroom" => include_image!("../../../assets/icons/methods/classroom.svg"),
        "coal_chemistry" => include_image!("../../../assets/icons/methods/coal_chemistry.svg"),
        "coal_fired" => include_image!("../../../assets/icons/methods/coal_fired.svg"),
        "computerized_banking" => {
            include_image!("../../../assets/icons/methods/computerized_banking.svg")
        }
        "computerized_campus" => {
            include_image!("../../../assets/icons/methods/computerized_campus.svg")
        }
        "computerized_research" => {
            include_image!("../../../assets/icons/methods/computerized_research.svg")
        }
        "containers" => include_image!("../../../assets/icons/methods/containers.svg"),
        "department_stores" => {
            include_image!("../../../assets/icons/methods/department_stores.svg")
        }
        "diesel_railway" => include_image!("../../../assets/icons/methods/diesel_railway.svg"),
        "digital_network" => include_image!("../../../assets/icons/methods/digital_network.svg"),
        "direct_reduction" => include_image!("../../../assets/icons/methods/direct_reduction.svg"),
        "dry_kiln" => include_image!("../../../assets/icons/methods/dry_kiln.svg"),
        "dry_kiln_gas" => include_image!("../../../assets/icons/methods/dry_kiln_gas.svg"),
        "electric_arc" => include_image!("../../../assets/icons/methods/electric_arc.svg"),
        "electric_furnace" => include_image!("../../../assets/icons/methods/electric_furnace.svg"),
        "electric_railway" => include_image!("../../../assets/icons/methods/electric_railway.svg"),
        "electronic_assembly" => {
            include_image!("../../../assets/icons/methods/electronic_assembly.svg")
        }
        "emulsion_polymerization" => {
            include_image!("../../../assets/icons/methods/emulsion_polymerization.svg")
        }
        "factory_ship" => include_image!("../../../assets/icons/methods/factory_ship.svg"),
        "feedlot" => include_image!("../../../assets/icons/methods/feedlot.svg"),
        "fertilized" => include_image!("../../../assets/icons/methods/fertilized.svg"),
        "flash_smelting" => include_image!("../../../assets/icons/methods/flash_smelting.svg"),
        "float_glass" => include_image!("../../../assets/icons/methods/float_glass.svg"),
        "gas_fired" => include_image!("../../../assets/icons/methods/gas_fired.svg"),
        "gas_heated" => include_image!("../../../assets/icons/methods/gas_heated.svg"),
        "gaseous_diffusion" => {
            include_image!("../../../assets/icons/methods/gaseous_diffusion.svg")
        }
        "general_hospital" => include_image!("../../../assets/icons/methods/general_hospital.svg"),
        "green_revolution" => include_image!("../../../assets/icons/methods/green_revolution.svg"),
        "haber_bosch" => include_image!("../../../assets/icons/methods/haber_bosch.svg"),
        "hall_heroult" => include_image!("../../../assets/icons/methods/hall_heroult.svg"),
        "hand_assembly" => include_image!("../../../assets/icons/methods/hand_assembly.svg"),
        "hand_blown" => include_image!("../../../assets/icons/methods/hand_blown.svg"),
        "hand_construction" => {
            include_image!("../../../assets/icons/methods/hand_construction.svg")
        }
        "hand_milking" => include_image!("../../../assets/icons/methods/hand_milking.svg"),
        "high_enrichment" => include_image!("../../../assets/icons/methods/high_enrichment.svg"),
        "hydroelectric" => include_image!("../../../assets/icons/methods/hydroelectric.svg"),
        "integrated_circuits" => {
            include_image!("../../../assets/icons/methods/integrated_circuits.svg")
        }
        "jet" => include_image!("../../../assets/icons/methods/jet.svg"),
        "lecture_halls" => include_image!("../../../assets/icons/methods/lecture_halls.svg"),
        "ledger_banking" => include_image!("../../../assets/icons/methods/ledger_banking.svg"),
        "mass_production" => include_image!("../../../assets/icons/methods/mass_production.svg"),
        "mechanized" => include_image!("../../../assets/icons/methods/mechanized.svg"),
        "mechanized_construction" => {
            include_image!("../../../assets/icons/methods/mechanized_construction.svg")
        }
        "mechanized_mining" => {
            include_image!("../../../assets/icons/methods/mechanized_mining.svg")
        }
        "milking_machines" => include_image!("../../../assets/icons/methods/milking_machines.svg"),
        "monument" => include_image!("../../../assets/icons/methods/monument.svg"),
        "networked_campus" => include_image!("../../../assets/icons/methods/networked_campus.svg"),
        "networked_research" => {
            include_image!("../../../assets/icons/methods/networked_research.svg")
        }
        "nuclear" => include_image!("../../../assets/icons/methods/nuclear.svg"),
        "offshore" => include_image!("../../../assets/icons/methods/offshore.svg"),
        "oil_fired" => include_image!("../../../assets/icons/methods/oil_fired.svg"),
        "open_pit" => include_image!("../../../assets/icons/methods/open_pit.svg"),
        "open_range" => include_image!("../../../assets/icons/methods/open_range.svg"),
        "petrochemistry" => include_image!("../../../assets/icons/methods/petrochemistry.svg"),
        "pick_and_shovel" => include_image!("../../../assets/icons/methods/pick_and_shovel.svg"),
        "plantation" => include_image!("../../../assets/icons/methods/plantation.svg"),
        "polyethylene" => include_image!("../../../assets/icons/methods/polyethylene.svg"),
        "power_loom" => include_image!("../../../assets/icons/methods/power_loom.svg"),
        "production_reactor" => {
            include_image!("../../../assets/icons/methods/production_reactor.svg")
        }
        "refrigeration" => include_image!("../../../assets/icons/methods/refrigeration.svg"),
        "research_institute" => {
            include_image!("../../../assets/icons/methods/research_institute.svg")
        }
        "reverberatory" => include_image!("../../../assets/icons/methods/reverberatory.svg"),
        "riveted_hull" => include_image!("../../../assets/icons/methods/riveted_hull.svg"),
        "road_haulage" => include_image!("../../../assets/icons/methods/road_haulage.svg"),
        "rotary_drilling" => include_image!("../../../assets/icons/methods/rotary_drilling.svg"),
        "sail_and_oar" => include_image!("../../../assets/icons/methods/sail_and_oar.svg"),
        "secondary_classes" => {
            include_image!("../../../assets/icons/methods/secondary_classes.svg")
        }
        "shops" => include_image!("../../../assets/icons/methods/shops.svg"),
        "smallholding" => include_image!("../../../assets/icons/methods/smallholding.svg"),
        "solvent_extraction" => {
            include_image!("../../../assets/icons/methods/solvent_extraction.svg")
        }
        "steam_railway" => include_image!("../../../assets/icons/methods/steam_railway.svg"),
        "steam_trawler" => include_image!("../../../assets/icons/methods/steam_trawler.svg"),
        "street_work" => include_image!("../../../assets/icons/methods/street_work.svg"),
        "supermarkets" => include_image!("../../../assets/icons/methods/supermarkets.svg"),
        "superphosphate" => include_image!("../../../assets/icons/methods/superphosphate.svg"),
        "telegraph_telephone" => {
            include_image!("../../../assets/icons/methods/telegraph_telephone.svg")
        }
        "tenements" => include_image!("../../../assets/icons/methods/tenements.svg"),
        "thermal_cracking" => include_image!("../../../assets/icons/methods/thermal_cracking.svg"),
        "traditional" => include_image!("../../../assets/icons/methods/traditional.svg"),
        "transistors" => include_image!("../../../assets/icons/methods/transistors.svg"),
        "vacuum_tubes" => include_image!("../../../assets/icons/methods/vacuum_tubes.svg"),
        "welded_hull" => include_image!("../../../assets/icons/methods/welded_hull.svg"),
        "wet_kiln" => include_image!("../../../assets/icons/methods/wet_kiln.svg"),
        "wood_and_fabric" => include_image!("../../../assets/icons/methods/wood_and_fabric.svg"),
        "wood_pulp" => include_image!("../../../assets/icons/methods/wood_pulp.svg"),
        "workshop" => include_image!("../../../assets/icons/methods/workshop.svg"),
        _ => return None,
    })
}

/// Paints the engraving in `rect`; a works for a method without one.
pub fn paint(ui: &Ui, key: &str, rect: Rect, color: Color32) {
    let image = source(key).unwrap_or_else(|| Icon::Works.source());
    egui::Image::new(image).tint(color).paint_at(ui, rect);
}

/// What stands between a method and its use.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Gate {
    #[default]
    Open,
    /// The technology is not known: faded, with a padlock.
    Locked,
    /// The market lacks an input: the mark of an alarm.
    Short,
}

/// A method in a [`strip`].
#[derive(Clone, Copy, Debug, Default)]
pub struct Sign<'a> {
    pub key: &'a str,
    /// Some plant runs it: a full square.
    pub in_use: bool,
    /// The government fixed it: the ring of the red pen, which goes round nothing else but the
    /// page that is open.
    pub fixed: bool,
    pub gate: Gate,
    /// What is written under it: in how many states it runs. Empty for one state.
    pub count: &'a str,
    /// What a reader hears: the name and how it stands, in words.
    pub said: &'a str,
}

/// The place of a symbol, the square in it and the engraving in the square.
const CELL: f32 = 34.0;
const BOX: f32 = 26.0;
const ENGRAVING: f32 = 20.0;
/// The line of the numbers under the symbols.
const COUNT_H: f32 = 15.0;

/// Width of a strip of `n` methods.
pub fn width(n: usize) -> f32 {
    CELL * n as f32
}

/// Height of a strip, with the numbers under the symbols or without.
pub fn height(counted: bool) -> f32 {
    CELL + if counted { COUNT_H } else { 0.0 }
}

/// The methods of a building side by side. Each answers to the pointer and to the keyboard; the
/// caller gives each its [`card`] and acts on the clicks.
pub fn strip(ui: &mut Ui, signs: &[Sign<'_>]) -> Vec<Response> {
    let tall = height(signs.iter().any(|s| !s.count.is_empty()));
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        signs.iter().map(|s| sign(ui, s, tall)).collect()
    })
    .inner
}

fn sign(ui: &mut Ui, s: &Sign<'_>, tall: f32) -> Response {
    let (cell, response) = ui.allocate_exact_size(vec2(CELL, tall), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), s.said));
    if !ui.is_rect_visible(cell) {
        return response;
    }
    let i = ink(ui);
    let center = pos2(cell.center().x, cell.top() + CELL / 2.0);
    let square = Rect::from_center_size(center, vec2(BOX, BOX));
    let painter = ui.painter();
    let engraving = if s.in_use {
        painter.rect_filled(square, radius::SM, i.primary);
        i.on_accent
    } else {
        if response.hovered() {
            painter.rect_filled(square, radius::SM, i.hover);
        }
        let line = if s.gate == Gate::Locked {
            i.border
        } else {
            i.border_strong
        };
        painter.rect_stroke(
            square,
            radius::SM,
            Stroke::new(1.0, line),
            egui::StrokeKind::Inside,
        );
        match s.gate {
            Gate::Locked => i.text_muted.gamma_multiply(0.55),
            _ => i.text,
        }
    };
    let drawing = Rect::from_center_size(center, vec2(ENGRAVING, ENGRAVING));
    paint(ui, s.key, drawing, engraving);
    // The marks stand on a patch of the sheet, over the corner of the square.
    match s.gate {
        Gate::Open => {}
        Gate::Locked => {
            let at = square.right_bottom() - vec2(3.0, 5.0);
            painter.circle_filled(at, 8.5, i.raised);
            crate::figures::padlock(ui, at, i.text_muted);
        }
        Gate::Short => {
            let at = square.right_top() + vec2(-3.0, 3.0);
            painter.circle_filled(at, 7.5, i.raised);
            let mark = Rect::from_center_size(at, vec2(13.0, 13.0));
            paint_icon(ui, Icon::Alert, mark, i.danger);
        }
    }
    if s.fixed {
        let seed = crate::dossier::seed_of(s.key);
        let ring = square.expand(2.5);
        painter.add(Shape::mesh(crate::dossier::pen_ring(ring, seed)));
    }
    if response.has_focus() {
        painter.rect_stroke(
            Rect::from_center_size(center, vec2(CELL, CELL)),
            radius::SM,
            Stroke::new(1.5, i.accent),
            egui::StrokeKind::Inside,
        );
    }
    if !s.count.is_empty() {
        let font = figure(ui, sans(sized(ui, size::SMALL)));
        let color = if s.in_use { i.text } else { i.text_muted };
        let text = painter.layout_no_wrap(s.count.to_owned(), font, color);
        let at = pos2(
            cell.center().x - text.size().x / 2.0,
            cell.bottom() - COUNT_H / 2.0 - text.size().y / 2.0,
        );
        painter.galley(at, text, color);
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Width of a [`card`].
pub const CARD_W: f32 = 380.0;

/// The card of a symbol: under the pointer, and also while the keyboard is on it.
pub fn card(sign: &Response, add: impl FnOnce(&mut Ui)) {
    let mut tip = egui::Tooltip::for_enabled(sign);
    tip.popup = (tip.popup)
        .anchor(sign.rect)
        .align(egui::RectAlign::BOTTOM_START);
    if sign.has_focus() {
        tip.popup = tip.popup.open(true);
    }
    tip.width(CARD_W).show(|ui| {
        ui.set_width(CARD_W);
        ui.spacing_mut().item_spacing.y = space::XS;
        add(ui);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root() -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    /// Every method the game names has its engraving, and no two are the same drawing.
    #[test]
    fn every_method_is_engraved_once() {
        let text = std::fs::read_to_string(root().join("assets/i18n/en/economy.ftl")).unwrap();
        let mut drawings = std::collections::BTreeMap::new();
        for line in text.lines() {
            let Some((key, _)) = line
                .strip_prefix("method-")
                .and_then(|rest| rest.split_once(" ="))
            else {
                continue;
            };
            assert!(source(key).is_some(), "no engraving of {key}");
            let file = root().join(format!("assets/icons/methods/{key}.svg"));
            let drawing = std::fs::read_to_string(file).unwrap();
            if let Some(other) = drawings.insert(drawing, key.to_owned()) {
                panic!("{key} and {other} are the same drawing");
            }
        }
        assert!(drawings.len() > 100, "only {} methods", drawings.len());
    }

    /// The symbols stand side by side in the room the strip says it takes, in every standing, and
    /// a reader hears each.
    #[test]
    fn a_strip_takes_its_room() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let sign = |key, said| Sign {
            key,
            said,
            ..Default::default()
        };
        let signs = [
            Sign {
                in_use: true,
                fixed: true,
                count: "12",
                ..sign("lecture_halls", "Lecture halls")
            },
            Sign {
                gate: Gate::Locked,
                count: "0",
                ..sign("computerized_campus", "Computerized campus")
            },
            Sign {
                gate: Gate::Short,
                count: "3",
                ..sign("networked_campus", "Networked campus")
            },
        ];
        for counted in [true, false] {
            let mut rects = Vec::new();
            for _ in 0..2 {
                let mut frame = ctx.run_ui(egui::RawInput::default(), |ui| {
                    let signs = signs.map(|s| Sign {
                        count: if counted { s.count } else { "" },
                        ..s
                    });
                    rects = strip(ui, &signs).iter().map(|r| r.rect).collect();
                });
                frame.textures_delta.clear();
            }
            assert_eq!(rects.len(), signs.len());
            let whole = rects.iter().fold(Rect::NOTHING, |a, r| a.union(*r));
            assert!((whole.width() - width(signs.len())).abs() < 0.5);
            assert!((whole.height() - height(counted)).abs() < 0.5);
            for pair in rects.windows(2) {
                assert!(pair[0].right() <= pair[1].left() + 0.5);
            }
        }
    }
}
