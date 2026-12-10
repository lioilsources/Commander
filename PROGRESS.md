# PROGRESS

Postup podle `Prompts/01-COMMANDER_PLAN.md`, kapitola 14. Fáze končí dogfoodem, který dělá Ol1n;
další fáze začíná až po něm (pravidlo 0.4).

## Web olin.now
- [x] Stránka s 24 návrhy, podstránka „Jak se ovládá" (lioilsources/ol1n.now#111, 2026-12-01)
- [x] Odkazy na Discussions a `play:` s webovým demem (lioilsources/ol1n.now#113)

## F0 — Ověření rizik
- [ ] S1 tah mezi vlastními okny — čeká na tři systémy; F1 jede na záloze (vnořené odkladiště)
- [ ] S2 přichycená okna a připínáček — čeká (patří před F5)
- [x] S3 video libmpv v egui — změřeno na M2 (F6: pět přehrávačů 1080p30, 30 fps)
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
- [x] 15 `crates/web`, demo na https://lioilsources.github.io/Commander/
- [x] 16 `cargo xtask shots`

Testy: 51 řádků gramatiky (5.4 a 5.5), vlastnostní test operací se Zpět (200 případů),
7 UI testů s událostmi myši, perzistence bez nebezpečných hodnot.

Dogfood F1 (Ol1n): viz plán 14, F1.

## F2 — Skutečný disk (rozpracováno 2026-12-02, bez dogfoodu F1 na pokyn Ol1na)
- [x] `LocalPlace` jako zrcadlo s výpisy složek (`fs.rs`, `local.rs`, `platform::disk`)
- [x] operace podle kapitoly 9: předletová kontrola místa, konflikty, `.part`, čas změny a práva, chyba jedné položky nezastaví zbytek, pauza a zrušení
- [x] koš se Zpět (macOS NSFileManager, Linux a Windows `trash`)
- [x] sledování složek (`notify`), domovská složka a disky (`sysinfo`), skryté položky
- [x] chyby lidskou řečí (9.5) a Podrobnosti
- [x] plný přístup jako výchozí (rozhodnutí 2026-12-03); zkušební režim přes `--sandbox <složka>`
- [x] vlastnostní test operací a Zpět nad dočasnou složkou (M2)
- [x] totéž na Windows a Linuxu (CI, PR #2)
- [x] kopie 10 000 souborů a 20 GB, zrušení a vrácení (měření, `tests/big.rs`)
- [x] průběžné načítání Naplocho (vlastní vlákno, „Načteno 48 210…“)

Rozhodnutí: `docs/decisions/F2-disk.md`.

## F3 — Srovnat, Práva, Vlastník (2026-12-02)
- [x] plán srovnání nad dvěma výpisy (`core::sync`), náhled s čísly, Spustit a Zrušit, druhé potvrzení
- [x] Srovnat na disku i ve cvičném stromu, starší verze a mazání do koše, Zpět
- [x] „Všechno je stejné" hned po srovnání; vlastnostní test, že výchozí nastavení v cíli nic neztratí
- [x] náhled 2 × 20 000 souborů pod 10 s (0,14 s na M2)
- [x] Práva a Vlastník na disku jako úlohy se Zpět, pojistky systémových kořenů
- [ ] povýšení přes `pkexec` a `osascript` (vynecháno, platí věta o správci)
- [x] Windows: formulář Práv jen s „Jen pro čtení", Vlastník se nezobrazuje
- [ ] dogfood

Rozhodnutí: `docs/decisions/F3-sync.md`.

## F4 — Zabal a Rozbal (2026-12-02)
- [x] `platform::archive`: ZIP a TAR.GZ zápis; ZIP, 7Z, TAR, TAR.GZ, TAR.BZ2, TAR.XZ, `.gz`, `.bz2`, `.xz` čtení
- [x] poznání formátu podle obsahu, RAR a vícedílné archivy s větou
- [x] bezpečnost 6.12 se škodlivými vzorky (cesty ven, odkazy ven, bomby, zařízení, setuid, velikost písmen)
- [x] nový archiv a rozbalené položky jsou po dokončení označené; Zpět i s volbami koše
- [x] zrušení nenechá `.part` ani rozbalovací složku
- [x] 50 000 souborů tam a zpět dává shodný strom (ZIP 13,6 s, TAR.GZ 18,9 s)
- [x] archiv 10 GB: zabalit, rozbalit, zrušit v půlce bez zbytků (měření, `tests/big.rs`)
- [x] heslo k šifrovaným archivům (ZIP AES i ZipCrypto, 7Z), špatné heslo se zeptá znovu
- [ ] dogfood

Rozhodnutí: `docs/decisions/F4-archives.md`.

## F5 — Otevírání a okna (rozpracováno 2026-12-02)
- [x] Otevři podle 8.1: do pěti souborů každý zvlášť, od šesti jedna galerie, ostatní systému
- [x] prohlížeč obrázku: vepsání, kolečko, posun, šipky, otevřít v systému, celá obrazovka
- [x] otočení podle EXIF (test se vzorkem), náhledy s mezipamětí na disku
- [x] galerie 5 × 2, stránky, „zvlášť", klik přepíná označení ve zdrojové záložce
- [x] okna systému u hlavního okna: umístění, kaskáda, posun s hlavním oknem, přichycení, paměť polohy
- [x] „Zavřít všechna okna" ve frontě
- [ ] HEIC: test dekodérů na 200 fotkách z iPhonu (potřebuje Ol1novy fotky)
- [x] okna nad hlavním oknem, dokud je Commander aktivní; připnutá nad vším
- [ ] odkladiště jako samostatné okno (zůstává vnořené, viz rozhodnutí)
- [ ] dogfood

Rozhodnutí: `docs/decisions/F5-windows.md`.

## F6 — Video a zvuk (2026-12-03)
- [x] libmpv načítaný za běhu; bez něj video a zvuk převezme systém
- [x] okno videa a zvuku: přehrát/pauza, časová osa, hlasitost, ztlumit, připínáček, otevřít v systému, celá obrazovka
- [x] pravidlo zvuku: nové okno nahlas, ostatní ztlumené
- [x] S3 na M2: pět přehrávačů 1080p30, každý 30 fps
- [ ] S3 na Windows a Linuxu, připnuté okno nad cizí aplikací na všech systémech
- [x] první snímek videa v dlaždici galerie (mpv, v mezipaměti náhledů)
- [x] libmpv přibalený v balíčcích (LGPL build, F8)
- [ ] dogfood: pět videí, mkv/mov/mp4/webm

## F7 — Sdílené složky (2026-12-03)
- [x] S6: připojení systémem (záložní cesta z plánu), změřeno jen čtením na NASu
- [x] připojené sdílené složky v části SÍŤ (macOS `mount`, Linux `/proc/self/mounts`)
- [x] „+ Sdílená složka": `mount volume` (macOS), `gio mount` (Linux), `\\server\složka` (Windows)
- [x] koš `.commander-kos` v kořeni sdílené složky se Zpět, souhrn to říká
- [ ] Windows: přihlášení vlastním heslem (`WNetAddConnection2`, klíčenka)
- [x] výpadek spojení pozastaví kopírování („Čekám na spojení…“) a po návratu pokračuje
- [ ] dogfood: fotky na NAS, video z NAS, vypnout Wi-Fi uprostřed kopírování

## F8 — Balení a vydání (rozpracováno 2026-12-02)
- [x] `cargo xtask package`: DMG s univerzální binárkou (ověřeno na M2), zip pro Windows, AppImage x86_64 a aarch64
- [x] názvy podle pravidel olin.now (`commander-vX-macos.dmg`, `-windows-`, `.AppImage`)
- [x] `release.yml` na tag `v*`, podpis a notarizace jen s tajemstvími
- [x] ikona aplikace, `THIRD-PARTY-LICENSES.md` s kontrolou GPL v CI, odkazy na licence a nové verze v nastavení
- [ ] podpis a notarizace macOS (tajemství Developer ID)
- [x] LGPL libmpv v balíčcích (`libmpv.yml`, kontrola licencí, `--media-check`)
- [ ] podepsaný instalátor Windows
- [ ] čistý počítač každého systému
