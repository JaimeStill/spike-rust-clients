#!/bin/sh
# Its page is whole, 16 by 1 pixels, whatever was asked for.
printf '\002\000\020\000\000\000\001\000\000\000'
exec printf '%064d' 0
