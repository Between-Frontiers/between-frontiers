//! The desk is heard: a window opened, changed and closed by its key asks for one sound each;
//! nothing sounds when a campaign opens, with the sound off or out of the window; the volumes
//! are set and written on the settings screen.

mod common;

use std::sync::{Arc, Mutex};

use bf_client::App;
use bf_client::app::Transition;
use bf_client::saves;
use bf_client::settings::Settings;
use bf_client::sound::{Cue, Mixer, Output};
use common::layout::app;
use egui::Key;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

struct Recorder(Arc<Mutex<Vec<Cue>>>);

impl Output for Recorder {
    fn play(&mut self, cue: Cue, _: usize, _: f32) {
        self.0.lock().unwrap().push(cue);
    }
}

fn steps(h: &mut Harness<'_, App>) {
    for _ in 0..8 {
        std::thread::sleep(std::time::Duration::from_millis(20));
        h.run_steps(1);
    }
    common::layout::settle(h);
}

#[test]
fn the_desk_is_heard() {
    let user = std::env::temp_dir().join(format!("bf-sounds-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    let mut h = app(user.clone(), "en", egui::vec2(1600.0, 900.0));
    let played = Arc::new(Mutex::new(Vec::new()));
    h.state_mut().sound = Mixer::new(Box::new(Recorder(played.clone())));
    let heard = |h: &mut Harness<'_, App>| {
        steps(h);
        std::mem::take(&mut *played.lock().unwrap())
    };

    // A step of the general volume is written and heard; one of the music's is only written.
    h.get_by_label("Settings").click();
    steps(&mut h);
    h.get_by_label("General volume").scroll_to_me();
    steps(&mut h);
    let down = |h: &mut Harness<'_, App>, row: &str| {
        let y = h.get_by_label(row).rect().center().y;
        h.query_all_by_label("−")
            .find(|n| (n.rect().center().y - y).abs() < 12.0)
            .expect("the row's −")
            .click();
    };
    assert_eq!(heard(&mut h), []);
    down(&mut h, "General volume");
    assert_eq!(heard(&mut h), [Cue::Sheet]);
    down(&mut h, "Music");
    assert_eq!(heard(&mut h), []);
    let (was, now) = (
        Settings::default(),
        Settings::load(&user.join("settings.ron")),
    );
    assert_eq!(now.volume_master, was.volume_master - 10);
    assert_eq!(now.volume_music, was.volume_music - 10);
    assert_eq!(now.volume_effects, was.volume_effects);

    let mut save = saves::create(
        &user.join("saves"),
        "Sounds",
        7,
        laplace_schelling::calendar::Date::new(1925, 1, 1),
    )
    .unwrap();
    save.meta.player = Some("SWE".into());
    saves::write(&save).unwrap();
    let ctx = h.ctx.clone();
    h.state_mut().apply(Transition::Game(save), &ctx);
    let started = std::time::Instant::now();
    while h.state().shared.world.is_none() && started.elapsed().as_secs() < 20 {
        steps(&mut h);
    }
    assert_eq!(heard(&mut h), [], "a campaign opens in silence");

    for (key, cue) in [
        (Key::N, Cue::FolderOpen),
        (Key::K, Cue::Tab),
        (Key::G, Cue::Tab),
        (Key::Escape, Cue::FolderClose),
    ] {
        h.key_press(key);
        assert_eq!(heard(&mut h), [cue], "{key:?}");
    }

    h.state_mut().shared.settings.muted = true;
    h.key_press(Key::N);
    assert_eq!(heard(&mut h), [], "muted");
    h.state_mut().shared.settings.muted = false;
    h.input_mut().focused = false;
    h.key_press(Key::Escape);
    assert_eq!(heard(&mut h), [], "another window has the focus");
    let _ = std::fs::remove_dir_all(&user);
}
