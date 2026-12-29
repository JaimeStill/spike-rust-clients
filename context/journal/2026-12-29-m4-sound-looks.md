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

**What was run.** Neither program is kept, since each was thrown away with the probe, so these numbers can't be taken again as they were; each part measures
its own. The hour is a tone and pink noise that swell, made by
`ffmpeg -f lavfi -i "sine=f=220:r=44100[a];anoisesrc=c=pink:a=0.3:r=44100[b];[a][b]amix,tremolo=f=0.3:d=0.8,aformat=channel_layouts=stereo" -t 3600 -c:a flac hour.flac`,
and from that `-c:a libmp3lame -b:a 128k`, `-c:a libopus -b:a 96k`, `-c:a libvorbis` and a WAV. The first table is `bounded.sh --light
target/release/examples/probe hour.mp3` for each file, once, with `b` after it for the tones: an example of `native-sound` that read a `Decoder` to its end.
The memory is `VmHWM` in its `/proc/self/status`. The second is `cargo test --release --locked -p native-components --test looks`: a test that drew each look
in egui's test window.

So the wave needs no samples, the spectrogram has to be a picture, and the line is the dear one, since each path is drawn pixel by pixel on the
processor. It comes last.

**Decided by the lead:** the still picture for less motion stands behind one value that the screen is given; quiet sounds are lifted by one fixed
curve; a paused view is drawn anew ten times a second at the most while the file is read; no crate for the tones.

## A. How loud a sound is all along

`Envelope` in `native-sound`: a second reading of the file, on threads of its own, asked for the loudest sample of stretches side by side.
It goes by the `Feed` that the player's source has, so the limits on a file that hangs, lies or panics are the same ones.

- **The time of an hour of made-up sound,** the tone and noise above, with it: MP3 2.3 s and Opus 8.4 s, the first 10 seconds after 7 and 34 ms, the process 6.4 MB at its most. This is less than the
  probe's time, which was run at another moment and by other code; what made the difference wasn't looked for. A frame's
  question takes 1.6 to 1.8 µs for the wave and 5.8 µs for the track of an hour.
  Real speech takes about as long: 30 minutes of NASA's Apollo 11 were read once in 1.5 s as the Vorbis file that they come as, and written anew in 1.4 s as MP3 and
  4.2 s as Opus, the first 10 seconds after 22, 11 and 37 ms. The made-up hour took 2.3 and 8.1 s in that same run.
- **It gives way to the ear,** by two things. On Linux its threads have the lowest priority; on macOS, Windows and Android they are as any
  other (issue 420). And the file's thread works the heights out itself, and reads on for 20 ms before it hands over.
- **The first form of the stress test couldn't see that the second is needed,** and its "no gap" was reported as more than it was. It holds a player and an
  envelope to one core, on which the sound alone needs 60 of each 100 ms, and it gave the envelope pieces that cost 5 ms each. A file's cost far less: an hour of
  MP3 is some 138,000 pieces in 2.3 s, 17 µs each. With pieces of 20 µs the same code had 4.4 s of gaps in 10 seconds, at the lowest priority: two threads
  woke each other for each piece, thousands of times a second. That this was the cause was measured, and not why the system's scheduler lets it be. **The
  test's pieces now cost some 50 µs, most of that in working them out, and have to stay cheap.**

  | On one core for 10 seconds, the envelope's pieces | Gaps |
  |---|---|
  | 5 ms each, handed over one by one | 0 ms |
  | The same at an ordinary priority | 2,493 ms |
  | 20 µs each, handed over one by one | 4,392 ms |
  | 50 µs each, handed over one by one | 4,295 to 5,445 ms |
  | 20 µs each, in turns of 20 ms | 0 ms |
  | 50 µs each, in turns of 20 ms: the test as it is | 0 ms |
  | That at an ordinary priority, as on macOS, Windows and Android | 229 ms |

  **With files of those kinds** there was no gap at all, at either priority: the made-up hour as MP3 and as Opus, each played from its beginning on one core while its envelope was
  read whole, in 2.2 and 7.8 s. Decoding for the ear takes little of this laptop's core, so that says nothing of a machine so slow that it takes
  most of it. Each was run once. `bounded.sh` gives all it runs a priority of 10, so the lowest, 19, stood against 10 here, and stands against 0 in the app.
- **Who draws doesn't wait for a thread that seldom gets a turn.** The review of 416 found that the envelope's thread worked a whole piece out with the lock
  held that every question takes, and that it can be put aside there. Now it works first, and holds the lock to put in 41 seconds' worth of
  bytes at the most. All of their room, 4.4 MB, is set aside at the beginning and never moves, also for a file that doesn't tell its length; the system
  gives the memory as it is written to. The stress test asks as a frame does every 5 ms: of 1,971 answers none took over 20 ms, and 55 of 1,387
  with the work back under the lock, 56 ms at the most. It allows 5, since the sound's turn may begin in one of the short holds that are left; the slowest answer of
  the runs that passed took from 9 µs to 8 ms.
- **An opening that hangs is counted,** and given up after 20 seconds, whoever gives it: `Envelope` opens by `feed::within`, as a decoder does.
- **It ends after 12 hours of sound,** also where each piece says that it is the first. The sound plays all the same.
- **A file that is stuck counts twice** where both read it, so two such files are the most, and not three, before "too many files are stuck".
- **Nothing keeps it after a person leaves the item,** since nothing keeps the recording: `View::put_away` in `mikoshi-state` lets go of all content but a text. An hour's
  file is read anew on coming back. No cache was added.
