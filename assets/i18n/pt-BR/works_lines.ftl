# As linhas de energia na aba Obras (chave power_lines): as que estão em obra e as que levariam
# energia a um estado onde falta.
lines-title = Linhas de energia
lines-note = Uma linha leva a sobra de um estado ao vizinho onde falta energia.
lines-way = { $from } → { $to }
lines-stopped = parada: pontas separadas
lines-tip-public = Obra do governo: { $class }, { N($circuits, "circuito", "circuitos") }, { $km } km. Vai levar { $brings } GWh por semana. { $weeks ->
    [one] Falta 1 semana
   *[other] Faltam { $weeks } semanas
} no ritmo atual{ $due ->
    [no] , e já está paga.
   *[yes] {" "}e { $cost } a pagar.
}
lines-tip-fund = Obra do fundo de investimento, que o governo não cancela: { $class }, { N($circuits, "circuito", "circuitos") }, { $km } km. Vai levar { $brings } GWh por semana. { $weeks ->
    [one] Falta 1 semana
   *[other] Faltam { $weeks } semanas
} no ritmo atual{ $due ->
    [no] , e já está paga.
   *[yes] {" "}e { $cost } a pagar.
}
lines-cancel = Cancelar a linha
lines-none-served = Nenhum estado tem energia a suprir por uma linha.
lines-none-spare = Há energia a suprir, mas nenhum vizinho tem sobra que caiba numa linha. A saída é uma usina no próprio estado.
lines-none-tech = A primeira linha depende da tecnologia { $tech }
lines-more = Mais { N($n, "linha", "linhas") }
lines-col-brings = Entrega
lines-col-brings-tip = A energia que chega por semana, já sem o que se perde no caminho.
lines-col-lack = A suprir
lines-col-lack-tip = A falta da semana passada mais o que as fábricas esperam para trocar de método, descontadas as linhas em obra.
lines-col-cost = Linha
lines-col-cost-tip = O custo da linha, ao preço de hoje da construção.
lines-col-plant = Parcela da usina, fora o combustível
lines-col-plant-tip = Quanto custaria, no estado de destino, a parte de uma usina a vapor que dá a mesma energia, fora o combustível dela.
lines-what = { $class }, { N($circuits, "circuito", "circuitos") }, { $km } km
lines-what-more = { $class }, mais { N($circuits, "circuito", "circuitos") }, { $km } km; reforça a linha que já existe
lines-build = Construir a linha · { $cost }
lines-on-map = Ver no mapa
# O cartão da linha escolhida no mapa dos sistemas elétricos.
line-map-title = Escolha a outra ponta
line-map-pick = De { $state }, a linha pode ir a { $n ->
    [one] { $n } estado vizinho, aceso no mapa
   *[other] { $n } estados vizinhos, acesos no mapa
}.
line-map-what = { $class }, { N($circuits, "circuito", "circuitos") }
line-map-working = Em serviço: levou { $flow } dos { $capacity } GWh por semana que pode levar ({ $share }).
line-map-full = No limite: levou { $flow } GWh na semana passada e não cabe mais.
line-map-fought = Cortada: uma frente de guerra separa as pontas.
line-map-parted = Cortada: a fronteira entre { $a } e { $b } separa as pontas.
line-map-asked = Em obra: pedida hoje, começa no próximo dia.
line-map-going-up = Em obra: { $done } pronta.
line-map-stronger = Reforço em obra: { $done } pronto.
line-map-fund = Obra do fundo de investimento
line-map-works = Abrir em Obras
line-map-joins-two = Ao concluir, os sistemas de { $a } e de { $b } viram um só, de { $states } estados.
line-map-joins-in = Ao concluir, { $state } entra no sistema de { $system }, que passa a { $states } estados.
line-map-joins-new = Ao concluir, os dois estados formam um sistema.
line-map-joins-within = Ao concluir, reforça o sistema de { $system }.
line-map-foreign = { $state } é de outro país: uma linha só liga estados do mesmo país.
line-map-apart = Os dois estados não são vizinhos: uma linha só liga vizinhos.
line-map-served = Nenhum dos dois estados tem energia a suprir.
line-map-spare = Há energia a suprir, mas o vizinho não tem sobra para mandar.
line-map-room = A linha que existe dá conta do que o vizinho tem de sobra: aqui não se pede outra.
lines-anchor = Linhas de energia: { N($offers, "proposta", "propostas") }, { $works } em obra
lines-row-asked = { $line } · pedida hoje
lines-row-fund = { $line } · do fundo
lines-col-line = Linha
lines-cancel-loses = Cancelar perde { $paid } já pagos.
lines-cancel-free = Nada foi pago ainda: nada se perde.
lines-unit-power = GWh por semana
lines-unit-money = US$ mi
lines-col-pays = Retorno anual, % do custo ↓
lines-col-pays-tip = O que a energia entregue vale num ano, como parte do custo da linha. A lista está nesta ordem, do maior para o menor.
lines-detail = { $what }. Perde { $lost } no caminho. Pedida hoje, fica pronta em { $when }.
lines-lost = { $lost } se perde no caminho
lines-lack-both = { $after ->
    [yes] A suprir após as obras já pedidas
   *[no] A suprir hoje
}: { $unmet } de falta · { $waiting } que as fábricas esperam para trocar de método
lines-lack-unmet = { $after ->
    [yes] A suprir após as obras já pedidas
   *[no] A suprir hoje
}: { $unmet }, tudo de falta
lines-lack-waiting = { $after ->
    [yes] A suprir após as obras já pedidas
   *[no] A suprir hoje
}: { $waiting }, que as fábricas esperam para trocar de método
line-map-close = Fechar
line-map-pick-way = A energia vai de onde sobra para onde falta. Nada é pedido até você mandar construir.
line-map-pick-none = Nenhuma linha a partir de { $state } teria o que suprir hoje.
line-map-system = No sistema de { $system }, de { $states } estados, com { $met } da demanda atendida.
line-map-theirs = Em obra, por outro país.
line-map-stopped = Obra parada: uma frente ou uma fronteira separa as pontas.
line-map-starts = Pedida hoje: começa no próximo dia e fica pronta em { $when }.
line-map-ready = { $done } pronta · { $when }
line-map-will-bring = Vai levar { $brings } GWh por semana a { $to }.
line-map-when = Pedida hoje, fica pronta em { $when }.
lines-col-ratio = Linha ÷ usina
lines-col-ratio-tip = Quantas parcelas de usina cabem no custo da linha, fora o combustível. Acima de 1×, a usina no destino sai mais barata.
lines-plant-none = { $of ->
    [one] A única proposta não sai mais barata que uma usina no destino, fora o combustível dela.
   *[other] Nenhuma das { $of } sai mais barata que uma usina no destino, fora o combustível dela.
}
lines-plant-some = { $n } de { $of } { $n ->
    [one] sai mais barata
   *[other] saem mais baratas
} que uma usina no destino, fora o combustível dela
lines-millions = US$ { $value } mi
lines-costs = Linha { $line } · parcela da usina no destino { $plant }
lines-costs-line = Linha { $line }
lines-delivers = Entrega { $brings } GWh por semana · a suprir { $lack } → { $left }
lines-delivers-all = Entrega { $brings } GWh por semana · supre tudo o que falta e espera
lines-delivers-short = Entrega { $brings } GWh · a suprir { $lack } → { $left }
lines-delivers-all-short = Entrega { $brings } GWh · supre tudo
lines-lack-tip = Em GWh por semana. Falta: a demanda que ficou sem energia na semana passada. Espera: o que as fábricas vão pedir para trocar de método, quando houver energia.
lines-also = Outra linha para { $state } em obra · { $when }, já descontada do que há a suprir
lines-also-asked = Outra linha para { $state } pedida hoje · { $when }, ainda não descontada do que há a suprir
lines-fund-tip = O fundo de investimento do país junta parte dos lucros e da poupança das famílias e constrói fábricas e obras privadas. O governo não paga nem cancela.
line-map-parted-ends = Cortada: uma fronteira separa as pontas.
line-map-short = { $delivers } · { $when }
lines-plant-all = Mostrar todas as { $of }
lines-decides = Abaixo de 1×, a linha custa menos. “Retorno anual” ordena a lista.
lines-verdict-plant = Para a mesma entrega, a parcela da usina em { $state } sai { $times }× mais barata, fora o combustível.
lines-verdict-line = Para a mesma entrega, a linha sai { $times }× mais barata que a parcela da usina em { $state }, fora o combustível dela.
lines-verdict-same = Para a mesma entrega, a linha e a parcela da usina em { $state } saem pelo mesmo preço, fora o combustível dela.
line-map-served-line = Nenhum dos dois estados tem energia a suprir: aqui não se pede outra linha.
line-map-outside = { $n } fora do quadro · mostrar
lines-verdict-plant-near = Para a mesma entrega, a parcela da usina em { $state } sai { $times }× mais barata na obra; o combustível pode inverter o resultado.
lines-build-more = Construir reforço · { $cost }
lines-cancel-more = Cancelar reforço
lines-cancel-sure = Confirmar o cancelamento
lines-least = menos de { $least }
line-map-reinforcement = Reforço de { $from }
line-map-starts-more = Reforço pedido hoje: começa no próximo dia e fica pronto em { $when }.
line-map-ready-more = Reforço { $done } pronto · { $when }
line-map-will-bring-more = O reforço levará { $brings } GWh por semana.
line-map-when-more = Pedido hoje, o reforço fica pronto em { $when }.
