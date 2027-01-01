# The troops' screen, over the map: where the men stand and where to send them.
troops-title = Tropas
troops-close = Fechar as tropas
troops-close-tip = Volta ao mapa. A escolha se perde; as ordens dadas valem.
troops-back = Voltar
troops-sides = nós { $men } · eles ≈{ $enemy }
troops-sides-map = { $men } · ≈{ $enemy }
troops-density = { $n } homens por km, { $how ->
    [thin] pouco para segurar (firme com { $full })
    [crowded] mais do que ajuda a segurar
   *[enough] o bastante para segurar
}
troops-density-tip = Com menos de { $full } homens por km, o inimigo que rompe a linha avança mais depressa. Acima de { $dense }, mais homens não seguram melhor.
troops-attack = Atacar
troops-hold = Segurar
troops-coming = +{ $men } a caminho
troops-coming-in = +{ $men } a caminho, os primeiros em { $weeks ->
    [1] 1 semana
   *[other] { $weeks } semanas
}
troops-sign-empty = Sem tropa
troops-sign-over = Sem linha a defender
troops-sign-lost = Perdeu terreno
troops-sign-lost-reinforced = Perdeu terreno · a reserva reforçou
troops-sign-fewer = Menos homens que o inimigo
troops-sign-crowded = Homens demais para esta linha
troops-sign-goal = Faltam { $men } para a meta
troops-gap = Linha sem frente · { $enemy }
troops-gap-km = { $km } km
troops-gap-act = Cobrir: escolher os estados no mapa
troops-new = Nova frente
troops-new-against = Contra { ART($enemy) }
troops-reserve = Reserva
troops-reserve-tip = A cada semana, parte da reserva vai para a frente que perde terreno.
troops-idle = Sem frente
troops-idle-tip = Não lutam nem reforçam: esperam a sua ordem.
troops-over = Território ocupado · { $enemy }
troops-under-way = A caminho
troops-count = { $army ->
    [contingents] { $n ->
        [1] 1 contingente
       *[other] { $n } contingentes
    }
   *[other] { $n ->
        [1] 1 divisão
       *[other] { $n } divisões
    }
}
troops-count-men = { $count } · { $men } homens
troops-none-here = Ninguém aqui.
troops-kind = { $unit }, { $n }ª geração · { $size }
troops-mixed = Misturados · { $size }
troops-size-large = 20 mil ou mais cada
troops-size-middle = 10 a 19 mil cada
troops-size-small = até 9 mil cada
troops-choose = Escolher { $n }
troops-choose-all = Todos escolhidos
troops-choose-more = Mais { $n }
troops-open = Um a um ›
troops-cohesion-group = coesão { $share }
troops-cohesion-least = coesão { $share }, a menor { $least }
troops-step = Passo
troops-step-all = Todos
troops-step-other = outro
troops-chosen = { $chosen ->
    [1] 1 escolhido
   *[other] { $chosen } escolhidos
} · { $men } homens
troops-chosen-tip = Do grupo saem primeiro os de maior coesão.
troops-send = Mandar para…
troops-send-back = Fechar destinos
troops-clear = Limpar
troops-send-title = Mandar { $men } homens
troops-pick-hint = Escolha quantos mandar, no grupo de um lugar. Depois clique no destino, no mapa ou na lista.
troops-aim-hint = Clique no destino, no mapa ou em "Mandar para…".
troops-order-last = { $count } para { $place }
troops-undo = Desfazer
troops-undo-tip = Só até a semana virar: depois de partir, só recebem outra ordem ao chegar.
troops-legend = ≈ homens do inimigo, da última semana lida
troops-here = Mandar aqui
troops-here-now = Mandar aqui · na hora
troops-then = Fica com { $men }
troops-then-km = { $n } por km
troops-theatre-what = Fora das frentes, no teatro.
troops-destination = Destino
troops-here-weeks = Mandar aqui · { $weeks } sem.
troops-here-undated = Sem data de chegada
troops-here-none = Sem caminho até lá
troops-origin = Origem
troops-slip-title = { $men } homens → { $place }
troops-col-place = Lugar
troops-col-now = Hoje
troops-col-coming = A caminho
troops-col-after = Depois
troops-enemy = Inimigo: ≈{ $men } homens
troops-reserve-week = A reserva pode mandar, por semana, às frentes que perdem terreno: { $now } → { $after }.
troops-arrives-now = Vale já, sem viagem.
troops-arrives = Chegam até { $date }.
troops-arrives-undated = Sem data de chegada: o caminho está fechado.
troops-lost = { $n } sem caminho: ficam onde estão.
troops-holds-distance = O que mais demora é a distância.
troops-holds-embark = O que mais demora é o embarque: { $ports ->
    [0] nenhum porto
    [1] 1 porto
   *[other] { $ports } portos
} em { $theatre }.
troops-holds-land = O que mais demora é o desembarque: { $ports ->
    [0] nenhum porto
    [1] 1 porto
   *[other] { $ports } portos
} em { $theatre }.
troops-holds-cut = O inimigo fecha o mar { EM($zone) } ({ $by }).
troops-after-leaving = Dá para desfazer até a semana virar. Depois, só recebem outra ordem ao chegar.
troops-reading = Calculando a viagem…
troops-confirm-empty = { $place } fica sem ninguém: o inimigo entra sem combate.
troops-confirm-title = Confirmar envio
troops-confirm-yes = Mandar assim
troops-confirm-no = Não mandar
troops-front-line = { $enemy } · { $km } km · { $count }
troops-redraw = Redesenhar
troops-way = { $from } → { $to }
troops-way-left = já partiram
troops-way-back = Chamar de volta
troops-goal = Meta, em mil homens
troops-goal-tip = O governo manda para cá, de onde sobra, até chegar à meta. O mínimo é 5 mil. Fixados ficam onde estão.
troops-goal-set = Fixar a meta
troops-goal-none = Sem meta
troops-goal-today = Hoje: { $men } homens, sem meta
troops-goal-now = Meta: { $men } homens
troops-goal-short = Faltam { $men } homens.
troops-goal-met = A meta está cumprida, com os que já vêm.
troops-new-size = Tamanho dos novos, em mil homens
troops-new-size-tip = Homens de cada contingente formado daqui em diante, em milhares. Os que existem não mudam.
troops-search = Nome ou número
troops-order-cohesion = Coesão
troops-order-men = Homens
troops-order-number = Número
troops-number = Nº { $id }
troops-page = { $page } de { $pages }
troops-hidden = { $n ->
    [1] 1 escolhido fora da vista
   *[other] { $n } escolhidos fora da vista
}
troops-range-tip = Com Shift, escolhe até o último clicado.
troops-merge = Juntar
troops-merge-said = { $n } → 1 de { $men } · coesão { $from } → { $to }, volta em cerca de { $weeks } semanas.
troops-split = Dividir em { $parts }
troops-split-short = Em { $parts }
troops-split-no = Para dividir: { $why }
troops-regroup = Igualar
troops-regroup-tip = Refaz os { $n } escolhidos com o mesmo tamanho.
troops-name = Dar nome
troops-disband = Dissolver…
troops-disband-ask = { $count }, { $men } homens: o equipamento volta ao depósito e os homens vão para casa. Não se desfaz.
troops-disband-yes = Dissolver
troops-disband-no = Manter
troops-pin = Fixar aqui
troops-unpin = Soltar
troops-pin-tip = Fixado, ele não sai daqui para cumprir a meta de outro teatro.
troops-pinned = { $name } · fixado
troops-front-held = Em frente não se junta nem se divide.
troops-to-reserve = Mandar à reserva
troops-link = Abrir as tropas no mapa ›
troops-link-tip = As frentes, a reserva e os envios, sobre o mapa.
troops-front-click = Clique para abrir as tropas desta frente.
