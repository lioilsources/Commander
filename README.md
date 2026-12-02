# Commander

Dvoupanelový správce souborů pro Windows, macOS a Linux, který se ovládá tahem myši.
Netáhnou se soubory, ale příkazy: soubory v jednom panelu označíš a příkaz (Kopie,
Přesun, Otevři, Odlož…) pustíš na cíl. Aplikace předem napíše, co se stane.

Pro začátečníky: žádné klávesové zkratky, žádný dvojklik, žádné Ctrl a Shift, žádná cesta
„nahoru". Všechno jde vrátit tlačítkem Zpět, mazání jde vždy do koše.

Stav: **staví se**. Hotová je fáze F1 (celé ovládání nad cvičnými soubory, nativně i jako
[webové demo](https://lioilsources.github.io/Commander/)) a rozpracovaná F2: skutečný disk,
zatím ve zkušebním režimu, kdy aplikace zapisuje jen do složky `CommanderTest` v domovské složce. Zadání je v
[`Prompts/01-COMMANDER_PLAN.md`](Prompts/01-COMMANDER_PLAN.md), postup v [`PROGRESS.md`](PROGRESS.md),
rozhodnutí v [`docs/decisions/`](docs/decisions/). Návrhy obrazovek jsou na
[olin.now/commander.html](https://olin.now/commander.html).

## Spuštění

Potřebuješ Rust (stable).

```
cargo run --release -p commander-app                 # skutečný disk, zápis jen do ~/CommanderTest
cargo run --release -p commander-app -- --practice   # cvičné soubory v paměti
cargo run --release -p commander-app -- --no-sandbox # skutečný disk bez omezení (opatrně)
cargo run --release -p commander-app -- --lang en    # anglicky
cargo test --workspace                               # testy
cargo xtask demo                                     # webové demo do dist/web
cargo xtask shots                                    # snímky pevných scén do run/shots
cargo xtask lint                                     # fmt, clippy, testy (gate)
```

Webové demo potřebuje `wasm-bindgen-cli` ve verzi 0.2.130
(`cargo install wasm-bindgen-cli --version 0.2.130`) a pak stačí složku `dist/web` vystavit
libovolným statickým serverem.

Na Linuxu potřebuje eframe knihovny X11 a OpenGL (na Ubuntu `libxkbcommon-dev libgl1-mesa-dev
libx11-dev libxcursor-dev libxrandr-dev libxi-dev`).

Nastavení, oblíbené, košíky a žurnál pro Zpět se ukládají do `commander.sqlite` (cvičná verze do
`practice.sqlite`) v konfigurační složce uživatele (`--data <složka>` je uloží jinam). Mazání jde
vždy do koše systému.

## Licence

Licence zdrojového kódu zatím není určená. Písmo Inter je pod licencí SIL Open Font License
(`assets/fonts/Inter-LICENSE.txt`).
