"""Mend web-foundation's palettes into hue scales, and measure them.

Usage: python3 -I scripts/tokens/palettes.py PROFILES_DIR [SHEET.png]

PROFILES_DIR is web-foundation 0.6.0's src/profiles/color/. Prints the measurements as Markdown,
and draws the originals beside the mended palettes when given a path. Needs Pillow, and nothing
else. The rules it applies are context/tokens.md's; the numbers there come from this script.
"""

import math
import re
import sys
from pathlib import Path

HUES = ["red", "orange", "yellow", "green", "cyan", "blue", "purple", "magenta"]
NEUTRALS = ["bg", "bg-1", "bg-2", "border", "border-2", "fg", "fg-2", "fg-3"]
STEPS = ["fill", "edge", "solid", "text", "on"]
TEXT, EDGE, DISABLED = 4.5, 3.0, 3.0  # contrast each kind of reading needs
APART = 0.06  # the least OKLab distance between any two hues' solid, and their text
FILL_REACH = 0.07  # how far a faint fill stands from the base, in OKLab
HOVER_REACH = 0.035  # how far hover stands from the control surface


# Color spaces --------------------------------------------------------------------------------

def hex_rgb(h):
    h = h.lstrip("#")
    return tuple(int(h[i:i + 2], 16) / 255 for i in (0, 2, 4))


def rgb_hex(c):
    return "#" + "".join(f"{round(min(1, max(0, v)) * 255):02x}" for v in c)


def lin(v):
    return v / 12.92 if v <= 0.04045 else ((v + 0.055) / 1.055) ** 2.4


def unlin(v):
    return 12.92 * v if v <= 0.0031308 else 1.055 * v ** (1 / 2.4) - 0.055


def oklab(c):
    r, g, b = map(lin, c)
    l = (0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b) ** (1 / 3)
    m = (0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b) ** (1 / 3)
    s = (0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b) ** (1 / 3)
    return (0.2104542553 * l + 0.7936177850 * m - 0.0040720468 * s,
            1.9779984951 * l - 2.4285922050 * m + 0.4505937099 * s,
            0.0259040371 * l + 0.7827717662 * m - 0.8086757660 * s)


def from_oklab(L, a, b):
    l = (L + 0.3963377774 * a + 0.2158037573 * b) ** 3
    m = (L - 0.1055613458 * a - 0.0638541728 * b) ** 3
    s = (L - 0.0894841775 * a - 1.2914855480 * b) ** 3
    rgb = (4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s,
           -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s,
           -0.0041960863 * l - 0.7034186147 * m + 1.7076147010 * s)
    return tuple(unlin(v) if v >= 0 else -unlin(-v) for v in rgb)


def lch(c):
    L, a, b = oklab(c)
    return L, math.hypot(a, b), math.degrees(math.atan2(b, a)) % 360


def from_lch(L, C, h):
    """The sRGB color nearest in chroma to OKLCH (L, C, h): chroma is reduced until it fits."""
    def fit(c):
        rgb = from_oklab(L, c * math.cos(math.radians(h)), c * math.sin(math.radians(h)))
        return rgb if all(-1e-4 <= v <= 1 + 1e-4 for v in rgb) else None
    if fit(C):
        return tuple(min(1, max(0, v)) for v in fit(C))
    lo, hi = 0.0, C
    for _ in range(24):
        mid = (lo + hi) / 2
        lo, hi = (mid, hi) if fit(mid) else (lo, mid)
    return tuple(min(1, max(0, v)) for v in fit(lo))


def lum(c):
    r, g, b = map(lin, c)
    return 0.2126 * r + 0.7152 * g + 0.0722 * b


def contrast(x, y):
    a, b = sorted((lum(x), lum(y)), reverse=True)
    return (a + 0.05) / (b + 0.05)


def distance(x, y):
    return math.dist(oklab(x), oklab(y))


def mix(x, y, t):
    """t of the way from x to y, in OKLab."""
    p, q = oklab(x), oklab(y)
    return from_oklab(*(a + (b - a) * t for a, b in zip(p, q)))


# Rules ----------------------------------------------------------------------------------------

def reach(color, against, ratio, away):
    """color, its lightness moved toward away (+1 lighter, -1 darker) until it holds ratio
    against every one of against. Unchanged if it already does."""
    if all(contrast(color, s) >= ratio for s in against):
        return color
    L, C, h = lch(color)
    for i in range(1, 400):
        c = from_lch(min(1, max(0, L + away * i * 0.0025)), C, h)
        if all(contrast(c, s) >= ratio for s in against):
            return c
    return (1, 1, 1) if away > 0 else (0, 0, 0)


