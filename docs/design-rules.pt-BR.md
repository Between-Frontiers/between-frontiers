# Regras de design da interface

Cada regra tem a forma **quando → então** e aponta o componente do `bf-ui-kit` que a cumpre. Uma tela
compõe componentes e não desenha por conta própria o que um deles já faz. A galeria do kit mostra todos
juntos: `cargo test -p bf-client --release --test shots_design_kit -- --ignored`.

Regra marcada **pendente** vale para o desenho, mas ainda não tem componente ou teste que a garanta.

Onde a tabela não diz o módulo, o componente está na raiz do kit; `figures::` são os de dado.

## A. Do dado para a forma

| # | Quando o dado é | Então | Componente |
|---|---|---|---|
| A1 | um número que resume o país, o estado ou a janela | rótulo curto, número, unidade; sem barra | `Stat` |
| A2 | parcela com teto conhecido (0 a 100 %) | uma barra com o teto; nunca para anos, dólares ou contagem | `figures::meter` |
| A3 | parte de um todo, até 5 partes | régua de 100 % com as partes e o total de cada uma escrito uma vez, na legenda. Quando as partes tomam lado (quem perde, quem fica igual, quem ganha), cada nome fica sob a sua ponta da régua | `figures::share_bar`, `figures::sides` |
| A4 | parte de um todo, mais de 5 partes | barras ordenadas da maior para a menor, o resto junto em "outras", que abre | `figures::RankedBars` com `rest` |
| A5 | itens do mesmo tipo a comparar | barras ordenadas, zero comum, mesma escala em toda a lista; valores dos dois lados partem do mesmo zero | `figures::RankedBars` |
| A5b | itens na mesma escala, cada um com teto próprio (as partes da prontidão) | o trilho de cada um acaba no teto dele; ordem pelo que falta | `figures::RankedBars` com `room` |
| A5c | a favor e contra, com força ou peso ao lado (grupos diante de uma lei) | comprimento = peso, lado = sinal da posição, intensidade só no número; zero no meio, escala e ordem fixas em toda a pasta; o peso em coluna separada, nunca entre parênteses no nome; as pontas dizem o que é cada lado, e a posição fica na dica da barra | `figures::RankedBars` com `sides` |
| A6 | distribuição em faixas com ordem natural (idade, renda) | barras na ordem natural, não na do valor; faixas de mesmo sentido pintadas juntas, com o total escrito uma vez | `figures::Bands` |
| A6b | a mesma distribuição em outra data ou lugar | contorno fino sobre as barras, na mesma unidade | `figures::Bands` com `outline` |
| A7 | mudança no tempo | linha; só com dois anos guardados ou mais; uma medida por eixo, nunca dois eixos | `Trend` |
| A7b | o que muda dentro de um ou dois anos e se compara com os mesmos meses do ano anterior | linha mês a mês em variação, com os meses comparados sombreados nas duas pontas, o limite tracejado e a marca do que aconteceu; some enquanto não houver os meses das duas pontas | `Months` |
| A8 | o mesmo valor em todos os itens | uma linha só ("Todas as classes · 6,50"); nunca N barras iguais | `figures::RankedBars` com `all` |
| A8b | a mesma medida em vários itens, com diferença pequena (filhos por mulher por classe) | um ponto por item num eixo comum, que vai do menor ao maior e não do zero, com a média marcada; barra não, porque sairiam todas quase iguais | `figures::dots` |
| A9 | progresso até um limiar | barra com a marca do limiar e "faltam N" | `figures::Threshold` |
| A9b | sinais que acendem um alarme por uma regra com "ou" e "e" | uma linha por sinal: agora e acende em, em colunas; a regra escrita entre as linhas; o aceso tem ícone e a palavra; o que só acompanha fica fora da tabela | `signs` |
| A10 | antes contra depois, ou alternativas contra a que vale (lei, acordo, método) | colunas alinhadas; o que vale e o que foi proposto têm marca própria; diferença com sinal. Colunas da mesma família dividem um cabeçalho (`Head::over`), a base do percentual fica na dica do cabeçalho, e a coluna que não cabe segue em outra tabela embaixo: nenhuma some. Opção que espera por algo tem um cadeado no lugar do anel e, sob o nome, o que ela pede, como link (`CompareRow::needs`). O cabeçalho fica preso ao topo enquanto as linhas rolam | `figures::compare` |
| A10b | o que se pode fazer sobre um problema, com o comando em outra pasta | uma linha por resposta: estado, resposta, número de hoje, em quanto tempo vale, link; efeito e custo abrem na linha, uma por vez, sem mudar as colunas (K9) | `Choices` |
| A11 | dado que não existe | travessão (`figures::NONE`) e nenhuma barra; zero é zero e ocupa lugar na escala | todos |
| A12 | série sem anos guardados | o gráfico some; não se desenha linha de zeros | `Trend` |

