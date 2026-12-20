"""Author web-foundation's palettes as hue scales, resolve them as the native loader will, and
measure them.

Usage:
  python3 -I scripts/tokens/palettes.py PROFILES_DIR [SHEET.png]   author, resolve, check, draw
  python3 -I scripts/tokens/palettes.py --selftest                 known vectors, and a planted fault

PROFILES_DIR is web-foundation 0.6.0's src/profiles/color/. Needs Pillow for the sheet only.

Two functions, as context/tokens.md §4 separates them:
- resolve() is the loader's: it keeps every stated value as it is and works out the unstated
  ones, fitting each to what is read on it. It never makes or turns a hue.
- author() is ours, run once to write the shipped files: it seeds resolve() with the source's
  colors, mends what fails, makes missing hues and turns near ones apart, and returns the values a
  shipped file states, each change marked as ours.
check() is generated from READ and APART, the document's "read against" table. Every color is
8-bit: searches and checks run on what a file can state, so resolving the stated values again
changes nothing.
"""

import itertools
import math
import re
import sys
from pathlib import Path

HUES = ["red", "orange", "yellow", "green", "cyan", "blue", "purple", "magenta"]
SURFACES = ["bg", "raised", "control", "hover"]
STEPS = ["tint", "stroke", "solid", "ink", "on"]
SOURCE = {"bg": "bg", "raised": "bg-1", "control": "bg-2", "rule": "border", "outline": "border-2",
          "ink": "fg", "muted": "fg-2", "faint": "fg-3"}  # our names, web-foundation's

# What is read on what, and the contrast it needs. "H" is each hue; "*.tint" every hue's tint.
READ = [
    ("ink", ["bg", "raised", "control", "hover", "*.tint"], 4.5),
    ("muted", ["bg", "raised", "control", "hover", "*.tint"], 4.5),
    ("faint", ["bg", "raised", "control"], 3.0),
    ("outline", ["bg", "raised"], 3.0),
    ("H.ink", ["bg", "raised", "control", "hover", "H.tint"], 4.5),
    ("H.stroke", ["bg", "raised"], 3.0),
    ("H.on", ["H.solid"], 4.5),
]
# What must be seen apart, as least OKLab distance.
APART = [
    ("hover", ["control", "bg", "raised"], 0.035),
    ("H.tint", ["bg", "raised"], 0.04),
]
HUE_APART, HUE_STEPS_APART = 0.07, ["solid", "ink", "stroke"]
TINT_REACH = 0.07  # how far a tint stands from bg, before raised is considered
TURN, CHROMA_GAIN = 3.0, 1.02  # each turn of two near hues: degrees apart, and chroma gained
MADE_OFFSET = 0.06  # least lightness a made hue takes from the color it was split from


# Color spaces ----------------------------------------------------------------------------------

def hex_rgb(h):
    h = h.lstrip("#")
    return tuple(int(h[i:i + 2], 16) / 255 for i in (0, 2, 4))


def rgb_hex(c):
    return "#" + "".join(f"{round(min(1, max(0, v)) * 255):02x}" for v in c)


def q(c):
    """The 8-bit color a file can state."""
    return hex_rgb(rgb_hex(c))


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
    """OKLCH (L, C, h) in sRGB, its chroma reduced by bisection until it fits, as 8 bits."""
    def fit(c):
        rgb = from_oklab(L, c * math.cos(math.radians(h)), c * math.sin(math.radians(h)))
        return rgb if all(-1e-4 <= v <= 1 + 1e-4 for v in rgb) else None
    if fit(C):
        return q(fit(C))
    lo, hi = 0.0, C
    for _ in range(24):
        mid = (lo + hi) / 2
        lo, hi = (mid, hi) if fit(mid) else (lo, mid)
    return q(fit(lo))


WEIGHTS = (0.2126, 0.7152, 0.0722)


def lum(c):
    return sum(w * lin(v) for w, v in zip(WEIGHTS, c))


def contrast(x, y):
    a, b = sorted((lum(x), lum(y)), reverse=True)
    return (a + 0.05) / (b + 0.05)


def distance(x, y):
    return math.dist(oklab(x), oklab(y))


def mix(x, y, t):
    """t of the way from x to y, in OKLab, as 8 bits."""
    p, r = oklab(x), oklab(y)
    return q(from_oklab(*(a + (b - a) * t for a, b in zip(p, r))))


