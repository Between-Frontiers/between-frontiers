# Lente de construção: o catálogo, a faixa do pedido, a fila e a ficha do estado
build-open = Construir no mapa
build-open-tip = Escolha um prédio e clique nos estados: cada clique põe obras na fila
build-title = Construção
build-close = Fechar
build-close-tip = Fechar a construção (Esc)
build-fold = Recolher
build-fold-tip = Recolher a lista e deixar o mapa livre
build-change = Trocar de prédio
build-search = Procurar prédio ou bem
build-search-queue = Procurar na fila
build-order-needed = O que falta
build-order-name = Nome
build-order-cost = Custo
build-order-tip = Ordem da lista
build-sector-all = Todos os setores
build-heads = Falta por ano · custo de uma obra
build-rest-show = Mostrar { N($n, "prédio", "prédios") } em dia ou já na fila
build-rest-hide = Esconder os que estão em dia ou já na fila
build-none-found = Nenhum prédio com essa procura.
build-waiting = Lendo os prédios do país…
build-line-short = { $good }: faltam { $gap } · { N($n, "obra", "obras") }
build-line-abroad = { $good }: { $gap } vêm de fora
build-line-states = { $good }: falta em { N($n, "estado", "estados") } · aqui cabe em { $fits } deles
build-line-states-none = { $good }: falta em { N($n, "estado", "estados") }, e em nenhum cabe este prédio
build-line-covered = { $good }: a fila cobre o que falta
build-line-starved = A fila cobre { $good }, mas faltará { $input }
build-line-even = { $good }: em dia
build-line-plenty = { $good }: já sobra
build-line-service = Serviço público
build-line-tech = Falta pesquisar { $tech }
build-line-no-room = Nenhum estado aceita agora
build-choose = Escolha um prédio na lista
build-choose-help = Depois clique nos estados do mapa. Cada clique põe uma obra na fila, e o botão direito tira.
build-help = Clique no estado para pôr { $n ->
    [1] 1 obra
   *[other] { $n } obras
}; o botão direito tira.
build-lot-tip = Obras por clique: { $n }
build-urgent = Urgente
build-urgent-tip = As próximas obras entram na frente das outras obras públicas
build-undo = Desfazer
build-undo-tip = Tira da fila o último pedido, enquanto nada foi pago por ele
build-research = Ver pesquisa
build-table-state = Uso no estado
build-table-today = Hoje
build-table-queue = Com a fila
build-table-order = Com o pedido
build-table-tip = Sobra (+) ou falta (−) do bem a preço-base: hoje, com as obras da fila prontas e com este pedido também pronto. Linha com nome de estado: o bem é usado só ali, e a conta é daquele estado. As outras são do país inteiro.
build-table-makes = Produz · US$ por ano
build-table-takes = Consome · US$ por ano
build-table-lacking = { $good } · { N($n, "estado em falta", "estados em falta") }
build-makes = Cada obra produz { $good }: +{ $sum } por ano
build-makes-local = Cada obra produz { $good }, usado só no estado onde está: +{ $sum } por ano
build-makes-nothing = Não produz bem à venda: é serviço público
build-lack = Falta { $good }: { $sum } por ano, { $share } do que se pede
build-lack-queue = Com a fila pronta, faltará { $good }: { $sum } por ano, { $share } do que se pede
build-lack-works = Além da fila, { $n ->
    [1] falta 1 obra
   *[other] faltam { $n } obras
} deste prédio para cobrir
build-lack-covered = A fila já cobre o que falta
build-lack-serves = Aqui serve: { $buildings }. Clique no estado para escolher.
build-lack-nothing = Nenhum prédio que faz este bem cabe neste estado agora
build-mark-works = { $n ->
    [1] falta 1
   *[other] faltam { $n }
}
build-rival-title = Uma obra em { $state }
build-rival-cost = Custo
build-rival-makes = Produz por ano
build-rival-takes = Insumos por ano
build-rival-ready = Pronta em
build-rival-refused = { $building } · não cabe
build-rival-tip = Prédios que fazem o mesmo bem, com a produtividade deste estado e a preço-base, em US$. A data conta a fila de hoje, com a obra no fim dela.
build-no-supply = sem oferta
build-lot-line = { $state }: { N($n, "obra", "obras") } por { $cost }
build-lot-ready = Pronta em { $from }
build-lot-ready-many = Prontas de { $from } a { $to }
build-lot-far = Prontas em mais de 10 anos
build-lot-private = { N($n, "obra privada recebe", "obras privadas recebem") } antes
build-lot-lifts = Já há obra igual com { $share } feito: ela sobe para a frente, e as novas vêm atrás
build-lot-occupied = Estado ocupado: a obra espera a volta do território e não pode ser urgente
build-lot-fits = Transporte e eletricidade ainda atendem { N($n, "nível", "níveis") }
build-lot-fits-none = Transporte ou eletricidade já não atendem mais nenhum
build-lot-local-loss = O saldo do país não desconta o que se perde por falta de transporte ou eletricidade neste estado
build-warn-missing = Com este pedido, falta { $good }
build-warn-missing-queue = Com a fila, já falta { $good }
build-warn-missing-today = Hoje já falta { $good }
build-warn-glut = A fila já cobre { $good }: este pedido passa do que falta
build-mend-one = Falta { $good }: { $state }
build-mend-one-queue = Com a fila, faltará { $good }: { $state }
build-mend-many = Falta { $good } em { N($n, "estado", "estados") }
build-mend-many-queue = Com a fila, faltará { $good } em { N($n, "estado", "estados") }
build-mend-choose = Escolher { $building }
build-mend-makers = Ver quem faz
build-mend-back = Voltar a { $building }
build-held-workers = As fábricas de { $good } que existem têm { $share } parado por falta de trabalhadores
build-held-input = As fábricas de { $good } que existem têm { $share } parado por falta de { $input }
build-held-buyers = As fábricas de { $good } que existem não vendem tudo o que fazem
build-place-count = { $has ->
    [0] nenhum pronto
    [1] 1 pronto
   *[other] { $has } prontos
} · { $queued } na fila
build-place-click = Clique: { $n ->
    [1] +1 obra
   *[other] +{ $n } obras
}
build-place-top = Na frente das outras obras públicas
build-place-fewer = Cabem só { $n }
build-refusal-occupied = Ocupado pelo inimigo
build-refusal-foreign = Terra de outro país
build-refusal-held = Em terra ocupada só cabem ferrovia e estrada
build-refusal-coast = Sem litoral
build-refusal-none = Não tem o recurso ou a terra que este prédio usa
build-refusal-full = Todo o recurso ou a terra já está em uso ({ $n })
build-refusal-unknown = Falta pesquisar como fazer
build-refusal-private = Quem constrói este prédio é o setor privado
build-queue-title = Fila pública
build-queue-shown = { $n } de { $total }
build-queue-empty = A fila está vazia. Escolha um prédio e clique em um estado.
build-queue-none-found = Nenhuma obra com essa procura.
build-queue-state-all = Todos os estados
build-queue-by-place = Prioridade
build-queue-by-state = Estado
build-queue-by-name = Prédio
build-queue-by-end = Fim
build-queue-by-tip = Ordem em que a lista aparece; a prioridade não muda
build-queue-grip = Arraste para mudar a prioridade
build-queue-count = { $state } · ×{ $n }
build-queue-states = { N($n, "estado", "estados") }
build-queue-inside = Para retirar, abra um estado
build-queue-done = { $state } · ×{ $n } · { $share } feito
build-queue-stopped = { $state } · ×{ $n } · parada: estado ocupado
build-queue-one = Só 1
build-queue-all = As { $n }
build-queue-top = Para o topo
build-queue-up = Subir
build-queue-down = Descer
build-queue-drop = Retirar
build-queue-drop-sure = Retirar mesmo
build-queue-drop-paid = Já foram pagos { $share } desta obra. O que foi pago se perde.
build-queue-move = Mover para
build-queue-move-go = Mover
build-queue-total = { N($n, "obra", "obras") }
build-queue-cost = faltam { $cost }
build-queue-arrival = Voltar à ordem de chegada
build-queue-pace = Na última semana a fila recebeu { $share } do que pediu
build-legend-open = Aceita
build-legend-queued = Com obra na fila
build-legend-closed = Não aceita
build-legend-short = Falta transporte ou eletricidade
