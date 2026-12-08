#!/bin/bash
# Publish the screenshot page to https://project.skwa.red/city-sim/
# (the project.skwa.red Apache site, folder /var/www/proj on the droplet).
# Ships index.html and only the files it links to; serve.py, the preview
# wav and unlinked files stay home. Dry run by default: pass --go to publish.
set -euo pipefail
cd "$(dirname "$0")/../screenshots"
# Same droplet as blog.skwa.red, whose host key is already known.
HOST=${DEPLOY_HOST:-root@blog.skwa.red}
DEST=/var/www/proj/city-sim/
LIST=$(mktemp)
trap 'rm -f "$LIST"' EXIT
{
    echo index.html
    grep -oE '(src|href)="[^"#?]+' index.html | sed -E 's/^(src|href)="//' | grep -vE '^(https?:|mailto:|/)' | sort -u
} > "$LIST"
# Files the page links to that aren't here: say so and leave them out.
while read -r f; do [ -e "$f" ] || echo "warning: linked but missing: $f" >&2; done < "$LIST"
grep -vxFf <(while read -r f; do [ -e "$f" ] || echo "$f"; done < "$LIST") "$LIST" > "$LIST.ok" || true
mv "$LIST.ok" "$LIST"
echo "$(wc -l < "$LIST") files, $(du -ch $(cat "$LIST") | tail -1 | cut -f1)"
if [ "${1:-}" = "--go" ]; then
    rsync -av --files-from="$LIST" --chmod=D755,F644 . "$HOST:$DEST"
    echo "Published: https://project.skwa.red/city-sim/"
else
    rsync -an --stats --files-from="$LIST" . "$HOST:$DEST" | grep -E "Number of (regular )?files|Total file size"
    echo "Dry run only; pass --go to publish."
fi
