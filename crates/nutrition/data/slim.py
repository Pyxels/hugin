"""Makes bls.tsv from the data xlsx of a BLS release (https://blsdb.de/download):

nix-shell -p 'python3.withPackages (p: [p.openpyxl])' --run 'python3 slim.py BLS_4_0_Daten_2025_DE.xlsx > bls.tsv'
"""

import sys

import openpyxl

COLUMNS = ["ENERCC", "PROT625", "FAT", "CHO", "FIBT", "SUGAR", "NACL"]


def number(value):
    """A trace or an amount below the detection limit counts as 0, a missing value stays empty."""
    text = str(value).strip()
    if text == "-":
        return ""
    if text == "TR" or text.startswith("<"):
        return "0"
    return f"{round(float(text), 2):g}"


def name(code, text):
    """Pulses that are only "reif" are the dried ones."""
    text = " ".join(text.split())
    is_dried = code.startswith(("G7", "H7")) and text.endswith(" reif")
    return f"{text}, getrocknet" if is_dried else text


rows = openpyxl.load_workbook(sys.argv[1], read_only=True).active.iter_rows(values_only=True)
head = [str(cell).split(" ")[0] for cell in next(rows)]
columns = [head.index(name) for name in COLUMNS]
for row in rows:
    values = [number(row[column]) for column in columns]
    if "" in values[:4]:
        print("left out:", row[1], file=sys.stderr)
        continue
    print(row[0], name(row[0], row[1]), *values, sep="\t")