def reach(color, against, ratio, away):
    """color, its lightness moved toward away (+1 lighter, -1 darker) until it holds ratio on every
    one of against. Unchanged if it already does."""
    if all(contrast(color, s) >= ratio for s in against):
        return color
    L, C, h = lch(color)
    for i in range(1, 500):
        c = from_lch(min(1, max(0, L + away * i * 0.002)), C, h)
        if all(contrast(c, s) >= ratio for s in against):
            return c
    return (1.0, 1.0, 1.0) if away > 0 else (0.0, 0.0, 0.0)


# The loader's resolve --------------------------------------------------------------------------

def resolve(stated, seeds, dark):
    """Every token of one scheme. stated values are kept; the rest start from seeds (a source's
    color, or the stated solid) and are fitted to READ and APART."""
    away = 1 if dark else -1
    t = dict(stated)
    get = lambda k: t[k] if k in t else seeds[k]
    for k in ("bg", "raised", "control", "rule"):
        t[k] = get(k)
    if "hover" not in t:  # the control, moved away from bg until it is seen apart from all three
        L, C, h = lch(t["control"])
        i = 0
        while i < 200 and min(distance(from_lch(L + away * i * 0.002, C, h), t[s])
                              for s in ("control", "bg", "raised")) < 0.035:
            i += 1
        t["hover"] = from_lch(L + away * i * 0.002, C, h)
    surfaces = [t[s] for s in SURFACES]
    if "ink" not in t:
        t["ink"] = reach(get("ink"), surfaces, 4.5, away)
    for H in HUES:
        solid = t.get(f"{H}.solid") or seeds[f"{H}.solid"]
        if f"{H}.solid" not in t:
            # Its text is bg, and the solid moves until bg reads on it at 4.5; unless ink already
            # reads on the solid as stated (a light yellow under dark ink).
            if not (contrast(t["ink"], solid) >= 4.5 > contrast(t["bg"], solid)):
                solid = reach(solid, [t["bg"]], 4.5, away)
        t[f"{H}.solid"] = solid
        if f"{H}.tint" not in t:  # bg mixed toward the solid until seen apart from bg and raised
            k = 0.0
            while k < 0.8 and (distance(mix(t["bg"], solid, k), t["bg"]) < TINT_REACH
                               or distance(mix(t["bg"], solid, k), t["raised"]) < 0.04):
                k += 0.01
            t[f"{H}.tint"] = mix(t["bg"], solid, k)
    tints = [t[f"{H}.tint"] for H in HUES]
    if "ink" not in stated:
        t["ink"] = reach(t["ink"], surfaces + tints, 4.5, away)
    if "muted" not in t:
        t["muted"] = reach(get("muted"), surfaces + tints, 4.5, away)
    if "faint" not in t:
        t["faint"] = reach(get("faint"), surfaces[:3], 3.0, away)
    if "outline" not in t:
        t["outline"] = reach(get("outline"), surfaces[:2], 3.0, away)
    for H in HUES:
        solid = t[f"{H}.solid"]
        t.setdefault(f"{H}.on", t["ink"] if contrast(t["ink"], solid) >= 4.5 > contrast(t["bg"], solid) else t["bg"])
        if f"{H}.ink" not in t:
            t[f"{H}.ink"] = reach(solid, surfaces + [t[f"{H}.tint"]], 4.5, away)
        if f"{H}.stroke" not in t:  # the softest color between ink and bg that still bounds
            L, C, h = lch(t[f"{H}.ink"])
            stroke = t[f"{H}.ink"]
            for i in range(1, 300):
                c = from_lch(L - away * i * 0.002, C, h)
                if min(contrast(c, t["bg"]), contrast(c, t["raised"])) < 3.0:
                    break
                stroke = c
            t[f"{H}.stroke"] = stroke
    return t


# The loader's check, generated from READ and APART ---------------------------------------------

def expand(name, hue):
    if name == "*.tint":
        return [f"{H}.tint" for H in HUES]
    return [name.replace("H.", f"{hue}.")]


def check(t):
    """Every failing pair, as (what, on what, measured, needed)."""
    bad = []
    for table, measure, fails in ((READ, contrast, lambda v, n: v < n), (APART, distance, lambda v, n: v < n)):
        for token, against, need in table:
            hues = HUES if token.startswith("H.") or any(a.startswith("H.") for a in against) else [None]
            for H in hues:
                for name in expand(token, H):
                    for a in (x for s in against for x in expand(s, H)):
                        v = measure(t[name], t[a])
                        if fails(v, need):
                            bad.append((name, a, round(v, 3), need))
    for step in HUE_STEPS_APART:
        for a, b in itertools.combinations(HUES, 2):
            d = distance(t[f"{a}.{step}"], t[f"{b}.{step}"])
            if d < HUE_APART:
                bad.append((f"{a}.{step}", f"{b}.{step}", round(d, 3), HUE_APART))
    return bad


