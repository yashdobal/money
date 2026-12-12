#!/usr/bin/env python3
"""The native app's icons from the website's (rust/app/src/icon-paths.js): each 24x24 stroke drawing becomes a list
of SVG path strings (circles, rects, lines and polylines turned into paths) in
android/app/src/main/java/com/yashdobal/money/ui/IconPaths.kt. Run it again when an icon changes:
    python3 tools/android/icons.py
"""
import re, pathlib
root = pathlib.Path(__file__).resolve().parents[2]
src = (root / "rust/app/src/icon-paths.js").read_text()
out = root / "android/app/src/main/java/com/yashdobal/money/ui/IconPaths.kt"

def attrs(tag):
    return dict(re.findall(r'([a-z-]+)="([^"]*)"', tag))

def f(x): return float(x or 0)

def to_path(tag, a):
    if tag == "path": return a["d"], "fill" in a and a["fill"] not in ("none",)
    if tag == "circle":
        cx, cy, r = f(a.get("cx")), f(a.get("cy")), f(a.get("r"))
        return f"M{cx - r} {cy}a{r} {r} 0 1 0 {2*r} 0a{r} {r} 0 1 0 {-2*r} 0Z", a.get("fill") not in (None, "none")
    if tag == "rect":
        x, y, w, h = f(a.get("x")), f(a.get("y")), f(a.get("width")), f(a.get("height"))
        r = min(f(a.get("rx") or a.get("ry")), w / 2, h / 2)
        if r == 0: return f"M{x} {y}h{w}v{h}h{-w}Z", False
        return (f"M{x+r} {y}h{w-2*r}a{r} {r} 0 0 1 {r} {r}v{h-2*r}a{r} {r} 0 0 1 {-r} {r}h{-(w-2*r)}"
                f"a{r} {r} 0 0 1 {-r} {-r}v{-(h-2*r)}a{r} {r} 0 0 1 {r} {-r}Z"), a.get("fill") not in (None, "none")
    if tag == "line":
        return f"M{a['x1']} {a['y1']}L{a['x2']} {a['y2']}", False
    if tag in ("polyline", "polygon"):
        pts = a["points"].split()
        return "M" + " L".join(p.replace(",", " ") for p in pts) + ("Z" if tag == "polygon" else ""), False
    return None, False

icons = {}
for q, bare, body in re.findall(r"^\s*(?:\"([^\"]+)\"|([A-Za-z_]\w*)):\s*'(.*)',?\s*$", src, re.M):
    name = q or bare
    parts = []
    for tag, rest in re.findall(r"<(path|circle|rect|line|polyline|polygon)\b([^>]*)/?>", body):
        d, filled = to_path(tag, attrs(rest))
        if d: parts.append((d, filled))
    icons[name] = parts

lines = ["// Made by tools/android/icons.py from rust/app/src/icon-paths.js (the website's icons): don't edit by hand.",
         "package com.yashdobal.money.ui", "",
         "/** name → its parts: (24×24 SVG path, filled rather than stroked). */",
         "internal val ICON_PATHS: Map<String, List<Pair<String, Boolean>>> = mapOf("]
for n, ps in icons.items():
    inner = ", ".join(f'"{d}" to {"true" if fl else "false"}' for d, fl in ps)
    lines.append(f'    "{n}" to listOf({inner}),')
lines.append(")")
out.parent.mkdir(parents=True, exist_ok=True)
out.write_text("\n".join(lines) + "\n")
print(f"{len(icons)} icons → {out.relative_to(root)}")
