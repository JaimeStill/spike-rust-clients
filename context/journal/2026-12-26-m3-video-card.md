# M3: a person watches a video (2026-12-26)

The rest of I5 on Linux: the card of a video has a place for its picture, and the bar of a player beneath it. The pictures are
`native-video`'s, and `native-surface`'s `Film` paints them.

**The probe** was a real mp4 of 1280 by 720, 30 pictures a second, painted in the item's page by a throwaway build: open in 187 ms, 540
pictures in 18.0 s, and 0.35 ms in the middle, 0.88 ms at the worst, to ask for one and paint it.

**Who owns what.** `content::recording::Recording` in the domain holds a sound or a video, and nothing above it knows which it is but by
whether `Now` has a film. The item's view holds it, and nothing else does for longer than a frame, so leaving the page ends it, and with it the helper's program
(`live::a_video_is_watched_and_its_program_ends_as_they_leave`). A screen asks it once a frame how it stands, and what listens to it
doesn't hold it. Whether this system plays a kind is known in one place, `Recordings`: asked off the window's thread, once, and again as a
person presses Play on what was refused. An ask that went wrong isn't kept and takes Play from nobody; one that takes over a second is gone on
without.

**The place is there before the picture:** 16 to 9 across the card, and at most half the window high. The card's words and Play
stand in the middle of it, then the picture, whole and in its own shape, and at most 4 times as large as it is. So nothing moves
from Play to the picture (`film::from_play_to_the_picture_nothing_moves_whatever_its_shape`: four windows, two text sizes, four shapes). What is said
later, "Waiting…" or a fault, stands over the last picture.

**Two faults that its first test hid** (review), as it compared the card alone, in windows 2,400 high. Stop came 10 points higher than Play had been,
beneath a pointer that was still pressing: the button stood under words that are of another height at each stage. It stands beneath a place as high as
the highest of them now. And in a low window, or in large letters, the picture pushed its bar out of view, at 390 by 420 for one: it takes no more now than
leaves the bar in what shows (`film::a_picture_leaves_room_for_its_bar_in_every_window`). Where the words need more room than that, the picture stands
in the lower part of theirs.

**What most of a kind need is said before the fetch, and Play stays** (review): by the media type alone it is known that the system lacks H.264, and not that
this file holds it (`content::the_decoder_that_most_of_its_kind_need_is_said_to_be_missing_before_the_fetch`). As the file is
fetched the card says how far that is, and where a person stops that, this again.

**AAC on Linux is played by the same helper,** as a video without a picture. Where nothing plays it, a file by the type of AAC is refused
before a byte is fetched, and an m4a, which may hold something else, by its first 128 kB. **One whose description stands at its end is still fetched
whole and refused then,** as it can only be told from there.

**Two things of `m3-play`, from its tester:** the count of what is fetched now moves with each piece that comes, and no longer in steps of 256 kB;
and the length is the service's until what decodes the file knows its own. So a file that was cut short says 0:20 first and 0:09 then.

**The longest wait for a fault** is 40 seconds: an ask that hangs is ended after 20, and the video behind it on the bench after 20 of its own
(`content::a_helper_that_hangs_holds_up_a_video_for_two_of_its_times_at_the_most`, by a shorter time).

**The planted faults** are on the branch `m3-video-card-faults`, which is not to be merged.

**The preview's player is made up** (`content::made::Made`), with no thread and no clock. It replaces the one that waited for the sound's thread within
a press.

**Differs from the web client:** it shows no video in an item's page at all. Not built, and not asked for: a full screen, and a click on the
picture to pause.

**The row of the parity matrix, for whoever leads:** I5 becomes "Built (sound; video on Linux)", and after its words on sound: A video (m3-video, m3-video-card)
plays in its card on Linux by the system's GStreamer, in a confined program apart, and a sound in AAC by the same; what the system lacks is named with its packages, before the fetch where the type tells it:
`film::*` in `mikoshi-screens`, `live::a_video_is_watched_and_its_program_ends_as_they_leave`, `.state/shots/preview/film*/`. The web client shows no video in an
item. On macOS and Windows it is offered as a download, and so is AAC.
