# Tratados e acordos

Estado: **desenho** (fase 4, etapa 1). Nada aqui roda no tick. O contrato atual de 1925
(`diplomacy.rs`, `data/scenario/1925/diplomacy.ron`, `diplomacy.pt-BR.md`) descreve tratados
como fatos datados com um tipo; este documento troca o tipo por **cláusulas** e diz o que cada
cláusula faz no mundo. As decisões abertas estão na seção 15, à espera do dono.

Princípios, os de sempre (`architecture.pt-BR.md`): **causa visível, pouco sorteio, mesmas
regras para a IA e para o jogador, determinismo.** Nenhum acordo entra por data: as datas reais
são referência para o placar.

Referência de qualidade, não de conteúdo: a negociação como troca de cláusulas lembra a de
outros jogos de estratégia, mas os nomes, a lista de cláusulas, os números e os textos daqui
saem dos acordos reais do século (seção 2) e das regras deste jogo. Por isso o arquivo de dados
se chama `clauses.ron` e o tipo, `Clause`: é o nome jurídico (cláusula, artigo de tratado), sem o
vocabulário de nenhum jogo.

## 1. A ideia em uma frase

Um acordo é **um conjunto de cláusulas, cada uma com quem dá e quem recebe**, assinado por partes
que o aprovaram por dentro, com prazo, condição de vigência e um teste medido de cumprimento. Paz,
independência, reconhecimento, sujeição e aliança não são tipos de tratado: são acordos com certas
cláusulas.

## 2. O que os acordos do século ensinam

Os casos e as fontes estão na seção 16. O que o desenho tira deles:

1. **O calendário é o objeto da negociação, não o total.** A reparação alemã foi refeita quatro
   vezes em treze anos (Londres 1921, Dawes 1924, Young 1929, Hoover 1931, Lausanne 1932): o que
   mudou foi a anuidade, o prazo, a parte adiável e a moratória. A dívida entre Estados precisa de
   calendário próprio, revisável por outro acordo. (Detalhe na seção 5.)
2. **O gargalo era transferir divisas, não arrecadar.** O Plano Dawes protegia a transferência:
   o agente só convertia marcos em moeda estrangeira quando o câmbio aguentava. Vira um parâmetro
   da cláusula de dívida.
3. **A dívida nasce com a independência e com o reconhecimento.** O Haiti pagou à França pelo
   reconhecimento (1825); a Indonésia aceitou parte da dívida colonial na Mesa Redonda de Haia
   (1949) e a repudiou em 1956; as Filipinas (1946) e a Argélia (Evian, 1962) nasceram com
   comércio, moeda e bases presos ao antigo dono.
4. **Sujeição é escada de cláusulas, não estado binário.** Os domínios britânicos perderam o
   vínculo cláusula por cláusula, cada um na sua data (Westminster 1931, adotado pela Austrália em
   1942 e pela Nova Zelândia em 1947; apelações ao Conselho Privado cortadas de 1933 a 2004).
   Iraque (1932) e Egito (1922) viraram soberanos mantendo bases, trânsito e aliança.
5. **O súdito saiu quando o suserano estava em crise ou em guerra, e quando não havia tropa
   dele em casa.** Cuba (Depressão, 1934), Iraque e Austrália (Segunda Guerra), Europa do Leste
   (falência soviética, 1989–91). A Iugoslávia, sem tropas soviéticas, saiu em 1948; Hungria
   (1956) e Tchecoslováquia (1968), com tropas, não.
6. **Quem sai precisa de patrono ou de folga.** A Iugoslávia teve ajuda americana; o Egito de
   1956, a pressão americana sobre o Reino Unido.
7. **Reconhecimento é ato de cada Estado, contável.** Quem reconhecia a República da China caiu
   de 71 Estados (1969) para 23 (1986) e 12 (hoje), em ondas depois de um gatilho (ONU 1971, EUA
   1979). Não reconhecer custou pouco (Manchukuo) até muitos reconhecerem ao mesmo tempo
   (Hallstein, 1969–72).
8. **Acordo tem prazo, renovação tácita e aviso de denúncia.** Molotov–Ribbentrop 10 anos + 5,
   OTAN denunciável depois de 20 anos com 1 de aviso, Varsóvia 20 + 10, Montreux 20 anos e 2 de
   aviso. São parâmetros da cláusula, não enfeite.
9. **Promessa sem sanção quebra quando o equilíbrio medido muda** (não agressão polaco-soviética
   de 1932, rompida em 1939; Locarno, rompido com a Renânia em 1936). O jogo não pune a quebra por
   "honra": registra a quebra, dá causa ao outro lado e encarece a próxima promessa.
10. **Aprovação interna decide.** O Senado americano recusou Versalhes; a ratificação é um passo
    com custo político à vista.
11. **União monetária dura enquanto quem garante a conversão aguenta** (franco CFA com a conta no
    Tesouro francês; União Latina morta pela inflação da guerra; área da libra encolhendo a cada
    desvalorização).
12. **Cessão paga acontece com vendedor apertado** (Alasca depois da Crimeia, Ilhas Virgens sob
    risco de guerra). O preço é o que a conta de cada lado aceita, não um valor tabelado.
13. **Dívida declarada e dívida exigível se separam.** Dos 132 bilhões de 1921, só os 50 bilhões
    dos títulos A e B eram cobráveis; os C eram política. A cláusula de dívida tem parte nominal.
14. **Executar pela força custa.** O Ruhr rendeu cerca de 900 milhões de marcos-ouro, quase tudo
    gasto na própria ocupação. A ocupação como garantia tem custo para quem ocupa, medido.
15. **Limite de armas é razão entre as partes** (5:5:3 em Washington, 35 % em 1935), e a corrida
    continua nas categorias sem teto. O teto da cláusula pode ser absoluto ou relativo à outra parte.

## 3. O acordo

```text
Treaty
  key            chave estável (texto: treaty-<key> nos .ftl; acordo novo: id numérico)
  sides          lados; cada lado é uma lista de países (multilateral: Locarno tem 5)
  clauses        lista de Clause (seção 4), cada uma com giver e receiver (lados)
  signed         data da assinatura (proposta aceita pelos governos)
  in_force       data em que vigora (ratificação de todos; seção 8)
  term           Fixed(anos) | UntilCondition | Indefinite
  renewal        None | Tacit(anos)                 renova se ninguém denunciar
  notice         anos de aviso para denunciar (0: não se denuncia antes do prazo)
  conditions     predicados medidos de fim (ex.: ocupação termina quando a dívida X cair abaixo
                 de Y); os mesmos predicados dos movimentos e do trilho histórico
  status         Proposed | Signed | InForce | Suspended(cláusulas) | Ended(motivo)
  record         registro: quem propôs, contrapropostas, votos internos, quebras
```

- **Cláusula é o átomo, acordo é o envelope.** Prazo e aviso valem para o acordo inteiro; uma
  cláusula pode ter prazo próprio menor (a evacuação da Renânia por zonas, o depósito de reservas
  do CFA que caiu de 100 % a 65 % e 50 %).
- **Cláusula de execução única** age na entrada em vigor e fica no registro (ceder estados, criar
  país, criar dívida, pagar). **Cláusula contínua** vale enquanto o acordo vigora e tem teste
  mensal de cumprimento (tarifa, limite de frota, base, tributo, sujeição).
- **Uma cláusula, um teste.** Toda cláusula contínua declara o que mede para saber se está sendo
  cumprida; a quebra é o teste falhar, não um evento (seção 9).
- **Estado salvo:** o livro de dívidas fica em `Economy::ledger` (é dinheiro, servido no passo da
  moeda); acordos, reconhecimento e reputação em `GameWorld::treaties` quando entrarem (
  reputação), com `#[serde(default)]`; só entra no hash quando não está vazio, como a fronteira.

## 4. Catálogo de cláusulas

Arquivo `data/diplomacy/clauses.ron`: uma linha por tipo de cláusula, com os parâmetros e seus
limites, o que lê e escreve, o teste de cumprimento, quem dentro do país se importa (seção 8) e o
que precisa de outras frentes. O código tem um `enum ClauseKind` com a mecânica; o arquivo dá os
limites, os pesos e os textos. Esboço:

```ron
(
    key: "debt",
    once: true,
    params: [
        (key: "amount", unit: Reference, min: 0),
        (key: "currency", kind: Currency),          // do devedor, do credor ou de referência
        (key: "rate", unit: PercentYear, min: 0, max: 15),
        (key: "years", unit: Years, min: 1, max: 99),
        (key: "deferrable", unit: Share, min: 0, max: 1000),   // parte adiável (Young)
        (key: "transfer_cap", unit: ShareOfRevenue, min: 0, max: 1000, optional: true), // Dawes
        (key: "pledge", kind: Revenue, optional: true),     // receita dada em garantia (alfândega)
        (key: "contingent", unit: Reference, min: 0, optional: true), // parte nominal (títulos C)
    ],
    test: ServicePaid,
    concerns: [("taxpayers", -2), ("creditor_treasury", 3)],
    source: "Versalhes art. 231–232; Plano Dawes 1924; Plano Young 1929 (seção 16)",
)
```

### Execução única

| Cláusula | O que faz | Lê | Escreve | Precisa de |
|---|---|---|---|---|
| `cede_states` | estados passam de um país a outro | estados, dono | `Transfer` da fronteira | fronteiras parte B |
| `release_country` | estados viram país novo, independente ou súdito | catálogo de candidatos | `Secede` | parte B |
| `union` | um país se junta a outro | — | `Annex` | parte B |
| `debt` | cria dívida do devedor e o crédito igual do credor, com calendário | câmbio, taxa mundial | livro de dívidas (seção 5) | `DebtTerm` da parte B |
| `assume_debt` | um país assume dívida que já existe de outro (sucessão, colônia que leva o empréstimo colonial) | livro, `Money` | livro, `Money` | `DebtTerm` |
| `revise_debt` | muda calendário, juro, parte adiável ou perdoa (moratória, Lausanne) | livro | livro | só o credor dá |
| `payment` | pagamento à vista do Tesouro de um ao outro (compra de território, indenização) | Tesouro | Tesouro | — |
| `techniques` | técnicas levadas ou entregues | pesquisa | `TechniqueTerm` | parte B |

### Contínuas

| Cláusula | O que faz | Teste de cumprimento | Precisa de |
|---|---|---|---|
| `recognition` | reconhece o Estado (e, opcional, a fronteira atual) | — (é uma relação; seção 6) | nada |
| `non_aggression` | promete não iniciar crise nem guerra contra o outro | nenhum degrau da escada contra ele | escada de crise (fase 5) |
| `defence` | entra se o outro for atacado (`casus foederis`), mútua ou de um lado só (garantia) | entrou quando chamado | guerra (fase 5) |
| `consultation` | consulta antes de agir numa região | — | guerra (fase 5) |
| `border_guarantee` | garante uma fronteira de terceiros (Locarno) | entrou quando a fronteira foi violada | guerra (fase 5) |
| `demilitarized` | estados sem tropa nem fortificação | forças nos estados = 0 | forças no tick (fase 5) |
| `arms_limit` | teto de frota, de exército ou razão entre partes; modo de verificação | forças ≤ teto | forças no tick (fase 5) |
| `base` | uma parte mantém base e guarnição em estado da outra; renda anual | base existe | forças (fase 5); `sea_zones.ron` `holders` já é a forma do dado |
| `passage` | trânsito de forças, ou regime de estreito (aberto, teto, fechado na guerra) | — | mar (fase 5) |
| `occupation` | ocupa estados como garantia, até condição | condição do acordo | guerra (fase 5) |
| `tariff_cap` | teto da tarifa de uma parte sobre a outra (tratado desigual, nação mais favorecida) | tarifa aplicada ≤ teto | tarifa no comércio (fase 4) |
| `tariff_preference` | margem de preferência entre as partes | margem aplicada | tarifa no comércio |
| `supply` | um governo vende a outro uma quantidade por ano de um produto, a preço acertado ou ao mundial, abaixo ou acima dele (chave `supply_contracts`, desligada) | 90 % do devido em dois anos; acerto pago | `supply_deal` (`docs/trade.pt-BR.md`, seção 20) |
| `customs_union` | mercado comum com tarifa externa única; receita repartida | tarifas iguais | tarifa no comércio |
| `currency_peg` | moeda de uma parte presa à da outra; depósito de reservas | regime em vigor | regime monetário (fase 4) |
| `monetary_union` | moeda comum | — | regime monetário |
| `capital_protection` | não expropriar sem pagar; capital de uma parte entra com a lei da outra | expropriação sem pagamento = quebra | `foreign_capital.rs` |
| `tribute` | pagamento anual de uma parte à outra (renda de base, contribuição do súdito) | pago | livro de pagamentos |
| `foreign_policy` | uma parte não assina acordo sem a outra (Platt art. I, protetorado) | acordo assinado sem consentimento | — |
| `intervention` | uma parte pode impor lei ou governo à outra (Platt art. III, Brejnev) | — (é direito, não dever) | política |
| `minorities` | proteção de uma comunidade num país (tratados de minorias de 1919) | lei dirigida contra a comunidade | comunidades nos pops |
| `troops_quota` | uma parte põe tropas à disposição da outra | contingente entregue | guerra (fase 5) |

Cláusula que depende de frente que ainda não existe **pode ser assinada e fica dormente**: está
no acordo, aparece na tela com "sem efeito até a fase 5", não tem teste. Assim os tratados de 1925
(Washington, Locarno) entram inteiros desde já.

**A frente `War` acorda com a chave `war`:** com ela, o catálogo das regras marca a guerra como
viva (`ClauseCatalogue::war_live`, `treaty_table::Inputs::with`), e as cláusulas de guerra
(`defence`, `military_cooperation`, `arms_limit` e as outras com `needs: [War]`) entram na conta da
mesa e da IA. Hoje o catálogo só lhes dá preço de soberania, pago por quem dá. Exemplo
(`tests/treaty_war_front.rs`): a União Soviética que dá à Alemanha cooperação militar e defesa
cede 2,5 bilhões em soberania por cláusula, e a Alemanha que recebe não tem linha. Sem a chave,
a mesa fica como antes: as cláusulas dormem e valem zero. **Dependência:** o valor para quem recebe
uma cláusula de guerra (segurança, ameaça da IA5) não tem preço no catálogo.

## 5. Dívida entre Estados

### O que existe hoje

`econ/money.rs`: o Estado deve em casa (`debt_home`), ao banco central (`debt_bank`), no exterior
em moeda própria (`debt_abroad`) e em moeda estrangeira (`debt_fx`, unidades de referência). O
credor externo é **anônimo**: a poupança ociosa de todos os países compra os títulos, e o
crédito de cada um fica em `foreign_assets` (famílias), recebendo juro e perdendo no calote **pro
rata**. Nenhuma dívida liga um Estado a outro Estado. A dívida de 1925 é igual para todos (25 % do
PIB em casa, 5 % no banco central); as dívidas de guerra ficaram para o cenário.

O desenho das fronteiras (decisões de 2026-11-17, PR #90) já pôs o termo `DebtTerm` (quanto, de
quem, para quem, em que moeda) e um crédito do Tesouro credor, `Money::claims`.

### O que falta: um livro nomeado

A reparação precisa de credor com nome: a moratória Hoover suspendeu pagamentos de uns a outros,
Lausanne perdoou só o que os credores aceitaram, e a força revisionista da Alemanha
(`history-rails.pt-BR.md`) tem como alavanca "perdão, só os credores". Um agregado por país não
diz a quem se deve.

```text
InterstateDebt                       Economy::ledger.debts, em ordem de criação
  id
  debtor, creditor                   índices de país (estáveis; lápide herda pela anexação)
  treaty                             acordo que a criou ou a revisou por último
  currency                           Debtor | Creditor | Reference
  principal                          unidades de referência (como debt_fx)
  rate                               juro anual
  schedule                           anuidade, anos restantes, parte adiável, teto de transferência
  arrears                            atraso acumulado (o que não foi pago na semana)
  suspended_until                    moratória
```

- **Fonte da verdade é o livro.** `Money::claims` (crédito do Tesouro credor) e a parte da dívida
  do devedor que é entre Estados são **somas do livro**, recalculadas, não guardadas duas vezes
  (decisão 1). Assim credor e devedor nunca divergem.
- **Conservação por construção.** Cada linha é uma dívida e um crédito do mesmo número. Criar,
  pagar, revisar, perdoar, inflacionar e dar calote mexem na linha uma vez. O teste soma, para o
  mundo, dívida entre Estados menos créditos entre Estados (= 0) e dinheiro dos Tesouros mais
  fundos mais poupança (igual antes e depois de cada cláusula e de cada semana de serviço).
- **Erosão igual dos dois lados.** A dívida em referência perde com a inflação mundial, como
  `debt_fx` já perde; como é uma linha só, o crédito perde igual.
- **Serviço semanal no mesmo passo de `settle_week`:** juro + amortização pelo calendário, do
  Tesouro do devedor ao Tesouro do credor, na mesma unidade que o empréstimo externo já usa. O
  peso para o devedor sobe com o câmbio real, como `debt_fx_local`.
