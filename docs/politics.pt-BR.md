# Política nacional: leis, grupos de interesse e movimentos

Estado: contrato e catálogo da fase 3. O código está em `crates/bf-sim/src/politics.rs`; os dados,
em `data/politics/` (catálogo) e `data/scenario/1925/laws.ron` (leis vigentes em 1925, método e
fontes em `data/scenario/1925/LAWS.md`); os nomes, em `assets/i18n/*/politics.ftl`. O estado que
muda no jogo (leis em vigor, peso dos grupos, movimentos, legitimidade, registro das mudanças) está
em `crates/bf-sim/src/polity/`, salvo e no hash, e roda: os efeitos com onde cair chegam à
economia, os movimentos crescem e decaem pela causa medida e os países sem jogador mudam de lei e de
forma de governo sozinhos (seção "Dinâmica").

## O desenho

Três peças, ligadas por **efeitos** (`politics::EFFECTS`, 37 números em milésimos):

```text
lei ──declara──▶ efeitos ◀──pesa── grupo de interesse (base: profissões)
                    │
                    └──medido por── causa do movimento ──quer──▶ lei (ou independência)
```

- **Lei.** Pertence a um grupo de leis; todo país tem exatamente uma lei de cada grupo (os dois
  grupos coloniais, só quem tem colônias). A lei não faz nada por si: declara efeitos sobre o que a
  simulação tem (migração, orçamento, renda) ou terá (sindicato, mídia, comunidades, colônias).
  Há três modos de somar efeitos de leis diferentes: multiplicador (1000 neutro), parcela somada
  (0 neutro) e teto (o menor vale).
- **Grupo de interesse.** Bloco com o mesmo interesse material, tirado das 13 profissões de
  `economy::PROFESSIONS`. Entre os grupos gerais, as parcelas de cada profissão somam 1000: todo
  mundo está em um bloco, ninguém em dois. Um grupo pode nomear uma comunidade (cultura + religião,
  por id) e então só recruta nela; o catálogo de comunidades vem em PR paralelo, e o vínculo é só o
  id, conferido pela sintaxe.
- **Movimento.** Quer uma lei (ou independência) e cresce só enquanto a **causa** vale: condições
  sobre indicadores da simulação (`politics::INDICATORS`) ou sobre os efeitos das leis em vigor,
  medidas em quem ele recruta.

### Causa visível

- **Postura sem rótulo.** A postura de um grupo diante de uma lei é a soma, efeito por efeito, do
  peso do grupo (−3 a 3) vezes a distância da lei ao neutro (`Politics::score`). A tela mostra os
  termos (`Politics::terms`): "os grandes proprietários se opõem porque a renda da terra cai 40 %".
  Não há ideologia atribuída ao grupo. Quem entra no grupo muda quando as profissões mudam, e a
  postura acompanha.
- **Movimento sem sorteio.** Nenhum movimento nasce por evento aleatório. Cada condição tem uma
  margem (quanto o valor passou do limite, em milésimos do espaço até o fim da faixa); a menor
  margem dá o ritmo (`MovementKind::pressure`) e a tela diz qual condição está segurando.
- **Persistência.** Sem a causa, o apoio cai pela metade a cada `persistence` anos. O movimento
  sobrevive à causa e volta mais forte se ela voltar.
- **Movimento que termina.** O teste recusa um movimento cuja lei-objetivo mantém a própria causa.

### Onde a lei vale

- **Metrópole:** leis dos grupos não coloniais e não dirigidas.
- **Comunidade visada:** as mesmas, mais as leis dirigidas (`targeted`: nacionalidade oficial,
  segregação, exclusão, lei religiosa, ateísmo de Estado, leis de passe, exclusão racial). O cenário
  diz, por id, quais comunidades cada lei dirigida atinge; em 1925 a lista fica vazia até existir o
  catálogo de comunidades, e a fonte diz em palavras quem é o alvo.
- **Colônias:** as leis coloniais e a política econômica da metrópole (tributação, propriedade,
  terra, comércio, capital estrangeiro). Trabalho, bem-estar, direitos e mídia da metrópole param
  na fronteira: as colônias tinham códigos próprios. Por isso o francês vota e o senegalês não.
- **País súdito** (RAJ, IRQ, protetorados): leis próprias; o movimento de independência mede as
  leis coloniais do suserano.

### O que é determinístico

Tudo: dados inteiros em milésimos, sem ponto flutuante, sem sorteio. Os tipos de cálculo
(`combine`, `margin`, `score`, `effects`) são funções puras e testadas.

## O catálogo

| | Quantidade |
|---|---|
| Categorias | 7 (economia, trabalho, bem-estar, direitos, informação, Estado, império) |
| Grupos de leis | 24 (2 coloniais; `government` é a forma de governo) |
| Leis | 99 (8 dirigidas a comunidades, 10 formas de governo) |
| Efeitos | 37 (10 ligados à economia) |
| Indicadores | 17 (12 medidos: 11 da economia e a legitimidade) |
| Grupos de interesse | 8 |
| Tipos de movimento | 23 (`income_tax`, `fiscal_reform`, `regime_change` e `revisionism` entraram na fase 3d) |

O que a fase 3 pediu e onde ficou:

- **Saúde ligada a remédios e hospitais:** grupo `health`, efeitos `health_state_share` (parcela do
  hospital paga pelo tesouro; hoje o Estado paga tudo) e `medicine_subsidy` (o bem `medicines` já
  existe).
- **Mídia:** grupos `press` e `broadcasting`, efeitos `censorship` e `state_media`; indicador
  `media_reach` para quando imprensa, rádio, TV e internet virarem edifícios e serviço consumido.
- **Corrupção:** grupo `civil_service`, efeitos `corruption` (parcela do orçamento perdida) e
  `tax_collection`; movimento `anti_corruption`.
- **Descolonização:** grupos `colonial_rule` e `colonial_labour`; movimentos `independence` e
  `colonial_labour_reform`, que recrutam nas colônias.
- **Estatal com lucro para o tesouro:** grupo `ownership`, efeitos `state_ownership`,
  `state_investment_share` e `state_profit_to_treasury`.
- **Leis que já existem:** `internal_passports` dá os mesmos 250/100 de
  `MigrationLaw::Restricted` (o teste confere); os tetos de `taxation` limitam as alíquotas por
  classe do orçamento.
- **Forma de governo** é o grupo de leis `government` (10 leis, as chaves de `government` em
  `countries.ron`). A lei de 1925 vem de `countries.ron` quando `laws.ron` não a nomeia, e muda
  pelo mesmo mecanismo das outras: comando, movimento (`regime_change`) ou grupos. O regime soma
  repressão, censura e privilégio da Igreja aos das leis de polícia, imprensa e religião; o voto
  continua em `franchise`.

## 1925

Os 83 países do cenário têm uma lei por grupo, a partir de 7 modelos (Europa parlamentar, domínio,
Europa centro-oriental, república latino-americana, monarquia tradicional, soviético, microestado)
com substituições país a país. Cada país tem a fonte (constituição e leis da época). Há 132
mudanças datadas de 1925 a 1994 como referência, sem disparar nada, entre elas propiska
(1932-12-27), hukou (1958-01-09) e as leis de passe sul-africanas (em vigor em 1925 pela Natives
(Urban Areas) Act 1923, abolidas em 1986-07-01). O teste confere que cada mudança troca a lei
vigente.

## Fontes

- **Catálogo:** desenho próprio. Os números dos efeitos são ordens de grandeza para calibrar
  quando cada sistema for ligado; o que vale agora é a ordem das leis em cada grupo e quais efeitos
  cada uma move.
- **1925:** os próprios atos legais (fatos, sem texto copiado), citados país a país em `laws.ron`;
  método, confiança e o que conferir em `data/scenario/1925/LAWS.md`.
- **Comparação:** o mod Cold War Era do Victoria 3 só como ordem de grandeza
  (`benchmarks.pt-BR.md`). Nenhum nome, texto ou dado dele nem do Victoria 3 entrou.

## No jogo (`polity.rs`)

- **Estado** (`GameWorld::politics`, `PoliticsState`): lei em vigor por país e grupo (parte de
  `laws_1925`), comunidades visadas, peso de cada grupo de interesse (milésimos), apoio, pressão e
  condição mais fraca de cada movimento, legitimidade (milésimos), pedidos pendentes e o registro
  de cada mudança (data, país, de, para, quem: comando, movimento ou grupos).
- **Comando** `GameCommand::SetLaw { tag, law }` (índice em `Politics::laws`): o pedido fica
  pendente e o sistema `politics` o aplica no mesmo dia; lei desconhecida, lei colonial de país
  sem colônias e etiqueta desconhecida não fazem nada; de dois pedidos para o mesmo grupo vale o
  último.
- **Leitura** para a interface: `PoliticsState::{laws_in_force, law_in_force, clout,
  active_movements, legitimacy, pending_laws, law_changes}` e `polity::{possible_laws, stance,
  effects_in_force, scope_of}`. `stance` compara o conjunto de leis em vigor com o mesmo conjunto
  trocando uma lei e devolve, efeito por efeito, peso × variação do efeito combinado (um teto de
  outro grupo conta como o povo o sentiria) e o total.
- **Peso dos grupos** (mensal, dia 1): metade da parcela das pessoas da metrópole, metade da
  parcela da renda, pelas profissões de cada grupo. Grupos de uma comunidade ficam com zero até as
  comunidades entrarem nos pops.

## Dinâmica

O sistema `politics` (`polity/system.rs`) roda todo dia, mas só faz conta no dia 1 de cada mês e,
para movimentos e mudança de lei, em 1º de janeiro.

### O que a lei faz na economia

