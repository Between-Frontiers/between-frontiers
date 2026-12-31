//! The reference pages of the wiki (`docs/wiki/referencia/`), written from the data the game
//! loads: the goods, the buildings and their methods, the technologies and what they release.
//! The test fails when a page differs from what the data give; with
//! `BF_BLESS=1 cargo test -p bf-sim --test wiki_reference` it rewrites the pages. Names come from
//! the pt-BR `.ftl` files; a key without a name shows as the key in backticks.
//!
//! What exists only with a switch on (a method, a good, a technology) is marked "só com a chave
//! X": the data are loaded once with the shipped switches and once with each switch that changes
//! the catalogue (`CATALOGUE_SWITCHES`), and a test checks that list against all of them on.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use bf_sim::data::GameData;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The switches read when the data load that add goods, methods or technologies.
const CATALOGUE_SWITCHES: &[&str] = &["radium", "helicopter", "computer_efficiency"];

/// The pt-BR names of the `.ftl` files: `key = value` lines.
fn names(root: &Path) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let dir = root.join("assets/i18n/pt-BR");
    let mut files: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "ftl"))
        .collect();
    files.sort();
    for f in files {
        for line in std::fs::read_to_string(&f).unwrap().lines() {
            if line.starts_with(' ') || line.starts_with('#') {
                continue;
            }
            if let Some((k, v)) = line.split_once(" = ") {
                out.insert(k.trim().to_string(), v.trim().to_string());
            }
        }
    }
    out
}

struct Ref {
    data: GameData,
    names: BTreeMap<String, String>,
    /// Goods, methods (`building.method`) and technologies that exist only with a switch on.
    gated: BTreeMap<String, &'static str>,
}

impl Ref {
    fn name(&self, prefix: &str, key: &str) -> String {
        self.names
            .get(&format!("{prefix}-{key}"))
            .cloned()
            .unwrap_or_else(|| format!("`{key}`"))
    }

    fn mark(&self, item: &str) -> String {
        self.gated
            .get(item)
            .map(|s| format!(" (só com a chave `{s}`)"))
            .unwrap_or_default()
    }
}

fn catalogue_items(d: &GameData) -> Vec<String> {
    let cat = &d.catalogue;
    let mut out: Vec<String> = cat
        .goods
        .iter()
        .map(|g| format!("good:{}", g.key))
        .collect();
    for b in &cat.buildings {
        for m in &b.methods {
            out.push(format!("method:{}.{}", b.key, m.key));
        }
    }
    if let Some(t) = &d.tree {
        out.extend(t.techs.iter().map(|t| format!("tech:{}", t.key)));
    }
    out
}

/// The data with every catalogue switch on (all items, in catalogue order), and which switch
/// each item beyond the shipped data needs.
fn load() -> Ref {
    let root = root();
    let base = GameData::load(&root).unwrap();
    let all = GameData::load_with(&root, &CATALOGUE_SWITCHES.join(",")).unwrap();
    let have: std::collections::BTreeSet<String> = catalogue_items(&base).into_iter().collect();
    let mut gated = BTreeMap::new();
    for sw in CATALOGUE_SWITCHES {
        let one = GameData::load_with(&root, sw).unwrap();
        for item in catalogue_items(&one) {
            if !have.contains(&item) {
                gated.insert(item.split_once(':').unwrap().1.to_string(), *sw);
            }
        }
    }
    for item in catalogue_items(&all) {
        let key = item.split_once(':').unwrap().1;
        assert!(
            have.contains(&item) || gated.contains_key(key),
            "{item} exists only with the switches on, but no switch of CATALOGUE_SWITCHES alone \
             brings it: add the switch to the list"
        );
    }
    Ref {
        data: all,
        names: names(&root),
        gated,
    }
}

fn fixed(x: laplace_schelling::Fixed) -> String {
    let v = x.to_f64_lossy();
    if (v - v.round()).abs() < 1e-9 {
        format!("{v:.0}")
    } else {
        let s = format!("{v:.3}");
        s.trim_end_matches('0')
            .trim_end_matches('.')
            .replace('.', ",")
    }
}

const HEADER: &str = "<!-- Página gerada de `data/` por `crates/bf-sim/tests/wiki_reference.rs`. Não edite à mão: \
regere com `BF_BLESS=1 cargo test -p bf-sim --test wiki_reference`. -->\n\n";

