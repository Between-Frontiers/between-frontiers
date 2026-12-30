## Forças-tarefa da marinha (MF1 a MF6), a aba "Marinha" da janela Guerra
war-tab-fleet = Marinha
fleet-title = Forças-tarefa
fleet-basis = Uma força-tarefa toma navios de cada tipo e cumpre uma missão. Os navios que sobram seguem a regra natural: mais fortes que o inimigo principal, bloqueiam a zona por onde passa a maior parte das rotas dele; mais fracos, ficam na zona das nossas. Trocar de zona leva semanas, pela distância, e na viagem a força não luta.
fleet-peace = Em paz: as missões só agem na guerra; o que for ordenado agora vale quando ela começar.
fleet-no-ships = O país não tem navios.
fleet-ships = Navios: { $ships }.
fleet-ships-battleship = { $count ->
    [one] { $n } encouraçado
   *[other] { $n } encouraçados
}
fleet-ships-carrier = { $count ->
    [one] { $n } porta-aviões
   *[other] { $n } porta-aviões
}
fleet-ships-cruiser = { $count ->
    [one] { $n } cruzador
   *[other] { $n } cruzadores
}
fleet-ships-destroyer = { $count ->
    [one] { $n } contratorpedeiro
   *[other] { $n } contratorpedeiros
}
fleet-ships-submarine = { $count ->
    [one] { $n } submarino
   *[other] { $n } submarinos
}
fleet-ships-escort = { $count ->
    [one] { $n } navio de escolta
   *[other] { $n } navios de escolta
}
fleet-ships-coastal = { $count ->
    [one] { $n } navio de defesa costeira
   *[other] { $n } navios de defesa costeira
}
fleet-ships-mine_warfare = { $count ->
    [one] { $n } navio de guerra de minas
   *[other] { $n } navios de guerra de minas
}
fleet-ships-transport = { $count ->
    [one] { $n } transporte
   *[other] { $n } transportes
}
fleet-none = Nenhuma força-tarefa: toda a marinha segue a regra natural.
fleet-force = Força-tarefa { $n }: { $ships }
fleet-force-empty = nenhum navio
fleet-row = { $unit }: { $count ->
    [one] { $free } livre
   *[other] { $free } livres
} de { $total }
fleet-row-tip = Quantos navios deste tipo a força-tarefa leva. Perdas e navios novos do tipo se repartem na proporção escolhida aqui.
fleet-all = Todos
fleet-all-tip = Leva todos os que estão livres.
fleet-sailing = Navegando para { ART($zone) }: { $count ->
    [one] falta { $weeks } semana.
   *[other] faltam { $weeks } semanas.
}
fleet-at = { EM($zone, caps: 1) }.
fleet-not-yet = Ainda no porto: sai na próxima semana.
fleet-in-port = No porto.
fleet-waits-war = No porto: sai quando a guerra começar.
fleet-returning = Voltando ao porto: { $count ->
    [one] falta { $weeks } semana.
   *[other] faltam { $weeks } semanas.
}
fleet-out-of-reach = O inimigo não tem litoral: a marinha não o alcança, só protege o nosso comércio.
fleet-change = Mudar
fleet-undo = Desfazer
fleet-new = Nova força-tarefa
fleet-draft = Força-tarefa { $n }
fleet-mission = Missão
fleet-enemy = Contra quem
fleet-no-enemy = O país não está em guerra com ninguém: esta missão pede um inimigo.
fleet-zone = Zona
fleet-zone-own = { $zone }: a maior parte das nossas rotas
fleet-zone-own-tip = A maior parte das rotas mais curtas entre os nossos portos e os dos outros países passa por esta zona.
fleet-zone-enemy = { $zone }: a maior parte das rotas { DE($enemy) }
fleet-coast = Estado costeiro inimigo
fleet-no-coast = Nenhum estado inimigo tem porto nesta zona.
fleet-draft-empty = Escolha ao menos um navio.
fleet-draft-incomplete = Escolha o que a missão pede.
fleet-send = Dar a ordem
fleet-drop = Descartar
fleet-mission-natural = Regra natural
fleet-mission-control = Controlar uma zona
fleet-mission-blockade = Bloquear um inimigo
fleet-mission-in_port = Ficar no porto
fleet-mission-escort = Escoltar
fleet-mission-bombard = Bombardear a costa
fleet-mission-attack_trade = Atacar o comércio
fleet-mission-natural-tip = Mais forte que o inimigo principal, bloqueia a zona por onde passa a maior parte das rotas dele; mais fraca, fica na zona das nossas.
fleet-mission-control-tip = Luta com quem estiver na zona em guerra com o país; a superfície mais forte que sobra controla a zona.
fleet-mission-blockade-tip = Fica na zona por onde passa a maior parte das rotas do inimigo, mais forte ou não.
fleet-mission-in_port-tip = Não luta, não perde navios e não controla nada.
fleet-mission-escort-tip = Enquanto tiver ao menos a superfície do inimigo presente, a zona não fecha o comércio do país.
fleet-mission-bombard-tip = Enquanto o país controla a zona, os canhões da força somam ao fogo de terra no estado costeiro escolhido.
fleet-mission-attack_trade-tip = Os submarinos cortam o comércio do inimigo que passa pela zona, enquanto sobrarem depois da escolta dele.
fleet-mission-natural-line = Missão: regra natural.
fleet-mission-control-line = Missão: controlar { $zone }.
fleet-mission-blockade-line = Missão: bloquear { ART($enemy) }.
fleet-mission-in_port-line = Missão: ficar no porto.
fleet-mission-escort-line = Missão: escoltar { EM($zone) }.
fleet-mission-bombard-line = Missão: bombardear { $state } a partir { DE($zone) }.
fleet-mission-attack_trade-line = Missão: atacar o comércio { DE($enemy) } { EM($zone) }.