O sistema escreve em `Market::laws.effects` (metrópole e colônias) o que as leis em vigor dizem; a
economia lê ali. Efeito que nenhuma lei em vigor declara fica com a regra de antes (sem lei, sem
mudança). Os 14 efeitos ligados e onde caem:

| Efeito | Onde cai | Arquivo |
|---|---|---|
| `migration_within_state`, `migration_between_states` | multiplicam o alcance da migração (junto com `SetMigrationLaw`) | `econ/migration.rs` |
| `tax_cap_lower`, `_middle`, `_upper` | teto das alíquotas de renda por classe, na regra anual, no comando e na troca de lei; o que o teto corta (média das três classes, até 12 %) vira imposto sobre o consumo | `econ/public.rs` (`cap_taxes`), `econ/week.rs` |
| `tax_collection` | parte do imposto lançado que chega ao tesouro; o resto fica com o contribuinte | `econ/week.rs` |
| `health_state_share`, `education_state_share` | parte do hospital e da escola que o tesouro paga; o usuário paga o resto da poupança | `econ/week.rs` |
| `school_enrolment_target` | teto da cobertura escolar que conta para a alfabetização | `econ/yearly.rs` |
| `landowner_rent` | parte do lucro da terra que vai ao proprietário (1 = o pagamento aos donos, como antes); abaixo de 1, a diferença vai ao camponês | `econ/week.rs` |
| `state_ownership`, `state_profit_to_treasury` | parte do pagamento aos donos da indústria que vai ao Estado em vez dos capitalistas; dessa parte, a que entra como receita do Tesouro (o resto é reinvestido) | `econ/week.rs` |
| `tariff`, `foreign_investment` | canal por onde o saber de fora entra na pesquisa: protótipo e indústria do que o mundo já faz, imitação e, com piso alto, a ciência que o mundo já conhece; tarifa até 25 % e capital aberto deixam a regra sem canal (`late-industrialization.pt-BR.md`, "A imitação com canal") | `research_system.rs`, `foreign_capital.rs` |

Os outros 23 efeitos esperam sistema (sindicato, previdência, investimento estatal, comunidades,
mídia, colônias, fronteiras, exército) e não fazem nada ainda.

### Imposto sobre o consumo

O modelo só tinha imposto de renda, e os Estados de 1925 presos à tributação indireta viviam de
tarifa e imposto de consumo. Sem isso, o teto de lei cortava a receita inteira: na primeira
versão, o mundo de 2025 ficava com urbanização de 0,475 contra 0,585 sem tetos, porque menos
receita é menos obra pública (moradia urbana, infraestrutura, escola).

- **Regra:** o que os tetos cortam das alíquotas que a regra pede (média das três classes) é
  cobrado sobre o que os pops compram na semana (`Budget::indirect_rate`), tirado do que sobra
  depois de comprar e poupar. Quem poupa mais paga menos: é regressivo, como foi.
- **Teto do imposto sobre consumo:** 12 % (`public::INDIRECT_CEILING`), derivado do cenário: a
  maior alíquota que a regra histórica pede da classe baixa (1975), que paga sobretudo pelo que
  compra. Sem fonte de receita indireta por país em 1925 no repositório; a tarifa sobre comércio
  de verdade vem com as fronteiras (fase 4).
- **Lei nova no meio do ano:** o que já tinha sido cortado continua cobrado no consumo, e o corte da
  lei nova se soma (`public::lower_to_caps`). Até 30/12/2026, qualquer mudança de lei, mesmo sem
  relação com imposto, apagava o imposto sobre o consumo do país até janeiro.
- **Na tela:** `Budget::revenue_indirect` (imposto sobre consumo da semana) e
  `Budget::revenue_firms` (lucro de estatais ao Tesouro) estão dentro de `Budget::revenue`; o
  imposto de renda é o resto.
- **Na postura:** a classe paga o imposto de renda até o teto mais o indireto. Trocar a tributação
  indireta pela progressiva tira imposto do consumo do camponês e do operário e põe na renda do
  alto; eles passam a apoiar o imposto de renda.

### Postura: a regra geral

- **Efeito combinado.** A postura compara o conjunto de leis em vigor com o mesmo conjunto trocando
  uma lei; o termo é peso × variação do efeito combinado.
- **Teto não é alíquota.** Um teto conta pelo que ele deixa o Estado cobrar: a variação de
  `min(teto, alíquota que a regra pede)` de cada classe (`PoliticsState::taxes`, medido todo mês).
  Subir o teto da classe baixa de 15 para 20 % não custa nada a quem paga 5 %. Vale para todo efeito
  do tipo teto que vier a ter regra por trás.
- **Quem recebe do Estado ganha com a arrecadação.** O que os tetos acrescentam à receita (variação
  de alíquota de cada classe × parcela da classe na renda) entra no termo `tax_collection`, que o
  funcionalismo e os militares pesam a favor.
- No Brasil de 1925, trocar tributação indireta por imposto progressivo deixa camponeses e
  trabalhadores neutros (a regra pede 5 % e 9 %, abaixo dos dois tetos), proprietários e
  empresariado contra (o teto da classe alta passa de 8 % para 15 % efetivos) e o funcionalismo a
  favor.
- **Crise fiscal pesa mais.** O termo de arrecadação é multiplicado por 1 + 2 × `fiscal_stress`
  (até 3 vezes): com o Tesouro sem dinheiro, quem vive do Estado quer mais receita.
- **Falta o custo do gasto.** Lei de bem-estar (saúde, escola, previdência) aparece só pelo
  benefício: ninguém vê o imposto que ela vai exigir. É o próximo ajuste da postura.

### Peso dos grupos

Mensal. Da força política, a parcela com voto (`franchise`, em milésimos) vai por cabeça e o resto
por renda: sem voto só o dinheiro fala; com sufrágio universal, cabeça e dinheiro pesam metade cada.

### Movimentos

- **Pressão:** a margem da condição mais fraca (`margin`), medida em quem o movimento recruta
  (alfabetização, desemprego e necessidades pela profissão; os outros indicadores pelo país;
  efeitos pelas leis em vigor). Indicador que a simulação ainda não mede (preço, desigualdade,
  alcance da mídia, imigrantes, território perdido) dá margem zero: o movimento não cresce. O
  território perdido é medido com a chave `lost_territory` (FN18, `relations.pt-BR.md`).
- **Pressão em termos nomeados** (`polity::Pressure`, fatia H1 de `history-rails.pt-BR.md`): a
  margem da condição mais fraca, o que o líder soma e o que a pressão histórica soma. A soma vale
  enquanto a margem é positiva, com teto de 1000; margem zero continua zero. Hoje o líder e a
  pressão histórica são lugares vazios (zero), e a pressão é a margem, como antes. A tela do
  Acompanhamento lê os termos: a margem da condição mais fraca com o valor, e o líder e a pressão
  histórica quando somam algo.
- **Apoio** (milésimos de quem ele recruta): sobe `growth × pressão` por ano (pelo menos 1), cai pela
  meia-vida `persistence` sem causa ou com a meta em vigor.
- **Mobilização:** apoio × recrutas ÷ população. **Legitimidade** = 1000 − 3 × a soma da
  mobilização dos movimentos sem resposta.
- **Legitimidade em casa** (chave `legitimacy_at_home`, desligada): a soma deixa de fora os movimentos
  das colônias (`independence`, `colonial_labour_reform`). A mobilização deles é uma parte da gente
  das colônias, e sem a chave entra na soma como se fosse uma parte da gente da metrópole: 10 % de
  uma colônia pequena custam os mesmos 30 pontos que 10 % do país. Com a chave eles crescem, pedem lei
  e se separam como antes; só a legitimidade da metrópole não os lê.
- Movimentos de comunidade (`Targeted`) ficam parados até as comunidades entrarem nos pops;
  `independence` e `revisionism` crescem mas nunca vencem (pedem fronteira e guerra).

### Onde a condição já é plena (chave `cause_full_mark`, desligada)

A força de um movimento vai de zero, no limite de cada condição, a 1000, no fim da régua dela, e a
condição mais fraca é a que manda. Para a terra perdida, o fim da régua é o país inteiro: a
Alemanha, com 97 por mil do povo de 1925 em terra perdida, fica com força 49 por mais que o
desemprego suba, e o revisionismo cresce no máximo 3 por mil ao ano.

Com a chave, cada condição pode dizer onde já vale por inteiro (`full` em
`data/politics/movements.ron`). O começo não muda. Por ora só o revisionismo tem marcas:

| Condição | Começa | Plena sem a chave | Plena com a chave |
|---|---:|---:|---:|
| Terra perdida, por mil do povo | 50 | 1000 | 100 |
| Desemprego, por mil de quem o movimento recruta | 80 | 1000 | 250 |
| Crescimento por ano com força plena, por mil | – | 60 | 150 |

São valores de desenho. A régua é o partido nazista, com 37 % dos votos em julho de 1932
(`docs/ai.pt-BR.md`): três anos de crise plena levam o movimento a cerca de 45 % de quem ele
recruta. A conta vale também para os movimentos das colônias, que ainda não têm marcas.

### Desemprego em lei própria (PV1, chave `unemployment_law_apart`, desligada)

Hoje a lei de previdência traz dois efeitos juntos, a aposentadoria (`pension`) e o auxílio ao
desempregado (`unemployment_benefit`), e um país não muda um sem o outro. Com a chave, o grupo
`social_insurance` fica só com a aposentadoria, e o auxílio passa para um grupo novo,
`unemployment_insurance`. Os números são os de hoje, repartidos:

| `social_insurance` | `pension` | `unemployment_insurance` | `unemployment_benefit` |
|---|---|---|---|
| `family_and_charity` | 0 | `no_unemployment_pay` | 0 |
| `poor_relief` | 30 | `unemployment_relief` | 30 |
| `workers_insurance` | 300 | `voluntary_funds` | 100 |
| `social_security` | 500 | `compulsory_insurance` | 400 |

