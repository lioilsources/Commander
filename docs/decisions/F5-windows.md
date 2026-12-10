# F5 — Otevírání a okna: rozhodnutí

1. **Model oken je v `core::open`** (čistá data, i pro web). Otevři rozhoduje podle počtu
   souborů (do pěti každý zvlášť, od šesti jedna galerie). Šipky v náhledu jdou po obrázcích
   složky, ze které se otevíral, nebo po obrázcích galerie. Klik na dlaždici přepíná označení
   ve zdrojové záložce, jen dokud ukazuje tutéž složku.
2. **Okna jsou okna systému** (egui viewporty, `show_viewport_immediate`). Na webu a při
   snímcích obrazovky (`embed_viewports`) se kreslí jako plocha v hlavním okně, s vlastní
   lištou. Ta pohltí kliky, aby nepropadly do panelů pod ní.
3. **Přichycení k hlavnímu oknu** (8.6): každé okno si drží posun vůči hlavnímu oknu.
   - **Posun hlavního okna:** okna jdou s ním a zastaví se o okraj obrazovky.
   - **Tah okna:** posun se přepíše a okno se přichytí do 16 bodů k hraně hlavního okna
     nebo obrazovky.
   - **Umístění:** první okno jde vedle hlavního okna, na stranu s víc místem. Když vedle
     není 360 bodů, jde přes pravý horní roh. Další okna se kaskádují o 32 bodů. Poloha a
     velikost posledního zavřeného okna každého druhu se ukládá (tabulka `windows`).
   - **Minimalizace hlavního okna** okna skryje; s obnovením se vrátí.
4. **„Vždy nad hlavním oknem"** bez nativních API: dokud je Commander aktivní aplikace (zaměřené
   hlavní okno nebo kterékoli jeho okno), mají okna náhledu a galerie úroveň „nad ostatními",
   takže je kliknutí do hlavního okna nepřekryje. Po přepnutí do jiné aplikace se vrátí na
   normální úroveň a cizí aplikace nezakrývají. Připnutá okna (F6) zůstávají nahoře vždy.
5. **Odkladiště zůstává vnořené** v hlavním okně (plan 7.5 to dovoluje). Tah záložky košíku
   mezi okny potřebuje řadič tahu přes víc viewportů a globální polohu kurzoru
   (`Platform::global_cursor_pos`). To je samostatná práce, která by zdržela otevírání
   souborů. Vnořené odkladiště umí všechno ostatní a tah do panelů z něj funguje.
6. **Obrázky dekóduje `image`** na třech pracovních vláknech aplikace: JPEG, PNG, GIF (první
   snímek), WebP, BMP, TIFF. Otočení podle EXIF jde přes `orientation()` a
   `apply_orientation()`, jen jednou. Náhledy galerie se ukládají jako PNG do `thumbs/` vedle
   databáze. Klíčem je cesta, velikost, čas změny a strana. Měření na M2 (release): fotka
   12 Mpx pro prohlížeč za 0,22 s; strana galerie (10 náhledů) poprvé za 0,28 s, z
   mezipaměti za 4 ms.
7. **HEIC** zatím nemá dekodér: test na 200 vlastních fotkách z iPhonu potřebuje Ol1novy
   fotky (plan F5). Do té doby HEIC (a RAW) náhled nenačte. Soubor převezme systém a fronta
   to řekne. V galerii má dlaždice ikonu druhu.
8. **Video a zvuk** otevírá do F6 aplikace systému; v galerii mají ikonu.
9. **Cvičný strom** nemá obsah souborů: náhled a galerie kreslí zástupný obrázek z názvu.
   Soubory, které by převzal systém, ohlásí fronta.
