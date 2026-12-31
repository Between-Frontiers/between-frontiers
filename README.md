<img src="assets/brand/icon-256.png" alt="Between Frontiers" width="128">

# Between Frontiers

[Português](README.pt-BR.md)

Between Frontiers is a political and economic grand strategy simulator running from 1925 to 2025.
It simulates population groups, goods markets and a world map of states, on a deterministic
simulation engine written for this project: **Laplace-Schelling**.

The game is free, and its source code is public.

## Status

Design stage. There is no playable build yet. The architecture proposal is in
[docs/architecture.pt-BR.md](docs/architecture.pt-BR.md) (Portuguese).

The game wiki, in Brazilian Portuguese, explains the author's design decisions and what they
change for the player: [docs/wiki](docs/wiki/README.md).

## Goals

- An economic and demographic simulation as fine-grained as performance allows.
- Peace time that is worth playing: economy and politics carry the game.
- Brazilian Portuguese and English from the first day.
- Linux and Windows from the first day.
- A nightly benchmark that simulates the full hundred years, checks determinism and tracks the
  cost of every system.

## Roadmap

0. Foundation: engine, map, localization, benchmark
1. Economy and the world market
2. Research and technology maturity
3. National politics
4. Diplomacy and international politics
5. War
6. Strategic AI

## The name of the engine

Laplace, for the demon: given the state and the rules, the future can be computed. Thomas
Schelling, for micromotives that turn into macrobehavior.

## Mods and contributions

Made a quality-of-life mod? Send it as a pull request as well: it may become part of the game.
[CONTRIBUTING.md](CONTRIBUTING.md) says how.

## License

The game is under its [own licence](LICENSE): anyone may play it, read and change the code for their
own use, and make mods; only the creators distribute the game. A published mod has to be open
source, and the creators may integrate it into the game. Commits before this licence stay under the
AGPL-3.0-or-later.

Game data and text are licensed under
[CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/).
Exception: the files derived from HYDE are licensed under
[CC BY-NC-SA 4.0](https://creativecommons.org/licenses/by-nc-sa/4.0/) (non-commercial use); the
list is in [`data/scenario/1925/LAND.md`](data/scenario/1925/LAND.md), "Licença do HYDE".

Third-party notices are in [THIRD_PARTY.md](THIRD_PARTY.md).
