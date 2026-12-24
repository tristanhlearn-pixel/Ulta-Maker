#!/bin/bash
# try.sh <program> : uses a freshly built program the way a new user's agent would, and shows what it drew.
set -eo pipefail
U="$1"
chmod +x "$U"
mkdir -p work && cd work
eval "$SHOW"
look() { "$U" --root "$PWD" look sandbox "$1" | tee -a look.txt; mv .ultra/shots/look-0.jpg "$2.jpg"; show "$2.jpg"; }
"$U" --root "$PWD" list
look '{"scene":"main","size":[960,540]}' scene
look '{"asset":"fx/explosion"}' effect
look '{"asset":"materials/glass, materials/forcefield, materials/lava, materials/carpaint, materials/heat_haze, materials/ice","size":[320,240]}' materials
"$U" --root "$PWD" test sandbox '{"scene":"main","steps":[{"wait":1},{"tap":"Escape"},{"wait":0.1},{"shot":"menu"}],"size":[640,360]}' | tee -a look.txt
! grep -E "ERROR" look.txt
