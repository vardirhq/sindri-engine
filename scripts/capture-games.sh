#!/usr/bin/env bash
# Retake the sindri-games pictures in site/screenshots.
#
#   scripts/capture-games.sh GAMES_DIR [GAME ...]
#
# GAMES_DIR holds a checkout of each game, named as its repository is. Each
# game is played with the steps below by `sindri play run`, photographed at
# 1440x900 and saved as a 1200x750 JPEG. Set SINDRI to use a built `sindri`.
# Without a GPU, Mesa's software Vulkan driver is enough.
set -euo pipefail

games=$(cd "${1:?usage: capture-games.sh GAMES_DIR [GAME ...]}" && pwd)
shift
root=$(cd "$(dirname "$0")/.." && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
if [[ -z "${SINDRI:-}" ]]; then
  cargo build --quiet --release --manifest-path "$root/Cargo.toml" -p sindri-cli
  SINDRI="$root/target/release/sindri"
fi
wanted=("$@")
failed=0

# shoot REPOSITORY PICTURE SCENE STEPS; an empty SCENE is the game's own first.
shoot() {
  local repo=$1 picture=$2 scene=$3 steps=$4
  if ((${#wanted[@]})) && [[ " ${wanted[*]} " != *" $repo "* ]]; then return; fi
  local args=("$games/$repo" --size 1440x900 --shots "$work" --steps "$steps shot:$picture")
  if [[ -n "$scene" ]]; then args+=(--scene "$scene"); fi
  if ! "$SINDRI" play run "${args[@]}" >"$work/$picture.log" 2>&1; then
    echo "FAILED $repo"
    tail -n 5 "$work/$picture.log"
    failed=1
    return
  fi
  convert "$work/$picture.png" -resize 1200x750 -strip -interlace Plane -quality 84 \
    "$root/site/screenshots/$picture.jpg"
  echo "took $picture.jpg"
}

shoot causeway causeway "" \
  "wait:1 key:Enter wait:7 key:Enter wait:2 key:E wait:5"
shoot orbital orbital "" \
  "wait:1 click:title-rush wait:3"
# Christmas Eve, and Mom wants to know what Agnes is doing up.
shoot dont-wake-dad dont-wake-dad "" \
  "wait:0.4 set:Won.doors=8 set:Night.n=7 set:Night.kid=0 key:Enter wait:0.5 key:Enter wait:0.5
   key:Enter wait:1.2 set:Night.x=7.4 set:Night.z=5.5 wait:4.4"
# Agnes the bee, with a donut, sends Dad flying.
shoot fighting fighting "" \
  "wait:0.3 key:J wait:1 key:ArrowDown key:ArrowDown key:J wait:1.4 key:F wait:0.1
   key:D key:D key:S key:D key:D key:D key:D key:J wait:0.1
   key:ArrowRight key:ArrowRight key:ArrowDown key:ArrowRight key:ArrowRight key:ArrowRight
   key:F key:J wait:8 hold:D wait:0.55 release:D key:F wait:0.2 key:F wait:0.22 key:F wait:0.4
   hold:D wait:0.35 release:D hold:S key:G wait:0.12 release:S wait:0.12"
shoot scorchball scorchball "" \
  "wait:0.5 key:Enter wait:4 hold:A wait:0.5 release:A hold:D wait:0.6"
shoot stillwater stillwater "" \
  "wait:0.2 click:cast wait:4.4 click:cast wait:0.1 hold:Space wait:0.9 release:Space wait:0.68
   hold:Space wait:0.9 release:Space wait:0.68 hold:Space wait:0.7"
shoot borough borough "" \
  "wait:0.3 click:launcher-continue wait:2 hold:E wait:0.25 release:E hold:A wait:0.4 release:A wait:0.8"
# Two deep digs pay for the oxygen garden and the diner.
shoot underhold underhold "" \
  "wait:0.3 hold:S wait:9 release:S hold:W wait:5 release:W wait:0.5
   hold:S wait:11 release:S hold:W wait:6 release:W wait:0.5
   hold:D wait:2.7 release:D wait:0.6 key:B wait:3
   hold:A wait:2 release:A wait:0.6 key:B wait:3 hold:A wait:0.8 release:A wait:0.3"
shoot planet-game tiny-worlds level-7.scene \
  "wait:0.3 place:hero=1.9,0.7 wait:0.4 key:Space wait:0.3 key:Space wait:0.35"
shoot lamplighter lamplighter "" \
  "wait:1 key:Enter wait:4 hold:ArrowLeft wait:2 release:ArrowLeft
   hold:ArrowDown wait:3 release:ArrowDown wait:4 hold:ArrowRight wait:3 release:ArrowRight
   wait:0.5 hold:ArrowUp wait:2 release:ArrowUp"
shoot drift drift "" \
  "wait:1 hold:A wait:0.45 release:A wait:0.4"
shoot flappy flappy "" \
  "wait:0.4 key:Space wait:0.85 key:Space wait:0.5 key:Space wait:0.9 key:Space wait:0.12"
# On the Lamp Road, flaring at the last lamp before the bridge.
shoot tinderfoot tinderfoot road.scene \
  "save:woken=true save:found_flare=true save:told_flare=true save:been_1=true save:been_2=true save:been_3=true
   place:hare=60,13 wait:2.5 hold:D wait:0.62 hold:Space hold:C wait:0.12"
exit "$failed"
