## Nome e números

game-title = Entre Fronteiras
game-subtitle = Simulador político e econômico, 1925–2025
game-version = Versão { $version } · fase de fundação

number-thousands = { $value } mil
number-millions = { $count ->
    [one] { $value } milhão
   *[other] { $value } milhões
}
number-billions = { $count ->
    [one] { $value } bilhão
   *[other] { $value } bilhões
}
number-millions-of = { $count ->
    [one] { $value } milhão de
   *[other] { $value } milhões de
}
number-billions-of = { $count ->
    [one] { $value } bilhão de
   *[other] { $value } bilhões de
}
money-intl-dollars = US$ { $value }
date-long = { $day ->
    [1] 1º
   *[other] { $day }
} de { $month } de { $year }
month-1 = janeiro
month-2 = fevereiro
month-3 = março
month-4 = abril
month-5 = maio
month-6 = junho
month-7 = julho
month-8 = agosto
month-9 = setembro
month-10 = outubro
month-11 = novembro
month-12 = dezembro

## Menu principal

menu-continue = Continuar
menu-continue-detail = { $save } · { $date }
menu-continue-empty = Nenhuma campanha salva
menu-play = Iniciar jogo
menu-settings = Configurações
menu-quit = Sair
menu-home = Menu inicial

## Configurações

settings-title = Configurações
settings-language = Idioma
settings-language-hint = Muda todos os textos na hora, inclusive nomes de países.
settings-ui-scale = Tamanho da interface
settings-ui-scale-value = { $percent } %
settings-map-labels = Nomes de países no mapa
settings-autosave = Salvamento automático
settings-autosave-off = Desligado
settings-autosave-monthly = Mensal
settings-autosave-yearly = Anual
settings-saves-folder = Pasta das campanhas
settings-done = Concluir

## Campanhas salvas

saves-title = Campanhas
saves-subtitle = Continue uma campanha ou comece outra em 1º de janeiro de 1925.
saves-empty = Nenhuma campanha salva ainda.
saves-empty-hint = Crie a primeira ao lado.
saves-country-pending = País ainda não escolhido
saves-last-played = Jogado em { $when }
saves-load = Carregar
saves-delete = Excluir
saves-delete-confirm = Excluir “{ $name }”? Isso não pode ser desfeito.
saves-delete-yes = Excluir campanha
saves-delete-no = Manter
saves-new-title = Nova campanha
saves-new-name = Nome da campanha
saves-new-name-default = Campanha { $n }
saves-new-start = Início
saves-new-start-value = 1º de janeiro de 1925
saves-new-seed = Semente do mundo
saves-new-seed-hint = Para repetir a história, use a mesma semente e tome as mesmas decisões.
saves-new-create = Criar e escolher país
saves-new-name-taken = Já existe uma campanha com esse nome.
saves-new-name-empty = Dê um nome à campanha.
saves-new-rule-on = As entradas históricas, a pressão da história, o casus belli, as agendas e os personagens entram juntos. O século tende a seguir a história e desvia com o que muda na partida.
saves-new-rule-off = A história segue as causas simuladas, sem promessa de resultado histórico.
saves-new-rule-choice-on = Pressão histórica
saves-new-rule-choice-off = Sem pressão histórica
saves-new-rule-fixed = Vale para a campanha inteira e não muda depois.
saves-rule-files = regra dos arquivos do jogo
saves-new-rules-shared = As demais regras vêm dos arquivos do jogo e valem para todas as campanhas.
saves-new-rules-advanced = { $n ->
    [1] Avançado: 1 regra ligada
   *[other] Avançado: { $n } regras ligadas
}
saves-error-io = Não foi possível gravar a campanha: { $error }

## Escolha do país

pick-title = Escolha seu país
pick-hint = Clique num país no mapa. Arraste para mover, use a roda do mouse para aproximar.
pick-back = Voltar às campanhas
pick-start = Começar campanha
pick-none = Nenhum país selecionado
pick-switch-title = Jogar com outro país
pick-switch-hint = Clique em qualquer país que exista nesta campanha. A campanha continua de onde parou, com o país escolhido.
pick-switch = Jogar com este país
game-country-gone = O seu país deixou de existir. Escolha outro para continuar a campanha.

## Painel do país

country-status-sovereign = País soberano
country-status-subject = { $kind } { DE($overlord) }
subject-kind-Dominion = Domínio
subject-kind-Mandate = Mandato
subject-kind-Protectorate = Protetorado
subject-kind-Satellite = Satélite
subject-kind-CrownColony = Colônia da Coroa
stat-capital = Capital
stat-government = Governo
stat-population = População
stat-gdp = PIB
stat-gdp-per-capita = PIB per capita
stat-gdp-unit = Dólares internacionais de 2011
stat-gdp-unit-live = US$ a preços-base da simulação
stat-area = Área
stat-area-value = { $value } km²
stat-states = Estados
stat-subjects = Súditos
borders-subject-detail = Como súdito, cede { $gives } e recebe { $receives }. Sai negociando ou por denúncia, quando a pressão de saída passa o controle do suserano.
decisions-title = Decisões
decisions-hint = Raras e difíceis de desfazer: cada uma pede confirmação.
liberate-title = Libertar território
liberate-intro = Um pedaço do seu país vira país próprio, independente ou súdito seu. A decisão vale para sempre: só um tratado ou uma guerra devolvem o território.
liberate-none = Não há território que o seu país possa libertar sem ficar sem nenhum estado.
liberate-choose = O quê
liberate-choose-hint = Um país do catálogo cujo território é seu, ou um estado só.
liberate-option-detail = { $states ->
        [1] 1 estado
       *[other] { $states } estados
    } · pessoas: { $people }
