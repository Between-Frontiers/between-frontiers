## Janela Economia: o que o país tem construído
cmd-window-economy = Economia: prédios e obras
    .short = Economia
economy-title = Economia
economy-tab-buildings = Prédios
economy-waiting = Os números chegam no fim da primeira semana.
economy-basis = Produção e lucro anuais aos preços da última semana. Uso = capacidade utilizada.
economy-group-all = Todos
economy-group-chip = { $group } · { $levels }
economy-col-building = Prédio
economy-col-levels = Níveis
economy-col-workers = Empregados
economy-col-output = Produção
economy-col-use = Uso
economy-col-profit = Lucro
economy-col-states = Estados
economy-levels-building = { $levels } +{ $building }
economy-building-note = O “+” depois dos níveis conta os que estão em obras ({ $n } no país).
economy-none = Nenhum prédio com estes filtros.
economy-goto-state = Abrir o painel do estado
methods-basis = Valores de um nível num ano, aos preços da última semana, com o salário e a produtividade média do país.
economy-missing = Serviços públicos que o país ainda não tem
economy-none-yet = { $building }: nenhum prédio ainda.
economy-build-first = Construir
economy-no-work-offered = As obras não oferecem este prédio hoje.
economy-public = Serviços públicos
economy-public-note = O Estado escolhe o método e paga por ele; não há donos nem lucro.
economy-filter-better = Tem método melhor ({ $n })
economy-filter-better-tip = Só os prédios em que outro método disponível renderia mais que o usado em algum estado; nos serviços públicos, os que entregariam mais.
economy-filter-other = Dá para trocar ({ $n })
economy-filter-other-tip = Só os prédios com outro método que o país já conhece e cujos insumos o mercado tem.
economy-sort-gain = Ordenar por ganho
economy-sort-gain-tip = Primeiro os prédios em que os donos ganhariam mais por ano se todos os estados usassem o método que mais rende hoje.
methods-see = ver
methods-see-tip = Abre a página do método em uso, com o que cada troca faria em um ano.
methods-numbers = Ver números
methods-in-use = em uso em { $on } de { N($states, "estado", "estados") }
methods-in-use-here = em uso neste estado
methods-free = disponível, sem uso
methods-short = falta insumo no mercado
methods-short-why = O mercado atende só parte dos pedidos: { $goods }.
methods-short-good = { $good } ({ $share })
methods-level = Um nível, por ano
methods-level-cost = Custo: { $value }
methods-level-profit = Lucro dos donos: { $value }
methods-level-makes = Entrega: { $value }
methods-level-uses = Usa: { $value }
methods-level-hands = Empregos: { $value }
methods-cost = Custo para o Estado e os usuários
methods-single = É o único método deste prédio: não há o que escolher.
methods-who-owners = Quem escolhe são os donos, a menos que o governo fixe um método. A troca é paga pelo fundo de investimento do país.
methods-who-public = Quem escolhe é o Estado. A troca é paga pelo fundo de investimento do país; o serviço, pelo Tesouro e pelos usuários, conforme a lei.
methods-reach = Fixar vale para { $states ->
    [1] o único estado
   *[other] os { $states } estados
} com este prédio.
methods-fixed-on = Já usam o método fixado: { $on } de { N($states, "estado", "estados") }.
methods-when-state = Este estado revê os métodos em { $month }.
methods-when-january = As trocas acontecem em janeiro.
methods-when-first = No primeiro ano da partida ninguém troca de método.
methods-when-levels = A troca é nível por nível, conforme as máquinas chegam.
methods-click-see = Clique para abrir a página do método.
methods-do-research = Ver na Pesquisa
methods-do-fix = Fixar no país todo
methods-do-law = Mudar a lei de propriedade
methods-do-release = Devolver aos donos
methods-do-release-public = Deixar de fixar
methods-gradual = Troca gradual: cada estado revê os métodos num mês do ano. Neste mês { $now } { $now ->
    [one] estado reviu
   *[other] estados reviram
}, no próximo { $next }, de { $states } do país.
methods-best-none = Nenhum método roda hoje: falta insumo no mercado.
methods-owners-pick = escolha dos donos hoje
methods-needs = pede { $tech } na etapa industrial (hoje: { $stage })
methods-not-yet = ainda não disponível
methods-inputs = Usa
methods-outputs = Produz
methods-jobs = Emprega
methods-profit = Lucro dos donos
economy-state-firms = Empresas do Estado: { N($levels, "nível", "níveis") } (o lucro e o prejuízo delas vão ao Tesouro)
economy-state-firm-name = { $building } · do Estado
methods-fixed-off = Nesta partida, os proprietários escolhem o método de produção. O governo não pode fixá-lo.
methods-fixed-laissez = Sob o laissez-faire o governo não fixa método.
methods-fixed-laissez-public = Sob o laissez-faire o governo não impõe um método ao país todo: em cada estado, o serviço fica com o que rende mais.
methods-own = { $count ->
    [one] { $own } dos { $all } níveis é do Estado: você escolhe o método dele.
   *[other] { $own } dos { $all } níveis são do Estado: você escolhe o método deles.
} { $private ->
    [0] {""}
    [one] O outro é privado e escolhe sozinho sob o laissez-faire.
   *[other] Os outros { $others } são privados e escolhem sozinhos sob o laissez-faire.
}
methods-own-pays = O Tesouro paga a troca dos níveis do Estado.
methods-own-done = Os níveis do Estado já rodam esse método.
methods-own-progress = { $on } de { $own } trocados; à espera das máquinas: { $coming }.
methods-own-cash = Por falta de caixa no Tesouro, ainda não começaram: { $n }.
methods-own-cannot = Sem tecnologia, insumo, energia ou transporte no lugar: { $n }.
methods-when-order = O método fixado começa na próxima segunda-feira.
methods-fixed-resting = Suspenso pela lei: sob o laissez-faire o método fixado não vale, e os donos escolhem até a lei de propriedade mudar.
methods-fixed-badge = fixado pelo governo
economy-search = Buscar prédio ou estado
economy-place-all = Todos os estados
economy-place-metropole = Metrópole
economy-place-colonies = Colônias
economy-state-owned-name = { $building } · { $levels } do Estado

