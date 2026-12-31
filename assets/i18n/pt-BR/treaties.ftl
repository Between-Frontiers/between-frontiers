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
clause-supply = Contrato de fornecimento
clause-supply-effect = Quem dá vende a quem recebe uma quantidade de um produto todo ano, antes dos compradores de casa.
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
say-supply = { ART($giver, caps: 1) } { V($giver, "fornece", "fornecem") } um produto { A($receiver) }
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
idle-supply = Os contratos de fornecimento estão desligados nesta partida.
idle-war = Só vale com a guerra ligada nesta partida.
empty-union = A união aduaneira em vigor já zerou a tarifa entre os dois.
empty-union-here = A união aduaneira desta proposta já zera a tarifa entre os dois.
empty-tariff = A tarifa entre os dois já é de { $rate }: esta cláusula não a baixa.
empty-tariff-none = A tarifa entre os dois já é zero.
empty-until = Um acordo em vigor já diz o mesmo até { $year }. Um prazo que passe disso o estende.
empty-in-force = Um acordo em vigor já diz o mesmo, sem prazo.
empty-twice = Outra cláusula desta proposta já diz o mesmo.
empty-stills = Enquanto a união durar, a preferência ou o teto de tarifa que já existe entre os dois fica sem efeito.
empty-dropped = A preferência ou o teto de tarifa saiu da proposta: a união aduaneira já zera a tarifa.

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
table-loan-title = Empréstimo entre governos
table-propose-to = Propor acordo { A($country) }…
table-counter-title = Contraproposta
table-off = A mesa de negociação está desligada nesta partida.
table-pick-country = Selecione no mapa o país a quem propor, ou escolha pelo nome.
table-gives = { ART($country, caps: 1) } { V($country, "dá", "dão") }
table-gives-side = O lado { DE($country) } dá
table-gives-nothing = Nada por enquanto.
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
table-param-quantity = Quantidade por ano
table-param-price = Preço combinado
table-param-discount = Diferença para o preço mundial
table-per-year = { $money } por ano
table-annuity = Anuidade: { $money }
table-recognition-border = Com as fronteiras de hoje
table-out-of-limits = { $param } fora do limite do catálogo.
table-unrecognised = As partes não se reconhecem: esta cláusula não pode ser assinada sem reconhecimento mútuo.
table-at-sight = { ART($country, caps: 1) } { V($country, "paga", "pagam") } à vista até { $limit }.
table-at-sight-credit = Caixa { $cash } mais crédito { $credit }. Crédito: um ano do déficit que a regra do orçamento já admite.
table-at-sight-over = O Tesouro { DE($country) } paga à vista até { $limit }: falta o resto.
table-accept-at-sight = Falta dinheiro à vista para aceitar.
table-accept-at-sight-counter = { table-accept-at-sight } Contraproponha.
table-clause-mine = Vale { $value } para você.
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
table-coalition = A paz das duas coalizões
table-coalition-hint = Cada membro aceita a sua parte pela própria conta, que soma o fim da guerra. A paz só é assinada se todo membro do seu lado sem jogador aceitar.
table-coalition-mine = Do seu lado
table-coalition-theirs = Do outro lado
table-coalition-member = { $country }: { $part }
table-coalition-war-end-only = só o fim da guerra
table-coalition-war-end = Inclui o fim da guerra: { $value }
table-coalition-accepts = { ART($country, caps: 1) } { V($country, "aceita", "aceitam") } a sua parte.
table-coalition-refuses = { ART($country, caps: 1) } { V($country, "recusa", "recusam") } a sua parte; pesou { $term }. A paz não é assinada.
table-coalition-refuses-even = { ART($country, caps: 1) } { V($country, "recusa", "recusam") } a sua parte, que não traz ganho. A paz não é assinada.
table-meter-no = Recusa
table-meter-yes = Aceita
table-meter-empty = Ponha uma cláusula na mesa: o ponteiro mostra o que falta para { ART($country) } aceitar.
table-meter-unpriced = { ART($country, caps: 1) } { V($country, "recusa", "recusam") }: a mesa não põe preço nestas cláusulas, então falta algo que valha para o outro lado.
table-meter-accepts = { ART($country, caps: 1) } { V($country, "aceita", "aceitam") }: { V($country, "ganha", "ganham") } { $money }.
table-meter-short = Faltam { $money } para { ART($country) } aceitar.
table-meter-own = É a proposta { DE($country) }: { V($country, "aceita", "aceitam") } como está.
table-meter-own-even = { ART($country, caps: 1) } { V($country, "aceita", "aceitam") }: vale o mesmo que a proposta que fez.
table-meter-even = { ART($country, caps: 1) } { V($country, "recusa", "recusam") }: nem ganha nem perde. Qualquer ganho basta.
table-meter-even-accepts = { ART($country, caps: 1) } { V($country, "aceita", "aceitam") }: nem ganha nem perde, e a guerra acaba.
table-meter-land = { ART($country, caps: 1) } { V($country, "recusa", "recusam") }: { $land } não { $count ->
    [one] está
   *[other] estão
} à venda.
table-meter-union = { ART($country, caps: 1) } { V($country, "recusa", "recusam") }: não { V($country, "abre", "abrem") } mão de ser um país.
table-meter-release = { ART($country, caps: 1) } { V($country, "recusa", "recusam") }: não { V($country, "abre", "abrem") } mão de terra para um país novo.
table-meter-border = { ART($country, caps: 1) } { V($country, "recusa", "recusam") } reconhecer a fronteira: { V($country, "reivindica", "reivindicam") } terra do outro lado.
table-meter-clause = Rever a cláusula
table-meter-line = 0: o aceite começa aqui
table-states-none = escolha os estados
table-states-more = { $first } e mais { $n }
table-meter-cash = { ART($country, caps: 1) } não { V($country, "tem", "têm") } como pagar isso à vista.
table-meter-loan = { ART($country, caps: 1) } não { V($country, "empresta", "emprestam") }: o devedor está fora do mercado ou já deve demais.
table-meter-member = Outro membro do lado { DE($country) } recusa a sua parte.
table-meter-victory = { ART($country, caps: 1) } { V($country, "aceita", "aceitam") }: é o que { V($country, "foi", "foram") } buscar na guerra.
table-term-war-end = Fim da guerra
table-drawer-money = Dinheiro
table-drawer-land = Território
table-drawer-security = Segurança
table-drawer-trade = Comércio e moeda
table-drawer-politics = Política
table-deadline = { ART($country, caps: 1) } { V($country, "tem", "têm") } { N($weeks, "semana", "semanas") } para responder; o governo responde na segunda-feira seguinte.
table-refusal-empty = Acrescente uma cláusula para propor.
table-refusal-recognition = Tire as cláusulas marcadas: sem reconhecimento mútuo, só cabem reconhecimento e trocas de uma vez.
table-refusal-nothing = Retire a cláusula marcada: ela não muda nada entre os dois.
table-refusal-limits = Ajuste os parâmetros marcados: estão fora dos limites do catálogo.
table-refusal-good = Escolha o produto do contrato marcado, ou tire a cláusula.
table-refusal-at-sight = Baixe o pagamento marcado ou passe o que falta para dívida.
table-refusal-cannot = Tire ou troque a cláusula que não pode ser cumprida.
table-refusal-cooldown = Mude a proposta: a igual está bloqueada.
table-weighing = Fazendo a conta…
table-propose = Propor
table-accept-as-is = Aceitar como está
table-send-counter = Enviar a contraproposta
table-counter-drop = Desistir da contraproposta
table-received-title = Proposta recebida: { $country }
table-surrender-title = Rendição: { $country }
table-peace-received-title = Proposta de paz: { $country }
table-surrender = { ART($country, caps: 1) } se { V($country, "rende", "rendem") } (responder até { $date })
table-yields = { ART($country, caps: 1) } { V($country, "pede", "pedem") } a paz e { V($country, "cede", "cedem") } o que está no acordo (responder até { $date })
table-peace-received = { ART($country, caps: 1) } { V($country, "propõe", "propõem") } a paz (responder até { $date })
table-surrender-what = { ART($country, caps: 1) } se { V($country, "rende", "rendem") } e { V($country, "aceita", "aceitam") } a anexação ao seu país. Se você aceitar, a guerra acaba.
table-yields-what = { ART($country, caps: 1) } { V($country, "pede", "pedem") } a paz e { V($country, "cede", "cedem") } o que está abaixo. Se você aceitar, a guerra acaba.
table-peace-what = { ART($country, caps: 1) } { V($country, "propõe", "propõem") } a paz. Se você aceitar, a guerra acaba.
table-surrender-refuse = Se você recusar, a guerra continua, e { ART($country) } não { V($country, "repete", "repetem") } esta rendição por { $months } meses.
table-peace-refuse = Se você recusar, a guerra continua, e { ART($country) } não { V($country, "repete", "repetem") } esta proposta por { $months } meses.
table-round = Rodada { $round } de 3.
table-peace-stays = O pedido vale enquanto quem o fez quiser sair da guerra. Recusado, o mesmo pedido só volta em seis meses.
table-peace-doubts = Quem pediu já não quer sair da guerra e retira o pedido em { $date }. Aceite antes disso.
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
table-asks-guarantee = { ART($country, caps: 1) } { V($country, "pede", "pedem") } que { ART($me) } { V($me, "garanta", "garantam") } a fronteira { $article ->
    [a] dela
    [as] delas
    [os] deles
   *[other] dele
}
table-gives-guarantee = { ART($country, caps: 1) } { V($country, "oferece", "oferecem") } garantir a nossa fronteira
table-received-asks-guarantee = { ART($country, caps: 1) } { V($country, "pede", "pedem") } a nossa garantia ({ $count ->
    [one] { $weeks } semana
   *[other] { $weeks } semanas
})
table-received-gives-guarantee = { ART($country, caps: 1) } { V($country, "oferece", "oferecem") } garantia ({ $count ->
    [one] { $weeks } semana
   *[other] { $weeks } semanas
})
table-pact-why-enemy = Motivo: { ART($enemy) } { V($enemy, "é", "são") } o maior inimigo dos dois países.
table-pact-why-free = Motivo: o maior inimigo do outro lado é { ART($enemy) }, e o pacto evita uma segunda frente conosco.
table-pact-why-gone = O motivo da proposta já não vale: os inimigos principais dos dois lados mudaram.
table-pact-sends = O que podemos enviar hoje
table-pact-receives = O que o outro lado pode nos enviar hoje
table-pact-by-land = { $men } homens, por terra
table-pact-by-sea = { $men } homens, por mar
table-pact-nothing = Nada: não há caminho por terra, nem porto e marinha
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
table-closed-refused-nothing = { ART($country, caps: 1) } { V($country, "recusou", "recusaram") } em { $date }: o acordo não trazia ganho nenhum. Ofereça algo.
table-closed-refused-me = Você recusou a proposta recebida ({ $country }) em { $date }.
table-closed-countered = Contraproposta na rodada com { ART($country) } em { $date }.
table-closed-lapsed = A proposta com { ART($country) } venceu em { $date }.
table-closed-failed = A proposta com { ART($country) } não pôde ser cumprida ({ $date }): { $why }. Nada foi pago nem cedido.
table-closed-again = A mesma proposta só volta em { $back }; mudar qualquer valor, prazo ou cláusula já libera.
table-why-cash = { ART($country) } { V($country, "tem", "têm") } menos dinheiro à vista do que o acordo pede
table-why-not-held = { ART($country) } já não { V($country, "tem", "têm") } { $state }, que está no acordo
table-why-gone = { ART($country) } já não { V($country, "existe", "existem") } como país
table-why-exists = o país que o acordo criaria já existe
table-why-whole = { ART($country) } { V($country, "ficaria", "ficariam") } sem nenhum estado; para isso, proponha a união
table-why-limits = um dos valores do acordo passa do limite permitido
table-why-union = a união aduaneira já zerou a tarifa entre os dois
table-why-tariff = uma das cláusulas não baixa a tarifa de hoje
table-why-agreed = um acordo em vigor já diz o mesmo que uma das cláusulas
table-why-no-state = falta escolher os estados
table-why-other = uma das cláusulas não pode ser cumprida
table-takes-whole = Leva o país inteiro: { ART($country) } { V($country, "deixa", "deixam") } de existir e { V($country, "passa", "passam") } a fazer parte { DE($into) }.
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
agreements-done = { $line } (cumprido na assinatura)
agreements-not-done = { $line } (não aconteceu)
agreements-failed = Aceitos e não cumpridos
agreements-failed-line = Acordo com { ART($country) }, { $date }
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
breach-undelivered = mercadoria do contrato não entregue
agreements-parties-all = Entre { ART($a) }, assinado em { $year }
agreements-clause-mutual = { $clause }: de cada parte às outras
agreements-value-unmeasured = ainda não medido