fn goods_page(r: &Ref) -> String {
    let mut s = String::from(HEADER);
    s.push_str("# Bens\n\nNa ordem do catálogo. Preço-base em dólares internacionais de 2011 por unidade.\n\n");
    s.push_str("| Bem | Chave | Categoria | Preço-base | Desde | Comércio | Estocável |\n|---|---|---|---|---|---|---|\n");
    for g in &r.data.catalogue.goods {
        let trade = if g.local {
            "local"
        } else if g.tradable {
            "entre países"
        } else {
            "não"
        };
        let stock = g
            .stock
            .map(|(w, f)| format!("até {w} semanas, piso {} do preço-base", fixed(f)))
            .unwrap_or_else(|| "—".into());
        writeln!(
            s,
            "| {}{} | `{}` | {} | {} | {} | {} | {} |",
            r.name("good", &g.key),
            r.mark(&g.key),
            g.key,
            r.name("good-category", &g.category),
            fixed(g.base_price),
            g.available_from,
            trade,
            stock
        )
        .unwrap();
    }
    s
}

fn buildings_page(r: &Ref) -> String {
    let cat = &r.data.catalogue;
    let tree = r.data.tree.as_deref();
    let mut s = String::from(HEADER);
    s.push_str("# Prédios e métodos\n\nNa ordem do catálogo. Insumos, produtos e empregos por nível e por semana, na produtividade 1.\n");
    let good = |g: u16| r.name("good", &cat.goods[usize::from(g)].key);
    for (bi, b) in cat.buildings.iter().enumerate() {
        let mut marks = Vec::new();
        if b.public {
            marks.push("público");
        }
        if b.state_firm {
            marks.push("empresa do Estado");
        }
        if b.informal {
            marks.push("informal");
        }
        if b.traditional {
            marks.push("tradicional: só o arranjo de 1925 com a chave `rail_by_line`");
        }
        writeln!(
            s,
            "\n## {} (`{}`)\n\n{}{}\n",
            r.name("building", &b.key),
            b.key,
            r.name("building-group", &b.group),
            if marks.is_empty() {
                String::new()
            } else {
                format!(" · {}", marks.join(" · "))
            }
        )
        .unwrap();
        s.push_str("| Método | Desde | Insumos | Produtos | Empregos |\n|---|---|---|---|---|\n");
        for (mi, m) in b.methods.iter().enumerate() {
            let since = tree
                .and_then(|t| t.method_tech.get(bi)?.get(mi).copied().flatten())
                .map(|t| {
                    let tk = &tree.unwrap().techs[usize::from(t)].key;
                    format!("com {}", r.name("tech", tk))
                })
                .unwrap_or_else(|| m.available_from.to_string());
            let list = |xs: &[(u16, laplace_schelling::Fixed)]| {
                if xs.is_empty() {
                    "—".to_string()
                } else {
                    xs.iter()
                        .map(|(g, q)| format!("{} {}", good(*g), fixed(*q)))
                        .collect::<Vec<_>>()
                        .join(", ")
                }
            };
            let jobs = m
                .jobs
                .iter()
                .map(|(p, n)| {
                    format!(
                        "{} {n}",
                        r.name("profession", bf_sim::economy::PROFESSIONS[usize::from(*p)])
                    )
                })
                .collect::<Vec<_>>()
                .join(", ");
            writeln!(
                s,
                "| {}{} | {} | {} | {} | {} |",
                r.name("method", &m.key),
                r.mark(&format!("{}.{}", b.key, m.key)),
                since,
                list(&m.inputs),
                list(&m.outputs),
                jobs
            )
            .unwrap();
        }
    }
    s
}