liberate-how = Como
liberate-independent = Independente
liberate-subject = Súdito seu
liberate-review = Revisar a decisão
liberate-pick-first = Escolha à esquerda o que libertar para ver o que sai do seu país.
# Um país que a história não fez, com o nome do seu estado mais populoso.
liberate-born = País que nasce
newborn-republic = República { DE($name) }
newborn-republic-article = a
newborn-unnamed = País novo
liberate-leaves = O que sai do seu país
liberate-people = Pessoas
liberate-plants = Níveis de fábricas e fazendas
liberate-fund = Parte do fundo de investimento
liberate-debt = Dívida pública que vai junto
liberate-debt-stays = nenhuma: a dívida fica com o seu Tesouro
liberate-debt-metropole = Vai a parte da dívida que corresponde à renda dos estados da metrópole; estado colonial sai sem dívida.
liberate-debt-by-income = Vai a parte da dívida que corresponde à renda de todos os estados que saem, colônias inclusive.
liberate-states = Estados: { $names }.
liberate-confirm = Libertar { $name } como país independente?
liberate-confirm-subject = Libertar { $name } como súdito seu?
liberate-final = O país novo nasce reconhecido por quem assina a criação dele: o seu país.
liberate-yes = Confirmar a libertação
liberate-no = Voltar
stat-rank-population = { $rank }º do mundo em população
stat-rank-gdp = { $rank }ª economia do mundo
stat-difficulty = Dificuldade
difficulty-great = Grande potência
difficulty-major = Potência regional
difficulty-minor = País pequeno
difficulty-subject = Súdito

## Mapa

map-sea = Mar
map-unowned = Sem dono
map-tooltip-province = { $province }, { $country }

## Campanha

game-paused = Pausado
game-speed = Velocidade { $speed }
game-menu = Menu
game-menu-save = Salvar
game-menu-saved = Campanha salva
game-menu-resume = Voltar ao jogo
game-menu-exit = Sair para o menu principal
game-unsaved-title = A campanha não foi salva
game-unsaved-text = { $error }. Quem sair agora volta ao último salvamento que deu certo.
game-unsaved-late = A gravação ainda não terminou
game-unsaved-again = Tentar de novo
game-unsaved-go = Sair sem salvar
game-unsaved-stay = Ficar no jogo

## Barra superior

number-short-thousands = { $value } mil
number-short-millions = { $value } mi
number-short-billions = { $value } bi
bar-gdp = PIB
bar-population = População
bar-quality = Qualidade de vida
bar-literacy = Alfabetização
bar-life = Expectativa de vida
bar-urban = Urbanização
bar-unknown = —
bar-years = { $value } anos
bar-percent = { $value } %
bar-of-hundred = { $value } de 100
bar-rank = { $rank }º do mundo
bar-gdp-tip = Valor de tudo o que o país produz num ano.
bar-gdp-per-capita = Por habitante: { $value }
bar-population-tip = Pessoas vivendo na metrópole. As colônias contam à parte.
bar-density = Densidade: { $value } hab./km²
bar-quality-tip = Média geométrica de renda, saúde e educação, de 0 a 100. Uma dimensão fraca puxa o índice todo para baixo.
bar-quality-income = Renda
bar-quality-health = Saúde
bar-quality-education = Educação
bar-quality-missing = Faltam dados para calcular o índice deste país.
bar-literacy-tip = Adultos (15 anos ou mais) que sabem ler e escrever.
bar-life-tip = Anos que um recém-nascido viveria com a mortalidade de hoje.
bar-urban-tip = Parcela da população que vive em áreas urbanas.
bar-country-tip = Seu país. Clique para ver o resumo.
bar-speed-down = Mais devagar
bar-speed-up = Mais rápido
bar-pause = Pausar
bar-play = Continuar
bar-date-tip = Velocidade { $speed } de 5. Clique para pausar ou continuar.
bar-menu = Menu
source-economy = Fontes: Maddison Project 2023 e Our World in Data; estimativas próprias onde faltam dados.
source-social = Fontes: Our World in Data e HYDE; estimativas próprias onde faltam dados.

## Painel do canto

hud-per-capita = PIB per capita
hud-per-capita-tip = PIB dividido pela população.
hud-density = Densidade
hud-density-value = { $value }/km²
hud-density-tip = Pessoas por km² de território.
hud-area = Área
hud-area-tip = Território da metrópole. As colônias contam à parte.
hud-states = Estados
hud-states-tip = Estados da metrópole, a unidade da simulação. As colônias contam à parte.
hud-subjects = Súditos
hud-subjects-tip = Países sob a suserania deste: domínios, mandatos, protetorados e satélites.
hud-subjects-none = Nenhum súdito.
hud-gdp-share = Fatia do PIB mundial
hud-gdp-share-tip = Parte de tudo o que o mundo produz que sai deste país.
hud-pop-share = Fatia da população mundial
hud-pop-share-tip = Parte da humanidade que vive neste país.
hud-rank-quality = Posição em qualidade de vida
hud-rank-population = Posição em população
hud-rank-value = { $rank }º
hud-due-to = Isso se deve a:
hud-world-total = Total do mundo: { $value }
hud-medal-tip = { $rank }ª economia do mundo
hud-metropole = Metrópole
hud-colonies = Colônias
hud-total = Total
hud-includes-colonies = Inclui as colônias.
country-colonies = Colônias
country-colonies-value = { $population } · { N($states, "estado", "estados") }
settings-map-relief = Relevo do terreno no mapa
settings-map-ground = Terreno e lavouras no mapa visto de perto
settings-map-vector = Divisas lisas no mapa visto de perto
settings-map-vector-hint = Desligadas, o mapa pesa menos em computador sem placa de vídeo, mas aproxima menos e, de perto, fica sem rios, cidades e monumentos.
settings-map-quality = Qualidade do mapa
settings-map-quality-low = Baixa
settings-map-quality-medium = Média
settings-map-quality-high = Alta
settings-map-quality-hint = Baixa é a mais leve e aproxima menos. Média acrescenta relevo com volume, água rasa e ondas. Alta acrescenta também sulcos, areia e árvores menores de perto.
settings-map-water = Água animada no mapa visto de perto
settings-map-table = Mesa em volta do mapa ao afastar
settings-map-tilt = Inclinar o mapa ao aproximar
settings-sound = Som
settings-volume-master = Volume geral
settings-volume-effects = Efeitos
settings-volume-music = Música
settings-volume-tip = De 0 a 100 %. Efeitos e música tocam dentro do volume geral.
settings-muted = Mudo
settings-sound-none = Esta versão do jogo foi feita sem saída de som.
settings-sound-no-music = Ainda não há música no jogo.
saves-error-load = Não foi possível abrir a campanha: { $error }
hud-engine = Dia { $tick } da simulação · estado { $hash }

