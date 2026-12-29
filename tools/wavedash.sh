#!/bin/sh
# Builds OpenInn's rulesets for Wavedash (https://wavedash.com) and uploads each as a new build:
#   sh tools/wavedash.sh [game]     dungeon-inn (The Gilded Mimic), slow-orbit (The Slow Orbit),
#                                   village-inn (The Wheatsheaf)
# Each ruleset is its own Wavedash game, configured in wavedash/<game>/wavedash.toml. This builds
# the site as the Pages workflow does (tools/site.sh), then fills wavedash/<game>/build/ with the
# game (_site/play/) and only that ruleset, which the page opens without ?game=; links to the
# documentation point to the published site. With the `wavedash` CLI on PATH it then runs
# `wavedash build push` there (WAVEDASH_TOKEN from the environment); without it, or with
# WAVEDASH_DRY_RUN=1, it only says what it would push. The build id the CLI
# prints ("Build ID: <id>") goes to $WAVEDASH_BUILD_ID_FILE (if set) and, in GitHub Actions, to
# $GITHUB_OUTPUT as build_id; WAVEDASH_PUBLISH=1 then publishes it (`wavedash publish <id> --yes`,
# retried while Wavedash still processes the build; WAVEDASH_SUMMARY is the release summary if set).
# The game id: WAVEDASH_GAME_ID_<GAME> (e.g. WAVEDASH_GAME_ID_SLOW_ORBIT), else WAVEDASH_GAME_ID
# when pushing one game, else game_id in the game's wavedash.toml.
set -e
cd "$(dirname "$0")/.."
GAMES="dungeon-inn slow-orbit village-inn"
DOCS=https://ingmmo.com/openinn
only=${1:-all}
case " all $GAMES " in
  *" $only "*) ;;
  *) echo "unknown game '$only': one of $GAMES, or all" >&2; exit 2 ;;
esac

# Edits a file in place with sed (the same on GNU and BSD).
edit() { f=$1; shift; sed "$@" "$f" > "$f.tmp" && mv "$f.tmp" "$f"; }

# Every relative path the build's pages and scripts name must be in it; none may start at /.
check() {
  b=$1
  [ -f "$b/index.html" ] || { echo "$b/index.html is missing" >&2; exit 1; }
  bad=$(find "$b" -type f \( -name '*.html' -o -name '*.js' -o -name '*.css' \) ! -path '*/vendor/*' ! -name '*.min.js' |
    while read -r f; do
      d=$(dirname "$f")
      { grep -oE '(src|href)="[^"]*"' "$f" | sed -E 's/^(src|href)="//; s/"$//'
        grep -oE "(from|import\\() *['\"]\\.{1,2}/[^'\"]*['\"]" "$f" | sed -E "s/^(from|import\\() *['\"]//; s/['\"]\$//"
      } | while read -r r; do
        case $r in '' | '#'* | *'://'* | '//'* | data:* | mailto:* | javascript:* | *'$'* | *'{'*) continue ;; /*) echo "$f: $r starts at /"; continue ;; esac
        p=${r%%[?#]*}
        [ -z "$p" ] || [ -e "$d/$p" ] || echo "$f: $r is not in the build"
      done
    done)
  [ -z "$bad" ] || { echo "$bad" >&2; exit 1; }
}

# The variable that holds a game's id, and the id: game_id <game> <folder of its wavedash.toml>.
id_var() { echo "WAVEDASH_GAME_ID_$(echo "$1" | tr 'a-z-' 'A-Z_')"; }
game_id() {
  eval "id=\${$(id_var "$1"):-}"
  [ -n "$id" ] || [ "$only" = all ] || id=${WAVEDASH_GAME_ID:-}
  [ -n "$id" ] || id=$(sed -n 's/^game_id *= *"\([^"]*\)".*/\1/p' "$2/wavedash.toml")
  echo "$id"
}