- **Movimentos:** `unemployment_pay`, novo, pede `compulsory_insurance` com as causas, os recrutas
  e o ritmo de `social_protection`, que continua pedindo `social_security`. `social_protection`
  ainda lê o auxílio como causa; por isso, com a chave, a meta dele já não desfaz essa causa (o
  movimento para porque a meta está em vigor). A regra própria da velhice é outra fatia.
- **Ninguém recebe o auxílio ainda**, como sem a chave: só a política o lê.
- **1925:** a lista `added` de `data/scenario/1925/laws.ron` tem os 19 países com lei; os outros 64
  ficam com `no_unemployment_pay`. Vale a norma nacional que em 1/1/1925 já dava direito a auxílio
  ou subsídio, sem depender de outro ato (escolha de desenho; `LAWS.md`).
- **Save de antes da chave:** os grupos de lei são guardados por posição, e o novo entra no fim.
  Cada país recebe a lei que paga o que a previdência dele pagava, então nenhum efeito muda no dia
  da carga (`PoliticsState::fit`). O caminho inverso é recusado com uma mensagem.
- **Antes de ligar:** as frases de `law-social_security-desc` e `movement-social_protection-desc`
  falam do auxílio e mudam com a chave; as datas do histórico que hoje são de `social_security` por
  causa do desemprego (Alemanha 1927, Canadá 1940) passam para `compulsory_insurance`.

### A roça própria é trabalho (chave `own_plot_is_work`, desligada)

**O defeito.** O `unemployment` dos movimentos conta como parado todo camponês que nenhuma fazenda
emprega: 54 % da força de trabalho da China. Quem perde a vaga na cidade vira trabalhador de rua no
mesmo mês (`informal_trade`) e conta como empregado. No rd1 a China passa por isso do limiar de
`regime_change` (15 %) o século todo, e a legitimidade baixa leva o apoio até a guerra civil
(`capital-goods.pt-BR.md`, "A China com o salário ligado").

**A regra.** Com a chave, saem da conta os camponeses que a terra livre do estado alimenta
(`measure::tillers`, pela mesma conta de terra da comida de subsistência), e entram os operários de
rua (`measure::street_workers`). O camponês sem terra continua. Os limiares não mudam.

**Medido** (rd1 `1e6dfd64`, 61 anos, uma rodada por caso; países acima de 1 milhão):

| | sem a chave | com a chave |
|---|---:|---:|
| "Desemprego" da China visto por `regime_change`, 1932 / 1960 / 1985 | 54 / 54 / 54 % | 5 / 17 / 25 % |
| O mesmo na URSS | 44 / 29 / 22 % | 7 / 20 / 22 % |
| Países em que `social_protection` cresce, 1955–64 | 1 | 31 |
| Países em que `regime_change` cresce, 1955–64 | 8 | 5 |
| Países em que `revisionism` cresce, 1925–34 | 17 | 1 |
| Apoio da China a `regime_change` em 1985 | 130, depois da mudança de 1959 | 170 e subindo |

- **O trabalho de rua não é crise.** Em país que se urbaniza ele cresce por décadas, e a proteção
  social passa dos 8 % só por ele em 33 países já em 1925–34.
- **`revisionism` deixa de crescer.** Recruta soldados, escriturários, proprietários e poucos
  operários; o desemprego dele vinha dos camponeses. A Alemanha de 1932 lia 13 % e passa a ler 0.
- **A China continua sem resposta aos movimentos**, com legitimidade zero desde os anos 50; a
  mudança de regime só começa mais tarde.

**Até 2022** (mesma base, 98 anos, uma rodada por caso):

- **A China não desaba** nos dois casos medidos: a chave sozinha, e a chave com salário pela escassez,
  método pela perda de insumo e a perturbação de −4 ‰. Este segundo caso, sem a chave, tem guerra
  civil em 1960, 1964 e 1968–69. É um caso só: não prova que o desabamento some sempre.
- **O trabalho de rua domina a leitura no fim do século.** Entre os que `social_protection` recruta:

| "Desemprego" com a chave (sem a rua) | 1932 | 1960 | 1985 | 2005 | 2020 |
|---|---:|---:|---:|---:|---:|
| EUA | 3,9 % (0,1) | 11,6 % (0,1) | 19,5 % (0) | 27,6 % (0) | 30,5 % (0) |
| Alemanha | 1,1 % (0) | 6,1 % (0,2) | 7,1 % (0) | 9,2 % (0) | 10,4 % (0) |
| China | 17,1 % (1,6) | 45,9 % (1,3) | 66,3 % (0,5) | 76,7 % (0,4) | 81,4 % (0,3) |
| Índia | 21,1 % (0,1) | 44,9 % (0,7) | 65,3 % (0,3) | 65,7 % (1,8) | 65,5 % (0,2) |
| Países em que só a rua passa dos 8 % | 32 de 61 | 28 de 80 | 63 de 107 | 84 de 120 | 90 de 128 |

A chave tira um erro (o lavrador como desempregado) e deixa outro (o ambulante como desempregado
inteiro). Por isso fica desligada até a decisão sobre como o jogo representa quem perde o sustento.

**Quem lê a outra conta.** `econ::gold::unemployment` conta todo camponês e não conta a rua. Leem
dela a confiança das famílias, a IA que desvaloriza, os trilhos da história e a pressão histórica,
os personagens e as agendas. Se ela usasse a conta da política:

- a confiança reagiria à rua, que cresce quando a fábrica demite, e não à saída do campo;
- os trilhos que pedem 15 % (Alemanha, EUA e Reino Unido dos anos 30; Roosevelt) não abririam, porque
  a simulação não tem desemprego da Depressão;
- a IA que desvaloriza veria a alta anual do trabalho de rua.

**Na tela os números se contradizem.** Já com a chave desligada, dois painéis chamam de "Desemprego"
contas diferentes:

| Painel | O que conta | China |
|---|---|---:|
| Confiança | todo camponês sem fazenda é desempregado; a rua, não | perto de 54 % |
| Estado | só quem não é camponês; a rua, não | perto de zero |
| Acompanhamento | a condição do movimento; muda com a chave | 54 % ou 5 a 25 % |

**O do painel do estado está certo como desemprego.** Quem planta a própria roça ou trabalha por conta
própria está ocupado, e a estatística de desemprego é sobre quem procura emprego. O nome a mostrar é
"Desemprego (fora do campo)". O valor perto de zero é o que a simulação faz, e falta nela a demissão
da crise; não é a taxa histórica. Os 54 % medem outra coisa, útil com outro nome: "Fora do emprego
assalariado". A tela só troca o que mostra; a regra da confiança segue lendo a conta dela.

### Greve em paz (chave `peace_strikes`, desligada)

Regra em `crates/bf-sim/src/strikes.rs`, números em `data/politics/strikes.ron`. Todos são **valores
de desenho**, a medir: nenhum vem de fonte. Escolhas do dono GP1 a GP7, todas na recomendada.

- **Tensão, sem sorteio (GP1).** Cada país guarda uma tensão de 0 a 1000. A cada mês ela sobe com o
  apoio ao movimento `labour_rights` e com a queda do salário real em um ano, e cai 4 % por si (12 %
  se a lei que o movimento pede já vale). O mesmo mundo dá a mesma greve.
- **Salário real por setor.** É a folha das fábricas (tirada do lucro e da fatia do salário) por
  trabalhador, dividida pelo nível de preços. O jogo guarda duas médias móveis, de 13 e de 52 semanas,
  e não os doze meses: a queda é a distância entre as duas. O primeiro ano de jogo só fixa o nível.
- **Queda do país.** É a média dos setores, pesada pelos trabalhadores de cada um. Setor em alta ou com
  queda menor que 2 % conta zero, mas entra na conta com os seus trabalhadores. Assim um setor pequeno
  em crise não leva o país inteiro à greve, e a alta de um não esconde a queda de outro.
- **Quem para (GP2).** Com 600 de tensão, param os setores em que o salário caiu (sem queda em nenhum,
  o maior deles). Com 850, os outros setores param junto, com menos adesão, e a greve é geral. Os
  setores são mineração, indústria pesada, indústria leve, energia e infraestrutura, só na metrópole.
  O campo, os serviços e as repartições não param; a indústria militar fica com a greve contra a guerra.
- **O que para.** As fábricas rodam sem os grevistas, pelo mesmo mecanismo da greve contra a guerra
  (`econ::monthly::on_strike`, GP7). Os grevistas não perdem o emprego. Sem produção não há folha: a
  renda cai e as famílias vivem da poupança (GP5).
- **Quanto dura.** O fundo de greve é um quarto da poupança de operários e qualificados, em semanas de
  renda, entre 2 e 26. A adesão cai em linha reta até o fundo acabar.
- **Três respostas (GP3).** *Ceder*: o salário do setor volta ao de um ano antes (alta de 5 % a 25 % da
  fatia do salário), sai do lucro e se desfaz em três anos; custa legitimidade pelo peso dos
  empresários. *Esperar*: a greve se esgota e deixa 300 de tensão. *Reprimir*: acaba quatro vezes mais
  rápido, custa legitimidade pelo peso dos operários e devolve 250 de tensão um ano depois. A
  legitimidade perdida volta em dois anos.
- **Quem decide (GP4).** O jogador responde com `AnswerStrike`; quatro semanas de silêncio valem por
  esperar. A IA escolhe em duas semanas a resposta mais barata: produção perdida, lucro cedido e
  legitimidade a preço fixo, cada uma pesada por quem a sente.