## Números da simulação

unit-scenario = Em dólares internacionais de 2011 (Maddison Project), os do cenário de 1925.
unit-live = Em dólares a preços-base da simulação: preços fixos do catálogo, sem inflação. Não se somam nem se comparam direto com os dólares de 2011 do cenário.
source-live = Fonte: a simulação, lida a cada mês.
source-live-gdp-year = PIB de { $year } · último ano completo
source-live-gdp-calibration = PIB calibrado em 1925 até completar o primeiro ano.
hud-gdp-split = Metrópole e colônias negociam no mesmo mercado: o PIB dele se divide entre as duas pela renda das pessoas, e no primeiro ano como no cenário.
hud-life-scenario = Valor de 1925. A simulação ainda não calcula a expectativa de vida.
hud-life-inherited = País nascido no jogo: a dos países que tinham seus estados em 1925, ponderada pela população de cada estado.
hud-quality-life-scenario = Saúde usa a expectativa de vida de 1925, ainda não simulada.

## Modos de mapa

lens-title = Modo do mapa
lens-political = Político
lens-resources = Recursos
lens-climate = Clima
lens-farms = Agro
lens-no-data = Os dados de recursos e de terra ainda não foram carregados.
legend-deposit = Tamanho da jazida
legend-small = Pequena
legend-large = Classe mundial
legend-suitability = Aptidão
legend-low = Baixa
legend-high = Alta
tip-deposit = { $resource }: jazida de tamanho { $size } de 5
tip-climate = Clima { $climate } em { $share } do território
tip-farm = { $farm }: aptidão { $value }
lens-infrastructure = Infra
legend-local = Demanda atendida no estado
legend-unmet = Falta
legend-met = Atendida
tip-local = { $good }: { $share } da demanda atendida
lens-systems = Sistemas elétricos
legend-systems = Sistema seu
legend-systems-tip = Cada cor é um sistema do seu país: os estados que linhas em serviço ligam entre si. São cinco cores; com mais sistemas, elas se repetem entre os mais distantes.
legend-systems-count = { $systems ->
    [0] Nenhum sistema ainda
    [one] { $systems } sistema no mundo
   *[other] { $systems } sistemas no mundo
}
legend-systems-home = { $systems ->
    [0] Nenhum sistema
    [one] { $systems } sistema
   *[other] { $systems } sistemas
}
legend-systems-linked = { $linked }/{ $states } ligados
legend-systems-full = { $lines ->
    [0] Nenhuma linha no limite
    [one] { $lines } no limite
   *[other] { $lines } no limite
}
legend-systems-works = { $lines } em obra
legend-systems-lacking = { $states } com falta
legend-systems-alone = Estado seu, sem linha
legend-systems-foreign = Outro país
legend-systems-short = Falta energia
legend-systems-short-tip = O sistema, ou o estado sem linha, teve menos de { $share } da demanda atendida na semana passada.
legend-node-joined = Estado ligado
legend-node-alone = Estado sem linha
legend-line-working = Em serviço
legend-line-working-tip = Leva energia de um estado ao outro, com folga.
legend-line-full = No limite
legend-line-full-tip = No país: levou { $share } ou mais do que pode na semana passada.
legend-line-cut = Cortada
legend-line-cut-tip = No país: uma frente de guerra ou uma fronteira separa as pontas, e não passa energia.
legend-line-going-up = Em obra
legend-line-going-up-tip = Pedida ou em construção: ainda não leva energia.
tip-systems = Sistema de { $name }, { $states } estados
tip-systems-short = Falta energia: menos de { $share } da demanda atendida
tip-systems-alone = Sem ligação em serviço
tip-systems-use = O sistema pede { $demand } GWh por semana · recebeu { $got } ({ $met })
tip-systems-waiting = As fábricas esperam mais { $waiting } GWh por semana para trocar de método
tip-node-start = Clique: iniciar linha aqui
tip-node-end = Clique: ver a prévia da linha
map-line-preview = Prévia
map-short-system =
    Sistema: { $met } atendidos
    faltam { $lack } GWh
map-short-state =
    { $met } atendidos
    faltam { $lack } GWh
legend-trade-zone = Zona comercial, no mapa de perto: quanto mais forte o brilho, mais ela compra e vende.
tip-trade-zone = Zona comercial: { $city } · { $share } do comércio do mundo · { $states ->
    [one] { $states } estado
   *[other] { $states } estados
}
tip-trade-zone-sells = Vende para fora: { $goods }
tip-trade-zone-buys = Compra de fora: { $goods }
tip-landmark-year = Obra concluída em { $year }
tip-landmark-ad = Obra concluída em { $year } d.C.
tip-landmark-bc = Obra concluída por volta de { $year } a.C.

