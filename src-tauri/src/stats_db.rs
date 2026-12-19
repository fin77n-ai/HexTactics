use crate::domain::{
    AramhexMeta, AugmentMeta, CompTracksConfig, CoreBuildEntry, HeroAugmentItemGroup,
    HeroAugmentStat, HeroItemStat, HeroSpellStat, HeroStat, ItemMeta, ItemRecipe,
    OpggMayhemDataset, StatBand,
};
use serde::de::DeserializeOwned;
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::sync::OnceLock;

static EMBEDDED_HERO_ALIASES: OnceLock<HashMap<String, String>> = OnceLock::new();

fn embedded_hero_aliases() -> &'static HashMap<String, String> {
    EMBEDDED_HERO_ALIASES.get_or_init(|| {
        let raw = include_str!("../../data/aramhex/hero_aliases.json")
            .trim_start_matches('\u{feff}');
        serde_json::from_str(raw).unwrap_or_default()
    })
}

pub struct StatsDb {
    pub meta: AramhexMeta,
    pub heroes_all: HashMap<String, HeroStat>,
    pub heroes_top: HashMap<String, HeroStat>,
    pub hero_aliases: HashMap<String, String>,
    pub augments: HashMap<String, AugmentMeta>,
    pub item_metadata: HashMap<String, ItemMeta>,
    pub item_recipes: HashMap<String, ItemRecipe>,
    pub core_builds: HashMap<String, Vec<CoreBuildEntry>>,
    pub hero_augments_all: HashMap<String, HashMap<String, HeroAugmentStat>>,
    pub hero_augments_top: HashMap<String, HashMap<String, HeroAugmentStat>>,
    pub hero_spells_all: HashMap<String, HashMap<String, HeroSpellStat>>,
    pub hero_spells_top: HashMap<String, HashMap<String, HeroSpellStat>>,
    pub hero_items: HashMap<String, HashMap<String, HeroItemStat>>,
    pub hero_augment_items: HashMap<String, HashMap<String, HeroAugmentItemGroup>>,
    pub augment_item_fit: HashMap<String, HashMap<String, f64>>,
    pub comp_tracks: CompTracksConfig,
    pub mayhem_champions: OpggMayhemDataset,
    champion_lookup: HashMap<String, String>,
}

fn read_json_file<T: DeserializeOwned>(path: &Path) -> Result<T, String> {
    let raw = fs::read_to_string(path)
        .map_err(|e| format!("Failed to read {}: {e}", path.display()))?;
    // Strip optional UTF-8 BOM if present in generated PowerShell files
    let trimmed = raw.trim_start_matches('\u{feff}');
    serde_json::from_str(trimmed)
        .map_err(|e| format!("Failed to parse JSON {}: {e}", path.display()))
}

fn normalize_lookup_key(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_whitespace() && *c != '\'' && *c != '.' && *c != '_' && *c != '-')
        .flat_map(|c| c.to_lowercase())
        .collect()
}

/// Normalize 6-digit ARAM/Mayhem/Arena mode-prefixed item IDs to their 4-digit base ID.
pub fn normalize_item_base_id(item_id: &str) -> &str {
    if item_id == "228002" {
        return "3089";
    }
    if item_id.len() == 6
        && item_id.bytes().all(|b| b.is_ascii_digit())
        && matches!(&item_id[..2], "12" | "22" | "32" | "44" | "66" | "99")
    {
        return &item_id[2..];
    }
    item_id
}

fn fallback_item_name_zh(item_id: &str) -> Option<&'static str> {
    match item_id {
        "1054" => Some("多兰之盾"),
        "1055" => Some("多兰之刃"),
        "1056" => Some("多兰之戒"),
        "2051" => Some("守护者号角"),
        "3112" => Some("守护者法球"),
        "3177" => Some("守护者之刃"),
        "3184" => Some("守护者战锤"),
        "2052" => Some("魄罗佳肴"),
        "3340" => Some("侦查守卫"),
        "2003" => Some("生命药水"),
        "2031" => Some("复用型药水"),
        "3172" => Some("灵风"),
        "1001" => Some("速度之靴"),
        "3070" => Some("女神之泪"),
        "3802" => Some("遗失的章节"),
        "1058" => Some("无用大棒"),
        "1052" => Some("增幅典籍"),
        "1026" => Some("爆裂魔杖"),
        "1038" => Some("暴风大剑"),
        "1036" => Some("长剑"),
        _ => None,
    }
}

