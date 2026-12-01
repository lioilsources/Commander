# Commander

Dvoupanelový správce souborů pro Windows, macOS a Linux, který se ovládá tahem myši.
Netáhnou se soubory, ale příkazy: soubory v jednom panelu označíš a příkaz (Kopie,
Přesun, Otevři, Odlož…) pustíš na cíl. Aplikace předem napíše, co se stane.

Pro začátečníky: žádné klávesové zkratky, žádný dvojklik, žádné Ctrl a Shift, žádná cesta
„nahoru". Všechno jde vrátit tlačítkem Zpět, mazání jde vždy do koše.

Stav: **staví se**. Zadání je v [`Prompts/01-COMMANDER_PLAN.md`](Prompts/01-COMMANDER_PLAN.md),
postup v [`PROGRESS.md`](PROGRESS.md), rozhodnutí v [`docs/decisions/`](docs/decisions/).
Návrhy obrazovek jsou na [olin.now/commander.html](https://olin.now/commander.html).

Nápady a připomínky patří do [Discussions](https://github.com/lioilsources/Commander/discussions).

## Spuštění

Potřebuješ Rust (stable).

```
cargo run -p commander-app        # nativní aplikace nad cvičnými daty
cargo test --workspace            # testy
cargo xtask demo                  # webové demo (wasm) do dist/web
```
