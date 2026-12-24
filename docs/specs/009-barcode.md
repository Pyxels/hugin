---
status: done
---

# Barcode and Open Food Facts

Scan a packaged product, or look it up by name, and add it to the plate with the values from Open Food Facts.

## Behaviour

Scan
- "Barcode" on the Add food screen opens the camera and reads EAN and UPC codes. The number can also be typed. Without camera permission only typing is offered.
- A code already on the phone is found offline, own foods first. Otherwise Hugin asks Open Food Facts for this one product and keeps the result.
- A found product opens the amount sheet with its values and the last amount, else one serving, else 100 g or ml. The serving becomes a portion when it is given in g or ml.
- An unknown product, or one without kcal or a macro, opens the own-food form with the code and the known values filled in. The next scan finds it.
- Codes of 12 or 13 digits starting with 2 are shop labels for weighed goods: the form opens without a lookup.

Search by name
- Below the local results, "Search Open Food Facts" sends the text when tapped, never while typing. Choosing a hit loads the product by its code.

Values
- Values Open Food Facts only estimated are left out. A missing value stays unknown, never 0.
- "100 g" on a product sold in ml means 100 ml for drinks, milk, oils, sauces and vinegars. Anything else, such as ice cream, stays per 100 g.
- When kcal and macros clearly contradict each other, the sheet shows a warning. Any product can be corrected; the correction is kept and never overwritten.
- A product older than 90 days is refreshed when scanned online.

Network
- Requests carry only the app name and version, the code or the search text. Offline, too many requests and service down have their own texts, and logging by hand always works.
- Settings credit Open Food Facts and the ODbL with links. Product images are not loaded.

## Acceptance

- [x] A known product scans and logs offline; an unknown one is logged from the form and found on the next scan.
- [x] Rust tests cover parsing (kJ only, estimated, missing, per serving, drinks), the contradiction check, code validation and which copy wins, with made-up records.

## Out of scope

- Contributing to Open Food Facts, an offline copy of it, allergens and scores.

## Design

- `screens/add-food`. Camera and warnings: derived.
