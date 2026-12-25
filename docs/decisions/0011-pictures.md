# 0011: Which pictures are shown, and what decodes them

The lead asked on 2026-12-22 for a choice with its reasons, before the item view was built. It is an engineer's, and
Jaime's to change. `native-picture` holds it, and nothing else in the repository names a decoder.

## The choice

| Format | Decoder | License | Its own unsafe code |
|---|---|---|---|
| PNG | `png` 0.18, through `image` 0.25 | MIT or Apache-2.0 | Forbidden by the crate; its checksums' is not, see below |
| GIF, its first frame | `gif` 0.14, through `image` | MIT or Apache-2.0 | Forbidden |
| WebP, its first frame | `image-webp` 0.2, through `image` | MIT or Apache-2.0 | Forbidden |
| JPEG | `zune-jpeg` 0.5, by itself | MIT, Apache-2.0 or Zlib | Only in its AVX2 and NEON routines, which we turn off |

These are what a browser shows and people keep. `image` is the crate Rust programs use for it, and the first two of these
decoders were in our lockfile already. Three more small crates come in: `gif`, `image-webp` and `color_quant`.

**JPEG goes around `image`,** which gives no way to turn those routines off. Each call asks for none
(`set_use_unsafe(false)`), and our own manifest leaves out the features that build them. What is built is by system
(corrected on 2026-12-22, when this said that they were off twice everywhere):

| System | The routines | Kept from use by |
|---|---|---|
| Every system, since 2026-12-25 ([0016](0016-pdf.md)): `hayro` asks for them, to draw PDFs in a process of their own | Built | The call alone |
| Before: Linux, Windows, Android, iOS | Not built | Both |
| Before: macOS | Built, NEON's on Apple's processors | The call alone |
| `native-picture`'s own tests, everywhere | Built, by the encoder that writes their JPEGs | The call alone, which they so test |

On macOS `arboard`, beneath the clipboard, asks for `image` with TIFF, whose decoder asks for `zune-jpeg` with all it has.
The edge can't be cut from here: the clipboard needs text alone, and `egui-winit` 0.38 asks for `arboard`'s pictures
(`image-data`) in its own manifest. `scripts/check/deps.sh` holds the features for each system. An assertion where the
decoder is called sees that neither routine would be used; without the flag every test that reads a JPEG fails, on a
processor that has them. Their pixels are the same as the plain ones', so no test could tell by those. Without them a 6 MB scan of 16 million pixels took 0.48 s in a release
build, and one of 39 million 0.67 s, off the thread that draws.

**Unsafe code beneath the decoders.** The checksums of a PNG go through `crc32fast` and `simd-adler32`, and a compressed
stream's through the latter, which use a processor's own instructions by unsafe code where it has them. `png` and
`fdeflate` ask for both with all they have, so we can't turn that off. They only sum bytes whose length they are given, and
write none.

**The faults on record,** by RustSec's database on 2026-12-22: two for `image`, of 2019 and 2020, in its HDR decoder and in
an interface we don't call, both mended long before 0.25; none for `png`, `gif`, `image-webp`, `zune-jpeg`, `weezl` or
`fdeflate`. `cargo deny` asks again at every check. What isn't built can't be reached: `image` has fourteen other formats,
each left out.

## What a hostile picture can cost

- **Its size is read first.** Over 40 million pixels it is refused before there is memory for it.
- **Memory:** twelve bytes a pixel at the most while it is decoded, 480 MB, all let go but the picture itself, of 16 million
  pixels at the most, 64 MB, with smaller ones made from it: 85 MB in all, or 128 for one that is a single pixel across. A larger one is made smaller, since no screen shows it whole.
  Of three pictures of 39 million pixels the most that the whole program held was 391 MB, for a JPEG that comes in steps.
- **Time:** a JPEG goes over its pixels 64 times at the most. Decoding is off the thread that draws, one picture at a time
  (`Bench`), so one that is still going holds up the next. When its person has left it ends early: a decoder can be stopped
  only by what it reads, so its bytes are given 16 KB at a time and end once nobody waits, and the steps after it ask too.
  In a release build, of pictures of 38 million pixels, each stopped at five or six moments: a PNG, a GIF, a JPEG and a
  WebP without loss ended within 0.25 s. **A WebP with loss can't be stopped while it is decoded,** since its decoder takes
  all of the bytes first: 0.76 s of 1.29 at the most. Nor can **a tiny file that claims to be huge,** since it is read in
  one piece: a JPEG of 2 KB that comes in 64 steps ended 2.1 to 2.3 s after its start (the reviewer's measure).
- **What it says of itself isn't believed:** the bytes tell the format, not the name or the media type.

`reading::*` in `native-picture` holds these, with 2,000 damaged pictures and each format cut short at up to 300 places.

## Left out

- **SVG** is shown as the text it is. It can hold scripts and addresses, and a renderer that a stranger's file drives is a
  larger thing to trust than these four together. The web client shows its text too.
- **HEIC and AVIF:** their decoders are C libraries, LGPL for HEIC, or carry patents. The web client in Chrome shows AVIF
  and no HEIC.
- **TIFF and BMP:** no browser but Safari shows TIFF. BMP is one feature away.
- **Movement,** and **color profiles:** a picture in Display P3 comes out a little dull. `image` reads the profile, and
  `moxcms`, in its tree, would apply it, with unsafe code of its own.

Each of these shows what it is, and a way to save it.
