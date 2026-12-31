//! Prints of the tip of the GDP as a campaign goes on: the first day, the months, a year and the
//! closed years; and, printed, the GDP at a month's pace against twelve months' sum.
//! `cargo test -p bf-client --release --test shots_gdp_tip -- --ignored --nocapture`; images in
//! `target/screenshots/gdp-tip/`.

#[path = "common/shots.rs"]
mod shots;

use egui_kittest::kittest::Queryable;
use laplace_schelling::calendar::Date;
use shots::*;

fn settle(h: &mut egui_kittest::Harness<'_, bf_client::App>) {
    for _ in 0..40 {
        std::thread::sleep(std::time::Duration::from_millis(25));
        h.run_steps(1);
    }
}

#[test]
#[ignore = "needs a GPU (or software Vulkan) and the generated map; run with --ignored"]
fn the_gdp_from_the_first_day() {
    // SAFETY: the only test of this binary, before any thread of its own.
    unsafe { std::env::set_var("BF_PROFILE", "play") };
    let user = std::env::temp_dir().join(format!("bf-shots-gdp-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    let data = bf_sim::data::GameData::load(&root()).expect("game data");
    let start = Date::new(1925, 1, 1);
    for tag in ["BRA", "GBR"] {
        let mut s =
            bf_sim::game::Session::new(data.new_world(), 1925, start, 2, Some(data.rules()));
        s.submit(bf_sim::game::GameCommand::ChoosePlayer { tag: tag.into() });
        let mut paces: Vec<f64> = Vec::new();
        for until in [
            Date::new(1925, 1, 2),
            Date::new(1925, 8, 10),
            Date::new(1926, 5, 10),
            Date::new(1929, 2, 10),
        ] {
            while s.clock().date < until {
                s.sim.step();
                let w = s.world();
                let ci = (w.countries.iter())
                    .position(|(_, c)| c.tag == tag)
                    .expect("the country");
                if s.clock().date.day == 2
                    && let Some(x) = w.slump.countries.get(ci).and_then(|c| c.output.last())
                {
                    paces.push(x.to_f64_lossy() * 52.0);
                }
            }
            for (size, wide) in [
                (egui::vec2(1280.0, 720.0), 1280),
                (egui::vec2(1920.0, 1080.0), 1920),
            ] {
                let label = format!("{tag}-{}-{:02}-{wide}", until.year, until.month);
                let home = user.join(&label);
                let save = write_campaign(&home, &s, "PIB", tag);
                let mut h = harness(home, "pt-BR", size);
                open(&mut h, save);
                settle(&mut h);
                let at = h
                    .query_all(egui_kittest::kittest::by().label_contains("PIB: "))
                    .next()
                    .expect("the block of the GDP")
                    .rect()
                    .center();
                h.event(egui::Event::PointerMoved(at));
                settle(&mut h);
                shot(&mut h, "gdp-tip", &label);
            }
        }
        // What a step moves, on the mean: the month's pace and the mean of twelve of them.
        let moves = |v: &[f64]| {
            let steps = v.windows(2).map(|w| (w[1] / w[0] - 1.0).abs() * 100.0);
            steps.sum::<f64>() / (v.len() - 1) as f64
        };
        let year: Vec<f64> = (paces.windows(12))
            .map(|w| w.iter().sum::<f64>() / 12.0)
            .collect();
        println!(
            "RITMO {tag}: {} meses, passo médio do mês {:.2} %, de 12 meses {:.2} %",
            paces.len(),
            moves(&paces),
            moves(&year)
        );
        let bi: Vec<String> = paces.iter().map(|v| format!("{:.2}", v / 1e9)).collect();
        println!("SERIE {tag}: {}", bi.join(" "));
    }
    let _ = std::fs::remove_dir_all(&user);
}
