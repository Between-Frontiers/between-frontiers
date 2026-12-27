### SPDX-License-Identifier: CC-BY-SA-4.0
### Tratados como conjuntos de cláusulas (fase 4). Chaves: clause-<chave> (nome),
### clause-<chave>-effect (o que faz, para quem dá), front-<chave> (por que a cláusula está sem
### efeito e o que a acorda), term-<chave> (termos da conta), bundle-<chave> (graus de súdito).

## Cláusulas: nome e efeito
clause-cede_states = Cessão de estados
clause-cede_states-effect = Os estados passam a quem recebe, com a gente, as fábricas e as obras; a dívida fica com quem cede.
clause-release_country = Criação de país
clause-release_country-effect = Os estados viram um país novo, soberano ou súdito, que nasce sem dívida salvo cláusula de dívida.
clause-union = União
clause-union-effect = Quem dá deixa de existir e se junta a quem recebe, com Tesouro e dívida.
clause-debt = Dívida entre governos
clause-debt-effect = Quem dá passa a dever a quem recebe, com juro e anuidade; o serviço sai do Tesouro toda semana.
clause-assume_debt = Assunção de dívida
clause-assume_debt-effect = Quem recebe assume parte da dívida de mercado de quem dá.
clause-revise_debt = Revisão de dívida
clause-revise_debt-effect = O credor muda anuidade, juro ou prazo, suspende o serviço ou perdoa parte da dívida.
clause-payment = Pagamento
clause-payment-effect = Um pagamento único do Tesouro de quem dá ao de quem recebe.
clause-techniques = Técnicas
clause-techniques-effect = Técnicas, gente e projetos passam de quem dá a quem recebe.
clause-recognition = Reconhecimento
clause-recognition-effect = Quem dá reconhece quem recebe como Estado (e, com fronteira, as fronteiras de hoje); sem isso não há aliança, tarifa nem empréstimo de governo entre os dois.
clause-non_aggression = Não agressão
clause-non_aggression-effect = Quem dá não abre crise nem guerra contra quem recebe.
clause-defence = Defesa
clause-defence-effect = Quem dá entra na guerra se quem recebe for atacado.
clause-consultation = Consulta
clause-consultation-effect = Quem dá consulta quem recebe antes de agir na região.
clause-border_guarantee = Garantia de fronteira
clause-border_guarantee-effect = Quem dá defende a fronteira de quem recebe contra qualquer um.
clause-demilitarized = Zona desmilitarizada
clause-demilitarized-effect = Quem dá não mantém tropa nem fortificação nos estados.
clause-arms_limit = Limite de armas
clause-arms_limit-effect = Quem dá mantém exército e frota abaixo dos tetos.
clause-base = Base
clause-base-effect = Quem recebe mantém base e guarnição no território de quem dá.
clause-passage = Passagem
clause-passage-effect = Quem dá deixa passar as forças de quem recebe.
clause-occupation = Ocupação
clause-occupation-effect = Quem recebe ocupa estados de quem dá como garantia, até o prazo ou a condição.
clause-tariff_cap = Teto de tarifa
clause-tariff_cap-effect = A tarifa de quem dá sobre os bens de quem recebe não passa do teto.
clause-tariff_preference = Preferência tarifária
clause-tariff_preference-effect = Quem dá cobra de quem recebe uma tarifa menor que dos outros.
clause-customs_union = União aduaneira
clause-customs_union-effect = Quem dá aplica a tarifa de quem recebe e entra no território aduaneiro dele.
clause-currency_peg = Moeda atrelada
clause-currency_peg-effect = A moeda de quem dá segue a de quem recebe, com depósito de reservas.
clause-monetary_union = União monetária
clause-monetary_union-effect = As partes usam uma moeda comum.
clause-capital_protection = Proteção do capital
clause-capital_protection-effect = Quem dá não toma sem pagar o capital de quem recebe.
clause-financial_control = Controle financeiro
clause-financial_control-effect = Funcionários de quem recebe arrecadam e aplicam parte da receita de quem dá.
clause-tribute = Tributo
clause-tribute-effect = Quem dá paga todo ano uma quantia a quem recebe.
clause-foreign_policy = Política externa
clause-foreign_policy-effect = Quem dá não assina tratado sem o consentimento de quem recebe.
clause-intervention = Direito de intervenção
clause-intervention-effect = Quem recebe pode impor lei ou governo a quem dá.
clause-minorities = Proteção de minorias
clause-minorities-effect = Quem dá não aplica lei dirigida contra a comunidade protegida.
clause-troops_quota = Contingente
clause-troops_quota-effect = Quem dá põe tropas à disposição de quem recebe.
clause-offence = Aliança ofensiva
clause-offence-effect = Quem dá entra na guerra que quem recebe começar, contra as partes nomeadas.
clause-neutrality = Neutralidade
clause-neutrality-effect = Quem dá não ajuda quem estiver em guerra com quem recebe.
clause-military_cooperation = Cooperação militar
clause-military_cooperation-effect = Quem dá deixa quem recebe fabricar e testar armas e treinar homens no seu território, longe dos olhos dos outros tratados de quem recebe.

