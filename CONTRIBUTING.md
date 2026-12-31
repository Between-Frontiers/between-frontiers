# Contributing

*Em português: [CONTRIBUTING.pt-BR.md](CONTRIBUTING.pt-BR.md)*

## Made a quality-of-life mod? Send it as a pull request

If your mod makes the game easier to read or to use, we want to see it here. Publish it for whoever
wants it now, and open a pull request as well: if it goes in, every player gets the improvement, you
are credited, and you no longer have to repair it alone at every version.

Good candidates:

- information a screen lacks, or hides;
- filters, sorting, search, keyboard shortcuts, fewer clicks for the same action;
- clearer text, translation, accessibility;
- bug fixes.

What makes it easier to accept:

- **one subject per pull request.** A mod with five improvements makes five requests;
- **the simulation does not change.** An improvement to a screen leaves the result of a game the same;
- **text in Portuguese and in English**, in `assets/i18n`. If you write only one of them, say so in the
  request;
- **a screenshot** of before and after, when a screen changes.

If the idea is large, open an issue before writing the code.

## What is unlikely to go in

- **Total conversions.** They are welcome as mods, but will probably never be part of the game: keeping
  a whole other scenario working at every version takes too much maintenance.
- **Changes to the weights or the rules of the simulation** without a measurement. They are compared
  with history in games of 100 years; open an issue first.

The creators decide what goes in, also at the community's request. A request that is turned down can
still be a mod.

## Before you open it

```bash
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

The CI runs the same commands on Linux and Windows. The principles of the screens are in
[`docs/design-rules.md`](docs/design-rules.md).

## Licence

What you send remains yours. By sending it you grant the creators the licence of section 4(c) of the
[game's licence](LICENSE), to integrate and distribute the contribution. Send only what is yours, or
what may be published on those terms, and state the origin of third-party material.
