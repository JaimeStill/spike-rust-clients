#!/bin/sh
# It dies partway through a page: the head of one of 2 by 2 pixels, and one of its four.
printf '\002\000\002\000\000\000\002\000\000\000\377\377\377\377'
exit 7