## Frentes: o que a mesa ainda não põe na conta de uma cláusula que tem efeito
front-borders = Tem efeito, mas a mesa ainda não põe preço em troca de terra.
front-ledger = Tem efeito, mas a mesa ainda não põe preço em dívida entre governos.
front-recognition = Tem efeito, mas a mesa ainda não põe preço em reconhecimento.
front-trade = Tem efeito, mas a mesa ainda não põe preço no comércio.
front-money = Tem efeito, mas a mesa ainda não põe preço na moeda.
front-war = Tem efeito, mas a mesa ainda não põe preço na segurança.
front-communities = Tem efeito, mas a mesa ainda não põe preço nas comunidades.
front-foreign_capital = Tem efeito, mas a mesa ainda não põe preço no capital estrangeiro.
front-research = Tem efeito, mas a mesa ainda não põe preço em técnicas.
front-politics = Tem efeito, mas a mesa ainda não põe preço na política.

## A cláusula dita com quem dá e quem recebe
say-cede_states = { ART($giver, caps: 1) } { V($giver, "cede", "cedem") } estados { A($receiver) }
say-release_country = { ART($giver, caps: 1) } { V($giver, "cria", "criam") } um país novo com terra sua
say-union = { ART($giver, caps: 1) } { V($giver, "passa", "passam") } a fazer parte { DE($receiver) }
say-debt = { ART($giver, caps: 1) } { V($giver, "passa", "passam") } a dever { A($receiver) }
say-assume_debt = { ART($receiver, caps: 1) } { V($receiver, "assume", "assumem") } dívida { DE($giver) }
say-revise_debt = { ART($giver, caps: 1) } { V($giver, "muda", "mudam") } a dívida { DE($receiver) }
say-payment = { ART($giver, caps: 1) } { V($giver, "paga", "pagam") } { A($receiver) }
say-techniques = { ART($giver, caps: 1) } { V($giver, "passa", "passam") } técnicas { A($receiver) }
say-recognition = { ART($giver, caps: 1) } { V($giver, "reconhece", "reconhecem") } { ART($receiver) }
say-non_aggression = { ART($giver, caps: 1) } não { V($giver, "ataca", "atacam") } { ART($receiver) }
say-defence = { ART($giver, caps: 1) } { V($giver, "defende", "defendem") } { ART($receiver) }
say-consultation = { ART($giver, caps: 1) } { V($giver, "consulta", "consultam") } { ART($receiver) }
say-border_guarantee = { ART($giver, caps: 1) } { V($giver, "garante", "garantem") } a fronteira { DE($receiver) }
say-demilitarized = { ART($giver, caps: 1) } { V($giver, "desmilitariza", "desmilitarizam") } estados
say-arms_limit = { ART($giver, caps: 1) } { V($giver, "limita", "limitam") } as próprias armas
say-base = { ART($giver, caps: 1) } { V($giver, "dá", "dão") } uma base { A($receiver) }
say-passage = { ART($giver, caps: 1) } { V($giver, "dá", "dão") } passagem { A($receiver) }
say-occupation = { ART($receiver, caps: 1) } { V($receiver, "ocupa", "ocupam") } estados { DE($giver) }
say-tariff_cap = { ART($giver, caps: 1) } { V($giver, "limita", "limitam") } a tarifa sobre bens { DE($receiver) }
say-tariff_preference = { ART($giver, caps: 1) } { V($giver, "baixa", "baixam") } a tarifa sobre bens { DE($receiver) }
say-customs_union = { ART($giver, caps: 1) } { V($giver, "adota", "adotam") } a tarifa { DE($receiver) }
say-currency_peg = { ART($giver, caps: 1) } { V($giver, "segue", "seguem") } a moeda { DE($receiver) }
say-monetary_union = { ART($giver, caps: 1) } { V($giver, "usa", "usam") } a mesma moeda que { ART($receiver) }
say-capital_protection = { ART($giver, caps: 1) } { V($giver, "protege", "protegem") } o capital { DE($receiver) }
say-financial_control = { ART($receiver, caps: 1) } { V($receiver, "controla", "controlam") } a receita { DE($giver) }
say-tribute = { ART($giver, caps: 1) } { V($giver, "paga", "pagam") } tributo { A($receiver) }
say-foreign_policy = { ART($giver, caps: 1) } só { V($giver, "assina", "assinam") } tratado com o aval { DE($receiver) }
say-intervention = { ART($receiver, caps: 1) } { V($receiver, "pode", "podem") } impor lei { A($giver) }
say-minorities = { ART($giver, caps: 1) } { V($giver, "protege", "protegem") } a comunidade nomeada
say-troops_quota = { ART($giver, caps: 1) } { V($giver, "empresta", "emprestam") } tropas { A($receiver) }
say-offence = { ART($giver, caps: 1) } { V($giver, "ataca", "atacam") } ao lado { DE($receiver) }
say-neutrality = { ART($giver, caps: 1) } não { V($giver, "ajuda", "ajudam") } inimigos { DE($receiver) }
say-military_cooperation = { ART($giver, caps: 1) } { V($giver, "abriga", "abrigam") } armas e treino { DE($receiver) }

