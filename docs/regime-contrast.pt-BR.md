# Vantagem do outro regime (chave `regime_contrast`: ligada no `play`, desligada no `rd1`)

Elo 2 do fio de 1929 a 1960: enquanto o mundo de mercado cai, a economia planificada de pé vira
exemplo para quem está sem saída. Regra em `crates/bf-sim/src/polity/contrast.rs`; movimento em
`data/politics/movements.ron` (`planned_economy`). Nenhum país é citado por nome e nenhuma data entra
na conta.

## A medida (indicador `regime_contrast`, de 0 a 1000)

- **Os dois lados.** Planificada é a economia em que o Estado tem 900 por mil ou mais da indústria
  (`foreign_stakes::PLANNED_OWNERSHIP`, o mesmo limiar da estatização); todas as outras são de
  mercado. Cada país olha a média do lado que não é o seu, pesada pelo PIB.
- **O que se compara.** O desemprego daqui menos o de lá, mais o crescimento do PIB por pessoa de lá
  menos o daqui. O crescimento é a média anual dos últimos três anos fechados, e a queda conta. Ir
  pior em um item desconta do outro.
- **Até onde a notícia chega.** O resultado é multiplicado pela parte das pessoas que a mídia alcança
  (chave `media`) ou, sem ela, pela parte que sabe ler.
- **Vale nos dois sentidos.** Uma economia planificada que vai pior que as de mercado também mede a
  vantagem delas. Nada lê esse lado ainda.
- Sem nenhum país do outro lado, a medida é zero. Só a metrópole é medida.

É um cálculo só: quem precisar do medo desse exemplo lê o mesmo número (`contrast::sides` e
`contrast::advantage`), não refaz a conta.

## O movimento

`planned_economy` pede a lei de economia planificada, um degrau de cada vez na escada da propriedade.
Recruta operários, qualificados, trabalhadores do campo e camponeses. Cresce onde o desemprego de quem
ele recruta **e** a vantagem do outro regime passam de 100 por mil; a mais fraca das duas dá o ritmo.
A crise sozinha não basta, e o exemplo sozinho também não. Quem ele recruta está em um ponto só:
`PoliticsSystem::recruits`.

**Valores de desenho:** os dois limiares, o crescimento (250 por mil ao ano com a causa inteira) e a
meia-vida (10 anos). A régua é o voto comunista alemão: 10,6 % em 1928, 13,1 % em 1930 e 16,9 % em
novembro de 1932.

## Com a chave desligada

O indicador fica sem medida e o movimento sai do catálogo: a política é a de antes.

## A prova, com a crise imposta

O jogo ainda não produz a crise de 1929 sozinho. A prova a impõe: de 1930 a 1933, todo mês somem 30 %
da poupança das famílias e do fundo de investimento nas economias de mercado. No par, somem também na
planificada. Perfil `play` com as duas chaves, três repetições; "apoio" é o pico do movimento de 1931
a 1937, em por mil de quem ele recruta; o desemprego também está em por mil.

| | Sem crise | Crise, URSS poupada | Crise, URSS também atingida |
|---|---|---|---|
| Desemprego médio de EUA, Alemanha, Reino Unido, França e Itália, 1933–34 | 74–78 | 470–471 | 486–491 |
| Apoio somado nos cinco | 0 | 685–722 | 128–130 |
| Apoio na Alemanha | 0 | 145–177 | 16–18 |
| PIB da URSS em 1933 (1929 = 100) | 117–119 | 112 | 43–45 |

Nenhum país além da URSS adota a economia planificada até 1940. **O que a prova não diz:** a crise
imposta é mais forte que a de 1929, e no par a URSS não fica parada, desaba. Nos EUA o apoio chega a
450, acima do alemão: o movimento só olha emprego, crescimento e alcance da notícia, sem o peso da
tradição política de cada país.

# O plano reinveste (chave `plan_reinvests`: ligada no `play`, desligada no `rd1`)

A lei de propriedade já diz quanto da indústria é do Estado (`state_ownership`) e quanto do lucro
dela vai ao Tesouro (`state_profit_to_treasury`). Sem esta chave, nada volta às obras: numa economia
planificada o lucro inteiro para no caixa do Tesouro, e o fundo que constrói seca.

- **A regra.** Do lucro que iria ao Tesouro, metade da parte `state_investment_share` fica no
  fundo de investimento (`polity::PLAN_RETURN`): 50 % na planificada, 30 % no capitalismo
  de Estado. Vale para qualquer lei de propriedade, sem limiar e sem nome de país; quanto mais o Estado
  investe, mais volta. A troca de lei entra aos poucos, com o resto do grupo (`rollout.ron`).
- **Por que assim.** Na URSS, o lucro ia ao orçamento e o orçamento pagava o investimento industrial a
  fundo perdido desde 1929 (*Soviet Financial System*, 1966, pp. 91–98). Era essa volta que faltava.
- **A régua da dose** é a taxa de investimento, não o PIB: o investimento fixo bruto soviético foi
  8,3 % do PNB em 1928, 16,5 % em 1937 e 15,2 % em 1940 (Bergson, 1961, p. 128, na tabela de Kudrov).
  Com 0, 30, 50, 70 e 100 % do lucro de volta na planificada, a média de 1937 e 1940 no perfil `play`
  (obras, máquinas e reparo, três repetições) foi 14,4, 15,2, 15,5, 16,2 e 17,1 %, contra 15,9 % da
  história: 50 e 70 % empatam, e ficou a menor.
  Com o código final a média é 15,8 % (15,5 a 16,0), o caixa do Tesouro nunca fica negativo e não há
  calote. A economia de 1928 já investe demais no jogo (perto de
  14 %), e isso a regra não corrige.
- **O que ela não faz.** O fundo continua escolhendo as obras pelo retorno. A prioridade do plano sem
  planta cheia e o orçamento frouxo são peças à parte (`late-industrialization.pt-BR.md`, parte 2,
  seção 4).
