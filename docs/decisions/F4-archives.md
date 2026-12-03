# F4 — Zabal a Rozbal na disku: rozhodnutí

1. **Modul je v `platform::archive`**, ne v `core`. Knihovny archivů pracují se soubory a v
   `core` (wasm) nejsou potřeba. Cvičný strom dál používá model archivu v `MemFs` (12.8
   `MemPlace`). Rozhraní `ArchiveReader` a `ArchiveWriter` z 12.8 nahrazuje jeden průchod
   `Extractor`, přes který jde každá položka každého formátu. Bezpečnostní pravidla tak
   žijí na jednom místě.
2. **Rozbalování jde nejdřív do soukromé složky** `.<název>.unpack.part` v cíli a teprve hotový
   výsledek se přesune na místo podle nastavení (vlastní složka, přímo, konflikty). Zrušení
   nebo odmítnutí archivu tu složku smaže a v cíli nezůstane nic. Kontrola „nic mimo cíl" se
   dělá proti ní: názvy (`safe_rel`), rodičovská složka po `canonicalize` a cíle odkazů
   (lexikálně).
3. **Formát se pozná podle obsahu** (`detect`): ZIP, 7Z, RAR, gzip, bzip2 a xz podle prvních
   bajtů. U komprimovaných proudů se podle rozbalené hlavičky rozhodne, jestli jde o TAR nebo
   o jeden soubor. Starý TAR bez značky `ustar` se pozná podle kontrolního součtu hlavičky.
   Grammar na disku pustí Rozbal na soubor s příponou archivu; obsah ověří vykonavatel.
4. **Časy v ZIPu:** DOS čas v místním čase (posun z hodin aplikace, `offset` v úloze) a k tomu
   rozšířené časové razítko 0x5455 v UTC. Čtení dává přednost razítku, takže okruh tam a zpět
   vrací přesné časy.
5. **Bomby:** u ZIPu a 7Z se před rozbalením sečtou deklarované velikosti a porovnají s volným
   místem. Položka, která zapíše víc, než tvrdí, se zastaví a smaže. Proudy bez deklarované
   velikosti (`.gz`, `.bz2`, `.xz`) hlídají volné místo každých 16 MB.
6. **Odkazy:** symbolický odkaz vznikne jen s relativním cílem, který leží uvnitř. Pevný odkaz
   jen na položku zapsanou dříve z téhož archivu. Na Windows se odkazy přeskakují. Zařízení
   a roury se nevytvářejí nikdy. Práva se berou jen do `0o777`, vlastník si vždy nechá čtení a
   zápis.
7. **Heslo** k šifrovanému ZIPu (AES i ZipCrypto) a 7Z se ptá list s polem pro heslo. Rozbalení se
   pak spustí znovu s heslem. Špatné heslo vrátí větu a pole zůstane. Heslo žije jen v UI a v
   běžící úloze (`#[serde(skip)]`), nikam se neukládá.
8. **Vzorky škodlivých archivů** se generují v testu (`crates/platform/tests/archives/samples.rs`),
   aby byl každý bajt vidět ve zdrojáku. V repu tak nejsou binární soubory.
9. **Měření (M2, release):** 50 000 souborů zabalit a rozbalit: ZIP 13,6 s, TAR.GZ 18,9 s; strom
   je shodný (názvy, obsah, časy). Archiv 10 GiB (externí točivý disk, rychlá komprese):
   - ZIP: zabalení 164 s, rozbalení 158 s;
   - TAR.GZ: zabalení 153 s, rozbalení 200 s;
   - zrušení zabalení i rozbalení v půlce nenechá `.part` ani rozbalovací složku.

   Test: `crates/platform/tests/big.rs`.
