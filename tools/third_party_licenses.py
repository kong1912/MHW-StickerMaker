"""Write THIRD-PARTY-LICENSES.txt: the licence of every crate compiled into the Windows exe,
egui's bundled fonts, credits and the Capcom note.

Run from the repository root:  python tools/third_party_licenses.py [output file]
Needs cargo and the crates already downloaded (cargo build first). Uses only Python's standard library.
"""
import glob, json, os, subprocess, sys
root_dir = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
out = sys.argv[1] if len(sys.argv) > 1 else os.path.join(root_dir, "THIRD-PARTY-LICENSES.txt")
md = json.loads(subprocess.check_output(["cargo","metadata","--format-version","1","--filter-platform","x86_64-pc-windows-gnu","--manifest-path",os.path.join(root_dir,"Cargo.toml")]))
pk = {p["id"]: p for p in md["packages"]}
nodes = {n["id"]: n for n in md["resolve"]["nodes"]}
root = md["resolve"]["root"]
seen, todo = set(), [root]
while todo:
    i = todo.pop()
    if i in seen: continue
    seen.add(i)
    for d in nodes[i]["deps"]:
        if any(k["kind"] is None for k in d["dep_kinds"]):
            todo.append(d["pkg"])
seen.discard(root)
crates = sorted((pk[i] for i in seen), key=lambda p: (p["name"].lower(), p["version"]))
lines = []
W = lines.append
W(f"MHW Chat Sticker Maker {pk[root]['version']} - third-party licences")
W("="*72)
W("StickerMaker.exe is MIT-licensed (see LICENSE). It contains the third-party code,")
W("fonts and data listed below. For crates offered under several licences")
W("(e.g. \"MIT OR Apache-2.0\") the MIT terms are used where available.")
W("")
W("Contents")
W("  1. Game data: chat sticker textures (c) Capcom")
W("  2. Credit: mhw-stickers-helper (sticker file layout)")
W("  3. Fonts bundled by egui (epaint_default_fonts)")
W(f"  4. Rust crates compiled into the exe ({len(crates)})")
W("")
W("-"*72); W("1. Game data"); W("-"*72)
W("The 30 chat sticker textures (chat_stampNN_ID.tex) of Monster Hunter: World")
W("are (c) CAPCOM CO., LTD. They are included only so the tool can rebuild the")
W("sticker sheets. This tool is not affiliated with or endorsed by Capcom.")
W("")
W("-"*72); W("2. Credit"); W("-"*72)
W("The sticker file layout was first documented by eigeen in mhw-stickers-helper")
W("(https://github.com/eigeen/mhw-stickers-helper, MIT licence). No code from it")
W("is included; the layout was checked again against the game's files.")
W("")
# fonts
fontpkg = next(p for p in crates if p["name"]=="epaint_default_fonts")
fd = os.path.dirname(fontpkg["manifest_path"])
W("-"*72); W(f"3. Fonts bundled by egui (epaint_default_fonts {fontpkg['version']})"); W("-"*72)
fonts_dir = os.path.join(fd, "fonts")
W("Files: " + ", ".join(sorted(f for f in os.listdir(fonts_dir) if not f.endswith(('.txt','.md'))) ))
W("The app uses Segoe UI from Windows when present; these fonts are the fallback.")
for f in sorted(os.listdir(fonts_dir)):
    if f.lower().endswith((".txt",".md")) or "license" in f.lower():
        W(""); W(f"--- {f} ---")
        W(open(os.path.join(fonts_dir,f),encoding="utf-8",errors="replace").read().rstrip())
W("")
W("-"*72); W(f"4. Rust crates ({len(crates)})"); W("-"*72)
for p in crates:
    W(f"  {p['name']} {p['version']}  -  {p.get('license') or p.get('license_file')}")
W("")
missing = []
texts_by_hash = {}
for p in crates:
    d = os.path.dirname(p["manifest_path"])
    files = sorted(f for f in os.listdir(d) if f.upper().startswith(("LICENSE","LICENCE","COPYING","NOTICE","UNLICENSE")) and os.path.isfile(os.path.join(d,f)))
    W("="*72)
    W(f"{p['name']} {p['version']}")
    W(f"Licence: {p.get('license') or p.get('license_file')}")
    if p.get("repository"): W(f"Source: {p['repository']}")
    if p.get("authors"): W("Authors: " + ", ".join(p["authors"]))
    W("="*72)
    if p["name"] == "webbrowser" and "vendor" in d:
        W("(Small stand-in written for this project, MIT like the app: see LICENSE and vendor/webbrowser in the repository.)"); W("")
        continue
    if not files:
        missing.append(p["name"])
        W(f"(This crate ships no licence file. Licence terms: {p.get('license')}; copyright the authors listed above. The standard texts are at the end of this file.)")
        W("")
        continue
    for f in files:
        t = open(os.path.join(d,f),encoding="utf-8",errors="replace").read().rstrip()
        k = " ".join(t.split())
        if k in texts_by_hash:
            W(f"--- {f}: word-for-word the same text as {texts_by_hash[k]} above ---"); W("")
        else:
            texts_by_hash[k] = f"{f} of {p['name']} {p['version']}"
            W(f"--- {f} ---"); W(t); W("")
# standard texts
W("="*72); W("Standard licence texts (for crates that ship no licence file)"); W("="*72)
W(MIT := """MIT License

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.""")
# Apache text: copy from a crate that has one
ap = None
for p in crates:
    for c in glob.glob(os.path.join(os.path.dirname(p["manifest_path"]),"LICENSE-APACHE*")):
        ap = open(c,encoding="utf-8",errors="replace").read().rstrip(); break
    if ap: break
W(""); W("--- Apache License 2.0 ---"); W(ap)
open(out,"w",encoding="utf-8",newline="\r\n").write("\n".join(lines)+"\n")
print(len(crates), "crates; without licence file:", missing)