## Por que uma cláusula não muda nada hoje
idle-assume_debt = A dívida de mercado ainda não passa de um Tesouro a outro.
idle-techniques = As técnicas ainda não passam de um país a outro por tratado.
idle-recognition = Reconhecer sem as fronteiras de hoje ainda não muda nada.
idle-consultation = Consultar ainda não muda o que os governos fazem.
idle-demilitarized = A guerra ainda não olha para zonas sem tropa.
idle-passage = A passagem ainda não muda por onde as forças andam.
idle-occupation = A ocupação por tratado ainda não põe tropas nos estados.
idle-currency_peg = O câmbio ainda não segue a moeda de outro país.
idle-monetary_union = Ainda não há moeda comum.
idle-capital_protection = A proteção ainda não muda o que um governo faz com o capital de fora.
idle-financial_control = A receita de um país ainda não é arrecadada por outro.
idle-intervention = Um país ainda não impõe lei nem governo a outro por tratado.
idle-minorities = As leis ainda não olham para a comunidade protegida.
idle-troops_quota = As tropas ainda não passam ao comando de outro país.
idle-tariff = As tarifas de tratado estão desligadas nesta partida.
idle-war = Só vale com a guerra ligada nesta partida.

## Termos da conta de cada lado
term-money = Dinheiro (valor presente)
term-trade = Comércio
term-territory = Território
term-security = Segurança
term-sovereignty = Soberania
term-politics = Política interna
term-trust = Confiança na outra parte

## Graus de súdito
bundle-crown_colony = Colônia da coroa
bundle-protectorate = Protetorado
bundle-mandate = Mandato
bundle-dominion = Domínio
bundle-satellite = Satélite