## Pesquisa
bar-research = Pesquisa
research-title = Pesquisa
research-close = Fechar
research-points = { $points } pontos por mês
research-goal = Meta
research-set-goal = Marcar meta
research-swap-goal = Trocar meta
research-unset-goal = Tirar meta
research-queued = Na fila
research-after-block = Depois do bloqueio
research-stops-here = A fila para aqui
research-now = Agora
research-no-goal = Sem meta: a pesquisa segue para a ciência aberta mais barata hoje. Clique numa tecnologia para marcá-la.
research-goal-reached = Meta alcançada: { $goal }. A pesquisa segue para a ciência aberta mais barata hoje.
research-queue-goal = Meta: { $goal }
research-queue-stopped = parada
research-queue-count = { $n ->
    [1] 1 pesquisa
   *[other] { $n } pesquisas
}
research-queue-until = bloqueio ≈ { $year }
research-queue-all = Ver a fila inteira
research-span-months = ≈ { $m ->
    [1] 1 mês
   *[other] { $m } meses
}
research-span-years = ≈ { $y ->
    [1] 1 ano
   *[other] { $y } anos
}
research-span = ≈ { $y ->
    [1] 1 ano
   *[other] { $y } anos
} e { $m ->
    [1] 1 mês
   *[other] { $m } meses
}
research-span-century = mais de 100 anos
research-queue-rule = A pesquisa segue a ordem dos números. O que se copia de fora pode encurtar o prazo.
research-queue-rule-stopped = No bloqueio, ela segue para a ciência aberta mais barata.
research-queue-step = { $n } · { $name } · { $points } pontos · { $span }
research-queue-sum = Soma: { $points } pontos · { $span }
research-queue-pace = { $science } de { $points } pontos por mês vão para ciência nova.
research-queue-early = Os pontos já incluem o que custa a mais pesquisar cedo. Esse acréscimo cai a cada ano e acaba três anos antes do protótipo: { $list }.
research-queue-early-one = { $name } em { $year }
research-queue-by = até ≈ { $year }
research-queue-year = ≈ { $year }
research-points-to-science = { $points } pontos até a ciência
research-points-until-block = { $points } pontos até o bloqueio
research-before = antes: { $goal }
research-undo-tip = Volta para { $goal }. Vale até a virada do mês.
research-undo = desfazer
research-needs-programme = Falta programa nuclear
research-needs-programme-short = Falta programa
research-programme-off = Programa nuclear desligado nesta campanha
research-programme-off-short = Programa desligado
research-queue-blocked = Só um programa nuclear abre: { $list }. O clique leva a ele, em Governo → Defesa.
research-queue-blocked-off = Nesta campanha não há programa nuclear, e só ele abre: { $list }.
research-locked = Requer outras tecnologias
# O cartão da árvore: a etapa alcançada e a que está em curso; "-short" onde falta largura.
tech-card-unknown = Desconhecida, rumo à Ciência
tech-card-unknown-short = Rumo à Ciência
tech-card-science = Ciência, rumo ao Protótipo
tech-card-science-short = Já em Ciência
tech-card-practice-science = Ciência, rumo à Inovação
tech-card-practice-science-short = Já em Ciência
tech-card-prototype = Protótipo, rumo à Industrial
tech-card-prototype-short = Já em Protótipo
tech-card-industrial = Industrial, rumo à Difundida
tech-card-industrial-short = Já em Industrial
tech-card-innovation = Inovação, rumo à Difundida
tech-card-innovation-short = Já em Inovação
tech-card-diffused = Difundida
tech-card-diffused-short = Difundida
tech-card-year = hist. { $year }
research-locked-short = Bloqueada
research-requires = Requer: { $list }
research-unlocks = Libera: { $list }
research-unlocks-mines = { $method } em { $n } minas
research-unlocks-many = { $method } em { $n } prédios
research-history = Na história: protótipo em { $demonstrated } (o ano do cartão), indústria em { $industrialized }
research-history-practice = Na história: aplicada em larga escala a partir de { $industrialized }
research-first-innovation = Aplicada pela primeira vez neste jogo em { $year }
research-first-industrial = Feita em escala pela primeira vez neste jogo em { $year }
research-state-buyer = O Estado pode ser o primeiro comprador
research-level = Nível { $n } · base ≈ { $cost } pontos
research-level-short = Nível { $n }
research-cost = Nível { $n } · custo-base de { $cost } pontos até a ciência
research-cost-today = Nível { $n } · hoje custa { $cost } pontos até a ciência
research-cost-turn = Na vez dela ({ $years }): { $points } pontos · { $span }
research-as-goal = Como meta: { $takes }
research-cost-early = Custa mais antes de { $year }, { $ahead } anos antes do protótipo ({ $prototype }); sem o acréscimo, { $cost } pontos
research-zoom-in = Aproximar
research-zoom-out = Afastar
research-fit = Ajustar
research-fit-hint = Mostrar a árvore inteira
research-all-fields = Todas as áreas
research-fields-tip = Acender uma área na árvore

# A encomenda do Estado (tech_orders), ao lado da árvore.
order-title = Encomenda do Estado
order-why = O Estado paga um laboratório para levar uma tecnologia já compreendida ao protótipo e à indústria. O país faz uma encomenda por vez.
order-close = Fechar a ficha
order-stage = Etapa hoje
order-share = Verba por ano (% do PIB)
order-share-tip =
    Parte do PIB que o Estado paga por ano.
    Sai das outras compras do Estado, inclusive as das forças. O que o mercado não entrega não se paga.
order-yearly = Até { $money } por ano, das outras compras do Estado
order-yearly-mean = Cerca de { $mean } por ano (teto de { $money }), das outras compras do Estado
order-priority = Prioridade nacional
order-priority-tip = A encomenda prende pesquisadores do país: até { $low } dos pontos de pesquisa, ou até { $high } com prioridade. As outras pesquisas andam mais devagar.
order-without = Sem encomenda
order-if-cancelled = Se cancelar hoje
order-with = Com encomenda
order-prototype = Protótipo
order-industry = Indústria
order-sooner = Indústria antes do previsto sem ela
order-total = Gasto total
order-nothing = Nada
order-never = Sem data
order-forecast-tip =
    Previsão com o PIB, a pesquisa e as compras de hoje. Muda todo mês.
    Sem data: não chega lá nos próximos 75 anos.
