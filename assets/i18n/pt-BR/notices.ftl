# Avisos entre as duas barras do alto: a pilha, a folha de cada aviso e a página nas Agendas.

notices-name = Avisos
notices-remove = Tirar da pilha
notices-fold = Recolher ao ícone
# No disco do aviso: o que falta para responder, em poucas letras.
notices-left-days = { $n ->
    [0] hoje
    [1] 1 dia
   *[other] { $n } dias
}
notices-left-weeks = { $n ->
    [0] < 1 sem.
   *[other] { $n } sem.
}
notices-more = { $n ->
    [1] Mais 1 aviso
   *[other] Mais { $n } avisos
}
notices-open-all = Ver todos
notices-history-title = Avisos desta sessão
notices-history-none = Nenhum aviso desde que a campanha foi aberta.
notices-nature-asks = Pede resposta
notices-nature-bad = Vai mal
notices-nature-own = Mudança
notices-nature-good = Boa notícia
notices-since = { $nature }, desde { $date }
notices-on = { $nature }, { $date }
notices-and-more = { $n ->
    [1] e mais 1
   *[other] e mais { $n }
}

## Para onde o aviso leva
notices-go-entry = Ver nas Agendas
notices-go-proposal = Ver a proposta
notices-go-surrender = Ver a rendição
notices-go-demand = Ver a exigência
notices-surrender = { ART($country, caps: 1) } se { V($country, "rende", "rendem") }
notices-surrender-line = { V($country, "Aceita", "Aceitam") } a anexação ao seu país. Se você aceitar, a guerra acaba.
notices-yields = { ART($country, caps: 1) } { V($country, "pede", "pedem") } a paz
notices-yields-line = { V($country, "Cede", "Cedem") } o que está no acordo e nada { V($country, "pede", "pedem") } em troca. Se você aceitar, a guerra acaba.
notices-peace = { ART($country, caps: 1) } { V($country, "propõe", "propõem") } a paz
notices-peace-line = Se você aceitar, a guerra acaba.
notices-answer-by = { $days ->
    [0] Responder até { $date } (hoje).
    [1] Responder até { $date } (1 dia).
   *[other] Responder até { $date } ({ $days } dias).
}
notices-go-war = Abrir a Guerra
notices-go-fleet = Abrir a Marinha
notices-go-supplies = Ver os suprimentos
notices-go-mobilize = Ver a mobilização
notices-go-money = Ver Moeda
notices-go-debt = Ver Dívida
notices-go-budget = Ver o Orçamento
notices-go-payroll = Ver a folha
notices-payroll-late = Folha do Estado atrasada
notices-payroll-late-line = O caixa está baixo: o Estado paga { $share } dos salários. O resto se perde.
notices-payroll-paid = Folha do Estado em dia
notices-payroll-paid-line = O Estado voltou a pagar os salários inteiros.
notices-go-history = Ver o trilho histórico
notices-go-research = Abrir a Pesquisa
notices-go-tech = Ver a tecnologia
notices-go-works = Ver as Obras
notices-go-line = Abrir a divisa
notices-go-laws = Ver as Leis
notices-go-trade = Ver no mapa do comércio

## Vários do mesmo tipo
notices-many-agenda-against = { $n } agendas contra nós
notices-many-push-against = { $n } povos cobram guerra contra nós
notices-many-border-refused = { $n } mudanças de fronteira não aconteceram
notices-many-order-refused = { $n } obras não começaram
notices-many-partner-left = { $n } pactos rompidos
notices-many-table-answer = { $n } respostas às nossas propostas
notices-many-trade-deal = { $n } notícias de acordos de comércio
notices-many-law = { $n } leis novas
notices-many-character = { $n } notícias de personagens
notices-many-technology = { $n } tecnologias prontas para a indústria
notices-many-large-work = { $n } grandes obras concluídas