# FN16: os pactos que outros países deixaram.
agreements-exits = Pactos rompidos entre outros países
agreements-exits-basis = A IA deixa o pacto de segurança cuja defesa não honraria. Sem aviso no tratado, ela o quebra, e a quebra pesa na sua reputação de segurança.
agreements-exits-none = Nenhum entre outros países.
agreements-exit = { $date }: { ART($by) } { V($by, "deixou", "deixaram") } { $treaty }, com { ART($partners) }; quebra de { $value }.

# A folha do acordo: o que cada lado dá, uma cláusula por linha, sem repetir quem dá.
sheet-cede_states = { V($giver, "cede", "cedem") } { $value }
sheet-release_country = { V($giver, "cria", "criam") } um país com terra sua
sheet-union = { V($giver, "passa", "passam") } a fazer parte { DE($receiver) }
sheet-debt = { V($giver, "fica", "ficam") } a dever { $value }
sheet-assume_debt = { V($giver, "passa", "passam") } { $value } da dívida de mercado
sheet-assume_debt-set = { V($giver, "passa", "passam") } dívida de mercado
sheet-revise_debt = { V($giver, "revê", "reveem") } a dívida, para { $value }
sheet-payment = { V($giver, "paga", "pagam") } { $value } à vista
sheet-techniques = { V($giver, "passa", "passam") } técnicas
sheet-recognition = { V($giver, "reconhece", "reconhecem") } { ART($receiver) }
sheet-recognition-border = { V($giver, "reconhece", "reconhecem") } { ART($receiver) } e as fronteiras de hoje
sheet-non_aggression = não { V($giver, "ataca", "atacam") } { ART($receiver) }
sheet-defence = { V($giver, "defende", "defendem") } { ART($receiver) }
sheet-consultation = { V($giver, "consulta", "consultam") } { ART($receiver) }
sheet-border_guarantee = { V($giver, "garante", "garantem") } a fronteira { DE($receiver) }
sheet-demilitarized = { V($giver, "tira", "tiram") } a tropa de { $value }
sheet-arms_limit = { V($giver, "limita", "limitam") } as próprias armas
sheet-base = { V($giver, "dá", "dão") } uma base em { $value }
sheet-passage = { V($giver, "dá", "dão") } passagem às tropas { DE($receiver) }
sheet-occupation = { V($giver, "aceita", "aceitam") } ocupação em { $value }
sheet-tariff_cap = { V($giver, "limita", "limitam") } a { $value } a tarifa sobre bens { DE($receiver) }
sheet-tariff_cap-set = { V($giver, "limita", "limitam") } a tarifa sobre bens { DE($receiver) }
sheet-tariff_preference = { V($giver, "baixa", "baixam") } em { $value } a tarifa sobre bens { DE($receiver) }
sheet-tariff_preference-set = { V($giver, "baixa", "baixam") } a tarifa sobre bens { DE($receiver) }
sheet-customs_union = { V($giver, "adota", "adotam") } a tarifa { DE($receiver) }
sheet-currency_peg = { V($giver, "segue", "seguem") } a moeda { DE($receiver) }
sheet-monetary_union = { V($giver, "usa", "usam") } a mesma moeda que { ART($receiver) }
sheet-capital_protection = { V($giver, "protege", "protegem") } o capital { DE($receiver) }
sheet-financial_control = { V($giver, "entrega", "entregam") } o controle da receita
sheet-tribute = { V($giver, "paga", "pagam") } tributo de { $value } por ano
sheet-supply = { V($giver, "fornece", "fornecem") } { $value } por ano
sheet-supply-pick = { V($giver, "fornece", "fornecem") } um produto, a escolher
sheet-foreign_policy = só { V($giver, "assina", "assinam") } tratado com o aval { DE($receiver) }
sheet-intervention = { V($giver, "aceita", "aceitam") } leis impostas de fora
sheet-minorities = { V($giver, "protege", "protegem") } a comunidade nomeada
sheet-troops_quota = { V($giver, "empresta", "emprestam") } tropas
sheet-offence = { V($giver, "ataca", "atacam") } ao lado { DE($receiver) }
sheet-neutrality = não { V($giver, "ajuda", "ajudam") } inimigos { DE($receiver) }
sheet-military_cooperation = { V($giver, "abriga", "abrigam") } armas e treino { DE($receiver) }
sheet-states-none = estados a escolher