impl StatsDb {
    pub fn load_from_root(project_root: &Path) -> Result<Self, String> {
        let data_dir = project_root.join("data");

        // Pure aram-mayhem guard (SPEC §0.6): reject regular ARAM contamination
        let forbidden_regular_aram = data_dir.join("opgg").join("aram_champions.json");
        if forbidden_regular_aram.exists() {
            return Err(
                "Forbidden regular ARAM file data/opgg/aram_champions.json detected!".to_string(),
            );
        }

        let aramhex_dir = data_dir.join("aramhex");
        let meta: AramhexMeta = read_json_file(&aramhex_dir.join("meta.json"))?;
        let heroes_all: HashMap<String, HeroStat> =
            read_json_file(&aramhex_dir.join("heroes.json"))?;
        let heroes_top: HashMap<String, HeroStat> =
            read_json_file(&aramhex_dir.join("bands").join("top").join("heroes.json"))?;
        let hero_aliases: HashMap<String, String> =
            read_json_file(&aramhex_dir.join("hero_aliases.json")).unwrap_or_default();
        let augments: HashMap<String, AugmentMeta> =
            read_json_file(&aramhex_dir.join("augments.json"))?;
        let mut item_metadata: HashMap<String, ItemMeta> =
            read_json_file(&aramhex_dir.join("item_metadata.json"))?;
        let item_recipes: HashMap<String, ItemRecipe> =
            read_json_file(&aramhex_dir.join("item_recipes.json"))?;
        let core_builds: HashMap<String, Vec<CoreBuildEntry>> =
            read_json_file(&aramhex_dir.join("core_builds.json"))?;
        let hero_augments_all: HashMap<String, HashMap<String, HeroAugmentStat>> =
            read_json_file(&aramhex_dir.join("hero_augments.json"))?;
        let hero_augments_top: HashMap<String, HashMap<String, HeroAugmentStat>> = read_json_file(
            &aramhex_dir
                .join("bands")
                .join("top")
                .join("hero_augments.json"),
        )?;
        let hero_spells_all: HashMap<String, HashMap<String, HeroSpellStat>> =
            read_json_file(&aramhex_dir.join("hero_spells.json"))?;
        let hero_spells_top: HashMap<String, HashMap<String, HeroSpellStat>> = read_json_file(
            &aramhex_dir
                .join("bands")
                .join("top")
                .join("hero_spells.json"),
        )?;
        let hero_items: HashMap<String, HashMap<String, HeroItemStat>> =
            read_json_file(&aramhex_dir.join("hero_item_recommendations.json"))?;
        let hero_augment_items: HashMap<String, HashMap<String, HeroAugmentItemGroup>> =
            read_json_file(&aramhex_dir.join("hero_augment_items.json"))?;
        let comp_tracks: CompTracksConfig = read_json_file(&data_dir.join("comp_tracks.json"))?;
        let mayhem_champions: OpggMayhemDataset =
            read_json_file(&data_dir.join("opgg").join("mayhem_champions.json"))?;

        if mayhem_champions.meta.mode != "aram-mayhem" {
            return Err(format!(
                "Invalid OP.GG dataset mode '{}': pure 'aram-mayhem' required",
                mayhem_champions.meta.mode
            ));
        }

        // Merge extra_items_zh fallback dictionary
        for (id, zh_name) in &mayhem_champions.extra_items_zh {
            item_metadata.entry(id.clone()).or_insert_with(|| ItemMeta {
                name: zh_name.clone(),
                total: 0,
                category: "extra_mayhem".to_string(),
                icon: String::new(),
                into: Vec::new(),
                types: Vec::new(),
            });
        }

        // Build multi-key champion lookup (CN title, CN name, OP.GG slug, numeric heroId)
        let mut champion_lookup = HashMap::new();
        for (hero_id, stat) in &heroes_all {
            champion_lookup.insert(hero_id.clone(), hero_id.clone());
            champion_lookup.insert(normalize_lookup_key(&stat.name), hero_id.clone());
            champion_lookup.insert(normalize_lookup_key(&stat.title), hero_id.clone());
        }
        for (hero_id, champ) in &mayhem_champions.champions {
            champion_lookup.insert(normalize_lookup_key(&champ.slug), hero_id.clone());
            champion_lookup.insert(normalize_lookup_key(&champ.name), hero_id.clone());
        }
        // Common Riot internal alias overrides (e.g. Wukong -> MonkeyKing -> 62)
        if heroes_all.contains_key("62") {
            champion_lookup.insert("monkeyking".to_string(), "62".to_string());
            champion_lookup.insert("wukong".to_string(), "62".to_string());
        }

        // Precompute cross-hero empirical augment x item affinity index from hero_augment_items
        #[derive(Default)]
        struct AugItemAcc {
            games: f64,
            wins: f64,
            ctrl_games: f64,
            ctrl_wins: f64,
        }
        let mut grand_total_item_games: f64 = 0.0;
        let mut item_total_games: HashMap<String, f64> = HashMap::new();
        let mut aug_item_agg: HashMap<String, (f64, HashMap<String, AugItemAcc>)> = HashMap::new();

        for aug_map in hero_augment_items.values() {
            for (aug_id, group) in aug_map {
                let aug_entry = aug_item_agg
                    .entry(aug_id.clone())
                    .or_insert_with(|| (0.0, HashMap::new()));
                for item_entry in &group.items {
                    if item_entry.games == 0 {
                        continue;
                    }
                    let g = item_entry.games as f64;
                    let w = item_entry.wins as f64;
                    let (cg, cw) = item_entry
                        .control
                        .as_ref()
                        .map(|c| (c.games as f64, c.wins as f64))
                        .unwrap_or((0.0, 0.0));
                    grand_total_item_games += g;
                    *item_total_games.entry(item_entry.item.clone()).or_insert(0.0) += g;
                    aug_entry.0 += g;
                    let acc = aug_entry
                        .1
                        .entry(item_entry.item.clone())
                        .or_default();
                    acc.games += g;
                    acc.wins += w;
                    acc.ctrl_games += cg;
                    acc.ctrl_wins += cw;
                }
            }
        }

        let denom_grand = grand_total_item_games.max(1.0);
        let global_item_share: HashMap<String, f64> = item_total_games
            .into_iter()
            .map(|(item_id, g)| (item_id, g / denom_grand))
            .collect();

        let mut augment_item_fit: HashMap<String, HashMap<String, f64>> = HashMap::new();
        for (aug_id, (aug_total_item_games, items_map)) in aug_item_agg {
            if aug_total_item_games <= 0.0 {
                continue;
            }
            let mut fit_map = HashMap::new();
            for (item_id, acc) in items_map {
                if acc.games < 15.0 {
                    continue;
                }
                let global_share = global_item_share
                    .get(&item_id)
                    .copied()
                    .unwrap_or(1e-5)
                    .max(1e-5);
                let share_given_aug =
                    (acc.games + 8.0 * global_share) / (aug_total_item_games + 8.0);
                let log_ratio = (share_given_aug / global_share).ln().clamp(-1.8, 1.8);
                let ctrl_lift = if acc.ctrl_games > 0.0 {
                    (acc.wins / acc.games) - (acc.ctrl_wins / acc.ctrl_games)
                } else {
                    0.0
                };
                let conf = acc.games / (acc.games + 120.0);
                let fit = (log_ratio * 0.75 + (ctrl_lift * conf * 18.0)).clamp(-2.0, 2.2);
                fit_map.insert(item_id, fit);
            }
            if !fit_map.is_empty() {
                augment_item_fit.insert(aug_id, fit_map);
            }
        }

        // Enrich all remaining augments using cross-hero empirical co-occurrence between
        // hero_augments_all (173 heroes x all augments) and hero_items (173 heroes x core items).
        // For each (aug_id, item_id), heroes who frequently build item_id reveal whether aug_id
        // performs above/below baseline on that item's archetype!
        let mut item_hero_weights: HashMap<String, Vec<(String, f64)>> = HashMap::new();
        for (hero_id, imap) in &hero_items {
            let hero_total_item_games: f64 = imap.values().map(|s| s.games as f64).sum();
            if hero_total_item_games < 500.0 {
                continue;
            }
            for (item_id, stat) in imap {
                if stat.games < 300 {
                    continue;
                }
                let share = (stat.games as f64) / hero_total_item_games;
                if share >= 0.015 {
                    item_hero_weights
                        .entry(item_id.clone())
                        .or_default()
                        .push((hero_id.clone(), share));
                }
            }
        }

        for aug_id in augments.keys() {
            let fit_map = augment_item_fit.entry(aug_id.clone()).or_default();
            for (item_id, hero_weights) in &item_hero_weights {
                if fit_map.contains_key(item_id) {
                    continue;
                }
                let mut weighted_lift_sum = 0.0_f64;
                let mut weight_sum = 0.0_f64;
                let mut supporting_heroes = 0usize;
                for (hero_id, share) in hero_weights {
                    let Some(hero_stat) = heroes_all.get(hero_id) else {
                        continue;
                    };
                    let Some(aug_stat) = hero_augments_all
                        .get(hero_id)
                        .and_then(|m| m.get(aug_id))
                    else {
                        continue;
                    };
                    if aug_stat.games < 150 {
                        continue;
                    }
                    let g = aug_stat.games as f64;
                    let conf = g / (g + 800.0);
                    let lift = (aug_stat.win_rate - hero_stat.win_rate) * conf;
                    weighted_lift_sum += lift * (*share);
                    weight_sum += *share;
                    supporting_heroes += 1;
                }
                if supporting_heroes >= 3 && weight_sum > 0.0 {
                    let avg_lift = weighted_lift_sum / weight_sum;
                    let fit = (avg_lift * 28.0).clamp(-1.8, 1.8);
                    if fit.abs() >= 0.05 {
                        fit_map.insert(item_id.clone(), fit);
                    }
                }
            }
        }

        Ok(Self {
            meta,
            heroes_all,
            heroes_top,
            hero_aliases,
            augments,
            item_metadata,
            item_recipes,
            core_builds,
            hero_augments_all,
            hero_augments_top,
            hero_spells_all,
            hero_spells_top,
            hero_items,
            hero_augment_items,
            augment_item_fit,
            comp_tracks,
            mayhem_champions,
            champion_lookup,
        })
    }