fn techs_page(r: &Ref) -> String {
    let cat = &r.data.catalogue;
    let Some(tree) = r.data.tree.as_deref() else {
        return String::from(HEADER);
    };
    let mut s = String::from(HEADER);
    s.push_str("# Tecnologias\n\nPor era, na ordem da árvore. Datas históricas: demonstrada é a primeira vez que funcionou em algum lugar, industrial a primeira produção em escala. Produtividade e efeitos no estágio difundido (metade no industrial).\n");
    for (era, start) in bf_sim::research::ERAS.iter().enumerate() {
        let techs: Vec<_> = tree
            .techs
            .iter()
            .filter(|t| usize::from(t.era) == era)
            .collect();
        if techs.is_empty() {
            continue;
        }
        if era == 0 {
            s.push_str("\n## Antes de 1925\n\n");
        } else {
            writeln!(s, "\n## Era {era} (desde {start})\n").unwrap();
        }
        s.push_str("| Tecnologia | Campo | Demonstrada / industrial | Requer | Libera | Produtividade | Efeitos |\n|---|---|---|---|---|---|---|\n");
        for t in techs {
            let requires = t
                .requires
                .iter()
                .map(|q| r.name("tech", &tree.techs[usize::from(*q)].key))
                .collect::<Vec<_>>()
                .join(", ");
            let mut frees = Vec::new();
            if !t.goods.is_empty() {
                frees.push(format!(
                    "bens: {}",
                    t.goods
                        .iter()
                        .map(|g| r.name("good", &cat.goods[usize::from(*g)].key))
                        .collect::<Vec<_>>()
                        .join(", ")
                ));
            }
            if !t.methods.is_empty() {
                frees.push(format!(
                    "métodos: {}",
                    t.methods
                        .iter()
                        .map(|(b, m)| {
                            let bd = &cat.buildings[usize::from(*b)];
                            r.name("method", &bd.methods[usize::from(*m)].key)
                        })
                        .collect::<Vec<_>>()
                        .join(", ")
                ));
            }
            let productivity = t
                .productivity
                .iter()
                .map(|(g, v)| format!("{} +{}", r.name("building-group", g), pct(*v)))
                .collect::<Vec<_>>()
                .join(", ");
            let effects = t
                .effects
                .iter()
                .map(|(e, v)| {
                    let key = bf_sim::research::EFFECTS[usize::from(*e)];
                    r.names.get(&format!("research-effect-{key}")).map_or_else(
                        || format!("`{key}` {}", pct(*v)),
                        |x| x.replace("{ $pct }", &pct(*v)),
                    )
                })
                .collect::<Vec<_>>()
                .join(", ");
            let dash = |x: String| if x.is_empty() { "—".to_string() } else { x };
            writeln!(
                s,
                "| {}{}{} | {} | {} / {} | {} | {} | {} | {} |",
                r.name("tech", &t.key),
                r.mark(&t.key),
                if t.programme_only {
                    " (só com programa nuclear)"
                } else {
                    ""
                },
                r.name("tech-field", bf_sim::research::FIELDS[usize::from(t.field)]),
                t.demonstrated,
                t.industrialized,
                dash(requires),
                dash(frees.join("; ")),
                dash(productivity),
                dash(effects)
            )
            .unwrap();
        }
    }
    s
}

fn pct(per_mille: u16) -> String {
    let v = f64::from(per_mille) / 10.0;
    if (v - v.round()).abs() < 1e-9 {
        format!("{v:.0} %")
    } else {
        format!("{v:.1} %").replace('.', ",")
    }
}

fn laws_page(r: &Ref) -> String {
    use bf_sim::politics::{CATEGORIES, EFFECTS};
    let mut s = String::from(HEADER);
    s.push_str("# Leis e efeitos\n\nPor categoria e grupo, na ordem do catálogo. Cada efeito em milésimos: os que multiplicam (alcance da migração, tetos de imposto) valem sobre 1.000; os que somam se somam entre as leis em vigor.\n");
    let Some(p) = r.data.politics.as_deref() else {
        return s;
    };
    for (ci, cat) in CATEGORIES.iter().enumerate() {
        writeln!(s, "\n## {}\n", r.name("law-category", cat)).unwrap();
        for g in p.groups.iter().filter(|g| usize::from(g.category) == ci) {
            writeln!(
                s,
                "### {} (`{}`){}\n",
                r.name("law-group", &g.key),
                g.key,
                if g.colonial { " · colonial" } else { "" }
            )
            .unwrap();
            s.push_str("| Lei | Efeitos |\n|---|---|\n");
            for &l in &g.laws {
                let law = &p.laws[usize::from(l)];
                let effects = law
                    .effects
                    .iter()
                    .map(|(e, v)| {
                        format!("{} {v}", r.name("law-effect", EFFECTS[usize::from(*e)].key))
                    })
                    .collect::<Vec<_>>()
                    .join(", ");
                writeln!(
                    s,
                    "| {} (`{}`){} | {} |",
                    r.name("law", &law.key),
                    law.key,
                    if law.targeted {
                        " · dirigida a comunidades"
                    } else {
                        ""
                    },
                    if effects.is_empty() {
                        "—".to_string()
                    } else {
                        effects
                    }
                )
                .unwrap();
            }
            s.push('\n');
        }
    }
    s
}

