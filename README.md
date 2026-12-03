# Commander

Dvoupanelový správce souborů pro Windows, macOS a Linux, který se ovládá tahem myši.
Netáhnou se soubory, ale příkazy: soubory v jednom panelu označíš a příkaz (Kopie,
Přesun, Otevři, Odlož…) pustíš na cíl. Aplikace předem napíše, co se stane.

Pro začátečníky: žádné klávesové zkratky, žádný dvojklik, žádné Ctrl a Shift, žádná cesta
„nahoru". Všechno jde vrátit tlačítkem Zpět, mazání jde vždy do koše.

Stav: **staví se**. Hotové jsou fáze:

- F1: ovládání nad cvičnými soubory, nativně i jako [webové demo](https://lioilsources.github.io/Commander/);
- F2: skutečný disk;
- F3: Srovnat, Práva a Vlastník;
- F4: Zabal a Rozbal;
- první část F5: Otevři, prohlížeč obrázků a galerie.

Na skutečném disku aplikace zatím zapisuje jen do složky `CommanderTest` v domovské složce
(zkušební režim). Zadání je v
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
cargo xtask licenses                                 # seznam licencí knihoven, hlídá GPL
cargo xtask package                                  # balíček pro tento systém do dist/
```

Vydání: tag `v1.2.3` spustí `.github/workflows/release.yml`. Ten na každém systému postaví
balíček a přiloží ho k vydání na GitHubu:

- macOS: DMG s univerzální binárkou;
- Windows: zip;
- Linux: AppImage pro x86_64 a aarch64.

Balíčky obsahují libmpv bez GPL částí. Sestaví ho `.github/workflows/libmpv.yml`, které
zkontroluje licence všech přibalených knihoven a výsledek uloží do předvydání `libmpv-lgpl-…`.

Podpis a notarizace pro macOS proběhnou, jen když repo má tajemství `MACOS_CERT_P12`,
`MACOS_CERT_PASSWORD`, `MACOS_SIGN_IDENTITY`, `NOTARY_KEY`, `NOTARY_KEY_ID` a `NOTARY_ISSUER`.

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
(`assets/fonts/Inter-LICENSE.txt`). Licence použitých knihoven jsou v
[`THIRD-PARTY-LICENSES.md`](THIRD-PARTY-LICENSES.md).