- **Sem sindicato livre (GP6).** O efeito `repression` das leis sobe os dois limites em até 200 e a
  adesão em até 30 %: a greve é mais rara e mais dura.
- **Intervalo.** Depois de uma greve, dois anos sem outra. Em guerra só vale a greve contra ela: a de
  paz em curso acaba e a tensão para de se mover.

Guardado em `GameWorld::strikes` (save 111), com a lista das greves encerradas e a produção perdida.

### Crise fiscal

A lei de tributação limita o que o Estado arrecada. Duas pontas, cada uma com causa visível:

- **O gasto se ajusta à receita possível.** Com o caixa abaixo de 8 semanas de receita, a folha e a
  parte do Estado em escolas e hospitais caem um quarto por semana de receita que falta, até 10 %
  (`econ::public::pay_share`, `state.pt-BR.md`). As compras e as obras já caíam; a folha, que era
  obrigação, foi o que deixou 18 países com caixa negativo em 2025 na primeira versão.
- **A crise vira pressão política.** O indicador `fiscal_stress` (1 menos `austerity`: caixa que
  não se financia e juros que comem a receita) alimenta o movimento `fiscal_reform` (servidores,
  soldados, escriturários e parte dos trabalhadores, quer imposto de renda por degraus) e aumenta o
  peso da arrecadação na postura.
- **Paliativo: piso da folha em 10 %** (`econ::public::PAY_FLOOR`). Um Estado cuja folha (servidores
  e soldados) custa mais do que qualquer imposto que a lei deixa cobrar, como a China de 1925
  (folha perto de 30 % do PIB, receita abaixo de 7 %), só fecha o caixa pagando um décimo. Na
  história, o partido único vivia do lucro das próprias empresas e da compra forçada da safra. A
  empresa estatal já paga o Tesouro (`state_ownership`), mas nada ainda faz um regime
  revolucionário estatizar. **Condição de saída:** quando a agenda de regime (fase 7) levar a
  China à economia planificada, o piso volta a 1/4 e a China tem que fechar pelas estatais.

### Quando a lei muda sem jogador

Em 1º de janeiro, para cada país sem jogador e cada grupo de leis que não mudou nos últimos 5 anos:

- **Por movimento:** um movimento empurra o **próximo degrau** do grupo na direção da sua meta
  (reforma por degraus: seguro-saúde antes do serviço nacional de saúde); forma de governo cai de
  uma vez. Força do empurrão = mobilização × (1 − repressão). Muda se a mobilização passa de 4 %
  e `4 × empurrão + apoio dos grupos ≥ 300 × legitimidade`.
- **Apoio dos grupos** = soma, sobre os grupos de interesse, de peso × postura (postura de 500 ou
  mais conta inteira, a favor ou contra).
- **Por grupos, sem movimento:** só nos 5 anos depois de uma troca de forma de governo (o regime
  novo reescreve leis), um degrau por vez, com apoio de 70 % do peso.
- Constantes em `polity/system.rs` (`MIN_MOBILIZED`, `PUSH_WEIGHT`, `THRESHOLD`,
  `GROUPS_THRESHOLD`, `COOLDOWN_YEARS`, `REGIME_YEARS`), calibradas pelo placar abaixo.
- Nenhum evento datado nem pressão histórica: as 132 mudanças de `laws.ron` só medem.
- **Portas abertas para a fase 7.** `MovementState::leader` e `PoliticsState::leaders` (por grupo
  de interesse) guardam o personagem que lidera, e `pressure::leader_push` (termo `Leader` de `Pressure`) é o ponto onde o empurrão
  dele se soma à margem de uma causa que já vale (hoje zero; nunca cria causa). O `revisionism` é o
  movimento que a pressão histórica e o casus belli vão alimentar quando houver fronteira e guerra.

### Programa de governo (chave `government_programmes`, desligada)

Regra em `crates/bf-sim/src/programmes.rs`, listas em `data/politics/programmes.ron`. Das 54 mudanças
de lei datadas até 1933 em `laws.ron`, 35 vão num sentido em que nenhum movimento empurra: a censura
pode afrouxar e nunca apertar. Quem as fez foi o governo, e a regra dá um programa a ele.

- **O que é.** Uma lista de leis em ordem. Em 1º de janeiro, o país sem jogador aprova a primeira que
  ainda falta, direto, sem degraus. O registro guarda `Enactor::Programme`, e a tela de Leis mostra
  "pelo programa do governo".
- **De onde vem.** Do chefe de governo (pede `characters`), de uma forma de governo adotada na campanha
  há até 5 anos (`REGIME_YEARS`) ou do estado medido do país. Nunca de uma data. Vale o primeiro
  programa do arquivo que se aplica. O primeiro ano da campanha não conta: no dia em que ela começa
  ninguém tomou posse nem foi contratado.

| Programa | Quem o recebe | Leis, em ordem | Ritmo |
|---|---|---|---|
| `revolutionary` | partido único com economia já estatal | planificação, coletivização, passaporte interno, Estado policial | 1 a cada 2 anos |
| `nationalist` | Mussolini, ou regime que cai para partido único ou ditadura militar | sindicatos do Estado, censura prévia, polícia política, fim das eleições livres | 1 por ano |
| `nation_building` | Chiang ou forma de governo nova, em país com capitulações | tarifa de proteção, leis de fábrica, fim das capitulações | 1 por ano |
| `crisis_reform` | governo eleito com desemprego de 15 % ou mais na metrópole, sem contar o camponês que vive da própria terra | mercado regulado, negociação coletiva, seguro social, código do trabalho | 1 por ano |
| `opening` | regime que passa a república ou monarquia parlamentar | voto universal, imprensa livre, liberdades civis, emigração livre | 1 por ano |

- **Não volta atrás.** Cada lei diz quais leis substitui (`from`). Com outra em vigor, o passo é pulado.
  Também é pulado o grupo que mudou há menos de 5 anos.
- **Consolidação.** Planificação, coletivização, capital fechado e autarquia mudam o sistema econômico
  e esperam: o chefe com 5 anos completos no cargo **e** a legitimidade acima do piso do arquivo (500 por mil, a linha em que o movimento de mudança de regime ganha causa). Sem chefe
  com nome, contam os anos da forma de governo adotada na campanha. Enquanto uma delas espera, as
  seguintes da lista esperam também.
- **Regime trazido pela rua (chave `street_regime_at_once`, desligada).** Quando um movimento derruba
  a forma de governo, o regime novo aprova de uma vez, no janeiro seguinte, todas as leis do programa
  dele que já pode aprovar, uma por assunto. As que esperam a consolidação continuam esperando, e o que sobra segue no
  ritmo da tabela. Regime que veio de guerra, dos grupos ou de decisão do jogador não corre. Sem a
  chave, a Alemanha que muda de regime em 1933 só acaba com as eleições em 1937, e a agenda contra
  Versalhes, que pede essa lei, espera junto.
- **Valores de desenho:** a ordem das listas, o ritmo, a consolidação e quem recebe cada programa. Os
  atos vêm de `laws.ron`, citados no campo `source`.

### Quem governa (chave `who_governs`, desligada)

Regra em `crates/bf-sim/src/governing.rs`. Cada país guarda os grupos de interesse em que o governo se
apoia, o dia da posse e as leis em vigor naquele dia (`GameWorld::governing`).

- **De onde vem a lista.** Em vinte países, de `data/scenario/1925/governing.ron`,
  com a página lida em cada linha. A fonte dá o fato; ler partido como grupo de interesse é
  interpretação, e toda linha ainda espera confirmação em documento antes de a chave entrar num perfil. As de Polônia
  e Turquia são as mais fracas: as páginas não dizem quem apoiava o gabinete. Japão, Argentina, Bélgica,
  Suíça, Iugoslávia e Egito tiveram a página lida e ficam sem linha, porque ela não diz a base.
- **Nos outros, uma aproximação.** `data/politics/governing.ron` dá a lista pela forma de governo e pelo
  voto. Contra doze governos de 1925, com o critério escrito antes, a tabela **reprovou**: 8 certos onde
  se pediam 9, e proprietários em 79 dos 83 países. Consertado esse erro de desenho, os empresários são o
  grupo mais comum (51 de 83) e ela acerta 7 dos 12. Os cinco que ela erra (Itália, Alemanha, Polônia,
  Turquia e México) têm linha própria.
- **Quando muda.** Só quando muda a forma de governo, quando um país nasce (ele copia a forma do antigo
  dono, não o governo) ou quando o gabinete cai numa guerra. No último caso, onde há voto, os dois lados
  trocam de lugar; onde não há, nada muda. Na monarquia constitucional, funcionalismo e militares ficam.
  Lei comum não mexe na lista.
- **Satisfação.** O que as leis mudadas desde a posse deram a cada grupo, na unidade das posturas, de
  -1000 a 1000. É zero na posse: mede a mudança, não o nível.
- **O que faz.** Na escolha de leis de janeiro do país sem jogador, o grupo fora do governo e o do
  governo com satisfação abaixo de -300 pesam metade; a soma dos pesos é a mesma. A legitimidade não lê
  nada disso: ela já conta quem está na rua.
- **Valores de desenho:** a tabela inteira, o peso de metade e o limite de -300.
- **Limites.** Não há eleição nem golpe: uma ditadura estável não muda de base.

### Decreto (chave `rule_by_decree`, desligada)

Regra em `crates/bf-sim/src/decrees.rs`, valores em `data/politics/decrees.ron`. Precisa de
`law_takes_time`. O jogador põe uma lei em vigor no dia seguinte, sem votação (`DecreeLaw`), um decreto
por vez (`GameWorld::decrees`). Os países sem jogador não decretam.

