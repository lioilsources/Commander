# F6 — Video a zvuk: rozhodnutí

1. **libmpv se načítá až za běhu** (`libloading`, `platform::media`), ne linkuje. Aplikace se
   přeloží a běží i bez něj; video a zvuk pak převezme aplikace systému (8.2) a fronta to řekne.
   CI ani balíčky na libmpv nezávisí. Hledá se:
   - v `COMMANDER_LIBMPV`;
   - vedle programu (`../Frameworks` v balíčku pro macOS);
   - v Homebrew (`/opt/homebrew/lib`, `/usr/local/lib`);
   - jako `libmpv.so.2` nebo `libmpv-2.dll` v systému.
2. **Vlastní tenké napojení místo `libmpv2`.** Potřeba je 13 funkcí z `client.h` a `render.h`.
   Vlastní napojení se obejde bez sestavení proti hlavičkám a je jasné, co se volá.
3. **Softwarové vykreslování** (`MPV_RENDER_API_TYPE_SW`, formát `rgb0`). Každý přehrávač má
   vlastní vlákno: na signál od mpv vykreslí snímek do bufferu (nejvýš 1920 × 1080) a UI ho
   nahraje jako texturu. Funguje stejně v hlavním okně i v libovolném okně systému a nevyžaduje
   sdílení kontextu OpenGL mezi viewporty. Dekódování jde přes `hwdec=auto-copy`.
4. **S3 změřeno na M2** (mpv 0.42.0, release):
   - pět přehrávačů 1080p30 najednou (testovací obraz `lavfi`), každý drží 30,0 fps;
   - start souboru do prvního snímku zhruba 0,4 s.

   Test: `cargo test -p commander-platform --release --lib media::tests::s3 -- --ignored`.
   Windows a Linux změří Ol1n.
5. **Pravidlo zvuku** je v modelu (`core::open`): nově otevřené okno hraje nahlas a ostatní
   ztlumí. Ztlumení jde u každého okna přepnout. Model drží jen `muted`. Přehrávač se mu
   přizpůsobí, když UI chce snímek.
6. **Připínáček** nastaví oknu úroveň „vždy navrchu" (`WindowLevel::AlwaysOnTop`). Připnuté okno
   zůstane vidět i při minimalizaci hlavního okna a dál jde s ním.
7. **Ovládání v okně:**
   - klik na obraz přehrává a pozastavuje, tlačítko přehrát/pauza je kreslené;
   - časová osa jde táhnout (přetočí se po puštění), hlasitost je proužek;
   - tlačítka Ztlumit/Zvuk, Připnout, Otevřít v systému, Celá obrazovka (jen video) a Zavřít.

   Zvukový soubor má okno 420 × 120 bez obrazu.
8. **Titulky** nechávají výchozí chování mpv (vložené a soubor stejného jména vedle videa).
9. **Dlaždice videa v galerii** ukazuje první snímek: krátký ztlumený přehrávač mpv ho vykreslí,
   uloží se mezi náhledy (`thumbs/`) a přes něj je trojúhelník přehrávání. Bez libmpv zůstane
   ikona.
10. **Balíčky zatím libmpv nepřibalují.** macOS potřebuje `brew install mpv`, Linux balík `libmpv2`.
    Přibalení (dylibbundler pro macOS, `libmpv-2.dll` pro Windows) patří k F8.
