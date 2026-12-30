//! The gallery of the kit: one sample of each component of `docs/design-rules.md`, on one sheet, to
//! judge them together, and the ones of the orders of forces on another. The numbers are made up.
//! Prints 550 to 552.
//!
//! `cargo test -p bf-client --release --test shots_design_kit -- --ignored`

#[path = "common/shots.rs"]
mod shots;

use bf_ui_kit::figures::{
    Band, Bands, Bar, Cell, CompareRow, Dot, Group, Head, NONE, Part, RankedBars, Sides, Stat,
    Threshold, compare, dots, meter, seal, share_bar, sides, summary,
};
use bf_ui_kit::months::Months;
use bf_ui_kit::orders::{
    Entry, Far, Lock, Queued, Rung, catalogue_head, ladder, notice, queued_heads,
};
use bf_ui_kit::polity::{Asking, Level, Person, Standing, block_head, opened, part_row, two_sides};
use bf_ui_kit::tables::{Choice, Choices, Sign, beside, signs};
use bf_ui_kit::tokens::{color, dossier, space};
use bf_ui_kit::{
    Trend, collapse, columns, heading, link, list, noted, page_tabs, segmented, small,
    stat_row_label, tree, warn, warn_link, warn_row,
};
use egui::Ui;
use egui_kittest::Harness;

fn block(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui)) {
    heading(ui, title);
    add(ui);
    ui.add_space(space::MD);
}

fn numbers(ui: &mut Ui) {
    block(ui, "J14 Aba, J13 Filtro, F2b Alarme", |ui| {
        let names = |all: [&str; 3]| -> Vec<(usize, String)> {
            all.into_iter().map(str::to_owned).enumerate().collect()
        };
        page_tabs(ui, &mut 0, &names(["Efetivo", "Pessoal", "Suprimentos"]));
        segmented(ui, &mut 1, &names(["Todos", "Terra", "Mar"]));
        warn(ui, "Faltam 2 mil fuzis: a munição dura 0,9 semana.");
        let line = "4º mês · produção −10 % · 0 de 12";
        warn_row(ui, "Crise econômica →", line);
    });
    block(ui, "F6 Métodos de produção", |ui| {
        use bf_ui_kit::methods::{Gate, Sign, strip};
        let sign = |key, in_use, fixed, gate, count| Sign {
            key,
            in_use,
            fixed,
            gate,
            count,
            said: key,
        };
        let signs = [
            sign("lecture_halls", true, false, Gate::Open, "12"),
            sign("automatic_loom", true, true, Gate::Open, "3"),
            sign("assembly_line", false, false, Gate::Open, "0"),
            sign("electric_arc", false, false, Gate::Short, "0"),
            sign("computerized_campus", false, false, Gate::Locked, "0"),
        ];
        strip(ui, &signs);
    });
    block(ui, "C1 · A1 Resumo", |ui| {
        let stats = [
            Stat::new("População", "45,1 mi")
                .detail("+0,4 % ao ano")
                .opens(),
            Stat::new("15 a 64 anos", "69 %").tip("Parcela da população"),
            Stat::new("Filhos por mulher", "2,17").seal("Estimado", "Sem censo no ano"),
            Stat::new("Migração", NONE),
        ];
        summary(ui, &stats);
    });
    block(ui, "A2 Medidor", |ui| {
        meter(ui, "Alfabetização", "97 %", Some(0.97), "");
        meter(ui, "Urbanização", "62 %", Some(0.62), "");
        meter(ui, "Eletrificação", NONE, None, "");
    });
    block(ui, "A9 Limiar", |ui| {
        Threshold {
            label: "Prontidão · 2ª geração",
            value: "265 de 1.000",
            now: 265.0,
            goal: 650.0,
            full: 1000.0,
            missing: "faltam 385 para a 3ª geração",
            tip: "",
        }
        .show(ui);
        Threshold {
            label: "Apoio à lei",
            value: "58 %",
            now: 58.0,
            goal: 50.0,
            full: 100.0,
            missing: "passa",
            tip: "",
        }
        .show(ui);
    });
    block(ui, "B2 a B5 Texto", |ui| {
        small(ui, "Uma linha curta de ajuda, no máximo, por bloco.");
        noted(ui, "Conta, fonte ou método", |ui| {
            stat_row_label(ui, "Rótulo com dica", "12,4 bi")
        });
        seal(ui, "Dados iniciais", "Herdado de 1925");
        link(ui, "Agendas →");
    });
}

