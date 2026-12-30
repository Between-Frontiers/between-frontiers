//! The literacy campaign in the Agendas: where it is offered in 1925, its two steps, the line it
//! leaves in the budget, and the notice of one that ran its years. The page fits from 960 × 540 to
//! 1920 × 1080 in both languages.

mod common;
#[path = "common/rules_env.rs"]
mod rules_env;
use common::layout::*;

use bf_client::app::Transition;
use bf_client::campaign_view::{self, CampaignTrack};
use bf_client::saves;
use bf_sim::demography::education::CAMPAIGN_STARTS;
use bf_sim::game::{GameCommand, Session};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use laplace_schelling::calendar::Date;

const START: Date = Date::new(1925, 1, 1);

/// `tag`, played with the rules the game opens with, on 20 February 1925: the
/// schools are first counted on the 15th of that month.
fn played(tag: &str) -> (bf_sim::data::GameData, Session) {
    let data_dir = root().join("data");
    let names = bf_sim::data::GameData::profile(&data_dir, "play").expect("the play profile");
    let data = bf_sim::data::GameData::load_with(&root(), &names).expect("game data");
    let mut s = Session::new(data.new_world(), 7, START, 2, Some(data.rules()));
    s.submit(GameCommand::ChoosePlayer { tag: tag.into() });
    while s.clock().date < Date::new(1925, 2, 20) {
        s.sim.step();
    }
    (data, s)
}

/// What the client gives the reader: the schooling rules and the base price of schooling.
macro_rules! rules_of {
    ($data:expr) => {{
        let r = $data.rules();
        let price = (r.catalogue.goods.iter())
            .find(|g| g.key == "schooling")
            .map_or(0.0, |g| g.base_price.to_f64_lossy());
        (r.education.clone().expect("the schooling rules"), price)
    }};
}

/// The countries of 1925 on each side of the share from which a campaign is offered: `--nocapture`
/// prints them all. The two ends of the list are what is asserted.
#[test]
fn the_offer_of_1925_goes_to_the_countries_that_cannot_read() {
    let _env = rules_env::rules_env();
    let (data, s) = played("BRA");
    let (rules, price) = rules_of!(data);
    let w = s.world();
    let mut all: Vec<(f64, String, bool)> = (w.countries.iter().enumerate())
        .filter_map(|(ci, (_, c))| {
            let v = campaign_view::read(w, &rules, price, ci).filter(|v| v.all().all > 0)?;
            if v.colonies.all > 0 {
                let [home, colonies] = [v.home, v.colonies].map(|a| a.cannot_read() * 100.0);
                println!("COLONIAS {} home {home:.1} colonies {colonies:.1}", c.tag);
                assert_eq!(
                    v.home.illiterate + v.colonies.illiterate,
                    v.all().illiterate
                );
            }
            Some((v.cannot_read(), c.tag.clone(), v.listed()))
        })
        .collect();
    all.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (share, tag, listed) in &all {
        println!("OFERTA {tag} {:.1} {listed}", share * 100.0);
    }
    let listed = |tag: &str| all.iter().find(|x| x.1 == tag).expect("the country").2;
    for tag in ["BRA", "MEX"] {
        assert!(listed(tag), "{tag} is not offered a campaign");
    }
    for tag in ["GER", "SWE"] {
        assert!(!listed(tag), "{tag} is offered a campaign");
    }
}

/// A campaign that ran its years is told in the January it ends, with the literacy it began with;
/// one the player stopped, in January or before, is not.
#[test]
fn only_a_campaign_that_ran_its_years_is_told() {
    let _env = rules_env::rules_env();
    let (data, mut s) = played("BRA");
    let (rules, price) = rules_of!(data);
    let ci = (s.world().countries.iter())
        .position(|(_, c)| c.tag == "BRA")
        .expect("Brazil");
    let at = |s: &mut Session, mark: u8, taught: i64, day: Date, last: &CampaignTrack| {
        let w = s.sim.world_mut();
        w.education.campaigns[ci] = mark;
        for (r, e) in w.econ.regions.iter().zip(&mut w.education.regions) {
            if usize::from(r.market) == ci {
                e.campaign = taught;
            }
        }
        CampaignTrack::read(s.world(), Some("BRA"), day, Some((&rules, price)), last)
    };
    let new = CampaignTrack::default();
    let december = at(&mut s, 1, 50, Date::new(1929, 12, 20), &new);
    assert!(december.ended.is_none());
    // The first day of January may be read before the school year of the month.
    let first = at(&mut s, 1, 50, Date::new(1930, 1, 1), &december);
    assert!(first.ended.is_none());
    let over = at(&mut s, 0, 40, Date::new(1930, 1, 3), &first);
    let told = over.ended.clone().expect("the campaign ran its years");
    assert_eq!((told.month, told.since), ((1930, 1), 1925));
    assert!(told.taught > 0 && told.now > 0.0);
    // It stays the month, and goes.
    let later = at(&mut s, 0, 40, Date::new(1930, 1, 20), &over);
    assert_eq!(later.ended, over.ended);
    let gone = at(&mut s, 0, 40, Date::new(1930, 2, 1), &later);
    assert!(gone.ended.is_none());
    // Stopped in the last year, in January after its school year, and before the year's end.
    let two = at(&mut s, 2, 50, Date::new(1928, 12, 20), &new);
    let one = at(&mut s, 1, 50, Date::new(1929, 1, 2), &two);
    let stopped = at(&mut s, 0, 50, Date::new(1929, 1, 9), &one);
    assert!(stopped.ended.is_none());
    let one = at(&mut s, 1, 50, Date::new(1929, 11, 2), &two);
    let stopped = at(&mut s, 0, 50, Date::new(1929, 11, 9), &one);
    assert!(stopped.ended.is_none());
    // Another country played in the same session starts without news.
    let day = Date::new(1930, 1, 3);
    let other = CampaignTrack::read(s.world(), Some("MEX"), day, Some((&rules, price)), &first);
    assert!(other.ended.is_none());
    // Just ordered, the mark becomes the rule's years.
    let asked = at(&mut s, CAMPAIGN_STARTS, 0, Date::new(1925, 6, 1), &new);
    let v = asked.view.expect("the campaign");
    assert!(v.running() && !v.taught() && v.year() == 1);
}

