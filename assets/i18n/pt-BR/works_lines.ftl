# As linhas de energia na aba Obras (chave power_lines): as que estão em obra e as que levariam
# energia a um estado onde falta.
lines-title = Linhas de energia
lines-note = Uma linha leva a sobra de um estado ao vizinho onde falta energia.
lines-way = { $from } → { $to }
lines-stopped = parada: pontas separadas
lines-tip-public = Obra do governo: { $class }, { N($circuits, "circuito", "circuitos") }, { $km } km. Vai levar { $brings } GWh por semana. Faltam { N($weeks, "semana", "semanas") } no ritmo atual e { $cost } a pagar.
lines-tip-fund = Obra do fundo de investimento, que o governo não cancela: { $class }, { N($circuits, "circuito", "circuitos") }, { $km } km. Vai levar { $brings } GWh por semana. Faltam { N($weeks, "semana", "semanas") } no ritmo atual e { $cost } a pagar.
lines-cancel = Cancelar a linha
lines-none-served = Nenhum estado está com falta de energia que uma linha resolva.
lines-none-spare = Falta energia, mas nenhum vizinho tem sobra que caiba numa linha. A saída é uma usina no próprio estado.
lines-none-tech = A primeira linha depende da tecnologia { $tech }
lines-more = Mais { N($n, "linha", "linhas") }
lines-col-brings = Entrega
lines-col-brings-tip = A energia que chega por semana, já sem o que se perde no caminho.
lines-col-lack = Falta
lines-col-lack-tip = A demanda sem atender na semana passada, mais o que as fábricas esperam para trocar de método, descontadas as linhas em obra.
lines-col-cost = Linha
lines-col-cost-tip = O custo da linha, ao preço de hoje da construção.
lines-col-plant = Parcela da usina, sem combustível
lines-col-plant-tip = Quanto custaria, no próprio estado, a parte de uma usina a vapor que dá a mesma energia. O combustível não entra na conta.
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
line-map-load = Levou { $flow } dos { $capacity } GWh por semana que pode levar.
line-map-working = Em serviço, com { $share } do que pode levar.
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
line-map-joins-within = Ao concluir, reforça o sistema de { $system }. Não junta outro.
line-map-foreign = { $state } é de outro país: uma linha só liga estados do mesmo país.
line-map-apart = Os dois estados não são vizinhos: uma linha só liga vizinhos.
line-map-served = Não falta energia em nenhum dos dois estados.
line-map-spare = Falta energia, mas o vizinho não tem sobra para mandar.
line-map-room = A linha que existe dá conta do que o vizinho tem de sobra.
lines-anchor = Linhas de energia: { N($offers, "proposta", "propostas") }, { $works } em obra
lines-row-asked = { $line } · pedida hoje
lines-row-fund = { $line } · do fundo
lines-col-line = Linha
lines-cancel-loses = Perde { $paid } já pagos.
lines-cancel-free = Nada foi pago ainda: nada se perde.
lines-unit-power = GWh por semana
lines-unit-money = US$ mi
lines-col-pays = Retorno anual ↓
lines-col-pays-tip = O que a energia entregue vale num ano, como parte do custo da linha. A lista está nesta ordem, do maior para o menor.
lines-detail = { $what }. Perde { $lost } no caminho. Pedida hoje, fica pronta em { $when }.
lines-lost = { $lost } se perde no caminho
lines-lack-both = Falta hoje: { $unmet } sem atender · { $waiting } em espera das fábricas
lines-lack-unmet = Falta hoje: { $unmet } sem atender
lines-lack-waiting = Falta hoje: { $waiting } em espera das fábricas
line-map-close = Fechar
line-map-pick-way = A energia vai de onde sobra para onde falta. Nada é pedido até você mandar construir.
line-map-pick-none = Nenhuma linha a partir de { $state } atenderia falta de energia hoje.
line-map-system = No sistema de { $system }, de { $states } estados, com { $met } da demanda atendida.
line-map-theirs = Em obra, por outro país.
line-map-stopped = Obra parada: uma frente ou uma fronteira separa as pontas.
line-map-starts = Pedida hoje: começa no próximo dia e fica pronta em { $when }.
line-map-ready = { $done } pronta · { $when }
line-map-will-bring = Vai levar { $brings } GWh por semana a { $to }.
line-map-when = Pedida hoje, fica pronta em { $when }.
line-map-cannot = Aqui não cabe uma linha.
lines-col-ratio = Linha ÷ usina
lines-col-ratio-tip = Quantas parcelas de usina cabem no custo da linha. Acima de 1×, a usina no destino sai mais barata, sem contar o combustível.
lines-unit-pays = % do custo
lines-plant-none = { $of ->
    [one] A única proposta não sai mais barata que uma usina no destino.
   *[other] Nenhuma das { $of } sai mais barata que uma usina no destino.
}
lines-plant-some = { $n } de { $of } { $n ->
    [one] sai mais barata
   *[other] saem mais baratas
} que uma usina no destino, sem contar o combustível.
lines-millions = US$ { $value } mi
lines-costs = Linha { $line } · usina lá { $plant }, fora o combustível
lines-costs-line = Linha { $line }
lines-delivers = Entrega { $brings } GWh por semana · faltam { $lack } → { $left }
lines-delivers-all = Entrega { $brings } GWh por semana · cobre a falta
lines-delivers-short = Entrega { $brings } · faltam { $lack } → { $left }
lines-delivers-all-short = Entrega { $brings } · cobre a falta
lines-lack-tip = Em GWh por semana. Sem atender: a demanda que ficou sem energia na semana passada. Em espera: o que as fábricas vão pedir para trocar de método, quando houver energia.
lines-also = Outra linha para { $state } em obra · { $when }, já descontada do que falta
lines-also-asked = Outra linha para { $state } pedida hoje · { $when }, ainda não descontada do que falta
lines-fund-tip = O fundo de investimento do país junta parte dos lucros e da poupança das famílias e constrói fábricas e obras privadas. O governo não paga nem cancela.
line-map-parted-ends = Cortada: uma fronteira separa as pontas.
line-map-short = { $delivers } · { $when }