order-held = Pesquisa presa
order-held-value = até { $share } dos pontos
order-limit-money = O que segura é o dinheiro: mais verba traz a data para mais perto.
order-limit-money-most = O que segura é o dinheiro, e a verba já está no máximo.
order-limit-people = O que segura é a falta de pesquisadores: mais verba não adianta. A prioridade nacional prende mais gente.
order-limit-people-most = O que segura é a falta de pesquisadores: nem verba nem prioridade adiantam. Mais laboratórios e universidades formam mais gente.
order-to-universities = Construir universidades
order-limit-time = O que segura é só o tempo do trabalho: mais verba não adianta.
order-no-use = A encomenda não adianta a data: o país chega lá sozinho no mesmo prazo.
order-over-purchases = A verba passa de tudo o que o Estado compra por ano ({ $money }). Ver o Orçamento
order-no-room = O programa nuclear já usa toda a verba que o Estado pode pôr em tecnologia.
order-to-programme = Abrir o programa nuclear
order-replaces = Toma o lugar da encomenda em curso ({ $tech }): o avanço dela fica, e os { $spent } já gastos não voltam.
order-sign = Contratar
order-change = Mudar a encomenda
order-cancel = Cancelar a encomenda
order-cancel-keeps = Cancelar guarda o avanço; o dinheiro gasto não volta.
order-toward = Rumo a: { $stage }
order-since = Desde
order-spent = Gasto até hoje
order-needs-science =
    { $n ->
        [one] O Estado só encomenda o que a ciência já explica. Falta a ciência { $tech }.
       *[other] O Estado só encomenda o que a ciência já explica. Faltam { $n } ciências, a começar por { $tech }.
    }
order-set-goal = Pesquisar { $tech }
order-goal-set = Já é a meta da pesquisa.
order-needs-programme = O Estado só encomenda o que a ciência já explica, e parte dessa ciência só o programa nuclear alcança.
order-bomb = Armas nucleares não se encomendam: quem as faz é o programa nuclear.
order-in-programme = O programa nuclear em curso já trabalha nesta tecnologia.
order-done = O país já produz em escala: não há o que encomendar.
order-done-practice = O país inteiro já aplica: não há o que o Estado possa acrescentar.
order-school = Esta prática avança com a matrícula nas escolas, e não com encomenda.
order-to-schools = Construir escolas
order-programme-title = Programa público
order-programme-why = O Tesouro paga para o serviço que aplica esta prática chegar a mais gente. O país mantém um programa por vez.
order-programme-priority-tip = O serviço chega a mais { $low } da população, ou a mais { $high } com prioridade, que custa o triplo.
order-programme-cost = Custo por ano
order-programme-yearly = { $money } · { $share } do PIB
order-programme-reach = Alcance a mais
order-programme-pace = No ritmo deste mês, { $stage }: { $when }.
order-programme-pace-alone = Sem o programa, { $stage }: { $when }.
order-programme-sign = Abrir o programa
order-programme-end = Encerrar o programa
order-programme-keeps = Encerrar guarda o avanço; o dinheiro gasto não volta.
order-hint = Clique para o Estado encomendá-la
order-hint-programme = Clique para abrir um programa público
order-hint-later = O Estado poderá encomendá-la quando a ciência estiver pronta
outliner-order = Encomenda: { $tech }
outliner-order-tip =
    O Estado encomendou { $tech }. Gasto até hoje: { $spent }.
    Clique para mudar a verba ou cancelar.
outliner-programme-tip =
    Programa público: { $tech }. Gasto até hoje: { $spent }.
    Clique para mudar ou encerrar.

## Janela do governo
bar-economy = Economia
gov-tab-budget = Orçamento
gov-tab-money = Moeda
gov-tab-laws = Leis
gov-tab-governing = Governo

# Dica de cada pasta: o que há nela.
gov-folder-budget = Impostos, gastos e saldo.
gov-folder-works = O que o Estado constrói e em que ordem.
gov-folder-money = Banco central, preços, câmbio, ouro e confiança.
gov-folder-ledger = Quanto o Estado deve, quanto custa e quanto ainda pode emitir.
gov-folder-trade = Tarifas por bem e por parceiro.
gov-folder-laws = Leis em vigor e propostas.
gov-folder-governing = Legitimidade, grupos de interesse e movimentos.
gov-folder-forces = Tropas, encomendas e serviço militar.
folder-agendas = O que espera decisão, tratados e monumentos.
folder-economy = Prédios, métodos, estados e bens.
folder-research-tip = A árvore de tecnologias e a meta.
folder-population = Quem vive no país, e como.
gov-close = Fechar
gov-coming = Ainda não feito.

## Governo (aba do governo)
# Pasta Governo: quem governa, a legitimidade, os grupos de interesse e os movimentos.
governing-in-laws = Leis › { $name }
governing-regime = Regime
governing-in-agendas = Agendas › Monumentos
governing-monuments = Monumentos
governing-of-adults = { $value } dos adultos
governing-vote-tip = Quem vota. Quanto mais gente vota, mais o número de pessoas pesa na força de um grupo; o resto vem da renda.
governing-points = { $value } p.p.
governing-measured = medida em { $date }
governing-legitimacy-tip = Consentimento às leis em vigor. Mede-se uma vez por ano, em 1º de janeiro.
governing-unrest-tip = Neste país, o movimento por outra forma de governo cresce com legitimidade de até { $at } e desemprego de { $idle } ou mais entre quem ele atrai.
governing-civil-war = Guerra civil · legitimidade ≤ { $at } · { $stands }
    e apoio à troca de regime ≥ { $mark } · hoje { $now }
governing-civil-war-above = { $gap } p.p. acima
governing-civil-war-reached = no limite ou abaixo
governing-civil-war-support = Guerra civil · apoio ≥ { $at }
    { $gap } p.p. abaixo do limite
