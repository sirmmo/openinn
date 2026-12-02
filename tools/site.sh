#!/bin/sh
# Builds the site into _site/: the documentation at the root (site/ and docs/*.md, rendered by
# tools/md.py), and the game in play/: the page (web/), the engine as WebAssembly, and every
# ruleset in games/ with a files.json listing its files, and its achievements if it has any. The
# page installs as an app, one per ruleset (manifest-<id>.webmanifest); the Pages workflow stamps
# the service worker (play/sw.js) with the commit id.
#   sh tools/site.sh            (then: python3 -m http.server -d _site 8000)
set -e
cd "$(dirname "$0")/.."
cargo build --profile wasm --target wasm32-unknown-unknown -p openinn-web
rm -rf _site
mkdir -p _site/play/games

# The game.
cp -r web/. _site/play/
cp target/wasm32-unknown-unknown/wasm/openinn_web.wasm _site/play/openinn.wasm
for g in games/*/; do
  id=$(basename "$g")
  mkdir -p "_site/play/games/$id"
  cp "$g"*.inn "$g"*.gbx "$g"*.idle "$g"idle.toml "$g"params.toml "_site/play/games/$id/" 2>/dev/null || true
  cp "$g"*.html "$g"*.css "_site/play/games/$id/" 2>/dev/null || true   # help and theme
  # Achievements, if the ruleset has them (its look's `achievements` line): the openachievements
  # manifest, the triggers and the icons.
  cp "$g"*.json "_site/play/games/$id/" 2>/dev/null || true
  [ -d "$g"achievements ] && cp -r "$g"achievements "_site/play/games/$id/"
  (cd "_site/play/games/$id" && ls *.gbx *.inn *.idle idle.toml params.toml 2>/dev/null | sort | awk 'BEGIN{printf "["} {printf "%s\"%s\"", (NR>1?",":""), $0} END{print "]"}' > files.json)
done

# What the service worker (sw.js) stores for offline play, besides the page and its code: every
# file of the game but the worker itself and the licence texts.
(cd _site/play && find . -type f ! -name sw.js ! -name offline.json ! -name '*.txt' | sed 's#^\./##' | sort |
  awk 'BEGIN{printf "["} {printf "%s\"%s\"", (NR>1?",":""), $0} END{print "]"}' > offline.json)

# The documentation.
cp site/index.html site/docs.css _site/; cp site/*.jpg _site/ 2>/dev/null || true
python3 tools/md.py docs/RULES.md site/page.html rules > _site/rules.html
python3 tools/md.py docs/ENGINE.md site/page.html engine > _site/engine.html
examples=$(mktemp)
{
  echo "# Examples"
  echo
  echo "The rulesets in [games/](https://github.com/sirmmo/openinn/tree/main/games), complete. Copy"
  echo "one as the start of your own inn; [Rulesets](RULES.md) describes every block."
  for g in games/*/; do
    id=$(basename "$g")
    name=$(awk '/^inn /{f=1} f && /^[ \t]+name /{sub(/^[ \t]+name /, ""); print; exit}' "$g"*.inn)
    echo
    echo "## ${name:-$id}"
    echo
    echo "\`games/$id/\`: [play it](play/?game=$id)."
    for f in "$g"*.inn "$g"*.gbx "$g"idle.toml "$g"params.toml "$g"*.idle; do
      [ -f "$f" ] || continue
      echo
      echo "### $(basename "$f")"
      echo
      echo '```text'
      cat "$f"
      echo '```'
    done
  done
} > "$examples"
python3 tools/md.py "$examples" site/page.html source > _site/rulesets.html
rm -f "$examples"

touch _site/.nojekyll
echo "site built in _site/ ($(du -sh _site | cut -f1))"
