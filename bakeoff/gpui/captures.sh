#!/usr/bin/env bash
# Takes every capture README.md names, into .state/shots/gpui/. Run it from the repository's root.
set -euo pipefail

look() { mise run look -- gpui "$@"; }
wide() { look "$@" --width 1280 --theme light --steps -; }

for screen in main tree-loading list-end answer streaming dialog empty error live; do
  look "$screen" --tree
done

wide main --name tree-keys <<'STEPS'
key Tab Tab Tab
shot 1-focused
key Down Right
shot 2-opened
key Right
shot 3-first-child
key Left Left
shot 4-closed
key End
shot 5-end
key Down
shot 6-no-wrap
key Return
shot 7-enter
key Home
shot 8-home
STEPS

wide main --name list-keys <<'STEPS'
key Tab Tab Tab Tab
shot 1-focused
key Down
shot 2-down
key Next Next
shot 3-page-down
key Prior
shot 4-page-up
key End
shot 5-end
key Down
shot 6-no-wrap
key Home
shot 7-home
STEPS

look main --name tab-order --width 1280 --theme light,dark --steps - <<'STEPS'
key Tab
shot 1
key Tab
shot 2
key Tab
shot 3
key Tab
shot 4
key Tab
shot 5
key Tab
shot 6
key Tab
shot 7
STEPS

wide main --name theme-button <<'STEPS'
click 1208 24
shot 1-clicked
key Tab Tab space
shot 2-space
key Return
shot 3-enter
STEPS

look answer --name regions --width 390 --theme light --steps - <<'STEPS'
key Tab Tab Tab
shot 1-focused
key Left Return
shot 2-documents
click 65 59
shot 3-clicked-contexts
STEPS

wide main --name dialog-mouse <<'STEPS'
click 1078 24
text Invoices
shot 1-typed
key Tab
shot 2-tab
key Tab
shot 3-tab
key Tab
shot 4-tab
key Tab
shot 5-tab
key shift+Tab
shot 6-back
key Escape
shot 7-escaped
STEPS

look main --name dialog-keys --width 1280,390 --theme dark --steps - <<'STEPS'
key Tab
key Return
shot 1-enter-opens
key Escape
shot 2-escaped
key space
shot 3-space-opens
STEPS

wide main --name copy-paste --height 1200 <<'STEPS'
drag 674 100 1180 800
shot 1-dragged
key ctrl+c
click 900 1150
key ctrl+v
key ctrl+Home
shot 2-pasted-start
key ctrl+End
shot 3-pasted-end
STEPS

wide live --name stream-select --env LOOK_HOLD=8 <<'STEPS'
drag 674 100 1100 285
shot 1-dragged-midway
wait 9
shot 2-stream-done
scroll 960 300 up 900
scroll 960 300 up 900
shot 3-still-selected
key ctrl+c
click 900 670
key ctrl+v
shot 4-pasted
STEPS

wide live --name stream-scrolled --height 420 --env LOOK_HOLD=8 <<'STEPS'
shot 1-held
scroll 960 200 up 3
shot 2-scrolled-up
wait 9
shot 3-stream-done
STEPS

wide main --name send <<'STEPS'
click 900 670
text one
key shift+Return
text two
shot 1-draft
key Return
shot 2-sent
STEPS

wide main --name link <<'STEPS'
click 900 619
STEPS
grep -x item:carrier .state/shots/gpui/link/1280-light.log

wide main --name tooltip <<'STEPS'
move 150 293
wait 2
STEPS

for engine in pinyin mozc; do
  wide main --name "ime-$engine" --ime "$engine" <<'STEPS'
click 900 670
text nihao
shot 1-composing
key shift+Return
shot 2-shift-enter
key BackSpace BackSpace BackSpace BackSpace BackSpace
text nihao
key space
shot 3-space
key Return
shot 4-enter
key Return
shot 5-enter-again
STEPS
done

wide main --name ime-hangul --ime hangul <<'STEPS'
click 900 670
text gksrmf
shot 1-composing
key Return
shot 2-enter
STEPS

look main --name widths --width 720,900 --steps - <<'STEPS'
key Tab Tab Tab Down Right Right
shot tree-focused
STEPS

# outcome KEY TABS NAME: presses KEY after TABS tabs in the dialog, and prints how it closed.
outcome() {
  local name="outcome-$1-$2-${3:-blank}" tab
  {
    if [ -n "$3" ]; then echo "text $3"; fi
    for ((tab = 0; tab < $2; tab++)); do echo "key Tab"; done
    echo "key $1"
  } | look dialog --name "$name" --width 1280 --theme light --steps -
  echo "$name: $(cat ".state/shots/gpui/$name/1280-light.log")"
}
outcome Return 0 Invoices
outcome Return 0 ''
for key in space Return; do
  outcome "$key" 1 Invoices
  outcome "$key" 2 Invoices
  outcome "$key" 3 Invoices
done

wide main --name select-from-cell --height 1200 <<'STEPS'
drag 690 426 1100 796
shot 1-dragged
key ctrl+c
click 900 1150
key ctrl+v
shot 2-pasted
STEPS

wide main --name select-table --height 1200 <<'STEPS'
drag 674 349 1180 541
key ctrl+c
click 900 1150
key ctrl+v
shot 1-pasted
STEPS

wide live --name select-growing-cell --env LOOK_HOLD=8 <<'STEPS'
drag 674 110 1100 466
shot 1-dragged-midway
wait 9
scroll 960 300 up 900
scroll 960 300 up 900
shot 2-stream-done
STEPS

wide main --name dialog-strip <<'STEPS'
click 1078 24
click 700 10
shot 1-clicked-strip
STEPS

wide main --name jump-by-key <<'STEPS'
click 900 670
scroll 960 300 up 40
key shift+Tab
shot 1-focused
key Return
shot 2-pressed
key Tab
shot 3-tab
STEPS
