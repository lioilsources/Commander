# F0 · S1, S2, S3, S6 — čekají na Ol1novy stroje

Plán chce čísla ze všech tří systémů (macOS, Windows 11, Linux) a u každého název stroje. Tahle
session běžela na jediném Macu bez přístupu k ostatním strojům a bez NAS, proto:

| ID | Stav | Co je potřeba |
|---|---|---|
| S1 tah mezi vlastními okny | neměřeno | dva `egui` viewporty, 20 pokusů na systém. Do výsledku platí záloha z plánu: odkladiště je vnořené okno (7.5), tak ho F1 i staví. |
| S2 přichycená okna, připínáček | neměřeno | patří k F5; do té doby vnořená okna |
| S3 libmpv v egui | neměřeno | vyžaduje `libmpv` na všech systémech; patří před F6 |
| S6 SMB knihovna `smb` vs. systém | neměřeno | vyžaduje NAS; patří před F7 |

F1 na žádném z nich nezávisí: běží nad `MemPlace` a odkladiště je vnořené.
