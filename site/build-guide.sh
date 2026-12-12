#!/bin/sh
# Builds the user guide (docs/user-guide/*.md) into HTML pages for the website.
# Usage: site/build-guide.sh OUT_DIR   (pages go to OUT_DIR/guide/, screenshots to OUT_DIR/)
set -eu
out="$1"
mkdir -p "$out/guide"
for md in docs/user-guide/*.md; do
  name=$(basename "$md" .md)
  [ "$name" = README ] && name=index
  title=$(sed -n 's/^# //p' "$md" | head -n 1)
  pandoc "$md" --from gfm --to html5 --standalone --no-highlight \
    --template site/guide/template.html --lua-filter site/guide/links.lua \
    --metadata pagetitle="$title" -o "$out/guide/$name.html"
done
cp docs/*.png "$out/"