- **Quando abre:** com uma emergência de peso 500 ou mais ligada ao assunto (a tabela é a do prazo das
  leis; a crise econômica abre só bancos e impostos), mesmo sem maioria; ou com a lei `emergency_powers`
  em vigor, para qualquer assunto. Nunca para a forma de governo nem para lei sem a tecnologia.
- **Preço em legitimidade:** força dos grupos fora do governo e contrários à lei × 0,3, vezes 1 com a
  legitimidade cheia a 2 com ela em zero. Onde não há voto, pagam os contrários que governam. A perda
  dura enquanto o decreto dura.
- **Movimentos** por outra lei do mesmo assunto crescem 50 % mais rápido enquanto isso.
- **Confirmação, só onde há voto:** no segundo dia 1 depois do decreto, ele cai se a força de fora e
  contrária passa da força do governo que não é contrária. Fora do governo e indiferente, abstém-se.
- **Fim, aos 12 meses:** a votação do prazo das leis. O decreto vira lei comum, sem mais custo, se voltar
  à lei anterior não teria maioria.
- **Derrubado:** volta a lei anterior, o assunto descansa dois anos (para decreto e para proposta), e o
  preço é cobrado de novo; os dois se apagam em 12 meses.
- **Lei trocada por outro caminho** encerra o decreto sem cobrança. Vale também quando uma proposta do
  assunto passa no dia 1 em que o decreto cairia: fica a lei votada.
- **Na pasta Governo** o decreto tem parcela própria na legitimidade, desde o dia em que é tomado.
- **Fora desta versão:** o efeito nas greves.
- **Valores de desenho:** todos os números.
- **Save 125.** Os anteriores abrem sem decreto nenhum.

### Lei que entra aos poucos (chave `laws_take_hold`, ligada no `play`, desligada no `rd1`)

Regra em `crates/bf-sim/src/rollout.rs`, prazos em `data/politics/rollout.ron`. Vale para todos os
países e não depende de `law_takes_time`; juntas, o prazo da aprovação e o da execução se somam.

- **Três assuntos:** terra (parte do proprietário no lucro da terra), propriedade da indústria (parte do
  Estado e o que dela vai ao Tesouro) e serviço público (parte do imposto que chega ao Tesouro). O resto
  dessas leis, como a liberdade de sair da terra e o capital estrangeiro, vale no dia.
- **Estoque:** o país guarda quanto dele vive sob cada lei (`GameWorld::rollouts`, só enquanto há
  mudança em curso). No dia 1 de cada mês a lei em vigor recebe uma fatia das outras, e a economia lê a
  média ponderada. O que vai ao Tesouro é ponderado pela parte do Estado em cada lei.
- **Prazo para o país inteiro, em meses, entrar e desfazer:** terra 84 e 120; coletivização 48 e 12;
  indústria 24 e 36. Dentro do assunto, ir para uma lei posterior no catálogo é entrar nela; voltar para
  uma anterior é desfazer a de agora. Os prazos de desfazer são valores de desenho.
- **Serviço público, pelas vagas:** quem está fica como entrou. Todo mês vaga 1 cargo em 160, e a vaga é
  preenchida pela lei em vigor; o cargo novo entra na proporção que o serviço já tem. De zero, isso dá
  78 % em 20 anos e 95 % em 40. A volta é a mesma curva. A curva sozinha não termina: quando faltam 28
  por mil, eles vão em passo constante, o do último mês da curva, e tudo se completa em 61 anos. A taxa é decisão do dono (29/12/2026: o servidor dedica por volta de
  30 anos), não leitura da história: nos cargos federais dos Estados Unidos o concurso andou mais devagar
  (57 % em 1905 e 80 % em 1921, contra 82 % e 95 % nesta taxa). A regra das vagas foi escolhida depois de
  ver essa série, que por isso não a prova.
- **Freios, multiplicados:** servidores que o Estado tem sobre os que a regra pede, a parte dos salários
  que o Tesouro paga, e metade do ritmo enquanto os grupos de interesse apoiarem a volta à lei que está
  sendo desfeita.
- **Lei revogada ou trocada no meio:** o que mudou fica e segue dali, sem salto. Com 20 % feitos, só há
  20 % a desfazer.
- **O que se guarda para a tela:** o dia em que a lei em vigor entrou, as partes naquele dia e a curva,
  um ponto por trimestre e um a cada troca de lei, até 244 (61 anos). A lei nova continua a mesma curva.
- **Leitura para a tela** (`RolloutSetup::read`, não guarda nada): as partes de hoje, cada efeito hoje e
  no fim, a previsão mês a mês com os freios de hoje (até 100 anos à frente), quando chega à metade e ao
  fim, e quando chegaria sem cada um dos freios. Serve também para uma lei ainda não proposta.
- **País que nasce** copia o ponto em que estava o antigo dono, e a curva dele começa nesse dia. As leis de 1925 começam inteiras, mesmo
  onde a reforma estava em curso (México, Romênia).
- **Limites.** O estoque é por país: na história ele andou por região (em janeiro de 1931, 60 % dos
  domicílios coletivizados no Cáucaso Norte e 8 % em Moscou), e guardar por região custaria mais. Grupos
  e movimentos reagem à lei, não ao estoque. Não há despesa de indenização, e a coerção não acelera nada.
- **Os prazos** saíram de casos históricos, que por isso não os provam, ou são valores de desenho; o
  arquivo diz qual é qual.
- **Medida no `play`** (25 anos, 1925–1950, com e sem a chave, cinco pares com empurrões diferentes): o
  PIB do mundo fica dentro da distância que separa as próprias rodadas sem a chave. Entre os 25 maiores
  territórios, dois resultados aparecem nos cinco pares e além dessa distância: a União Soviética em 1928
  (−0,3 %) e a Alemanha em 1945 (−5,1 %). Na União Soviética a receita perde cerca de 2 pontos do PIB em
  1928 e volta em 1930: a economia planificada entra em 1º de janeiro de 1928, e a parte do Estado na
  indústria, com o lucro que ela dá ao Tesouro, leva 24 meses para subir. Essa causa foi lida no código,
  não isolada numa rodada. Na Alemanha, causa não encontrada: ela não muda nenhuma das três leis nas dez
  rodadas. Um país-ano em 25 × 25 é o que o acaso já dá, mas os pares caem em momentos diferentes (desde
  1940, em 1945–46, ou quase nada), e isso não prova que seja acaso.
- **Save 127.** Os anteriores abrem com toda lei valendo por inteiro. O mesmo vale para a campanha
  jogada sem a chave e aberta com ela: nada recomeça, e só a lei mudada dali em diante entra aos poucos.

### Prazo e votação das leis (chave `law_takes_time`, desligada)

Regra em `crates/bf-sim/src/bills.rs`, valores em `data/politics/bills.ron`. Precisa de `who_governs`. A
lei que o jogador pede (`SetLaw`) vira uma proposta, uma por país (`GameWorld::bills`), e só entra em
vigor depois de votada.

- **Fica de fora, imediato como antes:** a forma de governo, o país sem governo registrado e tudo o que
  os países sem jogador decidem (movimentos, grupos, programa, mobilização). A IA não muda.
- **Andamento.** No dia 1 de cada mês a proposta avança 1 ÷ prazo, com o prazo refeito naquele dia:
  prazo de partida × legitimidade × divisão do governo ÷ emergência.

| Fator | Valor |
|---|---|
| Prazo de partida | 9 meses em parlamento, presidência e cidade livre; 8 na monarquia constitucional; 4 nas demais formas |
| Legitimidade | de ×1,25 em zero a ×0,8 na máxima |
| Divisão, onde há voto | de ×0,5 com o governo inteiro de um lado a ×2 com ele partido ao meio |
| Vontade de quem governa, onde não há voto | ×0,125 toda a favor, ×1 indiferente, ×6 toda contra |
| Emergência ligada ao assunto | divide por até 30: guerra e corrida aos bancos inteiras; crise econômica e regime novo (menos de um ano) pela metade |

- **Leis pesadas.** Em economia planificada, coletivização, capital fechado e autarquia, o que passa de
  ×1 na divisão ou na vontade de quem governa cresce em metade.
- **Emergência só apressa lei com apoio.** A guerra liga ao serviço militar, à polícia, à imprensa, à
  propriedade e ao comércio; a corrida, a bancos, impostos, propriedade e seguro social; a crise, a
  bancos e impostos; o regime novo, a tudo.
- **Votação.** Apoio = posição dos grupos pesada pela força, com quem está fora do governo na metade
  (onde não há voto, só quem governa conta), mais 4 vezes as pessoas na rua pela lei, por mil. Com zero ou mais a lei
  entra. Com menos ela cai, e o assunto descansa dois anos. Três meses seguidos abaixo de -300 derrubam
  a proposta antes da votação.
- **Retirar** (`WithdrawBill`) perde o andamento e não deixa descanso.
- **Tela:** a pasta de Leis mostra a votação prevista, o resultado se fosse hoje, cada fator e o
  andamento. As Agendas mostram a proposta em curso e, por três meses, a que caiu.
- **Valores de desenho:** todos os números. O prazo de partida mira os 5 a 9 meses que um projeto do
  governo leva em parlamentos do pós-guerra; que a autocracia seja mais rápida é escolha do dono, não
  medida.
- **Limites.** O jogador pode pular degraus do grupo, como antes.
- **Save 123.** Os anteriores abrem sem proposta nenhuma.

### Votos, coalizão e negociação (chave `laws_need_votes`, ligada no perfil `play`, desligada no `rd1`)

`crates/bf-sim/src/house.rs`, `data/politics/house.ron`, testes em `tests/laws_need_votes.rs`. Precisa de
`who_governs` e `law_takes_time`. Vale só para o país de quem joga, e só onde há voto: sem jogador, ou num
país em que ninguém vota, nada muda, e um teste compara o mundo inteiro com a chave ligada e desligada.
Todo número é valor de desenho.

