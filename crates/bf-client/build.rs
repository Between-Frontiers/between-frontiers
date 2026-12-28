//! The commit the game is built from, for the version written in every save (`BF_COMMIT`), and the
//! effects of the laws that no rule of the simulation reads yet (`laws_view::unread`).

use std::fs;
use std::path::Path;

fn git(args: &[&str]) -> Option<String> {
    let o = std::process::Command::new("git").args(args).output().ok()?;
    let out = String::from_utf8(o.stdout).ok()?.trim().to_owned();
    (o.status.success() && !out.is_empty()).then_some(out)
}

fn main() {
    let commit = git(&["rev-parse", "--short=9", "HEAD"]);
    if commit.is_some() {
        watch_head();
    }
    let commit = commit.unwrap_or_else(|| "unknown".to_owned());
    println!("cargo:rustc-env=BF_COMMIT={commit}");
    unread_effects();
}

/// Writes the effects a law may declare whose key no code of `bf-sim` names outside the catalogue
/// that declares them: a rule reaches an effect by its key. The mark on the laws screen is read
/// from here, so it goes by itself the day a rule reads the effect.
fn unread_effects() {
    let sim = Path::new(env!("CARGO_MANIFEST_DIR")).join("../bf-sim/src");
    println!("cargo:rerun-if-changed={}", sim.display());
    let catalogue = sim.join("politics.rs");
    let text = fs::read_to_string(&catalogue).expect("the catalogue of the effects");
    let table = text
        .split_once("pub const EFFECTS")
        .and_then(|(_, rest)| rest.split_once("\n];"))
        .expect("the table of the effects")
        .0;
    let keys: Vec<&str> = table
        .split("effect(")
        .skip(1)
        .filter_map(|call| call.split('"').nth(1))
        .collect();
    assert!(!keys.is_empty(), "no effect in {}", catalogue.display());
    let mut code = String::new();
    read_code(&sim, &catalogue, &mut code);
    let unread: Vec<&str> = keys
        .into_iter()
        .filter(|key| !code.contains(&format!("\"{key}\"")))
        .collect();
    let out = Path::new(&std::env::var("OUT_DIR").expect("OUT_DIR")).join("unread_effects.rs");
    fs::write(out, format!("&{unread:?}")).expect("the list of the effects");
}

/// The code under `dir`, but for `skip`, the comments and the unit tests at the end of a file.
fn read_code(dir: &Path, skip: &Path, code: &mut String) {
    for entry in fs::read_dir(dir).expect("the simulation's source") {
        let path = entry.expect("a file").path();
        if path.is_dir() {
            read_code(&path, skip, code);
        } else if path != skip && path.extension().is_some_and(|e| e == "rs") {
            let text = fs::read_to_string(&path).expect("a source file");
            let rules = text.split("#[cfg(test)]\nmod ").next().unwrap_or_default();
            for line in rules.lines().filter(|l| !l.trim_start().starts_with("//")) {
                code.push_str(line);
                code.push('\n');
            }
        }
    }
}

/// Runs this script again when the commit changes, and not at every file touched in the package,
/// which is what cargo does when a script declares nothing. The commit is all it reads.
fn watch_head() {
    let path = |name: &str| git(&["rev-parse", "--git-path", name]);
    let watch = |p: String| println!("cargo:rerun-if-changed={p}");
    // Its own in each worktree; a checkout writes it.
    path("HEAD").into_iter().for_each(watch);
    // So is its log, which every commit, merge, reset and checkout of this worktree adds to. Not
    // `packed-refs`: it belongs to all the worktrees, and a branch deleted in any of them would
    // build the client again in every other.
    if let Some(log) = path("logs/HEAD").filter(|p| Path::new(p).exists()) {
        watch(log);
    } else if let Some(branch) = git(&["symbolic-ref", "-q", "HEAD"]) {
        // A repository that keeps no log: the file of the branch, which a commit writes. Where it
        // is missing, the branch being packed, cargo runs this at every build, and is never wrong.
        path(&branch).into_iter().for_each(watch);
    }
}
