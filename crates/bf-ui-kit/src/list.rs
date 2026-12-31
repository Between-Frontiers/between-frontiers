//! The tools of a long list: a search by name, what to show, the order, how many are left, and
//! what stands in the place of the rows when none is. Words come from the caller.

use std::cmp::Ordering;

use egui::{ComboBox, Id, Rect, Response, RichText, TextEdit, TextWrapMode, Ui};

use crate::theme::sans;
use crate::tokens::{control, size, space};
use crate::{Button, ButtonSize, sized};

/// A list longer than this has its tools in sight.
pub const LONG: usize = 20;

const SEARCH_W: f32 = 180.0;

/// What the four buttons of [`pages`] and the number to type take, with the spaces between.
const TURNS_W: f32 = 232.0;

/// Lower case without accents: "Sao" finds "São". Every search goes through here.
pub fn folded(s: &str) -> String {
    s.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ă' | 'ą' => 'a',
            'é' | 'è' | 'ê' | 'ë' | 'ē' | 'ě' | 'ę' => 'e',
            'í' | 'ì' | 'î' | 'ï' | 'ī' | 'ı' => 'i',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' | 'ø' | 'ō' | 'ő' => 'o',
            'ú' | 'ù' | 'û' | 'ü' | 'ū' | 'ů' | 'ű' => 'u',
            'ç' | 'ć' | 'č' => 'c',
            'ñ' | 'ń' | 'ň' => 'n',
            'ś' | 'š' | 'ş' | 'ș' => 's',
            'ź' | 'ż' | 'ž' => 'z',
            'ý' => 'y',
            'ł' => 'l',
            'ř' => 'r',
            'ğ' => 'g',
            'ť' | 'ţ' | 'ț' => 't',
            'đ' | 'ď' => 'd',
            c => c,
        })
        .collect()
}

/// What the player asked of a list: the text searched, and which filter and order are on (0 is
/// everything, and the list's own order).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct State {
    pub query: String,
    pub filter: usize,
    pub sort: usize,
}

impl State {
    /// The state of the list `id`. It outlives the window, so that coming back finds it as left.
    pub fn load(ctx: &egui::Context, id: &str) -> Self {
        ctx.data(|d| d.get_temp(Id::unique(("list-tools", id))))
            .unwrap_or_default()
    }

    pub fn store(self, ctx: &egui::Context, id: &str) {
        ctx.data_mut(|d| d.insert_temp(Id::unique(("list-tools", id)), self));
    }

    /// Whether some rows may be out of sight.
    pub fn narrows(&self) -> bool {
        self.filter != 0 || !self.query.trim().is_empty()
    }

    /// Shows everything again; the order stays.
    pub fn clear(&mut self) {
        self.query.clear();
        self.filter = 0;
    }

    /// Whether the search finds `name`.
    pub fn finds(&self, name: &str) -> bool {
        let q = folded(self.query.trim());
        q.is_empty() || folded(name).contains(&q)
    }
}

/// How the rows left are put in order.
pub enum Order<'a, T> {
    /// As they came.
    Own,
    By(&'a dyn Fn(&T, &T) -> Ordering),
    /// By name, accents aside.
    Name,
}

/// The items the search and `keep` let through, in `order`; equals stay as they came.
pub fn pick<T>(
    items: Vec<T>,
    state: &State,
    name: impl Fn(&T) -> String,
    keep: impl Fn(&T) -> bool,
    order: Order<'_, T>,
) -> Vec<T> {
    let q = folded(state.query.trim());
    let mut left: Vec<T> = items
        .into_iter()
        .filter(|t| keep(t) && (q.is_empty() || folded(&name(t)).contains(&q)))
        .collect();
    match order {
        Order::Own => {}
        Order::By(f) => left.sort_by(f),
        Order::Name => left.sort_by_cached_key(|t| folded(&name(t))),
    }
    left
}

/// The words of the row of tools.
pub struct Words<'a> {
    /// In the empty field: "Search…".
    pub search: &'a str,
    /// Before the filter on: "Show".
    pub show: &'a str,
    /// Before the order on: "Sort by".
    pub sort: &'a str,
    /// Inside a popup, which another menu would close: the menus are buttons, and each click
    /// goes to the next option.
    pub turns: bool,
}

/// Where the tools were drawn, for their keys. A list of one filter or one order has no menu.
pub struct Placed {
    pub search: Response,
    pub filter: Option<Rect>,
    pub sort: Option<Rect>,
}

