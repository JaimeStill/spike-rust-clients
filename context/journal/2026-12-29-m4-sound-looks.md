# M4: a sound shows itself as it plays (branch `m4-sound-looks`)

D28 in the [design principles](../../docs/design-principles.md), from the drawing "Seeing a sound play" ([reports](../reports.md)). It comes in five parts: how loud a sound is
all along, in the platform; the wave and the track's shape on the screen; bars, ring and spectrogram, with the choice and V; the line; and
the same for a sound in AAC. Before the third stands a small one: who says that a person wants less motion.

## The probe: what a frame costs, and one read of the file

Tried before anything was built, in release. A player can't give the picture: it reads some 200 ms ahead of the ear, and nothing in a pause.
So the file is read once more, whole, and each hundredth of a second keeps its loudest sample in one byte: 360 KB for an hour. The most memory of
the whole process was 5 to 6 MB. An hour of stereo:

| File | Read whole by the probe | The first 10 seconds after | With 64 tones 30 times a second |
|---|---|---|---|
| FLAC | 3.1 s | 20 ms | not run |
| WAV | 3.6 s | 20 ms | 6.9 s |
| Vorbis | 3.8 s | 22 ms | not run |
| MP3 | 6.5 s | 33 ms | 10.5 s |
| Opus | 16.8 s | 36 ms | not run |

What a frame costs at 1280 wide: medians of 600 frames, in microseconds, without the graphics card's part and the sending of a picture to it.

| Look | Drawing it | Its shapes made triangles |
|---|---|---|
| Wave, 215 bars | 17 | 48 |
| The track's shape, 327 bars | 25 | 37 |
| Bars, 48 | 8 | 17 |
| Ring, one path | 357 | 69 |
| Line, 400 points | 861 | 160 |
| Spectrogram, one picture kept | 5 | 0 |
| Spectrogram, 360 by 64 made anew each frame | 31 | 0 |
| Spectrogram, 23,040 boxes | 1,423 | 4,676 |

So the wave needs no samples, the spectrogram has to be a picture, and the line is the dear one, since each path is drawn pixel by pixel on the
processor. It comes last.

**Decided by the lead:** the still picture for less motion stands behind one value that the screen is given; quiet sounds are lifted by one fixed
curve; a paused view is drawn anew ten times a second at the most while the file is read; no crate for the tones.

## A. How loud a sound is all along

`Envelope` in `native-sound`: a second reading of the file, on threads of its own, asked for the loudest sample of stretches side by side.
It goes by the `Feed` that the player's source has, so the limits on a file that hangs, lies or panics are the same ones.

- **The time of an hour,** with it: MP3 3.1 s and Opus 9.4 s, the first 10 seconds after 9 and 39 ms, the process 5.2 MB at its most. This is less than the
  probe's time, which was run at another moment and by other code; what made the difference wasn't looked for. A frame's
  question takes 1.6 µs for the wave and 7 µs for the track of an hour.
- **It gives way to the ear.** On Linux its threads have the lowest priority. The stress test holds a player and an envelope to one core on which the
  sound alone needs 60 of each 100 ms: no gap in 10 seconds, and 2.5 s of gaps with the priority left as it was. On macOS and
  Windows its threads are as any other, since a lower priority takes a call that the standard library lacks.
- **It ends after 12 hours of sound,** also where each piece says that it is the first. The sound plays all the same.
- **A file that is stuck counts twice** where both read it, so two such files are the most, and not three, before "too many files are stuck".
- **Nothing keeps it after a person leaves the item,** since nothing keeps the recording: `View::put_away` in `mikoshi-state` lets go of all content but a text. An hour's
  file is read anew on coming back. No cache was added.
- Until B no screen asks for one.

Each new test was seen to fail by a fault planted in a copy: `envelope::*`, and `an_envelope_of_*` in `hostile.rs`. The first form of
`a_stretch_is_as_loud_as_the_loudest_hundredth_that_begins_in_it` missed one: its loud heights were alike, so a lost one didn't show.
