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
`restore`. Voltar a um ponto copia o `.lss` dele sobre o `world.lss` e abre a campanha naquela data;
os outros pontos ficam.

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

**Carregar rápido** (F9) volta ao salvar rápido. Antes de voltar, grava onde o jogador estava como
ponto "Antes de voltar a outro ponto", para desfazer a volta.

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

Medido com `cargo test -p bf-client --release --test save_cost -- --ignored --nocapture` (dois
threads, Brasil, nesta máquina, com outras rodadas em paralelo). "Gravar" é serializar e escrever
com troca atômica (`.tmp` e `rename`); "carregar" é ler e reconstruir a sessão; "mês" é o tempo
médio de simular um mês nos três meses antes da data; "interface" é o que roda no thread da
interface depois que o ponto está no disco (registrar, girar a rotação, somar a pasta).

| Ano | Tamanho | Gravar | Carregar | Um mês | Automático mensal / mês | Interface |
|---|---|---|---|---|---|---|
| 1925 | 1,2 MB | 5 ms | 4 ms | 153 ms | 3,3 % | 0,3 ms |
| 1975 | 1,7 MB | 7 ms | 6 ms | 130 ms | 5,5 % | 0,3 ms |
| 2025 | 1,8 MB | 8 ms | 7 ms | 143 ms | 5,5 % | 0,3 ms |

O automático mensal custa 5,5 % do tempo de um mês de 1975 em diante; o trimestral, ~1,8 %, e o
anual, ~0,5 %. O padrão é o **trimestral** (abaixo de 2 %); as Configurações mostram o custo de
cada opção (`points::MONTHLY_COST_PERCENT`, o mensal medido em 2025, dividido pelos meses do
intervalo). Uma campanha com o teto de 30 pontos ocupa ~55 MB.

**A interface não trava.** A gravação roda no thread da simulação (`Command::Save`): a interface
segue desenhando o último snapshot e só lê a resposta (`try_recv`) a cada quadro; o trabalho dela
depois disso fica abaixo de 1 ms. O que pausa é a simulação, pelo tempo de gravar. A única espera
na interface é ao voltar a um ponto (salvar rápido, F9, ou "Voltar a este ponto"): ela espera os
saves na fila e grava o ponto de onde o jogador estava, o que é a troca de tela de qualquer jeito.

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
- **Exato ou adaptado.** Sem diferença declarada, o hash do mundo lido tem de ser o do cabeçalho, e
  a partida segue exatamente de onde parou. Com diferença, o save abre como partida com outra regra:
  `Session::adapted` diz o que mudou, e o hash gravado não se aplica.
- **O conteúdo antes do zstd** (`SaveFile::content`) é o mesmo com qualquer número de threads. É ele
  que se compara entre sistemas, nunca o comprimido.

O contêiner guarda também o número do próximo comando (`SaveFile::next_seq`). O número é único na
partida, escolhe a ordem a desfazer e entra nos sorteios dela, e o registro sozinho não o diz: uma
ordem desfeita antes do dia dela não deixa rastro.

**Regravar um save à mão:** `bf-bench --resave ENTRADA SAÍDA` lê `ENTRADA` sem tocá-la, grava no
formato de hoje, reabre e compara, e mostra tamanhos, tempos e o que foi adaptado.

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
