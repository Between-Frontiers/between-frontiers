# Campanhas, pontos de restauração e custo do save

Salvar e voltar atrás é um jeito legítimo de jogar: arriscar uma lei, uma guerra ou um acordo e ver
no que dá, ou procurar, num país difícil, o caminho estreito que cumpre uma agenda. O cliente
facilita isso com pontos de restauração dentro da campanha. O formato do save da simulação não
muda: cada ponto é o mesmo snapshot do `world.lss`, gravado como arquivo a mais.

## Pasta da campanha

```
saves/<campanha>/
  campaign.ron        nome, país, data do jogo, quando foi jogada, regra de partida escolhida
  world.lss           estado atual (o que "Carregar" abre)
  points/
    <id>.lss          snapshot do ponto, igual ao world.lss
    <id>.ron          o que a lista mostra: tipo, motivo, nome, data do jogo, quando foi gravado, tamanho
```

`crates/bf-client/src/points.rs` cuida dos pontos: `list`, `record`, `rename`, `delete`, `prune`,
`put_back`. Voltar a um ponto abre a campanha pelo `.lss` dele (`Save::back_to`) e só depois, com o
mundo aberto e conferido, o copia sobre o `world.lss`. Um ponto que não abre deixa a campanha como
estava, byte a byte. Os outros pontos ficam.

## Tipos de ponto

| Tipo | Quem cria | Sai sozinho? |
|---|---|---|
| Automático | o salvamento automático, a cada virada do calendário (mensal, trimestral, semestral, anual) | sim, na rotação |
| Antes de decisão | `State::restore_point_before(Reason)`, antes de uma decisão arriscada ou irreversível | sim, na rotação |
| Salvar rápido | `campaign.quick_save` (F5); cada um substitui o anterior | só pelo próximo salvar rápido |
| Salvo à mão | `campaign.save_named` (Ctrl+Shift+S), com nome | nunca |

O salvamento automático grava o ponto e o `world.lss` de uma vez (o mundo é serializado uma vez,
`SimHandle::save_to`). O ponto "antes de decisão" grava só o ponto.

**Ponto de entrada único.** Todo sistema que toma decisão arriscada chama
`restore_point_before(reason)` **antes** de mandar o comando: o pedido de save entra na fila da
simulação antes do comando, e o ponto guarda o mundo de antes. Liga e desliga em Configurações
("Ponto antes de decisão arriscada"). Hoje chama: mudança de lei (`GameCommand::SetLaw`). Os motivos
já existem para libertar território, aceitar acordo, declarar guerra e assinar tratado
(`Reason::Liberate`, `Accept`, `War`, `Treaty`), e esses sistemas chamam quando chegarem ao cliente.

**Carregar rápido** (F9) volta ao salvar rápido. Antes de voltar, grava onde o jogador estava, como
ponto "Antes de voltar a outro ponto", para desfazer a volta, e como `world.lss`, para a campanha
continuar dali se o ponto não abrir. Se essa gravação falhar, não volta.

## Rotação e disco

- **Pontos automáticos mantidos:** 3, 5 (padrão), 10 ou 20. Os mais velhos saem primeiro.
- **Teto de pontos por campanha:** 10, 30 (padrão), 60 ou 100. Passando dele saem os automáticos
  mais velhos. Pontos salvos à mão e o salvar rápido nunca saem sozinhos, mesmo além do teto.
- **Aviso de pasta grande:** 250, 500, 1000 (padrão) ou 2000 MB. A tela de Campanhas mostra o
  tamanho de cada pasta (em vermelho quando passa) e o jogo avisa uma vez por sessão.
- Configurações mostram "Cada ponto: ~X MB · N automáticos: ~Y MB · teto de M: ~Z MB", calculado
  do save mais recente no disco.

## Tela de Campanhas

À esquerda, as campanhas. Cada uma tem um botão "…" com Renomear, Apagar campanha e Abrir pasta
(`screens::saves::MenuItem`, ids `saves.menu.rename`, `saves.menu.delete`,
`saves.menu.open_folder`; o id `saves.menu.play_other` fica reservado para "Jogar com outro país").
À direita, os pontos da campanha selecionada: data do jogo, quando foi gravado (na hora local do
jogador; o arquivo guarda segundos Unix, em UTC), tipo e motivo; Voltar a este ponto, Renomear e Apagar. Tudo tem dica de tecla.

