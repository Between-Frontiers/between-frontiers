//! A notice that waits for an answer until a date keeps its sheet out until the player looks at it,
//! then folds into its disc; the others are only their discs. Prints in
//! `target/screenshots/notice-stands/`.

mod common;

use bf_client::notices::{Deadline, Event, Goto, Kind, Nature, Reading, What};
use bf_client::screens::notices::{Notices, Source, dock, room};
use bf_client::treaty_view::EnemyOffer;
use bf_i18n::{I18n, Locale};
use egui::accesskit::Role;
use egui::{Rect, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable, by};
use laplace_schelling::calendar::Date;

/// The bars and the public queue of the lens of works at 1280 × 720.
const BAR: Rect = Rect::from_min_max(pos2(12.0, 12.0), pos2(806.0, 130.0));
const CLOCK: Rect = Rect::from_min_max(pos2(934.0, 12.0), pos2(1268.0, 68.0));
const QUEUE: Rect = Rect::from_min_max(pos2(964.0, 80.0), pos2(1268.0, 708.0));

struct Stage {
    notices: Notices,
    busy: bool,
    /// The public queue of the lens of works is out.
    queue: bool,
    went: Option<Goto>,
}

fn event(kind: Kind, nature: Nature, what: What, goto: Goto, left: Option<u32>) -> Event {
    Event {
        key: format!("{kind:?}"),
        group: format!("{kind:?}"),
        kind,
        nature,
        what,
        goto,
        since: Some(Date::new(1926, 3, 1)),
        deadline: left.map(|left| Deadline { left, total: 4 }),
        lasting: true,
    }
}

/// A surrender of one day, a demand of three weeks and an enemy that mobilized.
fn stage(busy: bool, queue: bool) -> Stage {
    let events = vec![
        event(
            Kind::RivalMobilized,
            Nature::Bad,
            What::RivalMobilized {
                rival: "ARG".into(),
                can: true,
            },
            Goto::Mobilize,
            None,
        ),
        event(
            Kind::Answer,
            Nature::Asks,
            What::Answer {
                rival: "ARG".into(),
                weeks: 3,
            },
            Goto::Entry("crisis:1".into()),
            Some(3),
        ),
        event(
            Kind::PeaceOffer,
            Nature::Asks,
            What::PeaceOffer {
                request: None,
                from: "PRY".into(),
                offer: EnemyOffer::Annexed,
                by: Date::new(1926, 3, 2),
                days: 1,
            },
            Goto::Entry("proposal:5".into()),
            Some(1),
        ),
    ];
    let mut notices = Notices::default();
    let reading = Reading {
        date: Date::new(1926, 3, 1),
        me: Some("BRA".into()),
        fiscal: None,
        events,
    };
    notices.reader.apply(reading, false);
    Stage {
        notices,
        busy,
        queue,
        went: None,
    }
}

fn harness(busy: bool, queue: bool) -> Harness<'static, Stage> {
    let texts = common::layout::root().join("assets/i18n");
    let i18n = I18n::load(&texts, Locale::PtBr).expect("the texts");
    let mut h = Harness::builder()
        .with_size(vec2(1280.0, 720.0))
        .build_ui_state(
            move |ui, s: &mut Stage| {
                bf_ui_kit::theme::install(ui.ctx());
                let src = Source {
                    i18n: &i18n,
                    world: None,
                    tree: None,
                };
                let screen = ui.ctx().content_rect();
                let dock = match s.queue {
                    false => Rect::from_min_size(pos2(850.0, 80.0), vec2(420.0, 40.0)),
                    true => dock(screen, Some(BAR), CLOCK, Some(QUEUE)),
                };
                (s.notices).keep_to(room(screen, dock, Some(BAR), s.queue.then_some(QUEUE)));
                if s.queue {
                    for r in [BAR, CLOCK, QUEUE] {
                        ui.painter().rect_filled(r, 0.0, egui::Color32::GRAY);
                    }
                }
                if let Some(to) = s.notices.show(ui, dock, &src, true, s.busy) {
                    s.went = Some(to);
                }
            },
            stage(busy, queue),
        );
    h.run_steps(6);
    h
}

fn has(h: &Harness<'_, Stage>, label: &str) -> bool {
    h.query_all(by().label(label)).next().is_some()
}

fn print(h: &mut Harness<'_, Stage>, name: &str) {
    if std::env::var_os("BF_PRINTS").is_none() {
        return;
    }
    let dir = common::layout::root().join("target/screenshots/notice-stands");
    std::fs::create_dir_all(&dir).expect("the folder");
    let image = h.render().expect("render");
    image.save(dir.join(format!("{name}.png"))).expect("save");
}

#[test]
fn what_is_due_stays_open_until_looked_at() {
    for busy in [false, true] {
        let mut h = harness(busy, false);
        // The soonest first, on its own, with the way to it.
        assert!(has(&h, "Ver a rendição"), "busy {busy}");
        assert!(!has(&h, "Ver a exigência"));
        print(&mut h, if busy { "surrender-busy" } else { "surrender" });
        h.get_by_label("Recolher ao ícone").click();
        h.run_steps(4);
        assert!(!has(&h, "Ver a rendição"));
        assert!(has(&h, "Ver a exigência"), "busy {busy}");
        h.get_by_label("Ver a exigência").click();
        h.run_steps(4);
        let s = h.state();
        assert_eq!(s.went, Some(Goto::Entry("crisis:1".into())));
        // Nothing stands any more, and the three still wait on their discs.
        assert!(!s.notices.stands());
        assert_eq!(s.notices.reader.notices().len(), 3);
        assert!(!has(&h, "Recolher ao ícone"));
        print(&mut h, if busy { "folded-busy" } else { "folded" });
    }
}

/// Beside the public queue the sheet leaves its title, its search and its filters in sight, and the
/// country's bar too.
#[test]
fn the_sheet_keeps_off_the_public_queue() {
    let mut h = harness(false, true);
    let mut seen = Rect::NOTHING;
    // Its disc has the sheet's title for a name: the sheet's is the one that is no button.
    let title = h.query_all(by().label("O Paraguai se rende"));
    for n in title.filter(|n| n.accesskit_node().role() != Role::Button) {
        seen = seen.union(n.rect());
    }
    assert!(seen.is_positive(), "the sheet has no title");
    for label in ["Ver a rendição", "Recolher ao ícone"] {
        seen = seen.union(h.get_by_label(label).rect());
    }
    for panel in [BAR, CLOCK, QUEUE] {
        assert!(
            !seen.expand(8.0).intersects(panel),
            "{seen:?} over {panel:?}"
        );
    }
    print(&mut h, "surrender-queue");
}