- **A bancada:** um grupo não vota inteiro. Do grupo que governa, 90 % do peso senta com o governo; do que
  está fora, 20 %. A parte que senta com o governo vota com a média entre a vontade do grupo e a do
  governo; a outra vota como o grupo quer.
- **O voto:** a favor com vontade de +20 ou mais, contra com −20 ou menos, abstenção no meio. No governo,
  quem não tem posição acompanha o governo, na proporção da legitimidade, salvo se estiver descontente
  (`governing.ron`) ou com uma promessa quebrada. Manifestantes que pedem a lei somam até 10 pontos.
- **O que a lei precisa:** metade dos votos dados e 10 % da casa. Mudança profunda (a lista das pesadas do
  prazo, ou dois passos ou mais dentro do assunto): 67 % dos votos dados e 33 % da casa. Com emergência
  ligada ao assunto, metade dos votos dados basta. A proposta que tem menos da metade do que precisa cai
  antes da votação, pela conta de meses sem saída do prazo das leis.
- **Quem entra no governo:** no primeiro dia da campanha, um governo com menos de metade da casa já tem até
  dois parceiros, os mais afins (a semelhança entre o que os dois querem das leis abertas, de 0,3 para
  cima) com 3 % da casa ou mais. Governo formado depois começa só: o jogador chama parceiros ou governa em
  minoria. País com fonte para as cadeiras de 1925 (`data/scenario/1925/house.ron`) começa com a parte da
  casa que a fonte dá e sem parceiro, porque governava só; a conta muda quando um parceiro entra.
- **A promessa** (`NegotiateLaw`): compra 30 pontos da vontade de um grupo para a proposta em curso. São
  até duas por proposta e quatro ao mesmo tempo no país. Não há acordo com quem é contra por princípio
  (−60 ou menos). O governo pode oferecer:
  - **obras:** o peso de uma categoria sobe um passo e não desce por dois anos;
  - **imposto:** a alíquota de uma classe não sobe por dois anos (só com a alíquota fixada pelo jogador);
  - **lei:** propor em até 12 meses a lei que o grupo mais quer, e não a retirar;
  - **lugar no governo.**
- **Quando vale:** a oferta passa a obrigar no dia em que a proposta passa. Se ela cai ou é retirada, a
  oferta some sem custo.
- **O parceiro** (`SetPartner`) entra ao preço de uma promessa de obras, imposto ou lei. Tirado do governo
  com a promessa aberta, conta como promessa quebrada.
- **Promessa quebrada:** 5 pontos de legitimidade, que voltam aos poucos em cinco anos; nesse tempo o
  grupo fica fora do governo e não negocia. Governo novo não responde pela palavra do anterior.
- **Com o regime trazido pela rua (`street_regime_at_once`):** as duas regras não se cruzam. O programa de
  governo é só do país sem jogador, e a casa é só do país de quem joga. O regime novo de um país sem
  jogador aprova o programa sem votação, seja ditadura ou abertura democrática. O país de quem joga não
  recebe programa: cada lei é do jogador, e a casa vota enquanto a lei de voto em vigor der voto a alguém,
  mesmo que a rua tenha trazido uma ditadura. O governo novo começa sem parceiros e sem as promessas do
  anterior.
  **Em aberto:** ditadura ou partido único trazido pela rua no país do jogador ainda depende da casa até
  acabar com as eleições. Hoje nenhuma regra derruba o regime do jogador. Quem a escrever resolve isso no
  mesmo PR: a casa deixa de votar enquanto a forma de governo for uma dessas duas.
- **O que fica de fora:** igreja, militares e funcionalismo não têm obra a pedir; os países sem jogador
  seguem a regra de apoio; não há saída do parceiro por vontade própria, obstrução nem voto de confiança;
  onde ninguém vota, vale o prazo das leis sem mudança.
- **Medida dentro do jogo, com as ofertas que ele de fato permite:** das leis comuns que um governo
  legítimo e unido quer, 85,1 % passam em 1927 e 1947 e 86,3 % em 1928 e 1938, para um limite de 85 %.
- **Risco conhecido:** a folga é pequena, e nos 12 países acompanhados de perto a parte é menor: 79,3 % e
  81,7 %. Neles o jogador vai ver mais lei boa cair do que na média. Mudança em `house.ron` ou nas ofertas
  pede a medida de novo.
- **Tela:** a lei mostra a favor, abstenção e contra, o que falta e os grupos a convencer; a pasta Governo
  mostra a parte da casa, os parceiros, o preço de cada candidato e as promessas em aberto.

### Lei presa a pesquisa (chave `law_needs_tech`, desligada)

Uma lei pode pedir uma técnica num estágio (`requires` em `data/politics/laws.ron`). Vale a pesquisa do
próprio país, não a do mundo. A conta é uma só, `Politics::law_open`.

| Lei | Pede | Por quê |
|---|---|---|
| `public_broadcaster`, `state_broadcasting` | `radio`, protótipo | sem rádio funcionando não há emissora. Os atos datados de `laws.ron` são de 1925 a 1936; a Finlândia (1926) e a Noruega (1933) partem do protótipo em 1925 |
| `universal_secondary` | `mass_schooling`, industrial | o secundário para todos precisa de um primário que já forme alunos e professores em massa. Escolha de desenho: há um só ato datado, o britânico de 1945 |

- **A trava é só na entrada.** Quem já tem a lei fica com ela: em 1925, 28 países têm rádio público ou
  do Estado sem a técnica. Quem sai só volta quando a tiver, e a tela avisa antes.
- **Jogador:** o pedido não vale, e a tela de Leis diz o que falta, com link para a Pesquisa.
- **Movimento:** se o próximo degrau está travado, a causa conta como não atendida. O movimento não
  cresce e não tira legitimidade por algo que ninguém pode dar.
- **Grupos de interesse:** o degrau travado não entra na escolha, e o seguinte não toma o lugar dele.
- **Programa de governo:** a lei travada é pulada e volta a ser vista no outro janeiro.
- **Save:** nada novo.

### Placar contra a história

`bf-bench --game` grava em `politics.events`, para cada mudança datada de `laws.ron`, uma pergunta
fechada: `id` (`law:<TAG>:<lei>`), `question`, `reference`, `window` (± 5 anos), `happened`,
`simulated`, `delay` (anos) e `verdict` (`on_time`, `early`, `late`, `never`). O placar histórico
(`tools/history/`) pode ler essa lista. `politics.extra` lista as mudanças simuladas fora da
referência e `politics.changes`, todas as mudanças.

Rodada de 100 anos sem jogador (seed 1, 2 threads, sobre a `main` em 971bdf1), data simulada contra a de referência:

| | Mudanças |
|---|---|
| no prazo (± 5 anos) | 4 |
| adiantadas | 7 |
| atrasadas | 28 |
| nunca acontecem | 93 |
| fora da referência | 589 |

Os 12 maiores (referência → simulado; – = nunca):

| País | Mudanças de referência | Outras mudanças simuladas |
|---|---|---|
| CHN | protective_tariffs 1929 → –; factory_acts 1929 → –; open_capital 1943 → –; land_reform 1950 → 1991; planned_economy 1953 → –; internal_passports 1958 → – | one_party_state 1975; compulsory_primary 1977; restricted_suffrage 1985; freehold_farming 1986; male_suffrage 1990; universal_suffrage 1995 |
| RAJ | collective_bargaining 1926 → – | compulsory_primary 1953; workers_insurance 1967; health_insurance 1970; social_security 1972; national_health_service 1975; regulated_market 1976; one_party_state 1979; male_suffrage 1984; universal_suffrage 1989; mixed_economy 1990; freehold_farming 2000 |
| SOV | planned_economy 1928 → –; collective_farming 1930 → –; internal_passports 1932 → –; police_state 1934 → – | restricted_suffrage 1947; male_suffrage 1952; universal_suffrage 1957 |
| USA | regulated_market 1933 → 1970; collective_bargaining 1935 → 1951; social_security 1935 → 1964; labour_code 1938 → –; selective_service 1940 → –; equal_citizenship 1964 → –; health_insurance 1965 → –; volunteer_army 1973 → – | workers_insurance 1959; mixed_economy 1975 |
| GBR | universal_suffrage 1928 → 1956; protective_tariffs 1932 → –; selective_service 1939 → –; universal_secondary 1945 → –; mixed_economy 1947 → –; national_health_service 1948 → –; social_security 1948 → – | separation 1964; free_labour 1967 |
| FRA | health_insurance 1930 → 1951; universal_suffrage 1944 → 1956; social_security 1945 → 2009; mixed_economy 1945 → –; free_labour 1946 → 1943 | labour_taxation 1938; national_health_service 1956 |
| GER | social_security 1927 → 1970; political_police 1933 → –; state_unions 1933 → –; no_free_elections 1933 → –; universal_service 1935 → –; legal_exclusion 1935 → – | mixed_economy 1966 |
| JAP | political_police 1925 → –; male_suffrage 1925 → 1930; health_insurance 1927 → 1935; forced_labour 1939 → –; universal_suffrage 1945 → 1935; collective_bargaining 1945 → 1956; land_reform 1946 → –; labour_code 1947 → –; separation 1947 → 1992 | public_hospitals 1930; national_health_service 1940; workers_insurance 1973; social_security 1978; free_labour 1984; mixed_economy 2003; one_party_state 2007; free_press 2016 |
| ITA | state_unions 1925 → –; prior_censorship 1926 → –; political_police 1926 → –; no_free_elections 1928 → –; legal_exclusion 1938 → –; universal_suffrage 1945 → 1966; national_health_service 1978 → 1942 | health_insurance 1937; labour_taxation 1942; free_labour 1947; social_security 1984; mixed_economy 1985; one_party_state 1988; free_press 1999 |
| BRA | state_unions 1931 → –; no_free_elections 1937 → –; labour_code 1943 → –; universal_suffrage 1985 → 1959 | compulsory_primary 1945; public_hospitals 1946; proportional_income_tax 1947; health_insurance 1951; progressive_income_tax 1952; male_suffrage 1954; national_health_service 1956; press_licensing 1961; free_press 1966; one_party_state 1975; mixed_service 1995; workers_insurance 1996; social_security 2001; collective_bargaining 2003; regulated_market 2019; mixed_economy 2024; freehold_farming 2024 |
| ESP | press_licensing 1931 → 1940; universal_suffrage 1931 → 1942; anticlerical_state 1931 → –; land_reform 1932 → –; state_unions 1938 → –; prior_censorship 1938 → –; press_licensing 1966 → 1940 | restricted_suffrage 1932; male_suffrage 1937; health_insurance 1940; labour_taxation 1943; national_health_service 1945; free_press 1945; free_labour 1948; mixed_service 1963; merit_service 1988; one_party_state 2000; social_security 2019 |
| MEX | mixed_economy 1938 → 2020; workers_insurance 1943 → 1995; universal_suffrage 1953 → 1977 | health_insurance 1940; national_health_service 1945; separation 1954; mixed_service 1968; merit_service 1973; social_security 2000; progressive_income_tax 2004 |