## Custo do save

Medido em 30/12/2026 com `BF_PROFILE=play cargo test -p bf-client --release --test save_cost --
--ignored --nocapture`, numa máquina do GitHub (Linux, dois threads, Brasil), e com
`BF_PROFILE=rd1` na segunda tabela. "Espera" é o que a simulação fica parada: copiar a campanha.
"Gravar" roda noutra thread: hash, escrita por nomes, compressão e troca atômica (`.tmp` e
`rename`). "Carregar" é ler e reconstruir a sessão com as regras já prontas; "um mês", o tempo médio
de simular um mês nos três meses medidos; "interface", o que roda no thread da interface depois que
o ponto está no disco (registrar, girar a rotação, somar a pasta).

Perfil do jogador (`play`):

| Ano | Tamanho | Espera | Gravar | Carregar | Um mês | Espera mensal / mês | Interface |
|---|---|---|---|---|---|---|---|
| 1925 | 1,4 MB | 1 ms | 23 ms | 22 ms | 284 ms | 0,5 % | 0,2 ms |
| 1975 | 3,3 MB | 2 ms | 48 ms | 43 ms | 182 ms | 1,3 % | 0,3 ms |
| 2025 | 4,8 MB | 4 ms | 61 ms | 60 ms | 274 ms | 1,4 % | 0,3 ms |

Perfil `rd1`:

| Ano | Tamanho | Espera | Gravar | Carregar | Um mês | Espera mensal / mês | Interface |
|---|---|---|---|---|---|---|---|
| 1925 | 1,2 MB | 1 ms | 18 ms | 19 ms | 138 ms | 0,9 % | 0,2 ms |
| 1975 | 3,5 MB | 4 ms | 52 ms | 44 ms | 183 ms | 2,0 % | 0,3 ms |
| 2025 | 5,3 MB | 6 ms | 71 ms | 66 ms | 212 ms | 2,6 % | 0,3 ms |

Com a hash e a escrita por nomes ainda na thread da simulação, a espera de 2025 era de 48 ms no
`play` e 43 ms no `rd1`.

O automático mensal custa 1,4 % do tempo de um mês de 2025 no perfil do jogador; o padrão, que é o
**trimestral**, ~0,5 %. As Configurações mostram o custo de cada opção
(`points::MONTHLY_COST_PERCENT`, o mensal medido em 2025, dividido pelos meses do intervalo). Uma
campanha em 2025 com o teto de 30 pontos ocupa ~145 MB.

**Nem a interface nem a simulação esperam o disco.** O thread da simulação copia a campanha
(`Session::copy`) e segue; `save_writer` grava, um save por vez e na ordem dos pedidos. A interface
segue desenhando o último snapshot e só lê a resposta (`try_recv`) a cada quadro. A única espera
nela é ao voltar a um ponto (salvar rápido, F9, ou "Voltar a este ponto"): ela espera os saves na
fila e grava o ponto de onde o jogador estava, o que é a troca de tela de qualquer jeito.

**Cada gravação tem o seu temporário** (`whole_file`): o nome inteiro do arquivo mais o processo e
um número (`quick.lss.812-3.tmp`), trocado pelo definitivo só depois de estar no disco. Antes da
troca, só "arquivo não encontrado" quer dizer que não havia save: outro erro de leitura interrompe
a gravação e deixa o que estava lá.

**Sair só com o save gravado.** Se a gravação falha ou passa de 30 s ao sair para o menu (ou ao
trocar de um país que acabou), a campanha continua aberta e um aviso oferece tentar de novo, sair
sem salvar ou ficar. Uma gravação atrasada continua depois da saída; por isso abrir a campanha,
voltar a um ponto e apagar a pasta esperam antes as gravações pedidas para ela
(`save_writer::settle`), até 60 s. O `.ron` do ponto é gravado pela mesma thread logo depois do
`.lss`: um ponto pedido antes de sair entra na lista mesmo sem ninguém esperando a resposta.

