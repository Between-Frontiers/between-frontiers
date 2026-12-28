//! The emblems of the groups of laws: one solid figure each, in one ink, read at 24 px.

use egui::text::LayoutJob;
use egui::{Color32, ImageSource, Rect, Sense, Ui, Vec2, include_image, pos2};

use crate::components::tooltip_text;
use crate::surface::{figure, ink, is_roomy, one_line};
use crate::theme::{sans, sans_medium, sans_semibold};
use crate::tokens::{size, space};

/// The emblem of a group of laws, by its key in the catalogue. `None` where there is none.
pub fn source(key: &str) -> Option<ImageSource<'static>> {
    Some(match key {
        "banking" => include_image!("../../../assets/icons/laws/banking.svg"),
        "broadcasting" => include_image!("../../../assets/icons/laws/broadcasting.svg"),
        "citizenship" => include_image!("../../../assets/icons/laws/citizenship.svg"),
        "civil_service" => include_image!("../../../assets/icons/laws/civil_service.svg"),
        "colonial_labour" => include_image!("../../../assets/icons/laws/colonial_labour.svg"),
        "colonial_rule" => include_image!("../../../assets/icons/laws/colonial_rule.svg"),
        "conscription" => include_image!("../../../assets/icons/laws/conscription.svg"),
        "education" => include_image!("../../../assets/icons/laws/education.svg"),
        "emigration" => include_image!("../../../assets/icons/laws/emigration.svg"),
        "foreign_capital" => include_image!("../../../assets/icons/laws/foreign_capital.svg"),
        "franchise" => include_image!("../../../assets/icons/laws/franchise.svg"),
        "government" => include_image!("../../../assets/icons/laws/government.svg"),
        "health" => include_image!("../../../assets/icons/laws/health.svg"),
        "immigration" => include_image!("../../../assets/icons/laws/immigration.svg"),
        "internal_movement" => include_image!("../../../assets/icons/laws/internal_movement.svg"),
        "land_tenure" => include_image!("../../../assets/icons/laws/land_tenure.svg"),
        "ownership" => include_image!("../../../assets/icons/laws/ownership.svg"),
        "policing" => include_image!("../../../assets/icons/laws/policing.svg"),
        "press" => include_image!("../../../assets/icons/laws/press.svg"),
        "religion" => include_image!("../../../assets/icons/laws/religion.svg"),
        "social_insurance" => include_image!("../../../assets/icons/laws/social_insurance.svg"),
        "taxation" => include_image!("../../../assets/icons/laws/taxation.svg"),
        "trade" => include_image!("../../../assets/icons/laws/trade.svg"),
        "unemployment_insurance" => {
            include_image!("../../../assets/icons/laws/unemployment_insurance.svg")
        }
        "unions" => include_image!("../../../assets/icons/laws/unions.svg"),
        "working_conditions" => include_image!("../../../assets/icons/laws/working_conditions.svg"),
        _ => return None,
    })
}

/// Draws the emblem of `key` in `rect`: the name stands beside it, so it says nothing by itself.
pub fn paint(ui: &Ui, key: &str, rect: Rect, color: Color32) {
    if let Some(image) = source(key) {
        egui::Image::new(image).tint(color).paint_at(ui, rect);
    }
}

/// The mark that people ask for a law, around `c`: 8 px wide.
pub(crate) fn pennant(ui: &Ui, c: egui::Pos2, color: Color32) {
    let points = [(-4.0, 3.5), (0.0, -4.0), (4.0, 3.5)];
    let points = points.map(|(dx, dy)| c + egui::vec2(dx, dy)).to_vec();
    let none = egui::Stroke::NONE;
    ui.painter()
        .add(egui::Shape::convex_polygon(points, color, none));
}

/// A group in the list: its emblem, its name, the law in force and, under it, the one proposed.
#[must_use]
pub struct Entry<'a> {
    /// The group, by its key in the catalogue: its emblem.
    pub key: &'a str,
    pub title: &'a str,
    pub current: &'a str,
    pub next: Option<&'a str>,
    /// What the movements ask here: the support, and the tip.
    pub asked: Option<(&'a str, &'a str)>,
    pub selected: bool,
    /// Whether the country has a law of the group.
    pub held: bool,
}

