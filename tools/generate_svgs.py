import csv
from pathlib import Path

SVG_DIR = Path("svg")
SVG_DIR.mkdir(exist_ok=True)

hardcoded = {
    "A001": '<path d="M 400 100 L 400 900 L 600 900 L 600 100 Z"/>', # BE
    "A010": '<path d="M 500 100 L 300 800 L 700 800 Z"/>',           # KA
    "A011": '<path d="M 200 100 L 200 800 L 700 800 L 700 600 L 400 600 L 400 100 Z"/>', # EL
    "V001": '<path d="M 500 900 L 300 100 L 700 100 Z"/>',           # A
    "V006": '<path d="M 450 100 L 450 800 L 550 800 L 550 100 Z"/>', # I
    "L005": '<path d="M 250 200 L 500 500 L 250 800 Z"/><path d="M 750 200 L 750 800 L 500 500 Z"/>', # LIKQ
}

def generic_path(kind, num):
    w = 200 + (num * 15) % 300
    h = 200 + (num * 25) % 300
    x1, y1 = 500 - w/2, 500 - h/2
    x2, y2 = 500 + w/2, 500 + h/2
    if kind == "consonant":
        return f'<path d="M {x1} {y1} L {x2} {y1} L {x2} {y2} L {x1} {y2} Z"/>'
    elif kind == "vowel":
        return f'<path d="M {x1} {y1} L {x2} {y1} L {x2} {y2} L {x1} {y2} Z"/>'
    elif kind == "ligature":
        return f'<path d="M {x1} {y1} L {x2} {y1} L {x2} {y2} Z"/><path d="M {x1} {y1} L {x1} {y2} L {x2} {y2} Z"/>'
    elif kind == "separator":
        return '<path d="M 450 450 L 550 450 L 550 550 L 450 550 Z"/>'
    elif kind == "numeral":
        if num == 1: return '<path d="M 450 200 L 550 200 L 550 800 L 450 800 Z"/>'
        elif num == 5: return '<path d="M 300 800 L 700 200 L 800 200 L 400 800 Z"/>'
        elif num == 10: return '<path d="M 300 200 L 400 200 L 700 800 L 600 800 Z"/><path d="M 600 200 L 700 200 L 400 800 L 300 800 Z"/>'
        else: return '<path d="M 200 500 L 800 500 L 800 600 L 200 600 Z"/>'
    return ""

with open("mapping/alphabet.csv", encoding="utf-8") as f:
    reader = csv.DictReader(f)
    for row in reader:
        id, kind = row["id"], row["kind"]
        num = int(''.join(filter(str.isdigit, id)) or 1)
        content = hardcoded.get(id, generic_path(kind, num))
        svg = f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1000 1000">\n  {content}\n</svg>'
        (SVG_DIR / f"{id}.svg").write_text(svg, encoding="utf-8")
print("done")