governing-civil-war-support-now = Guerra civil · apoio ≥ { $at }
    No limite ou acima dele
governing-civil-war-tip = Guerra civil: começa quando legitimidade é de até { $at }, o apoio a { $movement } é de { $mark } ou mais (hoje { $now }), o país não está em guerra e a forma de governo ainda não é { $regime }.
governing-part-base = Base
governing-parts-tip = As parcelas somam a partir de 100 %.
governing-part-movements-tip = A soma dos movimentos da lista. Cada 1 % da população na rua tira 3 p.p.
governing-part-head-tip = Um chefe de governo com nome no jogo, no cargo no dia da medida, soma 5 p.p.
governing-part-monuments-tip = Um monumento concluído soma e se apaga com os anos.
governing-part-sales = Venda do que é do Estado
governing-part-sales-tip = O que os grupos acharam dos níveis do Estado vendidos no ano passado, pelo peso de cada um.
governing-part-strike = Resposta à última greve
governing-part-strike-tip = Ceder a uma greve ou reprimi-la custa legitimidade, que volta com as semanas.
governing-part-ceiling = Teto de 100 %
governing-part-floor = Piso de 0 %
governing-part-since = Mudou desde a medida
governing-part-since-tip = Os movimentos são contados com a população e as leis de hoje; a legitimidade é a do dia da medida. A diferença entra na próxima, em 1º de janeiro.
governing-no-head-tip = O jogo ainda não tem o nome de quem governa este país nesta data.
governing-unmeasured = Medidos a partir de 1º de janeiro.
governing-force-on = Força política em { $date }
governing-force-tip = Parcela da força política do país: vem de quanta gente o grupo representa e da renda dela, mais do número de pessoas onde mais gente vota. As barras vão de 0 a { $full }.
governing-inside = No governo
governing-outside = Fora do governo
governing-no-effect = Não entra na legitimidade.
governing-no-group = Nenhum grupo.
governing-others = outros { $n } · { $value }
governing-movements = Movimentos
governing-measured-on = Medidos em { $date }
governing-taken = Tiram da legitimidade
governing-counts-on = { $value } em { $date }
governing-no-movement = Nenhum movimento com apoio.
governing-quiet = outros { $n }, sem gente na rua
governing-wants-independence = Um Estado próprio
governing-wants-revision = As terras perdidas de volta
governing-wants-peace = O fim da guerra
governing-since-label = No cargo desde
governing-historical = histórico
governing-adds = Soma à legitimidade
governing-worth = Após o teto
governing-worth-tip = Quanto a legitimidade cairia sem o chefe de governo: a soma passa de 100 %, e o que passa não conta.
governing-adds-from = Soma à legitimidade a partir de { $date }.
governing-leader = Líder
governing-of-people = Da população, representa
governing-of-income = Da renda, representa
governing-weight-tip = A força do grupo é uma média das duas parcelas: quanto mais gente vota, mais pesa a da população.
governing-formed = Composição desde { $date }
governing-formed-tip = A data em que os grupos no governo passaram a ser estes; no começo da campanha, a data de início.
governing-balance = Saldo das leis desde { $date }
governing-laws-points = { $value } pontos
governing-balance-tip = Se as leis mudadas desde que o governo tem esta composição agradaram ao grupo, de −100 a +100 pontos.
governing-wants-most = Quer no lugar da lei atual, em pontos
governing-rejects-most = Rejeita no lugar da lei atual, em pontos
governing-in-force-now = Vale hoje: { $name }
governing-wants-tip = Soma do que cada efeito da troca pesa para o grupo. Acima de zero, ele quer a lei; abaixo, rejeita.
governing-support = Apoio entre quem pode aderir
governing-support-tip = Das pessoas que poderiam entrar no movimento, a parcela que o apoia.
governing-mobilizes = Na rua, da população
governing-mobilizes-colonies = Na rua, da população das colônias
governing-mobilized-tip = Parcela da população que o movimento leva à rua: o apoio entre quem pode aderir vezes o tamanho desse público.
governing-costs-nothing = Não leva gente à rua por uma lei que já vale ou que ainda não pode ser dada.
governing-proposed = { $more ->
    [0] Lei proposta: { $law } · entra em vigor em { $date }
   *[other] Leis propostas: { $law } e mais { $more } · entram em vigor em { $date }
}
governing-open-laws = Abrir em Leis

## Leis (aba do governo)
laws-missing = Os dados de leis não foram encontrados.
laws-not-held = Não se aplica: sem colônias
laws-in-force = Em vigor
laws-targeted = Dirigida
laws-source = Fontes legais de 1925
laws-col-scope = Alcance
laws-indifferent = { $n ->
    [one] { $n } grupo indiferente
   *[other] { $n } grupos indiferentes
 }
