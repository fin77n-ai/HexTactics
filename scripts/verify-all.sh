#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

echo "==> [1/7] ACE / Vanguard Anti-Cheat Symbol & Crate Gate ..."
python3 - "$ROOT_DIR" <<'PYEOF'
import os, re, sys

root = sys.argv[1]
forbidden_symbols = [
    "OpenProcess", "NtOpenProcess", "ReadProcessMemory", "WriteProcessMemory",
    "NtReadVirtualMemory", "NtWriteVirtualMemory", "VirtualAllocEx", "VirtualProtectEx",
    "CreateRemoteThread", "CreateToolhelp32Snapshot", "EnumProcesses", "EnumProcessModules",
    "K32EnumProcessModules", "SetWindowsHookEx", "GetAsyncKeyState", "SendInput",
    "mouse_event", "keybd_event", "requireAdministrator", 'uiAccess="true"',
]
forbidden_crates = [
    "sysinfo", "proc-mem", "read-process-memory", "dll-syringe",
    "hudhook", "retour", "minhook", "rdev", "device_query", "enigo",
]
allowed_exts = {".rs", ".ts", ".tsx", ".toml", ".json", ".xml", ".manifest"}
skip_dirs = {"target", "gen", "node_modules", "dist", ".git"}

violations = []
for sub in ("src-tauri", "src"):
    base = os.path.join(root, sub)
    if not os.path.isdir(base):
        continue
    for dirpath, dirnames, filenames in os.walk(base):
        dirnames[:] = [d for d in dirnames if d not in skip_dirs]
        for fname in filenames:
            if os.path.splitext(fname)[1] not in allowed_exts:
                continue
            fpath = os.path.join(dirpath, fname)
            with open(fpath, "r", encoding="utf-8", errors="ignore") as f:
                text = f.read()
            for sym in forbidden_symbols:
                if sym in text:
                    violations.append(f"[Source] {os.path.relpath(fpath, root)} contains forbidden symbol: {sym}")

cargo_lock = os.path.join(root, "src-tauri", "Cargo.lock")
if os.path.isfile(cargo_lock):
    with open(cargo_lock, "r", encoding="utf-8", errors="ignore") as f:
        lock_text = f.read()
    for crate in forbidden_crates:
        if re.search(rf'name\s*=\s*"{re.escape(crate)}"', lock_text):
            violations.append(f"[Cargo.lock] Forbidden high-risk crate detected: {crate}")

if violations:
    print(f"[FAIL] Anti-cheat safety gate blocked {len(violations)} violation(s):", file=sys.stderr)
    for v in violations:
        print(f"  - {v}", file=sys.stderr)
    sys.exit(1)

print("[PASS] Anti-cheat gate: zero forbidden Win32 symbols or blacklisted crates.")
PYEOF

echo "==> [2/7] Python3 Data Schema & Purity Gate ..."
python3 - "$ROOT_DIR" <<'PYEOF'
import json, os, sys

root = sys.argv[1]
errors = []

def load_json(rel_path):
    p = os.path.join(root, rel_path)
    if not os.path.isfile(p):
        errors.append(f"Missing required file: {rel_path}")
        return None
    try:
        with open(p, "r", encoding="utf-8") as f:
            return json.load(f)
    except Exception as exc:
        errors.append(f"Invalid JSON in {rel_path}: {exc}")
        return None

# 1. Purity gate: no regular ARAM file
forbidden_aram = os.path.join(root, "data", "opgg", "aram_champions.json")
if os.path.exists(forbidden_aram):
    errors.append("Regular ARAM file detected (data/opgg/aram_champions.json); only aram-mayhem data is allowed.")

heroes = load_json("data/aramhex/heroes.json")
augments = load_json("data/aramhex/augments.json")
items_raw = load_json("data/aramhex/item_metadata.json")
recipes = load_json("data/aramhex/item_recipes.json")
mayhem = load_json("data/opgg/mayhem_champions.json")
tracks_doc = load_json("data/comp_tracks.json")
rois = load_json("config/rois.json")

if isinstance(heroes, dict):
    if len(heroes) != 173:
        errors.append(f"Expected 173 heroes in data/aramhex/heroes.json, got {len(heroes)}")
if isinstance(augments, dict):
    if len(augments) != 238:
        errors.append(f"Expected 238 augments in data/aramhex/augments.json, got {len(augments)}")

