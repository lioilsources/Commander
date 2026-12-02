# 02-COMMANDER_F0_PLAN.md — souhrn ověření rizik (F0), průběžný

Přírůstek k `01-COMMANDER_PLAN.md`, kapitola 14 (F0). Stav k 2026-12-01.

| ID | Výsledek | Rozhodnutí | Záznam |
|---|---|---|---|
| S4 | M2: klid 3,7 ms, natírání p95 9,9 ms, tah p95 4,0 ms (100 000 řádků + naplocho 200 000) | splněno; jádro dostalo jmenný index a mezipaměť řádků | `docs/decisions/F0-S4.md` |
| S5 | core i ui se překládají pro wasm32, demo běží v Chrome | demo zůstává webové | `docs/decisions/F0-S5.md` |
| S1, S2, S3, S6 | neměřeno, potřebují tři systémy, `libmpv` a NAS | F1 staví vnořené odkladiště (záloha z 7.5) | `docs/decisions/F0-pending.md` |

Pro Ol1na:

1. Změřit S4 na Windows 11 a Linuxu: `cargo run --release -p commander-ui --example frame_time`.
2. Otevřít webové demo ve Firefoxu, Safari a na tabletu (S5).
3. S1 a S2 před F5, S3 před F6, S6 před F7.

Kapitolu 2 nic z toho nemění.
