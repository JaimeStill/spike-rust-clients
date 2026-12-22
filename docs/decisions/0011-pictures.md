# 0011: Which pictures are shown, and what decodes them

The lead asked on 2026-12-22 for a choice with its reasons, before the item view was built. It is an engineer's, and
Jaime's to change. `native-picture` holds it, and nothing else in the repository names a decoder.

## The choice

| Format | Decoder | License | Its own unsafe code |
|---|---|---|---|
| PNG | `png` 0.18, through `image` 0.25 | MIT or Apache-2.0 | Forbidden by the crate |
| GIF, its first frame | `gif` 0.14, through `image` | MIT or Apache-2.0 | Forbidden |
| WebP, its first frame | `image-webp` 0.2, through `image` | MIT or Apache-2.0 | Forbidden |
| JPEG | `zune-jpeg` 0.5, by itself | MIT, Apache-2.0 or Zlib | Only in its AVX2 and NEON routines, which we turn off |

These are what a browser shows and people keep. `image` is the crate Rust programs use for it, and the first two of these
decoders were in our lockfile already. Three more small crates come in: `gif`, `image-webp` and `color_quant`.

**JPEG goes around `image`,** which gives no way to turn those routines off. They are off twice: our own manifest leaves out
the features that build them, and since another crate in the app can turn a feature back on, each call asks for none too
(`set_use_unsafe(false)`). Without them a 6 MB scan of about 16 million pixels or more took 0.48 s in a release
build, and one of 39 million 0.67 s, off the thread that draws.

**The faults on record,** by RustSec's database on 2026-12-22: two for `image`, of 2019 and 2020, in its HDR decoder and in
an interface we don't call, both mended long before 0.25; none for `png`, `gif`, `image-webp`, `zune-jpeg`, `weezl` or
`fdeflate`. `cargo deny` asks again at every check. What isn't built can't be reached: `image` has fourteen other formats,
each left out.

## What a hostile picture can cost

- **Its size is read first.** Over 40 million pixels it is refused before there is memory for it.
- **Memory:** twelve bytes a pixel at the most while it is decoded, 480 MB, all let go but the picture itself, of 16 million
  pixels at the most, with smaller ones made from it: 85 MB. A larger one is made smaller, since no screen shows it whole.
  Of three pictures of 39 million pixels the most that the whole program held was 391 MB, for a JPEG that comes in steps.
- **Time:** a JPEG goes over its pixels 64 times at the most. Decoding is off the thread that draws, and one that is still
  going when a person has left goes on to its end, one for each picture opened.
- **What it says of itself isn't believed:** the bytes tell the format, not the name or the media type.

`reading::*` in `native-picture` holds these, with 2,000 damaged pictures and each format cut short at up to 300 places.

## Left out

- **SVG** is shown as the text it is. It can hold scripts and addresses, and a renderer that a stranger's file drives is a
  larger thing to trust than these four together. A browser shows it, so it is a difference from the web client.
- **HEIC and AVIF:** their decoders are C libraries, LGPL for HEIC, or carry patents. The web client in Chrome shows AVIF
  and no HEIC.
- **TIFF and BMP:** no browser but Safari shows TIFF. BMP is one feature away.
- **Movement,** and **color profiles:** a picture in Display P3 comes out a little dull. `image` reads the profile, and
  `moxcms`, in its tree, would apply it, with unsafe code of its own.

Each of these shows what it is, and a way to save it.