# A página de um método: o que a troca faz em um ano (method_sheet.rs)
ahead-back = Voltar aos prédios
ahead-reading = Calculando um ano à frente…
ahead-in-use = Já é o método em uso: nada muda.
ahead-none-built = O país ainda não tem este prédio: nada muda.
ahead-none-own = Nenhum nível daqui é do Estado: a ordem não mudaria nada.
ahead-no-shortage = Nenhuma falta ou alta grande à vista
ahead-short-states = Passa a faltar { $good } em ≈ { $n } de { $states } estados
ahead-short-country = Passa a faltar { $good } no país
ahead-dear-states = { $good } tende a encarecer muito em ≈ { $n } de { $states } estados
ahead-dear-country = { $good } tende a encarecer muito
ahead-build = Construir: { $building }
ahead-col-good = Bem · variação por ano
ahead-col-left = Falta ou sobra por ano
ahead-col-price = Preço · sem → com a troca
ahead-uses-more = Usa a mais ≈ { $n }
ahead-uses-less = Usa a menos ≈ { $n }
ahead-makes-more = Produz a mais ≈ { $n }
ahead-makes-less = Produz a menos ≈ { $n }
ahead-missing = falta { $n }
ahead-spare = sobra { $n }
ahead-even = em equilíbrio
ahead-then = ≈ { $left }
ahead-without = sem a troca: { $left }
ahead-lacks = Falta em ≈ { $n } de { $states } estados
ahead-lacked = Já falta em { $n } de { $states } estados
ahead-no-lack = Sem falta
ahead-worst = Pior: { $state }
ahead-dearest = Maior alta: { $state }
ahead-more-states = e { $n ->
    [one] outro estado
   *[other] outros { $n } estados
}
ahead-falls-much = tende a cair muito
ahead-falls = tende a cair
ahead-same = quase igual
ahead-rises = tende a subir
ahead-rises-much = tende a subir muito
ahead-doubles = tende a mais que dobrar
ahead-price = { $still } → ≈ { $then } do normal
ahead-brief = { $word } · { $still } → ≈ { $then }
ahead-how = Quem escolhe, quem paga e quando
ahead-hands = Empregos com a troca completa: { $n }
ahead-profit = Diferença no lucro dos donos por ano, se os preços ficassem como hoje
ahead-profit-note = A troca mexe nos preços, e o lucro muda com eles.
ahead-left-out = Só o efeito direto desta troca, já completa, um ano à frente. O resto da economia e o exterior também movem os preços, e isso não entra na conta.
