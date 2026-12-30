# Padrão-ouro: câmbio, reservas e capital (aba Moeda e dívida)
points-reason-exchange = Antes de mudar o regime de câmbio ou o controle de capital
gold-points = { $value } { $n ->
    [one] ponto percentual
   *[other] pontos percentuais
}
gold-title = Câmbio e reservas
gold-regime-float = Câmbio flutuante
gold-regime-gold = Padrão-ouro
gold-regime-control = Câmbio fixo com controle
gold-regime-float-tip = O câmbio anda até a paridade do poder de compra; os juros seguem a inflação e o emprego.
gold-regime-gold-tip = O câmbio fica na paridade; a cobertura das reservas manda nos juros: abaixo da cobertura legal, os juros sobem além do que a inflação e o emprego pedem e o banco não cria moeda.
gold-regime-control-tip = A paridade fica, mas atrás do controle cambial: sem a regra da cobertura e sem saída por ela; o que o país não consegue pagar fica bloqueado lá fora na moeda dele.
gold-by-rule = decidido pelo banco central
gold-by-government = fixado pelo governo
gold-pending = Pedido ao governo: { $choice }. Vale na próxima semana.
gold-regime-by = Regime { $by }.
gold-worth-value = { $share } do valor de 1925
gold-chart-worth = Valor da moeda desde a abertura desta partida, % do valor de 1925. Para cima, moeda mais forte.
gold-chart-reserves = Reservas desde a abertura desta partida
gold-cover-line = As reservas cobrem { $cover } da moeda emitida · mínimo por lei { $legal } · limite para sair do ouro { $floor }
gold-cover-line-off = As reservas cobrem { $cover } da moeda emitida · mínimo por lei { $legal } · limite para sair do ouro { $floor } · só pesa no ouro
gold-cover-tip = Cobertura: ouro e divisas do banco central, à taxa de câmbio real, sobre a base monetária (as notas e os depósitos do banco: o que o jogo emitiu, títulos e crédito, mais o resto da base de 1925). Vai de −1000 % a +1000 %. A marca branca é a cobertura legal; a vermelha, o piso.
gold-below-legal = Abaixo da cobertura legal há { $weeks } { $weeks ->
    [one] semana
   *[other] semanas
}:
gold-below-floor-rule = Abaixo do piso há { $weeks } { $weeks ->
    [one] semana
   *[other] semanas
}: o banco central sai do padrão-ouro em { $left } { $left ->
    [one] semana
   *[other] semanas
}.
gold-below-floor-defend = Abaixo do piso há { $weeks } { $weeks ->
    [one] semana
   *[other] semanas
}: o governo segura a paridade com os juros da regra e só sai do ouro quando as reservas (ouro e divisas) acabarem.
gold-below-floor-devalue = Abaixo do piso há { $weeks } { $weeks ->
    [one] semana
   *[other] semanas
}: em { $left } { $left ->
    [one] semana
   *[other] semanas
} o governo move a paridade em { $share } e fica no ouro; a contagem recomeça depois.
gold-posture = Abaixo do piso
gold-posture-rule = Banco central: sai do ouro
gold-posture-fixed = Fixado pelo governo
gold-posture-defend = Defender
gold-posture-devalue = Desvalorizar
gold-posture-rule-means = Depois de algumas semanas abaixo do piso, o país sai do ouro e o câmbio flutua; o prêmio de risco sobe por alguns anos.
gold-posture-defend-means = Segura a paridade com os juros da regra até as reservas (ouro e divisas) acabarem: deflação e desemprego no lugar da desvalorização.
gold-posture-devalue-means = Move a paridade em { $share } e fica no ouro: quem tem a nossa moeda perde, e a cobertura volta a subir.
gold-premium = Prêmio de risco
gold-premium-tip = Pontos que uma saída do ouro deixou nos juros dos títulos; caem a zero em alguns anos.
gold-reserves = Reservas do banco central
gold-reserves-tip = Ouro e divisas, em dólares a preços-base, como no balanço de pagamentos. A campanha abre com os estoques de dezembro de 1925.
gold-reserves-gold = Ouro
gold-reserves-fx = Em divisas: { $country }
gold-reserves-fx-tip = Divisas { DE($country) }. Perdem valor quando a moeda { DE($country) } cai, numa desvalorização ou flutuando: se a paridade dela subir { $share }, estas reservas perdem { $loss }.
gold-owed = Nossa moeda nas reservas de fora
gold-owed-tip = O que os bancos centrais de fora guardam na nossa moeda: sai das nossas reservas líquidas e perde valor com ela.
gold-capital = Capital privado
gold-capital-tip = O capital segue o retorno esperado: os juros sem o prêmio, menos a inflação e o risco do câmbio. O de curto prazo foge mais depressa.
gold-controls = Controle de capital
gold-controls-on = ligado
gold-controls-off = desligado
gold-controls-tip = Com controle de capital, o país não empresta lá fora nem recebe capital novo, e as posições ficam congeladas; os juros continuam pagos.
gold-controls-ask-on = Ligar o controle de capital…
gold-controls-ask-off = Desligar o controle de capital…
gold-controls-on-means = Ligar congela todas as posições, as nossas lá fora e as de fora aqui, e corta capital novo nos dois sentidos; o prêmio de risco sobe { $points }. Um ponto de restauração é gravado antes, se os Ajustes pedirem.
gold-controls-off-means = Desligar solta as posições: o capital volta a seguir os juros, e o de curto prazo pode sair depressa se o retorno daqui for baixo. Um ponto de restauração é gravado antes, se os Ajustes pedirem.
gold-controls-turn-on = Ligar o controle
gold-controls-turn-off = Desligar o controle
gold-choice-prewar = aderir ao ouro na paridade de antes da guerra
gold-choice-market = aderir ao ouro no câmbio do dia
gold-choice-float = sair do ouro e flutuar
gold-choice-control = segurar a paridade sob controle cambial
gold-choice-devalue = desvalorizar e ficar no ouro
gold-reserves-rest = Em { $n } outras moedas
gold-capital-abroad-long = Nossos poupadores lá fora, longo prazo
gold-capital-abroad-short = Nossos poupadores lá fora, curto prazo
gold-capital-here-long = De fora aplicado aqui, longo prazo
gold-capital-here-short = De fora aplicado aqui, curto prazo
gold-below-legal-rate = juros { $points } mais altos por causa da cobertura;
gold-below-legal-rate-fixed = os juros estão fixados pelo governo, sem o acréscimo da cobertura;
gold-below-legal-stop = o banco não cria moeda e, em { $left } { $left ->
    [one] semana
   *[other] semanas
}, começa a retirar moeda.
gold-below-legal-withdrawing = o banco está retirando moeda: { $share } do PIB ao ano.
gold-reserves-net = Reservas líquidas
gold-reserves-net-tip = Reservas menos a nossa moeda nas reservas de fora: o que sobra se os de fora trocassem a nossa moeda que guardam. A cobertura conta as reservas brutas, sem esse desconto.