**Ruído ou plausível?** Das 627 mudanças, nenhuma volta à lei anterior; cada país troca de regime
no máximo uma vez (27 trocas no todo); os que mais mudam (Transjordânia e Brasil) fazem 18 mudanças
em 100 anos. O que está fora da referência são, quase todos, os degraus intermediários
(`health_insurance`, `public_hospitals`, `workers_insurance`, `male_suffrage`) e países pequenos
que a referência não cobre. O descanso de 5 anos basta.

**Imigração:** nenhum país muda a lei de imigração em 100 anos. O único movimento do grupo
(`nativism`) quer fechar e mede `immigrant_share`, que ainda não existe; nenhum quer abrir. Os
Estados Unidos ficam nas cotas de 1924 até 2025 (a referência, Hart-Celler, é de 1965). Falta um
movimento de abertura com causa medida (falta de mão de obra, ou a comunidade imigrante, quando as
comunidades estiverem nos pops).

Por que tão pouco no prazo, e qual peça falta:

- **Nenhum movimento pede** 43 das 97 que nunca acontecem: o pacote autoritário (`no_free_elections`
  13, `state_unions` 5, `prior_censorship` 5, `political_police` 4, `police_state`) e
  `public_broadcaster` 8. Só saem quando um regime novo reescreve as leis, e `regime_change` precisa
  de desemprego de 15 % com legitimidade baixa: sem a Depressão (ciclo de confiança, fase 7) isso
  não acontece nos anos 1930, e sim nos anos 1970 a 2010, nos países errados.
- **Guerra e ocupação** (fase 5): serviço militar de 1935 a 1940, trabalho forçado de 1939 e as
  reformas japonesas, alemãs e italianas de 1945 a 1947 (reforma agrária, sindicatos, separação).
- **Comunidades nos pops**: `legal_exclusion` 5 e `equal_citizenship` 3 têm movimento, mas ele é de
  comunidade e fica parado.
- **Agenda do regime revolucionário** (fase 7): plano quinquenal, coletivização, propiska e hukou
  (SOV, CHN) não nascem de causa medida em quem vive sob a lei.
- **Desemprego de massa** para o New Deal e o Estado de bem-estar de 1935 a 1948 (USA, GBR):
  `social_protection` mede desemprego de 8 % e a economia simulada não o produz nesses anos.
- **Atrasos**: o sufrágio cresce pela margem pequena da alfabetização acima de 50 % e chega 10 a 30
  anos tarde na Europa ocidental; adiantado onde o voto foi barrado por causa que o modelo não vê
  (alfabetização exigida no Brasil até 1985, raça na África do Sul).

## Mídia (fase 3)

**O que já existia:** as leis de imprensa (`free_press`, `press_licensing`, `prior_censorship`,
`state_press_monopoly`) e de radiodifusão (`private_broadcasting`, `public_broadcaster`,
`state_broadcasting`), com os efeitos `censorship` e `state_media`; só o apoio à guerra lê a
censura (decisão A2 do dono). O indicador `media_reach` estava declarado e não medido, e nenhum
movimento o lê.

**Fatia 1: o alcance medido (chave `media`, desligada; `media.rs`, `data/politics/media.ron`).**
Decisão MD1 (o orquestrador, pela regra do dono de calibrar sem forçar a história): alcance
**medido** do consumo e da alfabetização, liberado por tecnologia; nunca uma série fixa por país.
- **Jornais** seguem os alfabetizados: exemplares por alfabetizado sobem com a renda por pessoa até
  um teto, e o estoque fecha um décimo da distância por ano (o primeiro ano começa no alvo: a
  imprensa de 1925 já existia).
- **Aparelhos e usuários** são comprados com os eletrônicos das famílias (`consumer_electronics`):
  um décimo do que compram é aparelho de mídia, repartido entre os meios que as tecnologias liberam
  (rádio, depois televisão, depois a web), dividido pelo preço de um aparelho e somado ao estoque,
  que se desgasta pela vida do aparelho. Gradual, como na vida real: o estoque de aparelhos por mil
  é o número intermediário que a tela mostra.
- **Alcance** (`media_reach`, por mil): a parte das pessoas que pelo menos um meio alcança (um
  exemplar é lido por 2,5 pessoas, um aparelho alcança uma casa de 3,5, um usuário é uma pessoa).
- **Valores de desenho**, marcados no dado: a parte dos eletrônicos que é aparelho (0,1), os preços
  e as vidas dos aparelhos, a repartição entre os meios, o teto e a meia renda dos jornais, as
  pessoas por unidade.
- **Nada lê o alcance ainda:** nenhum movimento tem condição sobre `media_reach`. Quais movimentos,
  o apoio à guerra e a legitimidade passam a ler (MD2 a MD6) é a fatia 2, ao dono.

**Conferência (não é meta; UNESCO e ITU, com página em `target/media/research.md` do levantamento:
Liga das Nações 1931/32 tab. 119, *Historical Statistics* dos EUA pp. 796 e 809, UNESCO *Statistics
on Radio and Television 1950–1960*, *World Communications* 1975, WDI do Banco Mundial para 1970 e
2000). Por mil habitantes, jogo / real:**

| | jornais 1950 | rádios 1930 | rádios 1950 | rádios 1970 | TVs 1970 | TVs 2000 | internet 2000 |
|---|---|---|---|---|---|---|---|
| EUA | 318 / 356 | 118 / 98 | 353 / 560 | 379 / ~1.414 | 246 / 395 | 292 / 835 | 206 / 431 |
| Reino Unido | 95 / 612 | 44 / 94 | 142 / 244 | 104 / 624 | 64 / 324 | 98 / 652–892 | 0 / 268 |
| URSS | 64 / ~174 | 0 / ~3 | 93 / 62 | 66 / 430 | 36 / 185 | 106 / 538 | 0 / 20 |
| Brasil | 39 / 30 | 0 / 0,2–5 | 99 / 48 | 86 / 208 | 15 / 64 | 55 / 343 | 0 / 29 |
| Índia | 12 / 8 | 0 / ~0,02 | 49 / 1 | 29 / 31 | 14 / 0,1 | 22 / 78 | 0 / 5 |

- A ordem de grandeza bate em 1930–1950; depois os estoques do jogo ficam baixos nos países ricos
  (rádio e TV dos EUA e do Reino Unido em 1970–2000 a um terço ou menos do real) e altos nos pobres
  cedo (rádios da Índia em 1950). A parte dos eletrônicos que vira aparelho é uma só para todos os
  anos; na vida real ela subiu com a TV a cores e o computador.
- **A internet só chega aos EUA até 2000:** a web (1995) chega ao estágio industrial só lá; é a
  difusão de técnica, a mesma anotada no computador (o Reino Unido em 1972).
- Os jornais do Reino Unido (612 por mil em 1950) ficam a um sexto: o teto por alfabetizado é um
  só para todos.
- Itens de calibração dessa chave, no roteiro de `state.pt-BR.md`.

**Fatia 2: o que a mídia faz (chave `media_effects`, que precisa de `media`; o dono decidiu MD2, MD3
e MD6 nas recomendadas em 2026-11-28).** `media::channels` separa o alcance em
**livre** (mídia que o Estado não tem e não censura), **oficial** (a do Estado, pelo efeito
`state_media`) e a **censura** que sobra depois do vazamento da internet (MD6: acesso total tira
80 % da força da censura).
- **Movimentos** (`polity::system`, MD2 e MD3): crescem até 50 % mais rápido com alcance livre
  total e até 50 % mais devagar com alcance oficial total; o que a mídia do Estado segura vai para
  o movimento de troca de regime (a pressão escondida que sai no colapso, como a A2).
- **Apoio à guerra** (`war::support`, MD2 e MD3, só com `war`): a mídia oficial soma até 100 por
  mil à meta; a livre faz o apoio mudar até 50 % mais rápido; a censura é a de depois da internet.
- **Legitimidade:** segue a mobilização dos movimentos, sem regra nova.
- **Valores de desenho** (`media.ron`, `effects`).
- **Medida (101 anos, `media` contra `media` com `media_effects`, `BF_DIAG_POLITICS`):** as
  mudanças de lei no mundo quase não mudam (437 e 437 até 2025); a legitimidade média também
  (679 e 678). Onde a mídia é do Estado o movimento de troca de regime cresce escondido: URSS 0 →
  94 (1965), 169 (1985), 407 (2025) por mil; Itália 21 e Brasil 27–29 no meio do século. O PIB
  mundial fica dentro da faixa (−0,4 a +0,7 %).

