//! Prints of the economic crisis: the side panel, its page in the journal and the gold standard's
//! decision, in the five moments it is judged by. The crisis is written by hand in the save, each
//! one as the rule of `bf_sim::slump` would leave it: the signs come from the months written.
//! `cargo test -p bf-client --release --test shots_economic_crisis -- --ignored`; images in
//! `target/screenshots/economic-crisis/`.

#[path = "common/rules_env.rs"]
mod rules_env;
#[path = "common/shots.rs"]
mod shots;

use bf_sim::econ::gold::Regime;
use bf_sim::game::Session;
use bf_sim::polity::{Enactor, LawChangeRecord};
use bf_sim::slump::{OUTPUT_FALL, OpenSlump, PROFIT_FALL, PROFIT_MONTHS, Slump};
use laplace_schelling::Fixed;
use laplace_schelling::calendar::Date;
use shots::*;

const THEME: &str = "economic-crisis";
const RULES: &str =
    "payments_settle,gold_standard,confidence,banking_law,economic_crisis,crisis_works";

type Shown = egui_kittest::Harness<'static, bf_client::App>;

fn settle(h: &mut Shown) {
    for _ in 0..40 {
        std::thread::sleep(std::time::Duration::from_millis(25));
        h.run_steps(1);
    }
}

/// A moment of the crisis of the United States, in 1926.
struct Moment {
    name: &'static str,
    since: Date,
    opened_by: [bool; 3],
    /// The output of the fifteen months before, against the usual week of the country.
    months: [i64; 15],
    run: bool,
    /// The profit under its trend, per mille, and for how many months.
    fall: i32,
    weak: u8,
    /// Percent, when it opened and now.
    jobless: [i64; 2],
    calm: u8,
    insured: bool,
    floats: bool,
}

const FOURTH: Moment = Moment {
    name: "2-fourth-month",
    since: Date {
        year: 1926,
        month: 3,
        day: 1,
    },
    opened_by: [true, false, false],
    months: [
        100, 101, 100, 101, 100, 100, 99, 100, 99, 96, 95, 93, 91, 90, 90,
    ],
    run: true,
    fall: 310,
    weak: 4,
    jobless: [8, 14],
    calm: 0,
    insured: true,
    floats: false,
};

fn moments() -> [Moment; 4] {
    [
        Moment {
            name: "1-month-zero",
            since: Date::new(1926, 6, 1),
            months: [
                100, 101, 100, 101, 100, 100, 101, 100, 101, 100, 100, 99, 96, 93, 93,
            ],
            opened_by: [true, true, false],
            fall: 240,
            weak: 2,
            jobless: [8, 8],
            insured: false,
            ..FOURTH
        },
        FOURTH,
        Moment {
            name: "3-seven-calm",
            since: Date::new(1925, 9, 1),
            months: [96, 95, 94, 90, 88, 87, 88, 90, 91, 92, 93, 94, 95, 95, 96],
            run: false,
            fall: -40,
            weak: 0,
            jobless: [9, 7],
            calm: 7,
            ..FOURTH
        },
        Moment {
            name: "5-off-gold",
            floats: true,
            insured: false,
            ..FOURTH
        },
    ]
}

fn write(s: &mut Session, m: &Moment, rules: &bf_sim::game::Rules) {
    let w = s.sim.world_mut();
    let usa = (w.countries.iter().position(|(_, c)| c.tag == "USA")).expect("USA");
    let p = rules.politics.as_deref().expect("politics");
    let law = p.law("deposit_insurance").expect("the banking law");
    let group = usize::from(p.laws[law].group);
    if m.insured {
        let from = w.politics.laws[usa][group].expect("a law in force");
        w.politics.laws[usa][group] = Some(law as u16);
        w.politics.changes.push(LawChangeRecord {
            date: Date::new(1926, 5, 3),
            country: usa as u16,
            from,
            to: law as u16,
            by: Enactor::Command,
        });
    }
    let gold = &mut w.gold.countries[usa];
    if m.floats {
        gold.regime = Regime::Float;
    } else if m.weak >= PROFIT_MONTHS {
        // Under the legal cover, and the rate that asks for.
        let defense = Fixed::from_ratio(3, 2);
        (gold.cover, gold.weeks_short) = (Fixed::from_ratio(34, 100), 6);
        gold.defense = defense;
        w.econ.markets[usa].money.policy_rate += defense;
    }
    w.confidence.markets[usa].run = m.run;
    let old = &w.slump.countries[usa];
    let week = *old.output.last().expect("months read");
    let output: Vec<Fixed> = m.months.iter().map(|x| week.mul_ratio(*x, 100)).collect();
    let sum = |v: &[i64]| v.iter().sum::<i64>();
    let (before, now) = (sum(&m.months[..3]), sum(&m.months[12..]));
    let drop = ((before - now) * 1000 / before) as i32;
    w.slump.countries[usa] = Slump {
        output,
        drop,
        fall: m.fall,
        weak: m.weak,
        jobless: Fixed::from_ratio(m.jobless[1], 100),
        lit: [
            drop >= OUTPUT_FALL,
            m.run,
            m.weak >= PROFIT_MONTHS && m.fall >= PROFIT_FALL,
        ],
        open: Some(OpenSlump {
            since: m.since,
            opened_by: m.opened_by,
            jobless: Fixed::from_ratio(m.jobless[0], 100),
            calm: m.calm,
        }),
        ..old.clone()
    };
}

