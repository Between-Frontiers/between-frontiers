//! The rules of the game that can be switched, one row each: its area, its kind, whether
//! `data/rules.ron` ships it on, what it does (for who works on it, in English; for who plays, in
//! Portuguese). The field of [`Switches`], its name, how it is switched on and the page of the rules
//! (`bf-bench --rules-page`) all come from the row.
//!
//! **A new rule is one row here** and its name in one of the two lists of `data/profiles/play.ron`
//! (`docs/rules-together.pt-BR.md`, "Chave nova: o que fazer"). It goes in its area, in alphabetical
//! order, not at the end: two rules added side by side then rarely touch the same line.

use std::fmt::Write as _;

/// Where a rule lives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Area {
    /// Goods, plants, work, money and trade.
    Economy,
    /// People, politics, laws and research.
    Society,
    /// Relations, claims, the table, treaties, colonies and the pressure of history.
    Diplomacy,
    /// Forces, fronts, the war economy, the atom and peace.
    War,
}

impl Area {
    pub const ALL: [Area; 4] = [Area::Economy, Area::Society, Area::Diplomacy, Area::War];

    fn title(self) -> &'static str {
        match self {
            Area::Economy => "Economia",
            Area::Society => "Sociedade",
            Area::Diplomacy => "Diplomacia",
            Area::War => "Guerra",
        }
    }
}

/// What the switch of a rule is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The player chooses it when a campaign starts, alone or through `historical_pressure`. The
    /// switch stays.
    Choice,
    /// Still judged: the calibration, or the owner, may want the world without it.
    Experiment,
    /// On in `rd1` and in `play`, with nobody left who needs it off: the switch is to go, an area
    /// at a time, and the rule to stay.
    Settled,
}

impl Kind {
    fn title(self) -> &'static str {
        match self {
            Kind::Choice => "escolha de quem joga",
            Kind::Experiment => "em prova",
            Kind::Settled => "consolidada",
        }
    }
}

/// A row of the table.
#[derive(Clone, Copy, Debug)]
pub struct Rule {
    pub name: &'static str,
    pub area: Area,
    pub kind: Kind,
    /// On in `data/rules.ron`, by a PR of its own, judged by the world's aggregates against the
    /// reshuffle band of main (`docs/wiki/principios.md`).
    pub ships_on: bool,
    /// What it does for the player, in Portuguese.
    pub text: &'static str,
}

