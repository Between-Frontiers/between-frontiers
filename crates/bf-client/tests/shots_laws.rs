//! Prints of the folder of the laws: the law in force, one compared with it, one proposed, the
//! one more clout loses with than gains, the group with the most effects, one a movement asks for,
//! one that waits for a technology, and a narrow screen.
//! `cargo test -p bf-client --release --test shots_laws -- --ignored`; images in
//! `target/screenshots/laws/`.

#[path = "common/locked_law_case.rs"]
mod locked_law_case;
#[path = "common/shots.rs"]
mod shots;

use egui_kittest::kittest::{NodeT, Queryable, by};
use laplace_schelling::calendar::Date;
use shots::*;

const THEME: &str = "laws";

type H = egui_kittest::Harness<'static, bf_client::App>;

fn settle(h: &mut H) {
    for _ in 0..30 {
        std::thread::sleep(std::time::Duration::from_millis(25));
        h.run_steps(1);
    }
}

/// Presses the first button whose name starts with `part`.
fn press(h: &mut H, part: &str) {
    let find = |h: &H, act: fn(&egui_kittest::Node<'_>)| {
        let button = by()
            .role(egui::accesskit::Role::Button)
            .label_contains(part);
        let found = h.query_all(button).find(|n| {
            n.accesskit_node()
                .label()
                .is_some_and(|l| l.starts_with(part))
        });
        act(&found.unwrap_or_else(|| panic!("no button {part:?}")));
    };
    // Where it is once the list stopped scrolling.
    find(h, |n| n.scroll_to_me());
    settle(h);
    find(h, |n| n.click());
    settle(h);
}

/// The same campaign with a law that waits for a technology, picked. The map is not behind it.
fn locked(h: &H, w: f32, hh: f32) {
    use locked_law_case::{Locked, press};
    let case = Locked::new(h.state(), &root(), "GBR", bf_i18n::Locale::PtBr);
    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::vec2(w, hh))
        .wgpu()
        .build_ui_state(|ui, s: &mut Locked| s.draw(ui), case);
    h.set_render_cursor(false);
    h.run_steps(6);
    if w < 1000.0 {
        press(&mut h, "Economia · ");
    }
    press(&mut h, "Educação: ");
    press(&mut h, "Secundário universal");
    h.run_steps(20);
    let path = out_dir(THEME).join(format!("671-locked-{w}.png"));
    h.render().expect("render").save(&path).unwrap();
    println!("screenshot: {}", path.display());
}

#[test]
#[ignore = "needs a GPU (or software Vulkan) and the generated map; run with --ignored"]
fn the_folder_of_the_laws() {
    let user = std::env::temp_dir().join(format!("bf-shots-laws-tab-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    let s = session(
        "GBR",
        Date::new(1926, 2, 1),
        bf_sim::data::GameData::load(&root())
            .expect("game data")
            .switches,
    );
    for (locale, w, hh, steps) in [
        (
            "pt-BR",
            1920.0,
            1080.0,
            &[
                ("", "560-in-force"),
                ("Propriedade: ", "561-ownership"),
                ("Economia mista", "562-compared"),
                ("Propor lei", "563-proposed"),
                ("Direito de voto: ", "668-movement"),
                ("Governo colonial: ", "564-colonial"),
                ("Sindicatos: ", ""),
                ("Sindicatos proibidos", "558-more-lose"),
            ][..],
        ),
        (
            "pt-BR",
            1280.0,
            720.0,
            &[
                ("Tributação: ", "565-taxation"),
                ("Tributação indireta", "566-compared"),
                ("Sindicatos: ", ""),
                ("Sindicatos proibidos", "558-more-lose"),
                ("Serviço militar: ", "567-conscription"),
                ("Direito de voto: ", "668-movement"),
                ("Educação: ", "669-education"),
                ("Propriedade: ", ""),
                ("Economia mista", "562-compared"),
            ][..],
        ),
        (
            "en",
            1280.0,
            720.0,
            &[
                ("Education: ", "568-education"),
                ("Taxation: ", "557-taxation-en"),
                ("Voting rights: ", "670-movement-en"),
            ][..],
        ),
        (
            "pt-BR",
            960.0,
            540.0,
            &[
                ("Economia · ", "556-list-narrow"),
                ("Direito de voto: ", "668-movement"),
                ("Direitos · ", ""),
                ("Educação: ", ""),
                ("Secundário universal", "569-education"),
            ][..],
        ),
    ] {
        let home = user.join(format!("{locale}-{w}"));
        let save = write_campaign(&home, &s, "Leis", "GBR");
        let mut h = harness(home, locale, egui::vec2(w, hh));
        open(&mut h, save);
        settle(&mut h);
        h.key_press(egui::Key::L);
        settle(&mut h);
        for (button, name) in steps {
            if !button.is_empty() {
                press(&mut h, button);
            }
            if !name.is_empty() {
                shot(&mut h, THEME, &format!("{name}-{w}"));
            }
        }
        if locale == "pt-BR" {
            locked(&h, w, hh);
        }
    }
    let _ = std::fs::remove_dir_all(&user);
}
