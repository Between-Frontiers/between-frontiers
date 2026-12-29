# Infraestrutura: transporte e eletricidade por estado

Estado: fase 3b. O código está em `crates/bf-sim/src/econ/local.rs`; o frete de cada grupo de
edifício está em `data/economy/purchases.ron` e entra nos métodos em
`crates/bf-sim/src/econ/catalogue.rs`; as fronteiras saem do mapa (`StateDef::neighbours`, gerado
pelo `bf-mapgen`).

## A ideia

Uma ferrovia em São Paulo não leva o minério de uma mina no Amazonas. Transporte (ferrovia,
estrada, porto) e eletricidade são **bens do estado**: feitos e usados ali, com preço próprio.
Fora isso, valem as regras de qualquer bem.

- **Alcance do bem:** `local: true` em `data/economy/goods.ron`. Hoje, transporte e eletricidade.
- **Rede nacional:** a eletricidade passa a correr pelo país inteiro quando o país leva a
  tecnologia da rede nacional (`national_with: "national_grid"`) ao estágio industrial. Antes
  disso, cada estado vive das próprias usinas e das vizinhas. Com a chave `power_lines`, a energia
  só passa por linha: ver "Linhas de energia".

## Como fecha

Toda semana, para cada bem local:

1. **O estado usa o que faz.** O que sobra e o que falta ficam de cada lado.
2. **As vizinhas por terra recebem parte da sobra.** Metade da sobra é oferecida às vizinhas do
   mesmo mercado que estão em falta, na proporção da falta de cada uma; uma vizinha oferecida a
   mais do que precisa leva o que precisa e todas as ofertas a ela encolhem igual. Nada depende da
   ordem dos estados.
3. **O que ainda sobra** serve aos compradores que não estão em estado nenhum: as compras do
   Estado e a manutenção do capital.
4. **Preço do estado:** sobe com a falta e cai com a sobra, como o preço de mercado; o mercado
   nacional mostra a média ponderada pela demanda.

Estados sem vizinho por terra (ilhas, enclaves) dependem só do que constroem.

## Frete e acesso ao mercado

- **Frete:** minas, fazendas e fábricas que vendem bens comerciáveis compram transporte na
  proporção do valor do que produzem, a preço-base: extração 6 %, agropecuária e indústria pesada
  4 %, indústria leve e militar 2,5 %. Serviços e usinas não pagam frete (a usina manda pelo fio;
  o carvão que ela queima já pagou frete na mina).
- **Sem transporte, não chega ao mercado.** A parcela do frete que falta corta a produção com peso
  de pelo menos 35 %, não só pelo peso do frete no custo: a mina sem ferrovia fica com o minério.

## Quem constrói

- **Empresas:** o investidor avalia a ferrovia ou a usina pelo preço do estado, e só onde as que
  já existem ali andam cheias (antes, era a utilização do país inteiro).
- **Obra pública:** a categoria de infraestrutura leva ferrovia, estrada e usina para os estados
  com mais demanda sem atender, pela fila de obras; a regra antiga (preço nacional alto, onde há
  mais gente por nível) vale para o que já corre pela rede nacional.
- **1925:** ferrovias e usinas são postas por último, onde as fazendas, minas, fábricas e pessoas
  já postas pedem transporte e energia, arredondadas para cima estado a estado; o porto, só em
  estado com costa.
- **Porto depois de 1925:** com a chave `port_needs_coast` (desligada), a mesma regra vale para todo
  porto novo, da empresa do país, da estrangeira ou do Estado. O que já existe fica. Sem ela, o
  investidor abre porto em estado sem mar.

## Troca de método

A troca anual de método (1º de janeiro) vê transporte e eletricidade pelo preço e pela oferta do
estado, como o investidor. Uma troca que pede mais transporte ou energia do que o estado tem
sobrando espera, as de maior ganho primeiro: a fábrica eletrifica quando há usina para ligá-la.
Com a rede nacional, a eletricidade não limita a troca. No primeiro janeiro não há troca: o
mercado ainda não fechou nenhuma semana, e as usinas de 1925 foram dimensionadas para os métodos
com que as fábricas começam.