**Propaganda paga (MD4; chave `media_effects`, sem chave própria; `media::buy_propaganda`,
`MediaState::propaganda` e `paid`; save 54).** Uma linha do Orçamento com "Regra histórica" ×
"Fixado pelo governo". A regra histórica é nada além das leis: a mídia do Estado é só a que
`state_media` dá. Com todo país na regra, o mundo é idêntico mesmo com a chave ligada. Uma chave
própria só criaria uma combinação sem sentido, porque sem os canais da fatia 2 a propaganda não age
em nada.
- **Comando** `SetPropaganda { tag, per_million_gdp }`, em milionésimos do PIB ao ano, cortado ao
  teto. Com `media` ou `media_effects` desligada, o comando fica guardado e não faz nada. A IA
  fica na regra; quem decide usar é a IA, depois.
- **De onde sai o dinheiro:** da parte civil das compras do Estado, como a parte militar (D3).
  O que a semana pede é o fixado × o PIB do ano anterior ÷ 52. As encomendas civis encolhem nessa
  proporção, e o dinheiro compra serviços e papel (3 para 1), que já estão na cesta do Estado.
  O gasto total da semana é o mesmo, com ou sem propaganda (teste
  `propaganda_is_a_split_of_the_same_spending`), e a parte militar não muda. Se a parte civil
  não basta, gasta o que há.
- **O que compra:** a parte do alcance livre que vira canal oficial (espaço em jornal e rádio
  privados, cinejornal). Em `channels`, oficial += livre × comprado, e o livre perde o mesmo; a
  censura não muda. Daí em diante vale o que a fatia 2 já faz com o oficial.
- **Gradual:** `comprado` é um estoque por mercado que anda 2 % da distância por semana (cerca de
  1/12 ao mês) até o que o gasto da semana compraria em um ano, nos dois sentidos: a campanha leva
  meses e some aos poucos.
- **Valores de desenho** (`media.ron`, `propaganda`): teto de 5 ‰ do PIB ao ano; 2 ‰ do PIB ao
  ano compram todo o alcance livre; passo de 2 % por semana; cesta de serviços e papel, 3 para 1.
- **Contexto, não meta:** o Ministério de Propaganda alemão gastou 881,5 milhões de RM de março de
  1933 a março de 1943, 88,5 % cobertos pela taxa de rádio (Bundesarchiv, R 55, introdução do
  inventário, sem página; de R 55/862). Das despesas, 21,8 % foram propaganda ativa, 17,8 %
  notícias e 26,4 % teatro. Dividir isso pelo PNB alemão dá menos de 1 ‰ ao ano: **conta minha**,
  com um PNB de ordem de grandeza, não conferido aqui. Por isso o teto (5 ‰) deixa ir além do
  ministério alemão, e o custo total (2 ‰) fica acima dele.
- **Medida** (`BF_DIAG_PROPAGANDA=GER,3000,1933`, com `media` e `media_effects` ligadas; a
  Alemanha fixa 3 ‰ do PIB em 1º de janeiro de 1933). O gasto fica entre 2,75 e 3,01 ‰ do PIB:
  a parte civil basta. O estoque comprado vai de 20 ‰ do alcance livre na primeira semana a 656 ‰
  em 1934, 880 em 1935, 955 em 1936 e 1000 de 1937 em diante. A política quase não se mexe: o
  movimento de troca de regime fica em 0 a 1 até 1953 e chega a 28 em 1973; a legitimidade vai de
  1000 a 958. Na Alemanha do jogo há pouca oposição para a propaganda frear. Com todo país na
  regra, 101 anos com as duas chaves dão o hash do main (`1920c110…`).
- **Esboço da tela** (interface 2, Governo → Orçamento, abaixo de "Compras do Estado"):

  ```
  Propaganda                              ( ) Regra histórica   (•) Fixado
    Regra histórica: só a mídia do Estado que as leis dão (nada pago além disso).
    Fixado, ‰ do PIB por ano:  [ 3,0 ]   de 0 a 5
    Na semana: 1,2 mi para propaganda, tirados das compras civis (serviços e papel).
    Compra 46 % do alcance livre (sobe devagar: cerca de 1/12 ao mês).
    Nota: a parte militar não muda; o gasto total é o mesmo. Sem a regra media_effects: sem efeito.
  ```

  A tela lê `Market::propaganda_spent` (gasto da semana), `MediaState::fixed` e `paid`.

**Decisões do dono (2026-11-28, todas nas recomendadas):**
- **MD2** Onde a mídia age: movimentos, apoio à guerra e legitimidade (recomendada) | só
  movimentos e guerra.
- **MD3** Mídia estatal: freia a oposição e soma ao apoio, e a pressão escondida sai no colapso
  (recomendada, como a A2) | um estoque de credibilidade que cai com o tempo de propaganda.
- **MD4** Propaganda paga: linha do Orçamento com "Regra histórica" × "Fixado pelo governo"
  (recomendada) | só as leis.
- **MD5** Rádio estrangeiro alcançando outros países: depois (recomendada) | agora.
- **MD6** A internet reduz a eficácia da censura na proporção do acesso (recomendada) | não.

## Tensão por estado

Chave `state_tension` (desligada), `crates/bf-sim/src/tension.rs`, números em `data/politics/tension.ron`, todos de projeto. É a primeira peça das revoltas: diz onde o povo tem motivo para se levantar e por quê. **Só leitura:** nada na simulação muda por causa dela.

Todo dia 20, cada estado do território próprio de um país recebe um **alvo** de 0 a 1000, a soma das causas. Cada causa vai de nada a seu peso, em linha reta, entre dois pontos.

| Causa | Medida | De | Até | Peso |
|---|---|---:|---:|---:|
| Fome | necessidades básicas atendidas no estado | 650 ‰ | 250 ‰ | 200 |
| Terra | parte da renda da terra que vai ao dono, inteira onde metade do povo vive da terra | 200 ‰ | 600 ‰ | 200 |
| Discriminação | dureza das leis dirigidas × parte do povo do estado que elas atingem | 0 | 700 ‰ | 200 |
| Governo | legitimidade | 500 ‰ | 0 | 150 |
| Impostos | receita de um ano sobre o PIB | 150 ‰ | 400 ‰ | 100 |
| Guerra | a maior de três: apoio à guerra em curso (de 300 a 100), parte do estado sob o inimigo, memória de ocupação | | | 100 |
| Homens em armas | soldados sobre o povo do país | 20 ‰ | 100 ‰ | 50 |
| Vizinhos | tensão do pior vizinho; estado em revolta aberta conta 1000 | 500 | 1000 | 100 |

A tensão anda 5 % da distância por mês quando sobe e 3 % quando desce: metade do caminho em cerca de 14 e de 23 meses. O estado medido pela primeira vez começa no alvo; o que muda de mãos guarda o que tinha.

**Degraus.** Agitação a partir de 300, levante de 500, insurgência de 650. Nesta fatia são só nomes para a tela.

**Controle.** Causa e oportunidade ficam separadas. O controle é a tropa presente sobre a que seguraria o estado naquela tensão: de 2 a 20 soldados por mil pessoas, a conta da terra ocupada (`war.ron`, `garrison_calm` e `garrison_hostile`).

**Colônias** não têm segunda conta. A mobilização do movimento pela independência aparece na mesma escala: 500 na marca em que ele exige resposta, 1000 na marca em que rompe.

**Para a tela,** `tension::reading(setup, mundo, país)` devolve por estado o valor, o alvo, o degrau, as causas da mais pesada para a mais leve, a tropa presente e a necessária. Funciona no dia 1, antes do primeiro cálculo. `tension::after` diz onde a tensão estará em tantos meses com as mesmas causas.

O que ainda não entra: a memória da repressão (vem com a repressão local) e a ajuda de fora.

## O que fica para ligar na simulação

1. ~~Estado salvo, `SetLaw`, efeitos ligados, movimentos, peso e mudança de lei sem jogador.~~
   Feito (acima).
2. Custo do gasto na postura (lei de bem-estar vista também pelo imposto que pede).
3. Movimento que devolve a democracia (hoje `regime_change` só vai para o partido único) e a
   reescrita de leis pelo regime novo (voto, imprensa, polícia), que hoje só sai pelo caminho dos
   grupos.
4. Indicadores que faltam: inflação, desigualdade, alcance da mídia, imigrantes, território
   perdido (pede as fronteiras de 1914, fase 4).
5. Agenda de regime (fase 7): o regime revolucionário que estatiza (China 1953, URSS 1928), que a
   chave `government_programmes` começa a cobrir, e a compra forçada da safra; sem ela, a China fica no "nunca" do placar e no paliativo da folha.
6. Movimento de abertura da imigração já está no catálogo (`immigration_reform`); o `nativism`
   espera `immigrant_share`, que a demografia (#54) vai dar
   (`world.demography.immigrant_share(&world.econ, country)`), ligado em um ponto só
   (`polity::measure::immigrant_share`).
7. Tarifa sobre comércio (fase 4): o imposto sobre consumo faz as vezes dela por enquanto.
8. Os sistemas que os efeitos planejados esperam: sindicato e salário mínimo, previdência,
   investimento estatal,
   comunidades (discriminação, segregação, assimilação), mídia, colônias, e depois tarifas e
   fronteiras (fase 4) e exército (fase 5).
9. Radicalização: movimento forte e sem resposta vira greve, motim e insurgência (fases 3 e 5).