/// The tools in a row that wraps: the search, the menu of `filters`, the menu of `sorts` and the
/// count, which `count` writes from what the player has just asked.
pub fn tools(
    ui: &mut Ui,
    id: &str,
    state: &mut State,
    words: &Words<'_>,
    filters: &[String],
    sorts: &[String],
    count: impl FnOnce(&State) -> String,
) -> Placed {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(space::SM, space::XS);
        let font = sans(sized(ui, size::SMALL));
        let search = ui.add(
            TextEdit::singleline(&mut state.query)
                .id(Id::unique(("list-tools-search", id)))
                .font(font.clone())
                .hint_text(RichText::new(words.search).font(font))
                .desired_width(SEARCH_W.min(ui.max_rect().width() - space::MD))
                .event_filter(crate::ESCAPE_KEPT),
        );
        crate::leave_on_escape(ui, &search);
        let filter = menu(
            ui,
            (id, "show"),
            (words.show, words.turns),
            filters,
            &mut state.filter,
        );
        let sort = menu(
            ui,
            (id, "sort"),
            (words.sort, words.turns),
            sorts,
            &mut state.sort,
        );
        let text = count(state);
        let wide = width(ui, &text);
        break_before(ui, wide);
        // In one line of its own: a wrapping label in a row begins at the row's start, and its text
        // takes the place of the tools before it.
        ui.add(
            egui::Label::new(
                RichText::new(text)
                    .font(sans(sized(ui, size::SMALL)))
                    .color(crate::surface::ink(ui).text_muted),
            )
            .truncate(),
        );
        Placed {
            search,
            filter,
            sort,
        }
    })
    .inner
}

/// The words of the bar of pages.
pub struct PageWords<'a> {
    /// "26–50 of 424".
    pub range: &'a str,
    /// What the buttons do: first, previous, next, last.
    pub tips: [String; 4],
    /// Before the field of the page's number: "Page".
    pub page: &'a str,
    /// After it: "of 17".
    pub of: &'a str,
}

/// The bar of a list in pages: the lines in sight, first, previous, the page's number to type,
/// next and last. `page` counts from zero. Gives where the four buttons are, for their keys.
/// Where it does not all fit on a line, the lines in sight go above and the four buttons stay
/// together, without the word before the number.
pub fn pages(
    ui: &mut Ui,
    id: (&str, &str),
    page: &mut usize,
    pages: usize,
    words: &PageWords<'_>,
) -> [Rect; 4] {
    let last = pages.saturating_sub(1);
    let mut typed_page = None;
    // Everything on the line is as tall as its buttons, so the typed number sits level with the words.
    let tall = control::HEIGHT_SM;
    let asked = ui.spacing().interact_size.y;
    ui.spacing_mut().interact_size.y = tall;
    let placed = ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(space::SM, space::XS);
        let font = sans(sized(ui, size::SMALL));
        let muted = crate::surface::ink(ui).text_muted;
        let say = |ui: &mut Ui, text: &str| {
            ui.add(
                egui::Label::new(RichText::new(text).font(font.clone()).color(muted))
                    .wrap_mode(TextWrapMode::Extend),
            );
        };
        let wide = |text: &str| crate::tables::word_widths(ui, text, &font).0;
        let said = [words.range, words.page, words.of].map(wide);
        let narrow = said.iter().sum::<f32>() + TURNS_W > ui.max_rect().width();
        say(ui, words.range);
        if narrow {
            ui.end_row();
        }
        let now = *page;
        let mut turn = |ui: &mut Ui, k: usize, sign: &str, to: usize| {
            let b = Button::ghost(sign)
                .size(ButtonSize::Small)
                .enabled(to != now)
                .show(ui)
                .on_hover_text(&words.tips[k]);
            if b.clicked() {
                *page = to;
            }
            b.rect
        };
        let first = turn(ui, 0, "«", 0);
        let previous = turn(ui, 1, "‹", now.saturating_sub(1));
        if !narrow {
            say(ui, words.page);
        }
        // What is being typed is kept apart: the page turns when it is done.
        let field = Id::unique(("list-pages", id));
        let mut typed = ui
            .data(|d| d.get_temp::<String>(field))
            .unwrap_or_else(|| (now + 1).to_string());
        let edit = ui.add(
            TextEdit::singleline(&mut typed)
                .id(field.with("field"))
                .font(font.clone())
                .desired_width(36.0)
                // A margin above and below would come on top of the height asked for.
                .margin(egui::Margin::symmetric(4, 0))
                .min_size(egui::vec2(0.0, tall))
                .align(egui::Align2::LEFT_CENTER)
                .event_filter(crate::ESCAPE_KEPT),
        );
        crate::leave_on_escape(ui, &edit);
        if edit.has_focus() {
            ui.data_mut(|d| d.insert_temp(field, typed));
        } else {
            ui.data_mut(|d| d.remove::<String>(field));
            if edit.lost_focus()
                && let Ok(n) = typed.trim().parse::<usize>()
            {
                typed_page = Some(n.clamp(1, pages.max(1)) - 1);
            }
        }
        say(ui, words.of);
        let next = turn(ui, 2, "›", (now + 1).min(last));
        let end = turn(ui, 3, "»", last);
        [first, previous, next, end]
    });
    ui.spacing_mut().interact_size.y = asked;
    if let Some(n) = typed_page {
        *page = n;
    }
    placed.inner
}