sheet-gives = { $country } { V($country, "dá", "dão") }
sheet-gives-count = { sheet-gives } · { $n }
sheet-gives-part = { sheet-gives } · { $from }–{ $to } de { $n }
sheet-on-account = na conta { DE($country) }
sheet-on-account-tip = Peso de cada cláusula na conta { DE($country) }, em dólares internacionais.
sheet-make-active = As cláusulas clicadas passam a entrar aqui.
sheet-empty-active = A cláusula clicada entra aqui
sheet-empty-other = Clique para pôr cláusulas deste lado
sheet-above = mais { $n } acima
sheet-below = mais { $n } abaixo
sheet-no-weight = Existe e não pesa na resposta.
sheet-veto = veto
sheet-veto-all = Fora de venda
sheet-veto-land = Fora de venda: { $land }
sheet-veto-other = Sem preço
sheet-off-limits = fora do limite
sheet-unrecognised = sem reconhecimento
sheet-nothing = não muda nada
sheet-no-cash = falta caixa
sheet-swap = Passar para { ART($country) }
sheet-remove = Retirar
sheet-states-map = Escolher no mapa
sheet-states-list = Escolher na lista
sheet-param-of-gdp = { $param } (% do PIB)

sheet-both = Os dois se obrigam
sheet-notice = Aviso prévio
sheet-more = +{ $n }
sheet-landing = + { $clause }