const SIZES: [(&str, [f32; 2], &str); 2] = [
    ("pt-BR", [1600.0, 900.0], "pt"),
    ("en", [1280.0, 720.0], "en-1280"),
];

/// The five moments, in Portuguese at 1600 × 900 and in English at 1280 × 720.
#[test]
#[ignore = "needs a GPU (or software Vulkan) and the generated map; run with --ignored"]
fn the_five_moments() {
    let env = rules_env::rules_env();
    let user = std::env::temp_dir().join(format!("bf-shots-slump-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    env.set(RULES);
    let mut data = bf_sim::data::GameData::load(&root()).expect("game data");
    data.switches = data.switches.with(RULES).expect("switches");
    let rules = data.rules();
    // Fifteen readings of the output, and more.
    let eve = Date::new(1926, 5, 31);
    let mut s = session("USA", eve, data.switches);
    let before = s.save("test", "eve").expect("saves");
    s.sim.step();
    assert_eq!(s.clock().date, Date::new(1926, 6, 1));
    let day = s.save("test", "day").expect("saves");
    let again = |bytes: &[u8]| {
        Session::load(bytes, 2, Some(data.rules())).unwrap_or_else(|_| panic!("loads"))
    };
    for m in moments() {
        let mut s = again(&day);
        write(&mut s, &m, &rules);
        for (locale, size, tag) in SIZES {
            let title = [("pt", "Crise econômica"), ("en-1280", "Economic crisis")];
            let title = title.iter().find(|t| t.0 == tag).unwrap().1;
            let home = user.join(format!("{}-{tag}", m.name));
            let save = write_campaign(&home, &s, "Crise", "USA");
            let mut h = harness(home, locale, size.into());
            open(&mut h, save);
            settle(&mut h);
            shot(&mut h, THEME, &format!("{}-a-panel-{tag}", m.name));
            assert!(click_containing(&mut h, title), "the notice opens the page");
            settle(&mut h);
            shot(&mut h, THEME, &format!("{}-b-page-{tag}", m.name));
            for n in ['c', 'd'] {
                h.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::PageDown);
                settle(&mut h);
                shot(&mut h, THEME, &format!("{}-{n}-page-{tag}", m.name));
            }
            if m.name != FOURTH.name {
                continue;
            }
            let rate = ["Baixar os juros", "Lower interest rates"][usize::from(tag != "pt")];
            assert!(click_containing(&mut h, rate), "the row opens");
            settle(&mut h);
            shot(&mut h, THEME, &format!("{}-e-answer-{tag}", m.name));
            let gold = ["Decidir: Sair", "Decide: Leave"][usize::from(tag != "pt")];
            assert!(click_containing(&mut h, gold), "the decision");
            settle(&mut h);
            shot(&mut h, THEME, &format!("{}-f-gold-{tag}", m.name));
            // Back to the page, and the orders against it, with works asked for.
            h.key_press(egui::Key::Escape);
            settle(&mut h);
            let works = ["Decidir: Fazer", "Decide: Build"][usize::from(tag != "pt")];
            assert!(click_containing(&mut h, works), "the orders");
            settle(&mut h);
            shot(&mut h, THEME, &format!("{}-g-orders-{tag}", m.name));
            let half = ["0,5", "0.5"][usize::from(tag != "pt")];
            assert!(click_containing(&mut h, half), "half a percent of GDP");
            settle(&mut h);
            shot(&mut h, THEME, &format!("{}-h-ordered-{tag}", m.name));
        }
    }

    // The month it closes: eleven quiet months on the eve, and the simulation runs to the 1st.
    let mut s = again(&before);
    let last = Moment {
        since: Date::new(1925, 5, 1),
        months: [100; 15],
        run: false,
        fall: 0,
        weak: 0,
        jobless: [9, 6],
        calm: 11,
        ..FOURTH
    };
    write(&mut s, &last, &rules);
    for (locale, size, tag) in SIZES {
        let home = user.join(format!("closing-{tag}"));
        let save = write_campaign(&home, &s, "Crise", "USA");
        let mut h = harness(home, locale, size.into());
        open(&mut h, save);
        settle(&mut h);
        shot(&mut h, THEME, &format!("4-closing-a-eve-{tag}"));
        let over = ["Crise encerrada", "Crisis over"][usize::from(tag != "pt")];
        let said = |h: &Shown| {
            use egui_kittest::kittest::{Queryable, by};
            h.query_all(by().label_contains(over)).next().is_some()
        };
        h.key_press(egui::Key::Space);
        let mut found = false;
        for _ in 0..600 {
            std::thread::sleep(std::time::Duration::from_millis(10));
            h.run_steps(1);
            found = said(&h);
            if found {
                break;
            }
        }
        h.key_press(egui::Key::Space);
        settle(&mut h);
        shot(&mut h, THEME, &format!("4-closing-b-over-{tag}"));
        assert!(found, "the crisis closes on the 1st");
    }
    let _ = std::fs::remove_dir_all(&user);
}
