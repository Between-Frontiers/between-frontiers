# The war window's "Frentes" tab and the map's "Frentes" lens (switch fronts).
war-tab-war = Guerra
} que você manda para ela. O trecho da linha sem frente fica vazio, e o inimigo entra se atacar. Toda mudança vale na hora; a lente "Frentes" do mapa mostra a linha.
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
fronts-estimated = O teatro de cada contingente é uma estimativa pela população, até a sua primeira ordem de envio.
fronts-front-name = Frente contra { ART($enemy) }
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
}, { $army ->
    [contingents] o último
   *[other] a última
} chega em { $weeks ->
    [1] 1 semana
   *[other] { $weeks } semanas
}
}
} atacando.
} atacando.
fronts-objective = Objetivo: { $state }
fronts-objective-none = nenhum
fronts-objective-other = { $state } ({ $country })
fronts-objective-chosen = Objetivo escolhido no mapa: { $state }
fronts-objective-set = Fixar o objetivo
fronts-draw-list = Editar os estados
}
fronts-more = Mais opções da frente
fronts-delete = Apagar a frente…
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
}: { $km } km de linha descobertos. Mandar assim?
fronts-confirm-strand = Outra frente perde todos os estados: os { $men } homens dela ficam sem linha para defender até você mandá-los para cá. Salvar assim?
fronts-no-line = Frente sem território: os { $men } homens daqui não defendem linha nenhuma.
fronts-no-line-send = Mandar todos à que tem o território: { $order }
fronts-confirm-yes = Confirmar
fronts-confirm-no = Manter como está
}
}
fronts-place-reserve = Reserva
fronts-place-idle = Sem frente
fronts-place-gone = Frente apagada
} · { $men } homens. Clique numa linha para pôr ou tirar; Shift e clique, ou arrastar sobre as linhas, pega o intervalo.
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
}
}
fronts-division = Nº { $id } · { $unit }, geração { $generation }
fronts-mixed = { $kind } e outros
fronts-named = { $name } · { $kind }
}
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
fronts-map-coming = +{ $men } a caminho
fronts-map-coming-in = +{ $men } em { $days ->
    [1] 1 dia
   *[other] { $days } dias
}
fronts-map-coming-within = +{ $men } em até { $days ->
    [1] 1 dia
   *[other] { $days } dias
}
tip-fronts-line = Linha sem frente
tip-fronts-line-click = Ninguém defende aqui: o inimigo entra sem combate onde atacar.
    Clique para criar uma frente.

## Frente que tomou tudo
fronts-no-line-home = Trazer todos para a reserva: { $order }
fronts-map-over = território ocupado
tip-fronts-over = Não resta linha a defender: clique para mandar estes homens a outra frente ou trazê-los para a reserva.