/// The rows in two lines and the drawings of the Government folder.
fn polity(ui: &mut Ui) {
    block(ui, "Nível com data e limite", |ui| {
        let _ = Level {
            label: "Legitimidade",
            value: "61,2 %",
            seal: "medida em 1 jan. 1931",
            now: 0.612,
            mark: Some((
                0.5,
                "Guerra civil · legitimidade ≤ 50,0 % · 11,2 p.p. acima\n\
                 e apoio à troca de regime ≥ 40,0 % · hoje 40,6 %",
            )),
            warns: true,
            tip: "",
        }
        .show(ui);
        part_row(ui, "Movimentos", "−38,8 p.p.", true, "");
        part_row(ui, "Resposta à última greve", "0,0 p.p.", false, "");
    });
    block(ui, "Pessoa num cargo, com a ficha", |ui| {
        let _ = Person {
            office: "Chefe de governo",
            name: "Stanley Baldwin",
            seal: "histórico",
            picked: true,
            tip: "",
        }
        .show(ui);
        opened(ui, |ui| {
            part_row(ui, "No cargo desde", "4 nov. 1924", false, "");
        });
    });
    block(ui, "Força por lado", |ui| {
        two_sides(ui, ["No governo", "Fora do governo"], [59.1, 40.9], "");
        let rows = [
            ("Profissionais liberais", 25.7, true),
            ("Trabalhadores", 33.4, false),
        ];
        for (name, amount, within) in rows {
            let side = if within {
                "No governo"
            } else {
                "Fora do governo"
            };
            block_head(ui, side, &format!("{amount} %").replace('.', ","), "");
            let _ = Standing {
                name,
                value: &format!("{amount} %").replace('.', ","),
                amount,
                full: 50.0,
                within: Some(within),
                picked: !within,
                tip: "",
            }
            .show(ui);
        }
    });
    block(ui, "Pedido, em duas linhas", |ui| {
        let _ = Asking {
            name: "Fim do trabalho forçado colonial",
            value: "−25,5 p.p.",
            wants: "Leis › Proibição do trabalho forçado",
            leads: true,
            ..Default::default()
        }
        .show(ui);
    });
}