    pub fn resolve_hero_id(&self, raw_champion_name: &str) -> Option<String> {
        let stripped = raw_champion_name
            .strip_prefix("game_character_displayname_")
            .unwrap_or(raw_champion_name);
        let key = normalize_lookup_key(stripped);
        self.champion_lookup.get(&key).cloned()
    }

    pub fn hero_icon_url(hero_id: &str) -> String {
        if let Some(alias) = embedded_hero_aliases().get(hero_id) {
            return format!("https://game.gtimg.cn/images/lol/act/img/champion/{alias}.png");
        }
        format!("https://game.gtimg.cn/images/lol/act/img/champion/{hero_id}.png")
    }

    pub fn hero_icon_url_for(&self, hero_id: &str) -> String {
        if let Some(alias) = self.hero_aliases.get(hero_id) {
            return format!("https://game.gtimg.cn/images/lol/act/img/champion/{alias}.png");
        }
        Self::hero_icon_url(hero_id)
    }

    pub fn augment_icon_url(&self, aug_id: &str) -> String {
        if let Some(meta) = self.augments.get(aug_id) {
            if !meta.icon.trim().is_empty() {
                return meta.icon.clone();
            }
        }
        format!("/augments/{aug_id}.png")
    }

    pub fn augment_desc(&self, aug_id: &str) -> String {
        self.augments
            .get(aug_id)
            .map(|m| m.desc.clone())
            .unwrap_or_default()
    }

