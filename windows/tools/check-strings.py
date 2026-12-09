"""Lists texts of the Windows app that have no English translation.

German texts are the keys. A text is translated when core/src/i18n_en.rs (shared with the egui app)
or windows/Kintree/Strings/windows.json has it. Usage: python windows/tools/check-strings.py [--json]
(--json prints the missing texts as a JSON object to paste into windows.json). Exit code 1 if any are missing.
"""
import json
import pathlib
import re
import sys

root = pathlib.Path(__file__).resolve().parents[2]
app = root / "windows" / "Kintree"

core = set(m.group(1) for m in re.finditer(r'^\s*\("((?:[^"\\]|\\.)*)",\s*"', (root / "core/src/i18n_en.rs").read_text(encoding="utf-8"), re.M))
win = json.loads((app / "Strings/windows.json").read_text(encoding="utf-8"))

patterns = [
    r'\bT\("((?:[^"\\]|\\.)*)"',            # T("…"), I18n.T("…")
    r'\bTf\("((?:[^"\\]|\\.)*)"',           # Tf("…"), I18n.Tf("…")
    r'\bMenuItem\("((?:[^"\\]|\\.)*)"',     # menu entries
    r'\("[a-z_]+", "([^"]+)", (?:Glyph|"\\u)',          # (key, label, glyph) tables
    r'\("[a-z_]+", "([^"]+)"\)',                          # (key, label) tables
    r'\("[A-Za-z+0-9 …]+", "([^"]+)"\)',                  # shortcut list
    r'\("[a-z]+", \("([^"]+)", "([^"]+)"',               # kinds table (title, singular)
]
found = set()
for f in app.glob("*.cs"):
    text = f.read_text(encoding="utf-8")
    for p in patterns:
        for m in re.finditer(p, text):
            for g in m.groups():
                if g and re.search(r"[A-Za-zÄÖÜäöüß]", g):
                    found.add(g.replace('\\"', '"'))

# key names from the shortcut localisation and language names stay as they are
IGNORE = {"Strg", "Umschalt", "Del", "Deutsch", "English"}
found -= IGNORE
missing = sorted(s for s in found if s not in core and s not in win)
unused = sorted(k for k in win if k not in found)
if "--json" in sys.argv:
    print(json.dumps({s: "" for s in missing}, ensure_ascii=False, indent=2))
else:
    print(f"{len(found)} texts, {len(missing)} without English")
    for s in missing:
        print("  " + s)
    if unused:
        print(f"{len(unused)} entries in windows.json are not used:")
        for s in unused:
            print("  " + s)
sys.exit(1 if missing else 0)