fn lists(ui: &mut Ui) {
    let bar = |label, value, amount| Bar {
        label,
        value,
        amount,
        ..Default::default()
    };
    block(ui, "A4 · A5 Barras ordenadas", |ui| {
        let bars = [
            bar("Operários", "9,4 mi", Some(9.4)),
            bar("Trabalhadores rurais", "3,1 mi", Some(3.1)),
            bar("Funcionários e comerciários", "2,2 mi", Some(2.2)),
            bar("Artesãos", "1,1 mi", Some(1.1)),
            bar("Proprietários", "0,4 mi", Some(0.4)),
            bar("Soldados", "0,3 mi", Some(0.3)),
            bar("Sem dado", NONE, None),
        ];
        let rest = |_: &[usize]| ("Outras".to_owned(), "1,8 mi".to_owned());
        RankedBars::new("gallery.ranked", &bars)
            .rest(3, &rest)
            .show(ui);
    });
    block(
        ui,
        "A5c Comprimento é a força, lado é a posição",
        |ui| {
            let bars = [
                bar("Proprietários de terra", "−9", Some(-31.0)),
                bar("Industriais", "−4", Some(-24.0)),
                bar("Sindicatos", "+12", Some(18.0)),
                bar("Intelectuais", "+5", Some(6.0)),
            ];
            let clout = ["31 %", "24 %", "18 %", "6 %"];
            let bars: Vec<Bar<'_>> = bars
                .into_iter()
                .zip(clout)
                .map(|(b, aside)| Bar { aside, ..b })
                .collect();
            let heads = Sides {
                title: "Grupos de interesse",
                tip: "A barra mede a força do grupo.",
                less: "Preferem a vigente",
                more: "Preferem a proposta",
                aside: "força",
            };
            RankedBars::new("gallery.sides", &bars)
                .sides(31.0, heads)
                .show(ui);
        },
    );
    block(ui, "A5 Com teto próprio, pelo que falta", |ui| {
        let bars = [
            ("Rádio", "10 de 150", 10.0, 150.0),
            ("Treino", "120 de 250", 120.0, 250.0),
            ("Oficiais", "95 de 200", 95.0, 200.0),
        ]
        .map(|(label, value, v, room)| Bar {
            room: Some(room),
            ..bar(label, value, Some(v))
        });
        RankedBars::new("gallery.room", &bars).show(ui);
    });
    block(ui, "A8 Tudo igual, uma linha", |ui| {
        let bars = [
            bar("Operários", "6,50", Some(6.5)),
            bar("Soldados", "6,50", Some(6.5)),
        ];
        RankedBars::new("gallery.same", &bars)
            .all("Todas as classes")
            .show(ui);
    });
    block(ui, "A8b Pontos, diferença pequena", |ui| {
        let items = [
            ("Camponeses", "3,04", 3.04),
            ("Operários", "2,61", 2.61),
            ("Funcionários e comerciários", "2,18", 2.18),
        ]
        .map(|(label, value, amount)| Dot {
            label,
            value,
            amount,
            tip: "",
        });
        dots(ui, &items, Some(("média", 2.7)));
    });
    block(ui, "A9b Sinais de um alarme", |ui| {
        let sign = |joins, label, now, limit, lit| Sign {
            joins,
            label,
            now,
            limit,
            lit,
            ..Sign::default()
        };
        let rows = [
            sign("", "Produção", "−10 %", "−5 %", true),
            Sign {
                apart: true,
                ..sign(
                    "ou",
                    "Corrida aos bancos",
                    "nenhuma",
                    "qualquer corrida",
                    false,
                )
            },
            sign("e", "Lucro", "−31 %", "−20 % por 3 meses", true),
        ];
        let end = signs(ui, ["Sinal", "Agora", "Limiar"], "aceso", &rows);
        beside(ui, end, "Desemprego", "14 %", "+6 p.p. desde a abertura");
    });
    block(ui, "A10b Respostas", |ui| {
        let rows = [
            Choice {
                state: ["em vigor", "desde mai. 1926"],
                made: true,
                label: ["Garantir os depósitos", "contra: corrida aos bancos"],
                today: ["com garantia", ""],
                pace: ["até 1 mês", ""],
                link: "Leis",
                ..Choice::default()
            },
            Choice {
                state: ["disponível", ""],
                label: ["Baixar os juros", "contra: queda do lucro"],
                today: ["4 % ao ano", ""],
                pace: ["1 semana", ""],
                link: "Moeda",
                ..Choice::default()
            },
            Choice {
                state: ["não se aplica", "já fora do ouro"],
                label: ["Sair do padrão-ouro", "contra: lucro das empresas"],
                off: true,
                ..Choice::default()
            },
        ];
        let _ = Choices {
            path: "gallery",
            heads: ["Estado", "Resposta", "Hoje", "Vale em"],
            rows: &rows,
            open: Some(1),
        }
        .show(ui, |ui, _| {
            small(ui, "Crédito mais barato para as empresas.");
        });
    });
    block(ui, "L1 Ferramentas de lista", |ui| {
        let words = list::Words {
            search: "Buscar…",
            show: "Mostrar",
            sort: "Ordenar por",
            turns: false,
        };
        let filters = ["tudo", "só as colônias"].map(String::from);
        let sorts = ["ordem do jogo", "A a Z"].map(String::from);
        let mut state = list::State::default();
        list::tools(ui, "gallery", &mut state, &words, &filters, &sorts, |_| {
            "160 de 160".to_owned()
        });
    });
    block(ui, "L3 Lista vazia", |ui| {
        list::none(ui, "Nenhum item com essa busca ou esse filtro.", "Limpar");
    });
    block(ui, "C3 a C5 Recolhido", |ui| {
        collapse(ui, "gallery.fold", "8 grupos indiferentes");
    });
    block(ui, "Aviso que é link", |ui| {
        warn_link(ui, "Falta programa nuclear");
    });
    block(ui, "Marcas de um grafo: passo, caminho, meta", graph);
}