fn movements_page(r: &Ref) -> String {
    use bf_sim::politics::{Among, Bound, EFFECTS, GoalRef, INDICATORS, Measure};
    let mut s = String::from(HEADER);
    s.push_str("# Movimentos\n\nNa ordem do catálogo. Um movimento cresce quando todas as condições valem (a mais fraca dá o ritmo), em milésimos de quem ele recruta por ano, e perde metade do apoio a cada tantos anos sem causa.\n\n");
    s.push_str("| Movimento | Quer | Onde | Quem recruta | Condições | Crescimento | Meia-vida |\n|---|---|---|---|---|---|---|\n");
    let Some(p) = r.data.politics.as_deref() else {
        return s;
    };
    for m in &p.movements {
        let goal = match m.goal {
            GoalRef::Law(l) => r.name("law", &p.laws[usize::from(l)].key),
            GoalRef::Independence => "independência".to_string(),
            GoalRef::Revision => "revisão das fronteiras".to_string(),
            GoalRef::Peace => "a paz".to_string(),
        };
        let among = match m.among {
            Among::Everyone => "metrópole",
            Among::Colonies => "colônias",
            Among::Targeted => "comunidade visada",
        };
        let who = if m.professions.is_empty() {
            "todos".to_string()
        } else {
            m.professions
                .iter()
                .map(|(q, share)| {
                    format!(
                        "{} {}",
                        r.name("profession", bf_sim::economy::PROFESSIONS[usize::from(*q)]),
                        pct(*share)
                    )
                })
                .collect::<Vec<_>>()
                .join(", ")
        };
        let cause = m
            .cause
            .iter()
            .map(|(measure, bound)| {
                let what = match measure {
                    Measure::Indicator(i) => r.name("indicator", INDICATORS[usize::from(*i)].key),
                    Measure::Effect(e) => r.name("law-effect", EFFECTS[usize::from(*e)].key),
                };
                match bound {
                    Bound::AtLeast(v) => format!("{what} ≥ {v}"),
                    Bound::AtMost(v) => format!("{what} ≤ {v}"),
                }
            })
            .collect::<Vec<_>>()
            .join("; ");
        writeln!(
            s,
            "| {} (`{}`) | {goal} | {among} | {who} | {cause} | {} por ano | {} anos |",
            r.name("movement", &m.key),
            m.key,
            m.growth,
            m.persistence
        )
        .unwrap();
    }
    s
}

