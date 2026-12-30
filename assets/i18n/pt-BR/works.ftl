# As obras (D8), na janela do Governo: como a fila anda, as obras públicas, as privadas e o
# pedido de obra nova.

gov-tab-works = Obras
cmd-gov-tab-works = Governo: obras
    .short = Obras
works-stat-public = Obras públicas
works-stat-private = Obras privadas
works-stat-left = Falta pagar
works-stat-pace = Ritmo da semana passada
works-stat-end = A fila acaba em
works-held-none = Nada trava a fila: cada obra recebe a parte inteira dos seus pontos.
works-held-cement = Trava a fila: falta cimento ({ $met } do pedido atendido). Todas as obras andam mais devagar até ele chegar.
works-held-steel = Trava a fila: falta aço ({ $met } do pedido atendido). Todas as obras andam mais devagar até ele chegar.
works-held-price = Trava a fila: a construção custa { $price } do preço-base, porque a fila é longa.
works-held-cash = Trava a fila: o Tesouro paga com atraso ({ $paid } da folha paga) e faltam { $short } para voltar a pagar em dia; nenhuma obra pública nova começa até lá.
works-queue = Obras públicas: { $n }
works-basis = Quando falta material, as primeiras obras da lista recebem pontos primeiro.
works-order-arrival = Ordem de chegada (regra)
works-order-mine = Minha ordem
works-only-mine = Só a minha lista (a regra não propõe obra nova)
works-weights = O que a regra constrói
works-weights-note = O peso de cada tipo divide o dinheiro de obra nova.
works-progress-tip = { $done } de { $points } pontos de construção entregues.
works-none = Nenhuma obra pública na fila.
works-col-building = Obra
works-col-state = Estado
works-col-progress = Andamento
works-col-ready = Pronta em
works-col-has = Já tem
works-col-cost = Custo
works-fixed = { $building } (posição fixada)
works-ready-month = { $month } de { $year }
works-ready-tip = { N($weeks, "semana", "semanas") } com os pontos de construção da semana passada, depois das obras da frente; { $full } se nada travasse a fila. Falta pagar { $cost }.
works-ready-far = mais de 10 anos
works-ready-far-tip = Com os pontos de construção da semana passada, não fica pronta em 10 anos: as obras da frente recebem primeiro. Falta pagar { $cost }.
works-stopped-tip = Não recebe pontos enquanto o território estiver ocupado. Falta pagar { $cost }.
works-cancel = Cancelar a obra
works-queue-any-state = Todos os estados
works-queue-any-kind = Todos os prédios
works-queue-tip = { $n } obras iguais e seguidas. Falta pagar { $cost } no total. A primeira: { $first }
works-cancel-many = Quantas tirar da fila:
works-cancel-all = Todas ({ $n })
works-cancel-type = Ou digite quantas
works-cancel-range = Digite um número de 1 a { $n }.
works-cancel-lost = { $points } pontos já entregues se perdem, cerca de { $cost }.
works-cancel-free = Nenhum ponto de construção foi entregue a elas ainda: nada se perde.
works-cancel-elsewhere = A fila tem outras obras como estas mais adiante: as últimas saem primeiro.
works-cancel-yes = Cancelar { N($n, "obra", "obras") }
works-move-some = Mover as primeiras
works-move-to = para a posição
works-keep = Manter
works-private-show = Mostrar { N($n, "obra privada", "obras privadas") } da mesma fila
works-private-hide = Esconder { N($n, "obra privada", "obras privadas") }
works-private-note = Obras privadas usam os mesmos construtores. O governo não pode movê-las nem cancelá-las.
works-new = Mandar construir
works-new-note = A obra entra no fim da sua ordem na hora, se a regra a aceitar. A data de cada estado conta as obras que já estão na frente.
works-new-here = Só o que cabe em { $state }
works-new-everywhere = Todos os estados
works-new-here-none = Nada do que a regra aceita agora cabe neste estado.
works-new-step-building = 1. O que construir
works-new-step-state = 2. Onde construir: { $building }
works-kind = { $building } · { $states ->
    [1] 1 estado
   *[other] { $states } estados
} · desde { $cost }
works-levels-queued = { $levels } +{ $queued }
works-order = Mandar construir
works-nothing-buildable = Nenhuma obra que a regra aceite agora.
works-asked-row = Pedida: { $building } em { $state }. Entra na fila no próximo dia.
works-new-public = Obras públicas
works-new-factories = Fábricas do Estado
works-new-factories-note = O Tesouro paga a obra, e os níveis são do Estado: o lucro ou o prejuízo deles vai ao orçamento, e eles não fecham pelo prejuízo (só você os fecha, no painel do estado). A fábrica usa o método das outras do mesmo tipo no país, ou o fixado pelo governo.
works-search = Buscar prédio
works-search-none = Nenhum prédio com esse nome.
works-sector = { $marker } { $sector } · { $n }
works-fits = { $states ->
    [1] cabe em 1 estado
   *[other] cabe em { $states } estados
}
works-from = desde { $cost }
works-up = Subir uma linha. Com Shift, vai para o topo.
works-down = Descer uma linha. Com Shift, vai para o fim.
works-to-top = Para o topo da lista
works-to-end = Para o fim da lista
