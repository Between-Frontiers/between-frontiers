## Janela Economia: o que o país tem construído
cmd-window-economy = Economia: prédios e obras
    .short = Economia
economy-title = Economia
economy-tab-buildings = Prédios
economy-waiting = Os números chegam no fim da primeira semana.
economy-basis = Produção e lucro anuais a preços deste mês. Uso = capacidade utilizada.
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
economy-none = Nenhum prédio neste setor.
economy-goto-state = Abrir o painel do estado
economy-tab-methods = Métodos
methods-basis = Como cada prédio produz. Pela regra histórica, os donos escolhem o método que mais rende sobre o capital e trocam uma vez por ano, se outro render 10 % mais, pagando o equipamento com o fundo de investimento do país. Valores por nível e por ano, aos preços deste mês.
methods-gradual = Troca gradual: cada estado revê os métodos num mês do ano. Neste mês { $now } { $now ->
    [one] estado reviu
   *[other] estados reviram
}, no próximo { $next }, de { $states } do país.
methods-none = O país não tem prédio com mais de um método.
methods-kind = { $building } · { $levels }
methods-best = Os donos escolheriam hoje, onde o estado tiver transporte e energia: { $method }
methods-best-none = Nenhum método roda hoje: falta insumo no mercado.
methods-owners-pick = escolha dos donos hoje
methods-needs = pede { $tech }
methods-not-yet = ainda não disponível
methods-inputs = Usa
methods-outputs = Produz
methods-jobs = Emprega
methods-profit = Lucro dos donos
economy-state-firms = Empresas do Estado: { N($levels, "nível", "níveis") } (o lucro e o prejuízo delas vão ao Tesouro)
economy-state-firm-name = { $building } · do Estado
methods-who = Quem escolhe o método:
methods-rule = Regra histórica (os donos)
methods-fixed = Fixado pelo governo
methods-fixed-off = Nesta partida, os proprietários escolhem o método de produção. O governo não pode fixá-lo.
methods-fixed-can = O governo pode fixar um método para todas as plantas deste prédio no país. As plantas trocam { $when }, com o fundo de investimento pagando o equipamento antes das obras novas; os donos perdem o lucro da diferença.
methods-fixed-laissez = Sob o laissez-faire o governo não fixa método. Mude a lei de propriedade (Leis) para fixar.
methods-own = { $count ->
    [one] { $own } dos { $all } níveis é do Estado: você escolhe o método dele.
   *[other] { $own } dos { $all } níveis são do Estado: você escolhe o método deles.
} { $private ->
    [0] {""}
    [one] O outro é privado e escolhe sozinho sob o laissez-faire.
   *[other] Os outros { $others } são privados e escolhem sozinhos sob o laissez-faire.
}
methods-own-when = A troca começa { $when } e o Tesouro paga.
methods-own-done = Os níveis do Estado já rodam esse método.
methods-own-progress = { $on } de { $own } trocados; à espera das máquinas: { $coming }.
methods-own-cash = Por falta de caixa no Tesouro, ainda não começaram: { $n }.
methods-own-cannot = Sem tecnologia, insumo, energia ou transporte no lugar: { $n }.
methods-fixed-now = Fixado: { $method }. Estados que já usam: { $on } de { $states }; os outros trocam { $when }, conforme o fundo de investimento paga o equipamento.
methods-fixed-when-january = em janeiro
methods-fixed-when-turn = no mês em que cada estado revê os métodos
methods-fixed-when-monday = a partir da próxima segunda-feira
methods-fixed-resting = Suspenso pela lei: sob o laissez-faire o método fixado não vale, e os donos escolhem até a lei de propriedade mudar.
methods-fixed-badge = fixado pelo governo
methods-fix-this = Fixar
economy-search = Buscar prédio ou estado
economy-place-all = Todos os estados
economy-place-metropole = Metrópole
economy-place-colonies = Colônias
economy-state-owned-name = { $building } · { $levels } do Estado
