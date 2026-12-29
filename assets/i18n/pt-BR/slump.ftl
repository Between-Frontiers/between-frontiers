## Crise econômica: a página das Agendas e o aviso do painel lateral.

slump-title = Crise econômica
slump-cause = A produção caiu, ou uma corrida aos bancos se juntou a lucro muito baixo.
slump-rule = Abre quando a produção de três meses fica { $fall } ou mais abaixo da dos mesmos meses do ano anterior, ou quando uma corrida aos bancos se junta a { $n } meses seguidos de lucro { $profit } ou mais abaixo da tendência. Fecha depois de { $all } meses seguidos sem nenhum sinal aceso.
slump-progress = Sinais acesos: { $lit } · { $calm } de { $all } meses sem sinal
slump-pace = { $month }º mês · { $calm } de { $all } sem sinal
slump-opened = Aberta em { $date } · { $month }º mês
slump-lit-output = produção { $fall }
slump-lit-run = corrida aos bancos
slump-lit-profit = lucro { $fall }
slump-none-lit = Nenhum sinal aceso.
slump-calm = Para encerrar: meses seguidos sem sinal
slump-calm-value = { $calm } de { $all }
slump-calm-left = { $n ->
    [one] falta { $n }
   *[other] faltam { $n }
}
slump-calm-tip = Um sinal que acende leva a conta de volta a zero. Conta-se no primeiro dia de cada mês.

slump-chart = Produção, mês a mês
slump-chart-tip = Produção por semana em cada mês, contra a média dos três primeiros meses do gráfico. O sinal compara os três últimos com esses três, que são os mesmos meses do ano anterior.
slump-chart-zero = igual
slump-chart-opened = abertura

slump-signs = Sinais
slump-col-sign = Sinal
slump-col-now = Agora
slump-col-lights = Acende em
slump-lit = aceso
slump-or = ou
slump-and = e
slump-yes = sim
slump-no = não
slump-sign-output = Produção
slump-sign-output-tip = Três meses contra os mesmos três do ano anterior. Acende sozinha.
slump-sign-run = Corrida aos bancos
slump-sign-run-tip = As famílias tiram o dinheiro dos bancos. Só abre a crise junto com o lucro.
slump-sign-profit = Lucro das empresas
slump-sign-profit-tip = Lucro do mês contra a tendência dele. Só abre a crise junto com a corrida aos bancos.
slump-sign-profit-now = { $fall } · { $month }º mês
slump-sign-profit-limit = { $fall } por { $n } meses
slump-opened-by = Abriu por: { $signs }.
slump-by-output = produção
slump-by-run = corrida aos bancos
slump-by-profit = lucro

slump-watch = Também acompanhe
slump-watch-tip = Andam junto com a crise, mas não a abrem nem a encerram.
slump-jobless = Desemprego
slump-jobless-up = { $now } · +{ $points } p.p. desde a abertura
slump-jobless-down = { $now } · −{ $points } p.p. desde a abertura
slump-gold = Ouro abaixo da cobertura legal
slump-gold-weeks = { $n ->
    [one] { $n } semana
   *[other] { $n } semanas
}

slump-at-work = Já em ação sem ordem sua
slump-rule-tax = Imposto
slump-rule-tax-tip = Correção que a regra do orçamento faz na arrecadação, contra as alíquotas da lei.
slump-rule-bought = Compras do Estado
slump-rule-bought-tip = Quanto a regra do orçamento muda as compras do Estado, contra o que ele compraria com o caixa em ordem.

slump-answers = Respostas
slump-answers-hint = Nenhuma é obrigatória. Abra uma linha para ver o efeito e o custo.
slump-col-state = Estado
slump-col-answer = Resposta
slump-col-today = Hoje
slump-col-pace = Vale em
slump-against-output = contra: produção fraca
slump-against-run = contra: corrida bancária
slump-against-profit = contra: lucro fraco
slump-state-open = disponível
slump-state-in-force = em vigor
slump-state-since = desde { $date }
slump-state-fixed = fixado
slump-state-by-you = pelo governo
slump-state-by-folder = pela pasta
slump-state-locked = indisponível
slump-state-bank = o banco central decide
slump-state-asked = pedida
slump-state-next-week = vale na próxima semana
slump-state-off = não se aplica
slump-state-off-gold = já fora do ouro
slump-today-insured = com garantia
slump-today-uninsured = sem garantia
slump-today-works = { $money } por semana
slump-today-works-queue = { $n } na fila, caixa de { $cash }
slump-today-deficit = déficit de { $money }
slump-today-surplus = superávit de { $money }
slump-today-of-gdp = { $share } do PIB por ano
slump-today-rate = { $rate } ao ano
slump-today-cover = cobertura { $cover }
slump-today-tariff = tarifa média
slump-open-gold = Decidir sobre o padrão-ouro

