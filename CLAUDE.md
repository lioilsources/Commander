# Commander

<!-- Max 80 lines. Public repo: no LAN IPs, home paths, IDs. -->

## Účel
Dvoupanelový správce souborů ovládaný tahem příkazů (Rust, egui/eframe přes glow) pro
Windows, macOS, Linux a webové demo (wasm32). Zadání: `Prompts/01-COMMANDER_PLAN.md`.

## Build a test
```
cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace   # gate
cargo run -p commander-app
cargo xtask demo      # web demo -> dist/web
cargo xtask shots     # deterministic screenshots
cargo xtask licenses  # THIRD-PARTY-LICENSES.md; fails on GPL (plan 12.9)
cargo xtask package   # DMG / zip / AppImage for this system -> dist/ (release.yml on tag v*)
```

## Mapa
- `crates/core` — model, gramatika tahu (`resolve`), `MemFs` (cvičná data i zrcadlo disku), úlohy (`job.rs`, `local.rs`), žurnál. Nezná ui ani platform.
- `crates/ui` — egui: panely, sloupce, řadič tahu, formuláře, odkladiště.
- `crates/platform` — disk: výpisy, koš s lístkem, sledování složek, vykonavatel úloh (`exec.rs`).
- `crates/app`, `crates/web` — binárky (nativní, wasm).
- `xtask/` — pomocné úlohy (žádné bash skripty).
- `data/` — `kinds.toml`, cvičný strom; `i18n/` — `cs.tsv`, `en.tsv`.
- `docs/decisions/` — rozhodnutí během stavby; `PROGRESS.md` — postup po fázích.

## Invarianty
- Plán `Prompts/01-COMMANDER_PLAN.md` se nepřepisuje; změny jdou do `Prompts/NN-COMMANDER_<TÉMA>_PLAN.md`.
- Kapitola 2 plánu (D1–D26) je závazná. Soubory se nikdy netáhnou (D8), žádné zkratky ani dvojklik (D3).
- Slovo „Norton" nikde (ochranná známka).
- `core` a `ui` se musí přeložit pro `wasm32-unknown-unknown`.
- Nebezpečná nastavení (6.2) se nikdy neukládají; `clear_one_shot` před každým zápisem.
- Tabulky 5.4/5.5 jsou testy gramatiky v `crates/core/tests/`.
- Texty UI jen přes katalogy `i18n/*.tsv`, oba jazyky najednou.
- Testy disku jen v dočasných složkách a s `FolderTrash`, nikdy uživatelův koš.
- Rust toolchain: když `cargo` není v PATH, je v `~/.rustup/toolchains/stable-*/bin`.

## Kam dál
`PROGRESS.md`, `docs/decisions/`, `Prompts/`.
