# F3 — Srovnat, Práva, Vlastník: rozhodnutí

1. **Plán je čistá funkce** `core::sync::plan(zdroj, cíl, položky, nastavení)` nad dvěma výpisy
   (`SyncEntry`: relativní cesta, složka, velikost, čas změny). Disk dodá výpisy přes
   `platform::attrs::sync_entries`, cvičný strom přes `sync_ops::mem_entries`. Díky tomu jde
   gramatiku i bezpečnost testovat bez disku a Srovnat funguje i ve webovém demu.
2. **Náhled se počítá mimo vlákno UI.** Model pošle `Action::PlanSync`, aplikace spustí výpočet ve
   vlastním vlákně a výsledek vrátí jako `Intent::SyncPlanned`. Mezitím fronta říká „Počítám, co se
   má srovnat…". Měření: náhled nad 2 × 20 320 položkami trvá na M2 0,14 s (plán: do 10 s),
   `cargo test -p commander-platform --release --test f3 -- --ignored`.
3. **Kroky plánu jsou po položkách** (`MakeDir`, `Copy`, `Update`, `Delete`), ne po celých nových
   složkách, aby nastavení „včetně skrytých" platilo i uvnitř nových složek. Zpět zaznamená jen
   nejvyšší vytvořenou položku; co vzniklo uvnitř nové složky, odejde s ní.
4. **Mazání** (Zrcadlo) maže jen nejvyšší přebývající položky a počítá i jejich obsah. Druhé
   potvrzení přijde nad 20 položek nebo nad 10 % cíle. Mazání i přepisovaná starší verze jdou
   do koše.
5. **Skryté** jsou pro Srovnat položky začínající tečkou (i kdekoli v cestě). Skryté v cíli se bez
   „Včetně skrytých" nikdy nemažou. Systémový příznak skrytosti (macOS, Windows) Srovnat zatím
   nečte.
6. **Mezi náhledem a spuštěním** se nic nepřepíše naslepo: když se v cíli mezitím objeví soubor,
   který měl být nový, krok se přeskočí a nahlásí.
7. **Vlastník bez povýšení.** Změna skupiny na vlastní skupinu proběhne přímo (`lchown`). Změna
   vlastníka nebo cizí skupiny vrací „Na změnu vlastníka je potřeba správce počítače."
   Povýšení přes `pkexec` a `osascript` plán dovoluje vynechat; zatím chybí. Formulář plní
   uživatele s přihlášením (uid ≥ 500) a skupiny, jichž je uživatel členem (`uzers`).
8. **Práva** mění nejdřív obsah, pak složku (složka bez `x` by obsah zamkla). Zpět vrací původní
   bity každé položky. Na Windows se z bitů použije jen zápis vlastníka (příznak „Jen pro čtení");
   vlastní formulář s jediným přepínačem zatím chybí.
9. **Pojistky:** systémové kořeny (`/`, `/bin`, `/etc`, `/usr`, `/var`, `/System`, `/Library`,
   `/Applications`, kořen disku) se odmítnou vždy, domovská složka s „včetně obsahu". Na disku
   platí i pískoviště.