if isinstance(mayhem, dict):
    mode = str((mayhem.get("meta") or {}).get("mode", ""))
    if "aram-mayhem" not in mode:
        errors.append(f"data/opgg/mayhem_champions.json meta.mode must contain 'aram-mayhem' (got '{mode}')")
    champions = mayhem.get("champions") or {}
    if isinstance(heroes, dict):
        missing = [k for k in heroes.keys() if k not in champions]
        if missing:
            errors.append(f"mayhem_champions.json missing {len(missing)} hero(es): {missing[:5]}")

valid_aug_ids = set(augments.keys()) if isinstance(augments, dict) else set()
items_map = (items_raw.get("items") if isinstance(items_raw, dict) and isinstance(items_raw.get("items"), dict) else items_raw) or {}
valid_item_ids = set(str(k) for k in items_map.keys()) if isinstance(items_map, dict) else set()

if isinstance(recipes, dict):
    if len(recipes) == 0:
        errors.append("data/aramhex/item_recipes.json is empty")
    for rid, rval in recipes.items():
        comps = (rval or {}).get("components") or []
        for c in comps:
            if str(c.get("id", "")) == str(rid):
                errors.append(f"item_recipes.json self-cycle detected for item ID: {rid}")
else:
    errors.append("data/aramhex/item_recipes.json must be a JSON object")

if isinstance(rois, dict):
    layouts = rois.get("layouts") or {}
    if len(layouts.get("cards_3") or []) != 3:
        errors.append("config/rois.json layouts.cards_3 must have exactly 3 slots")
    if len(layouts.get("cards_4") or []) != 4:
        errors.append("config/rois.json layouts.cards_4 must have exactly 4 slots")

if isinstance(tracks_doc, dict):
    tracks = tracks_doc.get("tracks") or []
    if len(tracks) != 26:
        errors.append(f"Expected 26 comp tracks in data/comp_tracks.json, got {len(tracks)}")
    gr = tracks_doc.get("global_rules") or {}
    for field in ("late_game_decay_item_ids", "tear_family_item_ids"):
        for iid in gr.get(field) or []:
            if str(iid) not in valid_item_ids:
                errors.append(f"global_rules.{field} unknown item ID: {iid}")
    for rule in gr.get("counter_triggers") or []:
        for field in ("watch_enemy_item_ids", "team_grievous_item_ids", "inject_ad_item_ids", "inject_ap_item_ids", "inject_tank_item_ids"):
            for iid in rule.get(field) or []:
                if str(iid) not in valid_item_ids:
                    errors.append(f"CounterTrigger [{rule.get('id')}].{field} unknown item ID: {iid}")
    req_fields = ("id", "name", "core_item_ids", "pivot_augment_ids", "synergy_augment_ids", "anti_trap_augment_ids")
    for t in tracks:
        tid = t.get("id", "<missing-id>")
        for rf in req_fields:
            if rf not in t:
                errors.append(f"Track [{tid}] missing required field: {rf}")
        for afield in ("pivot_augment_ids", "synergy_augment_ids", "anti_trap_augment_ids"):
            for aid in t.get(afield) or []:
                if str(aid) not in valid_aug_ids:
                    errors.append(f"Track [{tid}] unknown {afield}: {aid}")
        for ifield in ("core_item_ids", "anti_trap_item_ids"):
            for iid in t.get(ifield) or []:
                if str(iid) not in valid_item_ids:
                    errors.append(f"Track [{tid}] unknown {ifield}: {iid}")

if errors:
    print(f"[FAIL] Data validation failed ({len(errors)} error(s)):", file=sys.stderr)
    for e in errors:
        print(f"  - {e}", file=sys.stderr)
    sys.exit(1)

print(f"[PASS] Data gate: {len(heroes)} heroes, {len(augments)} augments, {len(tracks_doc['tracks'])} comp tracks, aram-mayhem pure, 0 recipe cycles.")
PYEOF

echo "==> [3/7] Cargo Clippy ..."
if [[ "${1:-}" == "--data-only" ]]; then
  echo "[PASS] --data-only gates (1-2/7) passed!"
  exit 0
fi
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings

echo "==> [4/7] Cargo Test ..."
cargo test --manifest-path src-tauri/Cargo.toml

echo "==> [5/7] TypeScript Typecheck ..."
npm run typecheck

echo "==> [6/7] Vitest Frontend Tests ..."
npm test

echo "==> [7/7] Vite Production Build ..."
npm run build

echo "[PASS] All 7 HexTactics verification gates passed!"