def closest(t):
    return min((distance(t[f"{a}.{s}"], t[f"{b}.{s}"]), a, b, s)
               for s in HUE_STEPS_APART for a, b in itertools.combinations(HUES, 2))


# Authoring: ours, once, for the shipped files --------------------------------------------------

def circular_mean(angles):
    return math.degrees(math.atan2(sum(math.sin(math.radians(a)) for a in angles),
                                   sum(math.cos(math.radians(a)) for a in angles))) % 360


def references(palettes):
    """Each hue's place on the circle, and its lightness less the palette's mean hue lightness,
    from the palettes whose eight hues all differ."""
    full = [p[s] for p in palettes.values() for s in ("light", "dark") if len({p["light"][h] for h in HUES}) == 8]
    place = {h: circular_mean([lch(s[h])[2] for s in full]) for h in HUES}
    rise = {h: sum(lch(s[h])[0] - sum(lch(s[x])[0] for x in HUES) / 8 for s in full) / len(full) for h in HUES}
    return place, rise


def author(source, dark, refs):
    """The values a shipped file states for one scheme, and what is ours in them."""
    place, rise = refs
    seeds = {k: source[v] for k, v in SOURCE.items()}
    bases = {h: source[h] for h in HUES}
    ours = {}
    # Two hues on exactly one color: it stays with the hue whose place is nearer; the other is
    # made from it, at its own place, its lightness offset as the references offset the two.
    for a, b in itertools.combinations(HUES, 2):
        if bases[a] == bases[b] and a not in ours and b not in ours:
            gap = lambda h: abs((lch(bases[a])[2] - place[h] + 180) % 360 - 180)
            made, kept = (a, b) if gap(a) > gap(b) else (b, a)
            L, C, _ = lch(bases[kept])
            off = rise[made] - rise[kept]
            off = math.copysign(max(abs(off), MADE_OFFSET), off)
            bases[made] = from_lch(L + off, C, place[made])
            ours[made] = "made"
    stated = {k: seeds[k] for k in ("bg", "raised", "control", "rule")}
    seed = lambda: {**seeds, **{f"{h}.solid": bases[h] for h in HUES}}
    t = resolve(stated, seed(), dark)
    for _ in range(60):  # near hues are turned apart, a few degrees at a time
        d, a, b, _s = closest(t)
        if d >= HUE_APART:
            break
        for h, other in ((a, b), (b, a)):
            L, C, ang = lch(bases[h])
            push = TURN if (ang - lch(bases[other])[2]) % 360 < 180 else -TURN
            bases[h] = from_lch(L, C * CHROMA_GAIN, ang + push)
            ours.setdefault(h, "turned")
        t = resolve(stated, seed(), dark)
    for k, v in SOURCE.items():
        if t[k] != source[v]:
            ours[k] = "contrast"
    for h in HUES:
        if t[f"{h}.solid"] != source[h]:
            ours.setdefault(h, "contrast")
    keep = ["bg", "raised", "control", "rule", "ink", "muted", "faint", "outline"] + [f"{h}.solid" for h in HUES]
    return {k: t[k] for k in keep}, t, ours


# Running it ------------------------------------------------------------------------------------

def load(path):
    pairs = re.findall(r"--([a-z0-9-]+):\s*light-dark\((#[0-9a-f]{6}),\s*(#[0-9a-f]{6})\)", path.read_text())
    return {s: {k: hex_rgb(v[i]) for k, *v in pairs} for i, s in enumerate(("light", "dark"))}


def selftest():
    def vectors():
        ok = abs(contrast((1, 1, 1), (0, 0, 0)) - 21.0) < 1e-9
        ok &= round(contrast(hex_rgb("#767676"), (1, 1, 1)), 2) == 4.54
        ok &= round(contrast((1, 0, 0), (1, 1, 1)), 2) == 4.0  # greys can't see a channel's weight
        ok &= round(contrast((0, 0, 1), (0, 0, 0)), 2) == 2.44
        ok &= all(abs(x - y) < 5e-4 for x, y in zip(oklab((1, 0, 0)), (0.628, 0.225, 0.126)))
        ok &= all(q(hex_rgb(h)) == hex_rgb(h) for h in ("#123456", "#fe640b", "#ffffff"))
        return ok
    global WEIGHTS
    assert vectors(), "known vectors fail"
    right, WEIGHTS = WEIGHTS, (0.7152, 0.2126, 0.0722)  # a planted fault: red and green swapped
    planted = vectors()
    WEIGHTS = right
    assert not planted, "the vectors miss a wrong luminance weight"
    print("selftest: known vectors pass; a swapped luminance weight fails them")


