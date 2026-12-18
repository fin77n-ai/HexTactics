# OP.GG ARAM: Mayhem (海克斯大乱斗) Data Probe & Purity Report

> **CRITICAL DATA PURITY RULE (FORBIDDEN vs ALLOWED)**:
> - **FORBIDDEN**: `https://lol-api-champion.op.gg/api/global/champions/aram` and `/aram/{id}/none` return **regular ARAM (`mode=aram`)**, NOT Hextech ARAM: Mayhem! Never extract or commit `data/opgg/aram_champions.json` — `scripts/validate-data.ps1` hard-fails if regular ARAM data is present.
> - **ALLOWED & EXTRACTED**: `https://op.gg/zh-cn/lol/modes/aram-mayhem` and `/zh-cn/lol/modes/aram-mayhem/{slug}/build` (Next.js App Router RSC) provide **100% pure Hextech ARAM: Mayhem (`mode=aram-mayhem`)** data, already extracted for all **173/173** champions into `data/opgg/mayhem_champions.json`.

- **Probed Date**: 2026-12-17
- **Observed Patch**: `16.24.1` (`mode = "aram-mayhem"`, `173/173` champions extracted)
- **Auth / Scraping Block Status**: None for public GET requests with standard browser `User-Agent` (HTTP `200` on all verified endpoints).

## 1. Verified URLs & Endpoints

### A. Public JSON API (`lol-api-champion.op.gg`) — Cleanest Extraction Target
| Endpoint | Status | Size | Contents |
|---|---|---|---|
| `https://lol-api-champion.op.gg/api/global/champions/aram` | `200` | ~83 KB | All **173** ARAM champions: `id`, `average_stats` (`play`, `win_rate`, `pick_rate`, `kda`, `tier`, `rank`, `tier_data`), `meta.match_count` (`4,864,720`). |
| `https://lol-api-champion.op.gg/api/global/champions/aram/{championId}/none` | `200` | ~18 KB/champ | Full ARAM build JSON for one champion (tested `266` Aatrox). |
| `https://lol-api-champion.op.gg/api/meta/champions?hl=zh_CN` | `200` | ~4.6 MB | Localized ZH-CN champion metadata (`id`, `key`, `name`, `title`, `tags`, `stats`, `passive`, `spells`). |
| `https://lol-api-champion.op.gg/api/global/champions/aram-mayhem` (and `aram_mayhem`, `kiwi`) | `422` | 30 B | Returns `{"message":"Mode was invalid"}` — ARAM: Mayhem is **not** exposed under those mode slugs on `lol-api-champion.op.gg`. |

### B. Web Pages (`op.gg/lol/modes/...`) — Next.js App Router RSC
*(Note: legacy `/modes/aram` returns `404`; active routes are under `/lol/modes/...`.)*
| URL | Status | Size | Contents |
|---|---|---|---|
| `https://op.gg/lol/modes/aram` & `/zh-cn/lol/modes/aram` | `200` | ~810 KB | ARAM Tier List (Patch 16.24). |
| `https://op.gg/lol/modes/aram-mayhem` & `/zh-cn/lol/modes/aram-mayhem` | `200` | ~2.2 MB | **ARAM: Mayhem (海克斯大乱斗)** Tier List + Augment catalog in Next.js RSC (`self.__next_f.push`). |
| `https://op.gg/lol/modes/aram-mayhem/{key}/build` & `/zh-cn/lol/modes/aram-mayhem/{key}/build` | `200` | ~670 KB | Per-champion ARAM: Mayhem build (rendered as RSC virtual DOM: `starter_items`, `core_items`, `boots`, `skills`, and top Mayhem `aram-augment` icons/recommendations). |

## 2. Field-by-Field Gap Analysis vs. CN `aramhex-data` (15.66M Matches)

| Field Needed by `HexTactics` | Available on OP.GG? | Source & Schema | Recommendation |
|---|---|---|---|
| **Skill Order (`skill_priority_note`)** | **YES (Clean JSON)** | `aram/{id}/none` → `data.skill_masteries[]` (`ids: ["Q","E","W"]`, `play`, `win`, `pick_rate`) + `data.skills[]` (exact 1–15 level order) | **Extract from OP.GG `aram/{id}/none`** for all 173 champions (173 polite GETs, ~18 KB each). |
| **ARAM Starting Items** | **YES (Clean JSON)** | `aram/{id}/none` → `data.starter_items[]` (`ids: [1001, 3133]`, `play`, `win`, `pick_rate`), `data.boots[]`, `data.summoner_spells[]` (`[4, 32]` Flash+Snowball) | **Extract from OP.GG `aram/{id}/none`** alongside skill order. |
| **ARAM Tier / Winrate / Game Length Curves** | **YES (Clean JSON)** | `aram` (1 call, all 173 champs) + `aram/{id}/none` → `data.game_lengths[]` | **Extract from OP.GG `aram`** as a single 83 KB snapshot. |
| **ARAM Balance Modifiers (`damage_dealt`, `damage_taken`, `healing`, `shielding`, `ability_haste`)** | **NO** | Not present in `meta/champions`, `aram`, or `aram/{id}/none` JSON payloads. | **Do NOT use OP.GG** for ARAM balance buffs/nerfs — pull from **CommunityDragon** (`cdragon` champion bin / `aram` balance table) or Riot/Wiki data instead. |
| **ARAM: Mayhem Augments** | **Partial (RSC HTML only)** | `op.gg/zh-cn/lol/modes/aram-mayhem` renders Global Mayhem augments in RSC DOM, with no direct public JSON endpoint found on `lol-api-champion.op.gg`. | **Keep CN `aramhex-data` (QQ 15.66M CN matches)** as the primary source of truth for CN Mayhem augments & items; it is strictly superior in sample size, CN meta fidelity, and structured JSON availability. |

## 3. Completed Pure Mayhem Extraction (`data/opgg/mayhem_champions.json`)
- Extracted **173/173** champions directly from `/zh-cn/lol/modes/aram-mayhem` RSC (`meta.mode = "aram-mayhem"`), containing:
  - `tier` (`1..5`), `rank` (`1..173`)
  - `skill_priority` / `skill_order_str` (e.g. `W>Q>E`, with graceful fallback for Viktor `112`)
  - `summoner_spells` (localized ZH-CN names)
  - `starter_builds`, `boots`, `extra_items_zh` (129 ZH-CN fallback item names)
  - `top_augments` (Global Mayhem Top 10 augments used for dual-server `🌏 双服海斗强卡` endorsement alongside CN 15.66M `aramhex-data`)
- Regular ARAM (`lol-api-champion.op.gg/.../aram`) is strictly excluded and blocked by `scripts/validate-data.ps1`.