laws-propose = Propor lei · entra em vigor em { $date }
laws-propose-not-held = Só vale em colônias, e o país não tem nenhuma.
laws-no-way-back = Para voltar à lei em vigor, falta pesquisa: { $tech }, estágio { $stage }.
laws-changes = O que muda
laws-changes-from = Em relação à lei em vigor, { $law }:
laws-changes-part = { $over }: { $part }
laws-changes-cap = Teto, classe { $part }
laws-changes-none = Efeitos inalterados
laws-stances = Grupos de interesse
laws-stances-hint = A barra mede a força do grupo no país e aponta para o lado em que ele fica diante da lei em vigor. A posição, em pontos, soma o que cada efeito da lei pesa para o grupo: o peso que ele dá ao efeito vezes a diferença entre esta lei e nenhuma lei.
laws-stances-hint-change = A barra mede a força do grupo no país e aponta para a lei que ele prefere. A posição, em pontos, soma o que cada efeito da troca pesa para o grupo: o peso que ele dá ao efeito vezes o quanto o efeito muda, contadas todas as leis em vigor.
laws-value-cap = { $value } %
laws-value-no-cap = sem teto
laws-value-share = { $value } %
laws-value-multiplier = ×{ $value }
laws-pending = Proposta
laws-history = Mudanças na campanha
laws-history-line = { $date }: { $from } → { $to } ({ $by })
laws-by-command = por decisão do governo
laws-by-groups = pelos grupos de interesse
laws-by-programme = pelo programa do governo
laws-by-movement = pelo movimento { $movement }
laws-by-led = pelo movimento { $movement }, liderado por { $name }
laws-effects-inert = A lei nova age na economia assim que entra em vigor.
laws-proposed = Proposta · entra em vigor em { $date }
laws-stances-none = Nenhum grupo prefere uma das duas leis.
laws-col-clout = força
laws-sides-lose = Preferem a vigente
laws-sides-even = indiferentes
laws-sides-gain = Preferem a proposta
laws-sides-tip = Parcela da força política do país nos grupos que preferem a lei vigente, nos indiferentes e nos que preferem a proposta. Por enquanto a posição dos grupos não impede a lei nem muda a legitimidade.
laws-changes-all = { $effect }, contadas todas as leis
laws-points-tip = p.p. são pontos percentuais: a diferença entre dois percentuais.
laws-change-points = { $value } ({ $change } p.p.)
laws-change-times = { $value } ({ $change })
laws-change-from = { $value } (hoje { $from })
laws-movement-tip = { $movement } pede: { $law }. Apoio de { $value } entre as pessoas que podem aderir.
laws-holds-in = Vale em: { $where }
laws-in-metropole = metrópole
laws-in-targeted = comunidades que a lei visa
laws-in-colonies = colônias
laws-over-tax-cap = Teto do imposto, por classe
laws-under-lower = baixa
laws-under-middle = média
laws-under-upper = alta
laws-over-enrolment = Metas de matrícula
laws-under-primary = primária
laws-under-secondary = média
laws-under-tertiary = superior
laws-over-state-share = Parcela do Estado
laws-under-investment = investimento
laws-under-research = pesquisa
laws-over-migration = Migração
laws-under-within = dentro do estado
laws-under-between = entre estados
laws-propose-shut = Propor lei
laws-needs = Falta pesquisar: { $tech } →
laws-needs-stage = Estágio que a lei pede: { $stage }.
laws-asked = pedida por movimento · { $value }
laws-own = { $effect }, desta lei
laws-own-tip = O número é o desta lei sozinha; outras leis em vigor mexem no mesmo efeito.
laws-unread = { $effect } *
laws-unread-tip = * Pesa nos grupos e movimentos; ainda sem efeito na economia.
laws-stance-against = contra
laws-stance-for = a favor
laws-stance-line = Posição: { $value }
laws-stances-none-in-force = Nenhum grupo tem posição sobre esta lei.
laws-tax-rates = Alíquotas: Orçamento →
laws-over-state-firms = Estatais
laws-under-ownership = propriedade
laws-under-profit = lucro ao tesouro
laws-short-foreign = Capital estrangeiro
laws-short-research = Prioridade à pesquisa
laws-short-hospitals = Estado nos hospitais
laws-short-schools = Estado no ensino
laws-short-church = Igreja
laws-short-rent = Renda da terra
laws-short-frontier = Acesso à fronteira
laws-short-bargaining = Negociação sindical
laws-army-size = Exército de terra em paz
laws-army-target = Meta da lei
laws-army-later = Em { $januaries } janeiros
laws-army-note = Conta com os homens em idade militar e os meses de serviço de hoje.
laws-army-budget = O orçamento de hoje paga { $men } homens; acima disso, o exército não cresce.

cmd-system-pick-find = Procurar país pelo nome
    .short = Procurar país
pick-find = Procurar país

## Escolher um país pelo nome (teclado)
find-country = Escolher país pelo nome…
find-country-cancel = Cancelar
find-country-change = trocar
cmd-window-scroll-down = Rolar a janela para baixo
    .short = Rolar ↓
cmd-window-scroll-up = Rolar a janela para cima
    .short = Rolar ↑

country-of = { DE($name) }

# Os objetos na mesa em volta do mapa.
desk-telegram = Telegrama
desk-folder-1 = Dívida
desk-folder-2 = Guerra
desk-folder-3 = Tratados
# O que o clique em cada objeto abre ou faz.
desk-due = Agendas: prazo em { $date }
desk-proposal = Proposta { DE($name) }
desk-call = Chamado { DE($name) }
desk-demand = Exigência { DE($name) }
desk-bill = Leis: projeto em andamento
desk-pen = Desenhar no mapa
desk-sound-off = Desligar o som
desk-sound-on = Ligar o som

## O que mede cada efeito