## Formato do save

Dois níveis, os dois escritos **por nome** (`laplace_schelling::named`): cada struct leva os nomes
dos campos, cada variante o seu nome, e os nomes repetidos entram uma vez só, numa tabela.

```
arquivo | 89 "LSV" 0D 0A 1A 0A | 4: u32 LE | cabeçalho | tamanho: u64 LE | zstd 1 (mundo, comandos, aplicados, próximo número) | BLAKE3 |
mundo   | "BFWN" | Snapshot { catalog, world: GameWorld } |
```

- **O mundo não tem versão.** O leitor compara os nomes do arquivo com os dos tipos de hoje. Bateu:
  lê. Não bateu: recusa e diz o caminho do campo (`GameWorld.war.sea: …`) e a versão do jogo que
  gravou, salvo se a diferença estiver declarada em `save_format::CHANGES`.
- **Nada passa calado.** Campo desconhecido, ausente, repetido ou variante que não existe recusa o
  save. Arquivo cortado, byte trocado e tamanho absurdo também, sem reservar memória pelo tamanho
  que o arquivo declara.
- **Nenhum campo fica de fora.** Tipo do save não usa `skip_serializing_if`: a escrita recusa, e o
  leitor não conhece marca para isso.
- **Os comandos chegam em ordem.** Registro fora de ordem, número repetido ou perto do limite do
  `u64` recusa o save, em qualquer formato.
- **A memória tem teto.** Arquivo de até 512 MiB, conteúdo de até 512 MiB, tabela de até 65.536
  nomes e listas de até 1 GiB somadas (`save::MAX_FILE`, `MAX_CONTENT`, `named::MAX_MEMORY`): um
  elemento pode ocupar um byte no arquivo e centenas na memória. Um mundo fica abaixo de um décimo.
- **Exato ou adaptado.** Sem diferença declarada, o hash do mundo lido tem de ser o do cabeçalho, e
  a partida segue exatamente de onde parou. Com diferença, o save abre como partida com outra regra:
  `Session::adapted` diz o que mudou, no mundo e nos comandos, e o hash gravado não se aplica se
  foi no mundo.
- **O conteúdo antes do zstd** (`SaveFile::content`) é o mesmo com qualquer número de threads. É ele
  que se compara entre sistemas, nunca o comprimido.

O contêiner guarda também o número do próximo comando (`SaveFile::next_seq`). O número é único na
partida, escolhe a ordem a desfazer e entra nos sorteios dela, e o registro sozinho não o diz: uma
ordem desfeita antes do dia dela não deixa rastro.

**Regravar um save à mão:** `bf-bench --resave ENTRADA SAÍDA` lê `ENTRADA` sem tocá-la, grava no
formato de hoje, reabre e compara, e mostra tamanhos, tempos e o que foi adaptado.
O save só abre com as regras da campanha dele: `BF_PROFILE=play` para a do jogador, `BF_PROFILE=rd1`
para uma rodada desse perfil. Sem isso a resposta é que os bens ou as leis mudaram.

### Os saves de antes

Até a versão 128 o mundo era postcard, que não se descreve. A 128 é lida pelo esquema dela
(`tests/schema/world-v128.txt`), que dá nome aos valores antes de passá-los ao mesmo leitor; as
anteriores passam pelos formatos congelados de `save_format::compat`. Isso só lê, e sai do código
antes do lançamento.

O primeiro save novo sobre um arquivo antigo deixa o antigo ao lado, em `world.lss.old`. A cópia
some quando o arquivo novo é reaberto com o mesmo hash.

**Mundo que sumiu.** Só campanha nunca jogada ganha um mundo novo ao abrir (`saves::world`). Se ela
já foi jogada e o `world.lss` não está na pasta, o jogo não abre, não grava nada e diz que falta o
arquivo; dá para devolvê-lo à pasta ou voltar a um ponto. "Já jogada" é a marca `started` do
`campaign.ron`, escrita com o primeiro save; nas campanhas de antes da marca, é a data diferente de
1/1/1925 ou haver ponto de restauração.