## O que cada aviso conta
notices-answer-weeks = { $weeks ->
    [0] Responder nesta semana.
    [1] Responder em 1 semana.
   *[other] Responder em { $weeks } semanas.
}
notices-refused-line = Cabe a nós declarar ou recuar.
notices-offer-line = Uma pasta do governo pede a sua assinatura.
notices-war-allies = { $allies ->
    [1] Com 1 aliado.
   *[other] Com { $allies } aliados.
}
notices-mobilized-line = Nós não.
notices-agenda-line = { $name }, { $weight }.
notices-crowd-cause = { $country }: as ações caíram { $fall } ou mais desde o pico.
notices-partner-left-line = { ART($country, caps: 1) } { V($country, "saiu", "saíram") } do acordo.
notices-table-signed = { ART($country, caps: 1) } { V($country, "assinou", "assinaram") }
notices-deal-union = União aduaneira em vigor com { ART($country) }
notices-deal-tariffs = Acordo de tarifas em vigor com { ART($country) }
notices-deal-theirs = Tarifa média deles sobre nós: { $change }
notices-deal-ours = Nossa tarifa média sobre eles: { $change }
notices-deal-later = Cinco meses de acordo com { ART($country) }
notices-deal-exports = Exportação por ano, { $last } → ritmo de { $year }: { $change }
notices-deal-imports = Importação por ano, { $last } → ritmo de { $year }: { $change }
notices-table-refused = { ART($country, caps: 1) } { V($country, "recusou", "recusaram") } a nossa proposta
notices-table-lapsed = { ART($country, caps: 1) } não { V($country, "respondeu", "responderam") }
notices-table-failed = Acordo com { ART($country) } não cumprido
notices-tech = Tecnologia nova
notices-tech-line = Pronta para uso na indústria.
notices-practice-line = A prática já funciona.
notices-order-title = { $tech }: { $stage }
notices-order-prototype = O protótipo encomendado está pronto; a encomenda segue até a indústria
notices-order-industry = A indústria já pode usar; a encomenda terminou
notices-order-practice = A prática já funciona; a encomenda terminou
notices-order-innovation = A prática já funciona; o programa segue até o país inteiro
notices-order-everywhere = O país inteiro já aplica; o programa terminou
notices-work-line = Grande obra pública concluída.
notices-law = Lei nova
notices-law-line = Em vigor { $by }.
notices-law-movement = por pressão de um movimento
notices-border = Mudança de fronteira não aconteceu
notices-border-transfer = { ART($from, caps: 1) } { V($from, "cederia", "cederiam") } { $n ->
    [1] 1 estado
   *[other] { $n } estados
} { A($to) }.
notices-border-secede = { ART($country, caps: 1) } { V($country, "se separaria", "se separariam") } { DE($from) }.
notices-border-annex = { ART($into, caps: 1) } { V($into, "anexaria", "anexariam") } { ART($from) }.
notices-border-subject = { ART($country, caps: 1) } { V($country, "ficaria", "ficariam") } sob o domínio { DE($overlord) }.
notices-border-free = { ART($country, caps: 1) } { V($country, "ficaria soberano", "ficariam soberanos") }.
notices-border-grade = O vínculo { DE($country) } com o suserano mudaria de tipo.
notices-border-dissolve = { ART($country, caps: 1) } { V($country, "se dividiria", "se dividiriam") } em novos países.
notices-border-terms = Um acordo sem mudança de território não foi cumprido.

## Seta do cartão do país
hud-change-line = { $year }: { $now }. { $before }: { $was }.

settings-reduce-motion = Reduzir movimento nos avisos
settings-pause-urgent = Pausar em aviso urgente
settings-pause-urgent-tip = Quando faltam 7 dias ou menos para vencer uma proposta de paz, uma exigência ou o chamado de um aliado, o tempo para. Cada aviso para o tempo uma vez só.

## O relógio parou sozinho
bar-stopped-peace-offer = { $days ->
    [0] Paz vence hoje
    [1] Paz vence em 1 dia
   *[other] Paz vence em { $days } dias
}
bar-stopped-answer = Exigência a vencer
bar-stopped-call = Aliado à espera
bar-stopped-tip-peace-offer = { $days ->
    [0] O tempo parou: a proposta de paz { DE($country) } vence hoje.
    [1] O tempo parou: a proposta de paz { DE($country) } vence em 1 dia.
   *[other] O tempo parou: a proposta de paz { DE($country) } vence em { $days } dias.
}
bar-stopped-tip-answer = O tempo parou: a exigência { DE($country) } vence nesta semana. Sem resposta, vale como recusa.
bar-stopped-tip-call = O tempo parou: o chamado { DE($country) } à guerra vence nesta semana.
bar-stopped-resume = Ao soltar a pausa, a velocidade volta como estava. Em Configurações dá para desligar esta pausa.

## Terra ocupada
notices-go-state = Ver o estado
notices-go-garrison = Encomendar guarnição
notices-many-state-taken = Tomamos { $n } estados
notices-many-state-lost = Perdemos { $n } estados
notices-taken = Tomamos { $state }
notices-taken-line = Estado { DE($country) }, ocupado até a paz.
notices-lost = Perdemos { $state }
notices-lost-line = Ocupado { POR($country) }.
notices-garrison = { $n ->
    [1] Guarnição curta em { $state }
   *[other] Guarnição curta em { $n } estados
}
notices-garrison-men = { $kept } de { $need } homens necessários.
notices-garrison-line = Sem guarnição, a resistência cresce.
notices-resistance = { $n ->
    [1] Resistência crescendo em { $state }
   *[other] Resistência crescendo em { $n } estados
}
notices-resistance-line = { $state }: { $level }, subindo { $step } { $many ->
    [yes] pontos
   *[no] ponto
} por semana.
notices-resistance-why = Cresce com o que se tira da terra e com a falta de guarnição.
