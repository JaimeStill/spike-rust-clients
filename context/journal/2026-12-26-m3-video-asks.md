# M3: whether video plays here, before it is fetched (I5)

`native-video`'s `Helper::asks` starts the helper with one word and no file. It confines itself as for a video, looks for its decoders, says which
of ten kinds it has, and ends. `Kinds::of` then says of a media type: likely, unlikely for want of one decoder, or never, each with what is
missing and its package. So a person who has no GStreamer learns it before 500 MB are fetched.

**Only what is there is asked,** not whether it works, since a decoder that is made may run code of the system's driver. So a system whose H.264
library is an empty stand-in, as some ship, is told as likely, and `Video::open` says later that it fails.

**Not known is an answer of its own.** `Answer` has three arms: it plays, never, and unsaid. Only no helper, no GStreamer and no confinement are
"never". A helper that was slow or fell over once says nothing of the system, so it takes no Play away. The review found that both came as one
error, which each screen would have had to sort.

**A media type says little.** `video/mp4` may hold five kinds, or sound alone. So "never" is said only where nothing opens the container. A type
that isn't known here is likely, and is judged when it is opened.

**AVI is never played, and nothing is missing for it:** the helper loads no reader for it, by the list in its `plugins`. Asked or opened, that is
`Trouble::NotPlayed`, and names no package, since none would help.

**One name for what is missing,** from our own table, whether it was asked for or missed by a file. GStreamer's own names the profile too, such as
"H.264 (High Profile) decoder", and stays for what isn't in the table.

**Every package at once.** `Missing::packages` names all that such a file takes and this system lacks, and `packages::here` all of it where there is no
GStreamer at all: a person who installs one shouldn't read of the next. Three entries of our table were wrong, found in the systems' package lists. What has the
plugins without which nothing plays is `gst-plugins-base` on Arch and `gstreamer1.0-plugins-base` on Debian, not the packages of the bare
libraries. And Fedora's FFmpeg has no H.264, so its `gstreamer1-plugin-libav` would have been installed in vain.

**The wire's version is 3,** so a helper of before is told as not here.

**Evidence.** `kinds::*` and `facts::*` in `native-video`; `confined::it_says_which_kinds_this_system_decodes` with this system's GStreamer, and
`confined::where_the_kernel_has_no_landlock_it_refuses_to_play`, which asks as well. 13 planted faults, each seen, and eight more for what the review changed.
`asks` took 74 to 82 ms in six runs one after the other, on the laptop, in the profile for tests.

**Untried:** what the table says of Debian, Fedora and Red Hat, by playing there; a system without GStreamer, or with only some of its decoders. The helper that decodes nothing plays those.