## Linhas de energia

Chave `power_lines`, desligada. Código em `crates/bf-sim/src/econ/power_lines.rs` (o que passa) e
`line_works.rs` (quem constrói), números em `data/economy/power_lines.ron`.

- **A energia passa só por linha.** Acaba a oferta de graça de metade da sobra às vizinhas, e a
  tecnologia da rede nacional deixa de ligar o país inteiro. Sem linha, nada passa. O transporte
  não muda.
- **Uma linha por divisa**, entre dois estados que se tocam por terra, com um ou mais circuitos.
  **Sistema** é o conjunto de estados ligados por linhas; um país pode ter vários.
- **Três classes**, cada uma liberada por uma tecnologia. A semana leva 60 % da capacidade.

| Linha | Tecnologia | Por circuito | Perda a cada 100 km | Linhas seguidas por semana | 100 km de linha sobre as usinas que ela atende |
|---|---|---|---|---|---|
| 110 kV | `electrification` | 30 MW | 5,0 % | 2 | 32 % |
| 220 kV | `national_grid` | 127 MW | 2,1 % | 4 | 8 % |
| 400 kV | `ehv_transmission` | 520 MW | 1,0 % | 8 | 3 % |

- **Custo:** o de 220 e 110 kV e o da usina são do relatório do USGS de 1921. O de 400 kV é conta
  nossa entre os preços de 345 e 500 kV da FPC de 1964. A última coluna é conta nossa. No
  jogo, a linha custa em pontos de construção o que custaria o mesmo dinheiro em usina a carvão.
- **Como a sobra corre:** primeiro aos estados em falta a uma linha de distância, depois a duas,
  até o alcance. A sobra se divide na proporção da falta. Linha cheia corta igual todos os que
  passam por ela, e o que ela cortou é pedido de novo aos outros caminhos, em até três voltas. Cada
  par usa um caminho só: o de menos linhas e, entre esses, o de menor perda.
- **Quem paga a perda:** o vendedor recebe pelo que chega, ao preço do estado que compra.
- **1925:** na primeira semana nasce uma linha de 110 kV onde a regra antiga faria passar energia,
  com circuitos para essa energia, nunca entre centros a mais de 500 km. São as linhas deduzidas
  do jogo, não um mapa histórico.
- **Campanha em curso que liga a chave:** o país que já tinha a rede nacional recebe linhas de
  220 kV em todas as divisas internas.
- **Fronteira e guerra:** a linha para quando os dois lados têm donos ou ocupantes diferentes, e
  volta quando a mesma mão tem os dois.
- **Troca de método:** a fábrica conta a sobra do estado mais o que as linhas ainda podem trazer.
  A espera por energia continua a valer depois da rede nacional.

### Quem ergue as linhas

- **O que se pede:** cada estado pede a energia que faltou na semana e a que as trocas de método em
  espera gastariam. Só conta a troca que ainda pagaria as máquinas.
  O que uma linha em obra vai trazer sai desse pedido uma vez só: primeiro da energia que faltou,
  depois da espera das trocas.
- **De onde vem:** de um estado vizinho do mesmo país com sobra. A linha pode ser nova, ganhar
  circuitos ou dar lugar a uma de classe maior. Na linha que já existe, a obra só conta o que
  acrescenta: o que cabe na folga de hoje não entra na entrega, no retorno nem na comparação com a
  usina.
- **Fundo de investimento:** todo mês, no dia 7, um dia antes das outras obras, ergue primeiro as
  linhas de maior retorno, enquanto o retorno chega ao mínimo que ele exige de qualquer obra e há
  dinheiro livre. O que ele prometeu às linhas sai do que tem para as outras obras e as trocas.
