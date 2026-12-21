"""Take stock of web-foundation's tokens: who reads each, and what is mixed by hand.

Usage: python3 -I .agent/scripts/tokens/stock.py FOUNDATION_SRC COMPONENTS_DIST WEB_SRC

FOUNDATION_SRC is web-foundation 0.6.0's src/, COMPONENTS_DIST the web client's installed
web-components 0.11.0 dist/, WEB_SRC the web client's src/. Prints Markdown tables.
"""

import re
import sys
from collections import Counter
from pathlib import Path

DECL = re.compile(r"^\s*(--[a-z0-9-]+)\s*:", re.M)
READ = re.compile(r"var\(\s*(--[a-z0-9-]+)")
COMMENT = re.compile(r"/\*.*?\*/", re.S)
HAND = {
    "color-mix()": re.compile(r"color-mix\("),
    "hex or rgb() color": re.compile(r"#[0-9a-fA-F]{3,8}\b(?![-\w])|\brgba?\("),
    "length in px/rem/em": re.compile(r"(?<![\w.-])\d*\.?\d+(?:px|rem|em)\b"),
    "duration in ms/s": re.compile(r"(?<![\w.-])\d*\.?\d+m?s\b"),
    "opacity": re.compile(r"\bopacity\s*:\s*[\d.]+"),
    "font-weight": re.compile(r"\bfont-weight\s*:\s*\w+"),
}


def files(root, exts):
    root = Path(root)
    return sorted(p for p in root.rglob("*") if p.suffix in exts and "test" not in p.parts)


def text(path):
    body = COMMENT.sub("", path.read_text())
    if path.suffix != ".css":
        # In script, only what sits in a style: template literals and style strings.
        body = "\n".join(re.findall(r"css`(.*?)`", body, re.S) + re.findall(r"style[^\n]*", body))
    return body


def main(foundation, components, web):
    groups = {
        "foundation tokens": [p for p in files(foundation, {".css"}) if "tokens" in p.parts or "profiles" in p.parts or p.name == "motion.css"],
        "foundation rules": [p for p in files(foundation, {".css", ".ts"}) if not ("tokens" in p.parts or "profiles" in p.parts or p.name == "motion.css")],
        "components": files(components, {".css", ".js"}),
        "web client": files(web, {".css", ".ts"}),
    }
    declared = sorted({m for p in groups["foundation tokens"] for m in DECL.findall(p.read_text())})
    reads = {g: Counter(m for p in ps for m in READ.findall(text(p))) for g, ps in groups.items()}
    print("| token | tokens | foundation | components | web | readers |")
    print("|---|--:|--:|--:|--:|--:|")
    hooks = ["--color-primary", "--color-accent", "--color-success", "--color-warning", "--color-danger"]
    for name in declared + hooks:
        row = [reads[g][name] for g in groups]
        print(f"| `{name}` | " + " | ".join(map(str, row)) + f" | {sum(row[1:])} |")
    print(f"\n{len(declared)} declared.")
    others = Counter()
    for g in ("foundation rules", "components", "web client"):
        for k, v in reads[g].items():
            if k not in declared and k not in hooks:
                others[k] += v
    print("Read but declared elsewhere (component or local properties):", ", ".join(f"`{k}` {v}" for k, v in others.most_common()))
    print("\n| mixed by hand | foundation | components | web |")
    print("|---|--:|--:|--:|")
    for label, pat in HAND.items():
        row = [sum(len(pat.findall(text(p))) for p in groups[g]) for g in ("foundation rules", "components", "web client")]
        print(f"| {label} | " + " | ".join(map(str, row)) + " |")
    print("\ncolor-mix() lines:")
    for g in ("foundation rules", "components", "web client"):
        for p in groups[g]:
            for line in text(p).splitlines():
                if "color-mix(" in line:
                    print(f"- {g} {p.name}: `{line.strip()[:140]}`")


if __name__ == "__main__":
    main(*sys.argv[1:4])