macro_rules! rules {
    ($( $area:ident {
        $( $(#[$doc:meta])* $kind:ident $name:ident = $on:literal, $text:literal; )*
    } )*) => {
        /// Rules that can be switched on, all off by default: a rule enters the main switched off,
        /// with the world's hash unchanged, and a later PR switches it on and is judged on its own.
        /// The values the game starts with are in `data/rules.ron` (`GameData::switches`); a field
        /// missing there is off. `BF_RULES` switches some on over the file when the data load, and
        /// `bf-bench --rule NAME` for a run.
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
        #[serde(default, deny_unknown_fields)]
        pub struct Switches {
            $($( $(#[$doc])* pub $name: bool, )*)*
        }

        /// Every rule, area by area.
        pub const RULES: &[Rule] = &[
            $($( Rule {
                name: stringify!($name),
                area: Area::$area,
                kind: Kind::$kind,
                ships_on: $on,
                text: $text,
            }, )*)*
        ];

        impl Switches {
            /// The names `switch_on` knows, in the order of the table. A slice, not an array: its
            /// length is not part of the type, so two PRs that each add a rule merge without
            /// breaking the build.
            pub const NAMES: &'static [&'static str] = &[ $($( stringify!($name), )*)* ];

            fn field(&mut self, name: &str) -> Option<&mut bool> {
                match name {
                    $($( stringify!($name) => Some(&mut self.$name), )*)*
                    _ => None,
                }
            }
        }
    };
}

rules! {
    Economy {
        /// FN19a, the AI's currency (`econ::gold::AiCurrency`; the owner's FN19a, 2026-12-03): with
        /// `gold_standard`, a country on gold without a player devalues once in its passage through
        /// gold when its unemployment rose over the year and its cover has been below the legal one
        /// for weeks; else, and after it, it leaves by the rule's weeks below the floor.
        /// See `docs/state.pt-BR.md`, `data/economy/gold.ron`.
        Experiment ai_currency = false,
            "No padrão-ouro, o país sem jogador desvaloriza uma vez quando o desemprego sobe em um ano e a cobertura segue abaixo da legal; depois, sai pela regra.";
        /// The annual inflation as a rate a year (`econ::money::weekly_compound`): prices grow by the
        /// weekly rate that compounds to it. Off, a fifty-second of the annual rate a week, which
        /// compounds to more (at the ceiling of 20,000 %, about 10^35 a year: Andorra and
        /// Liechtenstein, 1928–1933). Only the price level and the parity; interest, erosion and the
        /// debts between states keep the fifty-second.
        Experiment annual_rate_compound = false,
            "A inflação anual vale como taxa do ano: os preços sobem por semana o que, composto, dá a taxa anual, e o teto de inflação passa a segurar de fato.";
        /// The price of arrival (`econ::arrival`, docs/trade.pt-BR.md, "O preço de chegada"; with
        /// `trade_by_pair`): the duty of `customs_duties` and, with `exchange_moves_trade`, the
        /// exchange rate enter the price of the goods that cross the border, and a tariff fixed on a
        /// good moves the choice of seller of that good alone. Off: the importers' fund pays the duty
        /// and no price reads it.
        Experiment arrival_price = false,
            "A tarifa e o câmbio entram no preço de quem compra: o importado encarece com a tarifa e com a moeda barata, e quem exporta com a moeda barata recebe mais. A tarifa fixada num bem mexe só na escolha de quem vende esse bem. Desligada, o fundo de investimento do país paga a tarifa e nenhum preço muda. Só age com `trade_by_pair`.";
        /// The external balance moves a floating currency (`econ::exchange`; with `payments_settle`
        /// and `gold_standard`): a deficit weakens it, a surplus strengthens it, and it returns to its
        /// parity in years instead of months. Off: a floating currency reads only the risk premium.
        Experiment balance_moves_exchange = false,
            "O saldo com o exterior mexe na moeda que flutua: o déficit a enfraquece e o superávit a fortalece, e a volta à paridade leva anos. No padrão-ouro ou com controle de câmbio a cotação não muda. Só age com `payments_settle` e `gold_standard`.";
        /// OF1 (`data/economy/buildings.ron`, `under_switch`): a level of banks and offices makes six
        /// times the finance with the same staff, so banks employ the share of the people the 1925
        /// censuses find in them. Off: the staff the catalogue always had.
        Experiment bank_output_by_census = false,
            "Cada banco ou escritório faz seis vezes mais serviço financeiro com a mesma equipe, e os bancos de 1925 empregam a parcela da gente que os censos da época contavam neles, perto de 3 % nos Estados Unidos. Desligada, eles empregam gente demais.";
        /// C3a, the banking laws (`data/politics/laws.ron`, group `banking`): a country may insure
        /// its banks' deposits; insured, its households do not run on the banks
        /// (`econ::confidence`). Every country of 1925 holds the first law (no insurance); the player
        /// enacts the other with `SetLaw`, the AI when the movement for it grows. Read at load (the
        /// group, its laws and the movement leave the catalogue) and with the rules. Off: main's
        /// politics.
        Settled banking_law = false,
            "Um grupo de leis bancárias: o país pode garantir os depósitos dos bancos. Em 1925 nenhum país garante; com a garantia, o medo das famílias não vira corrida aos bancos. O jogador muda a lei na tela de leis, e a IA a muda quando o movimento pela garantia cresce.";
        /// Tier 1 (food, fuel, clothes, a roof) is met as far as its own goods were found
        /// (docs/population.pt-BR.md, "Fome é falta da camada 1"). Off: by what was found of the
        /// whole basket, so that a shortage of banking or of services kills as hunger does.
        Settled basics_by_own_goods = false,
            "Comida, combustível, roupa e moradia contam como atendidos pelo que a família achou desses bens. Desligada, a falta de qualquer outra coisa, como banco ou serviço, conta como fome e encurta a vida.";
        /// Protect wages and existing commitments before discretionary spending.
        Experiment budget_classes = false,
            "O Tesouro corta obras novas e compras extras antes das compras normais, reduz o ritmo das obras em andamento e só então atrasa salários. O mesmo limite de déficit vale para compras e obras.";
        /// EF1 (`econ::last_plant`): a country with no building trade left raises its first builder
        /// from materials and hands, which the fund pays month by month. Off: the builder waits for
        /// construction points nobody makes, and nothing is ever built there again.
        Settled builder_from_goods = false,
            "País sem nenhuma construtora ergue a primeira só com materiais e mão de obra, que o fundo paga mês a mês durante meio ano; desligada, a obra espera uma construção que ninguém faz, e nada mais se constrói no país.";
        /// The brake on capital across borders (step 5 of docs/foreign-capital.pt-BR.md, PR #174):
        /// a fund sends abroad at most `ABROAD_CAP_BRAKED` of what it has left at home in a month, a
        /// host takes at most `MAX_INFLOW_BRAKED` of its GDP in a year, and a host whose room of the
        /// month does not take one level of a kind is no destination for it. Needs `foreign_flow`;
        /// off, the caps of step 3.
        Experiment capital_brake = false,
            "O dinheiro que vai construir fábricas no exterior tem freio: cada fundo manda para fora no máximo um quinto do que sobrou em casa no mês, e cada país recebe no máximo 2 % do PIB por ano. Precisa da chave `foreign_flow`.";
        /// What leaves a fund follows the gap in return (docs/foreign-capital.pt-BR.md, section 14):
        /// in place of `ABROAD_CAP_BRAKED` of the month's leftover, a fund sends abroad its free money
        /// (before the works at home) times `foreign_capital::by_gap_share`, at most the cash the
        /// works at home did not spend, works waiting or not. Needs `foreign_flow`; off, the
        /// leftover rule of step 3 (or 5, with the brake).
        Experiment capital_by_gap = false,
            "O dinheiro que sai de um fundo para fábricas no exterior segue a diferença de retorno: em vez de um quinto do que sobrou em casa no mês, sai até 5 % do dinheiro livre do fundo, mais quanto maior a vantagem do melhor lugar de fora sobre o retorno de casa, e nunca mais do que o caixa que as obras de casa não gastaram. Precisa da chave `foreign_flow`.";
        /// Capital that follows interest, and capital controls (`econ::capital`,
        /// docs/state.pt-BR.md, gold standard slice 4, PO5): each country's savers hold private
        /// claims abroad, long and short, spread by the expected return of each country (its rate,
        /// its expected depreciation, the risk of its parity) against their own, moved gradually;
        /// the flows go through settlement and the reserves; capital controls close a country's
        /// financial account. Needs `payments_settle`; off, only government bonds cross borders.
        /// See `data/economy/capital.ron`.
        Experiment capital_follows_rate = false,
            "O capital privado vai para onde o juro rende mais, e o país pode fechar a conta de capital (controle de capital). Precisa da liquidação em reservas.";
        /// The owners' payout of a foreign plant stays in the host (docs/foreign-capital.pt-BR.md,
        /// section 11): of a foreign plant's profit, the share a domestic plant pays its owners
        /// (`econ::PAYOUT`) goes to the host's capitalists, and the foreign owner takes the rest
        /// (`foreign_capital::LOCAL_PAYOUT_OWNER_SHARE`), remitted or kept as today; a fund weighs a
        /// site by that share, against its return at home scaled the same way. Needs `foreign_flow`; off, the owner takes the whole profit.
        Experiment capital_local_payout = false,
            "O lucro de uma fábrica estrangeira se divide como o de uma nacional: a parte que vai para os donos (75 %) fica com os capitalistas do país onde ela está, e o dono estrangeiro leva o resto (25 %), que manda para casa ou reinveste. Precisa da chave `foreign_flow`.";
        /// TC1, the caps by type bind the conversions (`war::arms::CapRoom`, docs/war.pt-BR.md, "O
        /// teto na conversão"): the yearly conversions and the modernization of any country stop at
        /// a cap its government did not confirm passing, and a land type counts as armour only in
        /// the generations with armoured vehicles (TC1a). Needs `arms_by_type`. Off: only the orders
        /// are cut, and the infantry on lorries counts as tanks.
        Experiment caps_bind_conversions = false,
            "Com os tetos por tipo de arma, a conversão anual da infantaria e a modernização também param no teto do tratado, em qualquer país, a não ser que o governo tenha confirmado que passa dele, às claras ou em segredo; e a infantaria em caminhões deixa de contar como blindado. Precisa de `arms_by_type`. Desligada, só a encomenda é cortada, e a Alemanha quebra Versalhes sem ninguém ter decidido.";
        /// DT1, the central bank by cause (`econ::bank`, docs/state.pt-BR.md): a bank is autonomous
        /// while its country is on gold, after an inflation above 20 % a year that fell, or after
        /// twelve years with most neighbours autonomous; leaving gold with no other door open, or a
        /// war, gives it back to the treasury. Off: every bank turns autonomous in 1990 or after a
        /// year above 200 %, and stays so.
        Experiment central_bank_by_cause = false,
            "O banco central fica autônomo por três motivos, conferidos todo janeiro: o país está no padrão-ouro; a inflação passou de 20 % ao ano e caiu; ou a maioria dos vizinhos tem banco autônomo há doze anos. Quem sai do ouro sem outro motivo, ou entra em guerra, volta a responder ao Tesouro. Desligada, todo banco fica autônomo em 1990, ou depois de um ano acima de 200 %.";
        /// The computer as a gain in efficiency (`MethodDef::switch`, docs/research.pt-BR.md): the
        /// laboratory and the university get methods that use computers and make more research and
        /// teaching per worker (with the electronic computer, the personal computer and deep
        /// learning), and those technologies lose their own effect on research, so the gain comes
        /// through the methods. A country without computers keeps researching with the old methods.
        /// Acts when the data load. Off: the methods are not in the catalogue.
        Experiment computer_efficiency = false,
            "O computador rende mais por pessoa: laboratórios e universidades ganham métodos com computador, e, com a capacidade fiscal, cada servidor arrecada mais.";
        /// C3, the confidence (`econ::confidence`, `docs/confidence.pt-BR.md`): investors', banks'
        /// and households' confidence per market, rising slowly in calm and falling at once with a
        /// loss, a panic past a threshold that fragility lowers, the bank run without deposit
        /// insurance or a lender of last resort, and the contagion through debts; it moves the
        /// hurdle, the banks' lending, the bonds the households buy, the savings lent abroad and the
        /// precautionary saving. Off: none of them moves.
        /// See `data/economy/confidence.ron`.
        Experiment confidence = false,
            "A confiança de investidores, bancos e famílias de cada país sobe devagar na calmaria e cai de uma vez com a perda; com fragilidade alta uma perda pequena dá pânico, sem seguro de depósito nem emprestador de última instância vem a corrida bancária, e o pânico passa pelas dívidas aos outros países. Mexe na taxa mínima da obra, no crédito dos bancos e na poupança de precaução.";
        /// The confidence's dead band (`econ::confidence`, `docs/confidence.pt-BR.md`, "A faixa
        /// morta"): a month's loss up to `deadband` of `data/economy/confidence.ron` takes no
        /// confidence away, and above it only the excess does, so a small fall of profit or a point of
        /// unemployment is the cycle's noise, not a panic. Needs `confidence`. Off: every loss counts
        /// whole.
        Experiment confidence_deadband = false,
            "Uma perda pequena, como lucro até 5 % abaixo da tendência ou desemprego pouco acima do normal, é ruído do ciclo e não tira confiança; acima disso só o que passa da faixa conta, e a queda começa pequena.";
        /// The loop of the committed fund (`docs/economy.pt-BR.md`, "A causa medida"): the money a
        /// fund already promised counts the construction goods at base price, not at today's, and a
        /// maker of a construction good the market is short of is not held back by it, so a good
        /// that runs short no longer stops every new work, the maker's own included. Off: as before.
        Settled construction_loop_fix = false,
            "Quando falta um bem de construção, o dinheiro já prometido às obras é contado a preço-base, e a fábrica que faz o bem em falta pode ser ampliada mesmo assim: a falta de um bem não para mais todas as obras novas.";
        /// The debtors' panic weighs by the creditor's loans (`econ::confidence::links`,
        /// `docs/confidence.pt-BR.md`, "O contágio pelo tamanho do empréstimo"): each debtor pulls its
        /// creditor by its part of what the creditor lent, so all of them together pull as one whole
        /// at most, and with `contagion_pull` no month takes a country below the most frightened of
        /// those it is linked to. Needs `confidence`. Off: each debtor weighs by the part of its own
        /// debts, and the creditor of many countries falls below all of them.
        Experiment contagion_by_loans = false,
            "O medo dos devedores pesa sobre o credor conforme a parte de cada um no que o credor emprestou. Desligada, cada devedor pesa conforme a parte das próprias dívidas, sem teto na soma, e quem emprestou a muitos países cai abaixo de todos eles.";
        /// The confidence's contagion pulls toward the lower level (`econ::confidence::step_with`,
        /// `docs/confidence.pt-BR.md`, "O contágio que prende em −1000"): a market moves toward the
        /// confidence of its creditors, its debtors and the world's mean when they lie below its own,
        /// by the same weights. Needs `confidence`. Off: the contagion adds their level every month,
        /// and a world all at −1000 stays there.
        Experiment contagion_pull = false,
            "O pânico dos outros países puxa a confiança dos investidores para o nível deles, em vez de somar o nível deles todo mês: um mundo inteiro em pânico volta na calmaria, em vez de ficar preso no fundo.";
        /// FX1 (`economy::BuildingDef::capital_years`, docs/economy.pt-BR.md, "O custo da obra por
        /// prédio"): a new level costs the years of its value added that its own trade ties up. Off:
        /// three years for every building.
        /// See `buildings.ron`.
        Experiment cost_by_building = false,
            "Cada prédio novo custa o capital que o ramo dele prende: a loja e a confecção ficam baratas, a ferrovia, a usina e a moradia ficam caras. Desligada, todo prédio custa três anos do valor que adiciona.";
        /// Customs duties (`econ::customs`, docs/trade.pt-BR.md, section 13): the tariff is
        /// collected by the treasury and makes imports dearer, and the 1925 rate of each country
        /// comes from `diplomacy.ron`, each by its datum in `purchases.ron` (`trade.customs`).
        /// Needs `trade_by_pair`. Off: the tariff only weighs on the choice between sellers.
        Settled customs_duties = false,
            "O imposto de importação vai para o Tesouro e encarece o que vem de fora.";
        /// A treasury in arrears defaults only when it owes abroad at least a tenth of a year's
        /// revenue (`econ::money::settle_week`, docs/state.pt-BR.md). Off: any debt abroad is
        /// enough, however small.
        Experiment default_needs_debt = false,
            "O governo com o caixa devendo mais de um quarto da receita anual só dá calote se dever ao exterior pelo menos um décimo dessa receita (valor de desenho). Desligada, qualquer dívida externa basta, por menor que seja.";
        /// The exchange rate moves trade (`econ::exchange`, docs/trade.pt-BR.md, "O câmbio e o
        /// comércio"; with `trade_by_pair`): a cheap currency offers more abroad and looks
        /// cheaper to its buyers, a dear one the other way, over about a year. Off: the
        /// exchange rate changes no trade.
        Experiment exchange_moves_trade = false,
            "O câmbio mexe no comércio: com a moeda barata o país vende mais lá fora; com a moeda cara, menos. O efeito leva cerca de um ano. Só age com `trade_by_pair`.";
        /// TR1 (`econ::yearly`, docs/trades-1925.pt-BR.md): a farm that weighs a machine counts as
        /// saved only the hands it pays: its peasants eat whether they work or not. Off: every hand
        /// a machine replaces counts as a wage saved.
        Experiment family_hours_unpaid = false,
            "Ao pesar a troca por máquina, a fazenda só conta como economia a mão de obra que ela paga: a família camponesa come trabalhando ou não. Desligada, cada pessoa que a máquina substitui conta como um salário poupado.";
        /// GT2 (`econ::setup`, `econ::farm_land`, docs/land-people.pt-BR.md, "A fazenda de 1925 pela
        /// terra (GT2)"): in 1925 whoever works the land has a farm, and each state's cropland is
        /// shared among them, so a level holds little land where hands are many. The harvest of each
        /// country then follows from its hands, its land and its output. Off: most of the poor
        /// countries' peasants are set aside by income, and every level holds the same land.
        Experiment farm_by_land = false,
            "Em 1925, quem trabalha na terra tem fazenda, e a lavoura do estado é repartida entre eles: onde há muita gente, cada nível tem pouca terra e colhe pouco. Muda o mapa de 1925 e só vale para partida nova. Desligada, a maior parte dos camponeses dos países pobres começa fora das fazendas, e todo nível tem a mesma terra.";
        /// OF1 (`econ::yearly`): the farms' own productivity of 1925 (`farm_productivity_seed`)
        /// closes on the rest of the economy's by the share of the state's farms that work with
        /// machines or fertilizer. Off: the gap of 1925 stays for good.
        Experiment farm_gap_closes = false,
            "O atraso da fazenda de 1925 diminui a cada ano, conforme as fazendas do estado passam a usar máquina ou adubo. Precisa da chave `farm_productivity_seed`. Desligada, o atraso fica o século todo.";
        /// GT5 (`econ::monthly::put_back`, docs/land-people.pt-BR.md, "A fazenda gasta que volta
        /// (GT5)"): where the farms share the state's land (`farm_by_land`), a farm short of levels on
        /// its open land puts up a twelfth of them a month, within the fund's money and the peasants
        /// without a farm. Off: one level a month, whatever wore out.
        Experiment farm_levels_put_back = false,
            "A fazenda que se gastou volta mais depressa: a cada mês, até um doze avos dos níveis que faltam na terra já aberta, se houver dinheiro para obras e camponeses sem fazenda. Só age com `farm_by_land`. Desligada, abre no máximo um nível de cada tipo por mês em cada estado.";
        /// OF1 (`econ::setup`, docs/trades-1925.pt-BR.md): each country's farms start with the
        /// productivity that employs its farm workers of 1925 (`tools/initial/workforce.csv`), and the
        /// rest of its economy makes up the GDP. Off: farms are as productive as everything else.
        Experiment farm_productivity_seed = false,
            "Em 1925 a fazenda de cada país produz por trabalhador o que ocupa a gente que o censo contava na agricultura; o resto da economia completa o PIB. Desligada, a fazenda rende tanto quanto a fábrica e emprega gente de menos.";
        /// GT1 (`econ::farm_pay`, docs/land-people.pt-BR.md, "O salário do campo (GT1)"): a farm
        /// weighs its methods, to switch and for a new level, with what the land pays in the country
        /// over the last year, not with the average pay that counts the towns. Pays nobody more or
        /// less. Off: the country's average, for every plant.
        Experiment farm_wage_picks_method = false,
            "A fazenda escolhe o método, na troca e no nível novo, pelo que o campo pagou no país no último ano, e não pelo salário médio, que conta também a cidade. Não muda o que ninguém recebe. Desligada, toda fábrica e fazenda usa a média do país.";
        /// Fear keeps money (`docs/confidence.pt-BR.md`, "A contração da demanda de 1929"): the
        /// precautionary saving stays with the households instead of going to the investment fund the
        /// same week, and the investors' fear holds back the fund's money for new works and methods.
        /// Needs `confidence`. Off: a panic builds more.
        Experiment fear_keeps_money = false,
            "Com medo, a família guarda a poupança extra em vez de mandá-la ao fundo de investimento, e o investidor segura o dinheiro do fundo: o pânico derruba a venda e a obra em vez de virar mais obra. O dinheiro volta ao consumo e à obra aos poucos, conforme a confiança volta.";
        /// Fear leaves some works (`docs/confidence.pt-BR.md`, "O pânico deixa parte da obra"): in full
        /// panic the investment fund still opens a part of its free money to new works, new methods and
        /// power lines (`works_in_fear`, `data/economy/confidence.ron`). Needs `fear_keeps_money`.
        /// Off: at −1000 the fund opens nothing.
        Experiment fear_leaves_some_works = false,
            "Mesmo em pânico, o investidor ainda libera para obra nova cerca de um terço do dinheiro parado do fundo a cada mês. Desligada, no fundo da confiança o fundo não abre obra nenhuma. Só age com `fear_keeps_money`.";
        /// A country without states has no fear (`econ::confidence::stateless`, `docs/confidence.pt-BR.md`,
        /// "O país que perdeu o último estado"): it pulls no other country, and its confidence, its
        /// shares and their mood rest at the start until it has a state again. Needs `confidence`.
        /// Off: its empty market stays in panic and goes on frightening those who lent to it or owe it.
        Experiment fear_needs_states = false,
            "O país que perdeu o último estado não assusta mais ninguém, e a confiança dele fica no neutro; se voltar a ter estado, recomeça daí. Desligada, o mercado vazio segue em pânico para sempre e puxa para baixo quem lhe emprestou ou lhe deve.";
        /// FR1 (`econ::setup::first_levels`, docs/rounding.pt-BR.md, "Os níveis que o arredondamento
        /// perdia (FR1)"): in 1925, where rounding country by country leaves less than half of the
        /// factories the world asks for of a traded good, their sum is rounded and shared by largest
        /// remainder. Changes the map of 1925. Off: each country rounds on its own, and a good that
        /// every country asks a fraction of a factory for starts with none.
        Experiment first_levels_by_remainder = false,
            "Em 1925, quando arredondar país por país deixa menos de metade das fábricas que o mundo pede de um bem comerciável, a soma do mundo é arredondada e repartida pelos países com a maior fração. É o caso do adubo. Muda o mapa de 1925 e só vale para partida nova. Desligada, cada país arredonda sozinho, e um bem de que todos pedem só uma fração de fábrica começa quase sem nenhuma.";
        /// The servants' capacity to collect (`econ::levers::collection`, owner's decision O1): a
        /// region with fewer servants than the rule asks for collects that much less tax.
        /// See `docs/state.pt-BR.md`.
        Experiment fiscal_capacity = false,
            "Um Estado com menos servidores do que precisa arrecada menos imposto.";
        /// The method the government fixes for a building kind (`econ::industry`, owner's decisions
        /// M1 and M2): every plant of the kind in the country moves to it at the yearly switch and
        /// new plants are built with it; never under `laissez_faire`. Off: the market chooses.
        Experiment fixed_methods = false,
            "O governo fixa o método de produção de um tipo de prédio no país, fora do laissez-faire.";
        /// The contract and the expropriation of foreign plants, and the colony's plants that stay
        /// the old metropole's at independence (`foreign_stakes::january`, `colonial_stakes`,
        /// docs/foreign-capital.pt-BR.md, step 4a).
        Experiment foreign_contract = false,
            "As fábricas de uma colônia continuam da antiga metrópole na independência, e o país que fecha o capital estrangeiro estatiza as de fora.";
        /// Capital crosses borders (`econ::monthly::abroad`, docs/foreign-capital.pt-BR.md): the
        /// funds build abroad with what they have left at home; the stakes and the weekly
        /// remittance follow from what they build.
        Experiment foreign_flow = false,
            "O dinheiro que sobra em casa constrói fábricas no exterior, e o lucro delas volta ao dono.";
        /// Technique through the foreign plant (`docs/foreign-capital.pt-BR.md`, C5): imitation and
        /// diffusion of a technology run faster where foreign owners hold the levels it serves.
        Experiment foreign_technique = false,
            "A técnica se espalha mais depressa onde há fábricas de donos estrangeiros.";
        /// The gold standard's regimes and rule (`econ::gold`, docs/state.pt-BR.md, gold standard
        /// slice 3): who is on gold in 1925 and at what parity (`data/economy/gold.ron`), the cover
        /// rule that raises the rate and withdraws money, exits by the floor and by contagion,
        /// returns by the AI's rule, and the loss of who holds a falling currency. Needs
        /// `payments_settle`; off (or without it) every currency floats as before.
        Settled gold_standard = false,
            "O padrão-ouro: quem está no ouro segura a paridade com os juros e as reservas, e sai quando a cobertura não dá.";
        /// The method switches spread over the year (`docs/confidence.pt-BR.md`, "O gargalo de
        /// ferramentas"): each month a twelfth of the regions looks at its methods and pays the
        /// switches from what the fund has free that month, instead of every plant on 1 January
        /// with the whole free fund at once. Off: as before.
        Settled gradual_switches = false,
            "A troca de método das fábricas se espalha pelo ano: a cada mês um doze avos das regiões revê seus métodos e paga a troca com o que o fundo tem livre naquele mês, em vez de todas em 1º de janeiro com o fundo livre inteiro de uma vez.";
        /// GT5 (`econ::yearly::kept_by_family`, same section): a farm level worked by hand does not
        /// wear out, for the family keeps it up; one with machines does. It still closes when it
        /// loses money. Off: every private level loses 1.5 % a year.
        Experiment hand_farms_last = false,
            "A fazenda tocada à mão não se gasta com o tempo: a família a mantém com o próprio trabalho. A que usa máquinas continua se gastando, e a que dá prejuízo continua fechando. Desligada, toda fazenda perde 1,5 % dos níveis por ano, como a fábrica.";
        /// HS1 (docs/land-people.pt-BR.md, section 5): where few mothers went to school, hospitals
        /// free 23 % of the medicine that does not arrive by campaigns, and schooling the rest. Off:
        /// either of the two frees it all.
        Experiment hospital_needs_school = false,
            "Onde poucas mães foram à escola, o hospital sozinho libera 23 % do remédio que não chega por campanha, e a escola libera o resto. A fonte é fraca: dois povoados da Nigéria, lidos de segunda mão. Desligada, basta um dos dois para liberar tudo.";
        /// The host's risk grows with its foreign share (docs/foreign-capital.pt-BR.md, section
        /// 14): a fund asks of a site `foreign_capital::host_share_premium` more yearly return, the
        /// host's foreign levels over all its levels times `HOST_SHARE_PREMIUM`, in the same term as
        /// the premium for past expropriations. Needs `foreign_flow`; off, no premium.
        Experiment host_share_risk = false,
            "O risco de investir num país cresce com a parte das fábricas dele que já é de donos estrangeiros: o fundo pede de um lugar ali 0,15 × essa parte a mais de retorno por ano, no mesmo termo do risco de expropriação. Precisa da chave `foreign_flow`.";
        /// The household fuel the countryside gathered (`econ::biomass`, `data/economy/biomass.ron`):
        /// rural households buy only the part of their fuel they did not gather (firewood, dung,
        /// straw), each country's 1925 share falling as it grows richer. Acts on the week and when
        /// the world is made (`GameData::new_world`). Off: every household buys all its fuel.
        /// See `docs/trade.pt-BR.md`.
        Experiment household_biomass = false,
            "As famílias do campo colhem a própria lenha, esterco e palha e compram só o resto do combustível.";
        /// MT1 a (`economy::UpkeepRules::spare_ceiling_loose`, docs/economy.pt-BR.md, "A manutenção
        /// como reposição"): households spend what is left of their income after saving, whatever
        /// multiple of their needs it reaches. Off: what is above `spare_ceiling` times the upper
        /// needs goes to the investment fund.
        /// See `purchases.ron`.
        Settled households_spend_spare = false,
            "As famílias gastam tudo o que não poupam, por mais que passe das necessidades delas. Desligada, o que passa de 120 vezes o custo do conforto e do luxo vai para o fundo de investimento do país.";
        /// OF1 (`econ::setup`): the country's jobs of 1925 leave 5 % without work; the roof on a
        /// state's jobs only spreads them. Off: the roof also limits the country's jobs.
        Experiment jobs_beyond_town_room = false,
            "Em 1925 cada país começa com 5 % da gente sem trabalho; o teto de empregos por estado só os espalha. Desligada, o teto também corta empregos do país, e os países ricos começam com um sexto da gente parada.";
        /// Jobs follow use (`econ::monthly::LAYOFF_PER_MONTH`): a plant that sells less than it
        /// could make lays off part of its crew each month. Off, every level employs its full crew
        /// whatever it sells.
        Experiment jobs_follow_use = false,
            "A fábrica que vende menos do que pode fazer demite parte da equipe a cada mês.";
        /// The laid off wait for a job (`econ::monthly::Labour::laid_off_wait`,
        /// docs/depression.pt-BR.md, "O demitido espera"): a plant keeps its whole crew down to 90 %
        /// of use, and whoever it lays off does no street work, and counts as unemployed, until a
        /// plant hires again or, 4 % a month, until the street is what he does. Needs
        /// `jobs_follow_use`; without it, nothing happens. Off: the laid off are on the street the
        /// same month.
        Experiment laid_off_wait = false,
            "A fábrica só começa a demitir abaixo de 90 % de uso, e o demitido fica sem trabalho, contado como desempregado, até uma fábrica contratar de novo; a cada mês, 4 % dos que esperam desistem e vão para o trabalho de rua. Precisa da chave `jobs_follow_use`. Desligada, o demitido já está na rua no mesmo mês.";
        /// EF1 (`econ::last_plant`, docs/economy.pt-BR.md, "A última fábrica de um tipo"): each
        /// January the country's fund pays, in goods and building work, for the year's wear of its last
        /// level of a kind while it earns; the part not paid wears out. Off: a single level is gone
        /// 67 Januaries after it was built, however well it pays.
        Experiment last_plant_upkeep = false,
            "Todo janeiro o fundo do país paga, em bens e em obra, o desgaste do ano do último nível de cada tipo de fábrica enquanto ele dá lucro, e o que não paga se gasta; desligada, um nível único some inteiro 67 anos depois de feito.";
        /// The mood of the share market (`econ::mood`, `docs/confidence.pt-BR.md`, "O humor"): how
        /// many buyers are hopeful and how many afraid, by the news, by the other countries and by
        /// the majority, which weighs more after a fright. It adds to what moves the price of the
        /// shares and to nothing else. Needs `share_market`. Off: only the last year's gains and the
        /// loans move the price.
        /// See `data/economy/mood.ron`.
        Experiment market_mood = false,
            "Quem compra ação tem humor: esperança ou medo, conforme a alta do ano, o lucro das fábricas, os outros países e a maioria. Depois de um susto a maioria pesa mais, e medo gera medo, até o susto passar. O humor só empurra o preço da ação. Precisa da chave `share_market`. Desligada, só a alta do último ano e o crédito movem o preço.";
        /// CG1 (a) (docs/capital-goods.pt-BR.md): the state's purchases, the construction goods and
        /// the upkeep are sought abroad with the plants' and households' orders. Off: they join the
        /// demand after trade, and a shortage of tools for the works is never imported.
        Experiment market_orders_trade = false,
            "O que o Estado compra, os bens das obras e a manutenção do capital entram na procura do comércio com as encomendas das fábricas e das famílias: a falta de ferramentas e máquinas das obras passa a ser procurada lá fora.";
        /// Stocks by market (`econ::stock`, owner's decision U4): a storable good that finds no
        /// buyer is kept, up to some weeks of the market's output, and offered again with the next
        /// week's; its price does not fall below a floor. Off: what is not sold is lost.
        /// See `data/economy/goods.ron`.
        Experiment market_stock = false,
            "O bem estocável que não acha comprador fica guardado no mercado e volta à venda depois.";
        /// CZ1 (`research::UnderSwitch`, same document, "A obra mecanizada e a técnica"): mechanized
        /// construction waits for the technology that lists it. Off: any builder may take it up from
        /// 1925 on.
        /// See `research/technologies.ron`.
        Experiment mechanized_works_by_technology = false,
            "A obra mecanizada espera uma técnica do pós-guerra, a mineração a céu aberto. Desligada, qualquer construtora pode adotá-la desde 1925.";
        /// CG1 (b) (docs/capital-goods.pt-BR.md): a method with an input bought below half stays
        /// usable for a new plant or a switch while its short inputs would cost it at most a
        /// twentieth of its output, each by its share in the value of the output, as the week cuts a
        /// running plant. Off: refused at any input bought below half.
        Experiment method_by_input_loss = false,
            "O método com insumo comprado abaixo da metade deixa de ser recusado quando a falta dos insumos custaria até um vigésimo da produção, cada insumo pela sua parte no valor do que a fábrica faz (valor de desenho): a falta de ferramentas não barra mais a construção.";
        /// `econ::monthly::family_at_hand` (docs/trades-1925.pt-BR.md): a new farm level picks its
        /// method by the account of `family_hours_unpaid`, with the idle peasants of the state as its
        /// family. Needs `family_hours_unpaid`. Off: every hand of a new level costs a wage.
        Experiment new_level_family_hours = false,
            "A fazenda nova escolhe o método pela conta da `family_hours_unpaid`: não conta salário para os camponeses parados que vão trabalhar nela. Só age com aquela chave.";
        /// What a nuclear plant costs to build (`Method::capital` of the power plant,
        /// docs/economy.pt-BR.md, "Capital por método"): 6.5 times a coal plant's level. The choice of a
        /// new plant weighs it, private or of the state; a plant that stands does not. Read at load.
        /// Off: a level costs the same whatever its method.
        /// See `data/economy/buildings.ron`.
        Experiment nuclear_capital = false,
            "Preço da usina nuclear: um nível nuclear custa 6,5 vezes o de carvão e gera 3,3 vezes mais eletricidade. A empresa privada pesa esse custo ao escolher o que erguer, e o Estado o paga na obra. Usina que já está em pé compara o lucro cheio, porque a obra já foi paga. Desligada, um nível custa o mesmo em qualquer método.";
        /// The opening at rest (`econ::opening`, docs/confidence.pt-BR.md, "A abertura em repouso"):
        /// the investment fund and the works under way of 1 January 1925 at the level the rules
        /// hold, and the plants sized for the works, the private debt's service, the central bank's
        /// new money and what households spend of their savings. Off: as before, a fund that spends
        /// all it receives on upkeep and no work under way, whose boom of works and its end lower
        /// the profits of 1925.
        Experiment opening_at_rest = false,
            "O mundo começa em 1925 com as obras e o fundo de investimento já no ritmo que as regras mantêm, em vez de abrir com um surto de obras que logo acaba.";
        /// The method the government fixes takes effect every week (`econ::yearly::OrderedMethods`,
        /// docs/economy.pt-BR.md, "Método fixado na segunda-feira"): on Mondays the plants that do not run
        /// it start to switch, at the same price and from the same fund, from the first year on. The
        /// owners' own switches stay in their state's month. Needs `gradual_switches` and
        /// `fixed_methods`. Off: a fixed method waits for its state's month, up to a year.
        Experiment orders_on_monday = false,
            "Método fixado na segunda-feira: as fábricas que não usam o método que o governo fixou começam a trocar na segunda-feira seguinte à ordem, em todos os estados, desde 1925. O preço e o fundo que paga são os mesmos, e o que o fundo não paga numa semana é pedido de novo na outra. A troca que os donos decidem continua no mês do estado. Precisa da troca de método espalhada pelo ano e do método fixado pelo governo. Desligada, a ordem espera o mês do estado, até um ano.";
        /// RC1 (`econ::week::own_food_value`, docs/peasant-income.pt-BR.md, "A comida própria conta
        /// (RC1)"): the food a family grows and eats is income, at base prices: on the state's screen
        /// and in the fall of the farm income `lost_living` reads. It changes no purchase, tax or
        /// GDP. Off: only money counts, and a family that loses its farm but eats from its plot
        /// looks almost without income.
        Experiment own_food_is_income = false,
            "A comida que a família planta para si conta como renda, a preço de 1925: na tela do estado e na conta de quem perdeu o sustento no campo (chave `lost_living`). Nenhuma compra, imposto ou PIB muda. Desligada, só o dinheiro conta.";
        /// The lock of the own input (`docs/confidence.pt-BR.md`, "O gargalo de ferramentas"): a
        /// method is refused when the market buys less than half of what it asks of an input; with
        /// this, an input the method also makes does not count, so the tool works that use tools
        /// can still be built and switched to when tools run short. Off: as before.
        Settled own_input_fix = false,
            "Um método não fica proibido por falta de um insumo que ele mesmo produz: quando faltam ferramentas, a fábrica de ferramentas, que usa ferramentas, ainda pode ser construída e adotada.";
        /// The peasant on a plot of his own is at work (`polity::measure::tillers`,
        /// docs/politics.pt-BR.md, "A roça própria é trabalho"): the `unemployment` the movements
        /// read leaves out the peasants the free open land feeds, and takes in the town's labourers
        /// no plant employs, who live off street work. Only politics: the confidence, the AI's
        /// currency, the history and the agendas read `econ::gold::unemployment` as before. Off:
        /// every peasant is unemployed and nobody on the street is.
        Experiment own_plot_is_work = false,
            "Na política, o camponês que vive da própria roça deixa de contar como desempregado, e o operário que nenhuma fábrica emprega e vive de bicos na rua passa a contar; o camponês sem terra continua na conta. Só os movimentos leem essa conta. Desligada, todo camponês fora das fazendas conta como desempregado, e quem vive de bicos, não.";
        /// Settlement in money and reserves (`econ::payments::settle`, docs/state.pt-BR.md, gold
        /// standard slice 2): each week goods and services move between the pools, the balance
        /// moves the reserves (gold and foreign exchange, from the 1925 stocks of
        /// `data/economy/reserves.ron`), and new gold from the mines joins them. Off: trade moves no
        /// money between countries and nobody holds reserves.
        Settled payments_settle = false,
            "O comércio e os pagamentos entre países mexem nas reservas de cada banco central.";
        /// The peace dividend (the owner's DP1, `econ::public::DividendRule`): what the military
        /// share the government fixed is below the rule's weight is not spent on the civilian goods;
        /// part lowers the taxes, the rest stays in the treasury for the public works. Off: the
        /// civilian goods take the cut.
        /// See `data/economy/dividend.ron`.
        Experiment peace_dividend = false,
            "Quando o gasto militar cai, o dinheiro que sobra não vai à compra de bens do Estado: parte vira obras públicas e parte vira imposto menor, pela lei de propriedade do país, enquanto a queda é recente.";
        /// The sea port only in a state with a sea coast (`econ::public::level_ceiling`,
        /// docs/infrastructure.pt-BR.md, "Quem constrói"): the investor, the foreign firm and the
        /// state build none inland. A port already there stays. Off: the coast counts only in 1925.
        Experiment port_needs_coast = false,
            "Porto só se constrói em estado com costa de mar, seja da empresa do país, da estrangeira ou do Estado. O porto que já existe fica. Desligada, a costa só conta em 1925, e país sem mar, como a Suíça e a Hungria, chega a abrir porto.";
        /// Power lines (`econ::power_lines`, docs/infrastructure.pt-BR.md, "Linhas de energia"): power
        /// crosses a border only by a line, which carries so much and loses a part, and the national
        /// grid opens a better line. Read at load. Off: half of a state's spare power reaches its
        /// neighbours for free, and the national grid makes it flow across the whole country.
        /// See `data/economy/power_lines.ron`.
        Experiment power_lines = false,
            "A energia só passa de um estado a outro por uma linha, que leva até certo tanto por semana e perde uma parte no caminho. A rede nacional deixa de ligar o país inteiro de graça e passa a permitir uma linha melhor. Uma linha cortada pela frente ou por uma fronteira nova para, e volta quando os dois lados estão na mesma mão. O fundo de investimento ergue as linhas que rendem o que ele exige; o governo, as que saem mais baratas do que uma usina; o jogador pede as que quiser.";
        /// C2, private debt as a stock (`econ::private_debt`, `docs/confidence.pt-BR.md`): what the
        /// banks lend the investment fund out of the idle savings is a loan with interest (the bond's
        /// rate plus a bank premium) and a term, paid back to the savers; nominal, so deflation
        /// raises it. Off: the lending is a flow that leaves no trace.
        /// See `data/economy/private_debt.ron`.
        Experiment private_debt = false,
            "O que os bancos emprestam ao fundo de investimento vira dívida, com juro e prazo, que o fundo paga de volta aos poupadores; a deflação aumenta o peso dela. Cada país começa 1925 com uma dívida que cresce com a renda por pessoa.";
        /// Radium (U4, docs/war.pt-BR.md, "Passo 3"): the uranium mines work for radium, which the
        /// hospitals take, and the uranium comes out as a by-product. Read at load: off, the good
        /// and its place in the methods are left out of the catalogue, which is then main's.
        Experiment radium = false,
            "As minas de urânio trabalham pelo rádio, que os hospitais compram, e o urânio sai como subproduto.";
        /// Railways by their lines (`econ::setup`, `data/economy/rail.ron`): the 1925 railways are
        /// sized to what each country's lines carried, and the rest of the demand for transport goes
        /// to traditional transport (carts, pack animals, porters, river boats), which burns no coal;
        /// nobody builds new levels of it, and they wear and close as railways and roads come. It
        /// acts when the world is made (`GameData::new_world`): set it in `data/rules.ron` or
        /// `BF_RULES`. Off: every railway is sized by the whole demand for transport.
        /// See `docs/trade.pt-BR.md`.
        Experiment rail_by_line = false,
            "As ferrovias de 1925 têm o tamanho do que as linhas carregavam, e o resto do transporte vai por carroça, tropa e barco.";
        /// PS1 (`econ::monthly::Labour`, docs/state.pt-BR.md, "A poupança vai com a pessoa"): who
        /// changes profession, state or uniform takes their savings by head from the group they
        /// leave to the one they join, and the country's sum stays the same. Off: each group's
        /// savings are scaled by its new size, which creates money where people arrive and destroys
        /// it where they leave (France's call-up of 1975 created the savings of 112 % of its GDP on
        /// rd1).
        Settled savings_follow_people = false,
            "Quem troca de profissão, de estado ou veste a farda leva a sua parte da poupança do grupo que deixa para o grupo em que entra, e a soma do país não muda; desligada, a poupança de cada grupo cresce ou encolhe com o tamanho dele, o que cria e destrói dinheiro.";
        /// The state's goods in the seed (`docs/confidence.pt-BR.md`, "A capacidade semeada e a
        /// falta de serviços"): the seed sized the plants for a goods budget without the deficit the
        /// debt rule allows, and the first week spends it, so paper, medicines and services ran
        /// short from January 1925. With this, the seed's budget is the first week's rule. Off: as
        /// before.
        Settled seed_state_budget = false,
            "A semente dimensiona as fábricas para o orçamento de bens do Estado da primeira semana, com o déficit que a regra da dívida permite: papel, remédios e serviços não começam 1925 em falta.";
        /// The split of the state's goods budget in the seed (`docs/confidence.pt-BR.md`, "A divisão
        /// do orçamento do Estado"): the seed buys what week 1 buys, the forces' upkeep first out of
        /// the military share the AI fixes (or the basket's), the rest of it in the military basket,
        /// and the civilian goods the civilian share by the basket's weights. Off: the basket's fixed
        /// weights, as before.
        Settled seed_state_split = false,
            "A semente compra o que o Estado compra na semana 1: primeiro o que as forças de 1925 consomem, depois o resto do orçamento militar, e os bens civis com o que sobra, pelos pesos da cesta.";
        /// The seller gets what the buyer paid (`econ::sales`, docs/economy.pt-BR.md, "O vendedor
        /// recebe o que se pagou"): of the goods that clear by state or by part of the country, each
        /// state's sellers get the average of the prices of who bought from them, and what the
        /// roundings leave goes to the treasury. Off: they get the price of their own state, and the
        /// difference leaves or enters the country's money.
        Experiment seller_gets_what_was_paid = false,
            "Nos bens com preço por estado ou por parte do país (transporte, obra, serviços), quem vende recebe a média do que os compradores pagaram, e o arredondamento da semana vai ao Tesouro. Desligada, quem vende recebe o preço do próprio estado, e a diferença some do dinheiro do país ou aparece nele.";
        /// The share market (`econ::shares`, `docs/confidence.pt-BR.md`, "A bolsa"): one price of the
        /// shares per country, pushed by the last twelve months' gains and by loans against shares,
        /// and turned by the cap of those loans and by the interest. Its falls count as losses of the
        /// investors, of the banks that lent and of the families that hold shares. Needs
        /// `confidence`. Off: no share has a price.
        /// See `data/economy/shares.ron`.
        Experiment share_market = false,
            "Cada país tem um preço das ações: a alta dos últimos doze meses e o empréstimo para comprar puxam o preço, e o teto do empréstimo e o juro o viram. A queda conta como perda dos investidores, dos bancos que emprestaram e das famílias que têm ação. Precisa de `confidence`. Desligada, nenhuma ação tem preço.";
        /// OF1 (`data/economy/buildings.ron`, `under_switch`): half the clerks of the shops of 1925
        /// are shop hands (labourers), with the same staff in all. Off: nearly all are clerks.
        Experiment shop_staff_by_census = false,
            "Metade dos escriturários das lojas de 1925 passa a ser gente de braço (entregador, carregador, ajudante), com a mesma equipe no total. Desligada, quase toda a equipe da loja é de escriturários.";
        /// The wage floor of a small market (`econ::monthly::MIN_HANDS_FOR_A_WAGE`): a market with
        /// too few plant workers to have a wage of its own reads the lowest of the others.
        Experiment small_market_wage_floor = false,
            "Um país pequeno demais para ter salário próprio usa o menor salário dos outros.";
        /// NLD1, the goods that do not travel settle apart (docs/borders.pt-BR.md, "A Holanda de
        /// 1995", item 1; `econ::split`): services, finance, construction, telecommunications and
        /// electricity once it flows across the country (`GoodDef::split`) clear in the metropole and
        /// in the colonies of a market separately; what each part leaves serves the country-wide
        /// buyers. Off: they clear across the market, and a colony's demand is the metropole's.
        Settled split_nontradeables = false,
            "Independência (decisão NLD1): os bens que não viajam (serviços, finanças, construção, telecomunicações e a eletricidade depois da rede nacional) fecham a conta separados na metrópole e nas colônias de cada mercado; o que sobra serve as compras do Estado e as obras. Desligada, fecham no mercado inteiro.";
        /// NLD1b, the country-wide buyers settle apart too (docs/borders.pt-BR.md, "Os não
        /// comerciáveis por parte do mercado"): with `split_nontradeables`, the demand of the state,
        /// the works and upkeep for the split goods weighs on the metropole's and the colonies' prices
        /// by their people's income (`econ::split::clear`); they still buy from what both parts leave
        /// over. Off: by each part's supply.
        Settled split_state_buyers = false,
            "Independência (decisão NLD1b): com `split_nontradeables`, a demanda das compras do Estado, das obras e da manutenção pesa no preço da metrópole e no das colônias pela renda de cada parte; desligada, pela oferta de cada parte. Nos dois casos, essas compras usam a sobra das duas partes juntas.";
        /// `econ::yearly::unsold` (docs/trades-1925.pt-BR.md, "Só moderniza quem vende"): a grain, maize
        /// or rice farm changes method only where the country runs and sells at least nine tenths of
        /// what those farms can grow, the bar a new farm already clears. A method the government
        /// ordered is not held. Off: a farm modernizes with its harvest unsold.
        Experiment staple_farms_switch_if_sold = false,
            "A fazenda de trigo, milho ou arroz só troca de método por conta própria onde o país usa e vende pelo menos 90 % do que essas fazendas podem colher, a mesma barra da fazenda nova. Desligada, ela se moderniza mesmo com a colheita sem comprador.";
        /// The profit of the state's own firms reaches the treasury once (`econ::week`,
        /// docs/war.pt-BR.md, "O lucro da empresa do Estado saía do fundo"): the investment fund, which
        /// never received it, no longer pays it, nor gains by their loss. Off: the fund loses each
        /// week what those firms earn, and gains what they lose.
        Experiment state_firm_profit_once = false,
            "O lucro da empresa do Estado vai ao Tesouro sem sair também do fundo de investimento do país, e o prejuízo dela não engorda o fundo. Desligada, o fundo perde toda semana o que essas empresas lucram e ganha o que elas perdem.";
        /// The state builds industry (`econ::industry`, owner's decisions E0 to E4): a productive
        /// level the treasury paid for (`AddWork`) is the state's, its share of the profit or loss
        /// goes to the treasury, it does not close for losses (only the player closes it,
        /// `CloseStateLevels`), and it wears out as any, the treasury replacing it. Off: the level joins the plant as a private one.
        Experiment state_industry = false,
            "O governo constrói fábricas: os níveis que o Tesouro pagou são do Estado, e o lucro ou o prejuízo deles vai ao Tesouro.";
        /// The state's own levels obey the government under any ownership law (`econ::industry`,
        /// docs/economy.pt-BR.md, "O governo manda no método do que é dele"): an order for a method holds
        /// for as many levels as the state owns, laissez-faire included, the treasury pays their
        /// machines, and the owners' levels stay the owners'. Needs `fixed_methods`, `switch_by_level`
        /// and `gradual_switches`. Off: under laissez-faire no order holds, and the fund pays all.
        Experiment state_levels_obey = false,
            "O governo manda no método dos níveis que são do Estado, sob qualquer lei de propriedade: a ordem vale para tantos níveis quantos o Estado tem no lugar, também no laissez-faire, o Tesouro paga as máquinas deles pela regra de caixa das obras públicas, e os níveis privados seguem com os donos. O que o caixa não paga numa semana é pedido de novo na seguinte. Sem nível do Estado, a ordem é recusada com o motivo. Precisa do método fixado pelo governo, da troca nível a nível e da troca espalhada pelo ano. Desligada, nenhuma ordem vale no laissez-faire e o fundo de investimento paga todas as trocas.";
        /// The state sells levels of its own to the country's investment fund (`econ::state_sales`,
        /// docs/economy.pt-BR.md, "Vender o que é do Estado"): a twelfth of the order a month, at what
        /// a level is expected to earn over the least return asked, its cost at most and not below the
        /// seller's floor. Needs `state_industry`. Off: a state level is closed, never sold.
        Experiment state_sales = false,
            "O Estado vende níveis que são dele: o governo escolhe o prédio, o estado e quantos níveis, e a cada mês um doze avos do pedido vai para o fundo de investimento do país, que gasta nisso no máximo metade do que lhe sobra. O preço de um nível é o que ele deve render por ano dividido pelo retorno mínimo do país, sem passar do custo de erguer outro. Abaixo do mínimo que o governo aceita, o lote do mês espera. Com o capital estrangeiro ligado, o que o fundo do país não compra vai para fundos de outros países, se a lei deixa. O dinheiro entra no Tesouro numa linha própria, fora da receita. Precisa da fábrica do Estado. Desligada, o nível do Estado só pode ser fechado.";
        /// Supply contracts (`econ::supply`, docs/trade.pt-BR.md, "Contratos de fornecimento"): what a
        /// government promised to sell another leaves its market each week ahead of its own buyers.
        /// Needs `trade_by_pair`. Off: nothing leaves under contract.
        Experiment supply_contracts = false,
            "Contratos de fornecimento: o que um governo prometeu vender a outro sai do mercado dele toda semana, antes dos compradores de casa, e entra no do outro. O comércio livre reparte só o resto, e a falta que a entrega abre fica com quem compra no país que vende, onde o preço sobe. Precisa do comércio por par. Desligada, nada sai por contrato.";
        /// TM1 (`econ::switching`, docs/trades-1925.pt-BR.md): a plant changes method level by level,
        /// each when its equipment is delivered, and a new level runs the method it was built for.
        /// Off: the whole plant changes on the day it orders the machines.
        Experiment switch_by_level = false,
            "A fazenda ou a fábrica troca de método nível por nível, e cada nível só muda quando a máquina dele é entregue. Desligada, o estado inteiro muda no dia em que encomenda as máquinas.";
        /// `econ::yearly::worth_switching` (docs/trades-1925.pt-BR.md): a farm or factory that loses
        /// money changes method when the other one loses clearly less. Off: only when the other one
        /// earns.
        Experiment switch_by_real_loss = false,
            "A fazenda ou a fábrica que dá prejuízo troca de método quando o outro perde claramente menos. Desligada, ela só troca quando o outro dá lucro.";
        /// ES1 (docs/tax-floor.pt-BR.md): a tax cut made with cash to spare is weighed against the
        /// revenue at the historical rates and taken back a step a year once the cash is at the
        /// reserve. Off: the cash is weighed against the revenue the cut left, and it stays cut.
        Experiment taxes_climb_back = false,
            "O imposto que baixou por sobra de caixa volta. O caixa se compara com a receita que as alíquotas históricas dariam, e quando ele cai ao nível da reserva a correção sobe 0,05 por ano até a carga histórica. Desligada, ele se compara com a receita já cortada, e o imposto fica baixo.";
        /// docs/tax-floor.pt-BR.md, section 6: a tax rise comes down a step a year to the historical
        /// rates once interest is cheap, the debt small and the cash at the reserve. Off: it comes
        /// down only with the cash half again above the reserve, which public works seldom leave.
        Experiment taxes_come_down = false,
            "O imposto que subiu acima da carga histórica desce 0,05 por ano até ela quando o juro está barato, a dívida é pequena e o caixa chegou à reserva. Desligada, ele só desce com o caixa bem acima da reserva, e a obra pública quase nunca deixa sobrar tanto.";
        /// `econ::setup` (docs/land-people.pt-BR.md, "O pomar de clima temperado"): the oceanic and
        /// continental climates grow fruit and vegetables too
        /// (`data/scenario/1925/orchards.ron`). Read when the world is built. Off: only the climates
        /// of bananas and citrus do, and the north of Europe buys all it eats.
        Experiment temperate_orchards = false,
            "Os climas oceânico e continental também têm pomar e horta em 1925, e a Alemanha, a Polônia ou o norte dos Estados Unidos plantam a própria fruta. Muda o mapa de 1925 e só vale para partida nova. Desligada, só os climas da banana e dos cítricos plantam, e esses países compram fora quase tudo o que comem.";
        /// TR1 (`data/economy/buildings.ron`, `under_switch`): the farm methods with a tractor use up
        /// the machinery and the fuel the US farm surveys of the 1950s find, by the land a level
        /// works. Off: about a seventieth of the machines and a tenth of the fuel.
        /// See `docs/trades-1925.pt-BR.md`.
        Experiment tractor_cost_by_source = false,
            "A fazenda com trator gasta por ano a máquina e o combustível que os levantamentos dos EUA nos anos 50 acharam, na medida da terra que trabalha. Desligada, a máquina e o combustível custam quase nada.";
        /// TR1 (`data/economy/buildings.ron`, `under_switch`): the tractor frees 24 % of the hands of a
        /// farm worked with animals, as the farm surveys find. Off: 54 %.
        /// See `docs/trades-1925.pt-BR.md`.
        Experiment tractor_hands_by_source = false,
            "A fazenda que troca o animal pelo trator dispensa 24 % dos braços, a mediana dos levantamentos. Desligada, dispensa 54 %.";
        /// TR1 (`data/economy/buildings.ron`, `under_switch`): the tractor alone brings no harvest,
        /// only fertilizer and seed do. Off: it adds 30 % to the hand farm's.
        Experiment tractor_harvest_by_source = false,
            "O trator sozinho poupa braço, mas não aumenta a colheita: só o adubo e a semente aumentam. Desligada, ele traz 30 % de colheita a mais.";
        /// TR1 (`econ::tractor`, docs/trades-1925.pt-BR.md, "O ritmo da troca para o trator"): how
        /// many levels of a country's grain, maize, rice and beet farms take up the tractor in a
        /// month, by a switch or as a new level, follows the year and the price of the machine
        /// against the land's pay, as in the US states from 1920 to 1959. The US start with 7.4 % of
        /// theirs. Off: every farm that would earn a tenth more takes one as soon as the fund pays.
        Experiment tractor_pace_by_gain = false,
            "As fazendas de trigo, milho, arroz e beterraba de um país passam ao trator aos poucos: a parte delas com trator sobe com os anos, e mais depressa onde o salário do campo é alto diante do preço da máquina, como nos estados americanos entre 1920 e 1959; onde o salário é baixo, quase não sobe. Os Estados Unidos começam com 7,4 % delas no trator; os outros países, com nenhuma, por falta de fonte. A que o governo manda trocar não espera. Vale para partida nova. Desligada, toda fazenda que ganharia um décimo a mais troca assim que há dinheiro.";
        /// Trade by pair (`econ::trade`, docs/trade.pt-BR.md): each buyer splits what it seeks among
        /// the sellers by the cost of arrival. Off, the world pool shares trade pro rata.
        Experiment trade_by_pair = true,
            "Cada comprador escolhe de quem compra pelo custo de chegada.";
        /// Gross trade (`econ::week::Week::gross`, docs/trade.pt-BR.md, section 14): every market
        /// buys abroad the share of what it both makes and uses that its preferences give the foreign
        /// sellers against its own product (Armington, with `trade.home_bias`), on top of its
        /// shortage. Needs `trade_by_pair`. Off: only shortages and surpluses trade.
        Experiment trade_gross = true,
            "Cada país compra de fora uma parte do que também produz, não só o que falta.";
        /// IS1 (`econ::setup`, `econ::sectors`, docs/land-people.pt-BR.md, "A fábrica e o serviço de
        /// 1925 pelo censo (IS1)"): in 1925 industry and services have each a productivity of their
        /// own, the one that employs the share of the workers the census gives them. The same goods
        /// come from more or fewer hands. New games only. Off: one productivity for both.
        /// See `population.ron`.
        Experiment trades_by_census = false,
            "Em 1925, a indústria e os serviços empregam cada um a parte dos trabalhadores que o censo do país dá a eles: os mesmos bens saem de mais ou de menos gente. Muda o mapa de 1925 e só vale para partida nova. Desligada, os dois têm a mesma produtividade, e o que o país compra decide quantos trabalham em cada um.";
        /// What the treasury pays for is the state's (docs/economy.pt-BR.md, "O que o Tesouro paga é do
        /// Estado"): the railways, roads, power plants and urban housing the rule builds become state
        /// levels as the works the government orders do, their profit and wear are the treasury's,
        /// and only a country nobody plays closes them for their losses. Needs `state_industry` and
        /// `state_levels_obey`. Off: they are private levels.
        Experiment treasury_builds_own = false,
            "O que o Tesouro paga é do Estado: ferrovia, transporte rodoviário, usina elétrica e moradia urbana que o governo ergue por falta delas viram níveis do Estado quando ficam prontas, como as obras que ele encomenda. O lucro e o prejuízo vão inteiros para o Tesouro, que paga também o desgaste de cada mês. No país de quem joga, nível do Estado não fecha sozinho por dar prejuízo; nos outros fecha pela regra de sempre, depois dos privados. Precisa da fábrica do Estado e dos níveis do Estado que obedecem ao governo. Desligada, essas obras ficam com os donos privados.";
        /// Services across a customs union in force (`econ::week::union_services`,
        /// docs/trade.pt-BR.md, section 12): between two countries bound by the customs union
        /// clause of an agreement in force (`TreatyState::customs_unions`), services and finance
        /// trade by pair like the tradable goods. Off: they are sold only at home.
        Experiment union_services = false,
            "Em uma união aduaneira, serviços e finanças também se negociam entre os países.";
        /// MT1 b (`econ::last_plant::mend`, same section): the fund pays by month for what the
        /// private plants wear out, before any new work, and buys no general upkeep. Off: it spends
        /// 3 % of itself a week on upkeep that mends no plant, and the plants wear out in January.
        /// See `purchases.ron`.
        Experiment upkeep_replaces_wear = false,
            "Todo mês, antes de obra nova, o fundo do país paga o desgaste das fábricas e fazendas privadas que dão lucro, até onde vai o caixa, e o que não paga se gasta. Desligada, o fundo gasta 3 % do saldo por semana numa manutenção que não conserta nada, e tudo se gasta em janeiro.";
        /// EW1 (A) (`econ::scarcity`, docs/labour-scarcity.pt-BR.md): a state whose plants have
        /// manual places left empty pays more, +10 % of the wage share for each 1 % empty (up to 95 %
        /// of value added); a new plant may hire away from the old ones while fewer than 5 % of the
        /// places are empty, and the methods and the new plants read the state's dearer hands. Off:
        /// the wage is a fixed share of value added and a new plant hires only idle hands.
        Experiment wage_by_scarcity = false,
            "O salário sobe com a escassez de mãos: a parte das vagas braçais vazias do estado multiplica (1 + 10 × vaga, valor de desenho) a fatia do salário no valor adicionado, até 95 %; o investimento e a troca de método leem esse salário, e a fábrica nova pode tirar braços das outras enquanto a vaga do estado fica abaixo de 5 %.";
    }
    Society {
        /// The movement against the war (`war::antiwar`, docs/war.pt-BR.md): it grows every week
        /// of war in which its recruits are weary, takes legitimacy, stops the war industry and the
        /// land army's fire, brings the fall nearer, and is remembered at the next war. Read with
        /// the rules (`GameData::rules_with`) and at load (the movement leaves the catalogue). Off:
        /// main's politics and war.
        Settled anti_war = false,
            "A guerra longa faz crescer um movimento contra ela: greve na indústria de guerra, motim no exército e um governo que cai mais cedo; censura e repressão o freiam.";
        /// The fractions of a birth and of a death are kept for the next month
        /// (`crate::remainders`, docs/rounding.pt-BR.md). Off: they are dropped, and small territories lose few people.
        Experiment carry_vital_rest = false,
            "A fração de nascimento e de morte de cada mês fica para o mês seguinte. Desligada, ela se perde, e em território de poucos milhares de pessoas morre gente de menos.";
        /// Each condition of a movement's cause may say where it already holds in full
        /// (`politics::FullMarks`, docs/politics.pt-BR.md, "Onde a condição já é plena"), short of the
        /// end of its range, and the movement may then grow faster. Only the revisionists have marks.
        /// Read at load. Off: a condition holds in full only at the end of its range.
        Experiment cause_full_mark = false,
            "Cada condição de um movimento diz onde já vale por inteiro. No revisionismo, perder terra com 10 % do povo e ter 25 % de desempregados já é a força toda, e o movimento cresce até 15 pontos por ano. Desligada, a força toda só viria com o país inteiro perdido e todos sem emprego, e o movimento quase não cresce.";
        /// H7, historical characters (`characters`, `data/history/characters.ron`,
        /// `docs/history-rails.pt-BR.md`): each appears with a chance of 1/24 a month in its window
        /// while its condition holds, dies with its country's mortality, and a head of government
        /// fills the country's slot. H7b, the effects: a living agitator leads its movement and adds
        /// `polity::AGITATOR_SHARE` of the margin of a cause that holds (`Enactor::Led`); a group
        /// leader moves its group's backing of its laws; a seated head adds to the legitimacy. Off:
        /// no character is followed.
        Choice characters = false,
            "Os personagens históricos (Wikidata) surgem por sorteio de 1/24 ao mês na janela, quando a condição vale, e morrem pela mortalidade do país; o agitador vivo soma até 30 % à margem do seu movimento, o líder de grupo puxa o apoio do grupo às leis da sua agenda e o chefe de governo no cargo soma à legitimidade.";
        /// Support for the independence movement by community (`borders::independence`,
        /// docs/borders.pt-BR.md section 12, CM1 to CM5): in every colonial unit the cause is measured
        /// in each community (a citizen community has none), the movement's organization reaches the
        /// communities near its core, and a rival organization holds support back; the unit's support
        /// is the sum weighted by people. Needs `independence`. Off: one support by unit.
        Experiment community_support = false,
            "Nas colônias, o apoio ao movimento de independência é medido em cada comunidade: quem é cidadão não tem causa, a organização do movimento chega mais às comunidades próximas do seu núcleo, e uma organização leal construída pela metrópole segura o apoio.";
        /// What the government can do about an open crisis (`crate::slump::Orders`,
        /// docs/confidence.pt-BR.md, "Obra contra o desemprego"): public works beyond the rule, up to 2 %
        /// of GDP a year on the debt, and no tax rise in January, by the player's order and only while the
        /// crisis is open. Needs `economic_crisis`. Off: the orders do nothing.
        Experiment crisis_works = false,
            "Obra contra o desemprego: com a crise econômica aberta, quem joga pode mandar fazer obras públicas além da verba de sempre, até 2 % do PIB por ano, pagas com dívida, e segurar o aumento de imposto de janeiro. As duas ordens acabam quando a crise fecha, e a obra começada termina. Precisa da crise econômica. Desligada, as ordens não fazem nada.";
        /// The economic crisis (`crate::slump`, docs/confidence.pt-BR.md, "Crise econômica"): on the 1st
        /// of each month each country compares its output with the year before, and the player's journal
        /// opens an entry with what can be done about a slump. Off: nothing is read.
        Experiment economic_crisis = false,
            "Crise econômica: no dia 1 de cada mês, cada país compara a produção real de três meses com a dos mesmos meses do ano anterior. Uma queda de 5 % ou mais abre a crise, e uma corrida aos bancos junto de lucro muito baixo também. Para quem joga, abre uma entrada nas Agendas com as respostas possíveis. Ela fecha depois de 12 meses sem nenhum sinal. Desligada, nada é medido.";
        /// Children per woman before the fall (docs/fertility-schooling.pt-BR.md, section 7): the
        /// states of the countries in `data/scenario/1925/fertility_before_fall.ron` have their own
        /// level instead of 6.5. Off: 6.5 everywhere.
        Experiment fertility_before_fall = false,
            "Antes de a natalidade cair, a mulher tem 5,5 filhos nos estados que a China tinha em 1925 e 5,8 nos da Índia, como nos estudos da época, e não 6,5; a queda parte desse nível e segue as mesmas causas. Desligada, todos partem de 6,5.";
        /// NE1-B (docs/fertility-schooling.pt-BR.md): of the weight schooling has on births, the gain
        /// since the start keeps 0.20 and the other 0.37 follows the custom of small families, which
        /// climbs over a generation towards how far the state's language families have gone. Off:
        /// schooling alone weighs 0.57.
        Settled fertility_custom = false,
            "A escola que as mães ganham desde o início pesa 0,20 nos nascimentos, e não 0,57; os outros 0,37 seguem o costume da família pequena, que parte da escola do início e sobe, em uma geração, até o quanto os povos das mesmas famílias de línguas já andaram na transição. Desligada, só a escola pesa.";
        /// NT1 (docs/fertility-schooling.pt-BR.md, section 6): in the countries whose fertility was
        /// already falling, the custom of small families starts where the children per woman of 1925
        /// (`data/scenario/1925/fertility.ron`) put it. Needs `fertility_custom`. Off: it starts at
        /// the mothers' schooling everywhere.
        Experiment fertility_start_1925 = false,
            "Em 34 países onde a natalidade já caía, o costume da família pequena parte dos filhos por mulher de 1925, tirados de estatística, e não da escola das mães; depois do primeiro mês nada mais lê esse número. Precisa da chave `fertility_custom`. Desligada, o costume parte da escola em todos.";
        /// Each lever of the player's country is the player's, its folder's or the law's
        /// (`delegation`, `docs/delegation.pt-BR.md`). So far money and trade: an autonomous central
        /// bank sets its own rate, and the government's stays aside until the bank answers to the
        /// treasury again. The trade folder moves the points by partner by the AI's rule
        /// (`ai_economic_pressure`), and embargoes and devaluations (`ai_currency`) come as offers to
        /// sign. Off: the government's rate holds with any bank, and nothing moves or is offered.
        Experiment folder_delegation = false,
            "Cada alavanca do seu país é sua, da pasta do governo ou de quem a lei manda. Por ora vale para as pastas da Moeda e do Comércio: o banco central autônomo decide os juros, e a taxa que o governo tinha escolhido fica guardada; a pasta do Comércio muda os pontos por parceiro como a IA faria, e embargo e desvalorização chegam como proposta para você assinar. Desligada, a taxa do governo vale com qualquer banco.";
        /// Government programmes (`crate::programmes`, `data/politics/programmes.ron`,
        /// docs/politics.pt-BR.md, "Programa de governo"): each January a government without a player
        /// enacts at most one law of the list its head, its new form of government or a crisis brings,
        /// with no steps in between; the laws that change the economic system wait for a settled
        /// government. Off: laws change only by the movements, the interest groups, war and the
        /// military service.
        Experiment government_programmes = false,
            "Programa de governo: todo janeiro, o país sem jogador aprova no máximo uma lei de uma lista, por decisão do próprio governo e sem passar pelos degraus. A lista vem de quem chefia o governo, de uma forma de governo adotada nos últimos 5 anos ou do desemprego alto num governo eleito, nunca de uma data. A economia planificada, a coletivização, o capital fechado e a autarquia esperam um governo consolidado: 5 anos no cargo e uma legitimidade mínima. Desligada, as leis só mudam pelos movimentos, pelos grupos de interesse, pela guerra e pelo serviço militar.";
        /// Nobody of `characters` dies before the day of their death in history; from that day on the
        /// country's mortality counts, as without it (`docs/history-rails.pt-BR.md`, "A vida
        /// histórica"). Needs `characters`. Off: the mortality counts from 1925.
        Experiment historical_lives = false,
            "Nenhum personagem histórico morre antes do dia em que morreu na história; daí em diante vale a mortalidade do país na idade dele, e ele pode viver mais. Precisa de `characters`. Desligada, a mortalidade vale desde 1925.";
        /// MB1 (`war::mobilise`): the conscription law of `ai_mobilise` waits for a drive that stays
        /// high, or low, for some Januaries in a row (`data/military/peace.ron`, `law_by_years`), and
        /// the way down has a threshold and a backing of its own. Needs `ai_mobilise`. Off: one
        /// January over the threshold is enough, and in a century no law ever goes back.
        /// See `docs/ai.pt-BR.md`.
        Settled law_by_years = false,
            "A lei de conscrição do país sem jogador só endurece depois de alguns anos seguidos de ameaça alta; com a ameaça baixa por alguns anos, o país desfaz um passo por vez, até a lei com que começou. Precisa da chave `ai_mobilise`. Desligada, um só janeiro de ameaça já muda a lei, e ela nunca volta atrás.";
        /// A law that asks for a technology (`requires` in `data/politics/laws.ron`,
        /// `Politics::law_open`, docs/politics.pt-BR.md, "Lei presa a pesquisa"): a country without it
        /// at that stage cannot enter the law, by command, movement, interest groups or programme; one
        /// that holds the law keeps it. Read at load. Off: no law asks for anything.
        Experiment law_needs_tech = false,
            "Lei presa a pesquisa: emissora pública e rádio do Estado pedem o rádio em protótipo, e o secundário para todos pede a escola pública obrigatória em estágio industrial, na pesquisa do próprio país. Sem a técnica, o país não entra na lei, seja por pedido do jogador, movimento, grupos de interesse ou programa de governo. Quem já tem a lei fica com ela. Desligada, nenhuma lei pede técnica.";
        /// A law the player asks for becomes a bill (`crate::bills`, `data/politics/bills.ron`,
        /// docs/politics.pt-BR.md, "Prazo e votação das leis"): it takes months by the form of
        /// government, the legitimacy and the division of those who govern, an emergency hurries it,
        /// and at the end it is voted. The form of government and the countries without a player stay
        /// as they are. Needs `who_governs`. Off: a law is in force the next day.
        Experiment law_takes_time = false,
            "Lei que leva tempo: a lei que o jogador pede vira uma proposta, uma por vez. O prazo depende da forma de governo, da legitimidade e da divisão de quem governa, e é refeito no dia 1 de cada mês; uma emergência ligada ao assunto apressa a lei que tem apoio. No fim há votação: com apoio de zero ou mais a lei entra, com menos ela cai e o assunto descansa dois anos. A forma de governo continua imediata, e os países sem jogador não mudam. Precisa de quem governa. Desligada, a lei pedida vale no dia seguinte.";
        /// A bill of the player's is voted by a house, where there is a vote (`crate::house`,
        /// `data/politics/house.ron`, docs/politics.pt-BR.md, "Votos, coalizão e negociação"): the
        /// interest groups split between the government's bench and the others, a government short of
        /// half the house may take in partners, and votes are won with promises that bind for two
        /// years. The countries without a vote, or without a player, stay as they are. Needs
        /// `law_takes_time`. Off: a bill passes when the support for it is zero or more.
        Experiment laws_need_votes = false,
            "Votos, coalizão e negociação: no país de quem joga, onde há voto, uma lei só passa com metade dos votos dados e 10 % da casa; mudança profunda pede 67 % e 33 %. Sentam com o governo 90 % do peso de cada grupo que governa e 20 % do de cada grupo de fora. O jogador vê os votos que faltam, promete obras, imposto, lei ou lugar no governo a até dois grupos por lei, e escolhe parceiros ou governa em minoria. Promessa quebrada tira 5 pontos de legitimidade e fecha a conversa com o grupo por cinco anos. Precisa de quem governa por grupos e do prazo das leis. Desligada, ou onde ninguém vota, a lei segue só o prazo.";
        /// The laws of land tenure, of the ownership of industry and of the civil service take hold
        /// little by little (`crate::rollout`, `data/politics/rollout.ron`, docs/politics.pt-BR.md, "Lei
        /// que entra aos poucos"): the country keeps the part of it under each law, and the economy reads
        /// their mean. For every country. Off: a law holds everywhere the day it is in force.
        Experiment laws_take_hold = false,
            "Lei que entra aos poucos: as leis da terra, da propriedade da indústria e do serviço público valem para uma parte maior do país a cada mês, e a economia lê a média das leis pela parte que vive sob cada uma. Faltar servidor, o Tesouro atrasar salários ou os grupos apoiarem a volta à lei anterior atrasa tudo. Lei revogada no meio só desfaz o que já mudou. Vale para todos os países. Desligada, a lei vale no país inteiro no dia em que entra.";
        /// The metropole's legitimacy counts only the movements of its own people
        /// (docs/politics.pt-BR.md, "Legitimidade em casa"): what the colonies mobilize no longer adds,
        /// per mille by per mille, to what the metropole does, whatever their people. The movements of
        /// the colonies grow, ask and break away as before. Off: every movement counts alike.
        Experiment legitimacy_at_home = false,
            "A legitimidade da metrópole conta só os movimentos da gente dela. O que as colônias mobilizam continua a pressionar pela independência e pelas leis coloniais, mas não derruba mais a legitimidade em casa. Desligada, um movimento na menor colônia pesa tanto quanto o mesmo movimento na metrópole inteira.";
        /// VP1 (docs/population.pt-BR.md): the countries whose life expectancy of 1925 is known from
        /// statistics (`data/scenario/1925/life.ron`) start at it. What it adds to the health of the
        /// rule fades over a generation; what it takes, over five years. Off: every country starts at
        /// the life its comfort, schooling and food give.
        Experiment life_start_1925 = false,
            "Em 29 países com estatística da época, a expectativa de vida parte do número de 1925, e não do que o conforto, a escola e a comida dariam. Quem vivia mais do que a regra diz perde a vantagem em uma geração; quem vivia menos alcança a regra em cerca de 5 anos. Desligada, todos partem da vida que a regra dá.";
        /// DEP1 (`econ::livelihood`, docs/depression.pt-BR.md, "A regra"): the `unemployment` the
        /// movements read counts who lost a living: in the towns, the workers laid off and not hired
        /// again; on the land, the fall of the real income below its own trend. Takes the place of
        /// `own_plot_is_work` in that reading. Off: as that switch says.
        Settled lost_living = false,
            "Na política, conta como desempregado quem perdeu o sustento: na cidade, o demitido que ainda não achou outra vaga; no campo, a parte da renda que caiu abaixo do costume dos últimos anos. Só os movimentos leem essa conta. Desligada, vale a conta de antes.";
        /// The reach of the mass media (`media`, slice 1; owner's decision MD1, reach measured): each
        /// country's newspapers, radio and television sets and internet users per thousand people as
        /// gradual stocks, and the share they reach (the indicator `media_reach`). Off: nothing is
        /// measured and the indicator stays unmeasured.
        /// See `docs/politics.pt-BR.md`, `data/politics/media.ron`.
        Experiment media = false,
            "Mede o alcance da imprensa, do rádio, da televisão e da internet em cada país.";
        /// What the mass media do (`media`, slice 2, in draft: the owner's MD2, MD3 and MD6 at the
        /// recommended answer): movements grow faster where free media reach and slower where the
        /// state's do, the pressure the state's media hold back feeds the movement for a change of
        /// regime; the state's media add to war support and the free media hasten its move; the
        /// internet weakens censorship. Needs `media`. Off: the media are measured and read by
        /// nothing.
        /// See `docs/politics.pt-BR.md`.
        Experiment media_effects = false,
            "O que a mídia faz: a livre acelera os movimentos, a do Estado os freia e esconde a pressão que sai no colapso, e a internet enfraquece a censura.";
        /// EW1 (B) (`econ::scarcity`, docs/labour-scarcity.pt-BR.md): the empty manual places of a
        /// state pull migrants, from the country's other states (which cities they head for and how
        /// many) and from abroad (the jobs term of the pull between countries): at 10 % of the places
        /// empty, twice the pull. Off: migrants follow the pay and the share of labourers in jobs.
        Experiment migration_to_vacancy = false,
            "Os migrantes vão também para onde sobram vagas braçais: a parte das vagas de lavrador e de operário que ficou vazia multiplica (1 + 10 × vaga, valor de desenho) a vontade de sair do campo, a escolha da cidade de destino e a atração do país sobre quem vem de fora.";
        /// Monuments built by decision (`crate::monuments`, `data/history/monuments.ron`,
        /// docs/monuments.pt-BR.md): the country that owns the state of a monument may build it once,
        /// as a public work of the building `monument`; the AI does so inside its window, at peace,
        /// with the money at hand. Read at load too (the building's place in the catalogue). Off: no
        /// monument begins.
        Experiment monuments = false,
            "O país que é dono do estado de um monumento da lista pode erguê-lo uma vez, como obra pública com custo e prazo próprios; a IA o faz dentro da janela histórica, em paz e com o dinheiro na mão. Desligada, nenhum monumento começa.";
        /// The mothers' schooling follows literacy at any gap (`demography::schooling_step`,
        /// docs/rounding.pt-BR.md). Off: a gap under 0.12 is rounded to no step, and it stays there.
        Experiment mothers_schooling_step = false,
            "A escola das mães segue a alfabetização qualquer que seja a distância entre as duas. Desligada, uma distância menor que 0,12 é arredondada para passo nenhum, e a escola das mães não sai do lugar no começo da subida nem chega ao fim dela.";
        /// Strikes in peace (`crate::strikes`, `data/politics/strikes.ron`, docs/politics.pt-BR.md,
        /// "Greve em paz"): the support for the labour movement and the fall of the real wage raise a
        /// tension by country; past a mark the sectors whose wage fell stop, and the government
        /// concedes, waits or represses. Off: nobody strikes but against a war.
        Experiment peace_strikes = false,
            "Greve em paz: o apoio ao movimento trabalhista e a queda do salário real em um ano sobem a tensão de cada país. Passado o limite, param os setores em que o salário caiu; com tensão maior, os outros param junto. O governo cede (o salário volta ao de um ano antes), espera (os grevistas vivem da poupança e voltam aos poucos) ou reprime (acaba antes e custa legitimidade). Desligada, só a guerra provoca greve.";
        /// Link 2 of 1929–1960 (`polity::system`, docs/regime-contrast.pt-BR.md, "O plano
        /// reinveste"): of the state firms' profit the ownership law sends to the treasury, the
        /// part `state_investment_share` says, halved (`polity::PLAN_RETURN`), goes back to the
        /// fund that pays the works. Off: the law's share changes nothing.
        Experiment plan_reinvests = false,
            "Do lucro das empresas do Estado que a lei de propriedade manda ao Tesouro, uma parte volta ao fundo que paga as obras: quanto maior a parcela do Estado no investimento, maior a volta. Desligada, essa parcela não muda nada na economia.";
        /// The path of the practices (`research::Practice`, docs/research.pt-BR.md, "Caminho da
        /// prática"): compulsory schooling, oral rehydration, the supermarket and the like have no
        /// prototype. They go from the idea to innovation to everywhere at the pace of the service that
        /// applies them, and the two of the school are read from the enrolment. Needs `schooling`. Read
        /// at load. Off: every technology takes the four stages of a product.
        /// See `data/research/technologies.ron`.
        Experiment practice_path = false,
            "Caminho da prática: o que se espalha ensinando gente (escola obrigatória, soro de reidratação, supermercado e outras 12) não tem protótipo. Vai da Ciência à Inovação e à Difundida no ritmo do serviço que aplica: hospital, escola secundária ou a chegada do que a prática exige. O estágio da escola obrigatória é lido da matrícula, e ninguém importa escola. O ganho cresce aos poucos durante a Inovação. Precisa da escola por coorte. Desligada, toda tecnologia passa pelos quatro estágios de um produto.";
        /// Link 2 of 1929–1960 (`polity::contrast`, docs/regime-contrast.pt-BR.md): the movements
        /// measure how much better than their own country the economies of the other regime do, and
        /// the movement for a planned economy enters the catalogue. Off: main's politics.
        Experiment regime_contrast = false,
            "A política mede o quanto as economias do outro regime (planificado ou de mercado) vão melhor que a do país, em emprego e em crescimento, até onde a notícia chega. Onde falta trabalho e o outro lado vai melhor, cresce um movimento por economia planificada. Desligada, não há a medida nem o movimento.";
        /// In an emergency about the subject, or under the law of emergency powers, the player can put a
        /// law in force by decree (`crate::decrees`, `data/politics/decrees.ron`,
        /// docs/politics.pt-BR.md, "Decreto"): it costs legitimacy while it stands, is confirmed two
        /// months later where there are elections, and voted after a year. Needs `law_takes_time`. Off:
        /// the command does nothing.
        Experiment rule_by_decree = false,
            "Decreto: numa emergência ligada ao assunto, ou com a lei de poderes de exceção, quem joga pode pôr uma lei em vigor no dia seguinte, sem votação. Custa legitimidade conforme a força dos grupos contrários, enquanto o decreto durar. Onde há eleição, a oposição pode derrubar o decreto dois meses depois; aos doze meses há votação. Derrubado, volta a lei anterior, o assunto descansa dois anos e a perda é cobrada de novo. Um decreto por vez, só no país de quem joga. Precisa da lei que leva tempo. Desligada, a ordem não faz nada.";
        /// Schooling by cohort and level and the adult literacy campaign (`demography::education`,
        /// docs/population.pt-BR.md, "Ensino por coorte"). Off, literacy follows the economy's yearly
        /// rule; a world that already has schooling keeps it.
        Experiment schooling = false,
            "A escola por turma e por nível, e a campanha de alfabetização de adultos.";
        /// A poor state's schools (`econ::public::market_works`, docs/population.pt-BR.md, "A escola
        /// que nunca começa"): a school the month's education share cannot pay whole starts if it
        /// costs up to `econ::public::SCHOOL_MONTHS` of those shares, one at a time, and the state
        /// pays it as it goes up, out of the education share alone. Off: a level starts only when one
        /// month's share pays all of it.
        Experiment schools_on_account = false,
            "O país pobre começa uma escola que a verba de ensino do mês não paga inteira, se ela custar até 24 meses dessa verba, uma de cada vez, e paga conforme a obra anda; desligada, a escola só começa quando a verba de um único mês paga a obra toda, e muitos países nunca abrem nenhuma.";
        /// The tension of each state (`crate::tension`, `data/politics/tension.ron`,
        /// docs/politics.pt-BR.md, "Tensão por estado"): how near its people are to a revolt and why,
        /// reckoned every month. Only a reading: nothing acts on it. Off: nothing is reckoned.
        Experiment state_tension = false,
            "Tensão por estado: todo mês o jogo mede quanto o povo de cada estado tem motivo para se revoltar, de 0 a 1000, e por quê: fome, terra, leis que discriminam, governo sem legitimidade, impostos, guerra que vai mal, homens em armas e vizinhos revoltados. A tensão sobe mais depressa do que desce. É só leitura: nada no jogo muda por causa dela. Desligada, nada é medido.";
        /// A form of government a movement brings enacts, the January after, every law of its
        /// programme already open to it (`crate::programmes`, docs/politics.pt-BR.md, "Programa de
        /// governo"); the laws that wait for a settled government still wait. Needs
        /// `government_programmes`. Off: one law at a time, at the programme's pace.
        Experiment street_regime_at_once = false,
            "Quando um movimento de rua derruba a forma de governo, o regime novo aprova de uma vez, no janeiro seguinte, todas as leis do programa dele que já pode aprovar. As que esperam um governo consolidado continuam esperando. Precisa da chave `government_programmes`. Desligada, sai uma lei por vez, no ritmo do programa.";
        /// Technologies the state orders, and public programmes for the practices
        /// (`crate::tech_orders`, `data/research/orders.ron`, docs/research.pt-BR.md, "Encomenda
        /// tecnológica"): a share of GDP and part of the country's researchers take one technology to
        /// the prototype and to industry. Only by command. Off: the command does nothing.
        Experiment tech_orders = false,
            "Encomenda tecnológica: o jogador destina uma parte do PIB por ano a uma tecnologia já entendida, e ela vai ao protótipo e à indústria no ritmo do que faltar primeiro: verba, gente (a encomenda prende até 25 % da pesquisa do país, ou 50 % com prioridade) ou tempo de obra. O avanço do mês é o maior entre a encomenda e o que a tecnologia andaria sozinha. Numa prática, é um programa público, que aumenta o alcance do serviço. Parar guarda o avanço e perde o dinheiro. Só por comando: a IA não encomenda. Desligada, o comando não faz nada.";
        /// PV1, the unemployment law apart (`data/politics/laws.ron`, group
        /// `unemployment_insurance`): what the jobless are paid leaves social insurance, which keeps
        /// the pension, for a group of laws and a movement of its own. Each country starts with its
        /// law of 1925. Nobody is paid yet, as without it: only the movements read the benefit. Read
        /// at load (the group, its laws and the movement leave the catalogue). A save of before takes
        /// the law its social insurance gave (`PoliticsState::fit`). Off: main's politics.
        Experiment unemployment_law_apart = false,
            "O seguro-desemprego vira um grupo de leis próprio, separado da previdência, que fica só com a aposentadoria. Cada país começa com a lei que tinha em 1925, e um movimento próprio pede o seguro obrigatório. O auxílio ainda não é pago a ninguém: por enquanto só a política muda.";
        /// SA2 (`borders::vote`, docs/borders.pt-BR.md, "O fim do prazo de uma tutela"): when the term
        /// of a territory an organization governs ends, its people choose, by culture, between the
        /// countries the treaty names and the regime they have. Off: the term is not read.
        /// See `diplomacy.ron`.
        Experiment ward_vote = false,
            "Quando acaba o prazo de um território que uma organização governa por tratado, a população dele escolhe entre os países que o tratado nomeia e o regime atual: cada pessoa conta pela cultura, um país vence com mais da metade e recebe o território, e sem maioria o regime fica, sem prazo nem nova votação. Em 1925 só o Sarre tem prazo, janeiro de 1935. Desligada, o prazo não é lido.";
        /// Who governs (`crate::governing`, `data/politics/governing.ron`, docs/politics.pt-BR.md, "Quem
        /// governa"): each country keeps the interest groups its government rests on, which change only
        /// with the form of government, a new country or a cabinet fallen in a war; in the laws a
        /// country without a player chooses, the others and the discontented weigh less. Off: every
        /// group weighs its clout.
        Experiment who_governs = false,
            "Quem governa: cada país guarda os grupos de interesse em que o governo se apoia. Em vinte países a lista de 1925 vem de uma fonte; nos outros, de uma tabela aproximada pela forma de governo e pelo voto. Ela só muda quando muda a forma de governo, quando um país nasce ou quando o gabinete cai numa guerra. Na escolha das leis do país sem jogador, quem está fora do governo, ou quem está dentro e perdeu com as leis desde a posse, pesa metade. Desligada, cada grupo pesa a sua força.";
    }
    Diplomacy {
        /// Item 3 of the independence study (`docs/borders.pt-BR.md`, "Por que a metrópole nunca
        /// recusa"): the international cost of holding a unit is the anticolonial countries'
        /// goodwill times the unit's share of the world's colonial people, not the whole of it for
        /// every unit. Read only with `independence`. Off: every unit costs the whole goodwill.
        Experiment account_by_people = false,
            "Independência: o custo internacional de manter uma colônia cresce com a parte dela na população colonial do mundo; uma ilha pequena deixa de custar à metrópole o mesmo que uma colônia grande.";
        /// Item 3 of the independence study: the value in the metropole's account of a unit is the
        /// FN20b value (`independence::colony_terms`: tribute, captive market, capital and settlers)
        /// with `colonial_value` and `war` (the captive market's share is the colonial war's). Read
        /// only with `independence`. Off: the tribute alone.
        Experiment account_full_value = false,
            "Independência: com o valor colonial e a guerra ligados, a metrópole pesa contra o custo o valor completo da colônia (tributo, mercado cativo, capital e colonos), e não só o tributo.";
        /// Link 4 of 1929-1960 (`shadow::AiCrisis`, docs/ai.pt-BR.md, "A agenda de expansão"), with
        /// `ai_crisis` and `history_agendas`: an agenda of expansion is a motive of its own to demand
        /// land of those it is against, one state over the border at a time, with a higher appetite
        /// for risk. Off: the agendas only weigh in demands that have another motive.
        Experiment agenda_demands = false,
            "Com as crises da IA e as agendas ligadas, uma agenda de expansão vira motivo de exigência: sem eleições livres, Alemanha, Itália e Japão pedem aos países que a agenda cita um estado vizinho por vez, uma vez por ano, aceitando mais risco. Desligada, a agenda só pesa numa exigência que já tem outro motivo.";
        /// GV1 (`agenda_tension`, docs/relations.pt-BR.md, "A tensão das agendas"), with
        /// `history_agendas`: an agenda that rearms against a country raises the hostility between
        /// the two, over years while its condition holds, and the tension fades after. Off: the
        /// agendas weigh only in the AI's own choices.
        /// See `relations.ron`.
        Experiment agenda_tension = false,
            "Com as agendas históricas ligadas, a agenda de quem se rearma contra um país aumenta a hostilidade entre os dois: a tensão sobe em cerca de 4 anos enquanto a condição da agenda vale e cai pela metade a cada 2 anos depois. Desligada, a agenda pesa só nas escolhas da própria IA.";
        /// FN15 (`alliance::deals`, docs/ai.pt-BR.md, "Garantia, não agressão e o jogador"): with
        /// `ai_alliance`, the stronger of a pair with the same main enemy guarantees the weaker's
        /// borders when only it would honour a mutual defence; two hostile countries with their main
        /// enemies elsewhere sign a non-aggression pact; and the pairs with the player are proposed
        /// to the player at the table. Off: mutual defences between AIs only.
        Settled ai_agreements = false,
            "Com as alianças da IA ligadas, o mais forte garante as fronteiras do mais fraco quando só ele honraria uma defesa mútua, dois países hostis com o inimigo principal em outro lugar assinam não agressão, e a IA propõe esses acordos ao jogador pela mesa.";
        /// IA16, the AI's alliances (`alliance`, the owner's IA16): with `war`, each January two
        /// countries without a player whose main enemy is the same sign a mutual defence when both
        /// would honour it by the account of IA4 (the enemy's power over the two together).
        /// See `docs/ai.pt-BR.md`, `data/diplomacy/shadow.ron`.
        Settled ai_alliance = false,
            "Com a guerra ligada, a cada janeiro dois países sem jogador que têm o mesmo maior inimigo assinam uma defesa mútua por dez anos, quando os dois honrariam a chamada pela conta do preço de trair contra o custo de entrar.";
        /// FN10 (`shadow`, docs/ai.pt-BR.md, "Exigir por causa e agravo"): with no territorial
        /// motive, the AI demands a reparation for the breaches the other committed against it, or
        /// for its NB1 grievance, under IA13's thresholds. Needs `ai_crisis`. Off: only claims.
        /// See `data/diplomacy/shadow.ron`.
        Settled ai_cause = false,
            "A IA também exige reparação em dinheiro por um acordo quebrado contra ela ou pelo ressentimento do bloqueio, com os mesmos limiares das exigências por território.";
        /// IA13, the AI's crises and wars (`shadow::AiCrisis`; the owner's IA13, 2026-12-02): with
        /// `war` and `crisis`, an AI country makes the demand the shadow would make, only for a
        /// territorial claim whose states `claims.ron` names, opens a real crisis, and on a refusal
        /// declares when its reachable power is at least `war_ratio`, or backs down. Needs
        /// `negotiation` and `ai_peace` (the loser's peace is signed at the table, and the declarer
        /// accepts its own victory; the owner's NEG1). Off: the AI only answers crises.
        /// See `docs/ai.pt-BR.md`, `data/diplomacy/shadow.ron`.
        Settled ai_crisis = false,
            "Os países da IA passam a exigir de verdade os territórios que reivindicam: abrem a crise, e, recusados, declaram guerra quando o poder que alcançam basta, ou recuam. Precisa da mesa de negociação e da paz da IA: a paz de quem perde é assinada na mesa, e quem declarou aceita a própria vitória.";
        /// FN16, the AI denounces or breaks a pact (`denounce`, the owner's FN16): each January a
        /// country without a player leaves a security pact whose defence it would not honour by IA4's
        /// account against the partner's main enemy, weighted by that enemy's hostility; with notice
        /// it denounces, without it breaks. Needs `ai_alliance`.
        /// See `docs/ai.pt-BR.md`.
        Settled ai_denounce = false,
            "Com as alianças da IA ligadas, a cada janeiro o país sem jogador sai de um pacto de defesa que não honraria contra o maior inimigo do parceiro, pesado pela hostilidade desse inimigo: com aviso denuncia, e o pacto acaba quando o aviso vence; sem aviso quebra, e perde reputação pelo custo de um ano das suas forças.";
        /// EP1, the AI's economic pressure (`pressure`): each quarter a country without a player
        /// raises its tariff on a partner it is hostile to and depends little on, in steps, and
        /// lowers it the same way; embargoes only at war or in a crisis; never against a supplier
        /// without a substitute. Needs the relations' data (loaded with it).
        /// See `docs/ai.pt-BR.md`, `data/diplomacy/relations.ron`.
        Settled ai_economic_pressure = false,
            "O país sem jogador sobe em degraus a tarifa contra quem hostiliza e de quem compra pouco, e a baixa do mesmo jeito quando a hostilidade cai; embarga só em guerra ou com crise aberta; nunca pressiona quem é o único fornecedor de algum bem.";
        /// The AI answers a call to war by the account (`war::third::honour_account`, the owner's
        /// IA4): the price of betraying against the cost of entering. Off: the AI honours every call.
        Settled ai_honour = false,
            "O país sem jogador chamado à guerra por um acordo honra pela conta: entra quando o preço de trair cobre o custo de entrar; senão, fica de fora e paga a quebra.";
        /// GV1 (`shadow::AiCrisis`, docs/ai.pt-BR.md, "Terra perdida e minoria"), with `ai_crisis`:
        /// the AI demands too the states it held in 1925 and lost to the other, and those over the
        /// border where most people are of its culture, by IA13's thresholds. Off: only the claims.
        /// See `claims.ron`.
        Experiment ai_land_demands = false,
            "Com as crises da IA ligadas, um país da IA também exige os estados que tinha em 1925 e perdeu para o outro, e os do outro lado da fronteira onde a maioria é da sua cultura, com os mesmos limites de hostilidade, força e custo; ex-colônia não é exigida de volta. Desligada, só as reivindicações abertas viram exigência.";
        /// The payments between governments that a treaty signed by the start date already fixed for
        /// later years change on their date (`treaty::annuity_steps`, docs/treaties.pt-BR.md, "Os
        /// degraus da anuidade"): of the scenario, the Dawes plan's. A line whose payment an
        /// agreement changed is no longer moved. Off: the first year's payment lasts.
        Experiment annuity_steps = false,
            "A anuidade que um tratado anterior a 1925 já tinha marcado para os anos seguintes muda na sua data. No cenário é só a reparação alemã do Plano Dawes: 1 bilhão de marcos-ouro no primeiro ano, subindo até 2,5 bilhões a partir de setembro de 1928. Se um acordo mudar a anuidade, vale o acordo. Desligada, a Alemanha paga para sempre a anuidade do primeiro ano.";
        /// NB1, the neutral harmed by a blockade (`war::grievance`): with `war`, a country at peace
        /// whose trade with a blockaded one is cut accumulates a grievance against the blockader by
        /// the share of its trade cut, which falls slowly without a cut; it is a term of the relations'
        /// hostility. Going to war over it is the AI's crisis (IA13). Saves the grievances (version 61).
        /// See `docs/ai.pt-BR.md`, `data/diplomacy/relations.ron`.
        Settled blockade_grievance = false,
            "Com a guerra ligada, o país em paz que perde o comércio com um país bloqueado guarda um agravo contra quem bloqueia, pela parte do comércio que perdeu; o agravo piora a relação entre os dois e cai devagar quando o bloqueio acaba.";
        /// H4, the casus belli (`war::casus_belli`, `relations.ron`, `casus_belli`;
        /// `docs/history-rails.pt-BR.md`, HR1 and HR2): a cause, an open claim or an open entry's
        /// war milestone gives a casus belli; a demand without one costs general reputation (with
        /// `reputation`) and a grudge of the others that enters the hostility and fades. The AI
        /// (IA13) counts the reputation in its cost. Loads the relations' data. Off: the casus belli
        /// is the cause alone and a demand without one costs nothing (W1).
        Choice casus_belli = false,
            "Com a guerra ligada, uma exigência tem motivo de guerra quando quem exige tem uma causa, uma reivindicação aberta ou um marco de guerra de uma entrada histórica aberta contra o alvo; a exigência sem motivo custa reputação geral e deixa os outros países mais hostis a quem exigiu, por um tempo.";
        /// RV2 (`claim_memory`, docs/relations.pt-BR.md, "Reivindicações"): a claim that stops
        /// weighing leaves its part of the hostility, which falls month by month: half in two years
        /// with the land handed over, in 17 with the claim closed by a treaty or its date. Off: the
        /// part vanishes that month.
        /// See `relations.ron`.
        Experiment claim_fades = false,
            "Quando uma reivindicação deixa de pesar, a parte dela na hostilidade entre os dois países cai aos poucos: metade em cerca de 2 anos se a terra foi entregue, metade em cerca de 17 se ela acabou por tratado ou pela data de fim com a terra ainda nas mãos do alvo. Desligada, a parte some no mês.";
        /// War item 5 (`docs/war.pt-BR.md`, the China–Japan loop): IA13's claim on states moves a
        /// demand only while the target holds one of them. Read with `ai_crisis`. Off: the claim's
        /// dates alone, and a claim already won is demanded again every `cooldown_months`.
        Settled claim_held = false,
            "A IA só exige um estado reivindicado enquanto o alvo ainda o tem: uma reivindicação já ganha deixa de abrir crise a cada cinco anos.";
        /// War item 5 (`docs/relations.pt-BR.md`, "Reivindicações"): a claim that names states weighs
        /// (hostility, casus belli, the AI's fronts and demands, a third country's entry in a war)
        /// only while the target holds one of them, and again if it takes one back. Off: the claim's
        /// dates alone, and land already handed over goes on feeding the hostility.
        Experiment claim_land = false,
            "Uma reivindicação que nomeia estados só pesa (na hostilidade, no casus belli, nas frentes e exigências da IA e na entrada de terceiros numa guerra) enquanto o alvo ainda tem um deles, e volta a pesar se ele retomar a terra.";
        /// RV1 (`docs/relations.pt-BR.md`, "Reivindicações"): while the claimant recognises the
        /// target's border by an agreement in force (`Recognition` with `border`), its claim does not
        /// weigh, in the same places as `claim_land`; it returns if the agreement ends or is broken.
        /// Off: the clause does not touch the claim.
        Experiment claim_treaty = false,
            "Enquanto quem reivindica reconhece a fronteira do alvo por um acordo em vigor, a reivindicação não pesa (na hostilidade, no casus belli, nas frentes e exigências da IA e na entrada de terceiros numa guerra); ela volta se o acordo acabar ou for rompido.";
        /// SA1 (`relations::Claim::demand_from`, docs/relations.pt-BR.md, "Data da exigência"): where
        /// a treaty in force fixes when the fate of the land is settled, its claimant waits for that
        /// year to demand it, have a casus belli for it or enter another's war for it. Off: it may from
        /// the first year of the claim.
        /// See `claims.ron`.
        Experiment claim_waits_treaty = false,
            "Onde um tratado em vigor marca quando se decide o destino de uma terra, quem a reivindica espera esse ano: antes dele não a exige, não tem motivo de guerra por ela nem entra em guerra alheia para tomá-la, a IA dele não propõe comprá-la, e a reivindicação só pesa na hostilidade. Em 1925 só o Sarre tem data, 1935. Desligada, a exigência vale desde o primeiro ano da reivindicação.";
        /// Crises and declaration (`docs/war.pt-BR.md`, "Crise e declaração"): demands with a
        /// deadline, answered by the AI by the force against the share asked for, and war declared
        /// on a refusal. Needs `forces`. Off: no crisis opens.
        /// The monthly step of the agreements in force (`treaty_system`, docs/treaties.pt-BR.md):
        /// tribute paid and tested, and the agreements whose fixed term ran out end in January.
        /// Off: agreements never end by their term and nothing is paid.
        Settled clause_tests = false,
            "Os acordos em vigor são testados todo mês: o tributo é pago e cobrado, e o acordo com prazo acaba quando o prazo vence.";
        /// FN20, the colonial war's cost (`war::colonial::too_costly`; the owner's FN20,
        /// 2026-12-03): with `war`, a metropole without a player gives up a colonial war when the
        /// war costs it more a year (its men tied in the unit times its military spending) than the
        /// colony sends it. Off: it gives up only by its war support.
        /// See `docs/war.pt-BR.md`.
        Experiment colonial_cost = false,
            "Na guerra colonial, a metrópole sem jogador desiste quando a guerra custa mais por ano do que a colônia rende a ela.";
        /// FN20b, the colony's value (`borders::independence::colony_terms`; the owner's FN20b,
        /// 2026-12-03): with `colonial_cost`, the value the metropole weighs reads, besides the
        /// tribute, the captive market, the income of the colony's owners and that of its settlers.
        /// Off: the tribute alone.
        /// See `docs/war.pt-BR.md`.
        Experiment colonial_value = false,
            "O valor da colônia para a metrópole soma ao tributo o mercado cativo, a renda dos donos e a dos colonos.";
        /// NLD4, migration between the metropole and its colonies (docs/borders.pt-BR.md, "A Holanda
        /// de 1995", item 4): the internal move from a state of the metropole to a city of a colony
        /// of the same market, or back, weighs the distance between their centres of population as
        /// the migration between countries does (`demography::migration::distance_weight`). Off: the
        /// colony is next door.
        Settled colony_migration_distance = false,
            "Independência (decisão NLD4): a migração interna entre a metrópole e uma colônia do mesmo mercado pesa a distância entre os dois centros de população, como a migração entre países; desligada, a colônia fica na porta ao lado.";
        /// MC1, one road between the metropole and its colonies (docs/borders.pt-BR.md, "Uma estrada
        /// só"): the internal migration no longer crosses between them, to a city or to a frontier,
        /// and the metropole and the colonies rank their best-paying cities apart. Who crosses does
        /// it by the migration between territories (`demography::migration::plan`), with a passage,
        /// a cap and a diaspora. Off: both roads carry people.
        Experiment colony_one_road = false,
            "Independência (decisão MC1): entre a metrópole e as colônias só passa quem vai pela migração entre territórios, com passagem, teto e diáspora; a migração interna fica dentro de cada lado. Desligada, a mesma viagem tem os dois caminhos.";
        /// The pace of the colonies (docs/borders.pt-BR.md, "Ritmo das colônias"): with
        /// `self_rule_literacy`, self-rule slows a movement (`self_rule_pace` of
        /// `data/borders/independence.ron`) where the law's discrimination, at the bound of its
        /// condition, froze it; and the refused units past the mark of the revolt break away one a
        /// week for each metropole. Read only with `independence`. Off: one per mille a year under
        /// self-rule, and every revolt of a year on 2 January.
        Experiment colony_pace = false,
            "Ritmo das colônias: o governo próprio atrasa o movimento de independência em vez de o congelar, e as colônias prontas para a revolta depois de uma recusa se separam uma por semana em cada metrópole. Precisa de `self_rule_literacy`. Desligada, o movimento sob governo próprio anda 1 por mil ao ano, e todas as revoltas do ano começam em 2 de janeiro.";
        /// AL11 (`war::arms`, docs/war.pt-BR.md, AL11): the control commission works only on the
        /// country's own territory, so a secret breach kept abroad (AL10) is found at the
        /// intelligence's rate, without the commission's factor. Needs `arms_abroad`. Off: the
        /// commission multiplies the chance wherever the breach is.
        Settled commission_territory = false,
            "A comissão de controle só inspeciona o território do próprio país: a quebra secreta guardada no território de um parceiro não é achada mais depressa por ela.";
        /// A country is not for sale (`treaty_table::ends_undefeated`, docs/treaties.pt-BR.md, "O país
        /// não se vende"), with `negotiation` and `war_support`: at war, the AI signs its union with the enemy,
        /// or the cession of its last state, only once defeated (its government fell: support spent or the
        /// land overrun), whatever it is paid. Off: land has no price in war, and any balance above zero
        /// buys the whole country.
        Experiment country_not_for_sale = false,
            "Em guerra, a IA só assina a união com o inimigo, ou a cessão do último estado que tem, depois de derrotada: o governo caiu, por falta de apoio ou com a terra tomada. Dinheiro não muda a resposta. Precisa de `negotiation` e `war_support`. Desligada, a terra não tem preço em guerra, e qualquer saldo positivo compra o país inteiro.";
        /// The crises between countries (`crisis`, docs/war.pt-BR.md): the demand, the escalation and
        /// the calls of the allies. Off: no country opens a crisis.
        Settled crisis = false,
            "Crises com prazo: um país exige, o outro aceita ou recusa pela força de cada lado, e a recusa pode virar guerra.";
        /// The creditor weighs a debt revision by what the ledger will pay (`debt_worth`,
        /// docs/treaties.pt-BR.md, "Quanto vale a dívida"): until the principal ends, with the
        /// payments already fixed for later years and the default the limit foresees. Off: the
        /// yearly payment of today times the years left, whatever the principal.
        Experiment debt_worth_by_flow = false,
            "Na mesa, a revisão de uma dívida entre governos vale pelo que ainda vai ser pago: até o principal acabar, com as anuidades já marcadas e com o calote que o limite do serviço sobre a receita faz prever. Desligada, vale a anuidade de hoje vezes os anos que faltam, e o principal não conta.";
        /// AD1, the AI asks for relief (`relief_ask`, docs/treaties.pt-BR.md, "A IA que pede
        /// alívio"): a year without payments in a panic, in any month, and a lower payment for longer
        /// in January when the service is high, up to what the creditor would accept. Needs
        /// `negotiation` and `relief_small_loss`. Off: only a player asks.
        Experiment debtor_asks_relief = false,
            "O país sem jogador pede alívio a quem deve: em pânico, um ano sem pagar; em janeiro, com serviço acima de um décimo da receita, anuidade menor por prazo mais longo. Só pede o que o credor aceitaria. Precisa de negotiation e relief_small_loss. Desligada, só o jogador pede.";
        /// PG1b (docs/treaties.pt-BR.md, "Exigência de crise"), with `crisis`: a payment demanded in a
        /// crisis and accepted goes at sight up to the target's cash plus the year's deficit of PG1, and
        /// the rest becomes a debt to the demander of twenty years at 5 %. Off: the whole amount leaves
        /// the treasury, whatever is in it.
        Experiment demand_rest_as_debt = false,
            "O dinheiro exigido numa crise e aceito sai à vista até o caixa mais um ano do déficit que a regra do orçamento admite; o que falta vira dívida com quem exigiu, em 20 anos, parcela igual, a 5 % ao ano. Desligada, o valor inteiro sai do Tesouro de uma vez, com ou sem caixa.";
        /// A peace at no loss is a peace (`treaty_table::ends_war`, docs/treaties.pt-BR.md, "A paz que não
        /// custa"), with `negotiation`: the AI accepts a treaty between the two leaders of a war whose balance
        /// is exactly zero, as when its forces buy nothing and the end of the war saves it nothing. The
        /// war ends on the day of the signature (`war::system::end_signed`), and the AI may repeat a refused
        /// proposal six months after the refusal (`treaty_table::Table::propose_by`). Off: only a balance
        /// above zero is accepted, the war ends a week later and a refusal blocks until the table forgets it.
        Experiment even_peace = false,
            "Em guerra, a IA aceita o acordo entre os líderes dos dois lados que não lhe dá nem lhe tira nada, como quando as forças dela não compram nada e o fim da guerra não lhe poupa gasto. A guerra acaba no dia da assinatura, e a IA pode repetir uma proposta seis meses depois da recusa. Precisa de `negotiation`. Desligada, a IA só aceita acordo com saldo acima de zero, a guerra acaba uma semana depois e a recusa vale até a mesa esquecê-la.";
        /// The first year's trade in diplomacy (`docs/trade.pt-BR.md`, "O primeiro ano"): while no
        /// year has closed, the dependence the AI's tariffs read, the hostility's trade, the influence's
        /// trade channel, the neutrals' grievance and the price of a tariff clause read the year so far,
        /// against the output of the same weeks. Off: until 1 January 1926 some of them see no
        /// trade at all, and the others weigh some weeks of trade against a whole year's output.
        Experiment first_year_trade = false,
            "No primeiro ano da partida, a diplomacia lê o comércio das semanas já corridas: de quem o país depende antes de sobretaxar, quanto o comércio acalma a relação, a influência pelo comércio, o agravo do neutro e o preço de uma cláusula de tarifa. Desligada, até janeiro de 1926 a IA acha que não depende de ninguém e pode sobretaxar o maior fornecedor.";
        /// A country without land is no longer a country (`crate::extinct`, docs/borders.pt-BR.md, "O
        /// país que deixou de existir"): the day it loses its last region its open proposals close with
        /// the reason, its agreements end, and it leaves the crises, the wars and the calls to war; the
        /// AI neither proposes to it nor in its name, and it is nobody's enemy. An old save takes it up
        /// when opened. Off: an annexed country goes on proposing and being an enemy.
        Experiment gone_countries_leave = false,
            "O país que perde a última região deixa de ser parte: as propostas abertas dele fecham com o motivo, os acordos dele terminam (um acordo de vários segue sem ele), ele sai das crises, das guerras e dos chamados à guerra, a IA não propõe nada a ele nem em nome dele, e ele não é inimigo, rival nem reivindicante de ninguém. País ocupado numa guerra aberta ainda existe. Um save antigo passa a valer assim ao abrir. Desligada, um país anexado segue propondo acordos e contando como inimigo.";
        /// H8, the starting rule "historical pressure" (`historical_pressure`;
        /// `docs/history-rails.pt-BR.md`, "Regras de partida", HR11): switches H2 to H7 on together
        /// (`casus_belli`, `characters`, `history_agendas`, `history_entries`, `history_pressure`,
        /// `history_war_push`). Only this configuration is meant to follow the century; off, the
        /// history follows the simulated causes alone, with no promise of a historical result.
        Choice historical_pressure = false,
            "A regra de partida da fase 7: liga juntas as entradas históricas, a pressão histórica, o motivo de guerra, a pressão popular na IA, as agendas e os personagens; só ligada o jogo tenta seguir o século XX, e desligada a história segue só as causas simuladas, sem promessa de resultado histórico.";
        /// H6, the agendas of wave 1 (`agendas`, `data/history/agendas.ron`;
        /// `docs/history-rails.pt-BR.md`, "IA estratégica", HR14): an agenda of GER, ITA, JAP, SOV,
        /// USA, GBR, FRA or CHN holds while its condition holds and adds a named term (`agenda`) to
        /// the value of IA13's demand and FN11's war against its targets, to IA15's drive to rearm,
        /// and to the hostility by which IA16 chooses the main enemy; it never picks the action.
        /// Off: no term.
        Choice history_agendas = false,
            "As agendas históricas da Alemanha, Itália, Japão, URSS, Estados Unidos, Grã-Bretanha, França e China valem enquanto a condição delas vale e somam, com o nome de agenda, ao valor que a IA dá a exigir e a entrar em guerra contra os alvos, ao impulso de rearmar e à escolha do inimigo principal nas alianças; a agenda nunca escolhe a ação sozinha.";
        /// H2, historical entries that measure (`history_entries`, `data/history/entries.ron`,
        /// `docs/history-rails.pt-BR.md`): each entry opens in its window when its condition holds,
        /// records the month each milestone comes and closes; nothing else reads it yet. Off: no entry
        /// is followed.
        Choice history_entries = false,
            "As entradas históricas da onda 1 abrem na janela quando a condição vale e anotam o mês de cada marco; só medem, para o placar.";
        /// The entries of the interwar years (`data/history/entries_interwar.ron`,
        /// `docs/history-rails.pt-BR.md`, "Entradas de 1925 a 1933"), after those of
        /// `history_entries`: they open, mark and push as the others. Needs `history_entries`. Off:
        /// none of them is followed.
        Experiment history_entries_interwar = false,
            "As entradas históricas de 1925 a 1933 se somam às da onda 1: dezesseis de lei, com vinte e três marcos, que empurram o movimento que pede a lei quando há um, e doze do mundo, com marcos de acordo, padrão-ouro, posse de território e soberania, que só anotam. Precisa de `history_entries`.";
        /// H3, the historical pressure (`history_pressure`, `data/history/pressure.ron`,
        /// `docs/history-rails.pt-BR.md`): an open historical entry multiplies the margin of the
        /// movements it pushes, up to as much again, by its proximity to the entry's preconditions
        /// and its window; a zero margin stays zero. Needs `history_entries`. Off: no factor.
        Choice history_pressure = false,
            "Uma entrada histórica aberta multiplica a margem dos movimentos que empurra, até o dobro, conforme o mundo está perto das condições dela e dentro da janela; margem zero continua zero. Precisa das entradas históricas.";
        /// H5, the popular pressure (`history_pressure::war_push`; `docs/history-rails.pt-BR.md`,
        /// "Casus belli e pressão popular"): an open entry's war milestone not reached yet adds its
        /// historical pressure to the value of the AI's demand on the target (IA13) and to the gain
        /// of entering a war against it (FN11), named `push` in the record; it never touches the
        /// result. Needs `casus_belli`, `history_entries` and `history_pressure`. Off: no term.
        Choice history_war_push = false,
            "Com o casus belli e a pressão histórica ligados, o marco de guerra de uma entrada histórica aberta soma a pressão histórica dela ao valor que a IA dá à exigência contra o alvo e ao ganho de entrar numa guerra contra ele, com o nome de pressão popular; nunca mexe no resultado da guerra.";
        /// Independence by movement (`borders::independence`, docs/borders.pt-BR.md section 11):
        /// colonial units demand, the metropole answers by account, a refusal can end in revolt.
        Settled independence = false,
            "Os movimentos de independência das colônias pedem resposta à metrópole, e a recusa pode virar revolta.";
        /// The influence's trade and investment channels (`influence::Ties`, docs/influence.pt-BR.md
        /// 13c) read trade by pair and the foreign stakes. Off, both stay dormant.
        Experiment influence_ties = false,
            "O que um país vende a outro e o que tem investido nele pesam na influência que tem sobre ele.";
        /// RV3, step 1 (`treaty_table::locked`, docs/treaties.pt-BR.md, "A terra na mesa"), with
        /// `negotiation`: in peace the AI signs no treaty that gives away its land or renounces its
        /// claim, whatever it is paid. Off: the account values both at nothing, and any payment buys
        /// them.
        Experiment land_not_for_sale = false,
            "Em paz, a IA não assina tratado que entregue terra sua (estado, país libertado ou união) nem que renuncie a uma reivindicação sua, seja qual for o pagamento. Entre países em guerra nada muda. Desligada, a conta do tratado dá valor zero aos dois, e qualquer pagamento os compra.";
        /// RV3, step 2 (`treaty_table::land_worth`, `data/diplomacy/land_sales.ron`), with
        /// `land_not_for_sale`: in peace the AI sells and buys colonies at 20 years of what they
        /// produce, and asks for what is missing. Off: no land is for sale.
        /// See `docs/treaties.pt-BR.md`.
        Experiment land_price = false,
            "Com `land_not_for_sale`: em paz, a IA vende e compra colônia por 20 anos do que ela produz, e contrapropõe pedindo o que falta. Mandato da Liga, terra arrendada e o norte da Argélia não se vendem. Desligada, nenhuma terra está à venda.";
        /// The record of each line of the ledger of debts between governments (`treaty::Ledger`,
        /// docs/treaties.pt-BR.md): what was paid and written off, and a line that ends stays in
        /// `Ledger::closed`. Off, a line that ends leaves the ledger and nothing is recorded.
        Settled ledger_record = false,
            "Cada linha do livro de dívidas entre governos guarda o que foi pago e perdoado, e a que acaba fica no registro.";
        /// FN18, the lost territory feeds politics (`relations::lost_territory`,
        /// docs/relations.pt-BR.md, "Território perdido"): each January the indicator
        /// `lost_territory` of the metropole is the 1925 land another holds and the country's people
        /// in a neighbour's metropole, per mille of its people, so `revisionism` grows where it and
        /// the unemployment pass their bars. Read at load (`data/diplomacy/relations.ron`). Off: the
        /// indicator is not measured and the movement does not grow.
        Settled lost_territory = false,
            "O território perdido desde 1925 e o povo do país no vizinho alimentam o movimento revisionista.";
        /// The negotiation table (`treaty_table`, docs/treaties.pt-BR.md section 13): proposals
        /// answered by the AI in the first week by the same account the player sees, counters, and
        /// denunciations. Off: proposals wait on the table and nothing is answered.
        Settled negotiation = false,
            "A mesa de negociação: o outro país responde às propostas, faz contrapropostas e pode denunciar acordos.";
        /// The overlord defends its subject (`docs/treaties.pt-BR.md`, section 7): when the bundle of
        /// the subject's grade holds a defence given by the overlord, a war or a demand against the
        /// subject calls the overlord in, as a defence agreement would. Read from the bond of the
        /// day, so it ends with it. Needs `crisis`. Off: the overlord of 1925 is never called.
        /// See `data/diplomacy/clauses.ron`.
        Experiment overlord_defends = false,
            "O suserano defende o súdito: quando alguém exige terra do súdito ou o ataca, o suserano é chamado para o lado dele, como numa aliança defensiva, enquanto o vínculo durar.";
        /// A pact is made by who can keep it (`crate::pact_reach`, docs/ai.pt-BR.md, "Alcance nos
        /// pactos"), with `ai_alliance`: the AI proposes and accepts an alliance or a guarantee only when
        /// a force that counts arrives, by land or with its navy, at whoever it defends, the common
        /// enemy arrives too, and whoever promises has an interest there; a non-aggression, only
        /// between two that can attack each other. A country neutral by tradition
        /// (`data/diplomacy/neutrals.ron`) signs neither alliance nor guarantee. Off: a common enemy is
        /// enough, at any distance.
        Experiment pact_by_reach = false,
            "Uma aliança, uma garantia ou uma não agressão só sai entre quem pode cumpri-la. Na aliança e na garantia, uma força que conte precisa chegar a quem é defendido, por terra ou com a marinha; o inimigo comum também precisa chegar; e quem promete precisa ter interesse ali: vizinho, mesma região, comércio, acordo em vigor ou ser grande potência. A não agressão só sai entre dois países que podem se atacar. País neutro por tradição não dá nem recebe aliança ou garantia, enquanto não estiver em guerra. Precisa de `ai_alliance`. Desligada, basta o inimigo comum, a qualquer distância.";
        /// PG1, a payment at sight within the cash (`treaty_table::unpaid`, docs/treaties.pt-BR.md, "À
        /// vista até onde o caixa vai"), with `negotiation`: a treaty signed at the table moves at most the
        /// payer's cash plus a year of the deficit the budget rule allows it (5 % of GDP, falling to
        /// nothing at a debt of 150 % of GDP); between countries at war with each other there is no limit
        /// (PG1a). Off: the whole amount leaves the treasury, whatever is in it.
        Experiment payment_within_cash = false,
            "Na mesa de negociação, um país só paga à vista o que tem em caixa mais um ano do déficit que a regra do orçamento admite (5 % do PIB, caindo a zero quando a dívida chega a 150 % do PIB); a IA que paga oferece até esse limite. Entre países em guerra não há limite. Desligada, o valor inteiro sai do Tesouro na assinatura, com ou sem caixa.";
        /// GF1 (`rivalry`, docs/relations.pt-BR.md, "A rivalidade entre potências"): two great powers
        /// of opposed regimes and near in size become rivals over ten years after a war between great
        /// powers ends or one falls, and the hostility between them rises. Off: no rivalry is kept.
        Experiment power_rivalry = false,
            "Duas grandes potências de regimes opostos e tamanho próximo viram rivais ao longo de 10 anos depois que acaba uma guerra entre grandes potências ou que uma delas cai, e a hostilidade entre as duas sobe. A rivalidade se desfaz no mesmo ritmo quando um dos lados muda de regime, fica para trás ou assina um acordo com o outro.";
        /// The private debt goes with the fund that owes it (docs/borders.pt-BR.md, "Dívida privada
        /// na mudança de fronteira"): when land changes owner, the same share of the debt as of the
        /// investment fund, all of it at an annexation. Needs `private_debt`; read with the rules
        /// (`GameData::rules_with`). Off: the debt stays with the old owner, even one that is gone.
        Experiment private_debt_follows = false,
            "Quando um território muda de dono, a dívida privada vai junto com o fundo de investimento, na mesma proporção: o país que nasce leva a parte dele e a anexação leva tudo. Precisa de `private_debt`. Desligada, a dívida fica com o antigo dono, mesmo que ele tenha deixado de existir.";
        /// The relations' measures (`relations`, docs/ai.pt-BR.md, slice 1): power (the CINC),
        /// lost territory, hostility by pair, threat and role, read only, for the interface. Read
        /// at load (`data/diplomacy/relations.ron`). Off: not loaded.
        Settled relations = false,
            "Mede o poder, a ameaça e a hostilidade entre os países, só para leitura: nenhuma decisão da IA ainda depende disso.";
        /// AD4, a creditor takes a small loss (`debt_relief`, docs/treaties.pt-BR.md, "O alívio com
        /// perda pequena"): up to a tenth of what the debt is worth, from a debtor whose service is
        /// high or who is in panic, once every five years but for a panic. Needs
        /// `debt_worth_by_flow`. Off: any loss is refused.
        /// See `data/diplomacy/clauses.ron`.
        Experiment relief_small_loss = false,
            "Na mesa, o credor aceita perder até um décimo do que a dívida vale para aliviar um devedor com serviço acima de um décimo da receita ou em pânico, uma vez a cada cinco anos; no pânico, o prazo não conta (valores de desenho). Precisa de debt_worth_by_flow. Desligada, qualquer perda é recusada.";
        /// The reputation of each country's breaches (`treaty::Reputation`, docs/treaties.pt-BR.md
        /// 9.4, owner's decisions P1–P3): a breach weighs on the reputation of its kind, a tenth of
        /// it is forgotten each year, a change of regime halves the security one, and the table
        /// discounts each promise by it. Off: breaches are recorded and give causes, nothing more.
        Settled reputation = false,
            "Cada país guarda a reputação dos acordos que quebrou, que pesa na mesa de negociação.";
        /// NLD3, the debt at a secession (docs/borders.pt-BR.md, "Dívida na separação"): the public
        /// debt follows the income of every state that leaves, colonies included, as Indonesia took
        /// its share at the Round Table of 1949. Read with the rules (`GameData::rules_with`). Off:
        /// only the metropole states take debt, and a colony is born without.
        Settled secession_debt = false,
            "Independência (decisão NLD3): na separação, a dívida pública da metrópole se reparte pela renda de todos os estados que saem, colônias incluídas, como a Indonésia na Mesa Redonda de 1949; desligada, a colônia nasce sem dívida.";
        /// NLD2, trade preference after a secession (docs/borders.pt-BR.md, "Comércio preferencial
        /// depois da separação"): a country born of a secession and its old owner buy from each other
        /// as from home at the separation, and the preference falls in a straight line to none in
        /// `econ::trade::SECESSION_PREFERENCE_MONTHS` (the Commonwealth's preferences, the franc
        /// zone). Needs `trade_gross` and `trade_by_pair`. Off: as any pair.
        Settled secession_trade = false,
            "Independência (decisão NLD2): o país novo e a antiga metrópole compram um do outro como de casa na separação, e a preferência cai em linha reta até zero em 25 anos (preferências da Commonwealth, zona do franco). Precisa de `trade_gross` e `trade_by_pair`.";
        /// I2, self-rule by owner and bond (decision of 2026-11-18; `docs/borders.pt-BR.md`, "Ligar
        /// a regra"): the metropole's self-rule holds for its units of the same bond
        /// (`data/borders/colonial_bonds.ron`: crown colony, protectorate, mandate, integrated), not
        /// by the law for every colony. Read only with `independence`. Off: the law `trusteeship`.
        Experiment self_rule_by_bond = false,
            "Independência (decisão I2): o governo próprio que a metrópole concede vale para as colônias do mesmo tipo de vínculo (colônia da coroa, protetorado, mandato, território integrado), e não para todas pela lei.";
        /// I1, self-rule slows the independence movement and does not end it
        /// (`docs/borders.pt-BR.md`, "Ligar a regra"): the bound of the cause's self-rule condition
        /// (`colonial_self_rule` at most 400) rises with the unit's literacy by
        /// `self_rule_per_literacy` of `data/borders/independence.ron`. Read only with
        /// `independence`. Off: the bound of `movements.ron`.
        Experiment self_rule_literacy = false,
            "Independência (decisão I1): o governo próprio freia o movimento de independência sem apagá-lo; o limite da condição de governo próprio da causa sobe com a alfabetização da colônia.";
        /// The treaties already signed when the game starts and not yet in force enter on their date
        /// (`treaty::Agreement::entering`, docs/treaties.pt-BR.md, "Assinado antes de 1925"): of the
        /// scenario, the Nine-Power Treaty. Needs `treaties_in_force`. Off: they never enter.
        Experiment signed_treaties_enter = false,
            "O tratado já assinado em 1º de janeiro de 1925, mas ainda sem valer, entra em vigor na sua data. No cenário é só o das Nove Potências, em agosto de 1925: as oito potências prometem não atacar a China e consultar as outras, e nenhuma promete defendê-la. Tratado assinado depois não entra sozinho. Precisa de `treaties_in_force`. Desligada, ele nunca entra.";
        /// The countries under an overlord ask to leave too (`borders::independence::subject_units`,
        /// docs/borders.pt-BR.md, "O súdito também pede"): on the movement, the account and the
        /// answer of a colony, under the overlord's colonial law; the bond ends and no country is
        /// made. A dominion counts as governing itself and does not ask. Read only with
        /// `independence`. Off: only colonies ask.
        Experiment subjects_break_away = false,
            "Independência: o país súdito, como a Índia britânica ou o Iraque sob mandato, também pede para sair, pela mesma causa e com a mesma resposta das colônias: governo próprio, domínio, independência ou recusa; recusado e com gente bastante na rua, rompe. O vínculo acaba, e as dívidas, o exército, a moeda e os outros tratados do país continuam. O domínio, como o Canadá, já se governa e não pede. A ruptura ainda não gera guerra. Desligada, só as colônias pedem.";
        /// Tariff preference inside a bond (`crate::preference`, `data/diplomacy/preference.ron`,
        /// docs/treaties.pt-BR.md, "Preferência de tarifa entre quem tem vínculo"; the owner's OT1 to
        /// OT5): the table's account prices the clauses that cut a tariff, and each January a subject
        /// and its overlord, one of them with a high tariff, sign the same margin both ways if both
        /// gain. Needs `negotiation`, `treaties_in_force` and `trade_by_pair`. Off: the account does not
        /// price a tariff and the AI offers none.
        Experiment tariff_offers = false,
            "Preferência de tarifa entre quem tem vínculo: a mesa passa a dar valor às cláusulas que baixam tarifa (o que se exporta a mais, contra o que as próprias fábricas deixam de vender). Em janeiro, um domínio ou colônia da Coroa e o país que manda nele, quando um dos dois cobra tarifa alta, assinam por alguns anos o mesmo desconto nos dois sentidos, se os dois ganham. O jogador recebe a proposta na mesa. Desligada, a mesa não dá valor à tarifa e a IA não oferece desconto.";
        /// The treaties of 1925 in force as agreements (`treaty::TreatyState::seed_1925`,
        /// docs/treaties.pt-BR.md, "acordos em vigor"): their continuous clauses are what a crisis
        /// reads to call third parties, and what a breach is recorded against. Off: only the
        /// agreements signed in play are kept.
        Experiment treaties_in_force = true,
            "Os tratados de 1925 valem como acordos: chamam aliados para as crises e a quebra fica registrada.";
        /// The agreements of 1925 end on the date already fixed or promised when the game starts
        /// (`diplomacy::Treaty::term_end`, docs/treaties.pt-BR.md, "O prazo previsto"), and an
        /// agreement whose every clause passed its end leaves the list. Needs `treaties_in_force`.
        /// Off: they last until someone denounces them.
        Experiment treaty_terms = false,
            "Os acordos de 1925 acabam na data que já estava marcada ou prometida quando o jogo começa: as ocupações da Nicarágua e do Ruhr em 1925, a da Renânia e a união aduaneira do Sarre em 1935. O fim que a história só decidiu depois não entra. Precisa de `treaties_in_force`. Desligada, eles duram até alguém os denunciar.";
    }
    War {
        /// With `agenda_demands` (and `ai_budget`, `ai_mobilise`): who has such an agenda arms by what
        /// it lacks to impose it, takes the strongest conscription at once and throws off its caps on
        /// arms. Off: it arms by the threat, as anyone, and keeps the caps.
        Experiment agenda_rearms = false,
            "Com a exigência por agenda ligada, quem tem uma agenda de expansão se arma pelo que falta para impô-la, passa direto à conscrição mais forte e deixa os limites de armas dos tratados, com o custo da quebra. Desligada, arma-se pela ameaça, como os outros, e respeita os limites.";
        /// The AI's military budget by the threat (`war::budget`, the owner's IA5): a country
        /// without a player fixes its military spending as a share of GDP, the upkeep of its forces
        /// plus a part that grows with the threat in peace and with the war's support at war, through
        /// the levers of D3 and D5. Needs `relations`. Off: the military share of the state basket.
        /// See `docs/ai.pt-BR.md`.
        Settled ai_budget = false,
            "O país sem jogador decide o gasto militar como parcela do PIB: a manutenção das forças mais uma parte que cresce com a ameaça na paz e com o apoio à guerra na guerra, pelas mesmas alavancas do orçamento que o jogador usa.";
        /// N-IA, the AI reads the ally's umbrella and the risk of escalation (the owner's N-IA,
        /// 2026-12-03): with `ai_nuclear`, a country under an ally's tested bomb starts no programme
        /// and does not test; with `ai_crisis` or `ai_join_war`, the AI does not declare or enter a war
        /// whose chance of a nuclear escalation, over the weeks the rules count, passes their most.
        /// See `docs/ai.pt-BR.md`, `data/diplomacy/shadow.ron`.
        Settled ai_deterrence = false,
            "A IA lê o guarda-chuva nuclear do aliado e o risco de escalada: sob a bomba testada de um aliado que a defende, não começa programa nem testa; e não declara nem entra numa guerra cuja chance de virar guerra nuclear num ano passa de um décimo.";
        /// FN14 (`war::sea::ai_parts`, docs/war.pt-BR.md, "A frota da IA"): a navy without a player
        /// and without task forces escorts at its own gateway when its own trade was cut, and, weaker
        /// on the surface than its strongest enemy, sends its submarines to raid that enemy's trade
        /// at its gateway. Needs `war`. Off: the natural rule.
        Settled ai_fleet = false,
            "Com a guerra ligada, a marinha da IA escolta o próprio comércio quando ele é cortado e, mais fraca na superfície que o inimigo, manda os submarinos atacar o comércio dele.";
        /// FN13 (`war::fronts::ai_weights`, docs/war.pt-BR.md, "As frentes da IA"): an army without a
        /// player weighs a segment into a state it claims as an objective, and puts a reserve on the
        /// segments of its most threatening enemy. Needs `war`. Off: its men evenly on the line.
        /// See `data/military/war.ron`.
        Settled ai_fronts = false,
            "O exército da IA põe mais homens na frente dos estados que reivindica e guarda uma reserva na frente do inimigo mais forte.";
        /// FN11 (`war::join`, docs/ai.pt-BR.md, "Entrar na guerra em curso"): each month a country
        /// without a player and at no war enters a war under way on the winning side when the losing
        /// side holds its stake, by IA4's account with the stake's gain and IA13's thresholds. Needs
        /// `war`. Off: only the calls of the agreements bring a third party in.
        /// See `data/diplomacy/shadow.ron`.
        Settled ai_join_war = false,
            "Um país da IA entra numa guerra em curso, sem acordo que o chame, do lado que ganha, quando o lado que perde tem o que ele reivindica e a conta compensa.";
        /// IA15 (`war::mobilise`, the owner's IA15): each January a country without a player reads
        /// its military budget over its forces' floor (the drive) and, by it, asks for a stronger or
        /// weaker conscription law when the interest groups do not block it, moves its months of
        /// service (with `reserve_cohorts`) and turns its new science to military technology. Needs
        /// `ai_budget`, whose budget moves slowly: the drive lags the threat by years.
        /// See `docs/ai.pt-BR.md`, `data/military/peace.ron`.
        Settled ai_mobilise = false,
            "Com o orçamento militar da IA ligado, o país sem jogador, a cada janeiro, endurece ou afrouxa a lei de conscrição (se os grupos que contam não barram), muda os meses de serviço e volta a pesquisa nova para a técnica militar, pelo quanto o seu gasto militar está acima do piso das forças; o gasto sobe devagar, e a resposta vem anos depois da ameaça.";
        /// IA17, the AI's nuclear ladder (`war::nuclear_ai`, the owner's IA17): with `war`, each
        /// January a country without a player above a share of the world's GDP opens a nuclear
        /// programme, tests and builds its arsenal as its threat climbs three rungs (a hostile
        /// country's tested bomb counts as the test's rung), and stops a programme without a warhead
        /// when the threat falls. The first use stays N7's.
        /// See `docs/ai.pt-BR.md`, `data/military/peace.ron`.
        Settled ai_nuclear = false,
            "Com a guerra ligada, o país sem jogador com ao menos 1 % do PIB do mundo abre um programa nuclear, testa e monta o arsenal conforme a ameaça que mede sobe; a bomba testada de um rival conta como ameaça bastante para o teste.";
        /// IA14, the AI's peace (the owner's IA14, 2026-12-02): an AI country also asks for peace (the
        /// declarer withdraws) when its side's combat power falls below `peace_ratio` of the enemy's,
        /// and the AI that declared accepts the peace that gives it its war's demand or part of it,
        /// whatever the clause's account (the AI no longer refuses its own victory). Off: only the
        /// war support decides, and the account answers every proposal.
        /// See `docs/ai.pt-BR.md`.
        Settled ai_peace = false,
            "O país sem jogador aceita a paz que é a própria exigência da guerra (ou parte dela) e pede a paz quando o seu lado tem menos de um terço da força de combate do inimigo.";
        /// AL10, the breach abroad (`war::arms::AbroadRules`, the owner's AL10): with `arms_secret`,
        /// a country keeps its secret breach on the territory of a partner that gives it a military
        /// cooperation clause (`ArmsAbroad`), out of the sight of the agreement's parties: the
        /// evidence grows a third. Saves where (version 63). Off: the order is kept and does nothing.
        /// See `docs/war.pt-BR.md`, `data/military/arms.ron`.
        Settled arms_abroad = false,
            "Com o rearmamento secreto, o país pode manter a quebra no território de um parceiro que lhe dá cláusula de cooperação militar, como a Alemanha em Lipetsk: longe dos olhos das partes do tratado, o indício cresce num terço do que cresceria em casa.";
        /// Treaty caps by type of arms (docs/war.pt-BR.md, "Limites de armas por tipo nos
        /// tratados"): tanks, military aircraft and submarines as categories of `arms_limit`, and
        /// Versailles's bans on them (arts. 171, 198, 191). Read at load (the scenario's treaties).
        /// Off: the treaties cap men and the tonnage of capital ships and carriers only.
        Settled arms_by_type = false,
            "Os tratados limitam também tanques, aviões militares, submarinos e canhões, e Versalhes proíbe à Alemanha os três primeiros. A encomenda acima do teto é cortada, a não ser que o jogador confirme a quebra; cada mês acima do teto custa reputação e dá causa aos outros signatários, e o jogador pode denunciar os tetos nas Agendas.";
        /// Secret rearmament (the owner's AL5, AL8 and AL9 alternative; `war::arms::SecretRules`):
        /// with `arms_by_type`, a cap passed in secret leaves evidence instead of a breach; an
        /// inspection or the others' intelligence finds it (a breach worth the months hidden), and
        /// above a threshold the other parties suspect. Off: every cap passed is a breach at once.
        /// See `data/military/arms.ron`.
        Settled arms_secret = false,
            "O jogador pode passar de um teto de armas em segredo: a quebra deixa indício, as outras partes do tratado passam a desconfiar, e uma comissão de inspeção ou o serviço de informação dos outros acaba descobrindo; descoberta, custa os meses em que ficou escondida.";
        /// FN1b, the army buys its transport (`war::supply_path`, docs/war.pt-BR.md, "O caminho até a
        /// frente"): with `war` and `supply_path`, the army orders in each state its routes cross the
        /// transport they ask (at most `requisition` of the other buyers' demand); the order joins
        /// the state's demand, the state's other buyers get less, the treasury pays for what arrives,
        /// and the front gets what arrived. Saves the orders (version 64). Off: the army reads a
        /// share of what the state used, and nobody lacks it.
        Settled army_transport = false,
            "Na guerra, o exército compra o transporte dos estados por onde passa o suprimento, e falta às fábricas desses estados.";
        /// The battles of a front (`war::battles`): a stretch attacked opens one to four, and the
        /// losses fall on the player's divisions in their lines. The same losses and the same pace.
        /// Off: every division of a front loses the same share.
        Experiment battles = false,
            "Cada trecho atacado de uma frente abre de uma a quatro batalhas, conforme a largura, o terreno, a tropa e o suprimento de quem ataca, e as baixas da semana caem nas divisões do jogador que estão na linha delas. Uma divisão perde no máximo 15 % numa semana enquanto houver outra para entrar. O total de baixas e o avanço são os mesmos. Desligada, todas as divisões da frente perdem a mesma parte.";
        /// LM1 (docs/borders.pt-BR.md, "Leis do país novo"): a country born of a secession starts with
        /// a volunteer army instead of the conscription law of its old owner; `ai_mobilise` raises the
        /// law if a threat lasts. Off: it keeps the old owner's law.
        Experiment born_volunteers = false,
            "Independência (decisão LM1): o país que nasce de uma separação começa com exército voluntário, e não com a lei de conscrição da antiga metrópole; a IA endurece a lei se a ameaça durar. Desligada, ele herda a lei da metrópole.";
        /// OB1 B, the call-up by the kit (`war::system::kit_men`): the reserve reports only as far as
        /// the depot equips the infantry, and the equipment goes with the men; the rest waits for
        /// the depot to fill. Off: a share of the reserve each week whatever the depot holds
        /// (France called up 20.5 million against Algeria in 1985 on rd1).
        Experiment call_up_by_kit = false,
            "Com a guerra ligada, a reserva só se apresenta até onde o depósito equipa a infantaria, e o equipamento vai com os homens; o resto espera o depósito encher.";
        /// The call-up from every trade (`econ::called`, docs/war.pt-BR.md, "A convocação de todos os
        /// ofícios"): the class that joins the reserve each January is at most the men of the class
        /// the law takes; a mobilization stops at the men of service age and the workers there are;
        /// the soldiers leave every trade of their state by its size and go back to the one they
        /// left. Off: the whole army counts as a class that leaves, and the soldiers come from one
        /// trade and go back to the land (France on rd1 called up 16.5 million in 1975 with 11.7
        /// million men of service age, and some 7 million fought without leaving their work).
        Settled call_up_from_all = false,
            "A mobilização tira soldados de todos os ofícios do estado, na proporção do tamanho de cada um, e na volta cada um retoma o ofício que deixou; a reserva só ganha por ano a parte da turma que a lei chama, e a convocação para quando não há mais homens em idade de servir; desligada, os soldados saem só dos camponeses ou só dos operários e voltam todos para o campo.";
        /// QP1, the career cadre (`war::conscript`, docs/war.pt-BR.md, "O quadro de carreira (QP1)"):
        /// at least `conscript_pay.cadre_mille` of the land army in peace is of career and earns the
        /// soldier's wage, in the payroll and in the budget's cap. Needs `conscript_payroll`. Off:
        /// where the law takes more men than the army holds, everyone in it is a conscript.
        Settled career_cadre = false,
            "Com o soldo do conscrito ligado (conscript_payroll), ao menos 15 % do exército de terra em paz é de carreira, oficiais e sargentos, e ganha o salário cheio, na folha do Tesouro e no teto do orçamento. Desligada, onde a lei chama mais homens do que o exército comporta, todos nele são conscritos.";
        /// FN2 (`war::civil`, docs/war.pt-BR.md, "Guerra civil"): when the movement for a change of
        /// regime passes its mark in a country with a rebel candidate and low legitimacy, the rebels
        /// proclaim themselves in the states where the government has the fewest soldiers per person,
        /// and fight it as a colonial war inside the country (irregulars, the share of the army that
        /// goes over, two endings). Needs `war`. Off: the movement only pushes its law.
        /// See `data/military/war.ron`.
        Experiment civil_war = false,
            "Com a guerra ligada, quando o movimento por mudança de regime passa da marca num país de legitimidade baixa, os rebeldes se proclamam nos estados onde o governo tem menos soldados por pessoa e a guerra civil é lutada como uma guerra colonial dentro do país: vence o regime do movimento ou o governo.";
        /// The civil war in any country (`war::civil_any`, docs/war.pt-BR.md, "Guerra civil em qualquer
        /// país"): for the form of government or for the land, where the cause is strong and the troops
        /// are few; the government may refuse the law, and the war has a ceiling of men and losses.
        /// Needs `civil_war`. Off: only the listed pairs, for the form of government.
        Experiment civil_war_any = false,
            "Guerra civil em qualquer país: por forma de governo, como na regra comum, ou por terra, onde o camponês paga renda alta e passa fome, medido estado por estado. O governo recusa a lei que faz os seus grupos perderem, e a recusa acelera o movimento. Os rebeldes se levantam onde a causa é forte e há pouca tropa, nunca na capital, com um teto de homens em armas e de baixas. Precisa de `civil_war`. Desligada, só a China e a Espanha podem se dividir, e só por forma de governo.";
        /// FN9 (`war::support::coalition`, `treaty_table::week_full`, docs/treaties.pt-BR.md, "A paz
        /// entre coalizões"): the losing leader proposes the peace for its whole side, each clause
        /// naming the leader it touches; every member of the other side without a player answers
        /// its own part, and the AI's account of a proposal with an enemy adds the forces' cost the
        /// end of the war saves (`end_years`). Needs `war` and `negotiation`. Off: only the leaders
        /// sign, by the clauses' account.
        /// See `data/military/war.ron`.
        Settled coalition_peace = false,
            "Com a guerra e a negociação ligadas, a paz é entre as coalizões: quem perde propõe pelo seu lado inteiro, cada membro do outro lado responde pela sua parte, e a IA conta como ganho o custo das forças que o fim da guerra poupa.";
        /// A revolt opens its war whatever the day (`war::colonial::open`), with `war`. Off: one that
        /// falls on a Monday, the day the forces run, opens none, and the colony goes free without a
        /// fight.
        Experiment colonial_war_any_day = false,
            "Toda revolta de colônia recusada pela metrópole abre uma guerra. Desligada, a revolta que cai numa segunda-feira não abre nenhuma, e a colônia fica livre sem lutar.";
        /// The colony fights on (`war::colonial`), with `war` and `ai_peace`: a colony in revolt does
        /// not ask for peace because the metropole's whole army is stronger; it loses with no one
        /// under arms, by its own war support, or when its government falls. Off: it surrenders in
        /// its eighth week, before the war weighs on the metropole.
        /// See `docs/war.pt-BR.md`.
        Experiment colony_fights_on = false,
            "Na guerra colonial, a colônia revoltada não se rende só porque o exército inteiro da metrópole é mais forte: ela perde quando fica sem gente armada, sem apoio ou sem governo. Precisa da chave `ai_peace`. Desligada, ela se rende na oitava semana.";
        /// The metropole holds the first port of a colony in revolt even with no soldier there
        /// (`war::colonial::partition`), with `war`. Off: without a garrison the whole unit goes, the
        /// port included, and the metropole has nowhere to land its men.
        Experiment colony_port_held = false,
            "A metrópole fica com o primeiro porto da colônia revoltada mesmo sem soldado lá, e tem por onde desembarcar. Desligada, sem guarnição a colônia inteira se separa, com o porto junto. A colônia de um estado só sai sempre inteira.";
        /// OB1b, the conscripts' pay (`war::conscript`, docs/war.pt-BR.md, "O soldo do conscrito
        /// (OB1b)"): the treasury pays a conscript the part of the soldier's wage that
        /// `conscript_pay.curve` gives for the country's GDP per head and keeps him in kind, and a
        /// reservist called up the same with an allowance to his family; the budget's cap reads the
        /// same number. Off: every soldier earns the soldier's wage, and the cap counts a conscript
        /// at `budget.conscript_pay_mille`.
        /// See `data/military/peace.ron`.
        Settled conscript_payroll = false,
            "Com as forças ligadas, o Tesouro paga ao conscrito só o soldo, uma parte do salário do soldado que cresce com a renda por habitante do país (de 2 % a 13 %), e o sustenta no quartel; o reservista convocado recebe o soldo e um auxílio para a família (30 %, valor de desenho); a lei nova chega à folha uma turma por vez, e o teto do orçamento lê o mesmo soldo. Desligada, todo soldado recebe o salário cheio.";
        /// The journeys of the contingents between theatres (`war::moves`, `war.ron` `moves`,
        /// docs/war.pt-BR.md, "A viagem dos contingentes"): by rail, or by sea through ports that let
        /// so many men through a week, and only where the country may cross; the soldiers are counted
        /// in the regions of the theatre they stand in. Needs `contingents`. Off: the weeks of the
        /// divisions, by the straight distance, and no order between theatres.
        Experiment contingent_moves = false,
            "O contingente viaja de um teatro a outro por trem ou por mar. Cada porto deixa passar mil homens por semana, a rota passa só pela terra do país, do aliado de guerra ou de quem deu passagem ou base, e zona de mar dominada por inimigo não se cruza. A ordem mostra quantas semanas leva. Precisa de `contingents`. Desligada, só se manda tropa a uma frente ou à reserva, pela distância em linha reta.";
        /// The player's land army in contingents (`war::contingents`, `data/map/theatres.ron`,
        /// docs/war.pt-BR.md, "Contingentes e teatros"): in peace too, colonial troops included, each
        /// in a theatre, joined, split, regrouped, named and disbanded by order. Needs `war` and
        /// `fronts`. Off: the divisions of `fronts`, in war only.
        Experiment contingents = false,
            "O exército de terra do jogador vira uma lista de contingentes, também em paz e com a tropa colonial. Cada um fica num teatro do mapa e aceita ordens: juntar, dividir, redividir, dar nome e dissolver. Misturar homens baixa a coesão, que volta em oito semanas. Precisa de `war` e `fronts`. Desligada, só há divisões, e só em guerra.";
        /// Correction (`war::composition::convert`), with the forces: each formation's share of a
        /// conversion is rounded on its own, so what leaves the old type is up to a few thousandths of
        /// an element off what was asked. On, the new type receives what left, and its training is
        /// averaged over that. Off, it receives what was asked, and men appear or vanish.
        /// See `docs/war.pt-BR.md`.
        Experiment conversion_keeps_men = false,
            "Numa conversão de tropas, o tipo novo recebe exatamente os homens que saíram do antigo, e o treino é a média deles. Desligada, o arredondamento de cada formação cria ou perde alguns homens em cada conversão.";
        /// 3, the peace holds the pair (`shadow::peace_holds`, IA13): a pair bound by a treaty signed
        /// at the table opens no crisis while it holds, nor `cooldown_months` after it ends. Off: the
        /// month of the pair's cycle alone, and the same war came back every five years on the same
        /// day (China and Japan from 1947 to 2022, docs/calibration-war.pt-BR.md).
        /// See `data/diplomacy/shadow.ron`.
        Settled crisis_after_peace = false,
            "Com a crise da IA ligada, dois países presos por um tratado assinado na mesa (a paz da última guerra entre eles) não abrem crise um contra o outro enquanto ele vale, nem nos cinco anos depois que acaba.";
        /// FN12 (`shadow::AiCrisis`, docs/ai.pt-BR.md, "Mobilizar na crise"): in a crisis, a party
        /// without a player mobilizes while the demander's reachable power over the target side's is
        /// at least `mobilise_at` per mille of `war_ratio`, and demobilizes when no crisis keeps it
        /// and it is at no war. Needs `ai_crisis`. Off: the AI mobilizes only when the war opens.
        /// See `data/diplomacy/shadow.ron`.
        Settled crisis_mobilise = false,
            "Na crise, a IA mobiliza quando a força de quem exige fica perto do limiar de guerra, e desmobiliza quando a crise passa sem guerra.";
        /// With `ai_peace`: the AI that declared does not withdraw for being the weaker. The land it
        /// loses already lowers its war support, and that ends the war. Off: it calls the war off in
        /// the first week in which the coalition it raised outweighs it, at no cost.
        Experiment declarer_fights_on = false,
            "Com a paz da IA ligada, quem declarou a guerra não desiste dela por estar em desvantagem de força; o apoio à guerra, que a terra perdida baixa, é que a encerra. Desligada, a IA que declarou retira-se, sem custo, na primeira semana em que a coalizão contrária pesa três vezes mais.";
        /// D1, the demobilization in installments (`war::demob`, docs/war.pt-BR.md, "A
        /// desmobilização em parcelas"): the reservists a war called up go home in equal installments
        /// a month over `demob.months` of data/military/peace.ron; the soldiers of the economy are
        /// placed again in every week a country has men called up, and the soldier pop follows them
        /// within the month. Off: the called-up men went back in one week, the soldiers were placed
        /// only in the first week of the month, the pop followed a tenth of the gap a month, and after
        /// China's war of 2000 the pop chased a month-old call-up to 28.9 million.
        Settled demob_follows_war = false,
            "Com a guerra ligada, os reservistas convocados voltam para casa em parcelas mensais (3 meses, valor de desenho) e não todos na semana em que a mobilização acaba; os soldados da economia seguem o exército na semana da chamada e da volta, e a população de soldados segue o exército no mês, não 10 % ao mês.";
        /// MU1, the depot's ammunition (`war::system::draw_ammunition`, docs/war.pt-BR.md, "A munição
        /// do depósito (MU1)"): in a war on land the depot gives the front what the market did not
        /// deliver of the week's ammunition, less and less under a week of combat in stock. Off: the
        /// front has only what the market delivered, however full the depot.
        Experiment depot_ammunition = false,
            "Na guerra em terra, o depósito entrega à frente a munição que o mercado não entregou na semana; com menos de uma semana de combate em estoque, ele raciona e a frente perde força aos poucos; a rota até a frente continua valendo. Desligada, a frente só tem a munição que o mercado entregou, por mais cheio que o depósito esteja.";
        /// D2, the depot's ceiling (`war::system::depot_room`, docs/war.pt-BR.md, "O teto do
        /// depósito (D2)"): the purchases above the needs stop, good by good, at
        /// `depot_cap.stock_mille` of the standing formations' equipment (the ammunition at
        /// `ammo_weeks` of their combat and of that of the men a mobilization would call), and the
        /// money stays in the treasury. Off: the depot takes all the room left, about ten times a
        /// year's purchases.
        /// See `data/military/peace.ron`.
        Experiment depot_cap = false,
            "Com as forças ligadas, o Estado para de comprar cada bem militar além das necessidades quando o depósito já tem um segundo equipamento das formações em pé, ou quatro semanas da munição que elas e os homens que uma mobilização chamaria gastam em combate (valores de desenho); o dinheiro fica no Tesouro, e o que já passava do teto não some, só se desgasta e é usado.";
        /// The men of the formations the player raised and disbands join the reserve by cohort, with
        /// their training, by the rule of those who come back from a war (`war::reserve::back_all`).
        /// Needs `reserve_cohorts`. Off, with it: they are in no cohort and are lost the week after.
        Experiment disbanded_to_cohorts = false,
            "Os homens das unidades que o jogador formou e dissolve entram na reserva, na turma mais nova e com o treino que tinham; onde há força de meio período, ela completa primeiro. Desligada, com a reserva por turmas ligada, eles somem na semana seguinte.";
        /// Equipment bought abroad (`war::can_equip`): a country may equip a unit whose technology
        /// some country it trades with makes (industrial there), as the good is bought; under an
        /// embargo of every maker, or at war with them, it cannot. Off: only a technology diffused
        /// somewhere opens the purchase abroad.
        /// See `docs/war.pt-BR.md`.
        Settled equip_abroad = false,
            "O país equipa a unidade cuja tecnologia ele não faz comprando de quem a faz e comercia com ele; embargo de todos os fabricantes, ou guerra com eles, fecha a compra.";
        /// CV1, the men the economy keeps (`war::system::Forces::men_to_call`, docs/war.pt-BR.md,
        /// "O teto da convocação (CV1)"): a mobilization stops when those in uniform are all the men
        /// of service age but `reserved_share` (data/military/rules.ron); nobody goes home for it,
        /// and those not called stay in the reserve. Needs `call_up_from_all`. Off: it stops only at
        /// the last man of service age.
        Settled essential_men = false,
            "Com a convocação de todos os ofícios ligada, a mobilização para quando 60 % dos homens de 18 a 45 anos da metrópole estão em uniforme, exército de paz incluído; os outros ficam no trabalho, ninguém volta para casa por causa do teto, e quem não foi chamado continua na reserva. Desligada, a convocação só para no último homem em idade de servir.";
        /// Every aircraft of a country over one segment of its fronts (`war::calc::whole_share`), with
        /// `war`. Off: the division among the segments drops the remainder, so a country with fewer
        /// aircraft of a kind than segments has none of them in the air.
        Experiment exact_air_share = false,
            "Todo avião do país voa sobre algum trecho da frente: os que sobram da divisão vão um a cada trecho, e o trecho que recebe o primeiro muda toda semana. Desligada, a sobra é descartada: com menos aviões de um tipo que trechos, nenhum deles voa.";
        /// The fire of a segment and the week's losses in one rounding (`war::fight::fire_part`,
        /// `take_men`), with `war`. Off: the share of the army is rounded to a thousandth first, so a
        /// segment with under one man in 2,000 of the army has no fire, and losses that small never
        /// leave the formations.
        Experiment exact_front_fire = false,
            "O fogo de cada trecho da frente e as baixas da semana são contados pelos homens exatos. Desligada, a parte do exército em cada trecho é arredondada ao milésimo: num exército de três milhões, um trecho com menos de mil e quinhentos homens fica sem fogo, e baixas pequenas não saem das unidades.";
        /// The share of the army on each front in one rounding (`war::fronts::forces`), with
        /// `fronts`. Off: each division's share is rounded to a thousandth first, so the fronts do
        /// not add up to the army and a force under half a thousandth of it is no men at all.
        Experiment exact_front_share = false,
            "Os homens e o fogo que cada frente do jogador tem do exército são contados exatos, e a soma das frentes fecha com o exército. Desligada, a parte de cada divisão é arredondada ao milésimo e o erro se soma: com três milhões e meio de homens de um tipo, uma divisão de 15 mil conta como 14 mil, e uma força menor que meio milésimo não conta.";
        /// The player's expedition to a colony in revolt is made of contingents (`war::expedition`,
        /// docs/war.pt-BR.md, "A expedição por contingente"): the men landed are those resting in the
        /// colony's theatre, and the expedition's order sends contingents there. Needs
        /// `theatre_goals`. Off: the landed are a number apart, and stand on the fronts too.
        Experiment expedition_by_contingent = false,
            "Os homens que o jogador desembarca numa colônia em revolta são contingentes de verdade: contam os que vieram da metrópole e estão parados no teatro da colônia, e a ordem da expedição manda contingentes para lá. Quem luta na colônia não luta ao mesmo tempo numa frente. Uma colônia no mesmo teatro da capital, como a Coreia para o Japão, segue a regra de antes. Precisa de `theatre_goals`. Desligada, a expedição é um número à parte, e os mesmos homens contam também nas frentes.";
        /// N8 by the burst (`war::nuclear_use::fallout`, Glasstone and Dolan, ch. IX): a countervalue
        /// strike bursts in the air over the cities and leaves `fallout_air` of a ground burst's
        /// local fallout; a counterforce strike bursts on the ground. Off: every strike as a ground
        /// burst.
        /// See `docs/war.pt-BR.md`.
        Settled fallout_by_burst = false,
            "Um ataque nuclear às cidades explode no ar e quase não deixa precipitação local; o ataque às forças explode no solo e deixa a terra e os vizinhos menos produtivos por anos.";
        /// N11, the late deaths of the fallout (`war::late`, docs/war.pt-BR.md, "Mortes tardias pela
        /// precipitação (N11)"): each year the fallout of a region commits some of its people to a
        /// death by cancer, and the stock of committed deaths comes out over the years. Off: the
        /// fallout takes only productivity.
        Settled fallout_deaths = false,
            "A precipitação mata mais tarde: a cada ano ela condena parte da gente da região a um câncer, e essas mortes chegam aos poucos, ao longo de anos.";
        /// CF1, the fleet's fuel (`war::fleet_fuel`, docs/war.pt-BR.md, "Combustível da esquadra"):
        /// the first generation of the coal-fired ships burns part of its fuel as coal, a navy at its
        /// station burns more the farther it is from its own ports, and short of the fuel its market
        /// delivers it fights worse. Needs `forces`; the distance and the combat, `war`. Off: every
        /// ship burns the oil of `units.ron` and fights with full fuel.
        /// See `data/military/peace.ron`.
        Settled fleet_fuel = false,
            "Os navios da primeira geração queimam carvão em parte do combustível; na guerra, a esquadra gasta mais quanto mais longe dos próprios portos, e combate pior quando o mercado não entrega o combustível.";
        /// The player's fleet missions (`war::sea::FleetMission`; docs/war.pt-BR.md, "Comando da
        /// frota pelo jogador"): the whole navy holds a zone, blockades an enemy or stays in port.
        /// Read with the rules. Off: every navy follows the natural rule.
        Settled fleet_missions = false,
            "Na guerra, o jogador reparte a marinha em forças-tarefa, cada uma com uma parcela de cada tipo de navio e uma missão: controlar uma zona, bloquear um inimigo, escoltar os comboios, bombardear a costa, atacar o comércio com submarinos ou ficar no porto. Mudar de zona leva semanas; os navios sem força-tarefa e a IA seguem a regra natural.";
        /// Capital flight ends with the reserves (`econ::capital`, `econ::gold`,
        /// docs/state.pt-BR.md, "A fuga acaba com a reserva"): on gold, the private capital that
        /// leaves a country in a week is at most its reserves, the rest stays a claim, and a country
        /// with none left leaves gold that week. Needs `gold_standard` and `capital_follows_rate`;
        /// off, what the reserves do not cover is paid in the country's own currency.
        Experiment flight_ends_with_reserves = false,
            "No padrão-ouro, o capital privado que sai do país é pago só enquanto o banco central tem reserva; quando ela acaba, o resto espera e o país deixa o ouro na mesma semana. Desligada, o que falta é pago na moeda do próprio país e a fuga continua. Precisa das chaves `gold_standard` e `capital_follows_rate`.";
        /// FN4, the forces age (`war::aging`, docs/war.pt-BR.md, "As forças envelhecem (FN4)"):
        /// ships serve 20 years and aircraft 8, then retire; they no longer move to a newer
        /// generation in place, and the AI replaces what retired in the newest it can equip. Off:
        /// the 1925 fleets and air forces never leave and modernize in place.
        /// See `peace.ron`.
        Settled force_aging = false,
            "Navios servem 20 anos e aviões 8; depois saem de serviço, e a IA os repõe na geração mais nova que consegue equipar.";
        /// Armed forces in peace (`war`, docs/war.pt-BR.md, "Forças em paz"): the soldiers are the
        /// men of the formations. Off, the old rule of `data/military/peace.ron` (`soldiers`).
        /// See `data/scenario/1925/forces.ron`.
        Experiment forces = true,
            "Os soldados são os homens das formações de 1925 de cada país.";
        /// With `forces_1925_minor`, the rows `forces_minor.ron` has for a country `forces.ron` lists
        /// too join that country's ([`crate::war::ForcesFile::join`]): Uruguay, whose three ships are
        /// in one file and whose army is in the other. Read at load, for a new campaign. Off: the
        /// second file's rows for such a country are left out, and Uruguay has ships and no army.
        Experiment forces_1925_join = false,
            "Com `forces_1925_minor`, o Uruguai começa com o seu exército de 8.252 homens (efetivo de paz de 1926), além dos três navios. Vale para campanha nova; desligada, ele tem navios e nenhum exército.";
        /// The armies of 1925 that `forces.ron` leaves out (`data/scenario/1925/forces_minor.ron`): the
        /// standing forces of 18 countries, from The Statesman's Year-Book and, for Ethiopia, its own
        /// sources. Read at load. Off, and for the countries still without a source: no army.
        Settled forces_1925_minor = false,
            "Dezoito países sem exército no dado de 1925, como Cuba, Peru, Egito e Afeganistão, começam com a sua força permanente; os que não têm fonte seguem sem.";
        /// The quality of the armies of 1925 (`war::forces::apply_quality`, the owner's IA8): each army
        /// starts with the equipment its defence budget per soldier bought (the League's Armaments
        /// Year-Book 1924, in dollars at the League's rates) and the
        /// training its men's literacy gives. Off: every army of 1925 fully equipped and trained.
        /// See `docs/war.pt-BR.md`.
        Experiment forces_1925_quality = false,
            "Cada exército de 1925 começa com o equipamento que o seu orçamento de defesa por soldado comprava (Armaments Year-Book da Liga) e o treino que a alfabetização dos homens dá; os desarmados pelos tratados de paz começam sem material pesado.";
        /// The standard of 1925 (the owner's IA10, `war::forces::Standard`): with
        /// `forces_1925_quality`, the 1925 share of each army's land equipment is what the peace rule
        /// makes good, until the army moves to a newer generation or reaches the doctrine. Off: the
        /// budget refills every army to the full equipment within `replace_weeks`.
        /// See `docs/war.pt-BR.md`.
        Settled forces_1925_standard = false,
            "Com a qualidade de 1925, o exército mal armado continua mal armado: o orçamento só repõe o equipamento até a fração de 1925, até o país passar a uma geração nova de armas ou chegar à doutrina.";
        /// The forces' orders, as the budget cuts them, are sought abroad with the plants' and
        /// households' orders (docs/war.pt-BR.md, "A encomenda das forças lá fora"). Only with
        /// `trade_by_pair`, which knows embargoes, wars and blockades. Off: they join the demand after
        /// trade, and arms the country does not make are never imported.
        Experiment forces_orders_trade = false,
            "O que as forças encomendam, já cortado pela verba, também se procura fora, com as encomendas das famílias e das fábricas: o país importa a arma e o combustível que não faz, e quem fabrica atende primeiro o próprio exército. Só age com `trade_by_pair`, então embargo, guerra e bloqueio fecham a compra; núcleo e montagem de ogiva ficam em casa. Com `payments_settle` desligada, a compra não move dinheiro entre países.";
        /// AE1a, the new country's army (`war::founding`, docs/war.pt-BR.md, "O exército do país novo
        /// (AE1a)"): a colony that leaves by agreement takes its share of the metropole's colonial
        /// troops, and a country born during the campaign raises its army a class each January toward
        /// the median of the countries with its military law, as far as the budget pays. Off: only the
        /// one born of a revolt has troops, and nobody raises an army from nothing.
        Experiment founding_army = false,
            "O país que nasce durante a partida ganha exército aos poucos. A colônia que sai por acordo leva a parte dela, pela população, da tropa colonial da metrópole, com o equipamento. Depois, a cada janeiro entra uma turma, até a parcela mediana dos países com a mesma lei militar e dentro do que o orçamento paga; os recrutas chegam sem treino e sem equipamento. Desligada, só quem nasce de revolta tem tropa.";
        /// Fronts drawn by the player and divisions sent one by one (`war::fronts`, docs/war.pt-BR.md,
        /// "Frentes desenhadas", the owner's FR1 to FR11): only the player's country; the AI keeps the
        /// rule of before.
        Settled fronts = false,
            "O jogador desenha as frentes no mapa e manda as divisões uma a uma; o trecho da linha que ele deixa sem frente fica vazio. A IA segue a regra de antes.";
        /// The generation as a method of production (`war::refit`, docs/war.pt-BR.md, "Gerações como
        /// método de produção"): the player chooses, type by type, the generation its forces change to
        /// and how fast, with `SetGeneration`, and the change ends on a date. The countries without a
        /// player change as before. Off: the command does nothing, and part of what is left moves to
        /// the next generation every week.
        /// See `data/military/peace.ron`.
        Experiment generation_choice = false,
            "Geração como método de produção: quem joga escolhe, tipo por tipo, para qual geração as tropas mudam e em que ritmo, e a mudança tem data para acabar. Em terra os homens trocam por turmas semanais: a força inteira em 8 anos no ritmo normal ou em 2 no acelerado, com parte do treino perdida durante a troca. No mar e no ar o que sai por idade é encomendado de novo na geração escolhida, e o ritmo acelerado adianta a troca. Os países sem jogador mudam como antes. Desligada, uma parte do que resta passa à geração seguinte a cada semana, e a mudança nunca termina.";
        /// GC8, the guerrilla grows where the garrison is short (`war::colonial`, docs/war.pt-BR.md):
        /// the irregulars of a colonial war recruit faster by the share of the unit's people that
        /// lives where the metropole's men fall short of the O3 cover. Read with the rules. Off: the
        /// recruitment of before.
        Settled guerrilla_garrison = false,
            "Na guerra colonial, a guerrilha recruta mais depressa onde a guarnição da metrópole não chega à cobertura: a parte da população da colônia que vive sem tropa bastante alimenta o movimento armado.";
        /// The technology `helicopter` (1936/1942; docs/war.pt-BR.md, "Helicóptero"): the helicopter units
        /// need it, and air assault needs it with `gas_turbine`. Read at load (the tree and
        /// `war::load`). Off: no such technology, and the helicopter units need `gas_turbine`.
        Settled helicopter = false,
            "A tecnologia do helicóptero (1936/1942), de que as unidades de helicóptero e o assalto aéreo precisam.";
        /// The guns, the tanks and the anti-aircraft arm need men of the line in front of them
        /// (`war::calc::ArmyFire`, `cover` in `data/military/rules.ron`), with `war`: those nobody
        /// covers fight with their light arms alone. Off: an army's fire is the sum of what each holds.
        Experiment infantry_cover = false,
            "A artilharia, os tanques e a antiaérea precisam de gente de linha à frente: cada mil homens de infantaria, cavalaria ou tropa mecanizada cobrem 500 deles, e os que ficam sem cobertura lutam só com as armas leves. Vale para todos os países, na frente e na força que os governos comparam. Desligada, o fogo de um exército é a soma do que cada um tem, e um exército só de artilharia atira 5,7 vezes o de infantaria.";
        /// With `ai_join_war`: a great power enters a war under way on the weaker side, to hold back a
        /// hostile great power of the stronger, when its entry changes the result. Off: without a
        /// treaty, only the winning side is entered.
        Experiment join_to_contain = false,
            "Com a entrada da IA em guerras ligada, uma grande potência entra do lado mais fraco para conter uma grande potência hostil do lado mais forte, quando a entrada muda o resultado e a conta compensa. Desligada, sem tratado, só se entra do lado que ganha.";
        /// The land asked in a peace (`war::ceded`, docs/treaties.pt-BR.md, "A terra cedida na paz"),
        /// with `war_will` and `land_price`: a government that wants out, and has not fallen, gives
        /// what the enemy holds or claims; any other state has a price, that falls with the support
        /// for the war and with the share of the people occupied. In the war's first week nobody
        /// wants out. Off: who wants out gives any land that does not end the country.
        Experiment land_price_in_war = false,
            "Na paz, o governo que quer sair da guerra e ainda está de pé entrega o que o inimigo ocupa ou reivindica. Qualquer outro estado tem um preço, que cai com o apoio à guerra e com a parte da população ocupada, e nunca chega a zero; colônia custa menos. O que a paz não paga, ele tira do acordo e contrapropõe. Na primeira semana de guerra ninguém quer sair. Precisa de `war_will` e `land_price`. Desligada, quem quer sair entrega qualquer terra, menos o último estado.";
        /// FN3, the range of the nuclear launchers (`war::range`, docs/war.pt-BR.md, "Alcance dos
        /// lançadores"): each launcher type and generation reaches so many km from the country's
        /// states and the bases its agreements give it, the missile submarine from any coast; the
        /// balance counts only the launchers that reach the other side's capital. Off: every launcher
        /// reaches.
        Settled launcher_range = false,
            "Cada lançador nuclear alcança tantos km a partir do país, das bases no exterior ou, o submarino, do mar; o equilíbrio conta só os que chegam à capital do outro lado.";
        /// GC6, the loyal local forces (`war::colonial::local_forces`): with `community_support`, the
        /// loyal communities of a unit at colonial war raise local forces that count in the
        /// metropole's garrison at half a soldier. Off: only the metropole's men count.
        /// See `docs/war.pt-BR.md`.
        Settled loyal_local_forces = false,
            "Numa guerra colonial, as comunidades leais à metrópole levantam forças locais que contam na guarnição a meio soldado.";
        /// The road to the line (`war::opening`): when a war starts, only the part of each army
        /// raised in the states that touch the enemy stands on the line; the others come by rail, in
        /// the weeks of their distance. Both sides. Off: every man of peace is there on the first day.
        Experiment march_to_the_line = false,
            "No começo de uma guerra, só está na linha a parte de cada exército que sai dos estados que tocam o inimigo; os outros vêm de trem, mil quilômetros por semana. Vale para os dois lados. Quem já luta noutra frente viaja de lá, e os contingentes do jogador que estão noutra frente não vão sozinhos. Desligada, o exército de paz inteiro está na linha no primeiro dia.";
        /// MF5b (`war::grievance`, docs/ai.pt-BR.md, "O neutro prejudicado pelo bloqueio"): the
        /// submarines that raid an enemy's trade (MF5) sink the neutrals' merchant ships, by the
        /// raiders' submarines, and each thousand tonnes a neutral loses adds to its grievance
        /// against the raider. Needs `blockade_grievance`. Off: the raid only cuts.
        /// See `data/diplomacy/relations.ron`.
        Settled merchant_grievance = false,
            "Com o agravo do bloqueio ligado, o submarino que ataca o comércio afunda também os navios mercantes dos neutros, e cada mil toneladas afundadas aumentam o agravo do neutro contra quem atacou.";
        /// The military focus waits for its time (`war::mobilise`), with `ai_mobilise`: a country with
        /// a high drive points its new science at a military technology only once the technology is no
        /// longer charged for being ahead of history; with none in time it lets the focus go, and
        /// studies the cheapest science of any field. Off: it takes the cheapest military technology
        /// open, even decades early, and may study nothing else meanwhile.
        /// See `docs/ai.pt-BR.md`.
        Experiment military_focus_in_time = false,
            "O país sem jogador que se arma só dirige a pesquisa a uma técnica militar quando ela já não custa mais por estar adiantada no tempo; sem nenhuma nessa situação, volta a estudar a ciência mais barata, civil ou militar. Precisa da chave `ai_mobilise`. Desligada, ele insiste na técnica militar mais barata da tabela, mesmo décadas antes da hora, e deixa as outras de lado.";
        /// The levels of mobilization (`war::levels`, `data/military/peace.ron`, `mobilization`): a war
        /// calls up a share of the reserve and may take a share of GDP by its size. Off: every war
        /// calls up the whole reserve and may take half of GDP.
        /// See `docs/war.pt-BR.md`.
        Experiment mobilization_levels = false,
            "A mobilização tem quatro níveis: só o exército em serviço, 10 %, 40 % ou toda a reserva. Cada nível tem o seu teto de gasto de guerra (15 %, 25 % ou 50 % do PIB), e os países sem jogador sobem só até o nível que a guerra pede. Desligada, toda guerra chama a reserva inteira e pode gastar metade do PIB.";
        /// AE1 A, no army, no orders (`war::CountryWar::without_forces`, docs/war.pt-BR.md, "Sem
        /// exército, sem encomenda (AE1 A)"): in peace a country with no formation and none ordered
        /// buys nothing for the depot, and the AI's military target goes to zero. Off: its whole
        /// military ceiling fills a depot nobody uses.
        Experiment no_army_no_orders = false,
            "Em paz, o país sem nenhuma tropa e sem encomenda de tropa não compra armas para o depósito, e a meta militar da IA dele desce a zero no ritmo de sempre. Em guerra a regra não vale: quem perdeu o exército continua podendo se rearmar. O que já está no depósito fica e se desgasta. Desligada, esse país gasta o teto militar inteiro em armas que ninguém usa.";
        /// AE1 C, no army, no purchases (docs/war.pt-BR.md, "Só a compra cortada (AE1 C)"): the first
        /// half of `no_army_no_orders`. The depot buys nothing, the AI's military target stays, and the
        /// unspent money stays in the treasury. With both on, `no_army_no_orders` prevails.
        Experiment no_army_no_purchases = false,
            "Em paz, o país sem nenhuma tropa e sem encomenda de tropa não compra armas para o depósito, mas a meta militar da IA dele fica como estava: o dinheiro que não vira arma fica no Tesouro. Em guerra a regra não vale. Com `no_army_no_orders` também ligada, vale a outra, que leva a meta a zero. Desligada, esse país gasta o teto militar inteiro em armas que ninguém usa.";
        /// EN4, a great power doubts its protector (`war::nuclear_ai::Ladder`), with `ai_nuclear` and
        /// `ai_deterrence`: an ally's tested bomb does not keep it from its own programme and test. Off:
        /// the umbrella holds back every country it covers.
        Experiment nuclear_doubt = false,
            "Com a escada nuclear da IA e o guarda-chuva ligados, uma grande potência sem jogador faz a própria bomba mesmo quando um aliado que já testou promete defendê-la; os países menores seguem protegidos e não começam programa. Desligada, o guarda-chuva segura todos.";
        /// EN1, the bomb of another power (`war::nuclear_ai::Ladder`), with `ai_nuclear`: between two
        /// great powers without a promise of defence, a tested bomb counts as a rival's from a lower
        /// hostility, or with a rivalry open between them. Off: only from the rival's hostility.
        Experiment nuclear_from_powers = false,
            "Com a escada nuclear da IA ligada, a bomba testada por uma grande potência conta como a de um rival para as outras grandes potências que não têm acordo de defesa com ela, mesmo com hostilidade menor. Desligada, só conta a bomba de um país bem hostil.";
        /// EN1, the bomb of a war (`war::nuclear_ai::Ladder`), with `ai_nuclear`: a great power at war
        /// with another opens a programme, whatever its threat; in peace the usual rule keeps or stops
        /// it. Off: a war opens none.
        Experiment nuclear_from_war = false,
            "Com a escada nuclear da IA ligada, uma grande potência em guerra com outra abre um programa nuclear, mesmo sem se sentir ameaçada; na paz, o programa continua ou para pela regra de sempre. Desligada, a guerra não abre programa.";
        /// EN2, no programme before fission (`war::nuclear_ai::Ladder`), with `ai_nuclear`: a country
        /// without a player opens one only once it understands `nuclear_fission` itself. Off: it may
        /// open one before the science exists, and the programme pays for it.
        Experiment nuclear_needs_fission = false,
            "Com a escada nuclear da IA ligada, o país sem jogador só abre um programa nuclear depois de entender a fissão pela própria pesquisa. Desligada, ele pode abrir antes de a ciência existir, e o programa paga a pesquisa.";
        /// EN3, who holds a warhead tests it (`war::nuclear_ai::Ladder`), with `ai_nuclear`: the test no
        /// longer waits for its own rung of threat. Off: it does, and an arsenal may stay secret for
        /// years.
        Experiment nuclear_test_when_ready = false,
            "Com a escada nuclear da IA ligada, o país sem jogador testa a bomba assim que tem uma ogiva pronta. Desligada, ele só testa sob ameaça alta, e o arsenal pode ficar em segredo por anos.";
        /// The resistance in occupied land as a political movement (`war::resistance`,
        /// docs/war.pt-BR.md, "A resistência na terra ocupada (FN7)"): in each occupied region the
        /// share of the people who back the resistance follows their hostility a little each week,
        /// a part of them take up arms, the garrison needed grows with the armed and they ambush it.
        /// Off: the hostility alone, as before.
        /// See `data/military/war.ron`.
        Settled occupation_resistance = false,
            "Na terra ocupada, parte do povo passa a apoiar a resistência, alguns pegam em armas e emboscam a guarnição do ocupante.";
        /// Works and occupied land (`econ::construction::held`, docs/war.pt-BR.md, "Funções que
        /// faltam à guerra", 3): the owner starts no work in a region it does not hold (private,
        /// public, a state firm, a request or a fund from abroad), and the works there wait in the
        /// queue, embargoed, until the land comes back; the occupier builds nothing. Off: the owner
        /// builds wherever its regions are, held or not.
        Settled occupied_works = false,
            "As obras em terra ocupada ficam paradas até a terra voltar ao dono.";
        /// The occupier's works (`econ::occupier`, docs/war.pt-BR.md, "Obras do ocupante (OC1)"),
        /// with `occupied_works`: in the foreign regions it holds, an occupier builds railways and
        /// roads, paid by its treasury with its construction points; a finished level is the land's
        /// and stays with whoever keeps the region at the peace. Off: the occupier builds nothing.
        Settled occupier_works = false,
            "O ocupante constrói ferrovias e estradas na terra que controla, pagas pelo tesouro dele, e elas ficam com a terra na paz.";
        /// FN6, the staff school as a line of the military budget (`docs/war.pt-BR.md`, "Escola de
        /// estado-maior"): the government fixes a share of the military budget for its officers'
        /// schooling (`GameCommand::SetOfficerSchool`), bought in services before the rest; the class
        /// of each year leaves the schools faster or slower by that share, and an army without a
        /// recorded tradition founds one. Off: the schooling runs by the rule, at no cost.
        Experiment officer_school = false,
            "O governo paga a escola de estado-maior com parte do orçamento militar, em serviços; a turma de oficiais sai mais depressa ou para, e um exército sem tradição funda uma.";
        /// OB1 A, the peace army within the budget (`war::system::budget_target`, docs/war.pt-BR.md,
        /// "O teto de orçamento e de equipamento (OB1)"): the January size of the land army is at
        /// most the men whose pay and upkeep fit in `budget.land_mille` of last year's GDP, and
        /// those who serve complete their term: a cut only makes the next class smaller. Off: only the law and the men of service age set it, and the
        /// AI's budget floor followed the army (China under arms: 6.9 million in 2025 on rd1).
        /// See `data/military/peace.ron`.
        Experiment peace_army_budget = false,
            "Com o exército de paz ligado, o tamanho de janeiro do exército de terra fica limitado aos homens cujo soldo e manutenção cabem em 2 % do PIB do ano anterior (valor de desenho), com o conscrito contado pelo soldo em dinheiro dele; quem já serve completa o tempo, e o corte só diminui a turma que entra.";
        /// 1a, the army in peace by the class (`war::ByClassRule`, docs/war.pt-BR.md, "Forças em
        /// paz"): a law of conscription adds its conscripts (the class it takes times the months of
        /// service) one class a year, in place of scaling the 1925 army by the law's effect over
        /// 1925's (which made a volunteer army 15 to 40 times larger at once). Off: as before.
        /// See `data/military/peace.ron`.
        Settled peace_army_by_class = false,
            "O exército de paz cresce pela turma: uma lei de conscrição nova soma os recrutas que ela chama (a parte da turma vezes os meses de serviço), uma turma por ano, em vez de multiplicar de uma vez o exército de 1925.";
        /// 2a, the first peace waits (`war::support`, `ask_weeks`): a country entering a war waits
        /// the weeks between two proposals before its first, so the front decides before the table.
        /// Off: it may ask in its first week, and the side declared on at a third of the enemy's
        /// combat power (IA14) asks at once, which ended the wars of the full profile in 7 to 21
        /// days (docs/calibration-war.pt-BR.md).
        /// See `data/military/war.ron`.
        Settled peace_ask_wait = false,
            "Quem entra numa guerra espera as semanas entre dois pedidos de paz antes do primeiro, e a frente decide antes da mesa.";
        /// GV4 (`war::rearm`, docs/ai.pt-BR.md, "A distância até a meta"): in peace the AI's military
        /// budget closes a third of the gap to its target a year, at least half a point of GDP; taxes
        /// pay the excess, and debt the rest. Needs `peace_budget_pace`. Off: half a point at most.
        Experiment peace_budget_gap = false,
            "Em paz, o gasto militar da IA fecha um terço da distância até a meta por ano, no mínimo meio ponto do PIB. Meio ponto sai das outras compras do Estado, como antes; o que passa disso é pago por imposto, revisto em janeiro, e por dívida no que faltar, com um teto de déficit que sobe com a ameaça e nunca passa do de guerra. Sem margem de imposto nem crédito, volta ao meio ponto. Precisa de `peace_budget_pace`. Desligada, meio ponto é o máximo para todos.";
        /// The AI's peace budget at the pace of its rule (`war::budget::peace_budget`, docs/ai.pt-BR.md,
        /// "O passo da paz"). Needs `ai_budget`. Off: a month's step rounds to zero, so in peace the
        /// military budget hardly ever rises, and it stops falling before it reaches its target.
        Experiment peace_budget_pace = false,
            "Em paz, o gasto militar da IA anda no ritmo que a regra dele diz: sobe até meio ponto do PIB por ano e desce um décimo da distância por mês. Precisa de `ai_budget`. Desligada, o passo do mês arredonda para zero: o gasto quase nunca sobe em paz e para de cair antes de chegar à meta.";
        /// With `war_memory`: how each country stood when it left a war (its support, the weeks and
        /// its dead) is kept (`war::memory::PeaceMemory`); no rule reads it yet. Off: lost at the peace.
        Experiment peace_memory = false,
            "Com a memória de guerra ligada, fica guardado como cada país saiu de cada guerra: o apoio à guerra, as semanas e os mortos no dia da paz. Nenhuma regra lê isso ainda. Desligada, esses números se perdem com a paz.";
        /// Only an agreement of the war itself ends it (`war::fight::peace_signed`), with `war`: one
        /// signed after the war began, or that same day if it gives the war's demand. Off: any
        /// agreement the two leaders signed in the seven days, a pact signed before the war included.
        Experiment peace_of_the_war = false,
            "Só um tratado da própria guerra a encerra: assinado depois que ela começou, ou no mesmo dia se entrega o que a guerra exige. Desligada, qualquer tratado assinado pelos dois líderes nos últimos sete dias encerra a guerra, até um pacto anterior a ela.";
        /// 3b, the refill by the class (`war::ByClassRule::refill`, with `peace_army_by_class`): the
        /// men a January brings in, the class that leaves and the growth together, are at most the
        /// share of the class the law takes. Off: 1a's step bounds only the net change, and an army
        /// halved by a war came back whole the next January (China 1998: 4.97 to 9.15 million).
        /// See `data/military/peace.ron`.
        Settled peace_refill_by_class = false,
            "Com o exército de paz pela turma ligado, a entrada de recrutas de cada janeiro (a turma que sai e o que o exército cresce) fica limitada à parte da turma que a lei chama: um exército desfalcado pela guerra volta ao longo de anos, não num janeiro.";
        /// A request of peace to the player stays on the table while the enemy wants out of the war
        /// (`treaty_table::week_of_requests`), with `war` and `negotiation`: new terms replace it, and
        /// one its maker takes back warns a week before. Off: it lapses in four weeks, answered or
        /// not, and the same one waits six months.
        Experiment peace_request_stays = false,
            "O pedido de paz do inimigo ao jogador fica na mesa enquanto ele quiser sair da guerra: termos novos substituem o pedido, e quem desiste avisa uma semana antes de retirá-lo. Precisa de `war` e `negotiation`. Desligada, o pedido vence em quatro semanas, e o mesmo só volta seis meses depois.";
        /// The reserve by cohort (`war::reserve`, docs/war.pt-BR.md, item 9): the class that ends
        /// its service joins the reserve each January, the cohorts lose training and age out, the
        /// mobilization calls the youngest first, and the player sets the length of service
        /// (`SetServiceMonths`). Read at load (`GameData::war_rules`). Off: the reserve of 1925, as
        /// before.
        Settled reserve_cohorts = false,
            "A reserva militar por turma: quem termina o serviço entra na reserva, perde treino com o tempo e a mobilização chama os mais novos primeiro.";
        /// GC7, the resettlement of a colonial war (`war::resettle`, docs/war.pt-BR.md): the player
        /// moves the rural people of a state of the unit into guarded villages; the movement
        /// recruits less from them, at a cost in money, lives and the new country's support. Read
        /// with the rules. Off: the order is kept and does nothing.
        Settled resettlement = false,
            "Na guerra colonial, o jogador pode mudar o povo do campo de um estado para aldeias guardadas: a guerrilha recruta menos ali, mas custa dinheiro, mata gente nos campos e faz o país novo ganhar apoio.";
        /// FN21 (`war::mobilise`, docs/ai.pt-BR.md, "O revisionismo no impulso"): the IA15 drive
        /// adds the support of the `revisionism` movement (FN18) times `revisionism_weight`. Needs
        /// `ai_mobilise`. Off: the drive is the budget's alone.
        Settled revisionist_drive = false,
            "O apoio ao movimento revisionista empurra a IA a se armar: soma-se ao impulso que sobe a lei de conscrição, o serviço e a pesquisa militar.";
        /// TG1, the metropole's rival in a colonial war (`war::rival_aid`, docs/war.pt-BR.md): with
        /// `war`, each month the country without a player most hostile to the metropole sends the
        /// new country's irregulars arms from its own stocks and presses the metropole, whose war
        /// support falls; it never joins the war.
        /// See `data/military/war.ron`.
        Experiment rival_aid = false,
            "Na guerra colonial, o país sem jogador mais hostil à metrópole manda armas do próprio estoque aos irregulares do país novo e pressiona a metrópole, cujo apoio à guerra cai; ele nunca entra na guerra.";
        /// GV2 (`war::budget`, docs/ai.pt-BR.md, "O rival hostil"), with `ai_budget`: the peace
        /// budget answers the size of the largest hostile rival, not only the threat. It only shows
        /// with `peace_budget_pace`. Off: the threat alone.
        Experiment rival_race = false,
            "Com o orçamento militar da IA ligado, em paz ela também se arma pelo tamanho do maior rival hostil, e não só pela ameaça somada. Só faz efeito com o passo do orçamento de paz ligado.";
        /// Scorched earth (`war::scorch`, docs/war.pt-BR.md): a country that ordered it burns a
        /// share of each region that falls to the enemy, industry first (`SetScorchedEarth`). Read
        /// with the rules (`GameData::rules_with`). Off: the order is kept and does nothing.
        Settled scorched_earth = false,
            "O jogador pode mandar queimar, ao recuar, as fábricas, as minas e a energia da terra que vai perder; quem a toma recebe terra devastada.";
        /// The strategic AI's crisis and war in shadow (`shadow`, docs/ai.pt-BR.md, slice 4): every
        /// month the countries without a player weigh demands, answers and declarations and only
        /// record them, outside the save; the world is untouched. Read with the rules
        /// (`GameData::rules_with`). Off: nothing runs.
        Experiment shadow_ai = false,
            "A IA pesa, todo mês, que exigências faria, quem cederia e quem declararia guerra, e só anota: nada muda no mundo.";
        /// FN1, the supply by the path (`war::supply_path`, docs/war.pt-BR.md, "Suprimento: o que
        /// chega à frente"): with `war`, what reaches each front is what the route from the capital
        /// (or a port, overseas) through the states the country controls carries, by the transport
        /// of each state, times the ammunition the market delivered. Read with the rules. Off: the
        /// ammunition alone.
        Settled supply_path = false,
            "O que chega à frente é o que o caminho desde a capital leva, pelo transporte de cada estado.";
        /// The men the player wants in each theatre (`war::goals`, docs/war.pt-BR.md, "A meta de
        /// homens por teatro"): contingents go where a goal is short, from where there are most to
        /// spare, and those pinned stay. Needs `contingent_moves`. Off: each is sent by hand.
        Experiment theatre_goals = false,
            "O jogador diz quantos homens quer em cada teatro. Toda semana, quem falta pelo menos um contingente recebe do teatro com maior sobra, e o que passa da meta volta para o teatro da capital. Quem está numa frente, na reserva da guerra, em viagem ou fixado não se mexe. Precisa de `contingent_moves`. Desligada, cada contingente se manda à mão.";
        /// FN17 (`war::ai_orders`, docs/war.pt-BR.md, "A IA encomenda navios e aviões"): each January
        /// a country without a player orders new ships and aircraft with `threat_share` of the room
        /// over its needs times its threat ratio (that room over the IA5 peace ceiling), instead of
        /// the fixed `share`. Needs `ai_budget`. Off: the fixed `share` (0 in the data).
        /// See `peace.ron`.
        Settled threat_orders = false,
            "A IA encomenda navios e aviões com uma parte da sobra do orçamento militar que cresce com a ameaça que ela sente.";
        /// GV3 (`war::training`, docs/war.pt-BR.md, "O treino melhora por classe"): with
        /// `forces_1925_quality`, each army keeps the training of 1925 as its standard, and the
        /// standard moves each January, a class at a time, toward what the recruits' schooling allows,
        /// at the pace of the budget per soldier. Off: every army is fully trained within months.
        Experiment training_by_class = false,
            "Com a qualidade de 1925, o treino do exército melhora ao longo dos anos em vez de encher em poucos meses. Cada país tem um padrão de treino, que anda uma vez por ano, na medida da turma que entra. O limite é a alfabetização dos recrutas, e os homens de carreira treinam por inteiro. O ritmo é o orçamento militar por soldado: sem verba, a turma nova sai como a antiga. Precisa de `forces_1925_quality`. Desligada, todo exército chega ao treino cheio em meses.";
        /// NU1, the umbrella by the war's direction (`war::balance`, docs/war.pt-BR.md, "O
        /// guarda-chuva e a direção da guerra"): in the war a country declares, or the crisis where
        /// it demands, the bomb of an ally that only defends it does not count in the balance; only
        /// the allies that would join its attack do. The umbrella (N9) holds for the side attacked.
        /// The AI reads the same balance (IA13, FN11, N-IA). Off: each side counts its protectors.
        Experiment umbrella_direction = false,
            "Na guerra que o país declara, ou na crise em que exige, a bomba do aliado que só o defende não conta no equilíbrio; contam os aliados que entram no ataque. O guarda-chuva vale para quem é atacado.";
        /// RV4 (`ReserveRule::volunteers`, docs/war.pt-BR.md, "Reserva dos voluntários"): an army of
        /// volunteers leaves reservists too, for the years its contract sets, and the part-time
        /// force keeps its size. Needs `reserve_cohorts`. Off: the reserve of 1925 fades.
        /// See `data/military/peace.ron`.
        Experiment volunteer_reserve = false,
            "Os países sem serviço obrigatório também renovam a reserva. O soldado que cumpre o contrato fica nela pelos anos que deve, e a força de meio período mantém o tamanho em paz. Precisa de `reserve_cohorts`. Desligada, a reserva de 1925 desses países some em 15 anos.";
        /// The war on land in the tick (`war::fight`, docs/war.pt-BR.md, "A guerra no tick"):
        /// fronts, combat, advance and control. Needs `forces`; a declared war without it only
        /// mobilizes.
        Experiment war = false,
            "A guerra em terra: frentes, combate, avanço e controle do território.";
        /// The war economy (EG1, `war::conversion`, docs/war.pt-BR.md, "Economia de guerra"):
        /// civilian plants of goods close to a military one convert to it, through months in
        /// conversion paid by the treasury, and come back in peace. Off: the military goods come
        /// only from the military plants.
        /// See `data/military/war_economy.ron`.
        Settled war_economy = false,
            "A economia de guerra: fábricas civis de bens próximos passam meses em conversão e viram fábricas militares, e voltam na paz.";
        /// FN8, the memory of war (`war::memory`; the owner's FN8, 2026-12-03): with `war`, each
        /// country remembers its dead and its people under the enemy in a war against the other
        /// side's leader; the memory falls with the country's deaths (the cohort that lived it) and
        /// weighs on the relations' hostility and on revisionism. Saves the memories. Off: nothing is
        /// remembered.
        /// See `docs/war.pt-BR.md`, `data/diplomacy/relations.ron`.
        Settled war_memory = false,
            "A memória da guerra: o país lembra os mortos e a terra ocupada por um inimigo; a lembrança some com a geração que viveu a guerra e pesa na hostilidade e no revisionismo.";
        /// A war wakes the colonies (`borders::independence::Push`, docs/borders.pt-BR.md, "A guerra
        /// acorda a colônia"): a movement that has its cause gains support each January by the
        /// largest of three: the memory of war of its metropole or its own, the reserve the
        /// metropole called up in a war between states, and the exits of the last ten years in its
        /// theatre. Read only with `independence`; the memory needs `war_memory`, the theatre the
        /// file of theatres. Off: only the movement's own pace.
        /// Measured with `community_support` on, and it depends on it: without it most colonies ask
        /// with no war at all (68% of their people, against 10%), and a war hardly changes who asks.
        /// Whoever turns that switch off has to measure this one again.
        /// See `data/borders/independence.ron`.
        Experiment war_wakes_colonies = false,
            "Independência: a guerra acelera o movimento onde a causa já existe. A cada janeiro ele ganha apoio pela maior de três coisas: a metrópole saiu gasta da guerra ou a própria colônia foi ocupada; a metrópole chamou a reserva para uma guerra entre Estados; ou vizinhos do mesmo teatro saíram nos últimos dez anos. Domínio e colônia sem causa não ganham nada. Desligada, o movimento só anda no seu próprio ritmo.";
        /// Who still wants the war (`war::will`, docs/treaties.pt-BR.md, "Quem ainda quer a guerra"), with
        /// `negotiation` and `coalition_peace`: the end of the war weighs only in the answer of a
        /// government that wants out (fallen, its support spent, its forces far below the enemy's).
        /// Declared on and holding none of the enemy's land, it signs a peace at no loss, and gives no land; attacking or
        /// occupying, only one that gives it something, until a year passes without land taken. And a
        /// government that has not fallen does not offer its whole country. Off: the end of the war is
        /// worth a year of the forces' cost to every AI.
        /// See `data/military/war.ron`.
        Experiment war_will = false,
            "Em guerra, a IA que não quer sair dela não paga nem cede para que acabe. A que foi atacada e não ocupa terra aceita a paz sem perda; a que atacou, ou ocupa terra do inimigo, só assina se ganhar algo ou receber a exigência da guerra. Depois de 52 semanas sem terra tomada, ela também aceita a paz sem perda. Quem quer sair (governo caído, apoio à guerra esgotado ou forças muito menores) responde como antes. Governo que não caiu não oferece o país inteiro. Precisa de `negotiation` e `coalition_peace`. Desligada, o fim da guerra vale o mesmo para toda IA.";
        /// FN5, the warhead cap (`GameCommand::WarheadCap`, docs/war.pt-BR.md): the nuclear
        /// programme stops its warhead order at the cap the player set. Off: a cap set is kept but
        /// not read.
        Settled warhead_cap = false,
            "O jogador fixa um teto de ogivas, e o programa nuclear para de encomendar quando o estoque chega a ele.";
    }
}

impl Switches {
    /// `state_levels_obey` with the rules it stands on: levels that change one by one, and the
    /// government's orders.
    pub fn state_levels_on(&self) -> bool {
        self.state_levels_obey
            && self.fixed_methods
            && self.switch_by_level
            && self.gradual_switches
    }

    /// `treasury_builds_own` with the rules it stands on: levels the state may own, which obey it.
    pub fn treasury_builds_on(&self) -> bool {
        self.treasury_builds_own && self.state_industry && self.state_levels_on()
    }

    /// The switches `data/rules.ron` ships with: those of the table that ship on, the rest off.
    pub fn shipped() -> Self {
        let mut s = Self::default();
        for rule in RULES.iter().filter(|r| r.ships_on) {
            s.switch_on(rule.name).expect("a rule of the table");
        }
        s
    }

    /// Switches one rule on by name; unknown names are refused.
    pub fn switch_on(&mut self, name: &str) -> Result<(), String> {
        let Some(on) = self.field(name) else {
            return Err(format!(
                "unknown rule switch {name} (known: {})",
                Self::NAMES.join(", ")
            ));
        };
        *on = true;
        if name == "historical_pressure" {
            self.bundle_history();
        }
        Ok(())
    }

    /// These switches with the ones named in a comma-separated list on.
    pub fn with(mut self, names: &str) -> Result<Self, String> {
        for name in names.split(',').map(str::trim).filter(|n| !n.is_empty()) {
            self.switch_on(name)?;
        }
        Ok(self)
    }

    /// H8: the switches the starting rule `historical_pressure` puts on together (H2 to H7).
    pub const HISTORICAL_PRESSURE: &'static [&'static str] = &[
        "casus_belli",
        "characters",
        "history_agendas",
        "history_entries",
        "history_pressure",
        "history_war_push",
    ];

    fn bundle_history(&mut self) {
        for name in Self::HISTORICAL_PRESSURE {
            self.switch_on(name).expect("a switch of H2 to H7");
        }
    }

    /// H8: with `historical_pressure` on (set in `data/rules.ron` too), the switches of H2 to H7
    /// on.
    pub fn bundled(mut self) -> Self {
        if self.historical_pressure {
            self.bundle_history();
        }
        self
    }

    /// The names of the switches that are on, in the order of `NAMES`, for a screen.
    pub fn names_on(&self) -> Vec<&'static str> {
        let mut s = *self;
        Self::NAMES
            .iter()
            .copied()
            .filter(|name| s.field(name).is_some_and(|on| *on))
            .collect()
    }

    /// The switches named in a comma-separated list on, the others off.
    pub fn parse(names: &str) -> Result<Self, String> {
        Self::default().with(names)
    }
}

/// The page of the rules, in Portuguese, with a column for each of `states` that says where each
/// rule is on. Generated when someone asks (`bf-bench --rules-page`), not kept in the repository: it
/// changed with every rule and made every branch touch the same file.
pub fn page(states: &[(&str, Switches)]) -> String {
    let mut s = String::from(
        "# Chaves de regra\n\nCada regra nova entra desligada, com o jogo igual ao de antes; ligar é \
         outra decisão, medida contra a faixa (`docs/wiki/principios.md`). `rules.ron` é o que os \
         testes e o `bf-bench` leem; `rd1` é o perfil medido; o jogo abre com `play`.\n",
    );
    let on: Vec<Vec<&str>> = states.iter().map(|(_, sw)| sw.names_on()).collect();
    for area in Area::ALL {
        write!(s, "\n## {}\n\n| Chave | Tipo |", area.title()).expect("a string");
        for (name, _) in states {
            write!(s, " {name} |").expect("a string");
        }
        s.push_str(" O que faz |\n|---|---|");
        s.push_str(&"---|".repeat(states.len() + 1));
        s.push('\n');
        for rule in RULES.iter().filter(|r| r.area == area) {
            write!(s, "| `{}` | {} |", rule.name, rule.kind.title()).expect("a string");
            for names in &on {
                let state = if names.contains(&rule.name) {
                    "ligada"
                } else {
                    "—"
                };
                write!(s, " {state} |").expect("a string");
            }
            writeln!(s, " {} |", rule.text).expect("a string");
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each area in alphabetical order, so that a new rule has one place.
    #[test]
    fn the_rows_are_in_order() {
        for area in Area::ALL {
            let names: Vec<_> = RULES.iter().filter(|r| r.area == area).collect();
            for pair in names.windows(2) {
                assert!(pair[0].name < pair[1].name, "{} comes late", pair[1].name);
            }
        }
    }

    #[test]
    fn every_rule_says_what_it_does_and_is_on_the_page() {
        let page = page(&[("rules.ron", Switches::shipped())]);
        for rule in RULES {
            assert!(!rule.text.trim().is_empty(), "{} says nothing", rule.name);
            assert!(!rule.text.contains(['|', '\n']), "{}", rule.name);
            assert!(
                page.contains(&format!("| `{}` |", rule.name)),
                "{}",
                rule.name
            );
        }
    }

    /// The rules the starting choice puts on together are choices themselves.
    #[test]
    fn the_historical_pressure_is_a_choice() {
        for rule in RULES.iter().filter(|r| r.kind == Kind::Choice) {
            assert!(
                rule.name == "historical_pressure"
                    || Switches::HISTORICAL_PRESSURE.contains(&rule.name),
                "{}",
                rule.name
            );
        }
        let on = Switches::parse("historical_pressure").unwrap().names_on();
        assert_eq!(on.len(), 1 + Switches::HISTORICAL_PRESSURE.len());
    }
}
