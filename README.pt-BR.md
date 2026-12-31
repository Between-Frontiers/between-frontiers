<img src="assets/brand/icon-256.png" alt="Entre Fronteiras" width="128">

# Entre Fronteiras

[English](README.md)

Entre Fronteiras (Between Frontiers) é um simulador político e econômico de grande estratégia que
vai de 1925 a 2025. Ele simula grupos populacionais, mercados de bens e um mapa-múndi de estados,
sobre uma engine de simulação determinística escrita para este projeto: a **Laplace-Schelling**.

O jogo é gratuito, e o código-fonte é público.

## Estado

Fase de projeto. Ainda não há versão jogável. A proposta de arquitetura está em
[docs/architecture.pt-BR.md](docs/architecture.pt-BR.md).

A wiki do jogo explica as decisões de desenho do autor e o que elas mudam para quem joga:
[docs/wiki](docs/wiki/README.md).

## Objetivos

- Simulação econômica e demográfica na menor granularidade que o desempenho permitir.
- Tempo de paz que vale a pena jogar: economia e política sustentam o jogo.
- Português do Brasil e inglês desde o primeiro dia.
- Linux e Windows desde o primeiro dia.
- Um benchmark noturno que simula os cem anos inteiros, confere o determinismo e acompanha o custo
  de cada sistema.

## Roteiro

0. Fundação: engine, mapa, localização, benchmark
1. Economia e mercado mundial
2. Pesquisa e maturidade tecnológica
3. Política nacional
4. Diplomacia e política internacional
5. Guerra
6. IA estratégica

## O nome da engine

Laplace, pelo demônio: dado o estado e as regras, o futuro é calculável. Thomas Schelling, pelos
micromotivos que viram macrocomportamento.

## Mods e contribuições

Fez um mod de qualidade de vida? Mande também como pull request: ele pode virar parte do jogo.
[CONTRIBUTING.pt-BR.md](CONTRIBUTING.pt-BR.md) diz como.

## Licença

O jogo tem [licença própria](LICENSE): qualquer pessoa pode jogar, ler e mudar o código para uso
próprio e fazer mods; só os criadores distribuem o jogo. Mod publicado tem de ter código aberto, e
os criadores podem integrá-lo ao jogo. Os commits anteriores a esta licença continuam sob a
AGPL-3.0-or-later.

Dados e textos do jogo estão sob
[CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/deed.pt-br).
Exceção: os arquivos derivados do HYDE estão sob
[CC BY-NC-SA 4.0](https://creativecommons.org/licenses/by-nc-sa/4.0/deed.pt-br) (uso não comercial);
a lista está em [`data/scenario/1925/LAND.md`](data/scenario/1925/LAND.md), "Licença do HYDE".

Os avisos de código de terceiros estão em [THIRD_PARTY.md](THIRD_PARTY.md).