def neutrals(n, dark):
    """The surfaces and text, mended. Surfaces are kept: every rule is met by what is read on
    them. Returns the mended set and the names it changed."""
    away = 1 if dark else -1
    m = dict(n)
    m["fg"] = reach(n["fg"], [n["bg"], n["bg-1"], n["bg-2"]], TEXT, away)
    m["fg-2"] = reach(n["fg-2"], [n["bg"], n["bg-1"]], TEXT, away)
    m["fg-3"] = reach(n["fg-3"], [n["bg"], n["bg-1"]], DISABLED, away)
    m["border-2"] = reach(n["border-2"], [n["bg"], n["bg-1"]], EDGE, away)
    m["hover"] = hover(m)
    return m, [k for k in NEUTRALS if m[k] != n[k]]


def hover(n):
    """The control surface, moved toward the text until a person sees it change."""
    t = 0.0
    while t < 1 and distance(mix(n["bg-2"], n["fg"], t), n["bg-2"]) < HOVER_REACH:
        t += 0.01
    return mix(n["bg-2"], n["fg"], t)


def scale(solid, n, dark):
    """A hue's five steps from its solid, against the mended neutrals of one scheme."""
    away = 1 if dark else -1
    # The text on the solid is the base color, and the solid moves away from the base until the
    # base reads on it at 4.5, unless the text color already reads on the stated solid as it is
    # (a light yellow under dark text). Such a solid may sit near the base, and the toolkit then
    # draws its edge around it, so that its shape still holds 3:1.
    if contrast(n["fg"], solid) >= TEXT and contrast(n["bg"], solid) < TEXT:
        on = n["fg"]
    else:
        on = n["bg"]
        solid = reach(solid, [on], TEXT, away)
    text = reach(solid, [n["bg"], n["bg-1"]], TEXT, away)
    # The edge is the softest color of the hue that still bounds a control.
    L, C, h = lch(text)
    edge = text
    for i in range(1, 200):
        c = from_lch(L - away * i * 0.0025, C, h)
        if contrast(c, n["bg"]) < EDGE + 0.1:
            break
        edge = c
    t = 0.0
    while t < 0.6 and distance(mix(n["bg"], solid, t), n["bg"]) < FILL_REACH:
        t += 0.01
    fill = mix(n["bg"], solid, t)
    while contrast(text, fill) < TEXT or contrast(n["fg"], fill) < TEXT:
        t -= 0.01
        fill = mix(n["bg"], solid, t)
    return {"fill": fill, "edge": edge, "solid": solid, "text": text, "on": on}


def closest(scales):
    """The two hues nearest each other, on the solid or the text step, and how near."""
    best = (9, None, None, None)
    for i, a in enumerate(HUES):
        for b in HUES[i + 1:]:
            for step in ("solid", "text"):
                d = distance(scales[a][step], scales[b][step])
                if d < best[0]:
                    best = (d, a, b, step)
    return best


def circular_mean(angles):
    return math.degrees(math.atan2(sum(math.sin(math.radians(a)) for a in angles),
                                   sum(math.cos(math.radians(a)) for a in angles))) % 360


# Palettes -------------------------------------------------------------------------------------

def load(path):
    pairs = re.findall(r"--([a-z0-9-]+):\s*light-dark\((#[0-9a-f]{6}),\s*(#[0-9a-f]{6})\)", path.read_text())
    vals = {k: (hex_rgb(a), hex_rgb(b)) for k, a, b in pairs}
    return {scheme: {k: v[i] for k, v in vals.items()} for i, scheme in enumerate(("light", "dark"))}


def anchors(palettes):
    """Where each hue sits, as the mean OKLCH angle of the palettes whose eight hues all differ."""
    out = {}
    for h in HUES:
        angles = [lch(p[s][h])[1:] for p in palettes.values()
                  if len({p["light"][x] for x in HUES}) == 8 for s in ("light", "dark")]
        out[h] = circular_mean([a for _, a in angles])
    return out