## B. Texto

| # | Quando | Então | Componente |
|---|---|---|---|
| B1 | um indicador aparece | de cara só rótulo, número e unidade | `Stat`, `stat_row` |
| B2 | um bloco precisa de ajuda | no máximo uma linha curta por bloco | `small` |
| B3 | o texto explica conta, fonte, método ou definição | vai para a dica do rótulo, que ganha uma linha pontilhada | `noted`, ou o `tip` do componente |
| B4 | o valor é estimado, herdado de 1925 ou defasado | selo curto junto do valor, com a explicação na dica; o aviso nunca some | `seal` |
| B5 | o texto diz onde fazer uma ação | vira link ou botão, nunca frase | `link`, `warn_link`, `Button` |
| B6 | o texto só repete o rótulo | sai | |
| B7 | qualquer texto | existe nas duas línguas com o mesmo sentido | |
| B8 | o texto explica o que um botão vai fazer | é a dica do botão; texto fixo só para o estado de agora ou para um bloqueio, com a ação que resolve | `on_hover_text`, `tooltip_text` |

**Pendente em B3:** a dica abre com o mouse. Abrir pelo foco do teclado e pelo toque ainda não funciona em
toda tela.

## C. Mostrar e esconder

| # | Quando | Então | Componente |
|---|---|---|---|
| C1 | uma janela abre | resumo primeiro: até quatro números e um gráfico principal | `figures::summary` |
| C2 | o jogador quer o detalhe de um item | clique no item abre o detalhe dele (país → estado → classe ou prédio); voltar devolve filtro e rolagem | `clicks` das listas; o caminho de volta está **pendente** |
| C3 | existe tabela completa | fica atrás de "ver números" | `collapse` |
| C4 | lista passa de umas oito linhas | mostra as primeiras e recolhe o resto; nunca recolhe uma linha só | `figures::RankedBars` com `rest` |
| C5 | vários itens sem diferença (grupos indiferentes, classes iguais) | uma linha que abre ("8 grupos indiferentes") | `collapse` |
| C6 | um número de resumo aparece em barra ou painel | é link para a janela que o explica, na seção certa | `Stat` com `opens` |
| C7 | o número exato de cada marca de um gráfico | aparece ao passar o mouse, não em todas as marcas | `Bands`, `Trend` |

Na lista ordenada (A4, A5) o número fica escrito em cada linha: são poucas linhas e ele é o que se compara.
C7 vale para gráfico de muitas marcas.

## D. Ação e mapa

| # | Quando | Então |
|---|---|---|
| D1 | a mesma ação caberia em dois painéis | um painel faz, o outro leva por link |
| D2 | a ação escolhe estado, país, zona ou frente | também se faz no mapa ("escolher no mapa") e volta ao painel com a escolha |
| D3 | algo é selecionado no mapa | o selecionado tem realce visível; de longe o clique pega o país, de perto o estado |
| D4 | a decisão é rara | fica fora do fluxo comum (Agendas, menu ⋯) |
| D5 | a ação depende de outro país aceitar | mostra, antes de confirmar, a distância até o aceite; chance em % só quando a regra sorteia |
| D6 | uma tela tem muitas abas de assuntos diferentes | cada assunto é um ícone lateral com pasta própria |

