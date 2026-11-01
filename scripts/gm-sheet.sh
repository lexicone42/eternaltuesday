#!/usr/bin/env bash
# gm-sheet.sh — send ONE GM action to a character's live sheet, no deploy.
# This is how level-ups land after the wave-c migration: set_slots and
# set_counters are GM-only PATCH actions (audit-logged like everything else).
#
# Usage:
#   GM_TOKEN=... scripts/gm-sheet.sh <slug> '<action-json>'
#
# Examples:
#   scripts/gm-sheet.sh rhylfryn '{"kind":"set_counters","value":[{"name":"Channel Divinity","max":2,"used":0,"recharge":"short_one"}]}'
#   scripts/gm-sheet.sh hiram '{"kind":"set_slots","value":{"spell_slots":[{"level":1,"total":4,"expended":0},{"level":2,"total":2,"expended":0}],"pact":null}}'
#   scripts/gm-sheet.sh radek '{"kind":"set_slots","value":{"spell_slots":[],"pact":{"level":2,"total":2,"expended":0}}}'
#   scripts/gm-sheet.sh rhylfryn '{"kind":"set_vitals","value":{"max_hp":16,"class_line":"Elf Cleric 2"}}'
#   scripts/gm-sheet.sh rhylfryn '{"kind":"set_name","value":"Sparkly McTwilight"}'   # label only; the slug never moves
#
# Getting a GM token: sign in at $BASE/dm, open the browser console, run
#   (await (await fetch('/auth/token')).json()).id_token
# and export it as GM_TOKEN. Tokens expire; grab a fresh one per sitting.
set -euo pipefail

BASE="${AFTERDARK_BASE:-https://ondergang.eternaltuesday.com}"
[ $# -eq 2 ] || { echo "usage: GM_TOKEN=... $0 <slug> '<action-json>'" >&2; exit 2; }
: "${GM_TOKEN:?set GM_TOKEN to a GM id_token (see header for how)}"

curl -fsS -X PATCH "$BASE/api/state/$1" \
  -H "Authorization: Bearer $GM_TOKEN" \
  -H "Content-Type: application/json" \
  -d "{\"action\": $2}"
echo