/// What an empty list says, and the button that shows everything again.
pub fn none(ui: &mut Ui, text: &str, clear: &str) -> Response {
    crate::muted(ui, text);
    Button::secondary(clear).size(ButtonSize::Small).show(ui)
}

fn width(ui: &Ui, text: &str) -> f32 {
    ui.painter()
        .layout_no_wrap(
            text.to_owned(),
            sans(sized(ui, size::SMALL)),
            egui::Color32::PLACEHOLDER,
        )
        .size()
        .x
}

/// A menu does not wrap by itself: it goes to the next line when this one has no room.
fn break_before(ui: &mut Ui, wide: f32) {
    let begun = ui.cursor().left() > ui.max_rect().left() + 1.0;
    if begun && ui.available_size_before_wrap().x < wide {
        ui.end_row();
    }
}

fn menu(
    ui: &mut Ui,
    salt: (&str, &str),
    (label, turns): (&str, bool),
    options: &[String],
    on: &mut usize,
) -> Option<Rect> {
    if options.len() < 2 {
        return None;
    }
    *on = (*on).min(options.len() - 1);
    let text = format!("{label}: {}", options[*on]);
    if turns {
        break_before(ui, width(ui, &text) + 2.0 * space::MD);
        let b = Button::ghost(&text).size(ButtonSize::Small).show(ui);
        if b.clicked() {
            *on = (*on + 1) % options.len();
        }
        return Some(b.rect);
    }
    let s = ui.spacing();
    let around = s.button_padding.x * 2.0 + s.icon_spacing + s.icon_width;
    let wide = width(ui, &text) + around + 1.0;
    break_before(ui, wide);
    let side = sized(ui, size::SMALL);
    let small = |t: &str| RichText::new(t).font(sans(side));
    let shown = ComboBox::from_id_salt(("list-tools", salt))
        .selected_text(small(&text))
        .width(0.0)
        .truncate()
        .show_ui(ui, |ui| {
            ui.style_mut().wrap_mode = Some(TextWrapMode::Extend);
            for (k, option) in options.iter().enumerate() {
                if ui.selectable_label(*on == k, small(option)).clicked() {
                    *on = k;
                }
            }
        });
    let rect = shown.response.rect;
    // The box tells a reader its value alone: the name says what it chooses.
    let (on, name) = (ui.is_enabled(), text);
    shown
        .response
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, on, &name));
    Some(rect)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::figures::tests::{context, drawn, sound, written};

    const PLACES: [(&str, u32); 5] = [
        ("São Paulo", 7),
        ("Acre", 1),
        ("Ceará", 3),
        ("Äland", 2),
        ("Santa Catarina", 5),
    ];

    fn names(state: &State, order: Order<'_, (&'static str, u32)>) -> Vec<&'static str> {
        let big = |t: &(&str, u32)| state.filter == 0 || t.1 > 2;
        pick(PLACES.to_vec(), state, |t| t.0.to_owned(), big, order)
            .into_iter()
            .map(|t| t.0)
            .collect()
    }

    fn asking(query: &str, filter: usize) -> State {
        State {
            query: query.into(),
            filter,
            sort: 0,
        }
    }

    #[test]
    fn a_search_leaves_case_and_accents_aside() {
        assert_eq!(folded("Alumínio Ção"), "aluminio cao");
        for q in ["sao", "SÃO", " São "] {
            assert_eq!(names(&asking(q, 0), Order::Own), ["São Paulo"], "{q}");
        }
        assert!(asking("ceara", 0).finds("Ceará"));
        assert!(!asking("ceara", 0).finds("Acre"));
    }

    #[test]
    fn a_filter_and_an_order_work_together() {
        let most = |a: &(&str, u32), b: &(&str, u32)| b.1.cmp(&a.1);
        assert_eq!(
            names(&asking("", 1), Order::By(&most)),
            ["São Paulo", "Santa Catarina", "Ceará"]
        );
        assert_eq!(
            names(&asking("a", 1), Order::Name),
            ["Ceará", "Santa Catarina", "São Paulo"]
        );
        // An accent does not send a name to the end.
        assert_eq!(names(&asking("", 0), Order::Name)[1], "Äland");
        assert_eq!(names(&asking("", 0), Order::Own)[0], "São Paulo");
    }

    #[test]
    fn clearing_shows_everything_and_keeps_the_order() {
        let mut st = State {
            query: "x".into(),
            filter: 1,
            sort: 2,
        };
        assert!(st.narrows() && names(&st, Order::Own).is_empty());
        st.clear();
        assert!(!st.narrows());
        assert_eq!(st.sort, 2);
        assert_eq!(names(&st, Order::Own).len(), PLACES.len());
    }

    fn row(ui: &mut Ui, state: &mut State) {
        let words = Words {
            search: "Buscar…",
            show: "Mostrar",
            sort: "Ordenar por",
            turns: false,
        };
        let filters = ["tudo", "só as colônias"].map(String::from);
        let sorts = ["ordem do jogo", "valor", "A a Z"].map(String::from);
        tools(ui, "test", state, &words, &filters, &sorts, |st| {
            format!("{} de {}", names(st, Order::Own).len(), PLACES.len())
        });
    }

    #[test]
    fn the_tools_fit_and_count_what_is_left() {
        sound("tools", |ui| row(ui, &mut asking("", 0)));
        let ctx = context();
        let (_, texts, _) = drawn(&ctx, 900.0, |ui| row(ui, &mut asking("sa", 1)));
        assert_eq!(written(&texts, "2 de 5"), 1, "{texts:?}");
        assert_eq!(written(&texts, "Mostrar: só as colônias"), 1);
        assert_eq!(written(&texts, "Ordenar por: ordem do jogo"), 1);
    }

    #[test]
    fn the_bar_of_pages_fits_and_says_where_it_is() {
        let bar = |ui: &mut Ui| {
            let tips = ["Primeira", "Anterior", "Próxima", "Última"].map(String::from);
            let words = PageWords {
                range: "26–50 de 424",
                tips,
                page: "Página",
                of: "de 17",
            };
            let mut page = 1;
            pages(ui, ("test", "over"), &mut page, 17, &words);
            assert_eq!(page, 1, "nothing was asked");
        };
        sound("pages", bar);
        let ctx = context();
        let (_, texts, _) = drawn(&ctx, 900.0, bar);
        assert_eq!(written(&texts, "26–50 de 424"), 1, "{texts:?}");
        assert_eq!(written(&texts, "de 17"), 1);
    }

    #[test]
    fn a_narrow_bar_of_pages_keeps_its_buttons_together() {
        let words = PageWords {
            range: "26–50 de 424",
            tips: ["Primeira", "Anterior", "Próxima", "Última"].map(String::from),
            page: "Página",
            of: "de 17",
        };
        let ctx = context();
        for (width, together) in [(276.0, 1), (900.0, 0)] {
            let mut placed = [Rect::NOTHING; 4];
            let mut top = 0.0;
            drawn(&ctx, width, |ui| {
                top = ui.cursor().top();
                placed = pages(ui, ("test", "narrow"), &mut 1, 17, &words);
            });
            for r in placed {
                assert!(
                    (r.top() - placed[0].top()).abs() < 1.0,
                    "{width}: {placed:?}"
                );
                assert!(r.left() >= 0.0 && r.width() > 0.0, "{width}: {placed:?}");
            }
            let below = placed[0].top() > top + control::HEIGHT_SM * 0.5;
            assert_eq!(usize::from(below), together, "{width}: {placed:?}");
        }
    }

    #[test]
    fn an_empty_list_says_so_and_offers_to_clear() {
        sound("none", |ui| {
            none(ui, "Nenhum item com essa busca.", "Limpar");
        });
        let ctx = context();
        let (_, texts, _) = drawn(&ctx, 420.0, |ui| {
            none(ui, "Nenhum item com essa busca.", "Limpar");
        });
        assert_eq!(written(&texts, "Limpar"), 1);
    }

    #[test]
    fn the_state_of_a_list_is_kept_by_its_name() {
        let ctx = context();
        asking("sao", 1).store(&ctx, "one");
        assert_eq!(State::load(&ctx, "one"), asking("sao", 1));
        assert_eq!(State::load(&ctx, "other"), State::default());
    }
}
