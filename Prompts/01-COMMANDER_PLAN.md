# COMMANDER_PLAN.md — dvoupanelový správce souborů řízený tahem

Verze 5 · 2026-12-01 · zadání pro Opus (Claude Code) · pracovní název **Commander**

Tento soubor je úplné zadání nové aplikace. Je psaný tak, aby se při stavbě nemuselo nic
vymýšlet. Kde něco chybí, platí pravidlo z kapitoly 0. Patří do složky `Prompts/` v repu
aplikace (pracovně `lioilsources/Commander`).

Verze 5 nahrazuje verze 1 až 4 a přírůstek `COMMANDER_ACTIONS_PLAN.md`. Do repa patří jen
tento soubor. Proti verzi 1 se změnilo sedm věcí:

1. Každá akce má předvolby, které se nastavují před tahem (6.1).
2. Přibyly akce Zabal a Rozbal (6.11, 6.12).
3. **Soubory se netáhnou vůbec.** Otevírá je příkaz Otevři (kapitola 8).
4. Odkladiště je samostatné okno a plní se příkazem Odlož (kapitola 7).
5. Upload do prohlížeče se z první verze vypustil (kapitola 17).
6. Místa jsou ve sloupcích po stranách panelů a všechny příkazy v jednom sloupci uprostřed
   (4.1).
7. Navigace nemá cestu nahoru. Každá záložka má kořen a zpátky vede jen šipka zpět (4.2).

Stránku na olin.now řeší samostatný plán `COMMANDER_WEB_PLAN.md` (verze 5) pro repo
`ol1n.now`.

---

## 0. Jak s plánem pracovat

1. **Od začátku stavby se plán nepřepisuje.** Změny zadání a výsledky ověřování se zapisují
   do nových přírůstkových souborů vedle něj (`Prompts/NN-COMMANDER_<TÉMA>_PLAN.md`). Tento
   soubor zůstává tak, jak je.
2. **Rozhodnutí během stavby** jdou do `docs/decisions/<fáze>-<téma>.md`: co se zkoušelo,
   čísla, co se zvolilo a proč.
3. **Postup** se vede v `PROGRESS.md` v kořeni repa: seznam úkolů po fázích se
   zaškrtávátky, u hotové fáze datum.
4. **Pořadí fází je závazné.** Každá fáze končí seznamem „Dogfood". Další fáze začíná, až
   ho Ol1n projde.
5. **Když plán něco neříká:** zvol nejjednodušší řešení, které neporuší kapitolu 2, a zapiš
   ho do `docs/decisions/`. Když by řešení kapitolu 2 porušilo, zastav se a zeptej se.
6. **Názvy knihoven a funkcí** v plánu jsou ověřené k 1. 12. 2026 podle dokumentace, ne
   překladem. Verze se hýbou. Před použitím si vždy přečti dokumentaci aktuální stabilní
   verze.
7. **Jazyky:** texty v aplikaci česky a anglicky od první fáze. Kód, komentáře a commity
   anglicky.
8. **Název:** „Commander" je pracovní. Slovo „Norton" se nesmí objevit v aplikaci, na webu
   ani v názvech souborů (ochranná známka). Barvy jsou volné.
9. **Bez bash skriptů.** Pomocné úlohy se píšou v Rustu jako `cargo xtask <úloha>`, aby
   běžely stejně na všech třech systémech.

---

## 1. Co stavíme

Správce souborů se dvěma panely vedle sebe pro Linux, macOS a Windows. Ovládá se
**tahem myši**: uživatel nebere soubory, bere *příkazy* a pouští je na panely a na soubory.

Čím se liší od existujících dvoupanelových správců (Total Commander, Commander One, Files,
Nimble Commander a dalších): ty jsou klávesnicové a pro pokročilé. Tenhle je pro
**začátečníky** a nemá jedinou klávesovou zkratku. Soubory se v něm vůbec netáhnou, takže
je nejde omylem upustit jinam.

Tři věci, které má uživatel umět po první minutě:

1. Kliknutím nebo filtrem **označím** soubory v jednom panelu.
2. Příkaz **Kopie** přetáhnu na druhý panel. Hotovo, dole je tlačítko Zpět.
3. Příkaz **Otevři** pustím na soubor a ten se otevře.

---

## 2. Závazná rozhodnutí

Vzešla z ladění zadání s Ol1nem. Nemění se bez nového přírůstkového plánu. Volbu knihovny
`egui` v D2 a body D4, D5, D19 a D20 navrhl plán a Ol1n je nerozporoval. Ostatní rozhodl
výslovně.

| ID | Rozhodnutí |
|---|---|
| D1 | Platformy: Linux, macOS, Windows. Jedna kódová báze. |
| D2 | Jazyk Rust pro jádro i UI, zobrazení akcelerované přes OpenGL. UI přes `egui`/`eframe` (`glow`). |
| D3 | Cílovka jsou začátečníci. Žádný terminál, git, hledání, klávesové zkratky, dvojklik ani klik s Ctrl/Shift/Alt/Cmd. |
| D4 | Jednoduchý klik levým tlačítkem je povolený (přepínače, vstup do složky, tlačítka). |
| D5 | Klávesnice slouží jen k psaní do textových polí (název, adresa, heslo). |
| D6 | Dva hlavní panely se záložkami. U vnějšího okraje každého je sloupec míst, mezi panely jeden sloupec se všemi příkazy. Odkladiště je samostatné přichycené okno; dokud se nepoužije, není vidět. |
| D7 | Táhnou se **příkazy**, ne soubory. Sloveso puštěné na panel pracuje s tím, co je označené v **druhém** hlavním panelu. Nástroj působí tam, kam se pustí. |
| D8 | Soubor se netáhne nikdy: ani do druhého panelu, ani ven z okna, ani do odkladiště. |
| D9 | Odkladiště drží jen odkazy a plní se příkazem **Odlož**. Košík se před použitím přetáhne do hlavního panelu, kde je záložkou jako každá jiná. Žádné zvláštní „akce z odkladiště". |
| D10 | Otevírá příkaz **Otevři**, bez nastavení. Obrázky, video a zvuk zobrazuje Commander sám: do pěti souborů každý ve vlastním okně náhledu, šest a víc v jedné galerii po deseti s listováním. Ostatní soubory otevře výchozí aplikace systému. |
| D11 | Video oken může běžet libovolně mnoho. Každé má připínáček „navrchu nade vším". |
| D12 | Všechna okna aplikace (náhledy, galerie, videa, odkladiště) jsou přichycená k hlavnímu oknu a hýbou se s ním. Okna jiných aplikací, kterým Commander soubor předá, přichycená nejsou. |
| D13 | Soubory aplikaci tahem neopouštějí. Do jiných aplikací ani na plochu se nic nepřetahuje. Upload do prohlížeče v první verzi není. |
| D14 | Místo hledání je nástroj **Naplocho** (soubory ze všech podsložek v jednom seznamu). |
| D15 | Síť jen přes sdílené složky (SMB). Žádný vlastní agent na cizím stroji. Sdílená složka je plnohodnotný panel a dá se dát do oblíbených. |
| D16 | Hlavní panely jsou modré jako klasické commandery. Jediný motiv, žádný světlý ani tmavý. |
| D17 | Příkaz **Srovnat** (obdoba rsync) mezi dvěma panely s bezpečným výchozím nastavením. |
| D18 | Klasické příkazy **Práva** (chmod) a **Vlastník** (chown) jako tažené nástroje. |
| D19 | Všechno jde vrátit tlačítkem Zpět. Mazání jde vždy přes koš. |
| D20 | Žádná telemetrie, žádné reklamy, žádné účty. |
| D21 | Každá tažená akce má rozbalovací formulář s vlastnostmi a předvolbami. Nastavuje se **před** tažením. |
| D22 | Akce **Zabal** a **Rozbal**. |
| D23 | Po puštění akce se už nic nevybírá. Výjimky jsou jen ty z 6.3. |
| D24 | Galerie a odkladiště jsou dvě různá okna a nemíchají se. |
| D25 | Navigace nemá cestu nahoru. Každá záložka má kořen (oblíbená složka, disk, sdílená složka), nad který se jít nedá. Zpátky vede jen šipka zpět. Žádné „..", žádné tlačítko „nahoru", žádná klikací cesta. |
| D26 | Oblíbené jsou Domů a složky, které si uživatel přidá sám: hvězdičkou v panelu, příkazem Hvězda nebo vložením cesty. Systémové složky se samy nenabízejí. |

---

## 3. Co v produktu není

Nestaví se a nenavrhuje se pro to nic dopředu, pokud to kapitola 17 neuvádí jako pozdější
přírůstek.

- Hledání podle názvu nebo obsahu.
- Klávesové zkratky, funkční klávesy, příkazová paleta.
- Dvojklik, pravé tlačítko s kontextovým menu, klik s modifikátorem.
- Tažení souborů: mezi panely, ven z okna, na plochu.
- Terminál, git, vývojářské nástroje.
- Vlastní agent pro síť, SFTP, FTP, WebDAV, cloudová úložiště.
- Předávání souborů jiným aplikacím tahem a upload do prohlížeče.
- Cesta nahoru: řádek „..", tlačítko „nahoru" ani klikací cesta (4.2).
- Světlý a tmavý motiv, vlastní barvy.
- Uživatelské skripty a pluginy.

---

## 4. Okno a navigace

### 4.1 Rozložení

```
+-------------+--------------------------+------------------------+--------------------------+-------------+
| OBLÍBENÉ    | [Stažené] [Projekty] [+] |      MEZI PANELY       | [2026] [Externí] [+]     | OBLÍBENÉ    |
|  Domů       | ★ Stažené            [<] | Kopie       Přesun     | ☆ Fotky › 2026       [<] |  Domů       |
| [Stažené]   | [Obrázky x] Označeno 2   | Srovnat                | [čipy filtrů]            |  Stažené    |
|  Fotky      |--------------------------|                        |--------------------------| [Fotky]     |
|  Projekty   | [ ] Faktury       složka |  NA SOUBOR NEBO PANEL  | [ ] Léto          složka |  Projekty   |
|  + Přidat   | [x] IMG_2041.jpg  3,1 MB | Otevři      Odlož      | [ ] Podzim        složka |  + Přidat   |
| DISKY       | [x] IMG_2042.jpg  2,8 MB | Filtr       Stejný typ | [ ] IMG_1988.jpg  2,9 MB | DISKY       |
|  USB disk   | [ ] dovolena.mp4  1,4 GB | Naplocho    Hvězda     |                          |  USB disk   |
| SÍŤ         | [ ] smlouva.pdf   220 kB | Nová složka Přejmenovat|                          | SÍŤ         |
|  Síťový disk|                          | Zabal       Rozbal     |                          |  Síťový disk|
|  + Sdílená  |                          | Koš         Více       |                          |  + Sdílená  |
+-------------+--------------------------+------------------------+--------------------------+-------------+
| FRONTA  Kopíruji 12/340 · 1,2 z 4,8 GB · zbývá 2 min [Pauza][Zrušit]                          [Zpět] [⚙] |
+----------------------------------------------------------------------------------------------------------+
```

Zleva doprava:

1. **Sloupec míst levého panelu** (148 bodů): Oblíbené, Disky, Síť (4.3).
2. **Levý panel.**
3. **Sloupec příkazů** (268 bodů) se všemi taženými akcemi. Nahoře je skupina „Mezi
   panely" (Kopie, Přesun, Srovnat), pod ní skupina „Na soubor nebo panel" (ostatní). Čipy
   jsou po dvou vedle sebe. Čip má název a pod ním shrnutí svého nastavení (6.1).
4. **Pravý panel.** Stejný jako levý, není zrcadlový.
5. **Sloupec míst pravého panelu.** Ukazuje tentýž seznam jako levý.

Dole přes celou šířku je **fronta**: běžící operace, poslední dokončená s tlačítkem Zpět a
vpravo ozubené kolo nastavení. Klik na frontu rozbalí historii operací.

**Panel** má shora:

1. záložky s plusem,
2. řádek místa: hvězdička, cesta od kořene záložky jako popisek a vpravo šipka zpět,
3. řádek čipů filtrů s počitadlem označených,
4. záhlaví sloupců (název, velikost, změněno),
5. seznam. Výchozí řazení: složky první, pak podle názvu přirozeně (`IMG_2` před `IMG_10`)
   a podle pravidel jazyka.

Odkladiště v hlavním okně není. Je to samostatné okno (kapitola 7).

Šířku panelů mění tažení okraje sloupce příkazů. Nejmenší podporovaná velikost okna je
1180 × 680 bodů.

### 4.2 Navigace bez cesty nahoru

Začátečník se nesmí ocitnout ve složce, kterou nezná a do které sám nevešel.

- Každá záložka má **kořen**: místo, ze kterého se do ní vstoupilo (oblíbená složka, disk
  nebo sdílená složka). Nad kořen se jít nedá.
- **Dolů** se jde klikem na složku.
- **Zpátky** vede jen šipka zpět v řádku místa. Vrátí předchozí místo v historii záložky
  včetně tehdejšího označení. Když je historie prázdná, je šedá.
