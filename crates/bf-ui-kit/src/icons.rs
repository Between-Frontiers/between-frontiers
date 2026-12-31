//! Monochrome SVG icons from `assets/icons`, drawn in white and tinted at use.

use egui::{Color32, ImageSource, Response, Ui, Vec2, include_image};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Coins,
    People,
    Heart,
    Book,
    Hourglass,
    City,
    Pause,
    Play,
    Minus,
    Plus,
    Menu,
    /// Three dots: more options.
    More,
    Shield,
    Chart,
    Globe,
    Star,
    Map,
    Grid,
    Density,
    Crown,
    Coin,
    Pie,
    Flask,
    Hand,
    Pen,
    Marker,
    Arrow,
    Text,
    Eraser,
    Laser,
    Undo,
    Redo,
    Trash,
    /// The government's folders: a sheet of accounts, a crane, a bond, a steamer, scales, a helmet,
    /// a seat of government, a factory.
    Budget,
    Works,
    Bond,
    Ship,
    Scales,
    Helmet,
    Government,
    Factory,
    Swap,
    Check,
    /// Asks for attention.
    Alert,
    /// Refused, not allowed.
    Forbid,
    Letter,
    /// A sheet still to be written.
    Sheet,
}

impl Icon {
    pub fn source(self) -> ImageSource<'static> {
        match self {
            Icon::Check => include_image!("../../../assets/icons/check.svg"),
            Icon::Alert => include_image!("../../../assets/icons/alert.svg"),
            Icon::Forbid => include_image!("../../../assets/icons/forbid.svg"),
            Icon::Letter => include_image!("../../../assets/icons/letter.svg"),
            Icon::Sheet => include_image!("../../../assets/icons/sheet.svg"),
            Icon::Coins => include_image!("../../../assets/icons/coins.svg"),
            Icon::Flask => include_image!("../../../assets/icons/flask.svg"),
            Icon::People => include_image!("../../../assets/icons/people.svg"),
            Icon::Heart => include_image!("../../../assets/icons/heart.svg"),
            Icon::Book => include_image!("../../../assets/icons/book.svg"),
            Icon::Hourglass => include_image!("../../../assets/icons/hourglass.svg"),
            Icon::City => include_image!("../../../assets/icons/city.svg"),
            Icon::Pause => include_image!("../../../assets/icons/pause.svg"),
            Icon::Play => include_image!("../../../assets/icons/play.svg"),
            Icon::Minus => include_image!("../../../assets/icons/minus.svg"),
            Icon::Plus => include_image!("../../../assets/icons/plus.svg"),
            Icon::Menu => include_image!("../../../assets/icons/menu.svg"),
            Icon::More => include_image!("../../../assets/icons/more.svg"),
            Icon::Shield => include_image!("../../../assets/icons/shield.svg"),
            Icon::Chart => include_image!("../../../assets/icons/chart.svg"),
            Icon::Globe => include_image!("../../../assets/icons/globe.svg"),
            Icon::Star => include_image!("../../../assets/icons/star.svg"),
            Icon::Map => include_image!("../../../assets/icons/map.svg"),
            Icon::Grid => include_image!("../../../assets/icons/grid.svg"),
            Icon::Density => include_image!("../../../assets/icons/density.svg"),
            Icon::Crown => include_image!("../../../assets/icons/crown.svg"),
            Icon::Coin => include_image!("../../../assets/icons/coin.svg"),
            Icon::Pie => include_image!("../../../assets/icons/pie.svg"),
            Icon::Hand => include_image!("../../../assets/icons/hand.svg"),
            Icon::Pen => include_image!("../../../assets/icons/pen.svg"),
            Icon::Marker => include_image!("../../../assets/icons/marker.svg"),
            Icon::Arrow => include_image!("../../../assets/icons/arrow.svg"),
            Icon::Text => include_image!("../../../assets/icons/text.svg"),
            Icon::Eraser => include_image!("../../../assets/icons/eraser.svg"),
            Icon::Laser => include_image!("../../../assets/icons/laser.svg"),
            Icon::Undo => include_image!("../../../assets/icons/undo.svg"),
            Icon::Redo => include_image!("../../../assets/icons/redo.svg"),
            Icon::Trash => include_image!("../../../assets/icons/trash.svg"),
            Icon::Budget => include_image!("../../../assets/icons/budget.svg"),
            Icon::Works => include_image!("../../../assets/icons/works.svg"),
            Icon::Bond => include_image!("../../../assets/icons/bond.svg"),
            Icon::Ship => include_image!("../../../assets/icons/ship.svg"),
            Icon::Scales => include_image!("../../../assets/icons/scales.svg"),
            Icon::Government => include_image!("../../../assets/icons/government.svg"),
            Icon::Factory => include_image!("../../../assets/icons/factory.svg"),
            Icon::Helmet => include_image!("../../../assets/icons/helmet.svg"),
            Icon::Swap => include_image!("../../../assets/icons/swap.svg"),
        }
    }
}