## E. Teclas

| # | Quando | Então |
|---|---|---|
| E1 | sem Alt | nenhuma tecla desenhada na tela; a dica do mouse diz a tecla |
| E2 | depois do Alt | uma etiqueta por elemento, com a tecla que vale também sem o Alt |

## F. Estilo

| # | Regra |
|---|---|
| F1 | Papel e dossiê de meados do século. Cor, tamanho, espaço e raio só saem de `tokens` e `palette`; a tela não tem cor nem medida literal. Cor e tamanho de letra: garantidos por `tests/style_tokens.rs`. Espaço e largura literais: **pendente**. |
| F2 | Cor pela função. Identidade: `palette::SERIES`, em ordem fixa, no máximo cinco. Grandeza: uma cor só. Bom e ruim: cores reservadas, sempre com sinal, ícone ou rótulo. Texto nunca usa a cor da série. |
| F2b | O círculo da caneta vermelha é da página aberta (`page_tabs`) e, na faixa de métodos, do que o governo fixou (`methods::strip`); de nada mais. Filtro, modo e valor escolhidos têm sublinhado grosso em tinta comum (`segmented`). O que vai mal tem ícone e palavras em vermelho (`warn`; `warn_row` quando a linha inteira leva a ele), ou o sinal do número. |
| F3 | Ícone próprio, em gravura, primeiro. Foto só de domínio público ou CC0, com arquivo de fontes. |
| F4 | Inspiração de mecânica de outro jogo pode; o desenho dele não se copia. |
| F5 | Grupo de leis tem emblema (`areas::paint`): uma figura cheia, de uma tinta só, que se lê a 24 px, na linha dele na lista e em nenhum outro lugar. Não copia emblema que exista nem é símbolo político. O que se escolheu à esquerda não se repete no meio. Quadro vazio à espera de foto não entra. |
| F6 | Os métodos de produção de um prédio são uma faixa de símbolos (`methods::strip`), uma gravura cada, a mesma onde quer que o prédio apareça. A situação de cada um tem sinal além da cor: quadro cheio em uso, círculo vermelho fixado pelo governo, contorno disponível, cadeado sem a tecnologia, alarme com falta de insumo. Sob o cursor, ou com o teclado no símbolo, a dica diz se a troca compensa e que bens ela mexe; o clique abre a página do método, com faltas, preços, quem perde e o lucro um ano à frente. A escolha se faz na página, nunca no símbolo. |

As cinco cores de `SERIES` foram conferidas sobre o papel, nessa ordem: cada uma se separa da vizinha também
para quem não distingue vermelho de verde, e todas têm contraste de 3:1 com a folha.

## G. Componentes e manutenção

1. Todo componente das tabelas mora no `bf-ui-kit`, com teste de unidade e um exemplo na galeria.
2. A tela compõe componentes. Desenho direto em `screens/` só no que ainda não migrou e nos arquivos que
   desenham sobre o mapa.
3. Catraca (`crates/bf-client/tests/drawing_ratchet.rs`): conta o desenho direto e a cor literal em
   `screens/`; o número só cai, e quem o baixa grava o novo.
4. Todo PR de tela diz que regra (A1 a K15) cada bloco cumpre. Bloco que não cabe em nenhuma vira regra ou
   componente novo antes de entrar.
5. Migração aos poucos: cada mudança migra a tela que toca; não se reescreve uma tela só para migrar.
   O texto migrado segue B2 e B3 no mesmo PR: entre migrar como está e B2, vence B2.

## H. Navegação e tamanho

