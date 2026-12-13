#!/usr/bin/env bash
# Builds sonora-addon-vps.tar.gz: everything the VPS needs, in one folder.
#   bash services/lossless-addon/vps/pack.sh [output directory]
set -euo pipefail
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
SRC="$(dirname "$HERE")"
OUT="${1:-$PWD}"
STAGE="$(mktemp -d)"
trap 'rm -rf "$STAGE"' EXIT
mkdir "$STAGE/sonora-addon"
cp "$SRC"/server.mjs "$SRC"/worker.mjs "$SRC"/cache.mjs "$SRC"/pool.mjs "$SRC"/usage-server.mjs "$SRC"/auth.mjs "$SRC"/security.mjs "$SRC"/attestation.mjs "$SRC"/control.mjs "$SRC"/control.html "$SRC"/control.js "$SRC"/control.css "$STAGE/sonora-addon/"
mkdir -p "$OUT" "$STAGE/sonora-addon/usage-api/dashboard"
USAGE="$SRC/../../usage-api"
cp "$USAGE"/worker.mjs "$USAGE"/auth.mjs "$USAGE"/addons.mjs "$USAGE"/schema.sql "$STAGE/sonora-addon/usage-api/"
cp "$USAGE"/dashboard/index.html "$USAGE"/dashboard/dashboard.js "$USAGE"/dashboard/dashboard.css "$USAGE"/dashboard/model.mjs "$USAGE"/dashboard/session.mjs "$STAGE/sonora-addon/usage-api/dashboard/"
cp "$HERE"/import-usage.mjs "$STAGE/sonora-addon/"
cp "$HERE"/install.sh "$HERE"/sonora-addon.env "$HERE"/README.md "$STAGE/sonora-addon/"
tar -czf "$OUT/sonora-addon-vps.tar.gz" -C "$STAGE" sonora-addon
echo "$OUT/sonora-addon-vps.tar.gz"

python3 - "$STAGE" "$OUT" <<'PYZIP'
import pathlib,sys,zipfile,hashlib
stage,out=map(pathlib.Path,sys.argv[1:])
archive=out/'sonora-hostinger.zip'
with zipfile.ZipFile(archive,'w',zipfile.ZIP_DEFLATED) as z:
 for f in sorted((stage/'sonora-addon').rglob('*')):
  if f.is_file(): z.write(f,f.relative_to(stage))
(out/'sonora-hostinger.zip.sha256').write_text(hashlib.sha256(archive.read_bytes()).hexdigest()+'  '+archive.name+'\n')
print(archive)
PYZIP
