# PROGRESS

Postup podle `Prompts/01-COMMANDER_PLAN.md`, kapitola 14. Fáze končí dogfoodem, který dělá Ol1n;
další fáze začíná až po něm (pravidlo 0.4).

## Web olin.now
- [x] Stránka s 24 návrhy, podstránka „Jak se ovládá" (lioilsources/ol1n.now#111, 2026-12-01)
- [ ] Odkazy na Discussions a `play:` s webovým demem — až bude veřejné repo a Pages

## F0 — Ověření rizik
- [ ] S1 tah mezi vlastními okny — čeká na tři systémy; F1 jede na záloze (vnořené odkladiště)
- [ ] S2 přichycená okna a připínáček — čeká (patří před F5)
- [ ] S3 video libmpv v egui — čeká (patří před F6)
- [x] S4 100 000 řádků a natírání, M2: p95 9,9 ms (`docs/decisions/F0-S4.md`); Windows a Linux změřit
- [x] S5 webové demo: wasm32 build, Chrome ok (`docs/decisions/F0-S5.md`); Firefox, Safari, dotyk změřit
- [ ] S6 SMB — čeká na NAS (patří před F7)

Souhrn: `Prompts/02-COMMANDER_F0_PLAN.md`.

## F1 — Kostra a gramatika nad cvičnými daty (hotovo 2026-12-01, čeká na dogfood)
- [x] 1 workspace, CI (`.github/workflows/ci.yml`), `xtask`, katalogy textů cs/en, motiv, písmo Inter
- [x] 2 `MemPlace` (`MemFs`) se cvičným stromem (`core/sample.rs`)
- [x] 3 rozložení 4.1, panely, záložky, řádek místa, řazení
- [x] 4 označování 5.6 včetně natírání a věty při tahu souboru
- [x] 5 řadič tahu, `resolve`, rozsvícení cílů, duch s větou, nápovědy
- [x] 6 čipy se dvěma řádky, formuláře, předvolby, pojistky 6.2, tabulka `action_settings`
- [x] 7 nástroje Filtr, Stejný typ, Naplocho, Hvězda, Odlož, Nová složka, Přejmenovat, Koš, Zabal, Rozbal
- [x] 8 Otevři jen s větou „V plné aplikaci se soubor otevře."
- [x] 9 Srovnat, Práva, Vlastník šedé s větou „Tohle přijde později."
- [x] 10 Kopie a Přesun, konflikty 9.2, fronta, žurnál, Zpět
- [x] 11 odkladiště jako vnořené okno, košíky, přetažení do panelu a zpět, historie
- [x] 12 navigace 4.2 a sloupce míst 4.3
- [x] 13 perzistence SQLite, obnova záložek
- [x] 14 ukázka při prvním spuštění
- [x] 15 `crates/web` (demo; nasazení na Pages v CI po vzniku repa)
- [x] 16 `cargo xtask shots`

Testy: 51 řádků gramatiky (5.4 a 5.5), vlastnostní test operací se Zpět (200 případů),
7 UI testů s událostmi myši, perzistence bez nebezpečných hodnot.

Dogfood F1 (Ol1n): viz plán 14, F1.

## F2 až F8
- [ ] čeká na dogfood F1
