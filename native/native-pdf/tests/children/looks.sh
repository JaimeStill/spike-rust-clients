#!/bin/sh
# It gives a page of one pixel where it finds nothing of its starter's environment, and else nothing.
[ -z "$HOME$CARGO_MANIFEST_DIR" ] || exit 1
printf '\002\000\001\000\000\000\001\000\000\000\377\377\377\377'