| # | Quando | Então | Componente |
|---|---|---|---|
| H1 | a janela mostra uma tela de dentro (detalhe, formulário, passo) | o título vira o caminho, "Agendas › Propor acordo"; a parte de cima é link e volta. Nenhuma linha solta de "← voltar" no corpo | `TitlePath` |
| H2 | há caminho no título | Esc volta um nível; no primeiro nível, fecha | `TitlePath` |
| H3 | a tela tem dois lados que se comparam ou se obrigam | duas colunas iguais, e só duas; o que obriga os dois fica numa faixa própria; cada linha diz o sujeito ("O Reino Unido defende a França") | **pendente** no kit; hoje só em `treaty_sheet` |
| H4 | há um catálogo de onde se tira coisa para pôr nos lados | é bandeja, não coluna: outro fundo, rótulo próprio, fora da grade dos lados | **pendente** no kit; hoje só em `treaty_sheet` |
| H5 | dois gestos fazem o mesmo com o mesmo objeto (clicar e arrastar) | o clique fica à vista, arrastar é o atalho. Não vale para o mapa (D2) | |
| H6 | a escolha já foi feita (país, alvo) | o seletor encolhe para uma linha com "trocar"; se o título já traz o escolhido, nem essa linha | `country_find::chosen` |
| H7 | a janela abre | largura e altura vêm da classe do conteúdo: estreita, média, larga ou mesa | `WindowSize` |
| H8 | o conteúdo passa da altura | rola o corpo; título, veredito e ação principal ficam à vista, e a parte fixa não passa de um terço da janela em 1280 × 720 | |
| H9 | dois controles são do mesmo passo (escolher pelo nome, escolher no mapa) | dividem a linha: o principal à esquerda, a alternativa à direita | `row2`, `country_find::row` |
| H10 | a tela está pronta | passa por duas críticas independentes sobre os prints; o que não valer se anota com o motivo | |
| H11 | a tela vai ser refeita | antes do código, um protótipo visual aprovado | |

## I. Montar, comparar e decidir

| # | Quando | Então |
|---|---|---|
| I1 | algo se arrasta | origem e destino ficam visíveis juntos, sem rolar; o que se arrasta tem pega, o alvo acende e o inválido diz por quê |
| I2 | um saldo pode ser negativo, passar do limiar ou ser vetado | régua de escala fixa, com o zero e o limiar rotulados e os rótulos fora do preenchimento; sem escala estável, só texto |
| I3 | há veto | não é ponto na régua: nomeia a cláusula e o objeto, com link para ela |
| I4 | a decisão do outro é determinística | distância até o aceite ("faltam US$ X"), nunca uma chance inventada |
| I5 | um valor é bom ou ruim | do ponto de vista de quem joga; o lado do outro vai em tinta neutra, com sinal |
| I6 | a tela é de montar (mesa, formulário) | no alto ficam o veredito e a ação, não o resumo de C1; o que o jogador está assinando nunca se recolhe: cabe em uma linha e abre um por vez |
| I7 | um valor aparece na tela | uma vez por papel; porcentagem diz a base e traz o equivalente em dinheiro |
| I8 | um botão é só ícone | só para ação universal (fechar, apagar); ícone igual repetido em toda linha de uma lista sai |
| I9 | uma opção não tem efeito hoje | fica desligada, com o motivo em uma frase; o texto do jogo não cita fase de desenvolvimento |
| I10 | não há nada ainda | uma linha e um alvo, não um painel |
| I11 | a tela tem estados diferentes | o teste de prints mostra todos no mesmo enquadramento: vazio, cheio, erro e o maior caso |

## J. Propor acordo: mesa de dois lados

Valem sobre A a I onde contradizem.