sheet-clauses = Cláusulas
sheet-puts-in = Põe em: { $country } { V($country, "dá", "dão") }
sheet-puts-in-both = Põe em: os dois
sheet-puts-in-tip = Troca o lado em que a cláusula clicada entra.
sheet-drawer-politics = Governo
sheet-idle = Sem efeito: { N($n, "cláusula", "cláusulas") }
sheet-idle-assume_debt = Sem efeito: não transfere a dívida
sheet-idle-techniques = Sem efeito: não passa técnicas
sheet-idle-recognition = Sem efeito: falta a fronteira
sheet-idle-consultation = Sem efeito: não obriga a nada
sheet-idle-demilitarized = Sem efeito: a guerra não a lê
sheet-idle-passage = Sem efeito: não abre caminho
sheet-idle-occupation = Sem efeito: não põe tropas
sheet-idle-currency_peg = Sem efeito: não fixa a taxa
sheet-idle-monetary_union = Sem efeito: sem moeda comum
sheet-idle-capital_protection = Sem efeito: não protege
sheet-idle-financial_control = Sem efeito: não arrecada
sheet-idle-intervention = Sem efeito: não impõe lei
sheet-idle-minorities = Sem efeito: as leis não a leem
sheet-idle-troops_quota = Sem efeito: não passa tropas
sheet-idle-tariff = Sem efeito: tarifas desligadas
sheet-idle-supply = Sem efeito: contratos desligados
sheet-idle-war = Sem efeito: guerra desligada
sheet-shut-union = Sem efeito: a união já a zerou
sheet-shut-tariff = Sem efeito: a tarifa já é zero
sheet-shut-agreed = Sem efeito: já está em vigor
sheet-shut-open = Clique para abrir o acordo.

