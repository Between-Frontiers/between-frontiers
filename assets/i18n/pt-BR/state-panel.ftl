## Painel do estado: o estado clicado no mapa, com o país acima
state-panel-country = { $country } ›
state-panel-up = Voltar ao país
state-panel-none = A simulação não roda este estado.
state-panel-colony = Colônia
state-panel-gdp = PIB (estimado)
state-panel-gdp-note = parte do PIB do país pela renda das famílias
state-panel-income = Renda por pessoa
state-panel-income-own-food = { $food } disso em comida que plantam
state-panel-hand-pay = campo { $land } · cidade { $town }
state-panel-hand-pay-label = Salário por semana
state-panel-hand-pay-tip = O que um braço ganha. A fazenda compara a máquina com o que o campo paga no país todo, na média de um ano.
state-panel-urban = Urbanização
state-panel-buildings = Prédios: { N($levels, "nível", "níveis") } ({ $state } do Estado), produção de { $output } por ano
state-panel-switch-month = Revisão dos métodos em { $month } · troca gradual
state-panel-no-buildings = Nenhum prédio.
state-panel-plant = { N($levels, "nível", "níveis") } · { $workers } empregados
state-panel-more = e mais { $n } tipos de prédio (Economia › Prédios)
state-panel-works = Em obra aqui: { $public } públicas, { $private } privadas
state-panel-deposits = Jazidas conhecidas
state-panel-no-deposits = Nenhuma jazida conhecida.
state-panel-deposit = { $resource } { $size }/5
state-panel-employed = Ocupados em prédios e no Estado
state-panel-employed-share = { $share } da força de trabalho
state-panel-subsistence = Na roça própria
state-panel-subsistence-note = camponeses sem emprego em prédio, que vivem do que plantam
state-panel-unemployment = Desemprego (sem os camponeses)
state-panel-unemployment-note = { $n } sem emprego, entre quem não é camponês
state-panel-search = Buscar prédio neste estado
state-panel-search-none = Nenhum prédio com esse nome aqui.
state-panel-owned = do Estado: { $levels ->
    [1] 1 nível
   *[other] { $levels } níveis
}; o lucro ou o prejuízo é do Tesouro
state-panel-close = Fechar os níveis do Estado…
state-panel-close-what = Fecha { $levels ->
    [one] o nível
   *[other] os { $levels } níveis
} do Estado de { $building } aqui: os empregados perdem o posto e o Tesouro deixa de receber o lucro, ou de cobrir o prejuízo. Não se desfaz; um ponto de restauração é salvo antes, se os Ajustes pedirem.
state-panel-close-yes = Fechar os níveis estatais
state-panel-close-no = Manter
# A resistência na terra ocupada.
state-panel-resistance = Resistência contra { ART($by) }
state-panel-resistance-support = Apoio do povo
state-panel-resistance-armed = Combatentes armados
state-panel-resistance-week = Na última semana, as emboscadas mataram ou feriram { $occupier } da guarnição, e a resistência perdeu { $fighters }.
state-panel-resistance-note = O apoio segue a hostilidade do povo ao ocupante, aos poucos, e só uma parte dos que apoiam pega em armas. Cada combatente pede mais guarnição.
# A falta de braços (EW1).
state-panel-uniform = De farda, pelo ofício que deixaram
state-panel-uniform-others = Outros ofícios
state-panel-uniform-note = Entre parênteses, a parte de cada ofício do estado que está de farda.
state-panel-scarcity = Falta de braços
state-panel-scarcity-manual = Vagas braçais vazias
state-panel-scarcity-manual-note = { $empty } de { $places } vagas de trabalhador rural e de operário
state-panel-scarcity-factor = Salário pela falta de braços
state-panel-scarcity-wage = Parte do salário
state-panel-scarcity-wage-note = Quanto do valor produzido vira salário, do prédio que paga menos ao que paga mais: sem a falta de braços e com ela.
state-panel-scarcity-relative = Salário contra a média do país
state-panel-scarcity-relative-note = × 1 é a média do país, com as colônias. É este salário que o investidor e a troca de método pesam aqui: acima da média, prédio que emprega muita gente rende menos e máquina compensa mais cedo.
state-panel-scarcity-pull = Atração sobre quem migra no país
state-panel-scarcity-pull-note = A imigração de fora segue as vagas braçais do território inteiro, não só deste estado.
state-panel-scarcity-none = Nenhuma vaga vazia nos prédios daqui.
state-panel-scarcity-by-prof = Vagas vazias por profissão
state-panel-scarcity-closed = Prédio novo que peça profissão com { $limit } ou mais de vagas vazias não tira gente dos outros: só abre se houver gente parada que baste.
# Vender os níveis do Estado (regra `state_sales`).
state-sale-start = Vender os níveis do Estado…
state-sale-change = Mudar a venda…
state-sale-stop = Parar a venda
state-sale-yes = Pôr à venda
state-sale-no = Cancelar
state-sale-open = À venda: { $sold } de { $asked } níveis vendidos, { $money } recebidos. Preço mínimo: { $floor } do custo.
state-sale-levels = Níveis a vender
state-sale-levels-tip = Um doze avos do pedido vai à venda por mês, no mínimo um nível, ao preço do mês.
state-sale-floor = Preço mínimo, em parte do que custa repor o nível
state-sale-floor-tip = Abaixo dele o lote do mês não sai e o pedido espera. Ninguém paga mais do que custa repor o nível.
state-sale-worth = Um nível custa { $cost } para construir e vale { $worth } hoje.
state-sale-worth-tip = Rende { $yearly } por ano ao dono, e o fundo do país pede { $least } ao ano: o preço é um dividido pelo outro. Onde a tarifa é baixa para o que custou construir, como na ferrovia, o nível sai barato.
state-sale-pace = Hoje { $n ->
    [one] sai um nível
   *[other] saem { $n } níveis
} por mês: { $months ->
    [one] um mês
   *[other] { $months } meses
} até o último, e { $total } no total.
state-sale-buyer = { $who }: { $n ->
    [one] um nível
   *[other] { $n } níveis
} por mês, a { $price } cada
state-sale-own-fund = Fundo de investimento do país
state-sale-abroad = Capital de fora ({ $country })
state-sale-buyers-more = e mais { $n ->
    [one] um comprador
   *[other] { $n } compradores
} de fora
state-sale-gives-up = O Tesouro deixa de receber { $money } de lucro por ano.
state-sale-years = O que entra agora equivale a { $years } anos desse lucro.
state-sale-rid-of = O Tesouro se livra de { $money } de prejuízo por ano.
state-sale-works = O fundo do país põe { $money } por mês na compra em vez de em obras novas: o custo de { $works } níveis deste prédio.
state-sale-groups = É { $part } do capital do Estado. A favor: { $for }. Contra: { $against }. Se tudo sair no mesmo ano, a legitimidade de janeiro muda { $effect }.
state-sale-groups-tip = Cada grupo pesa a venda como pesa a propriedade do Estado numa lei, pelo peso político que tem.
state-sale-nobody = ninguém
state-sale-movement = Já há um movimento pela estatização: enquanto houver desemprego, a venda o faz crescer.
state-sale-planned = Na economia planejada não há comprador independente do Estado.
state-sale-law = Ver a lei de propriedade
state-sale-occupied = O estado está ocupado pelo inimigo: ninguém compra.
state-sale-no-level = O Estado não tem mais nível deste prédio aqui.
state-sale-loss = Dá prejuízo: ninguém compra. Troque o método ou feche.
state-sale-no-money = Nenhum comprador tem dinheiro para um nível neste mês: a venda espera.
state-sale-below = Vale { $worth } do custo hoje, e o mínimo é { $floor }: baixe o mínimo ou troque o método.