### Como mudar o que o save guarda

Campo novo, retirado, renomeado ou de outro tipo, no `GameWorld`, em qualquer parte dele ou num
comando:

1. Mude o tipo.
2. Escreva a linha em `crates/bf-sim/src/save_format/changes.rs`, com o motivo:

   | mudança | lista | no tipo |
   |---|---|---|
   | campo novo | `ADDED` | `#[serde(default)]` ou `default = "…"` |
   | campo retirado | `RETIRED` | — |
   | campo ou variante com outro nome | `RENAMED` | — |

3. `BF_BLESS=1 cargo test -p bf-sim --test world_schema` grava `tests/schema/world.txt`.

O teste `world_schema` falha enquanto a linha faltar, e diz qual. Não há número de versão a subir.

- **O padrão tem de ser o que o mundo de antes era**, não o valor inicial de uma campanha nova:
  lista vazia para o que ninguém tinha. Se não há valor neutro, não declare: o save de antes deixa
  de abrir, e isso vai escrito no PR. Até o lançamento é aceitável.
- **Sem linha nenhuma:** campo em outra ordem, variante nova em qualquer lugar do enum, tipo com
  outro nome, inteiro mais largo (`u8` para `u16`).
- **Conflito em `world.txt`:** fique com o do main e grave de novo. As linhas de `CHANGES` de dois
  PRs convivem.
- **Um nome, um tipo.** O esquema conhece o tipo pelo nome que o serde lhe dá. Dois tipos salvos com
  o mesmo nome reprovam em `no_two_types_a_save_holds_share_a_name`; dê outro a um deles com
  `#[serde(rename = "…")]`, como em `CrisisStage`.
- Um enum novo aparece no teste como variantes faltando: acrescente-o à lista `trace!`.

### Comando novo

O registro de comandos também é por nome: a variante nova pode entrar em qualquer lugar. Enquanto os
saves em postcard forem lidos, porém, ela vai no **fim** do `GameCommand`, porque eles guardam o
índice. O teste `command_order` cobra isso (`BF_BLESS=1 cargo test -p bf-sim --test command_order`
acrescenta a linha).

### Unidade, estado ou país novo vai no fim da lista

O save guarda unidades, estados e países pela **posição** na lista dos dados, sem a chave. As chaves
que ele leva são só as de tecnologias, bens e prédios (`save_format::CatalogKeys`). Uma entrada
inserida no meio faz um save anterior ler outra, sem aviso.

| lista | o que o save guarda | novo no fim |
|---|---|---|
| `data/military/units.ron` | formações, idade de navios e aviões, divisões nas frentes | o save anterior segue lendo certo |
| estados de `assets/map/provinces.ron` | o número do estado em cada região, e a ordem das regiões | o save anterior não tem a região: falta uma regra que diga de que estado ela fazia parte |
| `data/scenario/1925/countries.ron` | todas as tabelas por país | o lugar pode já ser de um país nascido na partida: falta migração |

- O `bf-mapgen` numera os estados em ordem de chave: um estado novo entra no **meio** se nada mudar.
- O teste `catalogue_order` compara a ordem com `tests/schema/units.txt`, `states.txt` e
  `countries.txt`, e diz o que saiu do lugar.
- Entrada nova no fim pede `BF_BLESS=1 cargo test -p bf-sim --test catalogue_order`, que só
  acrescenta linhas no fim do arquivo.
- Tirar uma entrada ou mudar a ordem só depois de uma migração por chave.

A migração por chave ainda não existe. Ela terá de cobrir as três listas, e um caso de teste é
**obrigatório**: o do país nascido na partida.

- `borders::op::ensure_country` põe esse país no fim das tabelas do mundo, na posição que o próximo
  país novo de `countries.ron` ocuparia.
- O teste salva uma partida em que um país nasceu, acrescenta outro país ao fim de `countries.ron` e
  carrega o save.
- O país nascido tem de continuar com a sigla, a terra, as tropas e as contas dele, e o país novo
  não pode herdar nada disso.

### Registros para a tela