# A decisão do regime de câmbio (Agendas)
gold-decision-open = Regime de câmbio…
gold-decision-title = Regime de câmbio
gold-decision-no-prewar = Este país não tem preço de antes da guerra nos dados: só dá para entrar pelo preço de hoje.
gold-decision-confirm = Confirmar
gold-regime-float-is = O governo não escolhe a cotação. Ela segue a diferença entre os preços daqui e os de fora, e as reservas pagam o déficit externo.
gold-regime-gold-is = O preço da moeda fica preso ao ouro. As reservas precisam cobrir a parte da moeda emitida que a lei manda.
gold-regime-control-is = O governo segura o preço da moeda e bloqueia a entrada e a saída de capital.
regime-as-today = { $regime }, como está hoje
regime-today = { $regime } · hoje
regime-by-folder = Quem decide hoje é o Ministério da Fazenda. Escolher um regime passa a decisão para o governo.
regime-by-bank = Quem decide hoje é o banco central. Escolher um regime passa a decisão para o governo.
regime-by-government = Quem decide hoje é o governo.
regime-back-folder = Deixar o Ministério da Fazenda decidir
regime-back-bank = Deixar o banco central decidir
regime-choose = Escolher
regime-cancel = Cancelar escolha
regime-pick-prewar = Ouro, ao preço de antes da guerra
regime-pick-market = Ouro, ao preço de hoje
regime-price-market = Preço de hoje
regime-price-prewar = Preço de antes da guerra
regime-price-rate = juros { $rate }
regime-rate = { $now } → ≈ { $next }
regime-ends = sai do ouro em { $weeks } { $weeks ->
    [one] semana
   *[other] semanas
} se ficar assim
regime-ends-defend = abaixo do limite: segura até as reservas acabarem
regime-ends-devalue = o preço da moeda cai em { $weeks } { $weeks ->
    [one] semana
   *[other] semanas
} se ficar assim
regime-row-gain = Ganha
regime-row-cost = Perde
regime-row-worth = Valor da moeda
regime-row-worth-tip = Quanto a moeda vale hoje em relação ao que valia em 1925. Acima de 100 %, está mais forte.
regime-row-rate = Juros ao ano
regime-row-rate-tip = Previsão com as reservas e os preços de hoje. Fora do ouro, os juros seguem a inflação e o emprego. No ouro, sobem quando as reservas cobrem menos que o mínimo por lei. Se o governo fixou os juros, ficam onde ele os pôs.
regime-row-cover = Reservas, % da moeda emitida
regime-row-cover-tip = Quanto da moeda emitida o ouro e as divisas do banco central cobrem. Só pesa no ouro.
regime-row-money = Dinheiro para o Tesouro
regime-row-money-tip = Se o banco central pode criar moeda para cobrir o déficit do governo.
regime-row-capital = Capital
regime-row-capital-tip = O que o regime faz com o dinheiro que entra no país e sai dele em busca de rendimento.
regime-gain-float = As reservas não obrigam a nada
regime-gain-gold = Preço fixo, sem desconto por flutuação
regime-gain-control = Preço fixo sem depender das reservas
regime-cost-float = Empréstimo de fora sai mais caro
regime-cost-gold = A moeda emitida fica limitada pelas reservas
regime-cost-gold-short = Juros mais altos e emissão suspensa
regime-cost-gold-stopped = Emissão suspensa
regime-cost-control = Capital travado e risco maior
regime-worth-float = Mercado · { $worth }
regime-worth-gold = Fixo em ouro · { $worth }
regime-worth-control = Governo fixa em { $worth }
regime-worth-times = { $times } vezes o valor de hoje
regime-cover-float = { $cover } · não obrigam a nada. Caem quando o país paga a fora mais do que recebe.
regime-cover-control = { $cover } · não obrigam a nada
regime-cover-floor = { $cover } · abaixo do limite
regime-cover-legal = { $cover } · abaixo do mínimo
regime-cover-room = { $cover } · acima do mínimo
regime-money-lends = Pode receber: o banco central obedece ao governo
regime-money-apart = Não recebe: banco central independente
regime-money-stopped = Suspenso
regime-capital-float = Circula, com risco de flutuação
regime-capital-gold = Circula, sem risco de flutuação
regime-capital-leaves = Perto do limite, o capital se afasta
regime-capital-flees = Abaixo do limite, o capital foge
regime-capital-control = Entrada e saída bloqueadas
regime-limits = No ouro: mínimo por lei { $legal } · limite para sair do ouro { $floor }. Previsão com as reservas e os preços de hoje.
regime-result-none = O preço da moeda pode variar com o mercado ou ficar fixo. No ouro, quem o sustenta são as reservas. Com controle, o governo segura o preço de hoje e bloqueia o capital.
regime-result-dearer = Se entrar no ouro com a moeda a { $times } vezes o valor de hoje, as mesmas reservas cobrem { $cover } do dinheiro emitido. A dívida em moeda estrangeira pesa menos.
regime-result-cheaper = Se entrar no ouro com a moeda a { $times } do valor de hoje, as mesmas reservas cobrem { $cover } do dinheiro emitido. A dívida em moeda estrangeira pesa mais.
regime-result-falls = As reservas cobririam { $cover }, e o limite para ficar no ouro é { $floor }. Se ficar assim por { $weeks } semanas, o país sai do ouro: o câmbio passa a flutuar, ou fica fixo com controle se a dívida em moeda estrangeira passar de { $debt } do PIB.
regime-result-falls-defend = As reservas cobririam { $cover }, abaixo do limite de { $floor }. O governo mandou defender o preço: o país só sai do ouro quando as reservas acabarem.
regime-result-falls-devalue = As reservas cobririam { $cover }, abaixo do limite de { $floor }. O governo mandou desvalorizar: se ficar assim por { $weeks } semanas, o preço em ouro muda { $share } e o país continua no ouro.
regime-result-short = As reservas cobririam { $cover }, e o mínimo por lei é { $legal }. Enquanto faltar, o banco central não cria moeda. Depois de { $weeks } semanas, começa a retirar moeda, e os preços caem.
regime-result-room = As reservas cobririam { $cover }, acima do mínimo por lei de { $legal }. Se caírem abaixo dele, os juros sobem e a emissão para.
regime-to-confirm = { $choice } · por confirmar
regime-when = Vale na semana seguinte. Antes da mudança, o jogo grava um ponto de restauração.
gold-choice-float-means = O câmbio passa a seguir a diferença entre os preços daqui e os de fora, e os juros voltam a seguir a inflação e o emprego. Se vier do ouro, quem tem a nossa moeda perde se ela cair, e o prêmio de risco sobe por alguns anos.
gold-choice-control-means = O governo segura o preço de hoje. As reservas não obrigam a nada, o capital fica congelado nos dois sentidos, e o que o país não consegue pagar fica bloqueado lá fora.
gold-choice-rule-means = O banco central volta a decidir: sai do ouro abaixo do limite e volta a ele com inflação baixa e reservas bastantes.

