# Vantagem do outro regime (chave `regime_contrast`, desligada)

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