def main(folder, out=None):
    palettes = {p.stem: load(p) for p in sorted(Path(folder).glob("*.css"))}
    refs = references(palettes)
    print("Places (OKLCH °): " + ", ".join(f"{h} {refs[0][h]:.1f}" for h in HUES))
    print("Rise (OKLab L): " + ", ".join(f"{h} {refs[1][h]:+.3f}" for h in HUES))
    results, failures = {}, []
    for name in ("zen", "everforest", "github", "catppuccin"):
        for scheme in ("light", "dark"):
            dark = scheme == "dark"
            src = palettes[name][scheme]
            shipped, t, ours = author(src, dark, refs)
            again = resolve(shipped, {}, dark)
            moved = [k for k in t if again[k] != t[k]]
            bad = check(again)
            src_bad = check(resolve({k: src[v] for k, v in SOURCE.items()} | {f"{h}.solid": src[h] for h in HUES}
                                    | {"hover": src["border"]}, {}, dark))
            results[name, scheme] = (src, t, ours)
            failures += [(name, scheme, b) for b in bad]
            d0 = min((distance(src[a], src[b]), a, b) for a, b in itertools.combinations(HUES, 2))
            d1 = closest(t)
            print(f"\n### {name} {scheme}\n")
            print(f"Source as stated fails {len(src_bad)} pairs. Mended fails {len(bad)}; "
                  f"resolving the shipped values again changes {len(moved)}. Closest hues: source "
                  f"{d0[1]}/{d0[2]} {d0[0]:.3f}, mended {d1[1]}/{d1[2]} {d1[0]:.3f} on {d1[3]}.")
            print("Ours: " + (", ".join(f"{k} {v}" for k, v in ours.items()) or "none"))
            print("\n| token | source | mended | least contrast where read |\n|---|---|---|--:|")
            for k in ["bg", "raised", "control", "hover", "rule", "outline", "ink", "muted", "faint"]:
                s = rgb_hex(src[SOURCE[k]]) if k in SOURCE else "–"
                need = [r for r in READ if r[0] == k]
                least = min((contrast(t[k], t[a]) for _, ag, _ in need for x in ag for a in expand(x, None)), default=0)
                print(f"| {k} | {s} | {rgb_hex(t[k])} | {least:.2f} |" if need else f"| {k} | {s} | {rgb_hex(t[k])} | |")
            print("\n| hue | source | tint | stroke | solid | ink | on | ink, least | stroke, least | on:solid |\n|---|---|---|---|---|---|---|--:|--:|--:|")
            for h in HUES:
                inkl = min(contrast(t[f"{h}.ink"], t[a]) for a in SURFACES + [f"{h}.tint"])
                strl = min(contrast(t[f"{h}.stroke"], t[a]) for a in ("bg", "raised"))
                print(f"| {h} | {rgb_hex(src[h])} | " + " | ".join(rgb_hex(t[f'{h}.{s}']) for s in STEPS)
                      + f" | {inkl:.2f} | {strl:.2f} | {contrast(t[f'{h}.on'], t[f'{h}.solid']):.2f} |")
    print("\nFailures after mending, on 8-bit colors: " + (", ".join(map(str, failures)) or "none"))
    if out:
        sheet(results, out)


