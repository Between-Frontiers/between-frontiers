//! What a save costs in 1925, 1975 and 2025: its size, how long the simulation waits for it, how
//! long the thread of the saves writes it, how long it reads, and the wait against the time a
//! month of simulation takes. Long (a century of simulation): run with
//! `cargo test -p bf-client --release --test save_cost -- --ignored --nocapture`.

use std::path::PathBuf;
use std::time::Instant;

use laplace_schelling::calendar::Date;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
#[ignore = "simulates a century; run with --ignored"]
fn save_cost_by_decade() {
    let data = bf_sim::data::GameData::load(&root()).expect("game data");
    let threads = 2;
    let mut session = bf_sim::game::Session::new(
        data.new_world(),
        1925,
        Date::new(1925, 1, 1),
        threads,
        Some(data.rules()),
    );
    session.submit(bf_sim::game::GameCommand::ChoosePlayer { tag: "BRA".into() });
    let dir = std::env::temp_dir().join(format!("bf-save-cost-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    println!(
        "| year | MB | wait ms | write ms | load ms | month ms | wait / month | interface ms |"
    );
    println!("|---|---|---|---|---|---|---|---|");
    // `BF_SAVE_COST_UNTIL=1925` stops early, to try the measure.
    let until: i32 = std::env::var("BF_SAVE_COST_UNTIL")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(2025);
    for year in [1925, 1975, 2025].into_iter().filter(|y| *y <= until) {
        // Up to three months before the point, then time three months.
        let before = Date::new(year, 1, 1);
        let mut d = Date::new(year - 1, 10, 1);
        if year == 1925 {
            d = Date::new(1925, 1, 1);
        }
        while session.clock().date < d {
            session.sim.step();
        }
        let start = Instant::now();
        let target = if year == 1925 {
            Date::new(1925, 4, 1)
        } else {
            before
        };
        while session.clock().date < target {
            session.sim.step();
        }
        let month_ms = start.elapsed().as_secs_f64() * 1000.0 / 3.0;
        // As the client does: the simulation copies the campaign, and another thread hashes,
        // writes and compresses it, then renames a temporary file.
        let path = dir.join(format!("world-{year}.lss"));
        let mut wait_ms = f64::MAX;
        let mut write_ms = f64::MAX;
        let mut bytes_len = 0;
        for _ in 0..3 {
            let t = Instant::now();
            let copy = session.copy("bench", "cost");
            wait_ms = wait_ms.min(t.elapsed().as_secs_f64() * 1000.0);
            let t = Instant::now();
            let bytes = copy.save_file().unwrap().encode().unwrap();
            let tmp = path.with_extension("tmp");
            std::fs::write(&tmp, &bytes).unwrap();
            std::fs::rename(&tmp, &path).unwrap();
            write_ms = write_ms.min(t.elapsed().as_secs_f64() * 1000.0);
            bytes_len = bytes.len();
        }
        let mut load_ms = f64::MAX;
        for _ in 0..3 {
            // Made before: the client has the rules ready, and they take seconds.
            let rules = data.rules();
            let t = Instant::now();
            let bytes = std::fs::read(&path).unwrap();
            let loaded = bf_sim::game::Session::load(&bytes, threads, Some(rules)).unwrap();
            load_ms = load_ms.min(t.elapsed().as_secs_f64() * 1000.0);
            assert_eq!(loaded.clock().date, session.clock().date);
        }
        // What the interface's thread does once the simulation has written a point: record it,
        // rotate, measure the folder.
        let mut campaign = bf_client::saves::create(
            &dir.join("saves"),
            &format!("Custo {year}"),
            1,
            Date::new(1925, 1, 1),
        )
        .unwrap();
        campaign.meta.player = Some("BRA".into());
        let mut ui_ms = 0.0f64;
        for n in 0..8 {
            let id = format!("p{year}{n}");
            let target = bf_client::points::save_path(&campaign, &id);
            std::fs::create_dir_all(target.parent().unwrap()).unwrap();
            std::fs::copy(&path, &target).unwrap();
            let t = Instant::now();
            bf_client::points::record(
                &campaign,
                bf_client::points::Point {
                    id,
                    kind: bf_client::points::Kind::Auto,
                    name: None,
                    date: session.clock().date,
                    written: n,
                    bytes: 0,
                },
            )
            .unwrap();
            bf_client::points::prune(
                &campaign,
                bf_client::points::Limits {
                    keep_auto: 5,
                    cap: 30,
                },
            );
            let _ = bf_client::points::folder_bytes(&campaign.dir);
            ui_ms = ui_ms.max(t.elapsed().as_secs_f64() * 1000.0);
        }
        println!(
            "| {year} | {:.1} | {:.0} | {:.0} | {:.0} | {:.0} | {:.1} % | {:.1} |",
            bytes_len as f64 / 1e6,
            wait_ms,
            write_ms,
            load_ms,
            month_ms,
            wait_ms / month_ms * 100.0,
            ui_ms
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}
