#!/usr/bin/env bash
# Throwaway: plants each fault in place, one after the other, and runs the tests that should see it. Never merged.
cd "$(dirname "$0")/.."
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=1
R=mikoshi/mikoshi-domain/src/content/recording.rs; M=mikoshi/mikoshi-domain/src/content/mod.rs
S=mikoshi/mikoshi-screens/src/screen
p() {
  n=$1 file=$2 old=$3 new=$4; shift 4
  cp "$file" /tmp/kept
  OLD="$old" NEW="$new" perl -0pi -e 'BEGIN{$o=$ENV{OLD};$n=$ENV{NEW}} $c=s/\Q$o\E/$n/; END{exit($c?0:9)}' "$file" || { echo "FAULT $n: not placed"; cp /tmp/kept "$file"; return; }
  (cd "${file%%/*}" && cargo nextest run --locked "$@") > /tmp/out 2>&1; code=$?
  echo "FAULT $n: $code"; grep -E "^error|panicked|Summary" -A1 /tmp/out | head -5
  cp /tmp/kept "$file"
}
p told $R 'held.is_told |= stopped.is_some();' 'held.is_told |= false;' -p mikoshi-domain an_end_and_a_fault
p owner $R '            held: Arc::downgrade(&self.held),' '            held: { std::mem::forget(Arc::clone(&self.held)); Arc::downgrade(&self.held) },' -p mikoshi-domain it_ends_with_its_owner
p anew $R 'if asked == Asked::ByNobody || told == Ok(None)' 'if asked == Asked::ByNobody || asked == Asked::ByPerson' -p mikoshi-domain a_kind_that_nothing_plays
p unsaid $R 'Answer::Unsaid(_) => return Ok(None),' 'Answer::Unsaid(why) => (why.clone(), false),' -p mikoshi-domain a_system_that_doesnt_say
p m4a $M 'if native_sound::is_aac_in(&start)' 'if start.is_empty()' -p mikoshi-domain an_m4a_in_aac
p start native/native-sound/src/decoder/start.rs '.is_some_and(|it| AAC.contains(it))' '.is_some_and(|it| AAC.contains(it) || *it == 0x6B)' -p native-sound an_mp4_says
p pieces native/native-http/src/download.rs 'came(length);' 'if piece.len() >= WRITE { came(length); }' -p native-http how_much_of_a_download
p still $S/card.rs '.height(stage.unwrap_or_default())' '.height(if self.is_watched() { 0.0 } else { stage.unwrap_or_default() })' -p mikoshi-screens from_play_to_the_picture
p words $S/card.rs '(Region::Picture, self.is_watched())' '(Region::Picture, self.is_watched() && !has_more)' -p mikoshi-screens the_picture_stays
p note $S/card.rs 'self.recording_note().is_some()' 'false' -p mikoshi-screens a_video_without_its_sound
p package mikoshi/mikoshi-state/src/view.rs 'Load::Failed(Error::Unplayed(_), _) => Some(Playback::Lost),' 'Load::Failed(Error::Unplayed(_), _) => None,' -p mikoshi-screens a_missing_package
p opened mikoshi/mikoshi-state/src/state/content.rs 'why.helps == Helps::Opening' 'why.helps == Helps::Nothing' -p mikoshi-screens a_video_whose_program_ended
p length $S/recording.rs 'now.length.or(ended).or_else(told)' 'now.length.or(ended).or_else(|| told().filter(|_| false))' -p mikoshi-screens a_length_that_nobody
p press $S/recording.rs 'playing, Some(PLAY)' 'playing, None' -p mikoshi-screens a_press_as_the_bar_comes
p library $R 'Trouble::from(why).taking(native_video::packages::here(file.media_type))' 'Trouble::from(why)' -p mikoshi-domain a_system_without_gstreamer
V=native/native-video/src
p doubt $R '(Why::NoDecoder(missing), true)' '(Why::NoDecoder(missing), false)' -p mikoshi-domain the_decoder_that_most
p kept mikoshi/mikoshi-state/src/state/content.rs 'content.doubt.clone_from(doubt);' 'let _ = doubt;' -p mikoshi-screens a_video_that_probably
p hung $R '_ => judged(&self.asked().await, file, holds),' '_ => Ok(None),' -p mikoshi-domain a_helper_that_hangs
p beneath $S/card.rs 'told.with([words_all]).with(button)' 'told.with(button).with([words_all])' -p mikoshi-screens from_play_to_the_picture
p stage $S/card.rs 'placed.keep_film(most);' 'placed.keep_film(most * 9.0);' -p mikoshi-screens a_picture_leaves_room
p again $S/recording.rs 'helped(why, "Press the button")' 'helped(why, PRESS)' -p mikoshi-screens what_couldnt_be_opened
p bare $V/helper.rs 'own.filter(|it| it.is_absolute())' 'own' -p native-video a_program_that_doesnt
p stream $V/kinds.rs 'packed: Kind::AacStream' 'packed: Kind::Aac' -p native-video a_file_is_judged
p found $V/link.rs 'Why::NotFound => Trouble::NotFound' 'Why::NotFound => Trouble::NotHere' -p native-video a_helper_that_cant_begin the_helper_says
p wire $V/wire.rs '7 => Why::NotFound' '7 => Why::NoPlugins' -p native-video what_the_helper_says
p epel $V/packages.rs 'gstreamer1-plugin-libav (in EPEL)' 'gstreamer1-plugin-libav' -p native-video what_is_missing_has_every
p cuts native/native-video-helper/src/pipeline.rs '            &cuts' '            &found' -p native-video-helper it_says_which_kinds