- **Usina para quem espera:** onde nem a sobra nem as linhas em obra bastam às trocas em espera, o
  fundo pode erguer uma usina mesmo com as de lá folgadas. O ganho das fábricas conta no retorno
  dela.
- **Ritmo:** a energia que as linhas novas do fundo e do governo trazem e a das usinas para quem
  espera somam, por ano, no máximo 10 % do que as usinas do país produzem. A geração britânica
  cresceu 10,4 % ao ano de 1925 a 1933 (`data/history/production.csv`); usar esse número para todos
  os países é valor de desenho.
- **Governo:** ergue a que o fundo deixou, se ela rende ao menos 5 % ao ano (valor de desenho), custa
  menos do que uma usina para a mesma energia e cabe na parte da infraestrutura do Tesouro.
- **Jogador:** `BuildLine` pede uma linha pública entre dois estados vizinhos do país, e `CancelLine`
  desiste dela, em obra ou só pedida, e perde o que já foi pago. O jogo só confere se o país pode erguer a linha; se
  compensa é com o jogador. Como nas outras obras que o jogador pede (`AddWork`), nem o caixa nem a
  prioridade da infraestrutura limitam o pedido: o Tesouro paga o que a semana entrega, mesmo no
  vermelho. A lista fica em Governo → Obras → "Linhas de energia": as linhas em obra e, para cada
  estado com falta de energia, a que mais rende pela conta do fundo, ao lado do custo de uma usina no
  lugar.
- **Obra:** consome pontos de construção como as outras e na mesma proporção em que elas recebem.
  Leva no mínimo o mesmo número de semanas. Nada passa antes do fim. Se a frente ou uma fronteira
  separa as pontas, a obra para.

### A ferrovia elétrica paga a rede dela

Com a chave, passar uma ferrovia para tração elétrica custa também a linha de contato, as subestações
e as locomotivas: US$ 670,70 por quilowatt que ela consome, 6,1 vezes o que custa o quilowatt da usina.
A obra só sai se o que a tração elétrica rende a mais paga esse custo ao mínimo que o fundo exige. Vale
para a troca de método e para a ferrovia nova; a troca que o governo manda fazer paga e não confere o
retorno. O número é do relatório do USGS de 1921: US$ 570.085.000, já descontadas as locomotivas a
vapor liberadas, para 19.127 milhas de via que pedem 850.000 kW e 4.400 GWh por ano. O próprio relatório
diz que a densidade do tráfego decide: só 19 mil das 36 mil milhas da região pagavam a obra.

Sem essa conta, no `rd1` as ferrovias tomavam quase toda a energia nova: 1.602 TWh no mundo em 1933,
contra 456 TWh com a chave desligada.

**O que fica simplificado:** só a sobra do vizinho direto conta para decidir uma linha, embora a
energia depois atravesse várias. A tração elétrica tem um custo médio, sem ver a densidade do tráfego
de cada estado, e a ferrovia que o Estado ergue já no método elétrico não paga a rede. A espera das trocas só é medida com a chave
`gradual_switches`; sem ela, contam só as faltas da semana.

## Mapa

A lente "Infra" pinta cada estado pela parcela da demanda atendida (vermelho é falta, verde é
atendida), de eletricidade ou de transporte, com o número no tooltip. Lê o estado da simulação e
recolore uma vez por mês.

"Sistemas elétricos", na mesma lente, dá uma cor a cada sistema do país do jogador. São cinco cores; o
sexto sistema em diante repete a cor do mais distante que ele não toca, e a dica do estado diz o nome. Ao
escolher o modo, o mapa vai para o maior sistema do país do jogador. O estado do
jogador sem linha tem um tom claro próprio, e os outros países, um tom só. Um contorno escuro separa os
sistemas, e o das fronteiras entre países é mais forte. O nome de um sistema é o do seu estado mais
populoso. Com a chave `power_lines` desligada, o modo não aparece na lista.