fn forces_page(r: &Ref) -> String {
    use bf_sim::war::catalogue::{Domain, Role};
    let mut s = String::from(HEADER);
    s.push_str("# Forças: tipos e gerações\n\nNa ordem do catálogo. Um elemento é mil homens em terra, um navio no mar, uma aeronave no ar, uma arma ou lançador no estratégico. Equipamento por elemento; manutenção por elemento e por semana; papéis em milésimos da força do elemento.\n");
    let Some(w) = r.data.war.as_ref() else {
        return s;
    };
    let cat = &r.data.catalogue;
    let tree = r.data.tree.as_deref();
    let mil = &w.military;
    let good = |g: u16| r.name("good", &cat.goods[usize::from(g)].key);
    let role_name = |role: Role| match role {
        Role::Gun => "canhão",
        Role::Torpedo => "torpedo",
        Role::Asw => "antissubmarino",
        Role::AntiAir => "antiaéreo",
        Role::Mine => "minas",
        Role::AirToAir => "ar-ar",
        Role::GroundAttack => "ataque ao solo",
        Role::Strategic => "estratégico",
        Role::AntiShip => "antinavio",
        Role::Recon => "reconhecimento",
        Role::Engineering => "engenharia",
    };
    for t in &mil.types {
        let domain = match t.domain {
            Domain::Land => "Terra",
            Domain::Sea => "Mar",
            Domain::Air => "Ar",
            Domain::Strategic => "Estratégico",
        };
        writeln!(
            s,
            "\n## {} (`{}`)\n\n{domain}{}\n",
            r.name("unit", &t.key),
            t.key,
            if t.submerged { " · submerso" } else { "" }
        )
        .unwrap();
        s.push_str("| Geração | Requer | Tamanho | Equipamento | Manutenção | Treino | Papéis |\n|---|---|---|---|---|---|---|\n");
        for (gi, g) in t.generations.iter().enumerate() {
            let requires = g
                .requires
                .iter()
                .filter_map(|q| tree.and_then(|tr| tr.techs.get(usize::from(*q))))
                .map(|tech| r.name("tech", &tech.key))
                .collect::<Vec<_>>()
                .join(", ");
            let mut size = Vec::new();
            if g.men > 0 {
                size.push(format!("{} homens", g.men));
            }
            if g.tonnage > 0 {
                size.push(format!("{} t", g.tonnage));
            }
            if g.aircraft > 0 {
                size.push(format!("{} aeronaves", g.aircraft));
            }
            if g.cargo_t > 0 {
                size.push(format!("{} t de carga", g.cargo_t));
            }
            if g.yield_kt > 0 {
                size.push(format!("{} kt", g.yield_kt));
            }
            let list = |xs: &[(u16, laplace_schelling::Fixed)]| {
                if xs.is_empty() {
                    "—".to_string()
                } else {
                    xs.iter()
                        .map(|(g, q)| format!("{} {}", good(*g), fixed(*q)))
                        .collect::<Vec<_>>()
                        .join(", ")
                }
            };
            let roles = Role::ALL
                .iter()
                .filter(|role| g.role(**role) > 0)
                .map(|role| format!("{} {}", role_name(*role), g.role(*role)))
                .collect::<Vec<_>>()
                .join(", ");
            let dash = |x: String| if x.is_empty() { "—".to_string() } else { x };
            writeln!(
                s,
                "| {} | {} | {} | {} | {} | {} semanas | {} |",
                gi + 1,
                dash(requires),
                dash(size.join(", ")),
                list(&g.equipment),
                list(&g.upkeep),
                g.training_weeks,
                dash(roles)
            )
            .unwrap();
        }
    }
    s
}

fn readme() -> String {
    let mut s = String::from(HEADER);
    s.push_str("# Referência dos dados\n\nPáginas geradas dos arquivos de `data/` e dos nomes de `assets/i18n/pt-BR/`; o teste `wiki_reference` falha no CI quando estão desatualizadas.\n\n");
    s.push_str("- [Bens](bens.md)\n- [Prédios e métodos](predios.md)\n- [Tecnologias](tecnologias.md)\n- [Leis e efeitos](leis.md)\n- [Movimentos](movimentos.md)\n- [Forças: tipos e gerações](forcas.md)\n\nAs chaves de regra não têm página aqui: `cargo run -p bf-bench --release -- --rules-page` escreve a de hoje.\n");
    s
}

#[test]
fn the_reference_pages_match_the_data() {
    let root = root();
    let r = load();
    let pages = [
        ("README.md", readme()),
        ("bens.md", goods_page(&r)),
        ("predios.md", buildings_page(&r)),
        ("tecnologias.md", techs_page(&r)),
        ("leis.md", laws_page(&r)),
        ("movimentos.md", movements_page(&r)),
        ("forcas.md", forces_page(&r)),
    ];
    let dir = root.join("docs/wiki/referencia");
    let bless = std::env::var_os("BF_BLESS").is_some();
    if bless {
        std::fs::create_dir_all(&dir).unwrap();
    }
    for (file, page) in pages {
        let path = dir.join(file);
        if bless {
            std::fs::write(&path, &page).unwrap();
            continue;
        }
        // Git on Windows may check the pages out with CRLF line ends.
        let old = std::fs::read_to_string(&path)
            .unwrap_or_default()
            .replace("\r\n", "\n");
        if old != page {
            let line = old
                .lines()
                .zip(page.lines())
                .position(|(a, b)| a != b)
                .unwrap_or(old.lines().count().min(page.lines().count()));
            panic!(
                "docs/wiki/referencia/{file} is out of date with the data (first difference at line {}): \
                 run BF_BLESS=1 cargo test -p bf-sim --test wiki_reference",
                line + 1
            );
        }
    }
}