    pub fn item_name_zh(&self, item_id: &str) -> String {
        let trimmed = item_id.trim();
        if trimmed.is_empty() {
            return String::new();
        }
        if let Some(meta) = self.item_metadata.get(trimmed) {
            if !meta.name.trim().is_empty() {
                return meta.name.clone();
            }
        }
        if let Some(recipe) = self.item_recipes.get(trimmed) {
            if !recipe.name.trim().is_empty() {
                return recipe.name.clone();
            }
        }
        if let Some(name) = fallback_item_name_zh(trimmed) {
            return name.to_string();
        }
        let base_id = normalize_item_base_id(trimmed);
        if base_id != trimmed {
            if let Some(meta) = self.item_metadata.get(base_id) {
                if !meta.name.trim().is_empty() {
                    return meta.name.clone();
                }
            }
            if let Some(recipe) = self.item_recipes.get(base_id) {
                if !recipe.name.trim().is_empty() {
                    return recipe.name.clone();
                }
            }
            if let Some(name) = fallback_item_name_zh(base_id) {
                return name.to_string();
            }
        }
        format!("装备 #{trimmed}")
    }

    pub fn item_icon_url(&self, item_id: &str) -> String {
        let trimmed = item_id.trim();
        if trimmed.is_empty() {
            return String::new();
        }
        let base_id = normalize_item_base_id(trimmed);
        if let Some(meta) = self.item_metadata.get(trimmed) {
            let icon = meta.icon.trim();
            if !icon.is_empty() {
                if base_id != trimmed && icon.contains("game.gtimg.cn/images/lol/act/img/item/") {
                    return format!("https://game.gtimg.cn/images/lol/act/img/item/{base_id}.png");
                }
                return icon.to_string();
            }
        }
        if base_id != trimmed {
            if let Some(meta) = self.item_metadata.get(base_id) {
                let icon = meta.icon.trim();
                if !icon.is_empty() {
                    return icon.to_string();
                }
            }
        }
        format!("https://game.gtimg.cn/images/lol/act/img/item/{base_id}.png")
    }

