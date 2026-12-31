# The war window's "Frentes" tab and the map's "Frentes" lens (switch fronts).
war-tab-war = Guerra
war-tab-fronts = Frentes
fronts-basis = Cada frente é um trecho da linha que você desenha no mapa, com { $army ->
    [contingents] os contingentes
   *[other] as divisões
} que você manda para ela. O trecho da linha sem frente fica vazio, e o inimigo entra se atacar. Toda mudança vale na hora; a lente "Frentes" do mapa mostra a linha.
fronts-strip = { $fronts ->
    [1] 1 frente
   *[other] { $fronts } frentes
} · na reserva: { $army ->
    [contingents] { $reserve ->
        [1] 1 contingente
       *[other] { $reserve } contingentes
    }
   *[other] { $reserve ->
        [1] 1 divisão
       *[other] { $reserve } divisões
    }
} ({ $reserve_men } homens) · a caminho: { $moving } · sem frente: { $idle }
fronts-strip-theatres = nos teatros: { $n } ({ $men } homens)
fronts-estimated = O teatro de cada contingente é uma estimativa pela população, até a sua primeira ordem de envio.
fronts-uncovered = Linha sem frente: { $km } km descobertos ({ $states }). O inimigo entra sem combate onde atacar.
fronts-reinforced = Na última semana a reserva reforçou { $front }.
fronts-heading = Frentes
fronts-none = Nenhuma frente: toda a linha está descoberta.
fronts-front-name = Frente contra { ART($enemy) }
fronts-front-figures = { $states ->
    [1] 1 estado
   *[other] { $states } estados
} · { $km } km · { $density } homens por km · { $army ->
    [contingents] { $divisions ->
        [1] 1 contingente
       *[other] { $divisions } contingentes
    }
   *[other] { $divisions ->
        [1] 1 divisão
       *[other] { $divisions } divisões
    }
}
fronts-front-incoming = { $n ->
    [1] 1 a caminho
   *[other] { $n } a caminho
}, { $army ->
    [contingents] o último
   *[other] a última
} chega em { $weeks ->
    [1] 1 semana
   *[other] { $weeks } semanas
}
fronts-front-incoming-undated = { $n ->
    [1] 1 a caminho, sem data de chegada
   *[other] { $n } a caminho, sem data de chegada
}
fronts-orders = Postura contra cada inimigo
fronts-orders-note = Vale para todas as frentes contra o inimigo, inclusive as que ainda vão abrir, até você tratar uma delas de outro jeito nos botões dela, abaixo.
fronts-orders-waiting = Sem frente aberta: a ordem vale quando ela abrir.
fronts-orders-apart-attack = Ordem geral: atacar. { $n } de { $m } { $count ->
    [1] frente
   *[other] frentes
} atacando.
fronts-orders-apart-hold = Ordem geral: segurar. { $n } de { $m } { $count ->
    [1] frente
   *[other] frentes
} atacando.
fronts-exception = exceção
fronts-objective = Objetivo: { $state }
fronts-objective-none = nenhum
fronts-objective-other = { $state } ({ $country })
fronts-objective-chosen = Objetivo escolhido no mapa: { $state }
fronts-objective-set = Fixar o objetivo
fronts-draw-map = Desenhar no mapa
fronts-draw-list = Editar os estados
fronts-select-front = { $army ->
    [contingents] Selecionar os contingentes
   *[other] Selecionar as divisões
}
fronts-more = Mais opções da frente
fronts-delete = Apagar a frente…
fronts-new = Nova frente contra { ART($enemy) }
fronts-drawing = Desenhando a frente contra { ART($enemy) }
fronts-drawing-help = Clique nos estados da linha, no mapa, para pôr ou tirar. { $states ->
    [1] 1 estado
   *[other] { $states } estados
}, { $km } km de linha. Enter conclui, Escape cancela.
fronts-draw-save = Salvar a frente
fronts-draw-cancel = Cancelar
fronts-line-state = { $state } · { $km } km · contra { ART($enemies) }
fronts-confirm-draw = Os estados que saem desta frente ficam sem frente: { $km } km de linha descobertos, onde o inimigo entra sem combate. Salvar assim?
fronts-confirm-delete = Apagar a frente deixa { $km } km de linha descobertos, e { $army ->
    [contingents] os contingentes
   *[other] as divisões
} dela ficam sem frente (não lutam nem reforçam). Apagar?
fronts-confirm-send = Mandar { $army ->
    [contingents] estes contingentes embora deixa frentes sem nenhum contingente
   *[other] estas divisões embora deixa frentes sem nenhuma divisão
}: { $km } km de linha descobertos. Mandar assim?
fronts-confirm-strand = Outra frente perde todos os estados: os { $men } homens dela ficam sem linha e vão para a reserva na virada da semana, se você não os mandar para cá. Salvar assim?
fronts-no-line = Frente sem território: os { $men } homens daqui vão para a reserva na virada da semana.
fronts-no-line-send = Mandar todos à que tem o território: { $order }
fronts-confirm-yes = Confirmar
fronts-confirm-no = Manter como está
fronts-divisions = { $army ->
    [contingents] Contingentes
   *[other] Divisões
}
fronts-show-all = { $army ->
    [contingents] Todos
   *[other] Todas
}
fronts-show-theatre = Nos teatros
fronts-show-moving = A caminho
fronts-place-reserve = Reserva
fronts-place-idle = Sem frente
fronts-place-theatre = No teatro { $theatre }
fronts-place-in = { $place } · { $theatre }
fronts-place-gone = Frente apagada
fronts-select-kind = Selecionar por tipo:
fronts-kind = { $unit }, geração { $generation }
fronts-select-clear = Limpar a seleção
fronts-selected = { $army ->
    [contingents] { $n ->
        [1] 1 contingente selecionado
       *[other] { $n } contingentes selecionados
    }
   *[other] { $n ->
        [1] 1 divisão selecionada
       *[other] { $n } divisões selecionadas
    }
} · { $men } homens. Clique numa linha para pôr ou tirar; Shift e clique, ou arrastar sobre as linhas, pega o intervalo.
fronts-send = Mandar para:
fronts-send-to = { $place } (até { $weeks ->
    [1] 1 semana
   *[other] { $weeks } semanas
} de trem)
fronts-send-sea = { $place } (pelo menos { $weeks ->
    [1] 1 semana
   *[other] { $weeks } semanas
}, parte por mar)
fronts-send-undated = { $place } (sem data: o caminho está fechado)
fronts-send-none = { $place } (sem caminho)
fronts-send-part = { $order } · { $n } sem caminho
fronts-under-way = { $n ->
    [1] 1 já partiu e só recebe ordem quando chegar.
   *[other] { $n } já partiram e só recebem ordem quando chegarem.
}
fronts-divisions-none = { $army ->
    [contingents] Nenhum contingente aqui.
   *[other] Nenhuma divisão aqui.
}
fronts-division = Nº { $id } · { $unit }, geração { $generation }
fronts-mixed = { $kind } e outros
fronts-named = { $name } · { $kind }
fronts-men = { $men } homens
fronts-arrives = { $place }, chega em { $weeks ->
    [1] 1 semana
   *[other] { $weeks } semanas
}
fronts-arrives-undated = { $place }, sem data de chegada
fronts-arrives-never = { $place }, sem caminho até lá
lens-ties-fronts = Frentes: as suas, e a linha descoberta
legend-fronts-none = Sem frentes desenhadas: a regra está desligada ou o país não está em guerra.
legend-fronts-front = Frente contra { ART($enemy) }
legend-fronts-objective = Objetivo da frente (hachurado)
legend-fronts-open = Linha sem frente: { $km } km
tip-fronts-front = Frente contra { ART($enemy) } · { $density } homens por km · { $army ->
    [contingents] { $divisions ->
        [1] 1 contingente
       *[other] { $divisions } contingentes
    }
   *[other] { $divisions ->
        [1] 1 divisão
       *[other] { $divisions } divisões
    }
}
tip-fronts-open = Sem frente: { $km } km descobertos
tip-fronts-objective = Objetivo da frente contra { ART($enemy) }
points-reason-front = Antes de deixar linha sem frente
fronts-see = Ver a frente no mapa
fronts-map-coming = +{ $men } a caminho
fronts-map-coming-in = +{ $men } em { $days ->
    [1] 1 dia
   *[other] { $days } dias
}
fronts-map-coming-within = +{ $men } em até { $days ->
    [1] 1 dia
   *[other] { $days } dias
}
tip-fronts-click = Clique para abrir esta frente na janela Guerra.
tip-fronts-line = Linha sem frente
tip-fronts-line-click = Ninguém defende aqui: o inimigo entra sem combate onde atacar.
    Clique para criar uma frente.

## Frente que tomou tudo
fronts-no-line-home = Trazer todos para a reserva: { $order }
fronts-map-over = território ocupado
tip-fronts-over = Não resta linha a defender: clique para mandar estes homens a outra frente ou trazê-los para a reserva.