- Until B no screen asks for one.

**What was run.** The stress test prints its numbers: `../.agent/scripts/bounded.sh --alone cargo nextest run --release --profile stress --no-capture --locked --config-file
../.config/nextest.toml -p native-sound --test it -E 'test(envelope::stress)'` in `native/`. For the table's other lines its `source(…)` was given another cost and
size, `TURN` was made 0, or `give_way` left the priority as it was. The hours were read by two tests beside it, by the same command, on the probe's
two files. They aren't kept, since the files are 29 and 58 MB: one asks an `Envelope` each millisecond until it is whole, and the other is the stress test with a
`Decoder` for both sources and a server at the file's own rate.

Each new test was seen to fail by a fault planted in a copy: `envelope::*`, and `an_envelope_of_*` in `hostile.rs`. The first form of
`a_stretch_is_as_loud_as_the_loudest_hundredth_that_begins_in_it` missed one: its loud heights were alike, so a lost one didn't show.

## B. The wave, and the track's shape

The wave takes the place in the card where a word and an icon stood, and the slider's track is the same bars, of the whole recording. Both are drawn by
`native-components`, which know no sound: they ask how loud it is by the place in it, so the same place has the same picture. A sound that is still
to be fetched, one whose shape isn't known, one of more than 12 hours, and AAC keep the card and the plain track as they were.

- **The slider stays one:** its keys, its value and its name are the same code. On the shape its thumb is an upright, as high as the slider, with a gap
  at each side, so that where the sound is isn't told by color alone. A disc hid three or four bars at just that place.
- **Silence is a row of dots, and what isn't read yet is a line.** The two mean different things.
- **Less motion:** one value given to the screen. Then the whole recording stands still in the card too and the line moves, a pixel at a time. Who sets it
  is the next small part.

### How high a bar is

It was settled three times, each time by something that was looked at.

1. One fixed curve, the root, for every file. Quiet speech was a row of dots on it.
2. The recording's own loud places come to the full height. [wavesurfer.js](https://github.com/katspaugh/wavesurfer.js) and
   [audiowaveform](https://github.com/bbc/audiowaveform) scale to the highest peak. Ours takes the loudness that one hundredth of a second in a hundred exceeds, of
   those that aren't silent, so that a click doesn't undo it, and lifts by 8 at the most. Those two differences are ours.
3. **The root went.** Two recordings of NASA's Apollo 11, in the public domain (30 and 17 minutes, archive.org), have a constant hiss under calls of a few seconds. No hundredth
   of them is silent. The root made the hiss about half as high as the voice, and the track looked even from end to end. By the
   sound's own height it is a fifth, and each call stands out. The peak of each stretch shows a short call best: by its mean or its power the calls nearly went under.

All the sounds made up for the tests had a silence between the words, so none could show this. `tape-hissing` is one that has none. The recordings themselves are in no commit.

**No bar before its height is known.** While a file is still read its loudest isn't. Drawn at a scale of 1 until then, a quiet recording's bars would leap to eight times as high in one frame, by
the numbers: it wasn't looked at. So the line of what isn't known stands until the whole file is read, or its first ten minutes, and the bars come up at their height. Of a longer recording the height
changes once more, by all of it, and as much as the rest differs from its beginning. No clock is in it, so a slow machine waits longer. By the times above, ten minutes take half a second as MP3 and 1.4 s as Opus on this laptop.

### What lies over all of the window

On a phone the details and the contexts cover everything, and the view under them went on asking for every frame while something played. `Screen::show` draws it now
where nothing shows: it keeps its places, and a tool couldn't reach it before either. An answer, a notice and a sound's end wake the window from their own threads and not from
the view: that is by reading (`kit/jobs.rs` and `kit/streams.rs` in `mikoshi-state`, by which all three come), and no test shows the wake itself. This touches the
first of the critical bases, so `decisions/pressed.rs` shows a call come back from under the contexts and take no press before its half second, a held key's among them. The walk in
`joining.rs` met no drawer any more, since it looked first whether the way to the next call showed. It counts what covers it first now; nothing that it asserts of a press changed.
Not made better: what is covered is still laid out, in the frames that something else asks for.

### A gate that changed

`native-contract` asked for something round in a slider's place. A dot of a silence passed for a thumb, and an upright didn't. Now a thumb is a disc at least twice as high as all of the track, or an
upright as high as the slider. It measures by the track, since a slider is never lower than 24 for a finger's sake, however small the letters are, while the disc and the track go by the letters alone, 1 em and 0.375.

A planted fault found that this wasn't enough: with its thumb taken away a slider of a sound still passed, by the gap that the thumb stands in, which is as high as the slider and painted in the page's own color. An upright
in the color that the slider stands on is a gap now, and no thumb.

### What it costs

**Out of sight it draws nothing.** On a headless sway the window played for 3 seconds, was on a workspace that nobody saw for 5, and came back: no frame in those 5 seconds (one gap of 5,016 ms), and
62 a second before and after. **In a pause** 5 frames came in the first 0.2 seconds, and none in the 5 after.

**Not tried:** a minimized window, since sway has none; another system than Linux; and a machine as slow as a phone, on which a long file's bars wait longer.