sheet-at-sight = À vista: { $money }
sheet-at-sight-cash = À vista: { $money } · caixa { $limit }
sheet-propose-anyway = Propor mesmo assim
sheet-use-counter = Pôr na mesa o que { ART($country) } { V($country, "aceitaria", "aceitariam") }
sheet-map = Trocar país no mapa

sheet-account = Conta { DE($country) }
sheet-account-open = Ver conta
sheet-account-close = Fechar conta
sheet-balance = Saldo { DE($country) }
sheet-balance-is = Saldo { DE($country) }: { $money }
sheet-balance-own = Saldo na proposta original
sheet-balance-security = Segurança do pacto, já nas linhas
sheet-own-clause = Já estava na proposta: não muda a resposta.
sheet-balance-rest = Outras parcelas
sheet-balance-lines = O resto do saldo está nas linhas das folhas.
sheet-weightless = Não pesa na resposta
sheet-idle-title = Sem efeito no tratado
sheet-round = rodada { $n } de 3
sheet-round-tip = Rodada da negociação; a terceira é a última.
sheet-rail-no = não aceita
sheet-rail-yes = aceita
sheet-rail-tip = Cada metade da régua vale { $money }.

out-write = Monte a proposta
out-write-line = Clique numa cláusula ou arraste-a para um lado
out-weighing = Fazendo a conta…
out-cash-mine = Passa do caixa em { $money }
out-cash-theirs = { ART($country, caps: 1) } não { V($country, "tem", "têm") } como pagar { $money } à vista
out-cash-line = Caixa: { $money }
out-no-loan = { ART($country, caps: 1) } não { V($country, "empresta", "emprestam") }
out-loan-excluded = Seu calote é recente: ninguém lhe empresta até { $year }. Só se o acordo baixar o serviço das dívidas de hoje
out-loan-service = O serviço da sua dívida toma { $share } da receita, acima de { $limit }. Só se o acordo o baixar
out-loan-interest = Os seus juros tomam { $share } da receita, acima de { $limit }. Só se o acordo baixar o serviço da dívida
out-loan-tip = Renegocie no livro de dívidas uma dívida com este mesmo país e peça o empréstimo no mesmo acordo: ele vale se, somadas as parcelas, você pagar menos por ano do que hoje.
out-loan-history = Com o seu histórico de calotes, pede { $rate } ao ano
out-loan-rate = Pelo próprio juro e pelo risco, pede { $rate } ao ano
out-loan-at-most = Aceita pagar até { $rate } ao ano: o mercado lhe cobra perto disso
out-loan-past = . É mais do que a mesa permite: ofereça outra coisa em troca
out-loan-never = Nenhum juro paga o risco: peça menos, ou ofereça outra coisa em troca
out-loan-no-need = Nem sem juros este empréstimo lhe serve
out-loan-use = Usar { $rate }
out-cannot = A proposta não pode ser assinada
out-again = Proposta igual já recusada
out-again-line = Ela só volta em { $back }. Mudar qualquer valor, prazo ou cláusula já libera
out-no-land = { ART($country, caps: 1) } { V($country, "recusa", "recusam") }: não { V($country, "vende", "vendem") } { $land }
out-no-union = { ART($country, caps: 1) } { V($country, "recusa", "recusam") }: não { V($country, "abre", "abrem") } mão de ser um país
out-no-release = { ART($country, caps: 1) } { V($country, "recusa", "recusam") }: não { V($country, "abre", "abrem") } mão de terra para um país novo
out-no-border = { ART($country, caps: 1) } { V($country, "recusa", "recusam") }: { V($country, "reivindica", "reivindicam") } terra do outro lado
out-fights-on = { ART($country, caps: 1) } não { V($country, "assina", "assinam") } o próprio fim enquanto { V($country, "puder", "puderem") } lutar
out-fights-on-line = Dinheiro não muda isso. Peça só parte da terra, ou vença a guerra primeiro
out-veto-line = Não tem preço. Sem ela, { ART($country) } { V($country, "volta", "voltam") } a fazer a conta
out-member = Outro membro do lado { DE($country) } recusa a sua parte
out-member-line = A paz só é assinada se todos aceitarem
out-accepts = { ART($country, caps: 1) } { V($country, "aceita", "aceitam") }
out-victory-line = É o que { V($country, "foi", "foram") } buscar na guerra
out-own = É a proposta { DE($country) }: { V($country, "aceita", "aceitam") }
out-own-line = Mude uma cláusula para negociar, ou aceite como está
out-own-balance = Saldo { DE($country) }: { $money }; na proposta original, { $own }
out-pays-for-nothing = { ART($country, caps: 1) } { V($country, "paga", "pagam") } sem receber nada
out-gives-for-nothing = { ART($country, caps: 1) } { V($country, "dá", "dão") } sem receber nada
out-counters = { ART($country, caps: 1) } { V($country, "faz", "fazem") } contraproposta
out-refuses = { ART($country, caps: 1) } { V($country, "recusa", "recusam") }
out-last-round = Última rodada: não cabe contraproposta
out-even-line = Saldo zero: qualquer ganho basta
out-even-peace-line = Saldo zero: a guerra acaba sem custo
out-unpriced-line = Cláusulas sem preço: { ART($country) } { V($country, "precisa", "precisam") } ganhar algo
out-if-dropped = Se soltar aqui: { $title }
out-adjust = Ajustar o pagamento
out-to-debt = Passar o que falta para dívida
out-see = Ver a cláusula
out-recognise = Trocar por reconhecimento mútuo
out-weighs = pesa mais: { $term }
out-gains-nothing = O acordo não traz ganho nenhum { A($country) }. Ofereça algo
out-will-fights = Ainda quer a guerra: só assina se ganhar algo
out-will-holds = Assina uma paz sem perda, mas não paga por ela
out-will-land = { ART($country, caps: 1) } { V($country, "recusa", "recusam") }: não { V($country, "cede", "cedem") } terra enquanto { V($country, "quiser", "quiserem") } a guerra
out-keeps-land = { ART($country, caps: 1) } { V($country, "recusa", "recusam") }: não { V($country, "cede", "cedem") } { $land }
out-keeps-land-why = { $count ->
    [one] Não está ocupado nem é terra que você reivindica, e o apoio à guerra ainda é { $support }
   *[other] Não estão ocupados nem são terra que você reivindica, e o apoio à guerra ainda é { $support }
}
out-keeps-land-counter = { $count ->
    [one] Não cede { $land }: não está ocupado nem é terra que você reivindica, e o apoio à guerra ainda é { $support }
   *[other] Não cede { $land }: não estão ocupados nem são terra que você reivindica, e o apoio à guerra ainda é { $support }
}
out-keeps-land-tip = A terra que você ocupa ou reivindica sai sem preço. O resto custa menos quanto menor o apoio à guerra (hoje { $support }) e maior a parte da população ocupada (hoje { $occupied }). Um pagamento também cobre a diferença.
out-will-land-line = Retire a cláusula, ou siga na guerra até o governo querer sair
out-will-weighs = O que mais pesa contra o acordo: { $term }.
out-will-declared = { ART($country, caps: 1) } { V($country, "começou", "começaram") } esta guerra e não { V($country, "assina", "assinam") } uma paz sem ganho.
out-will-occupies = { ART($country, caps: 1) } { V($country, "ocupa", "ocupam") } terra do inimigo e não { V($country, "assina", "assinam") } uma paz sem ganho.
out-will-demand = { V($country, "Assina", "Assinam") } também se receber o que { V($country, "foi", "foram") } buscar na guerra.
out-will-still = { $weeks ->
    [one] Com { $weeks } semana sem avanço de nenhum lado, { V($country, "passa", "passam") } a aceitar uma paz sem perda.
   *[other] Com { $weeks } semanas sem avanço de nenhum lado, { V($country, "passa", "passam") } a aceitar uma paz sem perda.
}
out-will-support = { V($country, "Passa", "Passam") } a querer sair com o apoio à guerra abaixo de { $floor } (hoje { $support }).
out-will-power = Ou com o poder de combate abaixo de { $floor } do inimigo (hoje { $power }).
out-will-power-above = Ou com o poder de combate abaixo de { $floor } do inimigo (hoje é maior que o dele).
out-falls-support = O governo cai com o apoio à guerra abaixo de { $floor } (hoje { $support }).
out-falls-land = Ou com { $threshold } da população sob ocupação (hoje { $share }).
out-falls-countdown = { $weeks ->
    [0] O governo já está em contagem: cai nesta semana.
    [1] O governo já está em contagem: cai em 1 semana.
   *[other] O governo já está em contagem: cai em { $weeks } semanas.
}
out-falls-capital = Com a capital tomada, bastam { $capital } da população.
out-falls-colony = Enquanto tiver uma colônia livre, a ocupação não derruba o governo.
out-falls-ally = Enquanto um aliado lutar ao lado dele, a ocupação não derruba o governo.
peace-ends-war = Se { ART($country) } { V($country, "assinar", "assinarem") }, a guerra acaba e a ocupação entre os dois lados termina. A resposta sai na próxima segunda-feira.
peace-not-leaders = Este acordo não encerra a guerra. Só os líderes dos dois lados a encerram: { $ours } e { $theirs }.
peace-truce-term = Nenhum dos dois ataca o outro por { $years }.
peace-truce-open = Nenhum dos dois ataca o outro até um deles denunciar o acordo.
peace-offer = Oferecer mais { $money }
peace-drop = Tirar { $clause }
out-remove = Retirar a cláusula
out-nothing = { $clause }: não muda nada entre os dois
out-extend = Estender até { $year }
out-agreement = Ver o acordo
out-remove-land = { $count ->
    [one] Retirar a cessão do estado
   *[other] Retirar a cessão dos { $n } estados
}
out-edit-land = Editar cessão