# Uploads one build: push <game> <folder of its wavedash.toml> <its upload_dir>.
push() {
  slug=$1 conf=$2 build=$3
  check "$build"
  id=$(game_id "$slug" "$conf")
  msg=${WAVEDASH_MESSAGE:-"$slug $(git rev-parse --short HEAD 2>/dev/null || echo local)"}
  size=$(du -sh "$build" | cut -f1)
  if command -v wavedash >/dev/null 2>&1 && [ -z "${WAVEDASH_DRY_RUN:-}" ]; then
    case $id in '' | SET-ME) echo "$slug: no Wavedash game id: set $(id_var "$slug") or game_id in $conf/wavedash.toml" >&2; exit 1 ;; esac
    [ -n "${WAVEDASH_TOKEN:-}" ] || echo "$slug: WAVEDASH_TOKEN is not set; the CLI uses its own login, if any" >&2
    echo "$slug: pushing $build ($size) to Wavedash game $id"
    log=$(mktemp)
    # (Not piped through tee: sh has no pipefail, and a failed upload must fail the script.)
    if ! (cd "$conf" && WAVEDASH_GAME_ID=$id wavedash build push -m "$msg") > "$log" 2>&1; then
      cat "$log"; rm -f "$log"; echo "$slug: wavedash build push failed" >&2; exit 1
    fi
    cat "$log"
    # The CLI prints "Build ID: <id>" once the upload is done (docs.wavedash.com/tutorials/ci-cd).
    bid=$(sed 's/\x1b\[[0-9;]*m//g' "$log" | sed -n 's/^ *Build ID: *\([A-Za-z0-9_-]*\).*/\1/p' | tail -n 1)
    rm -f "$log"
    [ -n "$bid" ] || { echo "$slug: no 'Build ID:' line in the CLI's output" >&2; exit 1; }
    echo "$slug: build $bid"
    [ -z "${WAVEDASH_BUILD_ID_FILE:-}" ] || echo "$bid" >> "$WAVEDASH_BUILD_ID_FILE"
    [ -z "${GITHUB_OUTPUT:-}" ] || echo "build_id=$bid" >> "$GITHUB_OUTPUT"
    published=no
    if [ "${WAVEDASH_PUBLISH:-0}" = 1 ] || [ "${WAVEDASH_PUBLISH:-}" = true ]; then
      echo "$slug: publishing build $bid"
      # Wavedash processes a build after the upload: "Only completed builds can be published" until
      # then. Retry every 20 s for up to WAVEDASH_PUBLISH_WAIT seconds (default 15 minutes).
      waited=0; limit=${WAVEDASH_PUBLISH_WAIT:-900}
      while :; do
        if [ -n "${WAVEDASH_SUMMARY:-}" ]; then
          out=$(cd "$conf" && WAVEDASH_GAME_ID=$id wavedash publish "$bid" --summary "$WAVEDASH_SUMMARY" --yes 2>&1) && rc=0 || rc=$?
        else
          out=$(cd "$conf" && WAVEDASH_GAME_ID=$id wavedash publish "$bid" --yes 2>&1) && rc=0 || rc=$?
        fi
        echo "$out"
        if [ "$rc" = 0 ]; then published=yes; break; fi
        if echo "$out" | grep -q -i "only completed builds" && [ "$waited" -lt "$limit" ]; then
          echo "$slug: build $bid still processing, retrying in 20 s ($waited s so far)"
          sleep 20; waited=$((waited + 20))
          continue
        fi
        # Not published (e.g. the store page is incomplete): note it, go on with the other games,
        # and fail at the end.
        echo "$slug: build $bid uploaded but not published" >&2
        unpublished="$unpublished $slug"; published=no
        break
      done
    fi
    [ -z "${GITHUB_STEP_SUMMARY:-}" ] || echo "- $slug: Wavedash build $bid (published: $published)" >> "$GITHUB_STEP_SUMMARY"
  else
    echo "$slug: would push $build ($size) to Wavedash game ${id:-SET-ME}: cd $conf && wavedash build push -m \"$msg\""
    if [ "${WAVEDASH_PUBLISH:-0}" = 1 ] || [ "${WAVEDASH_PUBLISH:-}" = true ]; then
      echo "$slug: then would publish it: wavedash publish <BUILD_ID> --yes"
    fi
  fi
}

sh tools/site.sh

unpublished=""
for g in $GAMES; do
  [ "$only" = all ] || [ "$only" = "$g" ] || continue
  b=wavedash/$g/build
  rm -rf "$b"
  mkdir -p "$b/games"
  for f in _site/play/*; do [ "$f" = _site/play/games ] || cp -r "$f" "$b/"; done
  cp -r "_site/play/games/$g" "$b/games/"
  # No service worker (offline play is for the installed app, and a worker must not claim the
  # platform's frame); the page registers none in a frame anyway.
  rm -f "$b/sw.js" "$b/offline.json"
  for js in main.js app.js; do
    edit "$b/js/$js" -e "s#params.get('game') || 'dungeon-inn'#params.get('game') || '$g'#"
    grep -q "params.get('game') || '$g'" "$b/js/$js" || { echo "web/js/$js no longer picks its ruleset the way this script expects" >&2; exit 1; }
  done
  edit "$b/index.html" -e "s#<a href=\"\\.\\./rulesets\\.html\">#<a href=\"$DOCS/rulesets.html\" target=\"_blank\" rel=\"noopener\">#" \
    -e "s#<a href=\"\\.\\./\">#<a href=\"$DOCS/\" target=\"_blank\" rel=\"noopener\">#"
  push "$g" "wavedash/$g" "$b"
done
[ -z "$unpublished" ] || { echo "uploaded but not published:$unpublished" >&2; exit 1; }