- **Traços:** em serviço, contínuo e sem marca. As marcas são para as exceções: no limite (levou 98 % ou
  mais do que pode), cortada (por uma frente ou uma fronteira) e em obra (pontilhada). A pedida hoje já
  aparece em obra. A prévia de uma linha ainda não pedida tem traços longos e o carimbo "Prévia". O
  traçado não é o histórico. As linhas só aparecem nesta lente.
- **Falta de energia:** o sistema, ou o estado sem linha, com menos de 90 % da demanda da semana atendida
  ganha um aviso no meio dele, com a parcela atendida. Os 90 % são valor de desenho. O aviso é do sistema
  inteiro, nunca de um estado dele. O dos outros países é só o sinal, em cinza, aparece mais de perto, e a
  dica do estado dá os números.
- **Distância:** com o mundo à vista, só as áreas e os avisos do país do jogador; na distância de um
  continente, as linhas e os nós dele; de perto, todos os nós e o nome dos estados.
- **Faixa do modo recolhido:** quantos sistemas, quantos estados ligados, linhas em obra, no limite e
  estados com falta. Cada número leva ao lugar no mapa ou à lista de Obras.
- **Pedir e cancelar:** o clique no nó de um estado do jogador escolhe a origem; os vizinhos possíveis
  acendem e o resto apaga. O clique num deles só fixa a prévia, que diz o que muda, o que a linha entrega
  já sem a perda, o que ainda há a suprir, quando fica pronta e qual das duas sai mais barata, a linha ou a
  parcela de uma usina no destino. Só "Construir a linha" pede. Alvo fora do quadro é contado no cartão, com
  um link que o mostra. Se a linha não pode sair, o cartão diz por quê. Onde os nós se sobrepõem, o
  primeiro clique aproxima o mapa. Clicar numa linha mostra a carga e, se a obra é do governo, "Cancelar",
  com o que se perde e um segundo clique. O cartão abre a linha em Obras, e a lista de Obras a mostra no
  mapa e volta à mesma linha.

**Duas medidas de falta.** A dica do estado conta a demanda da semana passada. A lista de Obras e a prévia
somam a ela a energia que as fábricas esperam para trocar de método, que ainda não é demanda. Por isso um
estado 100 % atendido pode ter uma proposta de linha, e a tela dá nome às duas partes: "falta" é só a
demanda não atendida, e a soma com a espera se chama "a suprir". A dica dá primeiro os números do estado,
os mesmos de Obras, e depois os do sistema dele.

A leitura é mensal, e também no dia em que uma linha é pedida, começa, termina ou é cancelada.

## Calibração

Teste de 100 anos (`bf-bench --game --years 100 --check-determinism`). O rótulo é a foto de 1º de
janeiro; o PIB é o do ano que acabou de fechar (o de 1934 na linha de 1935). "main, como media"
é o que o bench mostrava antes desta correção; "main, ano fechado" é a mesma rodada lida certo.

| | 1926 | 1927 | 1935 | 1965 | 1995 | 2025 |
|---|---|---|---|---|---|---|
| PIB (US$ tri), main como media | 5,23 | 3,55 | 5,85 | 18,4 | 57,0 | 97,6 |
| PIB, main ano fechado | 3,55 | 3,84 | 6,03 | 19,6 | 58,2 | 97,3 |
| PIB, esta correção | 3,11 | 3,27 | 5,70 | 19,5 | 59,9 | 100,6 |
| População (bi): main / correção | 1,97 / 1,97 | 1,99 / 1,99 | 2,16 / 2,16 | 3,29 / 3,29 | 4,94 / 4,95 | 6,71 / 6,73 |
| Urbanização: main / correção | 0,39 / 0,39 | 0,40 / 0,40 | 0,45 / 0,45 | 0,52 / 0,52 | 0,56 / 0,56 | 0,60 / 0,60 |
| Eletricidade atendida: main / correção | 38 % / 99 % | 97 % / 100 % | 100 % / 100 % | | | |