## A mesa de negociação (Agendas): propor, responder, contrapropor
table-title = Propor acordo…
table-propose-to = Propor acordo { A($country) }…
table-counter-title = Contraproposta
table-off = A mesa de negociação está desligada nesta partida.
table-pick-country = Selecione no mapa o país a quem propor, ou escolha pelo nome.
table-gives = { ART($country, caps: 1) } { V($country, "dá", "dão") }
table-gives-side = O lado { DE($country) } dá
table-gives-nothing = Nada por enquanto.
table-add = Acrescentar cláusula…
table-once = De uma vez, na assinatura
table-in-force = Enquanto o acordo vigorar
table-remove = Tirar
table-param-amount = Valor
table-param-yearly = Por ano
table-param-principal = Principal
table-param-rate = Juro
table-param-tariff = Tarifa máxima
table-param-years = Prazo da dívida
table-param-deferrable = Parte adiável
table-param-share = Parcela
table-param-margin = Margem
table-per-year = { $money } por ano
table-annuity = Anuidade: { $money }
table-recognition-border = Com as fronteiras de hoje
table-out-of-limits = { $param } fora do limite do catálogo.
table-unrecognised = As partes não se reconhecem: esta cláusula não pode ser assinada sem reconhecimento mútuo.
table-at-sight = { ART($country, caps: 1) } { V($country, "paga", "pagam") } à vista até { $limit }.
table-at-sight-credit = Caixa { $cash } mais crédito { $credit }. Crédito: um ano do déficit que a regra do orçamento já admite.
table-at-sight-over = O Tesouro { DE($country) } paga à vista até { $limit }: falta o resto.
table-rest-as-debt = Passar o que falta para dívida
table-accept-at-sight = Falta dinheiro à vista para aceitar.
table-accept-at-sight-counter = { table-accept-at-sight } Contraproponha.
table-clause-mine = Vale { $value } para você.
table-states = { $count ->
    [one] { $n } estado
   *[other] { $n } estados
}
table-states-pick = Escolher estados…
table-term = Prazo do acordo
table-term-none = Sem prazo
table-term-tip = Quanto tempo o acordo vigora
table-years = { $n ->
    [1] 1 ano
   *[other] { $n } anos
}
table-notice = Aviso para denunciar
table-notice-tip = Anos de aviso para sair do acordo sem quebra
table-notice-some = Com aviso, cada lado pode sair no fim do aviso, sem quebra.
table-notice-none = Sem aviso, sair do acordo antes do prazo é quebra.
table-account = Conta para { ART($country) }:
table-account-empty = Nada a pesar ainda.
table-account-unpriced = Conta para { ART($country) }: a mesa ainda não põe preço nestas cláusulas.
table-mutual = Recíproca: os dois lados dão e recebem.
table-mutual-line = { $clause }: recíproca, os dois lados dão e recebem.
table-likely-counter = Resposta provável: { ART($country) } { V($country, "faz", "fazem") } uma contraproposta, com { $count ->
    [one] { $n } cláusula
   *[other] { $n } cláusulas
}.
table-coalition = A paz das duas coalizões
table-coalition-hint = Cada membro aceita a sua parte pela própria conta, que soma o fim da guerra. A paz só é assinada se todo membro do seu lado sem jogador aceitar.
table-coalition-mine = Do seu lado
table-coalition-theirs = Do outro lado
table-coalition-member = { $country }: { $part }
table-coalition-war-end-only = só o fim da guerra
table-coalition-war-end = Inclui o fim da guerra: { $value }
table-coalition-accepts = { ART($country, caps: 1) } { V($country, "aceita", "aceitam") } a sua parte.
table-coalition-refuses = { ART($country, caps: 1) } { V($country, "recusa", "recusam") } a sua parte; pesou { $term }. A paz não é assinada.
table-meter-no = Recusa
table-meter-yes = Aceita
table-meter-empty = Ponha uma cláusula na mesa: o ponteiro mostra o que falta para { ART($country) } aceitar.
table-meter-unpriced = { ART($country, caps: 1) } { V($country, "recusa", "recusam") }: a mesa não põe preço nestas cláusulas, então falta algo que valha para o outro lado.
table-meter-accepts = { ART($country, caps: 1) } { V($country, "aceita", "aceitam") }: { V($country, "ganha", "ganham") } { $money }.
table-meter-short = Faltam { $money } para { ART($country) } aceitar.
table-meter-even = { ART($country, caps: 1) } { V($country, "recusa", "recusam") }: nem ganha nem perde. Qualquer ganho basta.
table-meter-land = { ART($country, caps: 1) } { V($country, "recusa", "recusam") }: { $land } não { $count ->
    [one] está
   *[other] estão
} à venda.
table-meter-union = { ART($country, caps: 1) } { V($country, "recusa", "recusam") }: não { V($country, "abre", "abrem") } mão de ser um país.
table-meter-release = { ART($country, caps: 1) } { V($country, "recusa", "recusam") }: não { V($country, "abre", "abrem") } mão de terra para um país novo.
table-meter-border = { ART($country, caps: 1) } { V($country, "recusa", "recusam") } reconhecer a fronteira: { V($country, "reivindica", "reivindicam") } terra do outro lado.
table-meter-clause = Rever a cláusula
table-meter-line = 0: o aceite começa aqui
table-account-open = Ver conta
table-account-close = Esconder conta
table-of-gdp = % do PIB { DE($country) }
table-states-none = escolha os estados
table-states-more = { $first } e mais { $n }
table-meter-cash = { ART($country, caps: 1) } não { V($country, "tem", "têm") } como pagar isso à vista.
table-meter-member = Outro membro do lado { DE($country) } recusa a sua parte.
table-meter-victory = { ART($country, caps: 1) } { V($country, "aceita", "aceitam") }: é o que { V($country, "foi", "foram") } buscar na guerra.
table-term-war-end = Fim da guerra
table-likely-use = Pôr na mesa o que aceitaria
table-drawer-money = Dinheiro
table-drawer-land = Território
table-drawer-security = Segurança
table-drawer-trade = Comércio e moeda
table-drawer-politics = Política
table-drop-here = Arraste uma cláusula para cá.
table-put-here = Pôr aqui: { $clause }
table-swap = Passar para o outro lado
table-shelf-hint = Arraste para o lado que dá, ou clique para pegar.
table-shelf-held = Agora escolha o lado que dá.
table-shelf-mine = Escolha o que você dá.
table-shelf-theirs = Escolha o que você pede.
table-term-unknown = o conjunto
table-blocked = Uma proposta igual foi recusada em { $refused }; ela só volta à mesa em { $back }.
table-deadline = { ART($country, caps: 1) } { V($country, "tem", "têm") } { N($weeks, "semana", "semanas") } para responder; o governo responde na segunda-feira seguinte.
table-refusal-empty = Acrescente uma cláusula para propor.
table-refusal-recognition = Tire as cláusulas marcadas: sem reconhecimento mútuo, só cabem reconhecimento e trocas de uma vez.
table-refusal-limits = Ajuste os parâmetros marcados: estão fora dos limites do catálogo.
table-refusal-at-sight = Baixe o pagamento marcado ou passe o que falta para dívida.
table-refusal-cooldown = Mude a proposta: a igual está bloqueada.
table-weighing = Fazendo a conta…
table-propose = Propor
table-send-counter = Enviar a contraproposta
table-counter-drop = Desistir da contraproposta
table-received-title = Proposta recebida: { $country }
table-round = Rodada { $round } de 3.
table-answer-by = Responda até { $date }; sem resposta, a proposta vence e fica recusada.
table-accept = Aceitar
table-refuse = Recusar
table-counter = Contrapropor…
table-accept-confirm = Aceitar assina o acordo: as cláusulas de uma vez agem na assinatura, as outras valem enquanto o acordo vigorar.
table-refuse-confirm = Recusar fecha a proposta; uma igual só volta à mesa daqui a 6 meses.
table-accept-yes = Assinar o acordo
table-refuse-yes = Recusar a proposta
table-answer-back = Voltar
table-last-round = Terceira rodada: não cabe mais contraproposta.
table-received = { ART($country, caps: 1) } { V($country, "propõe", "propõem") } um acordo ({ $count ->
    [one] { $weeks } semana
   *[other] { $weeks } semanas
})
table-land-received-buy = { ART($country, caps: 1) } { V($country, "quer", "querem") } comprar terra ({ $count ->
    [one] { $weeks } semana
   *[other] { $weeks } semanas
})
table-land-received-sell = { ART($country, caps: 1) } { V($country, "quer", "querem") } vender terra ({ $count ->
    [one] { $weeks } semana
   *[other] { $weeks } semanas
})
table-land-buys = { ART($country, caps: 1) } { V($country, "quer", "querem") } comprar: { $land }
table-land-sells = { ART($country, caps: 1) } { V($country, "quer", "querem") } vender: { $land }
table-land-why-history = Um caso da história: uma oferta por esta terra foi feita de verdade nesta época.
table-land-why-claim = Motivo: { ART($country) } { V($country, "reivindica", "reivindicam") } esta terra.
table-land-why-arrears = Motivo: { ART($country) } { V($country, "deve a outro governo e está", "devem a outro governo e estão") } em atraso.
table-land-price = Preço da terra
table-land-price-rule = O preço é o que a terra produz em { $years } anos.
table-land-offer = Pagamento oferecido
table-land-treasury = Seu Tesouro hoje
table-land-treasury-after = Seu Tesouro depois
table-land-map = Ver no mapa
table-section = Mesa de negociação
table-outgoing = Proposta { A($country) } em { $date }: aguardando resposta.
table-closed-signed = Acordo com { ART($country) } assinado em { $date }.
table-closed-refused-them = { ART($country, caps: 1) } { V($country, "recusou", "recusaram") } em { $date }; pesou { $term }.
table-closed-refused-me = Você recusou a proposta recebida ({ $country }) em { $date }.
table-closed-countered = Contraproposta na rodada com { ART($country) } em { $date }.
table-closed-lapsed = A proposta com { ART($country) } venceu em { $date }.
table-closed-failed = A proposta com { ART($country) } não pôde ser cumprida ({ $date }).
table-revise-of = Dívida: { $treaty }
table-annuity-label = Anuidade
table-param-grace = Carência
table-renegotiate-title = Renegociar a dívida
table-peace-title = Propor a paz