| # | Emenda | Fica assim |
|---|---|---|
| J1 | H3 | a linha diz verbo e objeto; o sujeito vem do cabeçalho da folha. No alvo de soltar e na faixa dos dois, o sujeito volta |
| J2 | I1 | a seleção que persiste fica no cabeçalho; o contorno é só do alvo real durante o arrasto |
| J3 | H5 | o destino do clique está à vista antes do clique ("Põe em: França dá") |
| J4 | H8 | na classe mesa vale um piso de linhas à vista (sete em 1280 × 720), não o teto de um terço. Contam só as linhas inteiras do corpo, sem a que o esmaecido cobre e sem o pé fixo |
| J5 | I2, I4, A9 | a régua nomeia o dono do saldo e traz o número escrito, com sinal e lado do limiar; "faltam" só quando chegar ao número basta |
| J6 | I3 | o veto oferece a ação que o desfaz; link só com a linha fora da vista. Veto sobre parte de um item composto: a ação declara o alcance inteiro e oferece a edição |
| J7 | I5 | o aceite do outro não é benefício de quem joga: conhecido só o aceite, tinta neutra. Coluna de valor com sinal diz de quem é a conta, mesmo sem a régua |
| J8 | A11 | três casos: dado que não existe (travessão), existe e não entra na conta (travessão com dica), vetado (a palavra) |
| J9 | I7 | o mesmo número não aparece em mais de dois papéis na mesma vista; a linha aberta troca o número do texto pelo controle |
| J10 | I9 | o motivo do desligado é o mesmo texto em toda resolução |
| J11 | I11 | os prints incluem o pior caso combinado: cheio, com erro e com linha aberta ao mesmo tempo |
| J12 | C3 | o que "ver números" abre não repete o que já está à vista |
| J13 | nova | trocar de aba, de pasta ou abrir detalhe não muda o tamanho nem o lugar da janela, nem a altura da área fixa: o controle continua sob o cursor. O que expande na área fixa abre por cima. Uma pasta aberta por vez: outra pasta, pela estante, pelo atalho ou por um link, toma o lugar da aberta; o ícone ou a tecla da aberta a fecha, e Esc também. O que se fazia na que saiu continua lá quando ela volta. Todas abrem com o mesmo meio e o mesmo topo, qualquer que seja a largura: o do espaço ao lado da estante, que fica sempre à vista e clicável, ou o da última pasta que o jogador arrastou ou redimensionou. A larga que não cabe ali é empurrada para dentro da tela, e a estreita seguinte volta ao lugar. Ao mudar de tamanho pela alça, a janela mantém a esquerda e o topo. A janela se move por tudo o que não é controle: o papel, a borda, as abas de página e a marca no alto, que com dois cliques a devolve ao lugar; pode sair em parte da tela, nunca do alcance nem por cima da estante; com 1040 de largura e a altura que a tela deixa, até 900. Leis e a mesa do acordo crescem para os dois lados até 1440, e a Pesquisa ocupa toda a largura ao lado da estante. Abrir uma pasta encerra a escolha no mapa e a lente de construção. Teste: `one_folder`. Na folha grande a letra e a linha crescem (`surface::roomy`) em vez de sobrar papel. Uma exceção: em tela alta (900 px ou mais) a pasta Governo tem a altura do que contém, até 900: o que se abre e se fecha nela move só o pé |
| J14 | nova | seleção e escala de desfecho não dividem cor: a escolha é tinta comum (F2b) |
| J15 | nova | texto de no mínimo 13 px em 1280 × 720. **Pendente**: nenhum teste mede |
| J16 | nova | o botão principal perde o destaque quando a previsão é recusa |

## K. Defesa: pasta de comando

Valem sobre A a J onde contradizem.

