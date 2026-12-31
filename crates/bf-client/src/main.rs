//! Between Frontiers game client.

/// The icon of the window (`assets/brand`). Wayland takes it from the shortcut instead, by the
/// window's id, `between-frontiers`.
const ICON: &[u8] = include_bytes!("../../../assets/brand/icon-256.png");

fn main() -> eframe::Result {
    let paths = bf_client::paths::Paths::discover();
    // The player's game opens with every rule on (data/profiles/play.ron); `BF_PROFILE` overrides.
    bf_sim::data::GameData::open_with_profile("play");
    // The window as the settings have it, the first time. After that eframe opens it with the size
    // and the maximized state it closed with (`window` in its `app.ron`), and `with_room` has the
    // last word (a size that does not fit the monitor is the system's to cut).
    let display = bf_client::settings::Settings::load(&paths.settings_file()).display;
    use bf_client::display::Mode;
    let ours = bf_client::window_bar::left_to_us();
    let room = if ours {
        bf_ui_kit::window_bar::HEIGHT
    } else {
        0.0
    };
    let [least_w, least_h] = bf_client::display::MIN_SIZE;
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Between Frontiers")
            .with_icon(eframe::icon_data::from_png_bytes(ICON).expect("the icon is a PNG"))
            .with_inner_size(bf_client::display::first_size(display, ours))
            .with_maximized(display.size.is_none() || display.mode == Mode::Borderless)
            .with_decorations(display.mode != Mode::Borderless && !ours)
            .with_fullscreen(display.mode == Mode::Fullscreen)
            // The floor every screen is proven to fit (`tests/layout_matrix.rs`).
            .with_min_inner_size([least_w, least_h + room]),
        window_builder: Some(Box::new(move |window| {
            bf_client::display::with_room(window, display, ours)
        })),
        renderer: eframe::Renderer::Wgpu,
        ..Default::default()
    };
    eframe::run_native(
        "between-frontiers",
        options,
        Box::new(move |cc| Ok(Box::new(bf_client::App::new(cc, paths)))),
    )
}
