# Como contribuir

*In English: [CONTRIBUTING.md](CONTRIBUTING.md)*

## Fez um mod de qualidade de vida? Mande como pull request

Se o seu mod deixa o jogo mais fácil de ler ou de usar, queremos vê-lo aqui. Publique-o para quem já
quiser usar e abra também um pull request: se ele entrar, todo jogador passa a ter a melhoria, você
recebe crédito e deixa de consertá-la sozinho a cada versão.

São bons candidatos:

- informação que falta numa tela, ou que está escondida;
- filtro, ordenação, busca, atalho de teclado, menos cliques para a mesma ação;
- texto mais claro, tradução, acessibilidade;
- conserto de defeito.

O que torna a entrada mais fácil:

- **um assunto por pull request.** Um mod com cinco melhorias vira cinco pedidos;
- **a simulação não muda.** Uma melhoria de tela deixa o resultado da partida igual;
- **textos em português e em inglês**, em `assets/i18n`. Se você só escreve um dos dois, diga no
  pedido;
- **um print** do antes e do depois, quando a tela muda.

Se a ideia for grande, abra uma issue antes de escrever o código.

## O que dificilmente entra

- **Conversões totais.** São bem-vindas como mods, mas provavelmente nunca farão parte do jogo: manter
  outro cenário inteiro funcionando a cada versão dá trabalho demais.
- **Mudanças nos pesos ou nas regras da simulação** sem medida. Elas são comparadas com a história em
  partidas de 100 anos; abra uma issue primeiro.

Os criadores decidem o que entra, também a pedido da comunidade. Um pedido recusado continua podendo
ser um mod.

## Antes de abrir

```bash
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

O CI roda os mesmos comandos em Linux e Windows. Os princípios das telas estão em
[`docs/design-rules.pt-BR.md`](docs/design-rules.pt-BR.md).

## Licença

O que você envia continua seu. Ao enviar, você dá aos criadores a licença da seção 4(c) da
[licença do jogo](LICENSE), para integrar e distribuir a contribuição. Mande só o que é seu ou o que
pode ser publicado nessas condições, e diga a origem do material de terceiros.