    pub fn empirical_aug_item_fit(&self, aug_id: &str, item_id: &str) -> f64 {
        self.augment_item_fit
            .get(aug_id)
            .and_then(|m| m.get(item_id))
            .copied()
            .unwrap_or(0.0)
    }

    pub fn track_augment_empirical_fit(
        &self,
        hero_id: &str,
        aug_id: &str,
        core_item_ids: &[String],
    ) -> (f64, Option<String>) {
        if core_item_ids.is_empty() {
            return (0.0, None);
        }

        let hero_group = self
            .hero_augment_items
            .get(hero_id)
            .and_then(|m| m.get(aug_id));
        let hero_base_wr = hero_group
            .and_then(|g| g.baseline.as_ref())
            .filter(|b| b.games > 0)
            .map(|b| b.wins as f64 / b.games as f64)
            .or_else(|| self.heroes_all.get(hero_id).map(|h| h.win_rate))
            .unwrap_or(0.5);

        let mut sum_fit = 0.0_f64;
        let mut count = 0usize;
        let mut best_fit = f64::NEG_INFINITY;
        let mut best_item_name: Option<String> = None;

        for item_id in core_item_ids.iter().take(4) {
            let global_fit = self.empirical_aug_item_fit(aug_id, item_id);
            let hero_entry = hero_group.and_then(|g| {
                g.items
                    .iter()
                    .find(|e| e.item == *item_id && e.games >= 20)
            });

            let combined_item_fit = if let Some(entry) = hero_entry {
                let ctrl_wr = entry
                    .control
                    .as_ref()
                    .filter(|c| c.games > 0)
                    .map(|c| c.wins as f64 / c.games as f64)
                    .unwrap_or(hero_base_wr);
                let g = entry.games as f64;
                let lift = (entry.wins as f64 / g) - ctrl_wr;
                let conf = g / (g + 100.0);
                let hero_fit = (lift * conf * 22.0).clamp(-1.8, 2.2);
                if global_fit.abs() > 1e-6 {
                    (0.55 * hero_fit + 0.45 * global_fit).clamp(-2.0, 2.2)
                } else {
                    hero_fit
                }
            } else {
                global_fit
            };

            if combined_item_fit.abs() > 1e-6 || hero_entry.is_some() {
                sum_fit += combined_item_fit;
                count += 1;
            }
            if combined_item_fit > best_fit {
                best_fit = combined_item_fit;
                best_item_name = self
                    .item_metadata
                    .get(item_id)
                    .map(|m| m.name.clone())
                    .or_else(|| self.item_recipes.get(item_id).map(|r| r.name.clone()))
                    .or_else(|| hero_entry.map(|e| e.name.clone()));
            }
        }

        if count == 0 {
            return (0.0, None);
        }

        let avg_fit = sum_fit / (count as f64);
        let final_fit = if best_fit.is_finite() {
            (0.60 * avg_fit + 0.40 * best_fit).clamp(-2.0, 2.2)
        } else {
            avg_fit.clamp(-2.0, 2.2)
        };
        let named = if best_fit > 0.15 {
            best_item_name
        } else {
            None
        };
        (final_fit, named)
    }