Determinístico entre contagens de threads e depois de salvar e recarregar em 1975.

- A demanda dos estados fica perto de toda atendida depois de 1945 (transporte e eletricidade);
  sobram em falta poucos estados, quase todos ilhas e enclaves sem vizinho por terra.

### A queda de 1926–27 não existia

- **O PIB do bench atrasava dois anos.** A foto é tirada em 1º de janeiro antes do tick do dia, e é
  nesse tick que o ano fecha: o "1927" era o PIB medido de 1925, e o "1926" era o PIB do cenário
  (Maddison, 5,23 tri), que o setup grava em `gdp_last_year` e que nada mediu. O PIB medido sobe
  todo ano desde 1925. A diferença entre o cenário e o primeiro ano medido existe desde a fase 1
  (#29: 5,23 → 3,60; com a fase 3c, 5,23 → 3,55). Os PIBs de `state.pt-BR.md` e das tabelas
  anteriores estão com esse atraso.
- **A eletricidade em 36–38 %** vinha da troca de método no primeiro tick (1º/1/1925), a preço-base
  e com todo bem "atendido", porque o mercado ainda não tinha fechado: 53 % dos níveis trocavam de
  método antes da primeira semana, quase todos para métodos elétricos (11 mil níveis de ferrovia a
  vapor viravam elétricos, 74 mil de comércio viravam lojas de departamento, linhas de montagem), e
  na sexta semana a demanda de eletricidade era 17 vezes o que as usinas de 1925 faziam.
  Fertilizante e combustível faltavam pelo mesmo motivo. A troca ainda lia eletricidade e transporte
  pela média do país, e não pelo estado. Ver "Troca de método".
- **Usinas de 1925 arredondadas por bloco:** 30 % da demanda de eletricidade ficava em estados sem
  usina nenhuma. Arredondando estado a estado, a eletricidade atendida no primeiro mês vai de 73 %
  a 93 %.
- **PIB de 1925 menor que na main** (3,11 contra 3,55): a troca no primeiro tick dava a metade das
  fábricas, de graça, métodos com mais valor adicionado. A diferença cai a 5 % em 1934, some em
  1964 e vira 3 % a mais de 1994 em diante, com a eletrificação no ritmo das usinas.

### O nível de 1925 (resolvido)

A economia de 1925 media 60 % do PIB do cenário. As três causas abaixo foram medidas aqui e
fechadas em `economy.pt-BR.md`, "1925: o tamanho e o fluxo do dinheiro": o setup agora dimensiona
as plantas pelo gasto que as regras da simulação fazem, a produtividade de cada bloco lota as
plantas sem corte, e pops, fundo e Tesouro começam nos fluxos dessas contas. O primeiro ano mede
96 % do PIB do cenário.

- O setup dimensionava as fábricas para cerca de 84 % do PIB (consumo 70 %, investimento 10 %,
  compras do Estado 2,6 %), e a folha do Estado não entrava no PIB medido.
- Indústria e serviços eram cortados (até 40 % por bloco) para caber na mão de obra, porque os
  métodos de 1925 fazem US$ 5,1 mil por trabalhador e a produtividade do bloco supunha US$ 6 mil.
- As fábricas rodavam a cerca de 80 % desde a primeira semana: a renda inicial dos pops era 54 %
  do PIB e o fundo recebia o dobro do que gastava.

As usinas de 1925 continuam postas por último, estado a estado, para a demanda das plantas e
das pessoas já postas.

## Aberto

- Rede nacional para o transporte (rodovia, contêiner) e alcance maior que um vizinho por semana.
- Porto ligando estados pelo mar e frete por distância no comércio mundial (fase 4).
- Rede elétrica entre países (interligação), e a hidrelétrica presa ao rio (água como recurso).