/// An icon of `size` points in `color`.
pub fn icon(ui: &mut Ui, icon: Icon, size: f32, color: Color32) -> Response {
    ui.add(
        egui::Image::new(icon.source())
            .fit_to_exact_size(Vec2::splat(size))
            .tint(color),
    )
}

/// Paints an icon into a rectangle without allocating layout space.
pub fn paint_icon(ui: &Ui, icon: Icon, rect: egui::Rect, color: Color32) {
    egui::Image::new(icon.source())
        .tint(color)
        .paint_at(ui, rect);
}

/// A tool of the HUD: the icon alone on the sheet, a wash under the pointer, and a disc of ink when
/// `active`.
pub fn tool_button(ui: &mut Ui, icon: Icon, side: f32, tip: &str, active: bool) -> Response {
    use crate::{surface::ink, tokens::radius};
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(side), egui::Sense::click());
    let name = tip.to_owned();
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name.clone()));
    let i = ink(ui);
    let hovered = response.hovered();
    let painter = ui.painter();
    if active {
        let fill = if hovered { i.primary_hover } else { i.primary };
        painter.circle_filled(rect.center(), side / 2.0, fill);
    } else if hovered {
        painter.rect_filled(rect, radius::MD, i.hover);
    }
    // Focused from the keyboard: a line around it.
    if response.has_focus() {
        let line = egui::Stroke::new(1.5, i.accent);
        painter.rect_stroke(rect, radius::MD, line, egui::StrokeKind::Outside);
    }
    let tint = if active { i.on_accent } else { i.text };
    paint_icon(ui, icon, rect.shrink(side * 0.24), tint);
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(crate::components::tooltip_text(tip))
}

/// Square button showing only an icon; `tip` explains it on hover.
pub fn icon_button(ui: &mut Ui, icon: Icon, side: f32, tip: &str, active: bool) -> Response {
    use crate::{surface::ink, tokens::radius};
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(side), egui::Sense::click());
    let tip_text = tip.to_owned();
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tip_text.clone()));
    let hovered = response.hovered();
    let fill = if active {
        ink(ui).accent
    } else if hovered {
        ink(ui).hover
    } else {
        ink(ui).raised
    };
    // Focused from the keyboard: the accent around it.
    let stroke = if active || response.has_focus() {
        ink(ui).accent
    } else if hovered {
        ink(ui).border_strong
    } else {
        ink(ui).border
    };
    ui.painter().rect(
        rect,
        radius::MD,
        fill,
        egui::Stroke::new(1.0, stroke),
        egui::StrokeKind::Inside,
    );
    let tint = if active {
        ink(ui).on_accent
    } else {
        ink(ui).text
    };
    paint_icon(ui, icon, rect.shrink(side * 0.24), tint);
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(crate::components::tooltip_text(tip))
}

/// The cross of everything that closes, `side` wide. Two strokes, not a glyph: the same weight at
/// every scale.
pub fn close_mark(painter: &egui::Painter, c: egui::Pos2, side: f32, stroke: egui::Stroke) {
    let h = side / 2.0;
    painter.line_segment([c + Vec2::new(-h, -h), c + Vec2::new(h, h)], stroke);
    painter.line_segment([c + Vec2::new(h, -h), c + Vec2::new(-h, h)], stroke);
}

/// The mark of everything that folds: a triangle that points down while open and to the side while
/// folded.
pub fn fold_mark(painter: &egui::Painter, c: egui::Pos2, open: bool, tint: Color32) {
    let tip = if open {
        [(-4.0, -2.0), (4.0, -2.0), (0.0, 3.0)]
    } else {
        [(-2.0, -4.0), (3.0, 0.0), (-2.0, 4.0)]
    };
    painter.add(egui::Shape::convex_polygon(
        tip.map(|(x, y)| c + Vec2::new(x, y)).to_vec(),
        tint,
        egui::Stroke::NONE,
    ));
}

/// The close button of a window's header: an X drawn 16 px wide in a 32 px square, the size of
/// the header's other buttons, with a fill on hover and on focus (the accent around it when
/// focused). `label` ("Close") is what screen readers read; `tip` ("Close (Esc)") shows on hover.
pub fn close_button(ui: &mut Ui, label: &str, tip: &str) -> Response {
    use crate::{surface::ink, tokens::radius};
    const SIDE: f32 = 32.0;
    const MARK: f32 = 16.0;
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(SIDE), egui::Sense::click());
    let name = label.to_owned();
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name.clone()));
    let hovered = response.hovered();
    let focused = response.has_focus();
    if hovered || focused {
        ui.painter().rect(
            rect,
            radius::MD,
            ink(ui).hover,
            egui::Stroke::new(
                1.0,
                if focused {
                    ink(ui).accent
                } else {
                    ink(ui).border
                },
            ),
            egui::StrokeKind::Inside,
        );
    }
    let stroke = egui::Stroke::new(
        2.0,
        if hovered || focused {
            ink(ui).text
        } else {
            ink(ui).text_muted
        },
    );
    close_mark(ui.painter(), rect.center(), MARK, stroke);
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(crate::components::tooltip_text(tip))
}