law-effect-base-migration_within_state = Parcela das mudanças que ocorreriam sem restrição.
law-effect-base-migration_between_states = Parcela das mudanças que ocorreriam sem restrição.
law-effect-base-tax_cap_lower = Maior parcela da renda da classe baixa que o imposto pode levar.
law-effect-base-tax_cap_middle = Maior parcela da renda da classe média que o imposto pode levar.
law-effect-base-tax_cap_upper = Maior parcela da renda da classe alta que o imposto pode levar.
law-effect-base-tax_collection = Parcela do imposto lançado que chega ao tesouro.
law-effect-base-health_state_share = Parcela do custo do atendimento hospitalar pago pelo tesouro.
law-effect-base-education_state_share = Parcela do custo do ensino pago pelo tesouro.
law-effect-base-school_enrolment_target = Parcela das crianças em idade de escola primária.
law-effect-base-secondary_enrolment_target = Parcela dos jovens de 15 a 19 anos.
law-effect-base-tertiary_enrolment_target = Parcela dos jovens de 20 a 24 anos.
law-effect-base-landowner_rent = Parte da renda agrícola que fica com os donos da terra; 1 é a do arrendamento livre de 1925.
law-effect-base-medicine_subsidy = Parcela do preço dos remédios pago pelo Estado. Por enquanto só conta para a posição dos grupos e os movimentos.
law-effect-base-pension = Parcela do salário médio. Por enquanto só conta para a posição dos grupos e os movimentos.
law-effect-base-unemployment_benefit = Parcela do salário médio. Por enquanto só conta para a posição dos grupos e os movimentos.
law-effect-base-wage_floor = Parcela do salário médio. Por enquanto só conta para a posição dos grupos e os movimentos.
law-effect-base-union_bargaining = Peso dos sindicatos na fixação dos salários. Por enquanto só conta para a posição dos grupos e os movimentos.
law-effect-base-working_hours = Horas trabalhadas; 1 é a média de 1925. Por enquanto só conta para a posição dos grupos e os movimentos.
law-effect-base-child_labour = Parcela das crianças de 10 a 14 anos que trabalham. Por enquanto só conta para a posição dos grupos e os movimentos.
law-effect-base-unfree_labour = Parcela do trabalho que não é livre: servidão, escravidão e corveia. Por enquanto só conta para a posição dos grupos e os movimentos.
law-effect-base-state_ownership = Parcela da indústria existente que é do Estado.
law-effect-base-state_investment_share = Parcela do investimento novo feito pelo Estado. Metade dessa parcela do lucro das estatais volta às obras em vez de ir ao tesouro.
law-effect-base-state_profit_to_treasury = Parcela do lucro das estatais que vai para o tesouro.
law-effect-base-tariff = Parcela do valor das importações.
law-effect-base-foreign_investment = Atração do capital estrangeiro; 1 é sem restrição.
law-effect-base-immigration = Parcela dos que querem entrar; 1 é sem restrição.
law-effect-base-emigration = Parcela dos que querem sair; 1 é sem restrição.
law-effect-base-discrimination = Nas colônias, parcela da receita gasta com os colonizadores em vez dos nativos. Na metrópole, desconto no salário das comunidades visadas, que por enquanto só conta para a posição dos grupos e os movimentos.
law-effect-base-segregation = Parcela dos empregos que ficam fechados às comunidades que a lei visa. Por enquanto só conta para a posição dos grupos e os movimentos.
law-effect-base-assimilation = Velocidade da assimilação; 1 é o ritmo sem a lei.
law-effect-base-franchise = Parcela dos adultos cujo voto pode trocar o governo.
law-effect-base-repression = Força com que o Estado reprime movimentos e greves, de 0 a 100 %.
law-effect-base-church_privilege = Privilégio legal e dinheiro público da religião oficial, de −100 % a 100 %; negativo é restrição. Nas colônias, sustenta as escolas religiosas.
law-effect-base-corruption = Parcela do orçamento que se perde em desvios. Por enquanto só conta para a posição dos grupos e os movimentos.
law-effect-base-censorship = Parcela do que se imprime e transmite que o Estado vistoria. Freia os movimentos e a mudança do apoio à guerra.
law-effect-base-state_media = Parcela dos meios de comunicação que são do Estado.
law-effect-base-conscription = Parcela da classe que chega a cada ano à idade de servir. Até 2 %, só voluntários.
law-effect-base-colonial_tribute = Parcela da receita das colônias enviada à metrópole.
law-effect-base-colonial_self_rule = Parcela dos cargos coloniais ocupados pelos colonizados.
law-effect-base-frontier_access = Parcela da terra que o pioneiro desmata e pode manter; 1 é a terra pública de ocupação livre.
law-effect-base-research_state_share = Parcela do gasto com pesquisa pago pelo tesouro. É quem paga; quanto o Estado quer gastar é a prioridade à pesquisa.
law-effect-base-research_priority = Quanto o Estado quer gastar com pesquisa acima do habitual, 1 % da receita. É o tamanho do gasto; quem paga é a parcela do Estado na pesquisa.
law-effect-base-deposit_insurance = Parcela dos depósitos bancários garantidos pelo Estado.
tip-node-line = Já há linha entre os dois. Clique: ver a linha
legend-line-full-abroad = No limite, em outro país
tip-node-crowded = Clique: aproximar para escolher entre { $a } e { $b }
tip-systems-own = Este estado pede { $demand } GWh por semana · recebeu { $got } ({ $met })
tip-systems-own-waiting = As fábricas dele esperam mais { $waiting } GWh por semana
tip-systems-use-alone = Pede { $demand } GWh por semana · recebeu { $got } ({ $met })
tip-systems-waiting-all = No sistema, as fábricas esperam mais { $waiting } GWh por semana
legend-line-full-abroad-tip = Levou { $share } ou mais do que pode na semana passada.
map-system-name = Sistema de { $name }

## Abrindo uma campanha

loading-data = Lendo os dados
loading-data-done = Dados lidos
loading-data-next = Ler os dados
loading-world = Montando o mundo
loading-world-done = Mundo montado
loading-world-next = Montar o mundo
loading-month = Calculando o primeiro mês
loading-month-done = Primeiro mês calculado
loading-month-next = Calcular o primeiro mês
loading-save = Abrindo o mundo salvo
loading-save-done = Mundo salvo aberto
loading-save-next = Abrir o mundo salvo
loading-figures = Fazendo as primeiras contas
loading-figures-done = Primeiras contas feitas
loading-figures-next = Fazer as primeiras contas
loading-file = Gravando a campanha
loading-file-done = Campanha gravada
loading-file-next = Gravar a campanha
loading-stopped = a carga parou no meio
loading-new = Nova campanha: { $name }
loading-continue = Continuando { $name }
loading-back = Voltando ao ponto: { $name }
loading-point-damaged = o ponto está danificado. Ela ficou como estava
loading-point-newer = o ponto é de uma versão mais nova do jogo. Ela ficou como estava
loading-time = Há { $seconds } s nesta carga
