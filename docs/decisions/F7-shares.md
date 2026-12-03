# F7 — Sdílené složky: rozhodnutí

1. **S6: připojení systémem**, záložní cesta z plánu 10.3. Sdílenou složku připojí systém a
   Commander s ní pracuje jako s místním diskem. Kopie, přesun, koš se Zpět, Naplocho, Srovnat,
   archivy i přehrávání videa proudem tak fungují bez další práce.
   - **Proč ne knihovna `smb`:** měření potřebuje heslo k NASu, které Commander nemá a mít
     nechce. Systém ho drží v klíčence a sám se ptá.
   - **Proč stačí systém:** připojení přežije restart serveru i aplikace a znovu se připojí samo.
2. **Měření na vlastním NASu přes Wi-Fi z M2 (jen čtení):**
   - výpis a `stat` 182 položek: 0,30 s;
   - čtení 1 GiB: 16 MiB/s, což je strop spojení, ne Commanderu.

   Zápis 1 GB a výpis 10 000 položek se nedělaly, protože by zapisovaly na NAS. Udělá je dogfood.
3. **Sdílené složky v části SÍŤ:**
   - Commander je čte z tabulky připojení systému: macOS `mount`, Linux `/proc/self/mounts`.
     `sysinfo` síťová připojení na macOS nehlásí.
   - Rozpoznává souborové systémy smbfs, cifs, smb3, nfs, nfs4, afpfs, webdav, gvfs a 9p.
   - Jméno je „pool (nas)".
   - Automatické hledání v síti to není (kapitola 17), jen to, co systém už připojil.
4. **„+ Sdílená složka"** přijme `\\server\složka`, `smb://server/složka` i `server/složka`:
   - **macOS:** `mount volume` přes `osascript`. Adresa jde jako argument skriptu, nikdy do
     textu skriptu. Heslo se zeptá a uloží systém.
   - **Linux:** `gio mount`. Složka je v `/run/user/<uid>/gvfs/...`.
   - **Windows:** cesta `\\server\složka` přímo, když už je k ní přihlášení. `WNetAddConnection2`
     s vlastním heslem zatím chybí.

   Přidané složky se pamatují (`extra_shares`) a po startu se vrátí.
5. **Koš na sdílené složce** je skrytá složka `.commander-kos` v jejím kořeni (`RoutedTrash`).
   Lístek nese cestu v koši, takže Zpět položku vrátí. Souhrn před mazáním vždy řekne, kam
   položky jdou.
6. **Výpadek spojení:**
   - znovu se připojuje systém;
   - kopírování souboru, které selže kvůli spojení (časový limit, přerušené či zastaralé spojení
     se sdílenou složkou), se pozastaví s větou „Čekám na spojení se sdílenou složkou";
   - každé 2 s ověří, že zdroj i cíl zase odpovídají, pak soubor zkopíruje znovu od začátku
     přes `.part`;
   - Zrušit funguje i během čekání;
   - jiné chyby (práva, chybějící soubor) zůstávají chybami položek podle 9.5.
7. **Sledování složek** na sdílené složce `notify` spolehlivě nedostává. Panel se obnoví po
   každé operaci Commanderu; změny od jiných se ukážou po vstupu do složky.