slump-answer-deposits = Garantir os depósitos
slump-answer-deposits-pace = até 1 mês
slump-answer-deposits-does = Encerra a corrida aos bancos na virada do mês e impede outra enquanto a lei durar.
slump-answer-deposits-costs = Custo: só político, com quem perde com a lei.
slump-answer-gold = Sair do padrão-ouro
slump-answer-gold-pace = 1 semana
slump-answer-gold-link = Decidir
slump-answer-gold-does = A falta de ouro deixa de subir os juros e de impedir o banco central de criar moeda.
slump-answer-gold-costs = Custo: os juros dos títulos sobem por alguns anos, e a dívida em moeda estrangeira fica mais cara.
slump-answer-rate = Baixar os juros
slump-answer-rate-pace = 1 semana
slump-answer-rate-does = Crédito mais barato para as empresas e para o Tesouro.
slump-answer-rate-costs = Custo: no padrão-ouro, juro baixo pode levar embora as reservas. Fora dele, pode subir os preços.
slump-answer-works = Fazer obras públicas
slump-answer-works-pace = 6 meses ou mais
slump-answer-works-does = Emprega gente e compra material enquanto a obra dura; o prédio só serve quando fica pronto.
slump-answer-works-costs = Custo: gasta o caixa. Com caixa curto e juro alto, a verba da obra seca.
slump-today-tax-same = igual à lei
slump-today-tax-over = { $share } acima da lei
slump-today-tax-under = { $share } abaixo da lei
slump-today-tax-rule = pela regra do orçamento
slump-answer-tax = Segurar o imposto
slump-answer-tax-pace = próximo janeiro
slump-answer-tax-does = Janeiro não sobe os impostos, e as famílias e empresas ficam com mais para gastar.
slump-answer-tax-costs = Custo: o Tesouro arrecada menos e deve mais.
slump-answer-deficit = Aceitar um déficit maior
slump-answer-deficit-pace = 1 semana
slump-answer-deficit-does = O Estado mantém as compras com dinheiro emprestado, em vez de cortar.
slump-answer-deficit-costs = Custo: a dívida cresce. Numa corrida aos bancos, as famílias não compram títulos.
slump-answer-tariff = Subir tarifas
slump-answer-tariff-pace = 1 semana
slump-answer-tariff-does = Protege a venda das empresas do país e rende receita.
slump-answer-tariff-costs = Custo: o produto importado encarece, e os parceiros podem responder.

slump-orders-title = Obras e imposto na crise
slump-orders-end = As duas ordens mudam quando você quiser e acabam no dia em que a crise fecha.
slump-orders-works = Obras além da verba de sempre, em parte do PIB por ano
slump-orders-works-tip = Parte do PIB do ano passado. A cada mês começam obras novas, mesmo com o caixa abaixo da reserva. O Tesouro vende títulos para pagá-las, e isso aumenta a dívida. Obra começada termina.
slump-orders-none = Nenhuma
slump-orders-room = Os credores financiam hoje { $room } dos { $asked } por ano.
slump-orders-refused = Os credores não financiam nada hoje: a dívida ou os juros estão altos demais.
slump-orders-gold = O ouro cobre { $cover } da moeda, e a lei exige { $legal }. Abaixo disso nenhuma obra nova começa, e a verba destes meses se perde. As obras começadas continuam. Fora do padrão-ouro, essa exigência acaba.
slump-orders-paid = Obra pedida e paga em 12 meses
slump-orders-paid-tip = O Tesouro paga a obra enquanto ela anda, seis meses ou mais. Conta fechada no dia 8 de cada mês.
slump-orders-owed = Obra começada e ainda por pagar
slump-orders-builders = A construção civil está no limite: atende só { $met } do que as obras pedem.
slump-orders-waiting = As obras novas começam no dia 8.
slump-orders-saving = A próxima obra custa mais que a verba junta. A sobra fica para o mês seguinte.
slump-orders-queue = Já há mais de um ano de obra na fila. A verba espera a fila andar.
slump-orders-nothing = Não há o que construir nas áreas com peso no orçamento.
slump-orders-debt = Dívida do Estado, em parte do PIB
slump-orders-rate = Juros dos títulos, ao ano
slump-orders-cover = Ouro que cobre a moeda
slump-orders-cover-tip = As reservas do país divididas pela moeda em circulação. A obra compra material importado, e isso gasta reservas.
slump-orders-leaves = Com { $leaves } ou menos, o capital começa a sair, e o país pode perder o padrão-ouro. A obra gasta ouro e aproxima o país desse ponto.
slump-orders-tax = Imposto em janeiro
slump-orders-tax-tip = Com o caixa negativo ou os juros altos, a regra do orçamento sobe os impostos todo janeiro. Segurar impede a subida; o que a regra baixar continua valendo.
slump-orders-tax-rule = Pela regra
slump-orders-tax-hold = Não subir

journal-open-works = Abrir as obras
journal-open-trade = Abrir o comércio

outliner-slump-over = Crise encerrada
outliner-slump-over-line = depois de { $n ->
    [one] { $n } mês
   *[other] { $n } meses
}