def sheet(results, out):
    from PIL import Image, ImageDraw, ImageFont
    font = lambda size, bold=False: ImageFont.truetype(
        "/usr/share/fonts/liberation/LiberationSans-" + ("Bold" if bold else "Regular") + ".ttf", size)
    f13, f14, f16b, f22b = font(13), font(14), font(16, True), font(22, True)
    names = ["zen", "everforest", "github", "catppuccin"]
    W, H, pad, sw, gap = 900, 520, 16, 60, 34
    img = Image.new("RGB", (pad + 2 * (W + pad), 60 + len(names) * (H + pad)), (250, 250, 250))
    d = ImageDraw.Draw(img)
    d.text((pad, 18), "web-foundation 0.6.0 palettes, source beside mended. * a hue made or turned by us. "
           "Each number is the least WCAG contrast where the step is read.", font=f16b, fill=(30, 30, 30))
    P = lambda c: tuple(round(v * 255) for v in c)
    for r, name in enumerate(names):
        for c, scheme in enumerate(("light", "dark")):
            src, t, ours = results[name, scheme]
            x0, y0 = pad + c * (W + pad), 60 + r * (H + pad)
            ink, muted = P(t["ink"]), P(t["muted"])
            d.rectangle([x0, y0, x0 + W, y0 + H], fill=P(t["bg"]))
            d.text((x0 + 14, y0 + 12), f"{name} {scheme}", font=f22b, fill=ink)
            cols = ["source"] + STEPS
            for i, s in enumerate(cols):
                d.text((x0 + 250 + i * (sw + gap), y0 + 20), s, font=f14, fill=muted)
            for i, h in enumerate(HUES):
                y = y0 + 52 + i * 36
                d.text((x0 + 14, y + 6), h + (" *" if ours.get(h) in ("made", "turned") else ""), font=f14, fill=ink)
                d.text((x0 + 120, y + 7), ours.get(h, ""), font=f13, fill=muted)
                x = x0 + 250
                d.rectangle([x, y, x + sw, y + 28], fill=P(src[h]))
                d.text((x + sw + 4, y + 8), f"{contrast(src[h], src['bg']):.1f}", font=f13, fill=muted)
                for j, s in enumerate(STEPS):
                    x = x0 + 250 + (j + 1) * (sw + gap)
                    if s == "tint":
                        d.rectangle([x, y, x + sw, y + 28], fill=P(t[f"{h}.tint"]))
                        d.text((x + 6, y + 6), "Ink", font=f16b, fill=P(t[f"{h}.ink"]))
                        v = contrast(t[f"{h}.ink"], t[f"{h}.tint"])
                    elif s == "ink":
                        d.text((x + 2, y + 5), "Ink", font=f16b, fill=P(t[f"{h}.ink"]))
                        v = min(contrast(t[f"{h}.ink"], t[a]) for a in SURFACES + [f"{h}.tint"])
                    elif s == "on":
                        d.rectangle([x, y, x + sw, y + 28], fill=P(t[f"{h}.solid"]))
                        d.text((x + 10, y + 6), "On", font=f16b, fill=P(t[f"{h}.on"]))
                        v = contrast(t[f"{h}.on"], t[f"{h}.solid"])
                    else:
                        d.rectangle([x, y, x + sw, y + 28], fill=P(t[f"{h}.{s}"]))
                        v = contrast(t[f"{h}.{s}"], t["bg"]) if s == "solid" else \
                            min(contrast(t[f"{h}.stroke"], t[a]) for a in ("bg", "raised"))
                    d.text((x + sw + 4, y + 8), f"{v:.1f}", font=f13, fill=muted)
            y = y0 + 52 + 8 * 36 + 6
            d.text((x0 + 14, y), "neutrals: source, then mended (* ours), with the least contrast where read",
                   font=f13, fill=muted)
            keys = ["bg", "raised", "control", "hover", "rule", "outline", "ink", "muted", "faint"]
            for row in (0, 1):
                for j, k in enumerate(keys):
                    if row == 0 and k not in SOURCE:
                        continue
                    col = src[SOURCE[k]] if row == 0 else t[k]
                    base = src["bg"] if row == 0 else t["bg"]
                    x, yy = x0 + 14 + j * 97, y + 24 + row * 70
                    if k in ("ink", "muted", "faint"):
                        d.rectangle([x, yy, x + 88, yy + 28], fill=P(base), outline=P(t["rule"]))
                        d.text((x + 8, yy + 5), "Text", font=f16b, fill=P(col))
                    else:
                        d.rectangle([x, yy, x + 88, yy + 28], fill=P(col), outline=P(t["rule"]))
                    need = [ag for tok, ag, _ in READ if tok == k]
                    v = contrast(col, base)
                    if need and row == 1:
                        v = min(contrast(col, t[a]) for a in (x2 for x1 in need[0] for x2 in expand(x1, None)))
                    mark = "*" if row == 1 and k in SOURCE and t[k] != src[SOURCE[k]] else ""
                    d.text((x, yy + 32), f"{k}{mark} {v:.1f}", font=f13, fill=ink)
    img.save(out)
    print(f"\nSheet: {out}")
    for r, name in enumerate(names):
        crop = Path(out).with_name(f"{Path(out).stem}-{name}.png")
        img.crop((0, 60 + r * (H + pad) - 4, img.width, 60 + r * (H + pad) + H + 4)).save(crop)
        print(f"Crop: {crop}")


if __name__ == "__main__":
    if sys.argv[1] == "--selftest":
        selftest()
    else:
        selftest()
        main(*sys.argv[1:3])
