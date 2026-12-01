# F1 — rozhodnutí při stavbě jádra a UI

Co plán neříkal, nejjednodušší řešení, které neporušuje kapitolu 2 (pravidlo 0.5).

1. **`MemPlace` je synchronní `MemFs`.** Rozhraní `Place` z 10.1 je asynchronní a nese smysl až u
   skutečného disku. F1 pracuje nad stromem v paměti přímo; `Place` přijde s `LocalPlace` v F2.
2. **Řádek souboru jako cíl slovesa** (Kopie, Přesun, Srovnat) a Filtru, Naplocho, Nové složky a
   Hvězdy se bere jako plocha panelu. Tabulka 5.4 jmenuje jen řádek složky; minout o řádek by jinak
   vracelo nápovědu, i když uživatel míří „do panelu".
3. **Čas cvičných dat je pevný** (1. 12. 2026 14:32), aby data a filtry podle času vypadaly vždy
   stejně (snímky, testy, demo). Nová složka „Dnešní datum" proto dostane `2026-12-01`.
4. **Zpět ověřuje předpoklady přehráním na kopii stromu.** Statická kontrola selhávala u kroků,
   které na sebe navazují (sloučené složky). Zpět je šedé, když přehrání selže.
5. **Perzistence:** tabulky podle 12.5 plus `memfs` (cvičný strom) a `meta` (verze schématu).
   Cvičný strom se ukládá, aby košíky, záložky a Zpět po restartu ukazovaly na totéž. Demo na webu
   ukládá totéž do local storage.
6. **Otevři** po puštění jen napíše „V plné aplikaci se soubor otevře." (F1 bod 8). **Srovnat,
   Práva, Vlastník** jsou šedé a tah vrací „Tohle přijde později." (bod 9). Gramatika je pro ně
   hotová a testovaná, `phase_gate` je jen v UI vrstvě. Práva nad `MemFs` fungují i se Zpět.
7. **„+ Sdílená složka"** do F7 ukáže list „Sdílené složky přijdou později".
8. **Natírání:** vodorovný tah z řádku, který opustí panel dřív, než kurzor přejde na jiný řádek,
   neoznačí nic a ukáže jen větu „Soubory se netahají…" (dogfood F1: „nesmí se stát nic kromě věty").
9. **Ikony** jsou kreslené vektorově (`ui/icons.rs`), ne znaky písma: Inter ani vestavěná písma
   egui nemají všechny symboly.
10. **Písmo** Inter 4.1 (OFL) v `assets/fonts`, licence vedle. Velikost písma v nastavení mění
    zoom egui (0,9 / 1 / 1,15).
11. **Rozložení a řadič tahu jsou ruční** (vlastní obdélníky, vlastní zásahová mapa), ne widgety
    egui. Plán 12.4 chce vlastní stavový stroj; s ručním rozložením jsou cíle tahu a snímky
    deterministické.
12. **Formulář Zabal** zobrazuje formát jen jako text vybrané předvolby (ZIP / TAR.GZ); vlastnosti
    pod čarou jsou komprese, název, kam a koš (nejvýš 8 řádků, 6.1).
13. **Vlastník** nabízí ve cvičných datech pevný seznam (ja, rodina, staff). Ze systému až v F3.
