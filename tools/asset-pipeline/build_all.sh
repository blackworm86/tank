#!/usr/bin/env bash
# PROTOTYPE - NOT FOR PRODUCTION
# Rustline Commander asset pipeline (design/asset-pipeline.md): builds every spec, packs, checks, draws the board.
#   bash tools/asset-pipeline/build_all.sh            all specs
#   bash tools/asset-pipeline/build_all.sh apc_cmd    one (then pack and check everything)
# Blender: $BLENDER, or the newest one installed under Program Files.
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$HERE/../.." && pwd)"
SPECS="$ROOT/prototypes/rustline-commander/assets/specs"
B="${BLENDER:-}"
if [ -z "$B" ]; then B="$(ls -d "/c/Program Files/Blender Foundation"/Blender*/ 2>/dev/null | sort -V | tail -1)blender.exe"; fi
[ -x "$B" ] || { echo "Blender not found: set BLENDER"; exit 2; }
LIST=()
if [ $# -gt 0 ]; then for id in "$@"; do LIST+=("$SPECS/$id.json"); done
else for f in "$SPECS"/*.json; do [ "$(basename "$f")" = palette.json ] || LIST+=("$f"); done; fi
# the soldiers (family "soldier") have their own build: a skeleton, rigid parts and the animations (soldier.py)
VEH=(); MEN=()
for f in "${LIST[@]}"; do if grep -q '"family": "soldier' "$f"; then MEN+=("$f"); else VEH+=("$f"); fi; done
if [ ${#VEH[@]} -gt 0 ]; then "$B" -b --factory-startup -P "$HERE/build.py" -- "${VEH[@]}" 2>&1 | grep -E '^BUILD|Error|Traceback|File "' || true; fi
if [ ${#MEN[@]} -gt 0 ]; then "$B" -b --factory-startup -P "$HERE/soldier.py" -- "${MEN[@]}" 2>&1 | grep -E '^BUILD|Error|Traceback|File "' || true; fi
# the soldiers' silhouettes against their concept (the overlap; out/concept/)
for s in "${MEN[@]}"; do python "$HERE/concept_measure.py" "$s" --compare | grep -E "^COMPARE" || true; done
# the vehicles measured on their sheet (iteration 168: those whose spec has concept_views; design/vehicle-procedure.md)
VM=(); for f in "${VEH[@]}"; do if grep -q '"concept_views"' "$f"; then VM+=("$(basename "$f" .json)"); fi; done
if [ ${#VM[@]} -gt 0 ]; then
  "$B" -b --factory-startup -P "$HERE/vehicle_views.py" -- "${VM[@]}" 2>&1 | grep -E 'Error|Traceback' || true
  python "$HERE/vehicle_measure.py" "${VM[@]}" | grep -E "^COMPARE" || true
fi
python "$HERE/pack.py"
rc=0; python "$HERE/check.py" || rc=$?
python "$HERE/board.py"   # the board: tools/asset-pipeline/out/board.html
exit $rc
