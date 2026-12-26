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

**What its tester found with a real film** and what was done (the test each):

- **Out of sight, the sound ended after 40 seconds and the picture came back 11 seconds late.** Pictures left the queue only as they were
  drawn. A queue that nobody drew from filled up, the helper reads sound and pictures from the file in one order, and so the sound waited too, until the
  limit of 10 seconds called that a fault. What reads the helper now lets each picture go as its time is over, by the place that is heard
  (`playing::a_video_that_nobody_looks_at_goes_on_and_is_at_its_place_when_one_does`).
- **Play after a fault began at 0:00** under a bar that showed the old place. It goes on from there
  (`sound::a_recording_that_stopped_goes_on_from_its_place`), and a person may move the bar before, as past a place that ends the helper each time
  (`wrong::a_helper_that_ends_hangs_or_finds_damage_ends_its_video_alone`).
- **What is missing had other names after the fetch than before.** The helper says what the picture lacks and what the sound lacks, and one function
  names the packages of both (`link::tests::what_a_file_lacks_is_the_same_before_it_is_fetched_and_after`).
- **Why there is no picture stood beneath Download,** out of view. It stands in the picture's place now, and what is missing of the sound right beneath
  the bar, so Download is lower by that note in such a video. On a phone with the largest letters the sentence takes more than the picture's place, and
  the bar is lower by that (`film::a_video_without_its_picture_has_its_bar_where_one_with_it_does`).
- **A film's sound never came back with the sound server.** The player that was left is kept while the server is away, and Play tries it once more from
  where the pictures are (`playing::play_brings_the_sound_back_once_its_server_is_there`). While the film plays on in silence that takes a Pause first.
- **A film that broke at its end** was opened again there, with nothing to show. It begins anew, as one that ended does.
- **"No Quicktime demuxer"** is "no reader of MP4 and MOV files".

**The planted faults** are on the branch `m3-video-card-faults`, which is not to be merged.

**The preview's player is made up** (`content::made::Made`), with no thread and no clock. It replaces the one that waited for the sound's thread within
a press.

**Differs from the web client:** it shows no video in an item's page at all. Not built, and not asked for: a full screen, and a click on the
picture to pause.

**The row of the parity matrix, for whoever leads:** I5 becomes "Built (sound; video on Linux)", and after its words on sound: A video (m3-video, m3-video-card)
plays in its card on Linux by the system's GStreamer, in a confined program apart, and a sound in AAC by the same; what the system lacks is named with its packages, before the fetch where the type tells it:
`film::*` in `mikoshi-screens`, `live::a_video_is_watched_and_its_program_ends_as_they_leave`, `.state/shots/preview/film*/`. The web client shows no video in an
item. On macOS and Windows it is offered as a download, and so is AAC.