# A lente do padrão-ouro e o aviso do diário
lens-ties-gold = Padrão-ouro: quem está no ouro
legend-gold-off = O padrão-ouro está desligado nesta partida.
legend-gold-on = No padrão-ouro
legend-gold-control = Paridade sob controle cambial
legend-gold-float = Câmbio flutuante
legend-gold-count = { $gold } no ouro · { $control } sob controle · { $float } flutuando
tip-gold-on = No padrão-ouro: paridade { $parity } (1925 = 100), cobertura { $cover } para uma legal de { $legal }
tip-gold-control = Paridade { $parity } (1925 = 100) sob controle cambial
tip-gold-float = Câmbio flutuante
journal-gold-title = Padrão-ouro
journal-gold-cause-below = As reservas cobrem menos que a cobertura legal: pela regra, os juros sobem e o banco não cria moeda. Abaixo do piso, o país sai do ouro.
journal-gold-cause-world = Quem entrou e quem saiu do padrão-ouro nos últimos doze meses. Quando o maior emissor das suas divisas sai, o país pode sair junto.
journal-gold-cond-cover = Cobertura acima da legal
journal-gold-join = { $month } de { $year } · { $country } entrou no padrão-ouro
journal-gold-leave = { $month } de { $year } · { $country } saiu do padrão-ouro pela cobertura
journal-gold-contagion = { $month } de { $year } · { $country } saiu do padrão-ouro junto com o emissor das suas divisas
journal-gold-control = { $month } de { $year } · { $country } passou a segurar a paridade sob controle cambial
journal-gold-devalue = { $month } de { $year } · { $country } desvalorizou a paridade e ficou no ouro
journal-gold-abandon = { $month } de { $year } · { $country } deixou o padrão-ouro por decisão do governo
journal-gold-cond-below = Cobertura abaixo da legal