- **Teto de transferência (Dawes):** com `transfer_cap`, o que passa do teto (parte da receita)
  vai para `arrears` sem ser calote; o atraso paga juro e pesa no prêmio de risco.
- **Calote:** o serviço entre Estados entra na mesma conta do limite de serviço sobre a receita
  (`DEFAULT_LIMIT`). No calote, o corte vale para a dívida de mercado e para o livro, na mesma
  proporção, e cada linha cortada é **quebra da cláusula** com aquele credor (seção 9): é a causa
  que a ocupação do Ruhr teve.
- **Revisão:** só por acordo novo com a cláusula `revise_debt`, que o credor dá. A IA credora
  aceita quando o valor de rever passa o valor esperado de manter (seção 10): moratória antes do
  calote vale mais que metade perdida no calote.
- **Convive com a dívida de mercado, sem misturar.** A dívida anônima de hoje continua sendo o
  crédito de mercado: títulos comprados pela poupança ociosa do mundo, em `debt_abroad` e
  `debt_fx` do devedor e `foreign_assets` das famílias dos credores, pagos e cortados pro rata. O
  livro é só a dívida **de governo a governo** criada por acordo. O devedor vê as duas no orçamento
  (o juro do livro entra em `Budget::interest`, o principal em `Budget::debt`), o prêmio de risco e o
  limite de calote somam as duas, e a operação de fronteira mexe em cada uma pela sua regra (a de
  mercado pela parcela **w**, a do livro pelas funções do livro). A soma mundial fecha com as duas:
  dinheiro dos Tesouros + fundos + poupança + créditos de mercado − dívida de mercado é igual antes
  e depois de cada passo, e o livro soma zero (dívida = crédito) em todo instante.
- **Garantia sobre receita** (`pledge`: alfândega, ferrovias, imposto de consumo, como em Londres
  1921, Dawes e no Haiti): a receita dada em garantia paga o serviço antes de entrar no orçamento.
  Deixa o calote mais difícil e a austeridade mais rápida; é cláusula que o devedor cede (pesa em
  soberania).
- **Parte nominal** (`contingent`, os títulos C de 1921): valor declarado que só vira dívida no
  livro se uma condição medida do acordo for cumprida. Fica no registro do acordo, fora das somas.
- **Graus de calote, cada um medido:** pagamento cheio; atraso (`arrears`); calote parcial pela
  regra de `settle_week`; **repúdio** (o devedor denuncia a cláusula: a linha sai do livro, o
  credor registra a perda inteira e ganha causa). O credor tem a mesma resposta que o mercado já
  tem (exclusão do crédito, como o Johnson Act de 1934) e a causa da seção 9 (o Ruhr de 1923, cujo
  rendimento mal pagou a própria ocupação).
- **Dívidas encadeadas:** um acordo pode ter como condição de vigência outro acordo (Lausanne só
  valeria com o acerto das dívidas com os Estados Unidos, que não veio). Usa as condições da seção 3.
- **Moeda:** `Reference` é o padrão (marco-ouro, dólar-ouro: o valor em ouro da época); `Debtor`
  vira dívida em moeda do devedor, que a inflação dele corrói (o credor perde, conservado);
  `Creditor` segue o câmbio do credor.

## 6. Reconhecimento

- **É uma relação de cada país com cada país**, guardada como lista dos pares que **não** se
  reconhecem (o mundo de 1925 se reconhece quase todo). Exceções de 1925, do cenário: quem não
  reconhecia a URSS (os Estados Unidos até 1933, entre outros) e os casos que a pesquisa do cenário
  achar.
- **País novo nasce reconhecido só por quem assinou o acordo que o criou** (o antigo dono, quando
  liberta; ninguém, quando sai por movimento). Os outros reconhecem um a um, por acordo de duas
  partes com a cláusula `recognition`, que pode vir com outras (o reconhecimento do Haiti veio com
  a dívida).
- **"País não reconhecido" não é um estado guardado:** é derivado, a parcela do PIB mundial que o
  reconhece. A tela mostra os dois números (quantos e quanto do mundo).
- **O que o reconhecimento muda, e só isso:**
  - acordo com quem não reconhece só pode ter a cláusula `recognition` (e cláusulas de execução
    única de troca, como `payment`): sem aliança, sem tarifa, sem base;
  - capital e empréstimo de governo não vão de quem não reconhece para quem não é reconhecido
    (a URSS sem crédito americano até 1933); o mercado anônimo de títulos continua;
  - entrar em organização exige o reconhecimento da maioria dos membros.
- **Duas pretensões ao mesmo Estado** (as duas Chinas, as duas Alemanhas): quem reconhece um como
  governo do todo não reconhece o outro; reconhecer os dois é a cláusula com fronteira
  (`recognition` com `border: true`, o Tratado Básico de 1972). Pretensão é dado do país
  (estados que reivindica), já previsto nos núcleos do catálogo de candidatos.
- **Não reconhecer uma mudança de fronteira** (Stimson, Manchukuo) é a mesma relação aplicada à
  transferência: quem não reconhece continua tratando os estados como do dono anterior para a
  cláusula `border_guarantee` e para a causa de crise. Custa pouco, como custou.

## 7. Súditos

### Graus como feixes de cláusulas

Sujeição é um acordo entre suserano e súdito com um conjunto de cláusulas. O grau é **o nome do
feixe**, não uma regra à parte; tirar uma cláusula muda o grau. Os feixes, com o que o súdito cede:

| Grau | Política externa | Defesa e tropas | Tarifa e comércio | Moeda | Tributo | Leis internas | Exemplo |
|---|---|---|---|---|---|---|---|
| Colônia da coroa (administração separada) | `foreign_policy` | `base` + `troops_quota` | `tariff_preference` | `currency_peg` | `tribute` | `intervention` | Raj |
| Protetorado | `foreign_policy` | `base` | `tariff_cap` | `currency_peg` | — | `intervention` | Marrocos, Kuwait |
| Mandato | `foreign_policy` | `base` | `tariff_cap` (porta aberta) | — | — | `intervention` | Iraque até 1932, Síria |
| Domínio | `consultation` | `defence` | `tariff_preference` | `currency_peg` | — | — | Canadá, Austrália |
| Satélite | `foreign_policy` | `base` + `troops_quota` | `customs_union` ou preferência | — | — | `intervention` | Mongólia, Tuva |
| Protegido (soberano sob tutela) | `foreign_policy` parcial | `base` | — | — | — | `intervention` | Cuba (Platt), Egito, Panamá |

- Os 14 súditos de 1925 (`countries.ron`, `Status::Subject`) têm o feixe do seu grau. **O feixe não
  vira acordo em vigor:** `seed_1925` copia só os tratados com cláusulas escritas, e os 7 tratados
  de sujeição trazem o nome do feixe no lugar delas. As cláusulas do feixe ainda não agem, salvo a
  defesa, com a chave abaixo.
- O vínculo `borders::Subject` (suserano, tipo, desde quando) da parte B continua sendo o ponto de
  leitura (`GameWorld::overlord_of`). O tipo dele passa a ser derivado do feixe em vigor; quando o
  feixe fica vazio, a diplomacia chama `Status` com suserano vazio.

### A defesa devida ao súdito (`overlord_defends`, desligada)

Quando o feixe do grau tem `defence` dada pelo suserano, uma exigência ou uma guerra contra o
súdito chama o suserano para o lado dele, como uma aliança defensiva faria.

- **Quem entra:** vale pelo grau, não por uma lista de tratados. Os cinco graus de país súdito têm
  a cláusula em `clauses.ron`, então são os 14 súditos de 1925 e todo súdito que nasce em jogo
  (secessão, dissolução ou mudança de situação criam protetorado).
- **Até quando:** a regra lê o vínculo do dia (`BordersState::defended`). Independente, o súdito não
  chama ninguém; com outro suserano, chama o novo.
- **Quem não é chamado:** o suserano contra si mesmo e contra outro súdito seu. ESCOLHA DE DESENHO.
- **Uma chamada só:** se um acordo de defesa em vigor já chama o suserano, vale o acordo.
- **Não atender** é quebra de segurança, com causa para o súdito e perda de reputação. A quebra e a
  chamada levam `third::BOND` no lugar do número do acordo.
- **O que não muda:** o alvo de uma exigência continua a pesar só a própria força ao decidir se cede
  (`crisis::force_ratio`), como já faz quem tem aliados.
- **Save:** nada novo. A regra é posta ao criar ou carregar a campanha; um save antigo carregado com
  a chave ligada passa a defender os súditos que tem, dali em diante. Guerra já aberta não chama de
  novo.

#### Medida (2026-12-23): não passou

Perfil rd1 com e sem a chave, 60 anos, 5 pares, critério escrito antes de rodar. Fora do acaso é |t| > 2,8.
**Falhou na expectativa de vida do mundo em 1984, então a chave fica fora do rd1.** Medir de novo depois da medição
conjunta da tensão das agendas com o orçamento de paz da IA (`agenda_tension`, `peace_budget_gap`),
que mexe no poder relativo.

| mundo em 1984 | diferença | t | |
|---|---:|---:|---|
| expectativa de vida | −0,27 % (−0,17 ano) | −3,77 | reprova |
| população | −0,09 % (−4,4 milhões) | −2,73 | passa por pouco |
| PIB | +0,05 % | +0,13 | passa |
| alfabetizados | +0,05 % | +1,57 | passa |

| guerras e exigências (iguais nos 5 pares) | rd1 | com a chave |
|---|---|---|
| China contra a Mongólia: meses de exigência com a URSS do lado do alvo | 0 de 35 | 26 de 26 |
| China contra a Mongólia: desfecho | anexada em nov. de 1933 | igual |
| guerra da China com o Tibete | out. de 1936 | out. de 1931 |
| guerras entre grandes potências | 0 | 0 |

- **A regra chama quem deve, e quem deve não vem.** A URSS é chamada pela Mongólia, mas a IA só honra quando o
  inimigo não tem mais poder que o lado dela, e em 1933 a China tem 3,0 vezes o poder da URSS (371.885 contra
  123.930). Essa razão é assunto da calibração, não desta regra.
- **O Tibete cai cinco anos antes**, porque a Mongólia deixou de ser o alvo mais fácil.
- **A perda de expectativa de vida está quase toda na China** e vai e volta em degraus: −1,10 ano em 1973, −0,03 em
  1975, −0,69 em 1984. Os pontos de pesquisa da China ficam de 3,6 a 9,8 % menores nos anos lidos de 1950 a 1984.
- **Causa, verificada em parte (um par, com a sonda `BF_LIFE`):** as técnicas de medicina chegam à China mais tarde.
  Em janeiro de 1973 e de 1974 o nível de medicina dela é 0,552 e 0,568, contra 0,567 e 0,599 no rd1, e volta a ser
  igual em 1976: é o degrau de 1973–75. Em janeiro de 1984 o nível ainda é igual (0,671), então o degrau de 1984 não
  está provado. Os hospitais ficam de 1 a 3,5 % abaixo de 1960 em diante. A causa da pesquisa menor não foi isolada.

### Como o súdito sai: condições medidas

Três caminhos, nenhum por evento:

1. **Negociado, cláusula por cláusula** (Westminster, Iraque 1932, Platt 1934). O súdito propõe
   tirar cláusulas; o suserano avalia como qualquer acordo (seção 10). O que pesa a favor de soltar
   é medido: custo de manter (base e guarnição pagas pelo Tesouro do suserano), movimento de
   independência no súdito (mobilização, que a política já mede), crise do suserano.
2. **Denúncia unilateral** (Egito 1951, Iugoslávia 1948). O súdito denuncia o feixe ou parte
   dele. Se o **controle** do suserano for menor que a **pressão de saída**, a denúncia vale: o
   acordo acaba, o suserano ganha causa contra o ex-súdito (seção 9) e as cláusulas de dívida
   continuam devidas. Se o controle for maior, a denúncia **vira crise** (fase 5); até a guerra
   existir, a denúncia é recusada e a tela diz quanto falta.
3. **Perda pelo suserano** (Manchukuo 1945): suserano anexado, lápide, ou derrotado numa paz com a
   cláusula `release_country`. Fase 5.

```text
controle do suserano  = guarnição       tropas do suserano no súdito sobre o exército do súdito (fase 5;
                                        antes, a cláusula base conta como guarnição fixa)
                      + dependência     dívida com o suserano / PIB do súdito, parte do comércio
                      − crise           1 − legitimidade do suserano, estresse fiscal, exaustão de guerra
pressão de saída      = mobilização do movimento de independência no súdito
                      + apoio dos grupos de interesse do súdito à saída (postura medida, seção 8)
                      + patrono         um terceiro reconhece e oferece defesa ou crédito
```

Os pesos ficam em `rules.ron`, marcados como escolha de desenho, para o equilíbrio depois da
fase 6. A tela do súdito mostra os termos dos dois lados, como a postura dos grupos já mostra.

**O caso do dono: jogar com a Polônia sob a Rússia e se separar.** O jogador escolhe o súdito
(troca de país, parte B), acompanha os dois números, e age nos termos que são dele: a dívida (paga
ou para de tomar do suserano), o comércio, o movimento (leis que os grupos apoiam), o patrono
(propõe reconhecimento e defesa a um terceiro). Quando a pressão passa o controle, denuncia. Se
denunciar antes, na fase 5 isso é guerra contra quem tem tropa em casa.

**Libertar e jogar com o libertado:** a cláusula `release_country` com grau escolhido (soberano ou
um feixe de súdito); o jogador troca de país para o novo (parte B). Libertar o próprio território
não precisa de acordo (comando da parte B); o acordo é o caminho quando a libertação vem com dívida,
base ou reconhecimento.

## 8. Como se chega a um acordo

### Proposta, contraproposta, aceitação

1. **Proposta:** um governo monta as duas colunas (o que dá, o que pede) e envia. A proposta é um
   comando (`GameCommand::Propose`), enfileirado e resolvido no dia, como os outros.
2. **Avaliação do outro lado:** a mesma função para IA e jogador (seção 10), com os termos à vista.
3. **Resposta:** aceitar, recusar com o termo que mais pesou, ou **contraproposta** (a IA tira a
   cláusula de maior custo para ela ou acrescenta a que fecha o saldo). No máximo três rodadas por
   proposta; depois, a mesma proposta só volta em 6 meses (escolha de desenho, contra a repetição).
4. **Assinatura** pelos governos e **ratificação** por dentro (abaixo). Vigora quando todos
   ratificam.

### Saldo de cada lado, em conta aberta

Cada cláusula vale, para cada parte, uma soma de termos com nome:

| Termo | Medida | Unidade |
|---|---|---|
| Dinheiro | valor presente dos fluxos (dívida, tributo, pagamento, renda de base) à taxa mundial | unidades de referência |
| Comércio | variação da receita de tarifa e do excedente do comércio no ano, vezes anos do prazo | unidades de referência |
| Território | valor adicionado e população dos estados que mudam | unidades de referência + gente |
| Segurança | o que vale um pacto com o jogador contra o maior inimigo (abaixo); zero nos outros | unidades de referência |
| Soberania | cláusulas que o lado cede (política externa, intervenção, base estrangeira) | pontos por cláusula, de `clauses.ron` |
| Política interna | oposição dos grupos de interesse ponderada pelo peso (abaixo) | legitimidade |
| Confiança | reputação de quem promete: desconta o que é entregue no futuro | multiplicador |

- O que não é dinheiro vira dinheiro por **pesos declarados** em `rules.ron` (quanto vale um
  ponto de soberania em PIB do país), à vista na tela. Não há rótulo de "atitude": a IA aceita
  porque a conta fecha, e mostra a conta.
- **Sem sorteio.** A mesma proposta, no mesmo mundo, tem a mesma resposta.

### Quem aprova dentro do país

A ratificação usa a máquina da política (`politics.pt-BR.md`), não uma regra nova:

- Cada cláusula declara, em `clauses.ron`, **pesos por efeito** sobre o que os grupos de interesse
  já medem (tarifa, renda da terra, imposto, serviço militar) e dois efeitos novos: `sovereignty`
  (ceder política externa, base estrangeira, território) e `burden` (dívida e tributo sobre a
  receita). A postura de cada grupo sobre o acordo é a soma, efeito por efeito, como a postura
  sobre uma lei (`Politics::score`); a tela mostra os termos ("os grandes proprietários são contra
  porque a tarifa do trigo cai").
- **Apoio** = soma de peso × postura dos grupos, a mesma conta do "apoio dos grupos" das leis.
- **Quem precisa aprovar** depende da forma de governo, lida das leis em vigor: com parlamento e
  sufrágio, o apoio tem de passar de um limiar (o Senado de 1919); no regime de partido único, só
  pesam os grupos com força política fora do voto (o peso por renda e as forças armadas); a
  monarquia absoluta ratifica sozinha.
- **Custo de assinar contra a vontade:** quando o apoio fica abaixo do limiar e o governo
  ratifica mesmo assim (decisão 5), a legitimidade cai em proporção à oposição, e os movimentos
  medem o acordo: `revisionism` ganha causa com território perdido e reparação sobre a receita
  (os indicadores que `history-rails.pt-BR.md` já pede).

## 9. Quando se quebra

- **Quebra é o teste mensal falhar** (pagamento não feito, tarifa acima do teto, frota acima do
  limite, tropa na zona desmilitarizada, acordo assinado sem o suserano). **Denúncia** é sair pelo
  prazo e aviso do próprio acordo: não é quebra.
- **O que a quebra faz, sempre medido:**
  1. **Registro** no acordo (data, cláusula, quanto).
  2. **Suspensão recíproca:** o lado prejudicado pode suspender as cláusulas que dava em troca (a
     regra geral do direito dos tratados, Convenção de Viena de 1969, art. 60), sem quebrar.
  3. **Causa:** o lado prejudicado ganha uma causa contra quem quebrou, com tamanho medido (o valor
     da cláusula quebrada). É o que a escada de crise da fase 5 lê como casus belli.
  4. **Reputação:** um número por país, como o `default_history` da dívida, que sobe com cada
     quebra pelo valor dela e cai 10 % ao ano. A reputação desconta o valor que os outros dão às
     promessas futuras daquele país (seção 8, termo "confiança"). Quem quebra paga na próxima mesa.
- **Mudança de equilíbrio não é quebra automática.** A IA quebra quando o valor de quebrar passa o
  custo medido (causa dada ao outro, reputação, suspensão recíproca); a tela da IA mostra essa
  conta ao jogador que é a vítima, para a quebra não surpreender sem causa visível.

## 10. Como a IA avalia

- **A mesma função** para todos: `evaluate(world, proposal, party) -> Valuation`, com a lista de
  termos (seção 8). O jogador vê, na mesa, a `Valuation` do outro lado: é por isso que a IA aceita
  ou recusa.
- **Aceita** quando o saldo é positivo **e** a ratificação passa. **Contrapropõe** pela cláusula
  de pior termo. **Mantém** um acordo em vigor enquanto o valor de manter for maior que o de
  quebrar (seção 9).
- **Propostas da IA na fase 4**, poucas e com causa medida (a IA estratégica é da fase 6):
  - devedor em aperto (serviço perto do limite de calote) pede revisão ao credor; o credor aceita
    quando o valor da revisão passa o valor esperado do calote: **a moratória Hoover sai da conta**;
  - súdito com pressão de saída acima do controle pede cláusulas de volta, e denuncia se recusado;
  - país novo pede reconhecimento aos vizinhos e às potências, oferecendo o que a conta pede.
- **Custo de CPU:** avaliação só quando há proposta ou no teste mensal; sem acordos novos, o custo
  é o teste mensal das cláusulas contínuas (algumas centenas) e o serviço semanal do livro.

## 11. Paz, independência e reconhecimento são acordos

| Caso | Cláusulas | Observação |
|---|---|---|
| Paz com reparação (o caso de 1919) | `cede_states`, `release_country`, `debt` (moeda de referência, calendário), `arms_limit`, `demilitarized`, `occupation` (até condição de pagamento) | a fase 5 põe a proposta na mesa pelas exigências da crise |
| Revisão da reparação (1924, 1929, 1931, 1932) | `revise_debt`, às vezes com `debt` novo (o empréstimo Dawes) e fim de `occupation` | acordo entre devedor e credores |
| Independência com dívida (Haiti 1825, Indonésia 1949) | `release_country` ou `recognition`, `debt` ou `assume_debt` | dívida ao antigo dono ou herança do empréstimo colonial |
| Independência com laços (Filipinas 1946, Evian 1962) | `release_country`, `base`, `tariff_preference`, `currency_peg`, `capital_protection` | soberano com cláusulas residuais |
| Reconhecimento | `recognition` (com `border` quando divide pretensão), às vezes com `debt` ou `payment` | Hallstein, Tratado Básico |
| Sujeição | um feixe da seção 7 | |
| Compra de território | `cede_states`, `payment` | Alasca, Ilhas Virgens |

## 12. Dados de 1925 no formato novo

`data/scenario/1925/diplomacy.ron` continua com organizações, regimes e tarifas. Os 58 tratados
viram acordos com cláusulas, um a um, com a mesma fonte por linha:

| Tipo de hoje | Vira |
|---|---|
| `DefensiveAlliance` | `defence` mútua (dormente até a fase 5) |
| `Friendship` | `non_aggression` e/ou `recognition`, conforme o texto |
| `Consultation` | `consultation` |
| `ArmsLimitation` | `arms_limit` com os tetos do tratado (Washington: tonelagem e razão) |
| `Guarantee` | `border_guarantee` |
| `Peace` | as cláusulas contínuas que ainda valem em 1925 (`arms_limit`, `demilitarized`) |
| `Reparations` | `debt` no livro, com o calendário Dawes (decisão 6) |
| `DebtSettlement` | `debt` no livro (Reino Unido aos Estados Unidos, 1923) |
| `Occupation` | `occupation` até a data ou condição |
| `Protection` | feixe "protegido" |
| `Subjection` | o feixe do grau de `countries.ron` |
| `CustomsUnion` | `customs_union` |

O teste atual (`tests/diplomacy_1925.rs`) continua valendo e ganha: todo súdito de
`countries.ron` tem um acordo de sujeição; toda dívida do livro tem credor vivo; a soma do livro
fecha.

### Feito no contrato (etapa 2, primeira parte)

- `crates/bf-sim/src/treaty.rs`: `Clause`, `ClauseKind` (30 cláusulas), `ClauseCatalogue`,
  `Proposal`, `evaluate` (dinheiro em valor presente, soberania e confiança já com preço; os outros
  termos aparecem com a frente de cada um), `Ledger` e `InterstateDebt` (serviço semanal, teto de
  transferência, moratória, corte no calote, anexação), `validate_treaties`, `ledger_1925`.
- `data/diplomacy/clauses.ron`: catálogo, feixes de súdito, chaves do dono (`policy`) e pesos.
- `data/scenario/1925/diplomacy.ron`: os 58 tratados com `clauses` (ou `bundle`, os 7 de
  sujeição). O `kind` antigo fica como rótulo histórico, e o teste exige que cada tipo tenha a
  cláusula que o define.
- `data/scenario/1925/war_debts.ron`: reparação alemã (títulos A e B, 50 bilhões de marcos-ouro,
  parte nominal de 82 bilhões, anuidades Dawes, repartidas pelas porcentagens de
  Spa: França 52 %, Reino Unido 22 %, Itália 10 %, Bélgica 8 %; os 8 % dos outros aliados ficam
  fora, sem repartição na fonte) e dívida britânica aos Estados Unidos (US$ 4,6 bilhões, 1922 a
  1984, 3 % até 1932). Juro zero e 50 anos na reparação são escolha de desenho, marcada.
- `assets/i18n/{pt-BR,en}/treaties.ftl`: nome e efeito de cada cláusula, e para cada frente o
  texto "sem efeito até…": toda cláusula dormente diz na tela por que dorme e o que a acorda
  (teste `every_text_exists_in_both_languages`).
- Pendente de fonte lida (fica sem número, anotado na cláusula): tetos de exército de
  Saint-Germain, Trianon e Neuilly; a taxa de 3,5 % britânica a partir
  de 1932; a renda anual do canal do Panamá.

### Feito no tick (etapa 2, segunda parte): o livro de dívidas

- **Onde:** `Economy::ledger`, servido no fim de `econ::money::week` (`treaty_service`), depois do
  mercado de títulos. No hash só quando não está vazio: com a chave `war_debts_1925` desligada, o
  hash de 10 anos é o da `main`.
- **Unidade:** a da economia, dólares de 2011 a preço-base de 1925. As dívidas de 1925 entram pelo
  ouro (marco-ouro e dólar de 1925) e pelo fator 12,85 do CPI-U que `economy.pt-BR.md` já usa.
- **Serviço:** juro e anuidade da semana, do Tesouro do devedor ao do credor; pesa mais com a
  moeda fraca (câmbio real, como `debt_fx_local`), e o credor recebe o que saiu do devedor. Entra
  em `Budget::interest` e o estoque em `Budget::debt` do devedor.
- **Prêmio e calote:** a dívida do livro conta no prêmio de risco como dívida externa em moeda
  estrangeira e o serviço conta no limite de calote e na reestruturação. No calote, o livro perde a
  mesma fração que a dívida de mercado (metade, ou 40 % na reestruturação), e cada credor perde o
  seu crédito.
- **1925–1935, chave ligada:** a Alemanha começa devendo 39 % do PIB aos credores (França 52 %,
  Reino Unido 22 %, Itália 10 %, Bélgica 8 % da reparação) e chega a 25 % em 1935, sem calote; o
  título alemão paga 6,7 % contra 5,1 % do britânico em 1926. O Reino Unido deve 13 % do PIB aos
  Estados Unidos e tem 7 % de créditos.
- **Save:** o snapshot é postcard, que não aceita campo novo; save da `main` não carrega neste
  binário (vale para todo campo novo desde a demografia). O cliente ainda não grava o mundo; o que
  se confere é salvar e recarregar no mesmo binário com o mesmo hash. Proposta ao orquestrador:
  versão de formato com migração antes de o cliente gravar mundos.

### Feito: a ponte entre cláusula e operação de fronteira

- `treaty_exec::settle(catálogo, proposta, chave)` traduz as cláusulas de um tratado assinado;
  `treaty_exec::queue(mundo, catálogo, acerto, ano)` põe em movimento. Quem assina chama os dois: a
  negociação dos tratados e a paz da guerra (fatia D).
- **Assinar é tudo ou nada** (`borders::op::foresee`): antes de pagar, guardar ou enfileirar
  qualquer coisa, `queue` confere as operações de fronteira em sequência, cada uma sobre o mapa que
  as anteriores deixam, contando as que já estão na fila do dia. Se uma seria recusada, o acordo
  fecha como `Outcome::Failed(motivo)`: nenhum dinheiro anda, nenhum acordo é registrado e a guerra
  segue. Vale também para a exigência aceita numa crise.
- **O motivo é um tipo** (`borders::Why`), com o país e o estado, usado também nas operações de
  fronteira recusadas. No save ele continua a ser a frase em inglês de antes, e por isso as frases não
  mudam; a tela diz cada motivo na língua do jogador (`failed_why`).
- **Ceder tudo é ser anexado:** a cessão de todos os estados que um país tem vira `Annex`, como a
  união, também quando duas cláusulas do mesmo tratado somam o país inteiro. A mesa avisa antes de
  enviar (`treaty_exec::swallowed`).
- **Território** vira operação de fronteira, na fila do sistema `borders` (fim do dia, cada uma
  conferida antes de mexer em algo), na ordem do tratado: cessão → `Transfer`; país novo →
  `Secede`, independente ou súdito do lado que recebe quando a cláusula nomeia um feixe, com
  todas as partes como signatárias; união → `Annex`. Cessão e união pedem um dador e um
  recebedor; mais que isso é recusado na tradução.
- **Dívida do acordo** vai para o livro por um termo novo das operações,
  `DebtTerm::Agreement { debtor, creditor, treaty, terms }`, numa `Operation::Terms` depois do
  território: o país que nasce pelo mesmo tratado já pode dever ou receber (a independência que
  nasce devendo). Os nomes se resolvem quando a operação roda; nome desconhecido não cria linha
  de um lado só.
- **Pagamento** move Tesouros na hora; **revisão** muda as linhas do credor naquele tratado
  (juro, anuidade, prazo, carência; perdoa, nunca acrescenta).
- O resto fica guardado para valer enquanto o acordo vigora.
- A frente `Borders` passa a viva: cessão, país novo e união deixam de aparecer dormentes.
- Testes (`tests/treaties_bridge.rs`), cada um conferindo as somas das fronteiras, o saldo do livro
  e o dinheiro: paz com cessão de estado e reparação; independência da Nigéria devendo ao Reino
  Unido e como protetorado dele; união da Áustria à Alemanha com pagamento e perdão da parte
  francesa da reparação com carência; recusa de cessão com dois recebedores.
### Feito: reconhecimento

- `GameWorld::treaties.recognition` (`treaty::Recognition`): só os pares que não se reconhecem.
  No hash só quando não está vazio.
- `data/scenario/1925/recognition.ron`: a lista curta de 1925, cada linha com fonte lida: os
  Estados Unidos não reconhecem a URSS (até 1933, referência); a Mongólia só é reconhecida pela
  URSS; o Tibete, por ninguém. A lista cresce com fonte, não com memória. A Convenção de Simla
  passa a ser o Tibete aceitando a fronteira, sem o Reino Unido reconhecê-lo como Estado.
- `recognition_conflicts`: numa proposta, toda cláusula contínua que não seja o próprio
  reconhecimento exige que dador e recebedor se reconheçam; pagamento, cessão e dívida podem.
  `validate_recognition` confere isso nos tratados em vigor em 1925.
- País novo: `Recognition::on_new_country` (só quem assinou a criação reconhece); anexação:
  `on_annex`. A parte B das fronteiras chama as duas na operação.
- "Não reconhecido" é derivado: `recognised_by_share` (parcela do PIB mundial que reconhece).

### Feito: o registro de cada linha e o dos acordos

- **Entra desligado** (regra do dono de 2026-11-17: regra nova entra desligada, com o hash de 101
  anos igual ao da `main`): `ledger_record` em `data/rules.ron` (`game::Switches`), `false`; ligue
  com `BF_RULES=ledger_record` ou `bf-bench --rule ledger_record`.
  Desligado, a linha que acaba sai do livro como antes, nada é registrado, e os campos novos não
  entram no hash da linha. Ligar é um PR pequeno à parte, julgado pelos agregados. Os acordos
  gravados por `queue` não dependem da chave: no jogo de hoje ninguém assina, e o hash só muda
  quando há acordo.

- **O que a linha guarda:** `paid` (serviço pago desde que a linha foi escrita, em unidades de
  referência, juro e principal juntos; para as linhas de 1925, desde a data de início, porque o
  pago antes de 1925 não está nos dados) e `written_off` (o que foi cortado: calote, perdão por
  revisão, repúdio, e o principal que sobra quando o calendário acaba).
- **Estado da obrigação** (`Obligation`): `Open`, `Closed { ano }` (paga, ou prazo esgotado sem
  atraso) e `Repudiated { ano }`. Só a linha aberta deve, é servida, entra nas somas (`owed_by`,
  `claims_of`, serviço anual, prêmio, influência) e pode ser cortada. A linha encerrada passa
  para `Ledger::closed`, o registro, em vez de ser apagada; fica fora de `debts`, que o serviço
  semanal percorre, para o custo não crescer com o tempo de jogo (regra 7 de
  `performance.pt-BR.md`). Atraso e moratória não são estados guardados: a
  tela os lê dos campos da linha aberta, para não haver duas fontes.
- **Repúdio:** `Ledger::repudiate(id, devedor, ano)` corta a linha inteira de uma vez, dos dois
  lados, e devolve o credor e a perda (a causa da seção 9, que a quebra vai usar). O livro continua
  somando zero.
- **Acordos assinados:** `GameWorld::treaties.agreements`. `treaty_exec::queue` grava cada acordo
  com as partes, o ano, o prazo, o aviso e as cláusulas contínuas (`kept`, que antes se perdiam),
  e devolve o id. `TreatyState::expire(ano)` encerra o acordo de prazo fixo no aniversário e o
  passa para `TreatyState::ended`, longe dos acordos em vigor que o teste mensal vai ler; ainda
  não há renovação tácita nem denúncia. No hash só quando há acordo: sem acordo, o hash é o do
  reconhecimento sozinho.
- **Save:** versão 16 (`saves.pt-BR.md`).
- **Falta:** chamar `expire` no tick (junto do teste mensal de cumprimento, que é a próxima
  fatia), os tratados de 1925 como acordos em vigor no início, e a quebra lendo o repúdio.

### Feito: os acordos em vigor e o registro de quebras (desligados)

- **Os tratados de 1925 como acordos**, atrás de `treaties_in_force` em `data/rules.ron`
  (`false`): `TreatyState::seed_1925` copia os tratados de `diplomacy.ron` em vigor na data de
  início que têm cláusulas, só com as cláusulas contínuas (as de execução única agiram antes de
  1925). O lado forte (`senior`) é o lado A; no tratado sem lado forte, todos são o lado A. Sem
  prazo: o fim escrito no arquivo é história, não roteiro (com `treaty_terms`, vale o prazo já
  previsto em 1925; "O prazo previsto"). Desligada, só ficam os acordos
  assinados em jogo (independência, paz), e o hash é o da `main`.
- **O que a guerra pede a terceiros:** `TreatyState::duties(agressor, atacado)` lê os acordos em
  vigor e devolve, na ordem dos acordos e das cláusulas, quem entra ao lado do atacado (`defence`,
  `border_guarantee`), quem entra ao lado do agressor (`offence`, com as partes nomeadas), quem
  fica fora (`neutrality`) e se o próprio agressor quebra uma `non_aggression`. Casos de teste: a
  Itália de 1914 (a Tríplice era defensiva e a Áustria-Hungria declarou primeiro: ninguém é
  chamado) e o Pacto de Aço de 1939 (ofensiva e defesa: a Itália é chamada em qualquer guerra
  alemã).
- **Duas cláusulas novas**, com as definições do ATOP v5.1 (Leeds, Ritter, Mitchell e Long, 2002)
  e da COW Formal Alliances v4.1 (Gibler, 2009): `offence { against }` (entrar na guerra que o
  parceiro começa) e `neutrality` (não ajudar quem está em guerra com o parceiro; tipo IIa da COW,
  que `influence::cow_type` passa a produzir).
- **Registro (9.1) e causa (9.3):** `TreatyState::record_breach(acordo, cláusula, por, valor, data,
  causa)` só grava quando o acordo está em vigor, a cláusula existe e quem quebra dá a cláusula;
  cada parte a quem a cláusula era devida ganha uma causa contra quem quebrou, com o valor
  dividido entre elas. `BreachCause`: `CallUnanswered { war }`, `Attacked { war }`,
  `ServiceUnpaid`, `TestFailed`, `Repudiated`. `TreatyState::cause(quem, contra)` soma as causas:
  é o que a crise lê como casus belli.
- **Suspensão recíproca (9.2):** `TreatyState::suspended(acordo, cláusula, por)` é verdadeira
  quando outra parte quebrou antes uma cláusula do mesmo acordo devida a `por` (a Itália de 1939,
  depois da quebra alemã da consulta). ESCOLHA DE DESENHO: a suspensão é automática; escolhê-la é
  da mesa de negociação.
- **Fora desta fatia:** a reputação (9.4), que espera as decisões P1–P3 do dono; o teste mensal de
  cada cláusula contínua e a chamada de `expire` no tick.
- **Quem chama por nome:** a quebra e a causa guardam a sigla do país, não o índice: `by` é a
  sigla (a guerra passa `world.countries` → sigla).
- **Save:** versão 22 (`saves.pt-BR.md`).

### Feito: o passo mensal dos acordos (desligado)

- **Onde:** `treaty_system::TreatyMonth`, no dia 2 de cada mês, atrás de `clause_tests` em
  `data/rules.ron` (`false`). Desligado, o sistema não entra no agendador, e o hash é o da `main`.
- **Prazo:** em janeiro, `TreatyState::expire` encerra os acordos de prazo fixo vencido e os passa
  para `ended`.
- **Tributo** (`tribute`): quem dá paga, todo mês, um doze avos do valor anual a cada parte que
  recebe, de Tesouro para Tesouro. A soma dos Tesouros não muda. O Tesouro que não tem o valor do
  mês não paga, e isso é quebra (`ServiceUnpaid`), no máximo uma por ano por cláusula e por quem
  dá. A quebra dá ao recebedor uma causa do valor do mês.
- **As outras cláusulas contínuas** esperam o que medir (seção 14):
  - `capital_protection`: quem perdeu as fábricas na expropriação;
  - `demilitarized` e `arms_limit`: onde estão as forças e quantas são;
  - `tariff_cap` e as outras tarifas: a tarifa no comércio.

  Até lá, o teste delas não grava quebra.
- **Custo:** um mês percorre os acordos em vigor e as cláusulas de tributo. Sem acordos, o sistema
  volta na primeira linha.

### Feito: a reputação (9.4), desligada

- **Decisões do dono de 2026-11-18**, as três como recomendado:
  - **P1:** duas reputações, `security` e `general` ([`treaty::is_security`]);
  - **P2:** a chamada sem resposta no prazo conta como honrar (regra da guerra);
  - **P3:** a troca de regime corta a de segurança pela metade.
- **Onde:** `TreatyState::reputation`, por sigla, em unidades de referência. Atrás de `reputation`
  em `data/rules.ron` (`false`), guardada em `reputation_on` quando o mundo é criado. Desligada,
  a quebra grava e dá causa, mas não pesa em reputação, e o hash é o de antes.
- **Sobe:** `record_breach` soma o valor da quebra à reputação da espécie da cláusula.
- **Esquece:** um décimo por ano (`Weights::reputation_decay`), em janeiro.
- **Troca de regime:** o passo mensal (`treaty_system`) lê as mudanças de lei do grupo da forma
  de governo desde a última passagem, e corta pela metade a reputação de segurança de cada país
  que mudou.
- **Na mesa:** `evaluate` desconta a promessa de cada cláusula pela reputação da sua espécie, sobre
  o PIB de quem promete (`EvalInputs::reputation`).
- **Save:** versão 24.

### Feito: a mesa de negociação na simulação (desligada)

- **Onde:** `treaty_table`, `TreatyState::table`, atrás de `negotiation` em `data/rules.ron`
  (`false`). Desligada, o passo semanal não roda e as propostas ficam na mesa sem resposta.
- **Comandos:**
  - `ProposeTreaty { tag, to, proposal }`, com `tag` no lado A;
  - `AnswerProposal { tag, id, answer: Accept | Refuse | Counter(proposta) }`;
  - `Denounce { tag, agreement }`.
- **Passo semanal** (`TableWeek`, às segundas):
  - aplica as respostas dos jogadores;
  - a IA responde ao que lhe foi dirigido na primeira semana (`respond`);
  - vence o prazo de 4 semanas das propostas ao jogador;
  - faz as denúncias;
  - esquece as propostas fechadas há mais de 6 meses.
- **A resposta da IA** é a conta de `evaluate`, pela mesma leitura que a tela usa
  (`treaty_table::account`). Ela aceita o saldo positivo. Senão, contrapropõe:
  1. baixa o valor da cláusula de pior saldo para ela (pagamento, tributo, principal da dívida) até
     o saldo fechar, ou tira a cláusula;
  2. faz no máximo 3 mudanças, até a terceira rodada;
  3. se não fecha, recusa com o termo que mais pesou.
- **Contraproposta:** volta com os lados trocados (quem respondeu passa a propor).
- **Quem propôs sustenta o que propôs** (`treaty_table::respond_to`): quando o jogador contrapropõe
  ao que a IA lhe ofereceu, a régua é o saldo da proposta dela, não o zero. A proposta original é a
  fechada como `Countered` em `closed`, então nada novo vai ao save.
  - Devolvida sem mudança, ela aceita, também na terceira rodada.
  - Mudada, aceita o que lhe vale ao menos o mesmo. Se a oferta dela já tinha saldo positivo, ela
    cede até o zero, como em qualquer proposta.
  - Na guerra a conta não preça terra. Quem ofereceu um estado pela paz aceita, no lugar dele, um
    pagamento de até o que o estado vale (20 anos do que ele produz, a conta de "O preço da
    terra"), à venda ou não.
  - A folga não vale se sumiu do texto algo que ela pedia e a conta não preça, nem se apareceu mais
    terra dela do que ofereceu.
  - Quando nada do que o jogador pôs fecha, ela põe de volta a proposta original.
  - Entre duas IAs nada disso existe: a resposta é só a conta.
- **Segurança de um pacto com o jogador** (`alliance::security`, com `ai_agreements`): o pacto que
  a IA proporia ao jogador (`alliance::deals`) tem na conta dela a linha "Segurança". Ela cobre a
  soberania que a cláusula custa e deixa uma margem, que é o que a IA aceita pagar pelo pacto:

  `margem = 1 ponto de soberania × hostilidade do maior inimigo / 1000 × prazo / 10 anos`

  - O ponto de soberania é 1 % do PIB. A hostilidade entra entre `hostility_min` (150) e 1000, e o
    prazo conta até os 10 anos que a IA propõe. A margem vai de 0,15 % a 1 % do PIB. **É valor de
    desenho, sem fonte.**
  - Vale para quem quer que proponha: o jogador que pede o mesmo pacto encontra a mesma linha.
  - Quem dá uma garantia sem receber nada não tem a linha: só sustenta a própria oferta.
- **Aceita:** vira acordo pela ponte (`treaty_exec::settle` e `queue`).
- **Proposta recusada ou vencida:** fica bloqueada por 6 meses; a mesma proposta não volta antes.
- **Denúncia:**
  - com aviso, o acordo acaba no fim do aviso (`term_years`), sem quebra;
  - sem aviso, acaba na hora e é quebra (`BreachCause::Denounced`) de cada cláusula que quem
    denuncia dá. O valor de cada quebra é zero até a mesa dar preço à cláusula para o prejudicado.
- **Ainda não:**
  - a ratificação dentro do país (seção 8), que passa sempre;
  - os limites de cada parâmetro no catálogo;
  - `proposal_view` com quem é contra e a ratificação, para a tela;
  - a chamada de defesa já está na guerra (`AnswerCall`, #184).
- **Save:** versão 25.

### A terra na mesa (RV3, passo 1, chave `land_not_for_sale`, desligada)

Decisão do dono em 2026-12-23: a terra ganha preço em dois passos. Este é o primeiro, a trava; o
segundo dá preço, em anos do produto do estado, a colônia e território distante.

- **O problema:** a conta (`treaty::evaluate`) dá valor zero à terra cedida e à fronteira reconhecida.
  A IA aceita todo saldo positivo, então vende um estado ou uma reivindicação por qualquer pagamento.
- **A regra** (`treaty_table::locked`): em paz com quem recebe, a IA recusa o tratado em que ela
  - cede estados, liberta um país dos seus estados ou entra em união com outro;
  - reconhece a fronteira de um país contra o qual tem reivindicação em `claims.ron`. Conta a
    reivindicação que ainda não começou; a que já acabou não conta.
- **O pagamento não importa,** e a IA não faz contraproposta: recusa pelo termo "Território", que a
  mesa mostra como resposta provável antes de enviar.
- **Em guerra com quem recebe,** a trava não age: a paz pode tomar terra, como antes. Com um terceiro,
  ela continua a valer.
- **O que não muda:** o jogador cede o que quiser; a IA pode receber terra; a crise e a independência
  têm regras próprias e não passam por aqui.
- **Limite:** só trava as reivindicações de `claims.ron`. Os motivos "terra perdida" e "minoria"
  (`ai.pt-BR.md`, GV1) ainda podem ser renunciados por dinheiro.
- **Custo até o passo 2:** compras de terra em paz, como a das Ilhas Virgens (1917), ficam impossíveis
  contra a IA.

### O país não se vende (chave `country_not_for_sale`, desligada)

Entre países em guerra a trava da terra fica de fora e a terra cedida não tem preço na conta. Com o
fim da guerra somado ao saldo, qualquer pagamento comprava o país inteiro.

- **Regra** (`treaty_table::ends_undefeated`): em guerra, a IA recusa a união com o inimigo e a
  cessão que lhe tira o último estado, por qualquer valor, até ser derrotada.
- **Derrotada** é o governo caído (`Support::fallen`): por apoio esgotado ou por terra tomada sem
  aliado que lute. É a mesma condição que já a faz propor a exigência inteira do inimigo.
- **Ceder parte da terra não muda:** segue pela conta de cada lado.
- **A mesa** usa a mesma função na prévia e diz o motivo antes do envio.
- **A proposta que parte da própria IA cansada** (apoio baixo ou forças muito menores, sem governo
  caído) segue a regra da guerra (`support::part_of`) e pode oferecer a união que lhe exigiram.

### A paz que não custa (chave `even_peace`, desligada)

A IA só assina com saldo acima de zero, e numa paz sem ganho o saldo é o fim da guerra: o que as
forças dela compram em um ano. Sem compras na semana ele é zero, e a paz simples era recusada.

- **Regra** (`treaty_table::ends_war`): no acordo entre os líderes dos dois lados de uma guerra, a
  IA aceita também o saldo exatamente zero. Vale para cada membro do lado que responde.
- **Não muda:** o saldo negativo, o acordo fora da guerra e as recusas que não olham o saldo (terra em
  paz, país inteiro, dinheiro à vista).
- **Ceder parte da terra em guerra** não tem preço na conta. Com o saldo em zero, a IA passa a
  cedê-la de graça, como já faz quando compra material.
- **O país caído assina o que pediu:** com o governo caído, a união e a cessão do último estado também
  passam pelo saldo zero, porque `country_not_for_sale` só barra quem não foi derrotado.
- **A guerra acaba no dia da assinatura** (`war::system::end_signed`), antes das operações de
  fronteira. Desligada, ela só acaba na segunda-feira seguinte: na semana, as forças rodam antes da
  mesa e só veem o acordo na rodada de depois.
- **A proposta recusada volta em seis meses contados pela data** (`Table::propose`). Desligada, a da
  IA espera a mesa esquecer a recusa, o que só acontece numa semana com algo sobre ela: a rendição
  oferecida uma vez podia não voltar nunca. A do jogador segue sempre a data.

### Quem ainda quer a guerra (chave `war_will`, ligada só no `play`)

Sem a chave, o fim da guerra vale para toda IA o que as forças dela compram em um ano, ganhando ou perdendo. A que
acabou de declarar guerra assinava a paz simples no dia seguinte, e pagava por ela.

Com a chave (`war::will`), a resposta depende de como o país está na guerra:

| como está | o que assina |
|---|---|
| quer sair: governo caído, apoio à guerra abaixo de 300 ou poder de combate abaixo de um terço do inimigo | como sem a chave: o fim da guerra entra na conta |
| foi atacado e não ocupa terra do inimigo | a paz sem perda; o fim da guerra não paga concessão |
| atacou, ou ocupa terra do inimigo | só o que lhe dá algo, ou a exigência da guerra (inteira ou a parte) |
| atacou ou ocupa, e nenhum lado toma terra há 52 semanas | a paz sem perda |

- **Terra:** quem não quer sair não a entrega de graça. A terra que está à venda em paz (as colônias, com
  `land_price`) tem o mesmo preço em guerra, e a IA assina se a troca pagar por ela. A que não está à venda ela
  recusa pelo termo "Território", que a mesa mostra. Quem já quer sair cede como antes, sem preço.
- **Terra recebida** é ganho para quem atacou ou ocupa, mesmo fora da exigência, se nada mais no tratado lhe custar.
- **O país inteiro:** a IA cansada de um só pedido, a união, oferecia a si mesma. Com a chave, só o governo caído a
  oferece; o que ainda está de pé luta até cair.
- **Sem terra tomada há 52 semanas:** os líderes dos dois lados estão em guerra há pelo menos isso, e as regiões que um
  tomou do outro nesse prazo, e ainda ocupa, têm menos de 1 % da população de cada dono (`still_weeks` e
  `still_share`, em `data/military/war.ron`). **Os dois números são valores de projeto, sem fonte.** A terra retomada
  pelo dono não deixa registro e não conta. O prazo só muda a resposta a uma proposta: não faz ninguém pedir a paz.
- **Fora da regra:** guerras coloniais e civis, que têm as suas (`war::colonial`).
- **Medida (30/12/2026):** 40 anos do `play` sem jogador, sem e com a chave, têm as mesmas três guerras não coloniais.
  China × Japão de 1952 e 1957 terminam nos mesmos dias. China × Tibete, de 1941, passa de 50 para 134 dias: o Tibete
  só cede depois que o governo dele cai. Nenhuma acaba pelo prazo de 52 semanas. Três guerras servem para não haver
  estrago, não para calibrar.
- **Brasil × Uruguai, no `play`:** invadido, o Uruguai aceita a paz sem perda a qualquer momento e recusa pagar por ela
  enquanto o governo está de pé. Ocupado e com o gabinete caído, assina o que assinava sem a chave.
- **Para a tela:** `war::will::reading` diz como o país está, de que lado, e o apoio à guerra que a regra leu.

### A terra cedida na paz (chave `land_price_in_war`)

Sem a chave, o governo que quer sair da guerra assina a cessão de qualquer terra, menos a do último estado: a França com
o apoio à guerra em 29 % entregava 73 dos seus 74 estados sem um só ocupado.

Com a chave (`war::ceded`), que precisa de `war_will` e `land_price`:

| situação de quem cede | terra |
|---|---|
| primeira semana de guerra, sem o apoio ainda calculado | nenhuma: responde como quem resiste |
| não quer sair da guerra | a regra de "Quem ainda quer a guerra", acima |
| quer sair, e o governo está de pé | sem preço, o que o inimigo ocupa ou reivindica (`claims.ron`, no prazo); o resto tem preço |
| governo caído | toda a que lhe pedirem |

- **O preço** é uma parte do valor que o estado adiciona em um ano: `piso + (cheio − piso) × apoio × (1 − parte da
  população ocupada)`. Cai aos poucos e nunca chega a zero. Colônia custa uma fração disso.
- **O teto:** o fim da guerra, sozinho, nunca paga mais que `share × (apoio perdido)²` da terra do país. Sem o teto, o
  custo das forças decidia: ele vai de 2 % (Bolívia) a 39 % (Estados Unidos) do que o país adiciona em um ano, e a França
  em 29,9 % de apoio cedia 70 dos 74 estados. O alvo é o país no fim das forças ceder perto de um oitavo da terra, como a
  Alemanha em 1919.
- Os quatro números estão em `data/military/war.ron` (`support.land`) e são **valores de projeto, sem fonte**.
- **O que paga por ela** é o fim da guerra (um ano do que as forças compram) e o que mais houver no acordo, inclusive
  um pagamento.
- **A contraproposta** tira os estados mais baratos que bastam para fechar a conta e mantém o resto.
- **A própria oferta** segue valendo: o país assina o que ele mesmo propôs.
- **A exigência da guerra** não livra a terra do preço: senão bastaria exigir o país inteiro ao declarar.
- **Medida** (`land_in_war`, relatórios `--ignored`; perfil `play`, mundo de 1925, sem nada ocupado nem reivindicado).
  Parte da terra do país, em valor, que o governo que quer sair cede só pelo fim da guerra:

  | quem cede (a quem) | primeira semana e 60 % de apoio | 29,9 % | 20 % | 11 % | caído |
  |---|---|---|---|---|---|
  | Brasil (Uruguai) | 0 | 5,8 % | 9,2 % | 11,4 % | tudo |
  | Bolívia (Paraguai), um estado só | 0 | 0 | 0 | 0 | tudo |
  | França (Alemanha) | 0 | 8,5 % | 9,4 % | 12,6 % | tudo |
  | Polônia (União Soviética) | 0 | 4,7 % | 7,4 % | 10,4 % | tudo |
  | China (Japão) | 0 | 5,4 % | 7,7 % | 10,1 % | tudo |
  | Estados Unidos (México) | 0 | 6,8 % | 10,0 % | 13,2 % | tudo |

  Com um quarto da população ocupado, a parte cedida além do ocupado fica igual ou sobe até 3 pontos. As mesmas seis
  guerras entre países da IA acabam no mesmo dia e com a mesma terra com e sem a chave.
- **Para a tela:** `war::ceded::priced` dá cada estado com o preço; a mesa diz qual ele não cede, que não está ocupado
  nem reivindicado, e quanto é o apoio à guerra.

### À vista até onde o caixa vai (PG1, chave `payment_within_cash`, desligada)

Decisão do dono em 2026-12-23: PG1 = B e PG1a.

- **O problema:** `treaty_exec::queue` tira o valor inteiro do Tesouro na assinatura. Antes dela a
  mesa só confere o teto do catálogo (`limit_violations`). Um país sem caixa assina assim mesmo, e a
  conta vira títulos, cortes de compras e calote.
- **A regra** (`treaty_table::at_sight`, `unpaid`): o que um país paga à vista num tratado vai até o
  **caixa** do Tesouro (zero se estiver no vermelho) mais o **crédito**, um ano do déficit que a regra
  do orçamento admite: `5 % do PIB × (1 − dívida / 150 % do PIB)`. Os dois números são os de
  `econ::money` (`DEFICIT_TARGET`, `DEBT_LIMIT`); nenhum valor novo.
- **Conta-se o tratado inteiro:** a soma das cláusulas de pagamento de quem paga, repartida entre
  pagadores e recebedores como `treaty_exec::settle` reparte.
- **A IA que paga** oferece o que consegue pagar, se o resto do tratado ainda lhe servir; senão recusa
  pelo termo "Dinheiro".
- **Se o caixa sumiu depois do envio,** a assinatura falha e nada se move.
- **Em guerra** (PG1a), o que se paga a um inimigo não conta.
- **Fora da regra, de propósito:** o freio dos juros e o teto de déficit fixado pelo governo, que a
  regra do orçamento também lê. A decisão só fala da dívida.
- **A exigência aceita numa crise** não passa pela mesa e tem regra própria, logo abaixo (PG1b).
- **Para a tela:** `at_sight` dá caixa e crédito separados; `unpaid` dá quem não consegue pagar e quanto
  falta. A mesa (`treaty_view::weigh`) mostra em cada cláusula de pagamento até onde cada pagador vai,
  avisa quando passa, segura o envio e oferece "Passar o que falta para dívida" (a dívida nasce com os
  termos iniciais do editor). A proposta recebida que não dá para pagar à vista não se aceita como está.

### Exigência de crise: à vista até o limite, o resto em dívida (PG1b, chave `demand_rest_as_debt`, desligada)

Decisão do dono em 2026-12-23: PG1b = A.

- **O problema:** a exigência aceita numa crise vai direto a `treaty_exec::settle`, sem a mesa. O valor
  inteiro sai do Tesouro na hora, e recusar por falta de caixa não serve: quem cede já escolheu pagar.
- **A regra** (`treaty_table::rest_as_debt`): cada pagamento sai à vista até o limite da PG1
  (`at_sight`: caixa mais um ano do déficit admitido). O que falta vira dívida com quem exigiu: **20
  anos, parcela igual, 5 % ao ano**, em valor de referência, sem carência. Prazo e juro são escolha do
  dono.
- **Duas exigências aceitas na mesma semana** dividem o mesmo limite.
- **Entre países em guerra** o pagamento continua inteiro, como na PG1a.
- **Chave própria:** vale com ou sem `payment_within_cash`.
- **O que não mudou:** a IA decide se cede pelo valor exigido, à vista ou não. O juro da dívida não entra
  nessa conta.
- **Para a tela:** o acordo da crise leva a dívida como qualquer outro; quem exige ainda não vê, antes de
  exigir, quanto receberia à vista.

### O preço da terra (RV3, passo 2, chave `land_price`, desligada, junto com `land_not_for_sale`)

Decisões RV3a e RV3b do dono em 2026-12-23. Dados em `data/diplomacy/land_sales.ron`.

- **O que está à venda:** as colônias, mais o Alasca e o Havaí, que eram territórios e não estados da
  União. Ficam fora:
  - os 18 estados que são mandato da Liga das Nações. É regra nossa, apoiada no artigo 22 do Pacto e no
    artigo 5 do mandato da Palestina; não lemos cláusula igual para cada um dos outros;
  - Kwantung, Weihaiwei e Guangzhouwan, arrendados da China;
  - Argel, Orã e Constantina, departamentos da França. O sul da Argélia está à venda.
- **O preço** (`treaty_table::land_worth`): 20 anos do valor que as fábricas, minas e fazendas do estado
  adicionam, a preço de base. Os 20 anos são um **valor de desenho**: a perpetuidade aos 5 % com que a
  mesa desconta promessas. Não há fonte para o tamanho.
- **A conta:** quem cede perde o preço e quem recebe ganha o mesmo, no termo "Território". A IA vende
  acima do preço e compra abaixo dele.
- **A contraproposta:** a IA que vende por menos pede o que falta para o preço, com a terra ainda no
  tratado. A IA que compra por mais oferece o preço.
- **Em guerra entre as partes,** nada disso conta: a paz toma terra como antes.
- **Só liga depois do limite do pagamento à vista** (PG1): sem ele, a compra é paga com dinheiro que o
  Tesouro não tem.
- **Sem produto, não está à venda.** O preço de uma terra que não produz nada daria zero, e ela sairia
  de graça. Na partida de 1925 são 23 dos estados da lista, sem habitante no jogo,
  quase todos ilhas, alguns de valor estratégico: Bermudas, Gibraltar, Guam, Santa Helena, Maldivas,
  Seicheles, Polinésia Francesa, Wallis e Futuna, Terras Austrais Francesas, Clipperton, Ilhas do Mar de Coral, Ashmore e Cartier, Norfolk,
  Heard e McDonald, Cook, Niue, Pitcairn, Gilbert e Ellice, Bouvet, Ilhas Christmas e Cocos,
  Chagos, Spratly e Ilhas Menores dos Estados Unidos.

### A IA que propõe compra e venda (RV3c, mesma chave, com `negotiation`)

Módulo `land_offers`. O dono pediu em 2026-12-23 que a IA também proponha, principalmente nos casos
históricos. A proposta chega à mesa como qualquer outra, com 4 semanas de prazo.

- **Os casos históricos** (`cases` de `land_sales.ron`). A IA do comprador propõe uma vez, no mês do
  caso, ao preço da terra. Vale se os dois países existem, estão em paz entre si e o vendedor ainda tem
  a terra. O caso dá a proposta, não a resposta. Na história, nenhuma das três ofertas foi aceita:

  | Mês | Comprador | Vendedor | Terra | Pagamento | Fonte |
  |---|---|---|---|---|---|
  | out. 1929 | Estados Unidos | Reino Unido | Honduras Britânica e Trinidad (Bermudas não têm produto) | abatimento da dívida de guerra | Hoover, *Memoirs*, v. 2, p. 345-346 |
  | set. 1936 | Guatemala | Reino Unido | Honduras Britânica | à vista | FRUS 1937, v. V, doc. 143 |
  | dez. 1946 | Estados Unidos | Dinamarca | Groenlândia | à vista | FRUS 1947, v. III, doc. 414, nota |

  O mês de 1936 é o da nota que conta a oferta como já recusada. A compra das Falklands, de 1953, fica
  fora até haver fonte com página.
- **Fora dos casos,** em janeiro, na vez de cada país:
  - quem está em atraso com outro governo oferece terra ao maior credor: a mais barata que cobre o
    atraso, ou a mais cara que tem;
  - senão, quem tem reivindicação aberta (`claims.ron`) sobre terra à venda propõe comprá-la Com
    `claim_waits_treaty`, só a partir do ano em que pode exigi-la.
- **Os freios são valores de desenho.** Um país tem a sua vez a cada 5 anos, e a mesma terra volta no
  máximo a cada 10. O jogador recebe no máximo uma oferta de terra por ano; o caso histórico passa na
  frente. Os freios saem do calendário, e o save não ganha campo.
- **Só terra própria.** A IA nunca oferece terra de aliado ou de súdito.
- **Só com quem pode pagar.** Com `payment_within_cash`, a IA não propõe uma venda à vista maior que o
  caixa e o crédito de quem compra. Medido no mundo de 1925: com esse limite, a proposta de 1936 não
  aparece, porque Honduras Britânica custa cerca de metade do PIB anual da Guatemala. A de 1946 aparece,
  e a de 1929 também, porque é paga com abatimento de dívida. O pagamento financiado (PG1b) pode trazer
  a de 1936 de volta.
- **Entre duas IAs** (RV3d, decisão do dono em 2026-12-23; `land_offers::ai_sells_to_ai`): o preço
  cheio não basta, e o vendedor só vende se está em atraso com outro governo. Com o jogador, o preço
  basta.

### Feito: os limites de cada parâmetro

- **Onde:** `limits` de cada cláusula em `clauses.ron`, com parâmetro, unidade (`ShareOfGdp`,
  `ShareOfGdpYearly`, `Fraction`, `Years`), mínimo, máximo e passo. Todos são escolhas de desenho
  anotadas:
  - pagamento até 2 PIBs anuais de quem dá;
  - tributo até 20 % do PIB por ano;
  - principal da dívida até 3 PIBs, juro de 0 a 15 %, prazo de 1 a 99 anos;
  - frações (parte adiável, parcela assumida, teto e margem de tarifa) de 0 a 1.
- **Base do PIB:** a parte em PIB é do lado que dá, somado entre os seus membros, no ano da
  proposta.
- **Leitura:** `treaty::params(kind)` dá os parâmetros numéricos de uma cláusula, e
  `treaty::limit_violations(cat, proposta, pib)` dá os que estão fora do limite. O editor da tela usa
  as mesmas duas funções.
- **Na mesa:** a proposta fora do limite fecha como `Failed`, com o motivo, e não é cumprida.

### Feito: as uniões aduaneiras e as tarifas dos acordos, para o comércio

- `TreatyState::customs_unions(siglas, data)`: os pares ligados por uma união aduaneira de acordo
  em vigor na data, nos dois sentidos, em ordem e sem repetir. Uma união de várias partes entra
  com todos os pares entre os membros. Só conta a cláusula com o `until` ainda não passado. Uma
  quebra entre dois membros tira só o par deles (9.2 por par); os outros membros mantêm a união.
- `TreatyState::customs_union_seniors(siglas, data)`: quem lidera cada união, `(membro, sênior)`
  (a Suíça para Liechtenstein, a França para Mônaco e o Sarre).
- `TreatyState::tariff_relations(siglas, data)`: as relações de tarifa dos acordos em vigor
  (união nos dois sentidos, preferência e teto de quem dá para quem recebe), na forma de
  `TariffRelation` do comércio. A tarifa congelada (`TariffCap { rate: None }`) trata todos os
  parceiros igualmente e não entra.
- **Fonte única** (decisão do orquestrador): o comércio troca `diplomacy.ron` por esses leitores
  quando `treaties_in_force` estiver ligada. Com os dados de 1925, na data de início, a lista é
  idêntica à que o comércio lia do arquivo (teste
  `the_unions_of_1925_are_the_pairs_of_the_diplomacy_file`).
- **Dado de 1925:** a união do Sarre com a França ganhou o `until` na própria cláusula
  (1935-03-01, os quinze anos de Versalhes, art. 49), porque os acordos não copiam o fim do
  tratado.

### Preferência de tarifa entre quem tem vínculo (chave `tariff_offers`, desligada)

Precisa de `negotiation`, `treaties_in_force` e `trade_by_pair`. Código em
`crates/bf-sim/src/preference.rs`, números em `data/diplomacy/preference.ron` (todos valores de
desenho, a medir). Não guarda nada novo no save: a memória são os acordos.

**O que a cláusula de tarifa vale na mesa.** A linha "comércio" da conta passa a ter valor na
preferência, no teto de tarifa e na união aduaneira, para a IA e para o jogador:

- Quem recebe o desconto vende mais, pela mesma elasticidade do comércio por par (`trade.sigma`),
  sobre o comércio do último ano cheio. Conta 30 % desse a mais como ganho.
- Quem dá o desconto perde o que as próprias fábricas deixam de vender (30 % do valor). Se a tarifa é
  cobrada (`customs_duties`), perde também a receita.
- O total é o valor presente pelos anos do prazo. Cada cláusula é avaliada sozinha.
- A conta não vê a demora do comércio em mudar de parceiro, nem o ganho de quem compra mais barato.

**Quem oferece.** Em janeiro (dia 7), cada súdito cujo vínculo aceita a cláusula (domínio e colônia da
Coroa, `bundles` de `clauses.ron`) e o país que manda nele. Condições:

1. um dos dois cobra 10 % ou mais;
2. não há preferência nem união entre eles, nem guerra, nem pontos de tarifa que um tenha posto contra
   o outro (a pressão de `pressure.rs`);
3. a margem é a mesma nos dois sentidos: metade da tarifa mais baixa, em pontos inteiros,
   e de três pontos para cima;
4. os dois ganham na conta.

Com a mesma margem nos dois sentidos, os dois só ganham quando o comércio entre eles é quase
equilibrado: quem vende bem menos do que compra perde mais em fábrica própria do que ganha em
exportação, e recusa.

O acordo dura cinco anos e pode ser assinado de novo no janeiro em que acaba. Sair do vínculo não o
encerra. O jogador recebe a proposta na mesa e pode propor a dele. Com o Reino Unido em livre
comércio (2 %), a margem possível seria de um ponto, e não há proposta: a regra só age depois que
ele sobe a tarifa.

### O prazo previsto

Atrás de `treaty_terms` (desligada; precisa de `treaties_in_force`). O acordo de 1925 acaba na data
que já estava marcada ou prometida em 1/1/1925 (`term_end` em `diplomacy.ron`), copiada para o
`until` de cada cláusula na criação do mundo. No dia 2 de cada mês, o acordo em que todas as
cláusulas já venceram vai para `ended`, sem quebra e sem perda de reputação. Vale também para o
acordo assinado em jogo. O fim que a história só decidiu depois (`until` do tratado) continua
sendo referência, não roteiro.

| Acordo | Fim previsto em 1/1/1925 | De onde vem | Fim na história |
|---|---|---|---|
| Ocupação da Nicarágua | 31/1/1925 (dia: estimativa) | nota dos EUA de 14/11/1923, citada em FRUS 1925, v. II, doc. 473 | 3/8/1925, prorrogada em 14/1/1925 |
| Ocupação do Ruhr | 16/8/1925 (contado da assinatura: estimativa) | Plano Dawes: tropas fora em um ano | 25/8/1925 |
| Ocupação da Renânia | 10/1/1935 | Versalhes, arts. 428 e 429: quinze anos | 30/6/1930, acertada na Haia em 1929 |
| União aduaneira do Sarre | 1/3/1935, já na cláusula | Versalhes, art. 49 | 1/3/1935 |

Ficam sem prazo, porque não se achou um fim previsto em 1925: Tratado de Darin (substituído em
1927), Cuba (1934), Panamá (1939) e Egito (1936). O Tratado Naval de Washington também fica: o texto
sobre a duração não foi lido. O tratado Anglo-Iraquiano é vínculo de `countries.ron`, sem cláusula,
e não vira acordo.

Um acordo em vigor aproxima as partes (`relations.rs`); quando ele acaba, a hostilidade entre elas
pode subir. Alemanha e potências da Renânia continuam ligadas por Versalhes; Nicarágua e EUA não têm
outro acordo no dado.

### Assinado antes de 1925

Atrás de `signed_treaties_enter` (desligada; precisa de `treaties_in_force`). O tratado de
`diplomacy.ron` assinado até 1/1/1925 e que ainda não valia vira acordo na sua data, no passo
mensal seguinte (dia 2). É um só: o das Nove Potências, assinado em 6/2/1922 e em vigor em
5/8/1925. Os assinados depois (Locarno, Berlim, Neutralidade Soviético-Turca) não entram: dependem
do rumo que o jogo tomou.

**A cláusula das Nove Potências foi corrigida no dado.** Estava como garantia de fronteira, que
chamaria sete potências à guerra se a oitava atacasse a China. O texto não promete isso: no art. I
as potências respeitam a soberania e a integridade da China, e o art. VII prevê comunicação
franca entre as potências interessadas. Agora são não agressão das oito à China e consulta, que o
jogo abre a todas as partes. A potência que atacar a China quebra
o tratado, e ninguém é chamado. A porta aberta continua como estava, sem efeito.

### Os degraus da anuidade

Atrás de `annuity_steps` (desligada). O tratado que já tinha marcado pagamentos diferentes para os
anos seguintes (`schedules` em `war_debts.ron`) muda a anuidade das suas linhas no passo mensal
depois da data (dia 2). No cenário é só o Plano Dawes, em bilhões de marcos-ouro, com o ano do
plano começando em 1º de setembro:

| A partir de | Anuidade |
|---|---:|
| 1/9/1924 | 1,00 |
| 1/9/1925 | 1,22 |
| 1/9/1926 | 1,20 |
| 1/9/1927 | 1,75 |
| 1/9/1928 | 2,50 |

Cada credor recebe a sua parte (Spa). A linha cuja anuidade um acordo mudou saiu do calendário e
não anda mais; uma moratória que deixa a anuidade como estava não a tira. O degrau acha a sua linha
pelo número dela no livro: duas linhas que passem a pagar o mesmo não trocam de calendário, e a
linha segue nele quando um país anexado passa o crédito a outro.

O que fica de fora:

- a variação de até 250 milhões no terceiro e no quarto ano e o suplemento do quinto pelo índice de
  prosperidade;
- quem paga: no plano, parte vem das ferrovias, da indústria e, no primeiro ano, do empréstimo
  externo; no jogo, tudo sai do Tesouro;
- as anuidades incluem os exércitos de ocupação e as comissões de controle. O jogo não os separa;
- com juro zero, a anuidade cheia quita os 50 bilhões bem antes dos 50 anos do prazo;
- a conta do credor na mesa só vê os degraus que faltam com `debt_worth_by_flow`; sem ela, até
  setembro de 1928, uma revisão lhe parece melhor do que é.

### Quanto vale a dívida

#### Dívida nova na mesa

Com `debt_offer_terms`, em prova, quem dá e quem recebe avaliam as parcelas nas datas em que
podem ser cobradas. A carência conta dentro do prazo, sem juros nem amortização. Uma dívida
de dez anos assinada em 1925 com cinco de carência começa a pagar em 1930 e tem 1934 como
último ano de cobrança. O livro usa o ano da assinatura mesmo antes da primeira semana de
serviço. Continuam valendo a erosão pela inflação e as regras de calote.

A conta mantém a receita semanal média e o câmbio real de hoje. O teto de cada linha é a
fração dessa receita convertida em moeda de referência, multiplicada por 52 para comparar
com a parcela anual. Se houver vários países na cláusula, a parcela se divide entre os
pares de devedor e credor antes de aplicar o teto. Um país ainda sem receita não tem como
prometer uma transferência sob teto. A reputação continua pesando na confiança do credor.

Nos empréstimos entre governos, o teto também limita o fluxo usado para pedir outra taxa.
Cada lado conserva a taxa de desconto que já usava. Sem a chave, a dívida comum vale a
parcela cheia pelo número de anos pagantes, descontada desde o primeiro ano. O empréstimo
já contava o adiamento. A revisão de uma dívida anterior continua na regra abaixo.

#### Revisão de dívida

Atrás de `debt_worth_by_flow` (desligada). Na mesa, a revisão (`revise_debt`) vale a diferença entre
o que o livro pagaria com os termos novos e o que pagaria sem eles, trazida a hoje pela taxa da mesa
(5 % ao ano). A previsão (`debt_worth.rs`) segue as regras que o próprio jogo aplica:

- a linha paga a anuidade até acabar o principal ou o prazo, o que vier antes;
- contam as anuidades que o tratado já marcou (`annuity_steps`) e a pausa em vigor;
- **calote:** no ano em que o serviço em moeda estrangeira passa de 30 % da receita, metade de cada
  linha se perde, e de novo no ano seguinte se ainda passar. É um degrau, não uma chance: abaixo do
  limite, o credor espera receber tudo.

Desligada, a conta é a anuidade de hoje vezes os anos que faltam. O principal não entra, embora o
livro pare de cobrar quando ele acaba.

**O que decorre disso:** longe do limite, todo alívio é perda para o credor, e a IA recusa. Além do
limite, uma anuidade menor que evita o calote vale mais do que a dívida cheia.

O que a previsão não vê: crescimento, inflação, empréstimos novos, teto de transferência e os outros
dois calotes (Tesouro vazio e juro que passa de metade da receita). A receita fica como está hoje.

### Empréstimo entre governos

Uma dívida é **empréstimo** quando, na mesma proposta, o credor paga à vista ao devedor mais do que
recebe dele, há um só país de cada lado e os dois não estão em guerra. Indenização, reparação, compra
a prazo e tributo em troca de dinheiro seguem a conta comum. A conta está em `loan.rs`, com os números
de `loan` em `clauses.ron` (VALOR DE PROJETO).

- **Quem empresta** traz a hoje o que o livro vai pagar (`debt_worth.rs`, com as outras dívidas do
  devedor e o calote previsto) pelo juro que o mercado cobra dele mesmo mais a perda esperada:
  10 % de chance de calote por ano para cada calote ainda lembrado, até dois, vezes a metade que um
  calote apaga. Com dois calotes na memória, são 10 pontos sobre o próprio juro.
- **Quem toma** conta o que vai pagar pelo juro que o mercado lhe cobraria: aceita até ele.
- **A carência conta na data:** a parcela vale pelo ano em que vence. O livro também a cumpre desde
  a assinatura; antes, uma dívida nova a ignorava.
- **Ninguém empresta**, a juro nenhum, a quem está fora do mercado, gasta mais de 30 % da receita com
  o serviço em moeda estrangeira ou mais da metade com juros (os limites do calote em
  `econ::money`). A exceção é o acordo que também revê dívidas do devedor e o deixa pagando menos por
  ano do que hoje; uma pausa não conta como menos.
- **A contraproposta muda só o juro:** o menor que serve a quem empresta, o maior que serve a quem
  toma, de meio em meio ponto. Acima do que a mesa permite (15 %), é recusa, e a tela diz o juro. Quem
  não tem todo o dinheiro oferece o que tem, com a dívida reduzida na mesma proporção.

O que fica de fora: a inflação mundial, que corrói a dívida em ouro, não é prevista; o teto de
transferência e o penhor não mudam o preço. A IA ainda não propõe empréstimo, por isso não há chave.

### Cláusula que não muda nada

Uma cláusula que deixaria tudo como já está entre os dois não entra na mesa, venha do jogador ou da
IA (`empty_clause.rs`). Ela não muda nada quando:

- é preferência ou teto de tarifa e há **união aduaneira** entre os dois, em vigor ou na mesma
  proposta: a tarifa já é zero;
- é preferência ou teto e a **tarifa de hoje** já não passa do que ela deixaria;
- um **acordo em vigor já diz o mesmo**, com os mesmos números, por prazo igual ou maior. Um prazo
  mais longo estende o que existe, e aí a cláusula vale;
- outra cláusula da mesma proposta já a diz.

A cláusula que liga mais de dois países só sai se não mudar nada em par nenhum. O que acontece uma vez
(pagar, ceder, reconhecer dívida), o tributo e a margem de preferência podem se repetir: dois tributos
se pagam, duas margens se somam. Entre países em guerra, os acordos de antes não contam, porque a paz reescreve tudo.

Se a união cobre uma cláusula entre dois países é uma pergunta só, `empty_clause::covered_by_union`:
a mesa, a conta (`preference.rs`) e as telas a usam. Na conta, a preferência coberta vale zero, e a
união sozinha conta a tarifa inteira.

- **O jogador** vê o motivo na linha da cláusula, com as saídas: retirar, estender o prazo ou abrir o
  acordo que já existe. A lista de cláusulas mostra as que não teriam efeito. Se a proposta ficar
  vazia de efeito enquanto espera, volta com o motivo e nada é assinado.
- **A IA** propõe sem a cláusula vazia; se não sobra nada, não propõe.
- **A união que entra no rascunho** tira dele a preferência e o teto que cobre, e a tela diz por quê.
- **Preferência anterior à união** continua no acordo, sem efeito enquanto a união durar, e volta a
  valer se a união acabar. A tela o diz ao propor a união. Nada disso é gravado: sai dos acordos em
  vigor. Acordos já assinados não mudam ao abrir um save.

O que fica de fora: um teto acima da tarifa de hoje, que seria só garantia contra um aumento futuro,
conta como cláusula sem efeito.

### O alívio com perda pequena

Decisão do dono de 2026-12-26 (AD4 = B). Atrás de `relief_small_loss` (desligada); precisa de
`debt_worth_by_flow`. O credor sem jogador aceita uma revisão que lhe custe até 10 % do que a dívida
vale, se o devedor:

- gasta mais de 10 % da receita com o serviço em moeda estrangeira; ou
- está em pânico: a confiança dos investidores ou dos bancos em −600 ou menos.

Isso vale uma vez a cada cinco anos por dívida; no pânico, o prazo não conta. Os números são VALOR DE
PROJETO (`relief` em `clauses.ron`). Os 10 % foram escolhidos já conhecendo a perda da moratória de
1931 (4,8 %) e a de um acordo parecido com o plano Young (7,8 %), pela conta do jogo: que os dois
passem não confirma a regra. O saldo final de Lausanne (perda de 90 %) não passa.

- **Só a perda da revisão entra (`debt_relief::tolerated`).** O que o credor dá em outras cláusulas
  continua pesando inteiro. A tolerância é somada na resposta, não na conta: a tela mostra a perda.
- **A memória é o próprio acordo.** Com a chave ligada, a cláusula `revise_debt` fica no acordo
  assinado, que dura cinco anos quando só trata disso. Qualquer revisão da mesma dívida conta, também
  a que o credor aceitou sem perder. O save não muda.

O que fica de fora: o credor não pesa o que perderia se o devedor quebrasse (AD4 = C, para depois).

### A IA que pede alívio

Decisão do dono de 2026-12-26 (AD1 = B: também pede quem paga em dia, com serviço alto). Atrás de
`debtor_asks_relief` (desligada); precisa de `negotiation` e `relief_small_loss`. Módulo
`relief_ask`, passo mensal, antes das respostas da semana. O devedor sem jogador pede a cada credor:

- **em pânico, em qualquer mês:** um ano sem pagar, com o resto da dívida igual;
- **com serviço alto, em janeiro:** anuidade menor, pelo prazo que paga o principal (até 99 anos). O
  corte é o menor que traz o serviço de volta a 10 % da receita; se for demais para o credor, o maior
  que ele aceitaria.

Só vai à mesa o que a conta do próprio credor aceitaria. Isso vale também quando o credor é o jogador:
ele recebe o pedido e pode recusar. Não há pedido novo para uma dívida já suspensa, com outro pedido na
mesa ou recusado há menos de seis meses, nem entre países em guerra.

- **Atraso sozinho não é motivo:** o credor só aceita perder com quem tem serviço alto ou está em pânico.
- **A pausa acaba com o ano civil**, porque é assim que o livro suspende a linha, mas o credor a pesa
  como um ano inteiro. Quem segue em pânico pede de novo em janeiro.

### A fazer: a paz entre coalizões na mesa

A paz da guerra terrestre (#206) já sai pela mesa (`a_peace_signed_at_the_table_ends_the_war`).
A guerra lê a proposta assinada entre os **líderes** dos dois lados, e a paz em separado de um
aliado fica para depois. Para uma paz com vários de cada lado (Versalhes, Saint-Germain, Paris
de 1947), a mesa precisa de cinco coisas:

1. **Quem responde:** hoje a proposta tem um só `to`, e só ele responde. Numa paz entre
   coalizões, cada país do outro lado responde, e a proposta só é assinada quando todos aceitam
   (o tratado de Versalhes foi assinado por cada aliado). Recusa ou contraproposta de um membro
   devolve a mesa ao proponente.
2. **A conta de cada membro:** `evaluate` já conta cada parte pelas linhas que lhe tocam, e a
   reparação dividida pelos pares (`settle` divide por `n`). Falta a mesa somar a resposta de
   todos.
3. **Cessão com vários lados:** a ponte recusa cessão ou união com mais de um dador ou recebedor.
   Numa paz de coalizão cada cessão precisa nomear o país (`Side::Parties([..])` com um só país
   de cada lado), e a tela tem de obrigar isso.
4. **A paz em separado:** um membro que assina sozinho com o inimigo sai da guerra. A guerra
   (`war::fight`) precisa ler a proposta assinada entre quaisquer membros dos dois lados, e não
   só entre os líderes, e tirar da guerra quem assinou. Se a coalizão tinha uma cláusula de não
   paz em separado (o Pacto de Londres de 1914), a paz em separado é quebra dela.
5. **A cláusula de não paz em separado:** a cláusula não existe no catálogo. Seria uma cláusula
   contínua, de segurança, entre aliados: quem assina sozinho a quebra.

Nada disso muda o hash enquanto `negotiation` e `war` estiverem desligadas. É uma fatia própria,
com a guerra.

### A paz entre coalizões (FN9, chave `coalition_peace`, desligada)

Decisão do dono em 2026-12-03 ("recomendadas"): o fim do custo da guerra entra em qualquer
proposta, e cada membro aceita a sua parte. Código em `war::support::coalition` e
`treaty_table::week_full`; valor em `data/military/war.ron`, `support.end_years` (VALOR DE
PROJETO). Precisa de `war` e `negotiation`.
- **A proposta das duas coalizões:**
  - O líder que perde propõe pelo seu lado inteiro: todo membro de cada lado da guerra vira
    parte.
  - Cada cláusula da exigência passa a nomear o líder que a dá ou recebe
    (`Side::Parties([líder])`), e a ponte segue recebendo cessões com um só país de cada lado
    (item 3 acima).
  - Um membro que nenhuma cláusula nomeia só ganha o fim da guerra.
  - Guerra com um país de cada lado: a proposta é a de antes.
- **Cada membro responde:** a proposta aceita pelo destinatário só é assinada quando todo
  membro do lado dele sem jogador aceita a sua parte pela própria conta. A recusa de um vale
  como recusa da proposta, com o termo que mais pesou para ele (item 1 e item 2 acima).
- **O fim da guerra na conta:**
  - Na proposta com um inimigo, a conta da IA soma o custo das suas forças por `end_years`
    milésimos de ano (1.000: um ano), a preço da semana (`war::third::forces_cost_year`).
  - Vale para qualquer proposta, não só para a própria exigência (pendência do IA14 em
    `ai.pt-BR.md`).
- **A paz assinada** entre os líderes acaba a guerra de todos os membros, como antes.
- **A tela** (`bf-client`, `treaty_view::members` e "A paz das duas coalizões" na proposta
  recebida). Na proposta de paz das duas coalizões, a mesa mostra, membro por membro, de cada
  lado:
  - a sua parte: as cláusulas que o nomeiam, ou "só o fim da guerra";
  - a conta dele, já com o fim da guerra, e quanto o fim da guerra vale;
  - para cada membro do lado do jogador sem jogador, se aceita a sua parte. Se recusa, a tela
    mostra o termo que mais pesou e avisa que a paz não é assinada.
  - As colunas "dá" passam a ler o lado inteiro ("O lado da França dá"). A proposta que já
    traz o lado do jogador como lado A não é mais invertida. Antes, a cláusula de um membro
    (`Side::Parties`) caía na coluna errada.
  - Prints 431 (`tests/shots_coalition_peace.rs`). Teste de layout e do leitor em
    `tests/coalition_peace_layout.rs`: França e Bélgica contra a Tchecoslováquia, com a Bélgica
    pagando três vezes o que o fim da guerra lhe vale, por isso ela recusa.
- **Fica para depois:**
  - a paz em separado (item 4) e a cláusula de não paz em separado (item 5);
  - a resposta de um membro jogador que não é o destinatário (a tela pede a resposta dele; hoje
    só os membros sem jogador respondem).

**Medida** (`tests/coalition_peace.rs`; França e Bélgica contra a Tchecoslováquia em fevereiro de
1925):
- **O fim da guerra:** vale 9,84 bilhões para a França e 2,00 bilhões para a Bélgica, contra 0
  para a Grã-Bretanha em paz.
  - A França pagando 1.000 para sair: recusado sem a chave, assinado com ela.
- **Cada membro:**
  - A paz das duas coalizões é assinada; a Bélgica, que nenhuma cláusula nomeia, aceita pelo
    fim da guerra.
  - Com a Bélgica pagando três vezes o que o fim da guerra lhe vale, ela recusa, e a proposta
    não é assinada, embora a França aceite.
- **O pedido de paz:** com `ai_peace`, a Tchecoslováquia pede a paz antes de maio de 1925 e a
  guerra acaba nas duas rodadas.
  - Sem a chave, a proposta tem só a França do outro lado.
  - Com a chave, tem a França e a Bélgica.

### A fazer: a IA recusa a própria vitória (pendência do thread dos tratados, aberta pela guerra)

A IA avalia a proposta de paz só pela conta da cláusula (`treaty_table::respond`, que chama
`account`), sem olhar a guerra que ela própria está fazendo pela mesma exigência. Por isso pode
recusar exatamente a vitória pela qual luta.
- **Caso reproduzível** (`crates/bf-sim/tests/war_colonial.rs`, com o contorno desligado):
  1. A Argélia se revolta contra a França em 1925.
  2. O Saara (`DZA-SUD`) proclama.
  3. O apoio do país novo cai abaixo de 300, e ele propõe à França a `Union`, que é a exigência
     da própria guerra.
  4. A conta da França dá a união do Saara como negativa: a soberania e o custo de uma região
     pobre. A resposta é `Refused(None)`.
  5. A recusa entra no período de espera, e a guerra não acaba.
- **Contorno no #241:** na guerra colonial, a rendição da colônia executa a demanda direto por
  `treaty_exec`, sem passar pela mesa. Na guerra comum o defeito continua.
- **Correção proposta, para o thread dos tratados:** a parte que declarou aceita a sua demanda, ou
  uma parte dela (`part_of`), quando a recebe como paz da guerra em curso. A conta dela deve somar
  o fim da guerra (o custo semanal que para e o apoio que deixa de cair), e não só a cláusula.
- **Corrigido atrás da chave `ai_peace` (IA14, desligada):** com a chave, `treaty_table::week_with`
  responde `Accept` antes da conta quando a proposta vem do lado `side_b` de uma guerra em curso
  para o lado `side_a` e é a demanda da guerra ou `part_of` dela (`treaty_table::own_victory`).
  A conta que soma o fim da guerra fica para depois. Ver `ai.pt-BR.md`, IA14.

## 13. Interface: a mesa de negociação, em Agendas

A mesa não é um painel à parte: é uma **decisão rara da janela de Agendas (J)**, como libertar
território, responder à exigência de independência e mobilizar (regra do dono: decisão rara fora
do fluxo comum, `wiki/o-que-o-jogador-decide.md`). Teclado primeiro, os dois idiomas em
`assets/i18n/{en,pt-BR}/treaties.ftl`, os mesmos componentes da janela de demanda
(`screens/demand.rs`: situação, conta, respostas com o preço à vista).

### Onde entra cada decisão

| Decisão | Entrada em Agendas | Comando | Ponto de restauração |
|---|---|---|---|
| Propor um acordo | Decisões → "Propor acordo a {país selecionado}…" (como "Exigir de…" na crise); sem país selecionado, a lista com busca da escolha de país (Ctrl+F) → a mesa | `ProposeTreaty { proposal }` | não |
| Responder a uma proposta recebida | Decisões → "{país} propõe um acordo" (com prazo, em semanas) → a mesa, só leitura do lado dele | `AnswerProposal { id, answer: Accept \| Refuse \| Counter(proposal) }` | não |
| Honrar ou não uma chamada de defesa | Decisões → "{aliado} chama: {agressor} o atacou" → as duas saídas e o preço de cada uma | `AnswerCall { war, agreement, clause, honour }` | sim (motivo "guerra") |
| Denunciar um acordo | Diplomacia → acordos em vigor → "Denunciar…" (pelo prazo de aviso; fora dele é quebra, e a tela diz) | `Denounce { agreement }` | sim |
| Renegociar uma dívida | Governo → Dívida → "Com outros governos" → "Renegociar" abre a mesa já com a cláusula `revise_debt` | `ProposeTreaty` | não |

Fora das decisões, a seção **Diplomacia** das Agendas lista os acordos do país: em vigor (com as
cláusulas contínuas e o teste de cada uma), propostos (com o prazo) e encerrados, e as quebras
(a data, a cláusula, quem quebrou e a causa que deu). Cada linha abre o registro do acordo.

### A mesa

```text
┌ Agendas › Propor acordo ─ Alemanha ⇄ França, Reino Unido ────────────── [Esc] voltar ┐
│ Situação: França reconhece a Alemanha · dívida da Alemanha com a França 22 % do PIB  │
│           acordos em vigor entre as partes: nenhum                                    │
├──────────────────────────────────────┬────────────────────────────────────────────────┤
│ A Alemanha dá                        │ França e Reino Unido dão                        │
│ ▸ Anuidade 2,0 bi até 1988           │ ▸ Fim da ocupação da Renânia, 1930              │
│   moeda: referência · adiável 1/3    │ ▸ Teto de transferência retirado                │
│ ▸ Não agressão (sem prazo)           │ ▸ Garantia da fronteira do Reno                 │
│                                      │   ⚠ sem efeito até a fase 5 (guerra)            │
│ ‹acrescentar›  ‹tirar›  ‹editar parâmetros›                                           │
├──────────────────────────────────────┼────────────────────────────────────────────────┤
│ Conta da Alemanha        −1,9 bi     │ Conta de França e Reino Unido     +2,4 bi       │
│  dinheiro (valor presente)  −2,6     │  dinheiro                          +2,6         │
│  soberania (ocupação)       +0,5     │  segurança                         −0,2         │
│  política interna           +0,2     │  confiança na Alemanha (quebras)   ×0,9         │
│ Quem é contra, na Alemanha           │ Ratificação                                     │
│  indústria pesada  −420 (imposto)    │  França: Câmara, apoio 58 % (passa de 50 %)     │
│  revisionismo      +90 de causa      │  Reino Unido: governo ratifica                  │
│ Ratificação: Reichstag, apoio 46 %   │                                                 │
│  abaixo de 50 %: assinar custa       │ Resposta provável: aceita (saldo +2,4)          │
│  3 de legitimidade                   │                                                 │
├──────────────────────────────────────┴────────────────────────────────────────────────┤
│ ‹Ctrl+Enter› propor   ‹contraproposta deles›   ‹registro›   ‹por quê›   [Esc] voltar  │
└───────────────────────────────────────────────────────────────────────────────────────┘
```

- **Teclas como no resto do cliente:** letra solta é comando global, então as ações da mesa são
  dicas de tecla (a tecla líder mostra a letra sobre cada botão; ‹…› no esboço). `Ctrl+Enter`
  propõe, como "Propor lei"; `Esc` volta; `Tab` é o foco do egui.
- **As duas folhas (feito, 2026-12-26; substitui o esboço acima):** uma folha por lado, uma linha por
  cláusula, com o que ela pesa na conta do outro país. Em cima, a resposta, a régua e a faixa do que
  vale para os dois (prazo, aviso, uniões). Embaixo, as gavetas numa fileira só e o botão de propor;
  a partir de 1300 × 620 na janela, as gavetas vão para o lado das folhas. Trocar de gaveta ou abrir
  uma lista não move nada de lugar. Abaixo do mínimo a janela inteira rola.
- **A linha:** clicar abre os controles da cláusula (só os que ela tem) e "Passar para…"; o
  território se escolhe no mapa ou na lista. A coluna diz "veto" para a cláusula que não tem preço e
  um travessão para a que existe e não pesa.
- **O desfecho** (`treaty_sheet::outcome`) lê a resposta de `ai_answer`, nunca o sinal do saldo, nesta
  ordem: caixa de quem paga, cláusula inválida, proposta igual já recusada, veto, resposta. Aceite em
  que o jogador só dá não aparece em verde. A previsão é a da rodada em que o texto vai.
- **Contrapropor ao que o outro ofereceu:** a mesa abre na resposta dele à própria proposta ("É a
  proposta da Bolívia: a Bolívia aceita"). O zero do medidor é o saldo que ele tinha nela, e cada
  cláusula mostra quanto move a partir dali. Sem mudança, o botão é "Aceitar como está" e volta à
  página que assina.
- **Arrastar (feito, 2026-12-26):** as cláusulas ficam em cinco gavetas por assunto (dinheiro,
  território, segurança, comércio e moeda, política). Clicar numa põe na folha ativa ("Põe em: …");
  arrastar escolhe a folha, e a resposta mostrada é a que o soltar traria. Arrastar uma linha para a
  outra folha troca quem dá (os estados escolhidos saem, os valores entram nos limites do novo
  dador); soltar nas gavetas tira da mesa. A cláusula recíproca e as uniões vão para a faixa dos dois.
- **O ponteiro (feito, 2026-12-26):** a IA decide por limiar, sem sorteio (`treaty_table::ai_answer`:
  saldo acima de zero aceita). Por isso a tela mostra a distância até o aceite em dinheiro ("Faltam
  US$ X para a França aceitar"), nunca uma chance. O meio do trilho é o limiar; a posição é o saldo
  dividido pela soma dos ganhos e das perdas. Terra que não está à venda, falta de caixa e outro
  membro da coalizão que recusa seguram o ponteiro no lado da recusa. O fim da guerra entra na conta
  da paz, como na semana da simulação.
- **Duas colunas, uma por lado**, na ordem das cláusulas; cada linha abre os parâmetros
  (setas mudam o valor, dentro dos limites do catálogo) e mostra "sem efeito até…" quando a
  frente dorme (seção 4).
- **A conta de cada lado por termo** (`ValueTerm`), com o total: é a `Valuation` que a IA usa
  (seção 10). "Resposta provável" é a conta do outro lado, à vista: a IA não esconde por que
  aceita ou recusa.
- **Quem é contra** em cada país, com o motivo (seção 8), e a ratificação: quem aprova, o apoio, o
  limiar e o custo de assinar abaixo dele.
- **Recusa explicada:** uma cláusula que a regra não permite (sem reconhecimento mútuo, seção 6;
  frente que não existe) fica marcada em vermelho com o motivo, e "propor" fica desligado até ela
  sair.
- **A chamada de defesa** usa a mesma janela em modo de decisão: o aliado, o agressor, a cláusula,
  se ela está suspensa (`TreatyState::suspended`: o outro quebrou antes, então não honrar não é
  quebra), e as duas saídas com o preço de cada uma: honrar entra na guerra (mobilização, custo
  semanal); não honrar grava a quebra (`record_breach`, causa do traído e, quando o dono decidir
  P1–P3, a reputação).

### O fluxo, passo a passo

**1. O que o jogador põe na mesa.**
- **Partes:** o país do jogador e um outro (o selecionado), num lado cada. Multilateral (Locarno,
  o acordo das dívidas com vários credores) entra depois: o contrato já aceita lados com vários
  países, a tela começa com dois.
- **Cláusulas:** qualquer uma do catálogo (`clauses.ron`), em qualquer coluna. "Dar" põe o
  jogador como quem dá; "pedir" põe o outro. Os parâmetros vêm do catálogo, com mínimo, máximo,
  passo e unidade (a acrescentar ao catálogo).
- **Prazo e aviso:** "sem prazo" por padrão. O prazo vai de 1 a 99 anos, e o aviso para denunciar
  de 0 ao prazo.
- **O que a mesa recusa antes de enviar,** com o motivo na linha (seção 13, "Recusa explicada"):
  - cláusula contínua sem reconhecimento mútuo;
  - cessão ou união com mais de um dador ou recebedor;
  - parâmetro fora do limite;
  - proposta idêntica recusada há menos de 6 meses.

  Cláusula dormente pode ir: fica no acordo e diz por que dorme.

**2. A vida de uma proposta** (`TreatyState::proposals`).
```text
Rascunho (só no cliente) ─Ctrl+Enter→ Enviada ─resposta→ Aceita → Assinada → (ratificação) → Em vigor
                                         │                  └─ ratificação falha → Recusada (motivo)
                                         ├─ Recusada (termo que mais pesou)
                                         ├─ Contraproposta (até 3 rodadas) ─→ Enviada, com os lados trocados
                                         └─ Prazo vencido (4 semanas) → Recusada
```
- O prazo de resposta é de 4 semanas, como as exigências de independência (escolha de desenho).
- A IA responde na primeira semana: a conta é a mesma todo dia, então esperar não muda nada.
- A resposta do jogador a uma proposta da IA aparece em Decisões, com o prazo contando.
- Aceita, ela vira acordo pela ponte que já existe (`treaty_exec::settle` e `queue`). As cláusulas
  de uma vez agem na assinatura; as contínuas ficam em `agreements`.

**3. Como a IA avalia e responde** (seção 10).
- `evaluate(world, proposta, lado)` dá o saldo por termo. A IA **aceita** quando o saldo do seu
  lado é positivo e a sua ratificação passa (seção 8).
- Na **contraproposta**, a IA parte da proposta recebida e mexe no mínimo:
  1. Escolhe a cláusula de pior termo para ela, a de maior valor negativo no seu saldo.
  2. Se essa cláusula tem parâmetro numérico (anuidade, prazo, juro, teto), reduz o valor ao ponto
     em que o saldo fica zero, se ele estiver dentro do limite do catálogo.
  3. Se não tiver parâmetro, ou o limite não alcançar, tira a cláusula.
  4. Se o saldo continua negativo, repete com a próxima, até 3 mudanças.
  5. Se ainda assim não fecha, **recusa**, com o termo que mais pesou.

  Ela nunca acrescenta o que ninguém pediu. A busca é determinística: a ordem das cláusulas, o
  maior valor primeiro, e o empate pela ordem do catálogo.
- **Ratificação abaixo do limiar:** a IA recusa (decisão 5, `PlayerOnly`). O jogador pode assinar
  pagando a legitimidade que a tela mostra.
- **Propostas da IA ao jogador** na fase 4 são só as da seção 10: a revisão pedida pelo devedor
  em aperto, as cláusulas de volta pedidas pelo súdito e o reconhecimento pedido pelo país novo.
  Cada uma tem a causa medida na decisão.

**4. A chamada de defesa** (W4 da guerra, `TreatyState::duties`).
- O aliado recebe a chamada como decisão, com prazo de 2 semanas e ponto de restauração.
- Se a cláusula está suspensa (`suspended`), a tela diz por quê, e não honrar não custa nada.
- Se não está, "não honrar" grava a quebra (`record_breach`, `CallUnanswered`) e mostra a causa
  que o traído ganha. A reputação entra quando o dono decidir P1–P3.
- A IA honra sempre, até a fase 6.

**5. Denunciar.**
- Dentro do prazo de aviso, a denúncia encerra o acordo no fim do aviso, sem quebra.
- Acordo sem aviso (0), ou antes do prazo fixo: a tela avisa que é quebra de todas as cláusulas
  que o país dá, com a causa de cada parte e o valor.

### O que a simulação precisa para a mesa (fatia seguinte)

- **Uma leitura sem custo no tick**, `treaty::proposal_view(world, &Proposal) -> ProposalView`,
  refeita a cada mudança do rascunho (o cliente manda o rascunho ao fio da simulação, como na
  crise): por lado, a `Valuation` por termo e o total; quem é contra, com o motivo e o peso; a
  ratificação (quem aprova, o apoio, o limiar, o custo de assinar abaixo); e, por cláusula, se é
  proibida (chave do motivo) e se a frente dorme (chave da frente). A mesma leitura serve à
  chamada de defesa e à seção "Quem entraria" da crise (`TreatyState::duties`).
- **Os limites de cada parâmetro no catálogo** (`clauses.ron`: mínimo, máximo, passo, unidade),
  para o editor da mesa não repetir números no cliente. Hoje o catálogo só tem chave, execução,
  frentes, soberania, grupos e fonte.

- `TreatyState::proposals`: propostas pendentes, com prazo em semanas; recusa por prazo vencido.
- Comandos `ProposeTreaty`, `AnswerProposal`, `AnswerCall`, `Denounce`, validados no tick como os
  outros (o jogador e a IA pelo mesmo comando).
- `evaluate` (seção 10) já existe; falta a ratificação (seção 8) ligada às leis em vigor.
- A IA responde no mesmo tick semanal pela mesma conta.

## 14. O que cada cláusula precisa das outras frentes

| Precisa | Existe hoje | Quem faz |
|---|---|---|
| Dívida em moeda estrangeira | sim: `Money::debt_fx`, em referência, credor anônimo; calote e prêmio prontos | economia (3c) |
| Credor nomeado | não; `Money::claims` agregado decidido no #90 | **este trabalho** (livro), combinado com fronteiras parte B (decisão 1) |
| Operações de fronteira | desenhadas; no tick na parte B, com `DebtTerm` e `TechniqueTerm` | fronteiras parte B |
| Vínculo de súdito | `borders::Subject` e `overlord_of` na parte B; tipo em `countries.ron` | fronteiras parte B; regra de saída aqui |
| Tarifa no comércio | não: comércio em pool sem tarifa; tarifa de 1925 é dado | fase 4, frente de comércio (ainda sem thread) |
| Regime monetário | dado (`regime_on`); `exchange_target` sem regime | fase 4, frente de moeda (ainda sem thread) |
| Frota, exército, bases, guarnição | dado de 1925 (`forces.rs`); fora do tick | guerra (fase 5) |
| Zonas e estreitos com `holders` | dado e derivado do dono (`sea.rs`) | pronto; a cláusula `base`/`passage` vira a fonte dos `holders` |
| Escada de crise e casus belli | desenho (`war.pt-BR.md`) | fase 5 |
| Grupos de interesse e postura | sim (`Politics::score`, apoio dos grupos) | pronto; dois efeitos novos (`sovereignty`, `burden`) |
| Movimento de independência no súdito | sim (mede leis coloniais do suserano) | pronto |
| Comunidades (cláusula de minorias) | entrando nos pops | comunidades |
| Capital estrangeiro (proteção) | contrato fora do tick | fase 4 |

## 15. Decisões (decidido em 2026-11-17)

**Todas decididas em 2026-11-17, como recomendado:** 1, 2 e 7 pelo orquestrador (técnicas); 3,
4, 5 e 6 pelo dono. As quatro do dono ficam como chave em `data/diplomacy/clauses.ron`, bloco
`policy`, com os valores decididos: `subject_exit: PressureOverControl`,
`recognition_default: AllExceptListed`, `ratify_below_threshold: PlayerOnly`,
`war_debts_1925: true`. Na decisão 6, o efeito no placar de Alemanha, Reino Unido e França fica
anotado como dependência, não como meta.

Cada uma com recomendação, teste e custo de manter.

1. **Livro de dívidas entre Estados como fonte da verdade.** Recomendação: um livro com credor e
   devedor nomeados (seção 5), em `GameWorld::treaties`; o `Money::claims` do #90 vira soma do
   livro em vez de campo guardado, e o `DebtTerm` da parte B escreve no livro. Alternativa: só o
   agregado, e a reparação não sabe a quem se deve (sem moratória de um credor, sem perdão de
   Lausanne). Teste: soma mundial de dívida menos créditos entre Estados = 0 e dinheiro igual,
   antes e depois de cada cláusula e de cada semana; 100 anos de determinismo com o livro
   povoado. Custo: um sistema semanal pequeno; combinar o formato com o thread das fronteiras
   antes de a parte B fixar `claims`.
2. **Unidade do saldo.** Recomendação: dinheiro em valor presente mais termos sem preço
   (soberania, segurança, política) convertidos por pesos declarados em `rules.ron`, todos à vista.
   Alternativa: pontos abstratos de "interesse". Teste: mesma proposta, mesmo mundo, mesma
   resposta; trocar os lados troca o sinal. Custo: os pesos são de equilíbrio (depois da fase 6).
3. **Saída do súdito antes da guerra existir.** Recomendação: na fase 4, saída negociada e
   denúncia aceita só quando a pressão passa o controle (com a cláusula de base contando como
   guarnição fixa); denúncia contra controle maior fica recusada, com a conta na tela, até a fase 5
   transformá-la em crise. Alternativa: denúncia livre já (sem custo até a fase 5, explorável).
   Teste: súdito com movimento forte e suserano em crise fiscal sai; o mesmo súdito com suserano
   estável não sai; Iugoslávia sem base sai antes da Hungria com base. Custo: uma regra mensal por
   súdito (menos de 30).
4. **Reconhecimento.** Recomendação: guardar só os pares que não se reconhecem; 1925 quase todo
   reconhecido, com as exceções históricas do cenário; país novo reconhecido só por quem assinou a
   criação; "não reconhecido" derivado (parcela do PIB mundial). Teste: país saído por movimento
   não recebe empréstimo de governo nem assina aliança até ser reconhecido; o mercado anônimo
   continua. Custo: uma lista e uma verificação na proposta.
5. **Ratificação.** Recomendação: pela máquina da política, com limiar por forma de governo; o
   **jogador** pode ratificar contra o limiar, pagando legitimidade; a IA não ratifica abaixo do
   limiar (Versalhes nos Estados Unidos). Alternativa: ratificação automática. Teste: o mesmo
   acordo passa numa autocracia e falha numa república com os grupos contra. Custo: dois efeitos
   novos em `politics::EFFECTS` e pesos por cláusula em `clauses.ron`.
6. **Dívidas de guerra no cenário de 1925.** Recomendação: entram no livro **por cima** dos 25 %
   + 5 % genéricos: a reparação alemã pelo calendário Dawes (principal: os títulos A e B de 1921;
   50 bilhões de marcos-ouro; os 82 bilhões
   dos títulos C entram como parte nominal), com o calendário Dawes (1 bilhão de marcos no ano de 1924–25,
   subindo a 2,5 bilhões no quinto ano), as dívidas interaliadas já acertadas em 1925 (Reino Unido aos
   Estados Unidos, 1923) e as não acertadas como dívida sem calendário até um acordo. Muda o placar
   da Alemanha, do Reino Unido e da França; pela regra do dono, a dependência fica anotada e não
   vira meta. Alternativa: começar sem elas e criar só por acordo jogado. Teste: livro de 1925 soma
   o que a fonte diz; Alemanha paga a anuidade Dawes em 1925–28. Custo: dado com fonte por linha.
7. **Nome do dado.** `clauses.ron` e `Clause` em vez de `articles.ron`: evita o vocabulário de
   outro jogo. Custo: nenhum.

## 16. Fontes

Fatos tirados de textos de tratados e de páginas públicas; a Wikipedia em inglês (CC BY-SA 4.0)
é usada só para fatos, com o artigo e a seção. Marcado **[conferir]**: número que a pesquisa não
confirmou no texto e que não entra em `data/` antes de conferido.

### Reparação e dívida

- **Versalhes, parte VIII** (1919): art. 231–235, anexo II §13 (unanimidade para cancelar), §16
  (juro de 5 %), §17–18 (sanção). Texto: Avalon Project, Yale,
  <https://avalon.law.yale.edu/imt/partviii.asp>.
- **Cronograma de Londres** (1921-05-05): 132 bilhões de marcos-ouro; títulos A e B, 50 bilhões,
  a dívida exigível; C, o restante, sem juro nem calendário. Calendário de 2 bilhões por ano mais
  26 % das exportações. Falta declarada em 1923-01-09 e ocupação do Ruhr em 1923-01-11. Total pago
  até 1932: 20,598 bilhões de marcos-ouro. WP "World War I reparations" (London Schedule of
  Payments; German defaults; Amount paid by Germany). Divisão A 12 / B 38 **[conferir]**.
- **Plano Dawes** (1924-08-16, em vigor 1924-09-01): anuidade de 1 bilhão subindo a 2,5 bilhões no
  quinto ano, sem total; garantias em alfândega, álcool, tabaco, açúcar, ferrovias e hipoteca
  industrial; empréstimo externo de 800 milhões; Comitê de Transferência; saída do Ruhr até
  1925-08-25. WP "Dawes Plan". Degraus: relatório do Primeiro Comitê de Peritos, seção X, em
  *Federal Reserve Bulletin*, maio de 1924, p. 365 (repetidos na p. 354).
- **Plano Young** (assinado 1930-01-20, em vigor 1930-05-17, retroativo a 1929-09-01): 36 bilhões
  de Reichsmarks até 1988; parte incondicional em divisas (cerca de 600 milhões por ano) e parte
  adiável; BIS no lugar da Comissão; empréstimo Young de 1,47 bilhão a 5,5 %; Renânia evacuada até
  1930-06-30. WP "Young Plan" (The Plan; Subsequent events).
- **Moratória Hoover** (proposta 1931-06-20) e **Lausanne** (1932-06-16 a 07-09; 3 bilhões finais
  em títulos ao BIS; vigência condicionada a acerto com os Estados Unidos, que não veio; nunca
  ratificado). WP "Hoover Moratorium"; "Lausanne Conference of 1932" (Result and consequences).
- **Dívidas interaliadas:** acordo britânico de 1923 (3 % por 10 anos, 3,5 % depois); França,
  Mellon–Bérenger (1926, ratificado 1929); falta francesa em 1932-12-15; Johnson Act (1934).
  WP "Mellon–Berenger Agreement"; "Johnson Act"; FRUS 1934,
  <https://history.state.gov/historicaldocuments/frus1934v01/d442>. Principal e prazo (US$ 4,6
  bilhões, 62 anos) **[conferir]**.
- **Haiti** (ordenança de 1825-04-17): 150 milhões de francos pelo reconhecimento, reduzidos a 90
  em 1838; empréstimo de 30 milhões (24 recebidos). The New York Times, "The Ransom" (2022-05-20) e
  os dados em <https://github.com/nytimes/haiti-debt>; WP "Haiti indemnity controversy". Fim dos
  pagamentos (1888 ou 1947) **[conferir]**.
- **Indonésia**, Mesa Redonda de Haia (1949): dívida colonial assumida, repudiada em 1956. WP
  "Dutch–Indonesian Round Table Conference". Valor (4,3 ou 4,5 bilhões de florins) **[conferir]**.
- **Filipinas:** Tratado de Manila (1946-07-04), Bell Trade Act (preferência tarifária, peso a 2
  por dólar, paridade de direitos), Acordo de Bases (1947, 99 anos; 25 pelo Ramos–Rusk de 1966;
  renovação recusada pelo Senado filipino em 1991-09-16). WP "Bell Trade Act"; "United States
  bases in the Philippines".
- **Evian** (1962-03-18): Mers-el-Kébir por 15 anos, sítios do Saara, garantias aos europeus por
  3 anos, cooperação. WP "Évian Accords". Saída de Mers-el-Kébir (1967 ou 1968) **[conferir]**.
- **Lancaster House** (1979-12-21): terra só de vendedor voluntário por 10 anos, 20 % das cadeiras
  por 7. WP "Lancaster House Agreement"; N. Kriger (2007).

### Segurança e armas

- **Locarno** (assinado 1925-12-01, em vigor 1926-09-14): garantia das fronteiras ocidentais,
  Reino Unido e Itália garantidores, Renânia desmilitarizada; remilitarização em 1936-03-07. Texto:
  <https://avalon.law.yale.edu/20th_century/locarno_001.asp>; WP "Locarno Treaties".
- **Washington** (1922-02-06, em vigor 1923-08-17): capitais 525/525/315/175/175 mil t, porta-aviões
  135/135/81/60/60 mil t, art. XIX (não fortificação no Pacífico); denúncia japonesa 1934-12-29.
  WP "Washington Naval Treaty"; <https://history.state.gov/milestones/1921-1936/naval-conference>.
- **Londres** 1930 e 1936; **anglo-germânico** de 1935 (35 %, submarinos 45 %). WP "London Naval
  Treaty", "Second London Naval Treaty", "Anglo-German Naval Agreement".
- **Kellogg–Briand** (1928), **Molotov–Ribbentrop** (1939: 10 anos + 5 tácitos), **OTAN** (1949,
  art. 5, 12, 13), **Varsóvia** (1955, art. 4 e 11). Avalon: `kbpact.asp`, `nonagres.asp`,
  `nato.asp`, `warsaw.asp` em <https://avalon.law.yale.edu/20th_century/>. Não agressão
  soviético-polonesa (1932): WP. Garantia britânica à Polônia (1939): Avalon `wwii/blbk19.asp`.
- **Convenção de Viena sobre o Direito dos Tratados** (1969), art. 60: suspensão por violação
  substancial. UN Treaty Series, vol. 1155.

### Reconhecimento

- **Doutrina Stimson** (1932-01-07) e **Relatório Lytton** (adotado 1933-02-24, 42 a 1). WP
  "Stimson Doctrine"; "Lytton Report".
- **Montevidéu** (1933-12-26), art. 1, 3, 8 e 11. Avalon `intam03.asp`.
- **Doutrina Hallstein** (1955–1969/72) e **Tratado Básico** (1972-12-21). WP "Hallstein
  Doctrine"; "Basic Treaty, 1972".
- **China e Taiwan:** Resolução 2758 da ONU (1971-10-25, 76–35–17); Comunicado de Xangai
  (1972-02-28); reconhecimento americano em 1979-01-01; quem reconhece a República da China: 71
  (1969), 23 (1986), 12 (hoje). WP "Foreign relations of Taiwan"; "United Nations General Assembly
  Resolution 2758". Contagens intermediárias **[conferir]**.
- **Diretrizes da Comunidade Europeia** (1991-12-16) e **Comissão Badinter**, pareceres 1 a 3. WP
  "Arbitration Commission of the Peace Conference on Yugoslavia"; EJIL vol. 4 (1993),
  <http://www.ejil.org/pdfs/4/1/1209.pdf>.

### Sujeição, uniões, bases

- **Estatuto de Westminster** (1931-12-11), s. 2, 4, 10; adoção pela Austrália (1942) e Nova
  Zelândia (1947). <https://www.legislation.gov.uk/ukpga/Geo5/22-23/4>; WP "Statute of Westminster
  1931" (Adoption).
- **Pacto da Liga**, art. 22 (mandatos A, B, C). Avalon `leagcov.asp`.
- **Tratado anglo-iraquiano** (1930-06-30, 25 anos: aliança, bases de Shaibah e Habbaniya,
  trânsito). WP "Anglo-Iraqi Treaty (1930)".
- **Protocolo Japão–Manchukuo** (1932-09-15). WP "Japan–Manchukuo Protocol". Cartas anexas
  **[conferir]**.
- **Egito:** declaração unilateral de 1922-02-28 (quatro pontos reservados) e tratado de 1936 (até
  10 mil soldados na zona do canal). WP "Unilateral Declaration of Egyptian Independence";
  "Anglo-Egyptian treaty of 1936".
- **Pacto de Varsóvia e satélites:** tropas soviéticas na RDA e na Hungria (acordos de 1957),
  Tchecoslováquia (1968); Doutrina Brejnev (1968); "doutrina Sinatra" (1989-10-25). WP "Group of
  Soviet Forces in Germany", "Southern Group of Forces", "Brezhnev Doctrine", "Sinatra Doctrine".
  Efetivos na Polônia e na Tchecoslováquia **[conferir]**.
- **Finlândia:** tratado de 1948 (10 anos, renovado); Porkkala devolvida em 1956. WP
  "Finno-Soviet Treaty of 1948"; "Porkkala Naval Base".
- **Ruptura Tito–Stalin** (1948-06-28). WP "Tito–Stalin split".
- **Emenda Platt** (tratado de 1903-05-22, art. I–VII; revogada em 1934-05-29). Avalon
  `dip_cuba002.asp`; <https://history.state.gov/milestones/1899-1913/platt>.
- **Uniões:** Zollverein (1834), Benelux (1944/1948), CEE (1957; tarifa externa comum em
  1968-07-01), franco CFA (1945; conta de operações, depósito de reservas **[conferir]**), área da
  libra (1931, formal em 1939), União Monetária Latina (1865–1927), critérios de Maastricht (1992).
  WP, artigo de cada uma.
- **Bases e passagem:** Constantinopla (1888), Hay–Bunau-Varilla (1903; Avalon `pan001.asp`),
  Torrijos–Carter (1977), Montreux (1936: 20 anos e 2 de aviso), Destroyers for Bases (1940;
  <https://history.state.gov/milestones/1937-1945/lend-lease>), Guantánamo (Avalon
  `dip_cuba003.asp`), Diego Garcia. WP, artigo de cada um.
- **Compra de território:** Alasca (1867, US$ 7,2 milhões;
  <https://history.state.gov/milestones/1866-1898/alaska-purchase>), Ilhas Virgens (1917, US$ 25
  milhões; <https://history.state.gov/milestones/1914-1920/virgin-islands>).

## 17. Etapa 2: ordem e testes

Ordem justificada pela dependência (o que menos depende da guerra primeiro):

1. **Contrato** (`treaty.rs`: `Treaty`, `Clause`, `ClauseKind`, `Proposal`, `Valuation`;
   `clauses.ron`) e **conversão dos 58 tratados de 1925**, com o teste de 1925 ampliado. Fora do
   tick; hash igual ao da `main`.
2. **Livro de dívidas** no tick (serviço semanal, teto de transferência, calote integrado), com as
   dívidas de guerra de 1925 se a decisão 6 for sim. Teste de conservação por cláusula e por semana.
3. **Reconhecimento** e a cláusula `recognition` com o que ela bloqueia.
4. **Proposta, avaliação, ratificação** (comando, `evaluate`, postura dos grupos), com as três
   propostas da IA da seção 10.
5. **Súditos:** feixes, controle e pressão, saída negociada e denúncia.
6. Tarifa, moeda, capital: quando as frentes de comércio e moeda entrarem. Militares: fase 5.

Cada PR de simulação: determinismo de 100 anos (`--check-determinism` com troca de threads e
`--save-at 1975-01-01` recarregado com o mesmo hash), save antigo carregando, CPU de 10 anos contra
a `main`, conservação de dívida e dinheiro antes e depois de cada cláusula.