## Contrato de fornecimento na mesa

supply-pick-good = Escolher o produto
supply-pick-good-tip = Os produtos que o vendedor pode prometer hoje: até metade do que produz em um ano e até o que o comprador procura.
supply-good-line = até { $most } por ano · { $price } cada
supply-sort-fits = Sobra e falta
supply-sort-money = Maior valor
supply-no-good = Hoje { ART($seller) } não { V($seller, "tem", "têm") } nada para prometer { A($buyer) }: falta produção em um ou procura no outro, ou os dois não comerciam.
supply-good-missing = Escolha o produto do contrato.
supply-price-world = Preço mundial
supply-price-agreed = Preço combinado
supply-firm = Firme
supply-intention = Intenção
supply-worth = Mercadoria: { $quantity } × { $price } = { $money } por ano.
supply-worth-term = Mercadoria: { $quantity } × { $price } = { $money } por ano, { $whole } em { $term }.
supply-over = Acima do que se pode prometer: até { $most } por ano.
supply-lower = Baixar para { $most }
supply-settled-none = As empresas pagam a mercadoria. Os Tesouros não acertam nada: o preço é o mundial.
supply-settled = As empresas pagam a mercadoria. Pela diferença para o preço mundial, o Tesouro { DE($payer) } paga ao { DE($paid) } { $money } por ano.
supply-intention-line = É uma meta: nada obriga a entrega nem há acerto. No comércio livre, { ART($buyer) } { V($buyer, "prefere", "preferem") } comprar { DE($seller) }.
supply-between = { DE($seller, caps: 1) } para { ART($buyer) }: { $before } → { $after } por ano.
supply-home = { $country }: preço { $price } → { $new }; acha { $met } → { $found } do que procura.
supply-why = { $good }: { ART($country) } só { V($country, "acha", "acham") } { $met } do que procura.
supply-force-world = { $good }: { $quantity } por ano, ao preço mundial.
supply-force-agreed = { $good }: { $quantity } por ano, a { $price } cada.
supply-force-under = { $good }: { $quantity } por ano, { $share } abaixo do preço mundial.
supply-force-over = { $good }: { $quantity } por ano, { $share } acima do preço mundial.
supply-force-intention = { $good }: meta de { $quantity } por ano. Nada obriga a entrega.
supply-force-starts = A entrega começa na segunda-feira.
supply-year = Em { $year }, foram entregues { $sent } de { $owed }.
supply-late = A conta deste ano inclui { $late } que faltaram em { $year }. Se a entrega dos dois anos ficar abaixo de 90 % do devido, é quebra.
supply-year-settled = Diferença para o preço mundial em { $year }: o Tesouro { DE($payer) } pagou ao { DE($paid) } { $money }.
supply-unpaid = O último acerto entre os Tesouros não foi pago.
supply-year-short = { $year }: { $sent } de { $owed }
supply-years = Anos anteriores: { $years }.
supply-outcome = { $good }: foram entregues { $sent } de { $owed } durante o contrato.