    /// Resolve top summoner spell pair from `hero_spells_top` / `hero_spells_all`
    /// as enrichment/fallback when OP.GG summoner spell data is missing.
    pub fn top_summoner_spells(&self, hero_id: &str, band: StatBand) -> Vec<String> {
        let spell_map = match band {
            StatBand::Top => self
                .hero_spells_top
                .get(hero_id)
                .or_else(|| self.hero_spells_all.get(hero_id)),
            StatBand::All => self.hero_spells_all.get(hero_id),
        };
        let Some(map) = spell_map else {
            return Vec::new();
        };
        let min_games = match band {
            StatBand::Top => 50,
            StatBand::All => 200,
        };
        let best_pair = map
            .iter()
            .filter(|(_, s)| s.games >= min_games)
            .max_by(|a, b| {
                a.1.win_rate
                    .partial_cmp(&b.1.win_rate)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .or_else(|| map.iter().max_by_key(|(_, s)| s.games));
        let Some((pair_key, _)) = best_pair else {
            return Vec::new();
        };
        pair_key
            .split('+')
            .map(|id| match id.trim() {
                "1" => "净化".to_string(),
                "3" => "虚弱".to_string(),
                "4" => "闪现".to_string(),
                "6" => "疾跑".to_string(),
                "7" => "治疗".to_string(),
                "13" => "清晰术".to_string(),
                "14" => "点燃".to_string(),
                "21" => "屏障".to_string(),
                "32" => "雪球".to_string(),
                other => format!("召唤师技能 #{other}"),
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn normalize_item_base_id_strips_mode_prefixes_and_maps_228002() {
        assert_eq!(normalize_item_base_id("126697"), "6697");
        assert_eq!(normalize_item_base_id("223089"), "3089");
        assert_eq!(normalize_item_base_id("994403"), "4403");
        assert_eq!(normalize_item_base_id("228002"), "3089");
        assert_eq!(normalize_item_base_id("3089"), "3089");
        assert_eq!(normalize_item_base_id("551234"), "551234");
    }

    #[test]
    fn item_name_and_icon_url_handle_six_digit_and_starter_items() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("project root")
            .to_path_buf();
        let db = StatsDb::load_from_root(&root).expect("load StatsDb");

        // 6-digit metadata & live inventory IDs rewrite gtimg URLs to 4-digit base IDs
        assert_eq!(
            db.item_icon_url("126697"),
            "https://game.gtimg.cn/images/lol/act/img/item/6697.png"
        );
        assert_eq!(
            db.item_icon_url("223089"),
            "https://game.gtimg.cn/images/lol/act/img/item/3089.png"
        );
        assert_eq!(
            db.item_icon_url("994403"),
            "https://game.gtimg.cn/images/lol/act/img/item/4403.png"
        );
        assert_eq!(
            db.item_icon_url("228002"),
            "https://game.gtimg.cn/images/lol/act/img/item/3089.png"
        );

        // Starter / consumable fallback names and 4-digit gtimg icons
        assert_eq!(db.item_name_zh("2051"), "守护者号角");
        assert_eq!(db.item_name_zh("1054"), "多兰之盾");
        assert_eq!(db.item_name_zh("2052"), "魄罗佳肴");
        assert_eq!(
            db.item_icon_url("2051"),
            "https://game.gtimg.cn/images/lol/act/img/item/2051.png"
        );
        // Live 6-digit inventory ID falls back to base 4-digit item name
        assert!(!db.item_name_zh("223089").starts_with("装备 #"));
    }
}
