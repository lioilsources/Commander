# F2 — skutečný disk: rozhodnutí

1. **Zrcadlo místo asynchronního `Place`.** `MemFs` drží to, co panely ukazují. U skutečného disku
   ho plní výpisy složek (`Action::List` → `Intent::Listed`), nikdy odhad. Změny dělají úlohy
   (`job.rs`), které běží na pracovním vlákně (`platform::exec`) a vracejí průběh a výsledek jako
   intenty. Tok dat odpovídá 12.2; rozhraní `Place` z 10.1 se zavede, až bude potřeba druhé místo
   (SMB, F7).
2. **Konflikty řeší vykonavatel** podle nastavení předaného v úloze; vidí skutečný stav cíle.
3. **Zpět u kopie dává vytvořené položky do koše**, nemaže je natrvalo (D19: mazání jde vždy přes
   koš). Ostatní kroky podle 9.4. Předpoklady Zpět se ověřují přehráním kroků proti disku
   (`job::undo_steps_valid`); Zpět je šedé, když někdo soubory mezitím změnil.
4. **Koš:** macOS přes `NSFileManager trashItemAtURL:resultingItemURL:` (kvůli výsledné cestě),
   Linux a Windows přes knihovnu `trash` (obnova přes `os_limited::list` a `restore_all`). Testy
   používají `FolderTrash`, nikdy uživatelův koš.
5. **Pískoviště zůstává výchozí** i po pokynu pokračovat bez dogfoodu: bez přepínače aplikace
   zapisuje jen do `~/CommanderTest`. `--no-sandbox` dává plný přístup, `--sandbox <složka>`
   jiné pískoviště. Zbytek disku jde procházet, zápis mimo vrací „Zkušební režim: zapisovat jde
   jen do složky CommanderTest." Obrácení výchozího chování je rozhodnutí pro Ol1na.
6. **Archivy na disku** (Zabal, Rozbal) jsou do F4 šedé s větou „Tohle přijde později."; Srovnat,
   Práva a Vlastník do F3 jako v F1.
7. **Uložený stav** na disku ukládá cesty místo čísel položek (`node_paths`); po startu se cesty
   znovu najdou a co zmizelo, vypadne. Cvičná verze má vlastní databázi (`practice.sqlite`).
8. **Naplocho** čte strom jedním průchodem s limitem 200 000 souborů v hlavním vlákně. Průběžné
   načítání („Načteno 48 210…") je otevřené (F0 S4).
9. **Čas** na disku je skutečný (posun časového pásma z `date +%z` na unixech; Windows zatím UTC).
10. **Disky** z knihovny `sysinfo` každé 3 s: macOS `/Volumes/*`, Linux `/media`, `/run/media`, `/mnt`,
    Windows vše kromě systémového disku.

Ověřeno na M2 v dočasných složkách (`crates/platform/tests/disk.rs`): kopie s konflikty a slučováním
složek, nahrazení přes koš, přesun, koš, nová složka s pojmenováním, přejmenování, zrušení bez
`.part`, zachování času změny, pískoviště a vlastnostní test operací se Zpět (48 posloupností).

Neověřeno (patří dogfoodu F2): kopie 10 000 souborů a souboru 20 GB, vytažení USB disku, plný disk,
Windows a Linux.