`GameWorld::records` (`crates/bf-sim/src/records.rs`, desde a versão 110) guarda o que a tela precisa
contar e a simulação esquecia: guerras encerradas, avisos de denúncia, termos das dívidas antes de
cada revisão, chegadas pelas vagas, saída de capital e o que a barrou, lucro estrangeiro que ficou
no país, contágio e níveis da confiança, exércitos de janeiro, data das agendas, pagamentos entre governos,
nascimentos, mortes, migração e filhos por mulher de cada ano, e a pirâmide etária de cinco em cinco anos (janeiro de 1925, 1930…).

- **Nenhuma regra lê os registros**, e o hash do mundo os deixa de fora: uma partida corre igual com
  ou sem eles (`tests/records.rs`). Uma regra que precise de um deles tem de guardá-lo como estado,
  dentro do hash.
- **Um save anterior abre com os registros vazios.** O que aconteceu antes não é inventado; uma
  agenda que já valia na primeira leitura fica sem data.
- **Tamanho:** os níveis da confiança ficam mês a mês por 20 anos e, antes disso, só os de janeiro;
  o que é "do mês" guarda só o último mês. Guerras, avisos, revisões, exércitos, pagamentos e demografia por
  ano crescem com a partida. A demografia é por país, com as colônias à parte, nunca por estado.
  Medido em 1925 (`tests/records.rs`): um ano de nascimentos, mortes, migração e filhos por mulher
  pesa 1,2 kB e uma pirâmide do mundo, 6,2 kB. Em 101 anos dá cerca de 0,12 MB e 0,13 MB; com uma
  pirâmide por ano seriam 0,62 MB, um terço do save de 2025.

### Registro das decisões

`GameWorld::decisions` (`crates/bf-sim/src/decisions.rs`) guarda as decisões do
jogador que pesam e como o país estava no dia, 12 e 24 meses depois, ao lado de países de renda
parecida. Como os registros acima, **nenhuma regra o lê** e ele fica fora do hash. As ordens em si
continuam todas no histórico de comandos do save; aqui fica o antes e depois.

- **Leitura mensal, no dia 1º.** O país do jogador é comparado com o último valor registrado: ordens
  repetidas no mês viram uma entrada, a que foi feita e desfeita some, e a alíquota que sobe um pouco
  por mês entra quando a soma passa do limiar.
- **O que entra:** lei pedida pelo jogador, imposto, tarifa por bem e por parceiro, embargo, obras
  ordenadas e prontas no mês, acordo assinado ou rompido, guerra e paz, método fixado. Os limiares
  estão em `data/politics/decisions.ron`. Usina, porto e monumento entram também abaixo do limiar
  das obras (`landmarks`): os dois primeiros, uma vez a cada 12 meses. Fica de fora o que mudou sem ordem do jogador (a regra, o
  ministro de uma pasta delegada, o teto de uma lei nova), o acordo cujo prazo acabou e a lei que
  volta quando o decreto cai. O decreto em si entra como lei.
- **Datas:** `date` é a do efeito (na obra, a conclusão; no acordo, o dia 1º que o encontrou) e
  `ordered` a da ordem, quando houve uma. A lei conta do dia em que entra em vigor: a que vale aos
  poucos (`laws_take_hold`) pode levar anos para se completar, e os retratos não esperam por isso.
- **Grupo de comparação:** os 8 países soberanos de PIB por pessoa mais próximo no último ano
  fechado, sem os súditos do jogador, quem está em guerra com ele e o outro lado da decisão. Só a
  função `decisions::group` o escolhe. A lista fica fixa; com menos de 4 países restantes não há
  comparação. O número do grupo é a mediana.
- **A comparação não prova a causa**, e a tela precisa dizer isso.
- **Teto de 600 entradas.** Passado ele, sai a mais antiga que já tem os três retratos, nesta ordem:
  método, tarifa ou embargo, imposto, obra e, por último, lei, acordo e guerra.
- **Save anterior abre com o registro vazio.** A primeira leitura só anota o que já existe, e o
  mesmo vale quando o jogador troca de país.
- **Tipo novo de decisão:** variante no fim de `Decision` (e de `Ordered`, se a ordem tiver data).