impl Entry<'_> {
    pub fn show(self, ui: &mut Ui) -> egui::Response {
        /// Height of what the law proposed adds to the row.
        const NEXT_H: f32 = 16.0;
        // The row, the emblem and the letters of the name and of the law, small and roomy.
        let (row_h, side, name, law) = if is_roomy(ui) {
            (55.0, 32.0, 17.0, size::BODY)
        } else {
            (40.0, 24.0, size::SMALL, size::HINT)
        };
        let i = ink(ui);
        let sub = if self.held {
            i.text_muted
        } else {
            i.text_faint
        };
        // The law in force is named whole: on a second line where one is short.
        let from = space::SM + side + space::SM;
        let w = ui.available_width() - from - space::SM;
        let mut job = LayoutJob::simple(self.current.to_owned(), sans(law), sub, w);
        job.wrap.max_rows = 2;
        let current = ui.painter().layout_job(job);
        let sub_font = sans(law);
        let law_h = one_line(ui, "A", sub_font.clone(), sub, 99.0).size().y;
        let wrapped = (current.size().y - law_h).max(0.0);
        let next_h = if self.next.is_some() { NEXT_H } else { 0.0 };
        let more = next_h + wrapped;
        let size = Vec2::new(ui.available_width(), row_h + more);
        let (rect, response) = ui.allocate_exact_size(size, Sense::click());
        let mut label = format!("{}: {}", self.title, self.current);
        if let Some(next) = &self.next {
            label = format!("{label} → {next}");
        }
        let selected = self.selected;
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::Role::Button, true, selected, label.clone())
        });
        let fill = if selected {
            i.accent_soft
        } else if response.hovered() {
            i.hover
        } else {
            Color32::TRANSPARENT
        };
        ui.painter().rect_filled(rect, 0, fill);
        if selected {
            let bar = Rect::from_min_size(rect.min, Vec2::new(3.0, rect.height()));
            ui.painter().rect_filled(bar, 0, i.accent);
        }
        let lines = rect.height() - more;
        let at = pos2(rect.left() + space::SM, rect.top() + (lines - side) / 2.0);
        let color = if self.held { i.text } else { i.text_faint };
        let emblem = Rect::from_min_size(at, Vec2::splat(side));
        paint(ui, self.key, emblem, color);
        let x = emblem.right() + space::SM;
        let mut right = rect.right() - space::SM;
        let title_font = sans_semibold(name);
        let title_h = one_line(ui, "A", title_font.clone(), i.text, 99.0).size().y;
        let y = rect.top() + ((lines - title_h - law_h - 1.0) / 2.0).max(1.0);
        if let Some((share, _)) = &self.asked {
            let font = figure(ui, sans_medium(law));
            let g = one_line(ui, share, font, i.accent, f32::INFINITY);
            right -= g.size().x;
            let mid = y + title_h / 2.0;
            ui.painter()
                .galley(pos2(right, mid - g.size().y / 2.0), g, i.accent);
            // A pennant: someone asks for another law here.
            let c = pos2(right - 9.0, mid);
            pennant(ui, c, i.accent);
            right -= 9.0 + 4.0 + space::XS;
        }
        let title = one_line(ui, self.title, title_font, i.text, right - x);
        ui.painter().galley(pos2(x, y), title, i.text);
        let y = y + title_h + 1.0;
        ui.painter().galley(pos2(x, y), current, sub);
        if let Some(next) = &self.next {
            let next = one_line(ui, &format!("→ {next}"), sub_font, i.accent, w);
            ui.painter()
                .galley(pos2(x, y + wrapped + NEXT_H), next, i.accent);
        }
        let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
        match &self.asked {
            Some((_, tip)) => response.on_hover_text(tooltip_text(tip)),
            None => response,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_group_of_laws_has_an_emblem() {
        let file = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../assets/i18n/en/politics.ftl"
        );
        let text = std::fs::read_to_string(file).unwrap();
        let mut seen = 0;
        for line in text.lines() {
            let Some((key, _)) = line
                .strip_prefix("law-group-")
                .and_then(|rest| rest.split_once(" ="))
            else {
                continue;
            };
            seen += 1;
            assert!(source(key).is_some(), "no emblem of {key}");
        }
        assert!(seen >= 26, "only {seen} groups found");
    }
}
