//! The forces, engraved: a mark for each type of unit.

use egui::{Color32, ImageSource, Rect, Ui, include_image};

use crate::icons::Icon;

/// The engraving of a type of unit, by its key in the catalogue, and those of the reserve
/// (`reserve`) and of the navy (`anchor`). `None` for any other key.
pub fn source(key: &str) -> Option<ImageSource<'static>> {
    Some(match key {
        "air_transport" => include_image!("../../../assets/icons/troops/air_transport.svg"),
        "airborne" => include_image!("../../../assets/icons/troops/airborne.svg"),
        "anchor" => include_image!("../../../assets/icons/troops/anchor.svg"),
        "anti_air" => include_image!("../../../assets/icons/troops/anti_air.svg"),
        "armor" => include_image!("../../../assets/icons/troops/armor.svg"),
        "artillery" => include_image!("../../../assets/icons/troops/artillery.svg"),
        "attack" => include_image!("../../../assets/icons/troops/attack.svg"),
        "ballistic_missile" => include_image!("../../../assets/icons/troops/ballistic_missile.svg"),
        "battleship" => include_image!("../../../assets/icons/troops/battleship.svg"),
        "carrier" => include_image!("../../../assets/icons/troops/carrier.svg"),
        "cavalry" => include_image!("../../../assets/icons/troops/cavalry.svg"),
        "coastal" => include_image!("../../../assets/icons/troops/coastal.svg"),
        "cruiser" => include_image!("../../../assets/icons/troops/cruiser.svg"),
        "destroyer" => include_image!("../../../assets/icons/troops/destroyer.svg"),
        "drone" => include_image!("../../../assets/icons/troops/drone.svg"),
        "engineers" => include_image!("../../../assets/icons/troops/engineers.svg"),
        "escort" => include_image!("../../../assets/icons/troops/escort.svg"),
        "fighter" => include_image!("../../../assets/icons/troops/fighter.svg"),
        "garrison" => include_image!("../../../assets/icons/troops/garrison.svg"),
        "helicopter" => include_image!("../../../assets/icons/troops/helicopter.svg"),
        "infantry" => include_image!("../../../assets/icons/troops/infantry.svg"),
        "irregular" => include_image!("../../../assets/icons/troops/irregular.svg"),
        "light_infantry" => include_image!("../../../assets/icons/troops/light_infantry.svg"),
        "mechanized" => include_image!("../../../assets/icons/troops/mechanized.svg"),
        "mine_warfare" => include_image!("../../../assets/icons/troops/mine_warfare.svg"),
        "missile_defense" => include_image!("../../../assets/icons/troops/missile_defense.svg"),
        "missile_submarine" => include_image!("../../../assets/icons/troops/missile_submarine.svg"),
        "naval_aviation" => include_image!("../../../assets/icons/troops/naval_aviation.svg"),
        "nuclear_warhead" => include_image!("../../../assets/icons/troops/nuclear_warhead.svg"),
        "patrol" => include_image!("../../../assets/icons/troops/patrol.svg"),
        "reserve" => include_image!("../../../assets/icons/troops/reserve.svg"),
        "satellite" => include_image!("../../../assets/icons/troops/satellite.svg"),
        "strategic_bomber" => include_image!("../../../assets/icons/troops/strategic_bomber.svg"),
        "submarine" => include_image!("../../../assets/icons/troops/submarine.svg"),
        "transport" => include_image!("../../../assets/icons/troops/transport.svg"),
        _ => return None,
    })
}

/// Paints the engraving in `rect`; a shield for a type without one.
pub fn paint(ui: &Ui, key: &str, rect: Rect, color: Color32) {
    let image = source(key).unwrap_or_else(|| Icon::Shield.source());
    egui::Image::new(image).tint(color).paint_at(ui, rect);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every type of unit the game names has its engraving.
    #[test]
    fn every_type_is_engraved() {
        let file = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/i18n/en/war.ftl");
        let text = std::fs::read_to_string(file).unwrap();
        let mut seen = 0;
        for line in text.lines() {
            let Some((key, _)) = line
                .strip_prefix("unit-")
                .and_then(|rest| rest.split_once(" ="))
            else {
                continue;
            };
            seen += 1;
            assert!(source(key).is_some(), "no engraving of {key}");
        }
        assert!(seen > 20, "only {seen} types found");
    }
}
