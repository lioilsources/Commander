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
10. **Balíčky přibalují libmpv bez GPL částí** (rozhodnutí 3. 12. 2026):
    - **Sestavení:** `.github/workflows/libmpv.yml` postaví ffmpeg bez `--enable-gpl` a mpv
      s `-Dgpl=false` (macOS arm64, Linux x86_64 a aarch64, Windows x86_64).
    - **Závislosti:** knihovny, které libmpv potřebuje, se sesbírají.
      - macOS: přes dylibbundler.
      - Linux: přes záznamy NEEDED, bez systémových knihoven (libc, GL, X, ALSA/Pulse).
      - Windows: přes ldd v MSYS2.
    - **Kontrola licencí:** licence každé přibalené knihovny se ověří a knihovna jen pod GPL
      sestavení zastaví. Výjimky, kde balík uvádí GPL kvůli nástrojům a ne kvůli knihovně, jsou
      vyjmenované se zdůvodněním (libintl, fribidi, lcms2, běhové knihovny GCC s výjimkou).
    - **Archiv:** výsledek je na předvydání `libmpv-lgpl-0.42.0`. V každém archivu je `LIBRARIES.md`
      (knihovna, původ, licence), `SOURCES.txt` a texty licencí.
    - **Vydání:** `release.yml` archiv stáhne a `xtask package` ho dá do `Contents/Frameworks`
      (macOS), vedle programu (Windows) a do `usr/lib` (AppImage). Balíček pak ověří, že se libmpv
      načte (`commander --media-check`).
    - **LGPL:** libmpv se načítá dynamicky a jde vyměnit za jiný build (`COMMANDER_LIBMPV`).
    - **Intel Mac:** knihovna je jen pro arm64. Na Intel Macu se video předá systému.