type Shown = Harness<'static, bf_client::App>;

fn open(s: &Session, locale: &str, user: &std::path::Path) -> Shown {
    let mut save = saves::create(&user.join("saves"), "Leitura", 7, START).unwrap();
    save.meta.player = Some("BRA".into());
    save.meta.date = s.clock().date;
    let world = s.save("test", "leitura").unwrap();
    std::fs::write(save.dir.join(saves::WORLD_FILE), world).unwrap();
    saves::write(&save).unwrap();
    let mut h = app(user.to_path_buf(), locale, egui::vec2(1280.0, 720.0));
    h.run_steps(4);
    let ctx = h.ctx.clone();
    h.state_mut().apply(Transition::Game(save), &ctx);
    h.run_steps(4);
    settle(&mut h);
    h
}

fn sizes(h: &mut Shown, case: &str, failures: &mut Vec<String>) {
    for (w, hh) in [(960.0, 540.0), (1280.0, 720.0), (1920.0, 1080.0)] {
        h.set_size(egui::vec2(w, hh));
        h.run_steps(8);
        let case = format!("{case} {w}×{hh}");
        failures.extend(check(h, &case));
        failures.extend(no_overlapping_text(h, &case));
    }
    h.set_size(egui::vec2(1280.0, 720.0));
    h.run_steps(8);
}

/// The first with this label: a row of the list may have its name on the page beside it too.
fn first<'a>(h: &'a Shown, label: &'a str) -> egui_kittest::Node<'a> {
    let found = h.query_all_by_label(label).next();
    found.unwrap_or_else(|| panic!("{label:?} is not on the screen"))
}

fn shows(h: &Shown, part: &str) -> bool {
    nodes(h).iter().any(|n| n.label.contains(part))
}

#[test]
fn it_is_decided_in_two_steps_and_the_budget_leads_to_it() {
    let env = rules_env::rules_env();
    let names = bf_sim::data::GameData::profile(&root().join("data"), "play").expect("play");
    env.set(&names);
    let (_, mut s) = played("BRA");
    let mut failures = Vec::new();
    for (locale, title, start, yes, sent, stop, year, taught, budget, link) in [
        (
            "pt-BR",
            "Campanha de alfabetização de adultos",
            "Começar campanha…",
            "Começar",
            "Ordem dada: a campanha começa",
            "Encerrar campanha…",
            "Ano 1 de 5",
            "Ainda sem ano letivo",
            "Campanha de alfabetização: ",
            "Abrir nas Agendas",
        ),
        (
            "en",
            "Adult literacy campaign",
            "Start a campaign…",
            "Start",
            "Order given: the campaign starts",
            "Stop the campaign…",
            "Year 1 of 5",
            "No school year yet",
            "Literacy campaign: ",
            "Open in the Agendas",
        ),
    ] {
        let user =
            std::env::temp_dir().join(format!("bf-literacy-{locale}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&user);
        let mut h = open(&s, locale, &user);
        h.key_press(egui::Key::B);
        h.run_steps(8);
        if shows(&h, budget) {
            failures.push(format!(
                "{locale}: the budget shows a campaign nobody began"
            ));
        }
        h.key_press(egui::Key::Escape);
        h.run_steps(8);
        h.key_press(egui::Key::J);
        h.run_steps(8);
        settle(&mut h);
        first(&h, title).scroll_to_me();
        h.run_steps(8);
        first(&h, title).click();
        h.run_steps(8);
        sizes(&mut h, &format!("{locale} offer"), &mut failures);
        first(&h, start).click();
        h.run_steps(8);
        sizes(&mut h, &format!("{locale} confirmation"), &mut failures);
        first(&h, yes).click();
        h.run_steps(8);
        if !shows(&h, sent) {
            failures.push(format!(
                "{locale}: paused, the page does not say the order was given"
            ));
        }
        drop(h);
        let _ = std::fs::remove_dir_all(&user);

        // The same campaign under way: in the budget, and from there its entry.
        let w = s.sim.world_mut();
        let ci = (w.countries.iter())
            .position(|(_, c)| c.tag == "BRA")
            .expect("Brazil");
        w.education.campaigns[ci] = 5;
        let mut h = open(&s, locale, &user);
        h.key_press(egui::Key::B);
        h.run_steps(8);
        settle(&mut h);
        if !shows(&h, budget) {
            failures.push(format!("{locale}: the budget does not show the campaign"));
        }
        first(&h, link).scroll_to_me();
        h.run_steps(8);
        first(&h, link).click();
        h.run_steps(8);
        settle(&mut h);
        for part in [stop, year, taught] {
            if !shows(&h, part) {
                failures.push(format!(
                    "{locale}: the entry under way does not show {part:?}"
                ));
            }
        }
        sizes(&mut h, &format!("{locale} under way"), &mut failures);
        drop(h);
        let _ = std::fs::remove_dir_all(&user);
        s.sim.world_mut().education.campaigns[ci] = 0;
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