- Seznam nemá řádek „.." ani „.". Žádné tlačítko „nahoru" neexistuje.
- Cesta v řádku místa je jen popisek („Stažené › Faktury › 2026"). Začíná názvem kořene,
  nedá se na ni klikat a nic se na ni nepouští.
- Jiný kořen se otevře jen přes sloupec míst (4.3). Šipka zpět pak vede i přes hranici
  kořenů, tam, odkud uživatel přišel.
- Nová záložka (plus) začíná na stejném místě a se stejným kořenem jako ta aktivní, s
  prázdnou historií.
- Při úplně prvním spuštění jsou oba panely v Domů.
- Šipka zpět je bez slova, aby se nepletla s tlačítkem Zpět ve frontě. To vrací operace,
  šipka vrací místo.

### 4.3 Místa a oblíbené

Sloupec míst má tři části:

| Část | Co v ní je |
|---|---|
| Oblíbené | Domů a složky, které si uživatel přidal. Po instalaci jen Domů. Systémové složky (Plocha, Dokumenty, Stažené a další) se samy nenabízejí. Na konci je „+ Přidat složku". |
| Disky | Připojené disky. Objevují se a mizí samy. Když není připojený žádný, část není vidět. |
| Síť | Sdílené složky (10.3) a na konci „+ Sdílená složka". |

Použití:

- **Klik na místo** ho otevře v sousedním panelu: aktivní záložka přejde do toho místa a to
  je jejím kořenem. Místo, které je kořenem aktivní záložky sousedního panelu, je
  zvýrazněné.
- **Tah místa** na plochu kteréhokoli panelu udělá totéž tam. Puštěné na plus v řadě
  záložek ho otevře v nové záložce.
- Oba sloupce ukazují stejný seznam. Liší se jen tím, kterému panelu patří klik.

Do oblíbených se přidává třemi způsoby:

1. **Hvězdička v řádku místa** panelu. Je to přepínač. Prázdná znamená, že aktuální složka
   v oblíbených není, a klik ji přidá. Plná znamená, že tam je, a klik ji odebere.
2. **Příkaz Hvězda** puštěný na řádek složky ji přidá bez vstupu do ní (6.8).
3. **„+ Přidat složku"** rozbalí pole pro cestu. Cesta se do něj vloží nebo napíše, ✓ ji
   přidá, ✗ pole zavře. `~` na začátku znamená domovskou složku. Když složka neexistuje
   nebo to složka není, pole zůstane otevřené s větou „Tahle složka neexistuje."

Další pravidla:

- Oblíbená se ve sloupci jmenuje podle složky. Dvě stejně pojmenované se rozliší
  nadřazenou složkou v závorce („2026 (Fotky)").
- Pořadí oblíbených se mění tahem ve sloupci.
- Odebrat jde hvězdičkou nebo příkazem Koš puštěným na čip. Složky se to nedotkne.
- Domů a disky odebrat nejdou.
- Oblíbená složka, která zmizela (smazaná, odpojený disk), je šedá a klik ukáže větu
  „Tahle složka teď není dostupná."

---

## 5. Gramatika tahu

Tohle je jádro produktu. Implementuje se jako čistá funkce s úplnou tabulkou testů
(kapitola 12.3).

### 5.1 Tři pravidla

1. **Táhnou se příkazy, ne soubory.** Soubory se jen označují (5.6). Tah po řádcích
   označuje, nikdy nic nepřenáší.
2. **Sloveso pusť na cíl.** Sloveso (Kopie, Přesun, Srovnat) puštěné na panel vezme to, co
   je označené v *druhém* hlavním panelu, a provede se s tím do místa puštění.
3. **Nástroj pusť na to, s čím má pracovat.** Nástroj (Otevři, Filtr, Odlož, Koš a další)
   působí tam, kam ho pustíš: na řádku s tím řádkem, na ploše panelu s tím, co je v tom
   panelu označené.

Odkladiště k pravidlům nic nepřidává. Košík je záložka: přetažený do panelu se chová jako
každá jiná záložka a platí pro něj pravidla 2 a 3 (kapitola 7).

### 5.2 Co se dá chytit

| Zdroj | Kde je | Poznámka |
|---|---|---|
| Příkaz (sloveso nebo nástroj) | sloupec příkazů mezi panely | jedna sada pro oba panely |
| Místo | sloupec míst | oblíbená složka, disk, sdílená složka |
| Záložka | řada záložek panelu nebo okna odkladiště | záložka košíku je záložka jako každá jiná |
| Čip filtru | řádek čipů v panelu | |
| Okraj sloupce příkazů | mezi panely | mění šířku panelů |

Řádky seznamu ani dlaždice galerie chytit nejdou. Tah po řádcích označuje (5.6).

### 5.3 Kam se dá pustit

| Cíl | Význam |
|---|---|
| Plocha seznamu panelu | aktuální složka té záložky; pro nástroje to, co je v ní označené |
| Řádek složky | ta složka |
| Řádek souboru | ten soubor |
| Záložka panelu | složka té záložky |
| Řada záložek panelu | místo pro přetahovanou záložku |
| Plus v řadě záložek | nová záložka |
| Sloupec míst | nové pořadí přetahované oblíbené |
| Čip ve sloupci míst | to místo (jen pro Koš) |
| Okno odkladiště | jen pro záložku košíku |
| Cokoli jiného | nic se nestane, zobrazí se věta nápovědy |

### 5.4 Tabulka platných tahů

„Druhý panel" znamená druhý *hlavní* panel než ten, do kterého se pouští. „Označené" je
účinné označení podle 5.6.

**Hromadné nástroje** jsou Otevři, Odlož, Zabal, Rozbal, Koš, Práva a Vlastník. Na ploše
panelu pracují s označenými položkami toho panelu. Na řádku pracují s tím řádkem; je-li ten
řádek označený, pracují se všemi označenými položkami panelu. V tabulce je to zkráceno na
„řádek*".

| Co táhnu | Kam | Co se stane |
|---|---|---|
| Otevři | plocha panelu | Otevře označené položky toho panelu (kapitola 8). |
| Otevři | řádek* souboru | Otevře ten soubor. |
| Otevři | řádek* složky | Otevře soubory, které jsou přímo v té složce. |
| Filtr | plocha panelu | Přidá čip. Odpovídající položky v panelu jsou označené. |
| Filtr | řádek složky | Panel vstoupí do složky a filtr se použije tam. |
| Stejný typ | řádek souboru | Přidá čip pro příponu toho souboru. |
| Naplocho | plocha panelu | Panel ukáže soubory ze všech podsložek aktuální složky (čip Naplocho). |
| Naplocho | řádek složky | Panel vstoupí do složky a zobrazí ji naplocho. |
| Hvězda | řádek složky, záložka, plocha panelu | Přidá tu složku do oblíbených (6.8). |
| Odlož | plocha panelu | Označené položky toho panelu se přidají do košíku podle nastavení a ukáže se okno odkladiště. Není-li označené nic, okno se jen ukáže. |
| Odlož | řádek* | Přidá ten řádek do košíku a ukáže okno odkladiště. |
| Nová složka | plocha panelu | Vytvoří složku v aktuální složce. Název podle nastavení. |
| Nová složka | řádek složky | Vytvoří složku uvnitř té složky. |
| Přejmenovat | řádek | Otevře psaní názvu na řádku. |
| Zabal | plocha panelu | Označené položky toho panelu se zabalí do jednoho archivu podle nastavení. |
| Zabal | řádek* | Zabalí ten řádek. |
| Rozbal | plocha panelu | Označené archivy toho panelu se rozbalí podle nastavení. |
| Rozbal | řádek* archivu | Rozbalí ten archiv. |
| Koš | plocha panelu | Označené položky toho panelu jdou do koše. |
| Koš | řádek* | Do koše jde ten řádek. |
| Koš | plocha nebo řádek* v záložce košíku | Položky se z košíku jen vyřadí. Soubory zůstanou. |
| Koš | čip oblíbené nebo sdílené složky ve sloupci míst | Odebere čip. Složky ani souborů se to nedotkne. Domů a disky odebrat nejdou. |
| Práva, Vlastník | plocha panelu | Změní práva nebo vlastníka označených položek toho panelu podle nastavení (6.16). |
| Práva, Vlastník | řádek* | Změní je u toho řádku. |
| Kopie, Přesun | plocha panelu X | Označené z druhého panelu → aktuální složka X. |
| Kopie, Přesun | řádek složky nebo záložka v X | Označené z druhého panelu → ta složka. |
| Srovnat | plocha panelu X, řádek složky v X | Spočítá a ukáže náhled srovnání z druhého panelu do cíle (6.15). |
| Místo | plocha panelu | Aktivní záložka toho panelu přejde do toho místa; je jejím kořenem (4.2). |
| Místo | plus v řadě záložek | Otevře místo v nové záložce. |
| Oblíbená | jiná pozice ve sloupci míst | Změní pořadí oblíbených. |
| Záložka | řada záložek téhož panelu | Změní pořadí. |
| Záložka | řada záložek nebo plocha druhého panelu | Přesune záložku do druhého panelu. |
| Záložka košíku | řada záložek nebo plocha hlavního panelu | Košík se přesune do panelu jako záložka (7.3). |
| Záložka košíku | okno odkladiště | Košík se vrátí do okna odkladiště, nebo v něm změní pořadí. |
| Čip filtru | kamkoli mimo řádek čipů | Odebere filtr. |

\* Je-li řádek označený, platí pro všechny označené položky panelu.

Neplatné případy, které vrací jen nápovědu:

| Situace | Věta nápovědy |
|---|---|
| Sloveso, v druhém panelu není nic označené | „Nejdřív označ soubory v druhém panelu." |
| Sloveso, cíl je záložka košíku | „Košík není složka. Kopírovat a přesouvat jde jen do složky." |
| Sloveso, zdroj a cíl je stejná složka | „Soubory už v téhle složce jsou." |
| Přesun složky do sebe nebo do své podsložky | „Složku nejde přesunout do ní samé." |
| Srovnat, druhý panel je na záložce košíku | „Srovnat jde jen mezi dvěma složkami." |
| Cíl je jen pro čtení | „Sem se nedá zapisovat." |
| Hromadný nástroj na ploše panelu, nic není označené (kromě Odlož) | „Nejdřív označ soubory, nebo pusť příkaz přímo na soubor." |
| Otevři na prázdnou složku | „Ve složce není co otevřít." |
| Rozbal na ploše panelu, není označený žádný archiv | „Nejdřív označ archiv, nebo pusť Rozbal přímo na něj." |
| Rozbal puštěný na řádek, který není archiv | „Tohle není archiv." |
| Rozbal, mezi označenými jsou i soubory, které nejsou archivy | rozbalí se archivy, zbytek se přeskočí; souhrn ve frontě to říká |
| Rozbal, archiv RAR | „RAR zatím rozbalit neumím." |
| Zabal nebo Rozbal s volbou „Do druhého panelu" a tam nejde zapisovat | „Do druhého panelu se teď zapisovat nedá." |
| Naplocho, Nová složka, Přejmenovat, Zabal, Rozbal, Práva, Vlastník v záložce košíku | „Tohle jde jen ve složce, ne v košíku." |
| Odlož v záložce košíku | „Odkládá se ze složek. Tohle už v košíku je." |
| Vlastník bez vybraného uživatele i skupiny | „Nejdřív vyber uživatele nebo skupinu." |
| Místo puštěné na příkaz | „Přetáhni to do panelu." |
| Hvězda na složku, která v oblíbených už je | „Tahle složka už v oblíbených je." |
| Příkaz nebo místo puštěné na okno odkladiště | „Košík nejdřív přetáhni do panelu." |
| Běžná záložka puštěná na okno odkladiště | „Do odkladiště patří jen košíky. Soubory přidáš příkazem Odlož." |
| Přesun poslední záložky se složkou do druhého panelu | „V panelu musí zůstat aspoň jedna složka." |
| Záložka košíku puštěná mimo okna aplikace | „Košík přetáhni do panelu." |
| Tah po řádcích, který opustí panel do strany | „Soubory se netahají. Vezmi příkaz a pusť ho na cíl." |
| Jakákoli jiná kombinace | „Sem to pustit nejde." |

### 5.5 Kliky

| Klik na | Co udělá |
|---|---|
| řádek souboru (kdekoli) | přepne označení |
| řádek složky mimo zaškrtávátko | vstoupí do složky |
| zaškrtávátko u složky | přepne označení složky |
| šipku zpět v řádku místa | předchozí místo v historii záložky, včetně tehdejšího označení (4.2) |
| hvězdičku v řádku místa | přidá aktuální složku do oblíbených, nebo ji odebere (4.3) |
| místo ve sloupci míst | otevře ho v sousedním panelu (4.3) |
| „+ Přidat složku" | rozbalí pole pro cestu (4.3) |
| „+ Sdílená složka" | otevře list pro přidání sdílené složky (10.3) |
| záložku | přepne záložku |
| plus u záložek | nová záložka na stejném místě |
| křížek na záložce | zavře záložku (poslední záložku se složkou zavřít nejde); záložku košíku uloží do historie košíků |
| záhlaví sloupce | řazení podle sloupce, další klik obrátí směr |
| čip akce s nastavením | otevře formulář akce (6.1) |
| „Více" ve sloupci příkazů | rozbalí pokročilé nástroje (Práva, Vlastník) |
| křížek u počitadla označených | zruší označení |
| přepínač „jen označené" | skryje neoznačené řádky |
| křížek na čipu filtru | odebere filtr |
| Zpět ve frontě | vrátí poslední operaci |
| ozubené kolo ve frontě | otevře nastavení (11.4) |
| v okně odkladiště: plus | nový prázdný košík |
| v okně odkladiště: křížek na řádku | vyřadí položku z košíku |
| v okně odkladiště: Historie | ukáže uložené košíky; klik na jeden ho vrátí mezi záložky |
| v okně odkladiště: křížek okna | skryje okno, košíky zůstávají |
| dlaždici galerie | přepne označení té položky ve zdrojové záložce (8.4) |
| tlačítko „zvlášť" na dlaždici galerie | otevře položku zvlášť (8.4) |
| tlačítko „Otevřít v systému" v okně náhledu | předá soubor výchozí aplikaci systému a náhled zavře (8.2) |

Každý hlavní panel má vždy aspoň jednu záložku se složkou. Záložky košíků se do toho
nepočítají.

### 5.6 Označování

Řádek začíná **zaškrtávátkem** (28 bodů), které ukazuje, jestli je
označený.

- **Klik** na soubor přepne jeho označení. Složku označuje klik na její zaškrtávátko; klik
  jinam do řádku do složky vstoupí.
- **Tah po řádcích „natírá".** Začít jde kdekoli na řádku. Směr určí první řádek
  (neoznačený → označuje, označený → odznačuje) a platí pro všechny řádky, přes které tah
  projde. Seznam se u horního a dolního okraje sám posouvá.
- **Tah po řádcích nic nepřenáší.** Když kurzor při natírání opustí panel do strany,
  natírání skončí, označení zůstane a u kurzoru se ukáže věta „Soubory se netahají. Vezmi
  příkaz a pusť ho na cíl."
- Seznam se posouvá kolečkem, touchpadem a posuvníkem. Tah po řádcích ho neposouvá (posun
  tahem, který `egui` v posuvné oblasti nabízí, vypni).
- **Filtry** označují podle pravidla (6.5).

Účinné označení položky: ruční přepnutí má přednost. Kde ruční přepnutí není, rozhodují
čipy filtrů. Odebrání čipu ruční označení nemění.

Označení patří k záložce a místu. Vstup do jiné složky ho zahodí, šipka zpět ho vrátí.
Počitadlo ukazuje „Označeno 12 · 48 MB".

### 5.7 Nápověda při tahu

Od chvíle, kdy se něco chytí:

- Platné cíle se rozsvítí žlutým rámečkem. Neplatné zešednou.
- U kurzoru je „duch" s větou, co se stane při puštění tady, například „Zkopírovat 12
  souborů ze složky Stažené sem", „Otevřít dovolena.mp4", „Odložit 3 soubory do Košíku 1". U
  sloves věta vždy jmenuje zdrojovou složku a počet. U nástrojů jmenuje soubor, nebo počet
  označených.
- Věta jmenuje každou volbu akce, která není výchozí („…stejné názvy přeskočit"), a každou
  nebezpečnou (6.2).
- Nad neplatným cílem věta říká proč (tabulka v 5.4).
- Seznamy se při tahu u horního a dolního okraje samy posouvají.
- Najetí příkazem nad řádek složky ji **neotevírá**. Cílem je ten řádek.

Při prvním spuštění proběhne ukázka na cvičných datech ve třech krocích s animací: označ
soubory, pusť Kopii na druhý panel, pusť Otevři na soubor. Dá se přeskočit a znovu spustit
z nastavení.

### 5.8 Psaní

Textová pole: název při přejmenování a nové složce, vlastní název složky a archivu ve
formuláři akce, osmičkový zápis práv, heslo archivu, cesta k oblíbené
složce, adresa a přihlášení ke sdílené složce.
Každé pole má viditelná tlačítka ✓ a ✗. Enter a Escape v poli dělají totéž co ✓ a ✗; to je
úprava textu, ne zkratka.

---

## 6. Akce: nástroje a slovesa

Akce je cokoli, co se táhne ze sloupce příkazů mezi panely.

Sloupec příkazů má dvě skupiny čipů, v každé jsou čipy po dvou vedle sebe:

- **Mezi panely** (slovesa): Kopie, Přesun, Srovnat.
- **Na soubor nebo panel** (nástroje): **Otevři**, **Odlož**, Filtr, Stejný typ, Naplocho,
  Hvězda, Nová složka, Přejmenovat, Zabal, Rozbal, Koš a „Více", které rozbalí Práva a
  Vlastník.

Sloupec je široký 268 bodů. Čip je vysoký 48 bodů a má ikonu, název a pod ním shrnutí
nastavení, pokud nějaké má. Když se sloupec nevejde na výšku (typicky po rozbalení
„Více"), posouvá se kolečkem myši.

### 6.1 Čip, formulář a předvolby

Každá akce má nastavení. Uživatel ho změní kdykoli předem, tah pak nastavení jen použije.
Po puštění se nic dalšího nevybírá (výjimky 6.3).

Každá akce má jedno nastavení pro celou aplikaci. Poslední nastavení přežije restart.

- Čip má dva řádky: název akce a pod ním shrnutí nastavení (například „ZIP · běžná",
  „Ponechat obojí", „Doplnit", „Obrázky", „644 / 755"). Vpravo malá šipka ▾.
- **Klik** na čip otevře formulář přichycený k čipu. **Tah** za čip akci použije. Formulář
  se při začátku tahu zavře.
- Formulář má nahoře **předvolby** (jeden řádek na předvolbu, vybraná je označená) a pod
  nimi **vlastnosti** (přepínače, výběry, textová pole).
- Změna vlastnosti proti vybrané předvolbě přepne označení na „Vlastní".
- Formulář se zavírá klikem mimo něj nebo tlačítkem ✓. Změny platí hned, nic se
  nepotvrzuje.
- Akce bez vlastností formulář nemají a čip nemá šipku ani druhý řádek.
- Šířka formuláře 280 bodů, nejvýš 8 řádků vlastností. Co se nevejde, tam nepatří.

Vlastnosti a předvolby všech akcí. Výchozí hodnota je tučně. ⚠ označuje nebezpečnou volbu
(6.2).

| Akce | Vlastnosti | Předvolby |
|---|---|---|
| Otevři | žádné | |
| Filtr | druh, čas změny nebo velikost podle 6.5 | každá položka nabídky je předvolba; **Obrázky** |
| Stejný typ | žádné | |
| Naplocho | žádné | |
| Hvězda | žádné | |
| Odlož | Kam: **Do otevřeného košíku** / Do nového košíku (na jedno použití, 7.2) | dvě podle volby |
| Nová složka | Název: **Zeptat se** / Dnešní datum (`2026-12-01`) / Rok a měsíc (`2026-12`) / Vlastní text | čtyři podle názvu |
| Přejmenovat | žádné | |
| Zabal | viz 6.11 | **ZIP**, ZIP bez komprese, TAR.GZ |
| Rozbal | viz 6.12 | **Do vlastní složky**, Přímo sem |
| Koš | žádné | |
| Práva | předvolba z 6.16 nebo Vlastní (mřížka 3 × 3 a osmičkové pole); Včetně obsahu složek: **ne** / ano ⚠ | **Já měním, ostatní čtou**, Jen já, Skupina mění taky, Spustitelný, Vlastní |
| Vlastník | Uživatel: **beze změny** / výběr; Skupina: **beze změny** / výběr; Včetně obsahu složek: **ne** / ano ⚠ | žádné |
| Kopie | Když už tam soubor je: **Ponechat obojí** / Přeskočit / Nahradit ⚠ | tři podle volby |
| Přesun | totéž jako Kopie, vlastní nastavení | tři podle volby |
| Srovnat | viz 6.15 | **Doplnit**, Jen nové, Zrcadlo ⚠ |

### 6.2 Nebezpečné volby

Nebezpečná je volba, po které může něco zmizet nebo se přepsat. Nastavení se pamatuje, a
proto by taková volba při příštím použití překvapila. Platí pro ně tři pojistky:

1. **Platí na jedno použití.** Po puštění akce (provedené i zrušené) se nebezpečná volba
   sama vrátí na bezpečnou hodnotu. Do úložiště se nebezpečná hodnota nikdy nezapisuje.
2. **Je vidět na čipu.** Čip s nebezpečnou volbou má červený rámeček `#AA0000` a shrnutí
   ji jmenuje („Zrcadlo · maže").
3. **Je vidět při tahu.** Věta u kurzoru ji říká: „Srovnat sem obsah složky Fotky a
   smazat, co tu je navíc."

Seznam nebezpečných voleb: Nahradit (Kopie, Přesun, Rozbal), Smazat v cíli navíc a Přepsat
novější (Srovnat), Včetně obsahu složek (Práva, Vlastník), Originály po zabalení do koše
(Zabal), Archiv po rozbalení do koše (Rozbal).

Na jedno použití platí i volba „Do nového košíku" u Odlož. Nebezpečná není a čip kvůli ní
červený rámeček nemá.

### 6.3 Co zůstává po puštění

Jen to, co aplikace předem vědět nemůže, a potvrzení tam, kde hrozí škoda:

| Případ | Co se ukáže |
|---|---|
| Srovnat | Vždy náhled se spočítanými čísly a řádkem „Nastavení: …". Jen tlačítka Spustit a Zrušit, žádné přepínače. |
| Srovnat by mazalo víc než 20 položek nebo 10 % cíle | druhé potvrzení |
| Koš nad 50 položek nebo se složkou | souhrn (6.13) |
| Nová složka s volbou „Zeptat se", Přejmenovat | psaní názvu na řádku |
| Rozbal narazí na heslo | pole pro heslo |
| Vlastník potřebuje správce | systémový dialog |
| Přihlášení ke sdílené složce | list z 10.3 |

Kopie, Přesun, Zabal a Rozbal se spouštějí hned bez souhrnu, ať jsou jakkoli velké.
Nedostatek místa, cíl jen pro čtení a podobné jsou chyby podle 9.5, ne dotazy.

### 6.4 Otevři

Otevře soubory v oknech přichycených k hlavnímu oknu. Puštěný na řádek otevře ten soubor,
puštěný na plochu panelu otevře všechno, co je v něm označené. Nemá žádné nastavení.
Obrázky, video a zvuk zobrazí Commander sám: do pěti souborů každý ve vlastním okně
náhledu, šest a víc v jedné galerii. Ostatní soubory otevře výchozí aplikace systému.
Podrobnosti jsou v kapitole 8.

Je první mezi nástroji, protože je to nejčastější úkon a nahrazuje dvojklik.

### 6.5 Filtr

Formulář určí, který filtr se táhne. Nabídka:

- **Druh:** Obrázky, Videa, Hudba, Dokumenty, Archivy, Složky.
- **Čas změny:** Dnes, Tento týden, Tento rok, Starší než rok.
- **Velikost:** Velké (nad 100 MB), Obří (nad 1 GB).

Čipy se skládají: stejná skupina se sčítá (Obrázky nebo Videa), různé skupiny se násobí
(Obrázky a zároveň Starší než rok). Filtr označuje, neskrývá. Skrytí neoznačených zapíná
přepínač „jen označené".

Druhy podle přípon jsou v datovém souboru `kinds.toml` (bez ohledu na velikost písmen):

| Druh | Přípony |
|---|---|
| Obrázky | jpg jpeg png gif webp heic heif bmp tif tiff svg avif cr2 cr3 nef arw dng raf orf rw2 |
| Videa | mp4 mov mkv avi webm m4v wmv flv mpg mpeg 3gp ts |
| Hudba | mp3 flac wav m4a aac ogg opus wma aiff |
| Dokumenty | pdf doc docx xls xlsx ppt pptx odt ods odp txt rtf md csv epub |
| Archivy | zip rar 7z tar gz bz2 xz tgz |

### 6.6 Stejný typ

Puštěný na soubor přidá čip „.pdf" (přípona toho souboru). Nahrazuje psaní masky `*.pdf`.

### 6.7 Naplocho

Panel ukáže všechny soubory z aktuální složky a jejích podsložek v jednom seznamu. Složky
samotné se nezobrazují. Každý řádek má pod názvem relativní cestu k podsložce.

- Načítá se průběžně. Počitadlo „Načteno 48 210…" běží, okno se nezasekne.
- Skryté a systémové položky se přeskakují. Symbolické odkazy se nenásledují.
- Strop zobrazení je 200 000 položek. Nad něj věta „Je toho víc. Zužte filtrem nebo jděte do
  podsložky."
- Čip Naplocho se odebírá jako každý jiný čip.
- Je-li záložka naplocho cílem slovesa, cílovou složkou je ta, ve které je Naplocho
  zapnuté.

Naplocho s filtrem dává „všechny obrázky odsud dolů".

### 6.8 Hvězda

Puštěná na řádek složky ji přidá do oblíbených, aniž by do ní bylo potřeba vstoupit.
Puštěná na záložku nebo na plochu panelu přidá složku té záložky. Složka, která v
oblíbených už je, se nepřidá podruhé a věta to řekne.

Aktuální složku panelu jde přidat i odebrat rychleji hvězdičkou v řádku místa (4.3).

### 6.9 Odlož

Přidá odkazy na soubory do košíku v okně odkladiště a okno ukáže. Puštěný na řádek přidá
ten řádek, puštěný na plochu panelu přidá všechno, co je v něm označené. Soubory se
nehýbou. Všechno ostatní o košících je v kapitole 7.

### 6.10 Nová složka a Přejmenovat

- S volbou „Zeptat se" vznikne složka s názvem „Nová složka" (při kolizi „Nová složka
  (2)") a hned se otevře psaní názvu. S ostatními volbami vznikne rovnou s daným názvem.
- Při přejmenování je vybraný název bez přípony.
- Zakázané znaky cílového systému se odmítnou hned při psaní s větou, který znak vadí.

### 6.11 Zabal

Zabalí označené položky panelu, na který se pustí, do jednoho archivu.

| Vlastnost | Hodnoty |
|---|---|
| Formát | **ZIP** / TAR.GZ |
| Komprese | Žádná / Rychlá / **Běžná** / Nejmenší |
| Název | **Automaticky** / S datem / Vlastní text |
| Kam | **Sem** / Do druhého panelu |
| Originály po zabalení do koše | **ne** / ano ⚠ |

| Předvolba | Formát | Komprese | K čemu |
|---|---|---|---|
| ZIP | ZIP | Běžná | výchozí; otevře ho každý počítač |
| ZIP bez komprese | ZIP | Žádná | fotky a videa, které už zmenšit nejdou; je to rychlé |
| TAR.GZ | TAR.GZ | Běžná | pro Linux; zachová práva a odkazy |

- **Co se balí:** označené soubory a složky. Složka se balí celá, včetně skrytých položek
  uvnitř. Vynechávají se jen systémové pozůstatky `.DS_Store`, `Thumbs.db`, `desktop.ini`.
- **Název automaticky:** jedna položka → její název bez přípony (`dovolena.zip`, u složky
  `Faktury.zip`). Víc položek → název aktuální složky (`Stažené.zip`). S datem se přidá
  dnešní datum (`Stažené 2026-12-01.zip`). Kolize se řeší „(2)".
- **Kam:** „Sem" je aktuální složka panelu, v zobrazení naplocho složka, ve které
  je zapnuté. „Do
  druhého panelu" je aktuální složka druhého hlavního panelu; když tam zapisovat nejde,
  věta nápovědy.
- **Cesty v archivu** jsou relativní k aktuální složce (v zobrazení naplocho ke složce, ve
  které je zapnuté).
- Zachovává se čas změny a u TAR.GZ i práva. Symbolické odkazy se u ZIP přeskočí s
  hlášením, u TAR.GZ se uloží jako odkazy.
- ZIP nad 4 GB nebo 65 535 položek přejde sám na ZIP64.
- Zapisuje se do `.<název>.part` a po dokončení se přejmenuje. Zrušení po sobě uklidí.
- **Po dokončení je nový archiv jediná označená položka** panelu, ve kterém leží. Jde ho
  tak hned přesunout nebo zkopírovat jinam.
- **Zpět** odstraní archiv a případně obnoví originály z koše.
- Heslo k archivu v první verzi není (kapitola 16).

Úrovně komprese: Žádná = uložit bez komprese; Rychlá, Běžná, Nejmenší = Deflate (u TAR.GZ
gzip) na úrovních 1, 6 a 9.

### 6.12 Rozbal

Rozbalí označené archivy panelu, na který se pustí, nebo archiv na řádku, na který se
pustí.

| Vlastnost | Hodnoty |
|---|---|
| Kam | **Sem, do vlastní složky** / Sem, přímo / Do druhého panelu, do vlastní složky |
| Když už tam soubor je | **Ponechat obojí** / Přeskočit / Nahradit ⚠ |
| Archiv po rozbalení do koše | **ne** / ano ⚠ |

Předvolby: **Do vlastní složky**, Přímo sem.

- **Formáty:** ZIP, 7Z, TAR, TAR.GZ a TGZ, TAR.BZ2, TAR.XZ. Samostatné `.gz`, `.bz2` a `.xz`
  (jeden zabalený soubor) se rozbalí na soubor bez té přípony.
- Archiv se pozná podle obsahu souboru, ne jen podle přípony.
- **RAR** se v první verzi nerozbaluje (kapitola 16).
- **Do vlastní složky:** vedle archivu vznikne složka pojmenovaná podle něj. Když archiv
  obsahuje jedinou složku nejvyšší úrovně, rozbalí se rovnou ona, aby nevzniklo dvojité
  zanoření. Když složka toho jména existuje, nová dostane „(2)".
- **Víc archivů** se rozbalí každý zvlášť jako jedna operace ve frontě.
- **Heslo:** když je archiv šifrovaný, ukáže se pole pro heslo. Špatné heslo vrátí větu a
  pole zůstane.
- Vícedílné archivy (`.zip.001`, `.z01`) se nepodporují. Věta to říká.
- **Po dokončení jsou označené nově vzniklé položky.**
- **Zpět** odstraní jen položky, které rozbalení vytvořilo (podle žurnálu), a případně
  obnoví archiv z koše.

**Bezpečnost rozbalování.** Archiv je cizí data. Povinné kontroly, každá má test se
škodlivým vzorkem:

1. **Nic neskončí mimo cílovou složku.** Odmítnout absolutní cesty, `..`, písmena disků a
   po složení cesty ověřit, že výsledek leží v cíli. Odmítnutá položka se přeskočí a
   nahlásí.
2. **Odkazy v archivu** (symbolické i pevné) se vytvoří, jen když jejich cíl leží uvnitř
   cílové složky. Jinak se přeskočí.
3. **Bomby.** Před rozbalením sečíst deklarované velikosti a odmítnout, když se nevejdou na
   disk. Při rozbalování položku zastavit, jakmile zapsaná velikost překročí deklarovanou.
   U proudů bez deklarované velikosti průběžně hlídat volné místo.
4. **Názvy.** Znaky, které cílový systém nepovoluje, se nahradí podtržítkem. Názvy lišící
   se jen velikostí písmen se na systémech, které je nerozlišují, řeší jako konflikt.
5. **Práva.** Nenastavovat setuid, setgid ani sticky. Vlastníka neměnit. Nic nespouštět.
6. **Rozsah.** Archiv s víc než 200 000 položkami se odmítne větou.

### 6.13 Koš

- Vždy do systémového koše. Trvalé mazání v aplikaci není.
- Do 50 položek a bez složek proběhne hned a ve frontě je Zpět.
- Nad 50 položek nebo se složkou se nejdřív ukáže souhrn „Do koše půjde 312 souborů a 4
  složky (4,2 GB)" s tlačítky Do koše a Zrušit.
- Na sdílené složce systémový koš není. Položky se přesunou do skryté složky
  `.commander-kos` v kořeni sdílené složky a souhrn to říká.

### 6.14 Kopie a Přesun

- **Zdroj** jsou označené položky druhého hlavního panelu, **cíl** místo puštění. Průběh a
  pravidla jsou v kapitole 9.
- Co se stane se stejnými názvy v cíli, určuje nastavení akce (9.2). Kopie a Přesun mají
  každý své.
- Přesun: po úspěšném ověření se zdroj odstraní. Na stejném disku je to okamžité
  přejmenování.
- **Druhý panel je na záložce košíku:** zdrojem jsou označené položky košíku (skutečné
  soubory, na které odkazy vedou). Po úspěšném dokončení se košík uloží do historie a
  záložka se zavře. Po přesunu v něm odkazy míří na nové umístění.

### 6.15 Srovnat

Obdoba `rsync -a zdroj/ cíl/` bez mazání. Implementuje se vlastním kódem nad rozhraním
míst (kapitola 10), ne voláním programu `rsync`. Přenáší se celé soubory, ne rozdíly.

- **Zdroj:** aktuální složka druhého panelu. Je-li tam něco označené, jen označené položky.
- **Cíl:** místo puštění.
- **Nikdy se nespustí hned.** Po puštění se vždy spočítá a ukáže náhled: řádek „Nastavení:
  Doplnit · nic se nemaže" a pod ním čísla, například „Zkopíruje se 132 nových (1,8 GB).
  Aktualizuje se 8 změněných. 3 soubory jsou v cíli novější a nechají se být." Tlačítka
  Spustit a Zrušit, žádné přepínače.

Vlastnosti ve formuláři akce:

| Vlastnost | Hodnoty |
|---|---|
| Aktualizovat změněné | **ano** / ne |
| Smazat v cíli, co ve zdroji není | **ne** / ano ⚠ |
| Přepsat i soubory, které jsou v cíli novější | **ne** / ano ⚠ |
| Včetně skrytých souborů | **ne** / ano |

| Předvolba | Aktualizovat změněné | Smazat navíc | Přepsat novější |
|---|---|---|---|
| Doplnit | ano | ne | ne |
| Jen nové | ne | ne | ne |
| Zrcadlo ⚠ | ano | ano | ne |

Pravidla, která nastavit nejdou:

| Pravidlo | Platí vždy |
|---|---|
| Směr | jednosměrně, ze zdroje do cíle |
| Shodné soubory | přeskakují se (shodná velikost a čas změny s tolerancí 2 s) |
| Přepisovaná starší verze | jde před přepsáním do koše |
| Symbolické odkazy | nenásledují se |
| Kolize typu (soubor proti složce) | přeskočí se a nahlásí |

Se zapnutým mazáním je počet mazaných položek v náhledu červeně a mazání jde do koše. Když
by se mazalo víc než 20 položek nebo víc než 10 % cíle, je potřeba druhé potvrzení.

Srovnat jde vrátit tlačítkem Zpět jako každou operaci.

### 6.16 Práva a Vlastník

Jsou ve sloupci příkazů pod „Více", aby je začátečník nepotkal omylem. Platí jen pro místa, která to
umí (kapitola 10.1). Jinde jsou čipy šedé s vysvětlením. Po puštění se změna provede hned a
ve frontě je Zpět.

**Práva** (chmod) na Linuxu a macOS. Předvolby:

| Předvolba | Soubory | Složky |
|---|---|---|
| Jen já | 600 | 700 |
| Já měním, ostatní čtou | 644 | 755 |
| Skupina mění taky | 664 | 775 |
| Spustitelný | přidá `x` tam, kde je `r` | beze změny |
| Vlastní | mřížka 3 × 3 | mřížka 3 × 3 |

Pod předvolbami je ve formuláři mřížka vlastník / skupina / ostatní × číst / zapisovat /
spouštět, osmičkový zápis jako textové pole, zápis `rw-r--r--` pro soubory a `rwxr-xr-x`
pro složky a přepínač „včetně obsahu složek" (výchozí vypnuto, ⚠). Shrnutí na čipu je
„644 / 755".

**Vlastník** (chown): formulář má dva výběry, uživatel a skupina, naplněné ze systému, s
výchozí hodnotou „beze změny", a přepínač „včetně obsahu složek" (⚠). Dokud jsou obě
hodnoty „beze změny", čip nejde použít a tah vrací větu z 5.4.

- Změnu skupiny na skupinu, které je uživatel členem, provede aplikace sama.
- Změna vlastníka vyžaduje správce. Aplikace požádá systém o ověření: na Linuxu `pkexec`,
  na macOS systémový dialog přes `osascript`. Spouští se jen `chown` a `chmod` z pevné
  absolutní cesty, argumenty jdou jednotlivě, cesty za `--`. Nikdy se neskládá příkaz pro
  shell z názvů souborů (na macOS se cesty předávají jako argumenty skriptu a obalují
  `quoted form of`).
- Když ověření selže nebo není k dispozici, věta: „Na změnu vlastníka je potřeba správce
  počítače."

Pojistky pro oba nástroje:

- Odmítnou se systémové kořeny (věta nápovědy): `/`, `/bin`, `/etc`, `/usr`, `/var`,
  `/System`, `/Library`, `/Applications` a domovská složka samotná při zapnutém „včetně
  obsahu".
- Když by nastavení vzalo vlastníkovi právo číst, formulář to červeně řekne a obsahuje
  zaškrtávátko „Rozumím, že ty soubory sám nepřečtu". Bez něj čip nejde použít.
- Předchozí práva a vlastník každé položky se ukládají do žurnálu. Zpět je vrátí.

**Windows:** formulář Práv má jediný přepínač „Jen pro čtení". Vlastník se nezobrazuje.

---

## 7. Odkladiště

Odkladiště umí dvě věci, které označování v panelu neumí: výběr z víc složek najednou a
výběr, který přežije odchod ze složky.

### 7.1 Okno odkladiště

```
+--------------------------------------------------------------+
| [Košík 1 · 3] [Košík 2 · 12] [+]              [Historie] [x] |
|--------------------------------------------------------------|
| IMG_2041.jpg                                     3,1 MB  [x] |
|   Stažené                                                    |
| smlouva.pdf                                      220 kB  [x] |
|   USB disk › Dokumenty                                       |
| Faktury                                          složka  [x] |
|   Stažené                                                    |
|--------------------------------------------------------------|
| 3 položky · 48 MB                                            |
+--------------------------------------------------------------+
```

- Samostatné okno přichycené k hlavnímu (pravidla v 8.6). Vypadá jako třetí panel: modrý
  seznam, nahoře řada záložek. Každá záložka je jeden **košík**.
- **Dokud se nepoužije, není vidět.** Poprvé ho ukáže příkaz Odlož. Křížek okna ho skryje;
  košíky v něm zůstávají. Jestli je vidět, a jeho poloha vůči hlavnímu oknu se pamatují
  přes restart. Při úplně prvním spuštění vidět není.
- Výchozí velikost je 520 × 320 bodů. Výchozí poloha je pod hlavním oknem, zarovnaná k jeho
  levému okraji. Když pod hlavním oknem není 320 bodů místa, leží přes dolní část hlavního
  okna těsně nad frontou, vodorovně uprostřed.
- Řada záložek: košíky s názvem a počtem položek („Košík 1 · 5"), plus pro nový prázdný
  košík, vpravo tlačítko Historie a křížek okna.
- Řádek seznamu: název, pod ním cesta ke složce, odkud položka je (bez předložky, například
  „USB disk › Dokumenty"), velikost a křížek, který ji z košíku
  vyřadí. V okně odkladiště se neoznačuje.
- Dole je součet: „5 položek · 14,2 MB".
- Když v okně není žádný košík, je v něm věta „Odkladiště je prázdné. Pusť Odlož na soubor
  nebo na panel s označenými soubory."
- Na okno odkladiště se nepouští žádný příkaz ani místo (věty v 5.4). Jediné, co přijme, je
  záložka košíku vracející se z panelu.

### 7.2 Plnění košíku

- Košík drží **odkazy** na soubory a složky odkudkoli. Nic se nehýbe ani nekopíruje.
- **Plní se příkazem Odlož** (5.4): puštěný na řádek přidá ten řádek, puštěný na plochu
  panelu přidá označené položky toho panelu. Položka, která v košíku už je, se nepřidá
  podruhé.
- Nastavení Odlož určuje, kam se přidává: **Do otevřeného košíku** (výchozí), nebo Do
  nového košíku.
- **Otevřený košík** je ten, do kterého se naposledy odkládalo nebo jehož záložka byla
  naposledy vybraná. Když žádný není, založí se nový.
- Volba „Do nového košíku" platí na jedno použití: po puštění se sama vrátí na „Do
  otevřeného košíku" a otevřený je ten nový. Další Odlož tedy přidává do něj.
- Čip Odlož ukazuje ve shrnutí otevřený košík a počet položek („Košík 1 · 5"), s volbou Do
  nového košíku „Nový košík", bez košíku „Prázdné". Je to jediná stopa po odkladišti v
  hlavním okně, když je okno odkladiště skryté.
- Po Odlož se okno odkladiště ukáže (je-li skryté) a přepne na košík, do kterého se
  přidalo. Řádek při tom krátce „letí" do okna. Označení v panelu se nemění.
- Odlož puštěný na plochu panelu, kde není nic označené, okno jen ukáže.
- Košík se jmenuje „Košík N" s nejnižším volným číslem. Přejmenovat ho v první verzi nejde.

### 7.3 Použití košíku

- Záložka košíku se přetáhne do hlavního panelu (na řadu záložek nebo na plochu). Košík se
  tím **přesune**: z okna odkladiště zmizí a je záložkou toho panelu.
- V panelu jsou všechny položky košíku označené. Řádky ukazují pod názvem cestu ke složce,
  odkud položka je. Kliknutím se dá odznačit, co se poslat nemá. Odznačení si košík pamatuje.
- Dál platí běžná gramatika. Sloveso puštěné na *druhý* panel pošle označené položky košíku
  tam (6.14). V záložce košíku fungují Otevři, Filtr, Stejný typ a počitadlo. Koš v ní
  položky jen vyřazuje. Ostatní nástroje v ní nejdou a sloveso do ní pustit nejde (věty v
  5.4).
- Odlož puštěný jinde přidává dál do otevřeného košíku, i když je jeho záložka zrovna v
  panelu. Přidané položky se v ní hned objeví.
- Zpátky do okna odkladiště se košík vrátí přetažením záložky na okno odkladiště.
- Křížek na záložce košíku (v panelu i v okně odkladiště) uloží košík do historie.
- Po úspěšném slovesu ze záložky košíku se košík uloží do historie a záložka se zavře.
- **Historie** drží posledních 20 košíků. Tlačítko Historie v okně odkladiště ukáže jejich
  seznam (název, počet položek, kdy byl uložen). Klik na položku seznamu vrátí košík mezi
  záložky okna odkladiště.
- Košíky i historie přežijí restart. Záložka košíku, která byla při ukončení v panelu, se
  po startu obnoví v tom panelu.
- Položka, jejíž soubor není dostupný (odpojený disk, smazaný soubor), je šedá a sloveso ji
  přeskočí s hlášením.
- Stejné názvy z různých složek se při kopii řeší podle nastavení konfliktů (9.2).

### 7.4 Co odkladiště není

- **Není to galerie.** Galerie je prohlížeč (8.4), otevírá ji Otevři a nic si nepamatuje.
  Okno odkladiště položky jako dlaždice neukazuje a z galerie se do odkladiště nic nepřidává
  (D24). Otevři puštěný v záložce košíku otevře obyčejnou galerii.
- **Není to schránka.** Nic se do něj nekopíruje. Když soubor zmizí, zmizí i z košíku.

### 7.5 Stavba po krocích

- Ve fázi F1 a ve webovém demu je odkladiště **vnořené okno** uvnitř hlavního okna
  (`egui::Window`). Chová se stejně, jen neopustí obrys hlavního okna.
- Ve fázi F5 se z něj stane skutečné přichycené okno (další `egui` viewport) spolu s okny
  prohlížečů. Podmínkou jsou ověření S1 a S2 (kapitola 14). Když neprojdou, zůstává
  vnořené.

---

## 8. Otevírání

### 8.1 Příkaz Otevři

Soubory se otevírají příkazem Otevři ze sloupce příkazů (5.4). Nikdy tahem souboru ani
dvojklikem. Otevři nemá žádné nastavení.

Obrázky, video a zvuk zobrazuje Commander sám. Ostatní soubory předá výchozí aplikaci
systému. Rozhoduje počet otevíraných souborů:

| Kolik souborů | Obrázky, video, zvuk | Ostatní soubory |
|---|---|---|
| 1 až 5 | každý ve vlastním okně náhledu (8.2) | každý ve výchozí aplikaci systému |
| 6 a víc | všechny v jedné galerii s listováním (8.4) | v téže galerii jako dlaždice s ikonou; systému je předá až tlačítko „zvlášť" |

Počítají se všechny otevírané soubory dohromady. Složka se počítá jako soubory, které jsou
přímo v ní (bez podsložek). Jedním puštěním se tak nikdy nespustí víc než pět cizích
aplikací.

### 8.2 Okno náhledu

| Soubor | Náhled |
|---|---|
| obrázek | prohlížeč obrázku (8.3) |
| video | přehrávač videa (8.5) |
| zvukový soubor | malý přehrávač (8.5) |

Co je obrázek, video a zvuk, říká `kinds.toml` (6.5). Soubor, který náhled nedokáže načíst
(poškozený, formát bez dekodéru, například RAW), se předá výchozí aplikaci systému a fronta
to řekne.

Každé okno náhledu má tlačítko **„Otevřít v systému"**. Předá soubor výchozí aplikaci
systému a vestavěný náhled zavře, aby soubor nebyl otevřený dvakrát. Hodí se na úpravu
fotky nebo na vlastní přehrávač.

### 8.3 Prohlížeč obrázku

- Obrázek je vepsaný do okna, kolečko myši přibližuje, tah obrázkem posouvá.
- Šipky vlevo a vpravo (tlačítka v okně) jdou na předchozí a další obrázek: u obrázku
  otevřeného z řádku ve stejné složce, u obrázku otevřeného z galerie v té galerii.
- Tlačítka: otevřít v systému, zvětšit na celou obrazovku, zavřít.
- Pozadí okna je neutrální tmavě šedé (`#1E1E1E`), aby modrá nezkreslovala barvy fotek.
- **Otočení:** obrázek se zobrazí otočený podle údaje o orientaci, který do souboru zapsal
  foťák nebo telefon (EXIF; `ImageDecoder::orientation` a `DynamicImage::apply_orientation`
  v knihovně `image`). Soubor se tím nemění.
- **Formáty:** JPEG, PNG, GIF, WebP, BMP a TIFF přes knihovnu `image`. HEIC a HEIF (fotky z
  iPhonu) přes samostatný dekodér (12.9). U HEIC nese otočení sám soubor a dekodér ho může
  použít sám. Nesmí se použít dvakrát.
- Animovaný GIF ukáže první snímek.
- RAW formáty se nenačítají a jdou do aplikace systému (8.2).

### 8.4 Galerie

- Mřížka 5 × 2, tedy **10 položek na stránku**. Šipky listují, ukazatel „Strana 3 z 1000".
- Načítají se jen náhledy zobrazené stránky a jedné sousední. Náhledy se ukládají do
  mezipaměti na disku (klíč: cesta, velikost, čas změny).
- Náhledy jsou otočené stejně jako obrázek v prohlížeči (8.3).
- Dlaždice videa ukazuje první snímek a ikonu přehrávání. Dlaždice jiných typů ikonu druhu
  a název.
- **Klik na dlaždici** přepne označení té položky ve zdrojové záložce, pokud je pořád na
  stejném místě. Označená dlaždice má žlutý rámeček. Galerie tak slouží jako lupa na výběr.
- Každá dlaždice má v rohu tlačítko **„zvlášť"**: obrázek, video a zvuk otevře ve vlastním
  okně náhledu (8.2), ostatní soubory ve výchozí aplikaci systému. Dlaždice se netáhnou.
- Galerie není odkladiště (7.4).

### 8.5 Video a zvuk

- Přehrávání přes `libmpv` (kapitola 12.7).
- Ovládání v okně: klik na obraz přehrává a zastavuje, časová osa (tahem), hlasitost,
  ztlumit, připínáček, otevřít v systému, zvětšit, zavřít.
- Titulky: výchozí chování `libmpv` (titulky uložené ve videu a soubor se stejným názvem
  vedle něj). V okně se neovládají.
- Oken může být libovolně mnoho. Žádný pevný strop.
- **Zvuk:** nově otevřené okno hraje nahlas a ostatní ztlumí. Ztlumení jde u každého okna
  přepnout ručně.
- Zvukový soubor má stejné okno bez obrazu.
- Soubor ze sdílené složky se přehrává proudem, nekopíruje se.

### 8.6 Okna u hlavního okna

Platí pro okna náhledu, galerii a okno odkladiště.

Kde se okno otevře:

- První okno svého druhu se otevře vedle hlavního okna na té straně, kde je na obrazovce
  víc místa, zarovnané k jeho hornímu okraji. Když vedle není aspoň 360 bodů, otevře se
  přes hlavní okno u jeho pravého horního rohu s odstupem 24 bodů.
- Každé další okno je posunuté o 32 bodů doprava dolů proti předchozímu. U okraje obrazovky
  začne posun znovu od první polohy.
- Poloha a velikost naposledy zavřeného okna každého druhu (obrázek, galerie, video, zvuk,
  odkladiště) se pamatují vůči hlavnímu oknu. Příští první okno toho druhu se otevře tam.
- Výchozí velikosti: obrázek a video 640 × 400, galerie 900 × 520, zvuk 420 × 120.
  Odkladiště má výchozí polohu a velikost podle 7.1.

Přichycení:

- Každé okno si pamatuje polohu vůči hlavnímu oknu. Když se hlavní okno přesune, okna jdou
  s ním.
- Okna jsou vždy nad hlavním oknem.
- Minimalizace hlavního okna skryje i je. Zavření hlavního okna je zavře.
- Okno přetažené blíž než 16 bodů k okraji hlavního okna nebo obrazovky se k němu přichytí.
- Okna se nesmí dostat mimo obrazovku. Při posunu hlavního okna se zastaví o okraj.
- Ve frontě je tlačítko „Zavřít všechna okna" (viditelné, když je otevřený nějaký náhled
  nebo galerie). Okna odkladiště se netýká.
- **Připínáček** (jen video a zvuk): okno je nad všemi aplikacemi a při minimalizaci
  hlavního okna zůstává vidět. S hlavním oknem se dál hýbe.
- Okno aplikace systému, které otevře Otevři nebo tlačítko „Otevřít v systému",
  Commanderu nepatří. Žádné z těchto pravidel pro něj neplatí: nehýbe se s hlavním oknem,
  „Zavřít všechna okna" ho nezavře a Commander se nedozví, kdy ho uživatel zavřel.

---

## 9. Operace se soubory

### 9.1 Předletová kontrola

Každá operace se nejdřív naplánuje: seznam položek, celková velikost, volné místo v cíli,
konflikty názvů, oprávnění, zda jde o stejný disk.

Kopie, Přesun, Zabal a Rozbal se pak spustí hned, ať jsou jakkoli velké (D23). Co plán
odhalí jako neproveditelné (málo místa, cíl jen pro čtení), je chyba podle 9.5 ohlášená
dřív, než se cokoli zapíše. Souhrn před spuštěním mají jen Srovnat a velký Koš (6.3).

### 9.2 Konflikty názvů

Řeší se podle nastavení akce (Kopie, Přesun, Rozbal). Žádný dotaz se neukazuje.

| Volba | Co se stane |
|---|---|
| **Ponechat obojí** | nový soubor dostane „název (2).přípona" |
| Přeskočit | soubor se nepřenese |
| Nahradit ⚠ | původní soubor jde do koše a nový ho nahradí |

Složky se stejným názvem se slučují. Souhrn ve frontě říká, kolik konfliktů bylo a jak
dopadly.

### 9.3 Provedení

- Kopíruje se do dočasného souboru `.<název>.part` v cílové složce a po dokončení se
  přejmenuje. Zrušení a chyba po sobě dočasné soubory uklidí.
- Kopie a Přesun složky berou celý její obsah včetně skrytých položek.
- Zachovává se čas změny. Práva a rozšířené atributy podle možností cíle.
- Na stejném disku se souborovým systémem, který to umí, se použije okamžitá kopie
  (`reflink-copy`).
- Přesun mezi disky je kopie, kontrola velikosti a teprve pak odstranění zdroje.
- Symbolické odkazy se kopírují jako odkazy. Kde to cíl neumí, přeskočí se s hlášením.
- Znaky, které cíl nepovoluje (například `:` na Windows a SMB), se nahradí podtržítkem a
  operace to nahlásí.
- Chyba jedné položky operaci nezastaví. Na konci je souhrn „3 soubory se nepodařilo" s
  důvody.
- Operace jdou pozastavit a zrušit. Běží jedna po druhé v pořadí zadání.

### 9.4 Fronta a Zpět

- Spodní pruh ukazuje běžící operaci (počet, velikost, odhad času) a poslední dokončenou.
- **Zpět** je u každé dokončené operace v historii (posledních 50), dokud platí předpoklady:
  soubory od té doby nikdo nezměnil. Jinak je Zpět šedé s vysvětlením.
- Jak se vrací: kopie → odstraní vytvořené soubory; přesun → přesune zpět; koš → obnoví z
  koše; nahrazení → obnoví původní z koše; nová složka → odstraní ji, je-li prázdná;
  přejmenování → vrátí název; zabalení → odstraní archiv a případně obnoví originály z
  koše; rozbalení → odstraní vytvořené položky a případně obnoví archiv z koše; práva a
  vlastník → vrátí původní hodnoty; srovnání → kombinace předchozích.
- Otevři a Odlož nic na disku nemění a do žurnálu se nezapisují.
- Žurnál je uložený na disku. Zpět funguje i po restartu.

### 9.5 Chyby lidskou řečí

| Stav | Věta |
|---|---|
| chybí oprávnění | „Na tohle nemáš oprávnění." |
| málo místa | „Na disku {název} není dost místa. Chybí {velikost}." |
| soubor je používán | „Soubor právě používá jiná aplikace." |
| soubor zmizel | „Soubor mezitím někdo přesunul nebo smazal." |
| disk jen pro čtení | „Na tenhle disk se nedá zapisovat." |
| síť nedostupná | „Sdílená složka neodpovídá. Zkontroluj připojení." |
| název je moc dlouhý | „Název je pro tenhle disk moc dlouhý." |

Technický detail (kód chyby, cesta) je po kliknutí na „Podrobnosti".

---

## 10. Místa

### 10.1 Rozhraní

Všechno, co panel zobrazuje, je „místo". Jádro pracuje jen s rozhraním, nikdy přímo se
souborovým systémem.

```rust
pub struct Capabilities {
    pub writable: bool,
    pub system_trash: bool,   // false -> vlastní složka .commander-kos
    pub unix_perms: bool,
    pub ownership: bool,
    pub readonly_attr: bool,  // Windows
    pub watch: bool,
    pub reflink: bool,
    pub seekable_read: bool,
}

#[async_trait]
pub trait Place: Send + Sync {
    fn id(&self) -> PlaceId;
    fn capabilities(&self) -> Capabilities;
    async fn list(&self, dir: &PlacePath) -> Result<Vec<Entry>>;
    fn walk(&self, root: &PlacePath) -> BoxStream<'_, Result<Entry>>; // pro Naplocho a Srovnat
    async fn stat(&self, path: &PlacePath) -> Result<Entry>;
    async fn open_read(&self, path: &PlacePath) -> Result<Box<dyn ReadSeek>>;
    async fn create(&self, path: &PlacePath) -> Result<Box<dyn AsyncWrite + Unpin + Send>>;
    async fn mkdir(&self, path: &PlacePath) -> Result<()>;
    async fn rename(&self, from: &PlacePath, to: &PlacePath) -> Result<()>;
    async fn remove(&self, path: &PlacePath) -> Result<()>;
    async fn trash(&self, path: &PlacePath) -> Result<TrashToken>;
    async fn restore(&self, token: &TrashToken) -> Result<()>;
    async fn set_mtime(&self, path: &PlacePath, t: SystemTime) -> Result<()>;
    async fn set_perms(&self, path: &PlacePath, mode: u32) -> Result<()>;
    async fn set_owner(&self, path: &PlacePath, uid: Option<u32>, gid: Option<u32>) -> Result<()>;
    async fn free_space(&self, path: &PlacePath) -> Result<u64>;
}
```

Implementace:

| Místo | K čemu | Fáze |
|---|---|---|
| `MemPlace` | cvičná data v paměti; testy, ukázka při prvním spuštění, webové demo | F1 |
| `LocalPlace` | místní disky | F2 |
| `SmbPlace` | sdílené složky | F7 |

### 10.2 Místní disky

- Domovská složka přes knihovnu `directories`. Připojené disky (`sysinfo`) se objevují a
  mizí ve sloupci míst samy. Každý disk je kořen (4.2).
- Skryté a systémové položky se nezobrazují (tečkové soubory, atribut Hidden/System,
  `desktop.ini`, `.DS_Store`). V nastavení je přepínač „Zobrazit skryté soubory", výchozí
  vypnuto.
- Aktuální složky obou panelů se sledují (`notify`) a seznam se sám obnovuje. Zobrazení
  naplocho se neobnovuje samo; má tlačítko Obnovit.
- **macOS:** aplikace není v sandboxu. První přístup do Plochy, Dokumentů a Stažených
  vyvolá systémový dotaz. Když výpis složky selže na oprávnění, zobrazí se návod, jak v
  Nastavení systému povolit přístup k disku.
- **Windows:** dlouhé cesty přes předponu `\\?\`. Vyhrazené názvy (`CON`, `NUL`…) se
  odmítnou při psaní.
- Koš: Windows a Linux přes knihovnu `trash`. Na macOS přes `NSFileManager
  trashItemAtURL:resultingItemURL:`, protože pro Zpět je potřeba znát výslednou cestu.

### 10.3 Sdílené složky (SMB)

- Přidání: čip „+ Sdílená složka" v části Síť sloupce míst otevře list s adresou
  (`\\server\složka` nebo `smb://server/složka`), jménem a heslem. Heslo se ukládá do
  systémové klíčenky (`keyring`).
- Přidaná složka je čip ve sloupci míst a chová se jako každé jiné místo. Je kořenem (4.2).
- **Windows:** nativní cesty `\\server\složka` přes `std::fs` po přihlášení voláním
  `WNetAddConnection2`. Bez mapování na písmeno disku.
- **macOS a Linux:** rozhodne ověření S6 (kapitola 14, F0). První volba je čistě rustová
  knihovna `smb` (SMB 2 a 3, asynchronní). Záloha je připojení systémem (macOS NetFS,
  Linux `gio mount`) a práce přes `LocalPlace`.
- Knihovna `pavao` se nepoužije (licence GPLv3 a závislost na C knihovně).
- Koš: skrytá složka `.commander-kos` v kořeni sdílené složky s vlastním záznamem pro
  obnovu.
- Po výpadku spojení se místo samo znovu připojí. Běžící operace se pozastaví s větou z 9.5.
- Automatické hledání sdílených složek v síti není v první verzi (kapitola 17).

---

## 11. Vzhled a texty

### 11.1 Barvy

Jediný motiv. Kontrastní poměry jsou spočítané podle WCAG.

| Kde | Pozadí | Text | Kontrast |
|---|---|---|---|
| Seznam panelu, soubor | `#0000AA` | `#55FFFF` | 10,8 : 1 |
| Seznam panelu, složka | `#0000AA` | `#FFFFFF`, tučně | 13,3 : 1 |
| Označená položka | `#0000AA` | `#FFFF55` | 12,5 : 1 |
| Záhlaví, záložky, sloupec příkazů, sloupce míst | `#00AAAA` | `#000000` | 7,3 : 1 |
| Aktivní záložka | `#0000AA` | `#FFFFFF` | 13,3 : 1 |
| Rozsvícený cíl tahu | rámeček 2 body `#FFFF55` | | |
| Duch u kurzoru | `#FFFF55` | `#000000` | 19,7 : 1 |
| Listy a dialogy | `#AAAAAA` | `#000000` | 9,0 : 1 |
| Nebezpečná volba (rámeček čipu, mazání v náhledu Srovnat, varování) | `#AA0000` | `#FFFFFF` | 7,8 : 1 |
| Fronta | `#000000` | `#FFFFFF`, popisky `#55FFFF` | 21 : 1, 17,1 : 1 |
| Okna prohlížečů | `#1E1E1E` | `#FFFFFF` | |

Okno odkladiště má barvy panelu. Formulář akce a čipy příkazů mají barvy listu.

Šedá `#AAAAAA` na modré má jen 5,7 : 1. Smí se použít pro ikony a text od 18 bodů, ne pro
drobný text. Druhotný text v řádcích (cesta u Naplocho) je `#55FFFF` menším písmem.

### 11.2 Písmo a rozměry

- Jedno bezpatkové písmo s volnou licencí přibalené v aplikaci (Inter, licence OFL), čísla
  ve sloupcích tabulkovými číslicemi. Žádná textová mřížka, žádné pseudografické rámečky.
- Základní velikost 15 bodů, řádek seznamu vysoký 30 bodů. V nastavení tři velikosti
  (malé, střední, velké).
- Všechny chytatelné prvky jsou nejméně 40 × 40 bodů.
- Animace krátké (do 150 ms) a jen tam, kde vysvětlují, co se stalo: položka letící do
  okna odkladiště, rozsvícení cíle.

### 11.3 Texty

- Všechny texty jsou v katalozích `i18n/cs.tsv` a `i18n/en.tsv` (klíč, tabulátor, text),
  přibalené do binárky. Výchozí jazyk podle systému, jinak angličtina. Přepnutí v nastavení.
- Bez žargonu. V rozhraní se nepoužívá: symlink, mount, SMB, chmod, rekurzivně, adresář.
  Používá se: odkaz, připojit, sdílená složka, práva, včetně obsahu složek, složka.
  U archivů se používá: archiv, zabalit, rozbalit. Nepoužívá se: komprimovat,
  extrahovat, dekomprimovat.
- Věty se skládají tak, aby se názvy složek a souborů nemusely skloňovat: „ze složky
  Stažené", ne „ze Stažené". Názvy košíků přiděluje aplikace, ty skloňovat smí („do
  Košíku 1").
- Velikosti v jednotkách po 1000 (kB, MB, GB) s jedním desetinným místem, česky s čárkou.
- Data: dnes „14:32", letos „12. 11.", jinak „12. 11. 2024".

### 11.4 Nastavení

Jeden list pod ozubeným kolem, nic dalšího: jazyk, velikost písma, „Zobrazit skryté
soubory" (výchozí vypnuto), „Spustit ukázku znovu", „Vymazat mezipaměť náhledů", verze
aplikace a licence knihoven.

---

## 12. Architektura

### 12.1 Uspořádání repa

```
Commander/
  Cargo.toml                 # workspace
  crates/
    core/                    # commander-core: model, gramatika, místa, operace, žurnál
    ui/                      # commander-ui: egui, panely, tah, okna prohlížečů, odkladiště
    platform/                # commander-platform: vše specifické pro systém
    app/                     # binárka: nativní aplikace
    web/                     # binárka: webové demo (wasm32)
  xtask/                     # cargo xtask dist | demo | shots | lint
  data/                      # kinds.toml, cvičný strom pro MemPlace
  i18n/                      # cs.tsv, en.tsv
  assets/                    # písmo, ikony
  docs/decisions/
  Prompts/                   # tento plán a pozdější přírůstky
  spikes/                    # ověřovací pokusy z F0, nezávislé binárky
  PROGRESS.md
```

Pravidla závislostí: `core` nezná `ui` ani `platform`. `ui` zná `core` a `platform`.
`core` a `ui` se musí přeložit pro `wasm32-unknown-unknown`; vše, co na webu nejde, je za
`cfg(not(target_arch = "wasm32"))` nebo v `platform`.

### 12.2 Tok dat

Jednosměrný. UI nikdy nemění stav přímo.

```
UI (egui, hlavní vlákno)
  └─ Intent ──► Model (core) ──► Action ──► Executor (tokio, pracovní vlákna)
       ▲                                         │
       └────────── Snapshot / Event ◄────────────┘
```

- `Intent` je, co uživatel udělal: klik, puštění tahu, text z pole.
- `Model::apply(intent)` je synchronní a čistá: vrátí nový stav a případné `Action`.
- `Action` je práce: vypiš složku, spusť operaci, otevři okno.
- Hlavní vlákno nikdy nečeká na disk ani síť. Výsledky chodí kanálem a budí překreslení
  (`Context::request_repaint`).

### 12.3 Gramatika jako funkce

```rust
pub enum PanelId { Left, Right }

/// Kde záložka zrovna je.
pub enum TabHost { Panel(PanelId), Shelf }

/// Záložka je buď složka, nebo košík.
pub enum TabKind {
    Folder { root: PlaceRef, path: PlacePath, flat: bool },   // path leží vždy pod kořenem (4.2)
    Basket(BasketId),
}

pub enum DragSource {
    Tool(Tool),                                   // nese snímek nastavení z chvíle chycení
    Verb(Verb),
    Place(PlaceRef),
    Tab { from: TabHost, tab: TabId },            // běžná záložka i záložka košíku
    FilterChip { panel: PanelId, chip: ChipId },
}

pub enum DropTarget {
    PanelBackground(PanelId),
    Row { panel: PanelId, entry: EntryRef },
    TabHeader { panel: PanelId, tab: TabId },
    TabStrip { host: TabHost, index: usize },     // místo v řadě záložek
    TabPlus(PanelId),
    PlaceChip(PlaceRef),
    PlaceList { index: usize },                   // nová pozice oblíbené ve sloupci míst
    ShelfWindow,                                  // okno odkladiště mimo řadu záložek
    Nowhere,
}

pub enum Resolution { Do(Intent), Hint(HintId) }

pub fn resolve(src: &DragSource, dst: &DropTarget, model: &Model) -> Resolution;
```

Řádek seznamu ani dlaždice galerie mezi zdroji nejsou. Soubory se netáhnou (D8).

Akce nesou své nastavení:

```rust
pub enum ShelveInto { Current, New }
pub struct ShelveSettings { pub into: ShelveInto }   // New platí na jedno použití

pub enum OnConflict { KeepBoth, Skip, Replace }
pub struct TransferSettings { pub on_conflict: OnConflict }

pub struct SyncSettings {
    pub update_changed: bool,
    pub delete_extra: bool,
    pub overwrite_newer: bool,
    pub include_hidden: bool,
}

pub enum FolderName { Ask, Today, YearMonth, Custom(String) }

pub enum ArchiveFormat { Zip, TarGz }
pub enum Compression { None, Fast, Normal, Smallest }
pub enum ArchiveName { Auto, AutoWithDate, Custom(String) }
pub enum PackOutput { Here, OtherPanel }

pub struct PackSettings {
    pub format: ArchiveFormat,
    pub compression: Compression,
    pub name: ArchiveName,
    pub output: PackOutput,
    pub trash_originals: bool,
}

pub enum UnpackInto { OwnFolderHere, DirectlyHere, OwnFolderOtherPanel }

pub struct UnpackSettings {
    pub into: UnpackInto,
    pub on_conflict: OnConflict,
    pub trash_archive: bool,
}

pub struct PermSettings {
    pub spec: PermSpec,              // Preset(PermPreset) | Exact { file_mode, dir_mode }
    pub recursive: bool,
    pub ack_owner_unreadable: bool,
}

pub struct OwnerSettings {
    pub user: Option<u32>,
    pub group: Option<u32>,
    pub recursive: bool,
}

pub enum Tool {
    Open, Filter(FilterSpec), SameType, Flat, Star, Shelve(ShelveSettings),
    NewFolder(FolderName), Rename, Pack(PackSettings), Unpack(UnpackSettings), Trash,
    Perms(PermSettings), Owner(OwnerSettings),
}

pub enum Verb { Copy(TransferSettings), Move(TransferSettings), Sync(SyncSettings) }
```

Každý typ nastavení implementuje jedno rozhraní, ze kterého UI kreslí čip i formulář:

```rust
pub trait ActionSettings: Serialize + DeserializeOwned + Default + Clone {
    fn presets() -> &'static [Preset<Self>];
    fn summary(&self) -> String;           // druhý řádek čipu
    fn is_dangerous(&self) -> bool;        // červený rámeček
    fn clear_one_shot(&mut self);          // volá se po každém puštění a před uložením
    fn ready(&self) -> Result<(), HintId>; // např. Vlastník bez výběru
}
```

U čipu Odlož skládá druhý řádek UI ze stavu modelu (otevřený košík a počet položek, 7.2),
ne z `summary`.

`resolve` volá UI průběžně při tahu (pro rozsvícení cílů a větu u kurzoru) i při puštění.
Nastavení dostává uvnitř zdroje tahu a vkládá ho do výsledného `Intent`. Tabulky z 5.4 jsou
testy: každý řádek je nejméně jeden test, každá kombinace zdroje a cíle, která v tabulkách
není, musí vrátit `Hint`.

### 12.4 Řadič tahu

Vlastní stavový stroj v `ui` nad surovým stavem ukazatele (vestavěné `egui` API pro
drag and drop s nákladem lze použít pro přenos nákladu, ne pro logiku):

```
Idle ──stisk na chytatelném prvku──► Armed ──pohyb > 6 bodů──► Dragging
Idle ──stisk na řádku seznamu──────► ArmedRow ──pohyb > 6 bodů──► Painting
Armed, ArmedRow ──uvolnění──► Idle (byl to klik)
Dragging ──uvolnění──► resolve() ──► Idle
Painting ──uvolnění, nebo kurzor opustí panel do strany──► Idle
```

`Painting` je natírání podle 5.6 a `resolve` nevolá.

**Tah mezi vlastními okny.** Okno odkladiště je samostatné okno, ale tah záložky košíku z
něj do panelu a zpět musí fungovat jako uvnitř jednoho okna:

- Tah vždy řídí okno, ve kterém začal. To dostává pohyb ukazatele i poté, co kurzor opustí
  jeho obrys (předpoklad, který ověřuje S1).
- Poloha kurzoru se převede na souřadnice obrazovky a porovná s obrysy vlastních oken.
- Každé okno po každém snímku uloží do sdíleného stavu své cíle (obdélník v souřadnicích
  obrazovky a `DropTarget`). Z nich řadič vybere cíl pod kurzorem, i když leží v jiném okně,
  a vyžádá si překreslení toho okna kvůli rozsvícení.
- Stejně se vyhodnocuje příkaz tažený z hlavního okna nad okno odkladiště; tam jen vrací
  nápovědu.
- Ve vnořeném režimu (7.5, webové demo) je všechno jedno okno a převod odpadá.

Mimo okna aplikace míří každý tah na `Nowhere`. Co je pod kurzorem v cizích oknech,
aplikace nesleduje.

### 12.5 Perzistence

SQLite (`rusqlite`, přibalený) v konfigurační složce uživatele. Tabulky:

| Tabulka | Co drží |
|---|---|
| `favourites` | oblíbené složky a jejich pořadí |
| `baskets`, `basket_items` | košíky (otevřené i v historii), jejich položky a odznačení |
| `journal_ops`, `journal_items` | žurnál pro Zpět |
| `tabs` | záložky panelů a okna odkladiště pro obnovu po startu, u každé kořen a historie míst |
| `shares` | sdílené složky |
| `action_settings(action TEXT PRIMARY KEY, json TEXT)` | poslední nastavení každé akce |
| `windows` | poloha a velikost posledního okna každého druhu, viditelnost odkladiště |
| `settings` | nastavení aplikace |

Před zápisem do `action_settings` se vždy volá `clear_one_shot`. Náhledy jsou soubory v
mezipaměťové složce. Schéma má číslo verze a migrace od první fáze.

### 12.6 Platformní vrstva

Všechno systémově specifické je za jedním rozhraním v `platform`:

```rust
pub trait Platform {
    fn global_cursor_pos(&self) -> (f32, f32);
    fn attach_child(&self, child: RawWindow, parent: RawWindow);
    fn set_always_on_top(&self, win: RawWindow, on: bool);
    fn open_with_default_app(&self, path: &Path) -> Result<()>;
    fn trash_with_token(&self, path: &Path) -> Result<TrashToken>;
    fn list_users_and_groups(&self) -> (Vec<User>, Vec<Group>);
    fn run_elevated(&self, program: &Path, args: &[OsString]) -> Result<()>;
}
```

| Funkce | Windows | macOS | Linux |
|---|---|---|---|
| Přichycení okna | vlastněné okno, poloha se dopočítává při pohybu | `addChildWindow:ordered:` | `WM_TRANSIENT_FOR`, poloha se dopočítává |
| Navrchu nade vším | úroveň okna přes `egui` | totéž | totéž (X11) |
| Výchozí aplikace | knihovna `open` | totéž | totéž |
| Povýšení | nepoužívá se | `osascript` | `pkexec` |

**Linux běží v první verzi přes X11.** Na sezení Wayland se vynutí XWayland
(`EventLoopBuilderExtX11::with_x11` přes `NativeOptions::event_loop_builder`). Důvod: na
čistém Waylandu aplikace nezjistí globální polohu kurzoru, neumí umístit okno ani ho dát
navrch. Nativní Wayland je pozdější přírůstek.

Polohu oken řídí `ViewportBuilder::with_position` a `ViewportCommand::OuterPosition`,
úroveň `ViewportCommand::WindowLevel`.

### 12.7 Video

- Knihovna `libmpv` přes rustovou vazbu (`libmpv2`). Kreslí se přes její OpenGL render API
  do textury ve stejném OpenGL kontextu, ve kterém kreslí `egui` (`glow`).
- Nejdřív vyhodnoť hotové knihovny `egui-sharkplayer` a `mpv-engine`. Když vyhovují, použij
  je. Když ne, napiš vlastní tenkou vrstvu podle jejich vzoru.
- Hardwarové dekódování zapnuté (`hwdec=auto-safe`).
- Vše je za rozhraním `VideoSurface` se dvěma implementacemi: OpenGL (výchozí) a softwarové
  kreslení (záloha, když OpenGL kontext není).
- `libmpv` se linkuje dynamicky a přibaluje se sestavení bez GPL částí (LGPL). Na Linuxu
  se použije systémová knihovna nebo přibalená v AppImage.
- Soubory ze sdílených složek se čtou přes vlastní protokol proudu `libmpv` napojený na
  `Place::open_read`.

**macOS a OpenGL:** OpenGL je na macOS od verze 10.14 označený jako zastaralý, ale je
přítomný a termín odstranění není ohlášený. První verze na něm běží. Kreslení UI a video
plocha jsou proto za rozhraními, aby šly na Macu později vyměnit (ANGLE nad Metalem, nebo
`egui` přes `wgpu` a softwarové video). Teď se nic z toho nestaví.

### 12.8 Archivy

Modul `core::archive` se dvěma rozhraními, `ArchiveReader` a `ArchiveWriter`, a jednou
implementací na formát. Knihovny jsou synchronní, takže běží na pracovním vláknu a s
místem mluví přes most (`Place::open_read`, `Place::create`).

| K čemu | Knihovna | Poznámka |
|---|---|---|
| ZIP čtení a zápis | `zip` | AES jen pro čtení šifrovaných; pro místa bez náhodného zápisu `ZipWriter::new_stream` na vlastním vláknu |
| TAR | `tar` | |
| gzip | `flate2` | |
| bzip2 | `bzip2` | |
| xz | `lzma-rust2` | čistý Rust; ověř, že stačí pro `.tar.xz` |
| 7Z čtení | `sevenz-rust2` | čistý Rust; zápis 7Z se nepoužívá |

`MemPlace`: Zabal vytvoří položku archivu se součtem velikostí a zapamatovaným obsahem,
Rozbal ji rozloží zpět. Stačí pro demo a testy gramatiky.

### 12.9 Závislosti

Ověř aktuální verze. Licence musí být MIT, Apache-2.0, BSD, MPL nebo LGPL (dynamicky).
GPL knihovny ne.

| K čemu | Knihovna |
|---|---|
| UI | `eframe`, `egui`, `egui_extras` (funkce `glow`; výchozí je `wgpu`, tu vypni) |
| Asynchronní běh | `tokio` |
| Obrázky a náhledy | `image` |
| HEIC a HEIF | první volba čistě rustový dekodér (`heic`, `heifer` nebo `heic_decoder`); jinak `libheif-rs` s dynamicky přibaleným `libheif` a `libde265`. Rozhoduje test ve fázi F5 |
| Video a zvuk | `libmpv2` (případně `egui-sharkplayer`, `mpv-engine`) |
| Archivy | `zip`, `tar`, `flate2`, `bzip2`, `lzma-rust2`, `sevenz-rust2` (12.8) |
| Sledování složek | `notify` |
| Koš | `trash` (Windows, Linux) |
| Průchod stromem | `jwalk` nebo `walkdir` |
| Okamžitá kopie | `reflink-copy` |
| Databáze | `rusqlite` s přibaleným SQLite |
| Domovská složka | `directories` |
| Disky | `sysinfo` |
| Klíčenka | `keyring` |
| Výchozí aplikace | `open` |
| SMB | `smb` (macOS, Linux; podle S6) |
| Windows API | `windows` |
| macOS API | `objc2`, `objc2-app-kit`, `objc2-foundation` |
| X11 | `x11rb` |
| Uživatelé a skupiny | `uzers` nebo `nix` |
| Serializace | `serde`, `serde_json`, `toml` |
| Logování | `tracing` |

### 12.10 Sestavení a CI

- GitHub Actions, matice Ubuntu, macOS, Windows: `cargo fmt --check`, `cargo clippy -D
  warnings`, `cargo test --workspace`.
- Sestavení webového dema (`wasm32`) a nasazení na GitHub Pages repa aplikace při každém
  sloučení do `main`.
- Vydání při anotovaném tagu `v*` (fáze F8).

---

## 13. Testování a bezpečnost při zkoušení

- **Jádro:** jednotkové testy gramatiky (úplná tabulka), filtrů, plánování operací a
  srovnání. Vlastnostní test: libovolná posloupnost operací a jejich Zpět v opačném pořadí
  vrátí strom do původního stavu (nad `MemPlace` i nad dočasnou složkou).
- **Operace na skutečném disku** se testují jen v dočasných složkách (`tempfile`).
- **Pískoviště:** dokud Ol1n neprojde dogfood fáze F2, aplikace spuštěná bez přepínače
  pracuje jen uvnitř složky `~/CommanderTest` a mimo ni operace odmítá. Plný přístup zapíná
  přepínač `--no-sandbox`. Po F2 se výchozí chování obrátí (`--sandbox <složka>`).
- **Snímky obrazovky:** `cargo xtask shots <složka>` spustí aplikaci nad cvičnými daty v
  pevně daných scénách a uloží PNG (`ViewportCommand::Screenshot`). Scény jsou
  deterministické, bez skutečných dat. Slouží webu a obchodům.
- Dogfooding nahrazuje revizi kódu. Každá fáze proto přidává funkce po malých, samostatně
  vyzkoušitelných krocích.

---

## 14. Fáze

Každá fáze: rozsah, hotovo když, dogfood. Dogfood dělá Ol1n na svých strojích (macOS,
Windows 11, Linux).

Pořadí: F0 ověření, F1 kostra a gramatika, F2 skutečný disk, F3 Srovnat a práva, F4 archivy,
F5 otevírání a okna, F6 video, F7 sdílené složky, F8 vydání.

### F0 — Ověření rizik

Malé samostatné pokusy ve `spikes/`. Kód se zahazuje, zůstávají čísla a rozhodnutí v
`docs/decisions/F0-<S>.md` a souhrn v přírůstkovém plánu `Prompts/NN-COMMANDER_F0_PLAN.md`.
Měří se na Ol1nových strojích; u každého čísla je v záznamu název stroje a systému.

| ID | Co ověřit | Splněno když | Když ne |
|---|---|---|---|
| S1 | Tah mezi vlastními okny: stisk v jednom okně `egui`, puštění ve druhém, oběma směry; poloha a cíl pod kurzorem | 20 z 20 pokusů na všech třech systémech, chyba polohy do 8 bodů | odkladiště zůstane vnořené okno uvnitř hlavního (7.5) |
| S2 | Přichycená okna a připínáček | okno drží polohu vůči hlavnímu (zpoždění do 50 ms), je nad ním, připínáček funguje nad cizí aplikací | okna prohlížečů i odkladiště jako vnořená okna uvnitř hlavního |
| S3 | Video: `libmpv` v `egui` přes OpenGL | 1080p 60 fps plynule v jednom okně; šest oken 1080p najednou nejméně 24 fps každé; funguje na macOS | softwarové kreslení; nouzově samostatná okna `mpv` |
| S4 | Seznam 100 000 řádků, natírání a tah příkazu nad ním; průchod 200 000 souborů naplocho | čas snímku do 16 ms (95. percentil), okno při průchodu reaguje | zjednodušit řádek, omezit strop Naplocho |
| S5 | Webové demo: kostra `egui` přeložená do `wasm32` | běží v Chrome, Firefoxu a Safari, tah funguje myší i dotykem | demo jen jako nativní stažení |
| S6 | SMB na macOS a Linuxu: knihovna `smb` proti připojení systémem | výpis 10 000 položek, čtení a zápis 1 GB, přejmenování, mazání, obnova po restartu serveru; propustnost nejméně polovina oproti systému | připojení systémem a `LocalPlace` |

Hotovo když: šest záznamů s čísly a rozhodnutím. Dogfood: Ol1n přečte souhrn a potvrdí.

### F1 — Kostra a gramatika nad cvičnými daty

Celé ovládání bez dotyku skutečného disku. Výsledkem je i webové demo.

Rozsah:

1. Workspace, CI, `xtask`, katalogy textů, motiv, písmo.
2. `MemPlace` se cvičným stromem z `data/` (Stažené, Fotky 2024 až 2026 s tisíci souborů,
   Dokumenty, USB disk, sdílená složka, jeden archiv; smyšlené názvy; položky mají práva a
   vlastníka).
3. Rozložení podle 4.1. Panely, záložky, řádek místa, řazení, posun sloupce příkazů.
4. Označování podle 5.6 včetně natírání a věty při pokusu táhnout soubor.
5. Řadič tahu, `resolve`, rozsvícení cílů, duch s větou, nápovědy.
6. Čipy se dvěma řádky, formuláře, předvolby, pojistky z 6.2 a tabulka `action_settings`.
7. Nástroje: Filtr, Stejný typ, Naplocho, Hvězda, Odlož, Nová složka, Přejmenovat, Koš;
   Zabal a Rozbal nad `MemPlace` (12.8).
8. Čip Otevři. Do fáze F5 po puštění jen ukáže větu „V plné aplikaci se soubor otevře."
9. Čipy Srovnat, Práva a Vlastník jsou do fáze F3 šedé s větou „Tohle přijde později."
10. Slovesa Kopie a Přesun nad `MemPlace`, konflikty podle nastavení (9.2), fronta, žurnál
    a Zpět.
11. Odkladiště jako vnořené okno (7.5): košíky, přetažení košíku do panelu a zpět,
    historie.
12. Navigace podle 4.2 (kořeny, šipka zpět, žádná cesta nahoru) a sloupce míst podle 4.3
    (oblíbené, hvězdička, pole pro cestu, disky).
13. Perzistence (SQLite), obnova záložek po startu.
14. Ukázka při prvním spuštění.
15. `crates/web`: demo nasazené na GitHub Pages.
16. `cargo xtask shots`.

Hotovo když:

- Všechny řádky tabulek 5.4 a 5.5 mají test gramatiky. V demu jdou předvést všechny kromě
  těch, které patří pozdějším fázím (Otevři, Srovnat, Práva, Vlastník).
- Nebezpečná volba se po použití sama vrátí a po restartu není nastavená.
- Věta u kurzoru jmenuje každou nevýchozí volbu.

Dogfood:

- Bez čtení návodu označ filtrem obrázky a zkopíruj je do druhého panelu.
- Zkus táhnout soubor do druhého panelu. Nesmí se stát nic kromě věty.
- Zkus se dostat nad Domů nebo nad oblíbenou složku. Nesmí to jít.
- Přidej složku do oblíbených hvězdičkou, odeber ji a přidej jinou vložením cesty.
- Posbírej příkazem Odlož soubory ze tří složek do košíku, přetáhni košík do panelu a
  přesuň je jinam.
- Nastav Kopii na Nahradit, použij ji, ověř, že se vrátila na Ponechat obojí.
- Zkus pustit každý příkaz na každé místo. Nikde nesmí být ticho: buď akce, nebo věta.
- Vrať pět operací po sobě tlačítkem Zpět.
- Otevři demo v prohlížeči na počítači a na tabletu.

### F2 — Skutečný disk

Rozsah: `LocalPlace`, operace podle kapitoly 9 (předletová kontrola, konflikty, dočasné
soubory, pauza, zrušení), koš se Zpět na všech systémech, sledování složek, domovská složka a disky, skryté položky, chyby lidskou řečí, pískoviště.

Hotovo když: vlastnostní test operací a Zpět prochází nad dočasnou složkou na všech třech
systémech; kopie 10 000 souborů a jednoho souboru 20 GB doběhne a jde zrušit i vrátit.

Dogfood:

- Týden používat v pískovišti jako jediný správce pro složku Stažené.
- Vytáhnout USB disk uprostřed kopírování.
- Zaplnit cílový disk.
- Zkopírovat složku s 50 000 soubory, zrušit v půlce, zkontrolovat úklid.
- Po týdnu vypnout pískoviště.

### F3 — Srovnat, Práva, Vlastník

Rozsah: kapitoly 6.15 a 6.16. Srovnání jako plán nad dvěma průchody stromem, formulář,
náhled, provedení přes motor z F2. Práva a Vlastník včetně formulářů, pojistek a žurnálu.
Povýšení přes `pkexec` a `osascript` je poslední krok fáze a dá se vynechat, když se
ukáže jako nespolehlivé (pak platí věta o správci).

Hotovo když: srovnání dvou stromů o 20 000 souborech spočítá náhled do 10 s na místním
disku; druhé spuštění hned po prvním hlásí „Všechno je stejné"; žádný test nenajde cestu,
jak smazat soubor v cíli s výchozím nastavením.

Dogfood:

- Srovnat složku s fotkami na externí disk, přidat fotky, srovnat znovu.
- Upravit soubor v cíli a ověřit, že se nepřepíše.
- Zapnout Zrcadlo, ověřit červený čip, druhé potvrzení a koš. Pak ověřit, že se nastavení
  samo vrátilo na Doplnit.
- Změnit práva skriptu na spustitelný a vrátit zpět.

### F4 — Zabal a Rozbal

Rozsah: kapitoly 6.11, 6.12 a 12.8 nad skutečným diskem. Sada škodlivých vzorků pro
bezpečnost rozbalování v `tests/archives/`.

Hotovo když:

- Zabalit a rozbalit strom s 50 000 soubory vrátí shodný strom (názvy, obsah, časy změny).
- Archiv 10 GB se vytvoří i rozbalí, jde zrušit v půlce a po zrušení nezůstane dočasný
  soubor.
- Každý škodlivý vzorek skončí odmítnutím nebo přeskočením položky a nic nevznikne mimo
  cíl.
- Zpět po Zabal i po Rozbal vrátí složku do původního stavu, včetně voleb s košem.

Dogfood:

- Zabal dvacet fotek a ověř, že archiv zůstal označený.
- Rozbal stažený ZIP a 7Z ze skutečného internetu.
- Zabal složku na USB disk volbou „Do druhého panelu".
- Rozbal archiv s českými názvy vytvořený na Windows.

### F5 — Otevírání a okna

Rozsah: kapitoly 8.1 až 8.4 a 8.6. Otevři, prohlížeč obrázku včetně otočení podle EXIF a
HEIC, galerie s náhledy a mezipamětí, výchozí aplikace systému pro ostatní soubory,
tlačítko „Otevřít v systému", umístění a přichycení oken. Odkladiště se stává skutečným
oknem (7.5) a řadič tahu umí tah mezi okny (12.4).

Dekodér HEIC se vybírá testem na 200 vlastních fotkách z iPhonu. Projde ten, který načte
všechny, otočí je správně a fotku 12 Mpx načte do 300 ms. Zkouší se v pořadí z 12.9 a u
každého se ověří licence. Výsledek jde do `docs/decisions/F5-heic.md`. Když neprojde žádný,
HEIC se předává aplikaci systému a v galerii má ikonu.

Hotovo když:

- Otevři nad 10 000 označenými obrázky otevře galerii do jedné sekundy a listování stránkou
  trvá do 300 ms po prvním načtení.
- Okna drží polohu při pohybu hlavního okna.
- Záložka košíku jde přetáhnout z okna odkladiště do panelu a zpět na všech třech
  systémech. Nebo je v `docs/decisions/` zapsané, proč odkladiště zůstává vnořené.

Dogfood:

- Protřídit skutečnou složku fotek: Otevři, v galerii proklikat výběr, zkopírovat označené.
- Hýbat hlavním oknem mezi dvěma monitory s pěti otevřenými okny a s oknem odkladiště.
- Označit pět fotek a pustit Otevři, pak šest: nejdřív pět oken náhledu, potom jedna
  galerie.
- Otevřít fotky z telefonu focené na výšku, včetně HEIC: v náhledu i v galerii stojí
  správně.
- V náhledu zmáčknout „Otevřít v systému": soubor převezme aplikace systému a náhled se
  zavře.
- Pustit Otevři na PDF a na tabulku: převezme je aplikace systému.
- Označit dvacet PDF a pustit Otevři: jedna galerie s ikonami, žádných dvacet oken.

### F6 — Video a zvuk

Rozsah: kapitola 8.5 a připínáček z 8.6. Pravidlo zvuku. Dlaždice videa v galerii.

Hotovo když: platí čísla z S3 v hotové aplikaci; připnuté okno zůstane nad cizí aplikací
na všech třech systémech.

Dogfood: otevřít pět videí najednou a šesté přidat puštěním Otevři na jeho řádek; jedno
připnout a pracovat v jiné aplikaci; přehrát mkv, mov, mp4 a webm z vlastních souborů.

### F7 — Sdílené složky

Rozsah: kapitola 10.3 podle rozhodnutí S6. Přidání, klíčenka, čip v místech, vlastní koš,
obnova spojení, přehrávání proudem.

Hotovo když: kopie, přesun, koš se Zpět, Naplocho i Srovnat fungují mezi místním diskem a
sdílenou složkou na všech třech systémech.

Dogfood: srovnat fotky na NAS; přehrát video z NAS; vypnout Wi-Fi uprostřed kopírování a
zase zapnout.

### F8 — Balení a vydání

Rozsah:

- macOS: podepsaný a notarizovaný DMG, univerzální binárka (arm64 a x86_64).
- Windows: podepsaný instalátor nebo zip s přibaleným `libmpv`.
- Linux: AppImage pro x86_64 a aarch64.
- Názvy souborů ve vydání musí sedět na pravidla webu `ol1n.now` (`scripts/fetch-artifacts.sh`):
  macOS obsahuje `macos` nebo končí `.dmg`, Windows obsahuje `windows` nebo končí `.exe` či
  `.msi`, Linux končí `.AppImage`. Například `commander-v1.0.0-macos.dmg`.
- Ikona aplikace, stránka s licencemi použitých knihoven, kontrola aktualizací jen jako
  odkaz na stránku (žádné automatické stahování).
- Skutečné snímky obrazovky přes `cargo xtask shots` pro web.

Hotovo když: čistý počítač každého systému aplikaci nainstaluje a spustí bez varování, která
jdou odstranit podpisem.

---

## 15. Rizika a záložní cesty

| Riziko | Dopad | Záloha |
|---|---|---|
| Tah mezi vlastními okny nejde spolehlivě zachytit | přetažení košíku z okna odkladiště do panelu | S1; odkladiště jako vnořené okno |
| Otevření příkazem je méně zřejmé než dvojklik | první minuta s aplikací | Otevři je první mezi nástroji a je třetím krokem úvodní ukázky; sledovat v dogfoodingu |
| Začátečník zkusí táhnout soubor | zmatení | tah po řádcích jen označuje a věta z 5.6 řekne, co dělat; sledovat v dogfoodingu |
| Okno odkladiště není vidět a uživatel na košík zapomene | zapomenutý výběr | shrnutí na čipu Odlož (7.2) |
| Bez cesty nahoru se uživatel nedostane ke složce, kterou nemá v oblíbených | zaseknutí | pole pro vložení cesty, Domů, disky a síť ve sloupci míst; sledovat v dogfoodingu |
| Wayland neumí polohu oken a navrch | přichycení, připínáček | Linux přes XWayland; na zlomkovém měřítku může být obraz méně ostrý |
| Apple odstraní OpenGL | celé UI na macOS | rozhraní z 12.7; ANGLE nebo `wgpu` |
| `libmpv` a šest oken najednou | výkon | softwarová záloha, nižší rozlišení dlaždic |
| Čistě rustový SMB klient je nezralý | síť na macOS a Linuxu | připojení systémem |
| Povýšení přes `pkexec` a `osascript` | Vlastník | věta o správci |
| Dekodér HEIC nejde přibalit nebo je pomalý (licence HEVC, sestavení na třech systémech) | fotky z iPhonu bez vestavěného náhledu | test ve fázi F5; záloha je aplikace systému a ikona v galerii |
| Škodlivý archiv | zápis mimo cílovou složku, zaplněný disk | šest kontrol z 6.12, každá s testem |
| Aplikaci nejde ovládat klávesnicí ani čtečkou obrazovky | přístupnost | vědomé rozhodnutí D3; každý tah je v jádru `Intent`, takže jiné ovládání jde přidat bez přestavby |

---

## 16. Otevřené body s výchozí volbou

Stavba na ně nečeká. Platí výchozí volba, dokud Ol1n neřekne jinak.

| Bod | Výchozí volba |
|---|---|
| Konečný název a ikona | pracovní „Commander", ikona: dva modré panely |
| Licence zdrojového kódu | zatím neurčena; repo veřejné, bez licenčního souboru |
| Názvy příkazů Otevři a Odlož | navrhl plán |
| Natírání tahem kdekoli po řádku | ano; zaškrtávátko zůstává jako ukazatel a jako cíl kliku u složek |
| „Do nového košíku" platí na jedno použití | ano |
| Odkladiště nejdřív vnořené, od F5 skutečné okno | ano |
| Zvukové soubory | vestavěný přehrávač jako u videa |
| Animovaný GIF | v náhledu první snímek |
| Titulky u videa | výchozí chování `libmpv`, bez ovládání v okně; ověřit ve fázi F6 |
| RAW fotky | bez vestavěného náhledu, otevře je aplikace systému |
| Po „Otevřít v systému" se vestavěný náhled zavře | ano |
| Klik na místo ho otevře v sousedním panelu | ano |
| Disky a Síť ve sloupci míst pod oblíbenými | ano |
| Šipka zpět v panelu je bez slova | ano, aby se nepletla s tlačítkem Zpět ve frontě |
| Pravý panel není zrcadlový | ano |
| Webové demo | zůstává, dokud Ol1n neřekne jinak |
| Práva a Vlastník pod „Více" | ano, sbalené |
| Povýšení u Vlastníka | ano, jako poslední krok F3 |
| RAR | nerozbaluje se. Kandidáti na později: `unrar` (obal knihovny RARLAB s vlastní licencí), `rars` (čistý Rust, ověřit licenci a zralost) |
| Heslo při balení | není |
| České názvy ve starých ZIP bez příznaku UTF-8 | čte se podle výchozího chování knihovny `zip`; když dogfood ukáže rozsypané názvy, vznikne přírůstek |
| Vlastní předvolby uživatele | nejsou; pamatuje se jen poslední nastavení |

---

## 17. Později (samostatné přírůstkové plány)

Nestaví se teď. Uvedeno jen proto, aby se dnešní návrh nezavřel cestu.

- Pomoc s místem na disku: přehled, co zabírá; „odložit na externí disk" jako vratná
  operace s odkazem; sloveso Odkaz.
- Upload do prohlížeče: košík přetažený do webové stránky (systémový tah přes knihovnu
  `drag` na macOS a Windows; na Linuxu z okna `winit` chybí).
- Vlastní náhled PDF a textových souborů.
- Animované GIFy, ovládání titulků u videa, náhled RAW fotek.
- Archivy: RAR, heslo při balení, procházení archivu jako složky.
- Dávkové přejmenování (očíslovat, přidat datum) jako vlastnosti Přejmenovat.
- Přejmenování košíku a příkazy puštěné přímo na okno odkladiště.
- Zobrazení seznamu jako mřížky náhledů.
- Automatické hledání sdílených složek v síti.
- Obousměrné srovnání a uložené dvojice složek.
- Nativní Wayland.
- Vlastní agent pro síť bez nastavování sdílení.
- Vysunutí výměnného disku.
- Návrhy častých cílů podle místní historie.
- Další jazyky.
