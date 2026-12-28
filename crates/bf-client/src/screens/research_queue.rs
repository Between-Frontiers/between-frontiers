//! The way to the technology the player set as the goal: what is still missing, in the order the
//! simulation researches it (`TechTree::way_to`), as a strip above the tree. What only a nuclear
//! programme opens is no work for the laboratories: it is said apart, out of the queue.

use bf_i18n::{Arg, I18n};
use bf_sim::research::{Stage, TechTree};
use bf_ui_kit::{Button, ButtonSize};
use egui::Ui;

use super::research::closed_by_programme;
use crate::keys;
use crate::sim::ResearchView;

/// What is still to research for the goal.
#[derive(Clone, Debug, PartialEq)]
pub struct Queue {
    pub goal: usize,
    /// In the order they are researched, the goal last; without the blocked ones.
    pub steps: Vec<usize>,
    /// Only with a nuclear programme, which the country does not have.
    pub blocked: Vec<usize>,
}

impl Queue {
    /// `None` without a goal, or once it is understood.
    pub fn read(tree: &TechTree, view: &ResearchView) -> Option<Self> {
        let goal = usize::from(view.focus?);
        if *view.stages.get(goal)? != Stage::Unknown {
            return None;
        }
        let (blocked, steps) = tree
            .way_to(&view.stages, goal)
            .into_iter()
            .partition(|&t| closed_by_programme(tree, view, t));
        Some(Self {
            goal,
            steps,
            blocked,
        })
    }

    pub fn holds(&self, t: usize) -> bool {
        self.steps.contains(&t) || self.blocked.contains(&t)
    }

    /// Its place in the queue, from 1.
    pub fn place(&self, t: usize) -> Option<usize> {
        self.steps.iter().position(|&x| x == t).map(|i| i + 1)
    }
}

/// The strip, in one line: the steps that fit, how many are left out, and the goal. The
/// technology clicked, to be brought to the middle of the tree.
pub fn show(
    ui: &mut Ui,
    i18n: &I18n,
    tree: &TechTree,
    view: &ResearchView,
    q: &Queue,
) -> Option<usize> {
    let mut picked = None;
    let name = |t: usize| i18n.tr(&format!("tech-{}", tree.techs[t].key));
    ui.horizontal(|ui| {
        let cost: u32 = q.steps.iter().map(|&t| tree.techs[t].cost).sum();
        bf_ui_kit::small(
            ui,
            &i18n.tr_args(
                "research-queue",
                &[
                    ("goal", Arg::String(name(q.goal))),
                    ("n", Arg::Num(q.steps.len() as f64)),
                    ("cost", Arg::String(i18n.int(i64::from(cost)))),
                ],
            ),
        );
        // What waits for something else than research, before the steps: the player has to act.
        if !q.blocked.is_empty() {
            let list: Vec<String> = q.blocked.iter().map(|&t| name(t)).collect();
            let only = i18n.tr("research-programme-only-short");
            let badge = bf_ui_kit::badge(ui, &only, bf_ui_kit::Tone::Danger);
            badge.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &only));
            badge.on_hover_text(i18n.tr_args(
                "research-queue-blocked",
                &[("list", Arg::String(list.join(", ")))],
            ));
        }
        for (i, &t) in q.steps.iter().enumerate() {
            let left = q.steps.len() - i;
            let label = if i == 0 {
                let done = f64::from(view.progress[t].clamp(0.0, 1.0)) * 100.0;
                format!("1 · {} · {}", name(t), super::budget::pct(i18n, done, 0))
            } else {
                format!("{} · {}", i + 1, name(t))
            };
            let more = i18n.tr_args("research-queue-more", &[("n", Arg::Num(left as f64))]);
            let room = ui.available_width();
            let after = if left > 1 { chip_width(ui, &more) } else { 0.0 };
            if chip_width(ui, &label) + after > room {
                let rest: Vec<String> = q.steps[i..]
                    .iter()
                    .enumerate()
                    .map(|(k, &t)| format!("{} · {}", i + k + 1, name(t)))
                    .collect();
                bf_ui_kit::small(ui, &more).on_hover_text(rest.join("\n"));
                break;
            }
            let chip = Button::secondary(&label).size(ButtonSize::Small).show(ui);
            let id = format!("research.queue.{}", tree.techs[t].key);
            if chip.clicked() || keys::item(ui, 'Q', id, &tree.techs[t].key, chip.rect) {
                picked = Some(t);
            }
        }
    });
    picked
}

/// The width a small button takes for `label`, with the gap after it.
fn chip_width(ui: &Ui, label: &str) -> f32 {
    use bf_ui_kit::tokens::{color, size, space};
    let text = ui.fonts_mut(|f| {
        f.layout_no_wrap(
            label.to_owned(),
            bf_ui_kit::theme::sans_medium(size::SMALL),
            color::TEXT,
        )
        .size()
        .x
    });
    text + 2.0 * space::MD + ui.spacing().item_spacing.x
}