/// The marks of a graph of cards (`bf_ui_kit::tree`): two cards and the way between them.
fn graph(ui: &mut Ui) {
    let size = egui::vec2(ui.available_width(), 96.0);
    let (area, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let card = |x: f32| {
        let at = area.min + egui::vec2(x, 20.0);
        egui::Rect::from_min_size(at, egui::vec2(90.0, 40.0))
    };
    let (step, goal) = (card(14.0), card(150.0));
    let line = [step.right_center(), goal.left_center()];
    for r in [step, goal] {
        let stroke = egui::Stroke::new(1.4, color::BORDER_STRONG);
        ui.painter()
            .rect_stroke(r, 4.0, stroke, egui::StrokeKind::Inside);
    }
    tree::way(ui, area, &line, 1.0, 2.0, 0.0);
    tree::number(ui, area, step, 1.0, 1, false);
    tree::number(ui, area, goal, 1.0, 2, true);
    tree::stop(ui, area, goal, &[]);
    tree::goal(ui, area, goal, 1.0);
    let at = goal.min + egui::vec2(6.0, 14.0);
    let id = ui.scope_id().with("programme");
    let _ = tree::warn_link(ui, area, at, 1.0, id, "Falta programa");
    let names = [
        (goal, "Meta: Radar", false),
        (goal, "Falta programa nuclear", true),
    ];
    tree::names(ui, area, &names, &[step]);
}

fn charts(ui: &mut Ui) {
    block(ui, "Trabalho em curso", |ui| {
        ui.horizontal_top(|ui| {
            bf_ui_kit::dossier::filing(ui, egui::vec2(96.0, 96.0), 0.6);
            ui.vertical(|ui| {
                for (text, mark) in [
                    ("Dados lidos", bf_ui_kit::dossier::StepMark::Done),
                    ("Montando o mundo", bf_ui_kit::dossier::StepMark::Now),
                    ("Gravar a campanha", bf_ui_kit::dossier::StepMark::Next),
                ] {
                    bf_ui_kit::dossier::step(ui, text, mark, 0.6);
                }
            });
        });
    });
    let shares = [
        ("0 a 14", "24 %", 24.0),
        ("15 a 64", "69 %", 69.0),
        ("65 ou mais", "7 %", 7.0),
    ];
    block(ui, "A3 Régua de 100 %", |ui| {
        let parts = shares.map(|(label, value, amount)| Part {
            label,
            value,
            amount,
            tip: "",
        });
        share_bar(ui, &parts);
    });
    block(ui, "A3 Régua que toma lado", |ui| {
        let part = |label, value, amount| Part {
            label,
            value,
            amount,
            tip: "",
        };
        sides(
            ui,
            &[
                part("perdem", "55 %", 55.0),
                part("indiferentes", "21 %", 21.0),
                part("ganham", "24 %", 24.0),
            ],
        );
    });
    block(ui, "A6 Faixas em ordem", |ui| {
        let people = [
            3.9, 3.7, 3.9, 4.0, 3.8, 3.6, 3.3, 3.1, 3.0, 2.8, 2.5, 2.1, 1.7, 1.3, 0.9, 0.5, 0.3,
        ];
        let before = people.map(|p: f64| (p * 1.08).min(4.4));
        let labels: Vec<String> = (0..17)
            .map(|k| match k {
                16 => "80+".to_owned(),
                k => format!("{}–{}", k * 5, k * 5 + 4),
            })
            .collect();
        let bands: Vec<Band<'_>> = labels
            .iter()
            .enumerate()
            .map(|(k, label)| Band {
                label,
                amount: people[k],
                tip: "",
                group: usize::from(k > 2) + usize::from(k > 12),
                picked: k == 6,
            })
            .collect();
        let groups = shares.map(|(label, value, _)| Group { label, value });
        Bands {
            bands: &bands,
            groups: &groups,
            outline: Some(&before),
            upward: true,
            clicks: true,
        }
        .show(ui);
    });
    block(ui, "A7 Linha no tempo", |ui| {
        let points = (0..12)
            .map(|k| (1925 + k, 45.0 + f64::from(k) * 0.2 - f64::from(k % 3) * 0.1))
            .collect();
        Trend::new(points, Vec::new(), 1.0, |v| {
            format!("{v:.1}").replace('.', ",")
        })
        .show(ui);
    });
    block(ui, "A7b Mês a mês", |ui| {
        let points = [
            0.0, 0.01, 0.0, 0.01, 0.0, 0.0, -0.01, 0.0, -0.01, -0.04, -0.05, -0.07, -0.09, -0.1,
            -0.1,
        ];
        Months {
            points: &points,
            texts: &[],
            part: 3,
            ends: ["mar. 1925", "mai. 1926"],
            limit: (-0.05, "limiar −5 %"),
            zero: "0 %",
            parts: ["base", "medidos"],
            now: "−10 %",
            range: (-0.25, 0.05),
            floor: "−25 %",
            mark: Some((11, "abertura, mar. 1926")),
            cut: None,
        }
        .show(ui);
        let deep = points.map(|x| x * 3.1);
        Months {
            points: &deep,
            texts: &[],
            part: 3,
            ends: ["mar. 1925", "mai. 1926"],
            limit: (-0.05, "limiar −5 %"),
            zero: "0 %",
            parts: ["base", "medidos"],
            now: "−30 %",
            range: (-0.25, 0.05),
            floor: "−25 %",
            mark: None,
            cut: Some((14, "−31 %")),
        }
        .show(ui);
    });
    block(ui, "A10 Antes e depois", |ui| {
        let cell = |text, good| Cell { text, good };
        let now = [cell("× 1,0", None), cell("0", None)];
        let next = [cell("× 0,6", Some(false)), cell("+12", Some(true))];
        let none = [cell("", None), cell("−3", Some(false))];
        let row = |label, cells, seal, needs| CompareRow {
            label,
            cells,
            seal,
            asked: None,
            needs,
            picked: false,
            tip: "",
        };
        let rows = [
            row("Voto censitário", &now, Some("Em vigor"), None),
            row("Sufrágio universal", &next, Some("Proposta"), None),
            CompareRow {
                asked: Some("pedida por movimento · 9 %"),
                ..row("Sem voto", &none, None, None)
            },
            row("Opção presa", &none, None, Some("Falta pesquisar: Rádio →")),
        ];
        let heads = ["Arrecadação", "Apoio"].map(|text| Head {
            over: "Efeito",
            text,
            tip: "",
        });
        compare(ui, &heads, &rows, true);
    });
}

/// What a country can order and what it has on order (`bf_ui_kit::orders`).
fn orders(ui: &mut Ui) {
    block(ui, "Catálogo: tipo, de fora, bloqueado", |ui| {
        columns(ui, 2, |cols| {
            let kinds = [
                [
                    ("fighter", "Caças", true, None),
                    (
                        "helicopter",
                        "Helicópteros",
                        false,
                        Some("Falta: Helicóptero"),
                    ),
                ],
                [
                    ("cruiser", "Cruzadores", false, None),
                    ("submarine", "Submarinos", false, None),
                ],
            ];
            let heads = [("fighter", "Ar", "um avião"), ("anchor", "Mar", "um navio")];
            for ((ui, kinds), (mark, name, unit)) in cols.iter_mut().zip(kinds).zip(heads) {
                ui.spacing_mut().item_spacing.y = 0.0;
                catalogue_head(ui, mark, name, unit);
                for (troop, name, abroad, why) in kinds {
                    let lock = why.map(|why| Lock {
                        why,
                        link: Some("Pesquisa ›"),
                    });
                    let entry = Entry {
                        troop,
                        name,
                        height: 30.0,
                        picked: troop == "cruiser",
                        abroad,
                        barred: false,
                        lock,
                        tip: "",
                    };
                    entry.show(ui);
                }
            }
        });
    });
    block(ui, "Escada das gerações", |ui| {
        let here = [("Custo por elemento", "£ 9 mil"), ("Por ano", "£ 2 mil")];
        let next = [("Custo por elemento", "+£ 14 mil"), ("Por ano", "+£ 3 mil")];
        let far = |name, locked| Far {
            name,
            note: "",
            locked,
            link: None,
        };
        ladder(
            ui,
            Some(Rung {
                name: "1ª · Biplano",
                note: "o pedido sai nesta · 420 aviões em serviço",
                rows: &here,
                ..Rung::default()
            }),
            Some(Rung {
                name: "2ª · Metálico",
                note: "",
                rows: &next,
                lock: Some(Lock {
                    why: "Falta: Revestimento resistente",
                    link: Some("Pesquisa ›"),
                }),
                ..Rung::default()
            }),
            &[
                far("3ª · A jato", true),
                far("4ª · De mísseis", true),
                far("5ª · Furtivo", true),
            ],
        );
    });
    block(ui, "Fila: andamento, parada, de fora", |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        queued_heads(ui, ["Tipo", "Pedido", "Andamento", "Entrega prevista"]);
        let row = Queued {
            cancel: "Cancelar",
            cancel_on: true,
            ..Queued::default()
        };
        let rows = [
            Queued {
                troop: "cruiser",
                name: "Cruzadores · 1ª",
                order: "10 navios",
                progress: "4 de 10 entregues · 35 % do restante construído",
                expected: "mar. 1927",
                ..row
            },
            Queued {
                troop: "infantry",
                name: "Infantaria · 1ª",
                origin: "colonial",
                order: "8.000 homens",
                progress: "Parado há 3 semanas por falta de verba",
                alarm: true,
                expected: "sem previsão",
                ..row
            },
            Queued {
                troop: "fighter",
                name: "Caças",
                origin: "comprado fora",
                order: "24 aviões",
                progress: "Aguarda fabricante",
                alarm: true,
                expected: NONE,
                ..row
            },
        ];
        for r in rows {
            r.show(ui);
        }
    });
    block(ui, "Aviso ao lado de um pedido", |ui| {
        notice(ui, true, |ui| warn(ui, "Entra 1 de 3 no teto do tratado."));
        notice(ui, false, |ui| {
            small(ui, "O pedido entra na fila e começa quando sobrar.");
        });
    });
}