def mend(source, dark, where):
    """One scheme of one palette, mended. Returns the neutrals, the scales, and what is ours."""
    n, changed = neutrals(source, dark)
    ours = {k: "contrast" for k in changed}
    bases = {h: source[h] for h in HUES}
    # A color that two hues share stays with the hue whose place it is nearer, and the other is
    # made: the palette's median lightness and chroma, at the hue's own place.
    Ls = sorted(lch(c)[0] for c in set(bases.values()))
    Cs = sorted(lch(c)[1] for c in set(bases.values()))
    for i, a in enumerate(HUES):
        for b in HUES[i + 1:]:
            if bases[a] == bases[b] and a not in ours and b not in ours:
                ang = lch(bases[a])[2]
                gap = lambda h: abs((ang - where[h] + 180) % 360 - 180)
                made = a if gap(a) > gap(b) else b
                bases[made] = from_lch(Ls[len(Ls) // 2], Cs[len(Cs) // 2], where[made])
                ours[made] = "made"
    scales = {h: scale(bases[h], n, dark) for h in HUES}
    # Two hues too near are turned apart on the hue circle, a few degrees at a time.
    for _ in range(80):
        d, a, b, _step = closest(scales)
        if d >= APART:
            break
        for h, other in ((a, b), (b, a)):
            L, C, ang = lch(bases[h])
            push = 3 if (ang - lch(bases[other])[2]) % 360 < 180 else -3
            bases[h] = from_lch(L, C * 1.02, ang + push)
            ours.setdefault(h, "moved")
            scales[h] = scale(bases[h], n, dark)
    for h in HUES:
        if scales[h]["solid"] != source[h] and h not in ours:
            ours[h] = "contrast"
    return n, scales, ours


# Report ---------------------------------------------------------------------------------------

def report(palettes, where):
    print("Hue places (OKLCH degrees, from the palettes whose eight hues differ): " +
          ", ".join(f"{h} {where[h]:.0f}" for h in HUES))
    results = {}
    for name, p in palettes.items():
        for scheme in ("light", "dark"):
            dark = scheme == "dark"
            src = p[scheme]
            n, scales, ours = mend(src, dark, where)
            results[name, scheme] = (src, n, scales, ours)
            distinct = {h: {"solid": src[h], "text": src[h]} for h in HUES
                        if all(src[h] != src[x] for x in HUES if x != h)}
            pairs = [(distance(src[a], src[b]), a, b) for a in distinct for b in distinct if a < b]
            d0, a0, b0 = min(pairs)
            same = sorted({f"{a}={b}" for a in HUES for b in HUES if a < b and src[a] == src[b]})
            d1, a1, b1, s1 = closest(scales)
            print(f"\n### {name} {scheme}\n")
            print(f"Same color: {', '.join(same) or 'none'}. Closest distinct: source {a0}/{b0} {d0:.3f}, mended {a1}/{b1} {d1:.3f} ({s1}).")
            print("\n| neutral | source | on bg | mended | on bg |\n|---|---|--:|---|--:|")
            for k in NEUTRALS + ["hover"]:
                o = src.get(k)
                print(f"| {k} | {rgb_hex(o) if o else '(none)'} | "
                      f"{contrast(o, src['bg']) if o else 0:.1f} | {rgb_hex(n[k])} | {contrast(n[k], n['bg']):.1f} |")
            print("\n| hue | source | on bg | fill | edge | solid | text | on | edge:bg | solid:bg | text:bg | text:bg-1 | on:solid | fg:fill | ours |")
            print("|---|---|--:|---|---|---|---|---|--:|--:|--:|--:|--:|--:|---|")
            for h in HUES:
                s = scales[h]
                print(f"| {h} | {rgb_hex(src[h])} | {contrast(src[h], src['bg']):.1f} | " +
                      " | ".join(rgb_hex(s[k]) for k in STEPS) +
                      f" | {contrast(s['edge'], n['bg']):.1f} | {contrast(s['solid'], n['bg']):.1f}"
                      f" | {contrast(s['text'], n['bg']):.1f} | {contrast(s['text'], n['bg-1']):.1f}"
                      f" | {contrast(s['on'], s['solid']):.1f} | {contrast(n['fg'], s['fill']):.1f} | {ours.get(h, '')} |")
    return results


def check(results):
    """The tests the native loader will run on every palette, here on the mended four."""
    bad = []
    for (name, scheme), (_src, n, scales, _ours) in results.items():
        where = f"{name} {scheme}"
        for k, ratio, against in (("fg", TEXT, ["bg", "bg-1", "bg-2"]), ("fg-2", TEXT, ["bg", "bg-1"]),
                                  ("fg-3", DISABLED, ["bg", "bg-1"]), ("border-2", EDGE, ["bg", "bg-1"])):
            bad += [f"{where} {k} on {s}" for s in against if contrast(n[k], n[s]) < ratio]
        for h, s in scales.items():
            bad += [f"{where} {h} {what}" for what, ok in (
                ("edge", contrast(s["edge"], n["bg"]) >= EDGE),
                ("text", min(contrast(s["text"], n[b]) for b in ("bg", "bg-1")) >= TEXT),
                ("on", contrast(s["on"], s["solid"]) >= TEXT),
                ("fill", min(contrast(s["text"], s["fill"]), contrast(n["fg"], s["fill"])) >= TEXT)) if not ok]
        d, a, b, step = closest(scales)
        if d < APART:
            bad.append(f"{where} {a}/{b} {step} {d:.3f}")
    print("\nFailures after mending: " + (", ".join(bad) if bad else "none"))


def sheet(results, out):
    from PIL import Image, ImageDraw, ImageFont
    font = lambda size, bold=False: ImageFont.truetype(
        "/usr/share/fonts/liberation/LiberationSans-" + ("Bold" if bold else "Regular") + ".ttf", size)
    f12, f13, f16, f20 = font(12), font(13), font(16, True), font(20, True)
    names = sorted({k[0] for k in results}, key=lambda x: ["zen", "everforest", "github", "catppuccin"].index(x))
    W, H, pad, sw = 860, 470, 16, 56
    img = Image.new("RGB", (pad + 2 * (W + pad), 60 + len(names) * (H + pad)), (250, 250, 250))
    d = ImageDraw.Draw(img)
    d.text((pad, 18), "web-foundation 0.6.0 palettes: source beside mended. * marks a hue made or moved by us; "
           "numbers are WCAG contrast on bg.", font=f16, fill=(30, 30, 30))
    for r, name in enumerate(names):
        for c, scheme in enumerate(("light", "dark")):
            src, n, scales, ours = results[name, scheme]
            x0, y0 = pad + c * (W + pad), 60 + r * (H + pad)
            d.rectangle([x0, y0, x0 + W, y0 + H], fill=tuple(round(v * 255) for v in n["bg"]))
            fg = tuple(round(v * 255) for v in n["fg"])
            P = lambda col: tuple(round(v * 255) for v in col)
            d.text((x0 + 12, y0 + 10), f"{name} {scheme}", font=f20, fill=fg)
            d.text((x0 + 300, y0 + 16), "source", font=f13, fill=fg)
            for i, s in enumerate(STEPS):
                d.text((x0 + 380 + i * (sw + 30), y0 + 16), s, font=f13, fill=fg)
            for i, h in enumerate(HUES):
                y = y0 + 44 + i * 34
                d.text((x0 + 12, y + 6), h + (" *" if ours.get(h) in ("made", "moved") else ""), font=f13, fill=fg)
                d.text((x0 + 110, y + 6), ours.get(h, ""), font=f12, fill=P(n["fg-2"]))
                d.rectangle([x0 + 300, y, x0 + 300 + sw, y + 26], fill=P(src[h]))
                d.text((x0 + 300 + sw + 3, y + 8), f"{contrast(src[h], src['bg']):.1f}", font=f12, fill=fg)
                s = scales[h]
                for j, step in enumerate(STEPS):
                    x = x0 + 380 + j * (sw + 30)
                    if step == "text":
                        d.text((x + 4, y + 4), "Text", font=font(16, True), fill=P(s["text"]))
                        d.text((x + sw - 2, y + 8), f"{contrast(s['text'], n['bg']):.1f}", font=f12, fill=fg)
                    elif step == "on":
                        d.rectangle([x, y, x + sw, y + 26], fill=P(s["solid"]))
                        d.text((x + 8, y + 5), "On", font=font(16, True), fill=P(s["on"]))
                        d.text((x + sw + 3, y + 8), f"{contrast(s['on'], s['solid']):.1f}", font=f12, fill=fg)
                    elif step == "fill":
                        d.rectangle([x, y, x + sw, y + 26], fill=P(s["fill"]))
                        d.text((x + 6, y + 6), "Aa", font=f13, fill=fg)
                    else:
                        d.rectangle([x, y, x + sw, y + 26], fill=P(s[step]))
                        d.text((x + sw + 3, y + 8), f"{contrast(s[step], n['bg']):.1f}", font=f12, fill=fg)
            y = y0 + 44 + 8 * 34 + 8
            d.text((x0 + 12, y), "neutrals: source row, then mended", font=f13, fill=fg)
            for row, (vals, label) in enumerate(((src, "source"), (n, "mended"))):
                for j, k in enumerate(NEUTRALS + (["hover"] if row else [])):
                    x, yy = x0 + 12 + j * 88, y + 22 + row * 62
                    if k not in vals:
                        continue
                    d.rectangle([x, yy, x + 80, yy + 26], fill=P(vals[k]), outline=P(n["fg-3"]))
                    sample = k.startswith("fg")
                    if sample:
                        d.rectangle([x, yy, x + 80, yy + 26], fill=P(vals["bg"]), outline=P(n["fg-3"]))
                        d.text((x + 6, yy + 4), "Text", font=font(15, True), fill=P(vals[k]))
                    mark = "*" if row and k in NEUTRALS and n[k] != src[k] else ""
                    d.text((x, yy + 30), f"{k}{mark} {contrast(vals[k], vals['bg']):.1f}", font=f12, fill=fg)
    img.save(out)
    print(f"\nSheet: {out}")


if __name__ == "__main__":
    folder = Path(sys.argv[1])
    palettes = {p.stem: load(p) for p in sorted(folder.glob("*.css"))}
    where = anchors(palettes)
    results = report(palettes, where)
    check(results)
    if len(sys.argv) > 2:
        sheet(results, sys.argv[2])
