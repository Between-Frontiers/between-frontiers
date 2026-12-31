//! `--resave IN OUT`: writes a campaign's save again as this build writes it, and says what it
//! costs. `IN` is only read, `OUT` must not exist.

use std::path::Path;
use std::time::Instant;

use bf_sim::data::GameData;
use bf_sim::game::Session;

pub fn main(from: &Path, to: &Path) -> Result<(), String> {
    let at = |p: &Path, e: &dyn std::fmt::Display| format!("{}: {e}", p.display());
    if to.exists() {
        return Err(at(to, &"already there"));
    }
    let rules = GameData::load(&crate::data_root::root())?.rules();
    let old = laplace_schelling::save::read_file(from).map_err(|e| at(from, &e))?;
    let info = bf_sim::save_format::inspect(&old).map_err(|e| at(from, &e))?;
    let ms = |t: Instant| t.elapsed().as_secs_f64() * 1000.0;

    let t = Instant::now();
    let session = Session::load(&old, 1, Some(rules.clone())).map_err(|e| at(from, &e))?;
    let old_read = ms(t);
    let t = Instant::now();
    let copy = session.copy("bf-bench --resave", "");
    let taken = ms(t);
    let t = Instant::now();
    let file = copy.save_file().map_err(|e| e.to_string())?;
    let new = file.encode().map_err(|e| e.to_string())?;
    let encoded = ms(t);

    let t = Instant::now();
    let back = Session::load(&new, 1, Some(rules)).map_err(|e| format!("the new save: {e}"))?;
    let new_read = ms(t);
    let same = back
        .save_file("bf-bench --resave", "")
        .and_then(|f| f.content());
    if same.map_err(|e| e.to_string())? != file.content().map_err(|e| e.to_string())? {
        return Err("the new save reads back another campaign: nothing written".into());
    }
    std::fs::write(to, &new).map_err(|e| at(to, &e))?;

    let world = (info.world_version).map_or("by names".to_owned(), |v| format!("version {v}"));
    println!("written by {}, world {world}", info.game_version);
    println!(
        "date {}, hash {}",
        session.clock().date,
        session.state_hash()
    );
    let adapted = session.adapted();
    for field in &adapted.added {
        println!("new since: {field}");
    }
    for field in &adapted.retired {
        println!("gone since: {field}");
    }
    let mb = |b: &[u8]| b.len() as f64 / 1e6;
    println!("before: {:.1} MB, read in {old_read:.0} ms", mb(&old));
    println!(
        "now: {:.1} MB, read in {new_read:.0} ms; the simulation waits {taken:.0} ms, another \
         thread writes for {encoded:.0} ms",
        mb(&new)
    );
    Ok(())
}