## Acordos do país (Agendas): em vigor, quebras, reputação, denúncia
agreements-open = Acordos do país ({ $n } em vigor)
agreements-title = Acordos do país
agreements-basis = Os acordos em vigor de que o país é parte, as quebras que o tocam e a reputação de cada país. Daqui se denuncia um acordo.
agreements-in-force = Em vigor ({ $n })
agreements-none = Nenhum acordo em vigor.
agreements-in-play = Acordo de { $year }
treaty-in-play = Acordo assinado em jogo
treaty-overlord_defence = Defesa devida ao súdito
agreements-parties = { ART($a, caps: 1) } com { ART($b) }, assinado em { $year }
agreements-term = prazo de { N($years, "ano", "anos") }, até { $end }
agreements-term-clauses = até { $end }
agreements-term-none = sem prazo
agreements-notice = aviso de { N($years, "ano", "anos") } para denunciar
agreements-notice-none = sem aviso: denunciar é quebra
agreements-clause = { $clause }: { $givers } dá { A($receivers) }
agreements-clause-until = { $line } (até { $until })
agreements-denounce = Denunciar…
agreements-denounce-off = Com a mesa de negociação desligada, a denúncia não é processada nesta partida.
agreements-denounce-sent = Denúncia enviada; a mesa a processa na segunda-feira.
agreements-denounce-notice = Com o aviso de { N($years, "ano", "anos") }, o acordo acaba em { $year }, sem quebra: até lá, as cláusulas valem.
agreements-denounce-breach = Este acordo não tem aviso: denunciar agora é quebra de cada cláusula que o país dá ({ $clauses }). Cada parte prejudicada ganha uma causa contra o país, e a reputação sofre.
agreements-denounce-nothing-given = o país não dá nenhuma cláusula
agreements-denounce-breach-last = Último passo: o acordo acaba agora, como quebra. Um ponto de restauração é gravado antes.
agreements-denounce-yes = Denunciar com aviso
agreements-denounce-breach-next = Quero quebrar o acordo…
agreements-denounce-breach-yes = Quebrar o acordo
agreements-keep = Manter o acordo
agreements-breaches = Quebras
agreements-breaches-none = Nenhuma quebra que toque o país.
agreements-breaches-only-exits = Nenhuma além das saídas ditas em Encerrados.
agreements-breach = { $date }: { ART($by) } { V($by, "quebrou", "quebraram") } { $clause } ({ $treaty }), contra { ART($harmed) }; { $cause }; valor: { $value }.
agreements-breach-repeated = De { $since } a { $date }, { N($times, "vez", "vezes") }: { ART($by) } { V($by, "quebrou", "quebraram") } { $clause } ({ $treaty }), contra { ART($harmed) }; { $cause }; valor da última: { $value }.
agreements-cause-held = O país tem uma causa contra { ART($country) } (valor: { $value }).
agreements-cause-faced = { ART($country, caps: 1) } { V($country, "tem", "têm") } uma causa contra o país (valor: { $value }).
agreements-reputation = Reputação
agreements-reputation-off = A reputação está desligada nesta partida: as quebras ficam no registro, mas não pesam nas promessas.
agreements-reputation-basis = O que as promessas quebradas de cada país pesam, em dinheiro e em parte do PIB dele: a geral, e a de segurança (defesa, aliança, neutralidade, não agressão). Uma promessa vale menos na proporção dela; perde um décimo por ano.
agreements-col-country = País
agreements-col-general = Geral
agreements-col-security = Segurança
agreements-reputation-value = { $money } ({ $share } do PIB)
agreements-us = { $country } (nós)
agreements-ended = Encerrados
agreements-ended-line = { $name }: { $parties }, de { $signed } a { $ended }.
agreements-left = Rompido em { $date }: { ART($by) } { V($by, "saiu", "saíram") } sem aviso, contra { ART($harmed) }; quebra de { $value }.
agreements-left-clauses = Cláusulas quebradas: { $clauses }.
agreements-peace-holds = A paz segura o par contra as crises da IA ({ $countries }): nenhuma contra nós enquanto este acordo vale, nem por { $months ->
    [1] 1 mês
   *[other] { $months } meses
} depois do fim.
agreements-peace-holds-years = A paz segura o par contra as crises da IA ({ $countries }): nenhuma contra nós enquanto este acordo vale, nem por { $years ->
    [1] 1 ano
   *[other] { $years } anos
} depois do fim.
agreements-peace-held-until = A paz ainda segura o par contra as crises da IA ({ $countries }): nenhuma contra nós até { $until }.
breach-call-unanswered = chamada de guerra sem resposta
breach-service-unpaid = serviço da dívida não pago
breach-test-failed = cláusula descumprida no teste do mês
breach-repudiated = dívida repudiada
breach-attacked = ataque contra quem tinha a promessa de não agressão
breach-denounced = denúncia sem aviso
agreements-parties-all = Entre { ART($a) }, assinado em { $year }
agreements-clause-mutual = { $clause }: de cada parte às outras
agreements-value-unmeasured = ainda não medido

# FN16: os pactos que outros países deixaram.
agreements-exits = Pactos rompidos entre outros países
agreements-exits-basis = A IA deixa o pacto de segurança cuja defesa não honraria. Sem aviso no tratado, ela o quebra, e a quebra pesa na sua reputação de segurança.
agreements-exits-none = Nenhum entre outros países.
agreements-exit = { $date }: { ART($by) } { V($by, "deixou", "deixaram") } { $treaty }, com { ART($partners) }; quebra de { $value }.