| # | Emenda | Fica assim |
|---|---|---|
| K1 | B1, C1, C3, I6, J12 | a pasta de comando admite faixa de medidores do país inteiro no alto e tabela aberta embaixo. Cada medidor tem ícone, nome, número e no máximo uma consequência curta; medida de 0 a 100 tem barra fina. O método fica na dica. Com um filtro ligado, o medidor que não o segue diz que é do país |
| K2 | C6 | o medidor inteiro é o link e leva à linha que explica o número, não só à aba. Uma seta à direita diz que leva a outro lugar; seta para baixo, que abre ali mesmo. Ele explica, não age: a ação fica no botão da linha |
| K3 | A11, J8 | dois casos novos. Não existe em paz: travessão com "só em guerra". Regra desligada na campanha: o medidor some, e a aba que perde todo o conteúdo some junto |
| K4 | B4 | "≈" só em estimativa do jogo. Recorte calculado por lei não leva "≈"; a base vai na dica. Número sem leitura no jogo não entra na tela. Padrão, escolha do jogador e o que de fato aconteceu têm nomes diferentes: "teto de 30 %" não é "comprou 30 %" |
| K5 | I7, J9 | a linha de baixo não repete o número em outra unidade, nem em outro lugar da mesma vista. Equivalente em dinheiro só para porcentagem financeira. Tendência diz o período ("tende a 39 %" só com a data ou o ritmo na dica; **pendente**) |
| K6 | F2, I5 | o alarme vai no item que passou do limiar, com o nome dele, e não na média que o contém; a média só fica vermelha quando ela mesma passa. No medidor do país só acende o item que pesa (1 % do efetivo ou mais), e o clique leva a ele. Com o pai fechado, o ícone e "pior N %" aparecem na linha do pai. O limiar está na dica |
| K7 | A2 | a barra da tabela tem pelo menos 6 px de altura e fica longe do link. Se a coluna não comporta uma barra que informe, ela some e fica o número. A8 não vale para coluna de tabela: valores iguais continuam, porque a linha que destoa se lê contra eles |
| K8 | H8, J4 | o total do país fica fixo no pé enquanto a tabela rola. Linha fora do total diz isso à vista, na própria linha |
| K9 | J13 | abrir linha ou trocar filtro não muda a largura das colunas nem a forma de escrever um valor que não mudou |
| K10 | J15 | o mínimo de corpo vale com espaçamento normal: apertar letra não conta |
| K11 | H1 | o passo dentro de uma aba (Dissolver, Encomendar) tem "‹ nome da aba" no lugar do filtro e se chama como o botão que o abre; o título da pasta não muda. Cada passo guarda a sua rolagem e abre no começo |
| K12 | A10, J9 | a seleção em lote diz quantos tipos estão marcados e mantém a marca ao trocar de filtro e ao recolher a linha. Marca fora da vista aparece junto do botão, com link até ela, e na linha do pai fechado; o botão final diz o alcance inteiro |
| K13 | J11 | os prints da pasta incluem, em 1280 × 720, filtro ligado, marca fora dele, fila e subtotal ao mesmo tempo |
| K14 | F1 | os medidores vão a duas filas quando uma cortaria nome ou número; nome cortado não é nome |
| K15 | A2, C4 | lista de bens: a barra é de uma medida só, e a outra é número ao lado, com o cabeçalho dizendo qual é qual |
| K16 | C3, I9 | um catálogo do que se pode pedir: todos os tipos à vista, por domínio, com o nome inteiro (quebra em duas linhas, nunca se corta). O que não se pode ter diz por quê e leva ao que o abre; "comprado fora" é uma marca numa coluna própria | `orders::Entry`, `orders::catalogue_head` |
| K17 | A10 | uma escada de gerações: a que o pedido recebe sob uma faixa grossa, a seguinte com o que muda e o sinal, as outras só pelo nome. A antiga que ainda está em serviço leva um link com verbo ao quadro da troca. Tipo de uma geração só não tem escada | `orders::ladder` |
| K18 | F2, K6 | um pedido em preparo: tipo e origem, quantidade, andamento ou motivo da parada, mês da entrega, cada um na sua coluna. O título conta os parados, também com a fila fechada | `orders::Queued`, `orders::queued_heads` |
| K19 | I6, H8 | o que limita ou atrasa um pedido fica ao lado dos números e nunca empurra o botão: tinta de perigo para o que corta, tinta comum para o atraso | `orders::notice` |
| K20 | nova | pasta da estante que fica vazia para a maioria dos países não tem lugar próprio: vira seção da pasta que trata do assunto, por último, e vazia mostra uma linha e o que se pode fazer. Seção que nasce fora da vista precisa de motivo para estar naquela pasta; a pequena que se usa toda hora sobe na própria pasta | `screens::debt`, `measure_folders` |
