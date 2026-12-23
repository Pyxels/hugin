# BLS 4.0

`bls.tsv` holds the 7,137 foods of the Bundeslebensmittelschlüssel that Hugin searches, and is not under Hugin's licence.

> Max Rubner-Institut (2025): Bundeslebensmittelschlüssel (BLS), Version 4.0 - Deutsche Nährstoffdatenbank. Karlsruhe. DOI: 10.25826/Data20251217-134202-0

Licence: [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Source: <https://blsdb.de/download>.

Changed by `slim.py`:

- Kept: code, German name, and per 100 g the kcal, protein, fat, carbs, fibre, sugar and salt, rounded to two decimals.
- Traces and amounts below the detection limit are 0. A missing value is empty.
- Dried pulses, which the BLS calls only "reif", end in "reif, getrocknet" ("Linse reif, getrocknet").
- Left out: three additives without a fat value (glutamate, E 450, E 501).

A new release: run `slim.py` on it. The tests name the codes in `everyday.tsv` that are gone. Foods logged under such a code keep working from their entries, and recipes keep their values.

`everyday.tsv` is Hugin's own: a word and the codes of the foods meant by it, the likeliest first and raw before cooked. Add a word when its search puts the wrong food first.
