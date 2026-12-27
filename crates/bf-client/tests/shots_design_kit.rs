//! The gallery of the kit: one sample of each component of `docs/design-rules.md`, on one sheet, to
//! judge them together. The numbers are made up. Prints 550 and 551.
//!
//! `cargo test -p bf-client --release --test shots_design_kit -- --ignored`

#[path = "common/shots.rs"]
mod shots;

use bf_ui_kit::figures::{
    Band, Bands, Bar, Cell, CompareRow, Dot, Group, Head, NONE, Part, RankedBars, Sides, Stat,
    Threshold, compare, dots, meter, seal, share_bar, sides, summary,
};
use bf_ui_kit::polity::{Asking, Level, Person, Standing, block_head, opened, part_row, two_sides};
use bf_ui_kit::tokens::{color, dossier, space};
use bf_ui_kit::{
    Trend, collapse, columns, heading, link, noted, page_tabs, segmented, small, stat_row_label,
    tree, warn, warn_link,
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
                "Guerra civil · legitimidade ≤ 50,0 %\n11,2 p.p. acima do limite",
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
    tree::stop(ui, area, goal);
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

#[test]
#[ignore = "needs a GPU or a software Vulkan driver"]
fn the_gallery_of_the_kit() {
    for (n, size) in [(550, [1280.0, 900.0]), (551, [1920.0, 1080.0])] {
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
                        ui.spacing_mut().item_spacing.x = space::XXL;
                        columns(ui, 4, |cols| {
                            let parts = [numbers, lists, charts, polity];
                            for (c, add) in cols.iter_mut().zip(parts) {
                                c.spacing_mut().item_spacing.x = space::SM;
                                add(c);
                            }
                        });
                    });
            });
        h.run_steps(6);
        let image = h.render().expect("render");
        let path = shots::out_dir("kit").join(format!("{n}-gallery-{}.png", size[0]));
        image.save(&path).unwrap();
        println!("screenshot: {}", path.display());
    }
}