fn all(ui: &mut Ui) {
    ui.spacing_mut().item_spacing.x = space::XXL;
    columns(ui, 3, |cols| {
        for (c, add) in cols.iter_mut().zip([numbers, lists, charts]) {
            c.spacing_mut().item_spacing.x = space::SM;
            add(c);
        }
    });
}

#[test]
#[ignore = "needs a GPU or a software Vulkan driver"]
fn the_gallery_of_the_kit() {
    type Sheet = (u32, [f32; 2], fn(&mut Ui));
    let sheets: [Sheet; 4] = [
        (550, [1280.0, 900.0], all),
        (551, [1920.0, 1080.0], all),
        (552, [980.0, 760.0], orders),
        (553, [460.0, 760.0], polity),
    ];
    for (n, size, add) in sheets {
        let mut dressed = false;
        let mut h = Harness::builder()
            .with_size(egui::Vec2::from(size))
            .wgpu()
            .build_ui(move |ui| {
                if !std::mem::replace(&mut dressed, true) {
                    bf_ui_kit::install(ui.ctx());
                    ui.ctx().request_repaint();
                    return;
                }
                egui::Frame::new()
                    .fill(dossier::PAPER)
                    .inner_margin(space::XL)
                    .show(ui, |ui| {
                        ui.set_min_size(ui.available_size());
                        add(ui);
                    });
            });
        h.run_steps(6);
        let image = h.render().expect("render");
        let path = shots::out_dir("kit").join(format!("{n}-gallery-{}.png", size[0]));
        image.save(&path).unwrap();
        println!("screenshot: {}", path.display());
    }
}
