use crate::domain::{
    AugmentMeta, AugmentRarity, CardTagType, CompTrack, CounterAlert, DamageProfile, EvaluatedCard,
    GrayscreenBrief, HeartsteelAdvice, MatchState, MayhemHeroProfile, RecipeComponent,
    RecommendedTrackDetail, StatBand, TacticalPlan,
};
use crate::stats_db::StatsDb;
use std::collections::HashSet;

pub const REROLL_GUARD_WINDOW_MS: u64 = 45_000;
const MAX_AUGMENT_STAGE: u8 = 6;
const BAYESIAN_PRIOR_ALL: f64 = 1500.0;
const BAYESIAN_PRIOR_TOP: f64 = 250.0;
const LOW_SAMPLE_THRESHOLD_TOP: u64 = 300;

/// Classify all 173 League of Legends champions as Melee (`Some(true)`) or Ranged (`Some(false)`).
/// Matches numeric `hero_id`, localized Chinese `name` / `title`, and English champion names/slugs
/// (Riot 2999 `allgamedata` returns localized CN names or English internal names).
pub fn is_melee_champion(hero_id_or_name: &str) -> Option<bool> {
    let trimmed = hero_id_or_name.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.bytes().all(|b| b.is_ascii_digit()) {
        if let Ok(id) = trimmed.parse::<usize>() {
            if id < 1024 {
                static NUMERIC_CACHE: std::sync::OnceLock<[u8; 1024]> = std::sync::OnceLock::new();
                let table = NUMERIC_CACHE.get_or_init(|| {
                    let mut arr = [0u8; 1024];
                    for (i, slot) in arr.iter_mut().enumerate() {
                        *slot = match is_melee_champion_uncached(&i.to_string()) {
                            Some(true) => 2,
                            Some(false) => 1,
                            None => 0,
                        };
                    }
                    arr
                });
                return match table[id] {
                    2 => Some(true),
                    1 => Some(false),
                    _ => None,
                };
            }
        }
    }
    is_melee_champion_uncached(trimmed)
}

fn is_melee_champion_uncached(trimmed: &str) -> Option<bool> {
    let norm_owned: String;
    let norm: &str = if trimmed.bytes().all(|b| b.is_ascii_digit()) {
        trimmed
    } else {
        norm_owned = trimmed
            .to_lowercase()
            .chars()
            .filter(|c| !c.is_whitespace() && !matches!(c, '\'' | '.' | '-' | '_' | '·'))
            .collect();
        norm_owned
            .strip_prefix("gamecharacterdisplayname")
            .unwrap_or(&norm_owned)
    };

    match norm {
        // --- MELEE CHAMPIONS ---
        "2" | "奥拉夫" | "狂战士" | "olaf"
        | "3" | "加里奥" | "正义巨像" | "galio"
        | "5" | "赵信" | "德邦总管" | "xinzhao"
        | "11" | "易" | "无极剑圣" | "剑圣" | "masteryi"
        | "12" | "阿利斯塔" | "牛头酋长" | "牛头" | "alistar"
        | "14" | "赛恩" | "塞恩" | "亡灵战神" | "sion"
        | "19" | "沃里克" | "祖安怒兽" | "warwick"
        | "20" | "努努和威朗普" | "努努" | "雪原双子" | "nunu" | "nunuwillump" | "nunu&willump"
        | "23" | "泰达米尔" | "蛮族之王" | "蛮王" | "tryndamere"
        | "24" | "贾克斯" | "武器大师" | "jax"
        | "27" | "辛吉德" | "炼金术士" | "炼金" | "singed"
        | "28" | "伊芙琳" | "痛苦之拥" | "evelynn"
        | "31" | "科加斯" | "虚空恐惧" | "大虫子" | "chogath"
        | "32" | "阿木木" | "殇之木乃伊" | "amumu"
        | "33" | "拉莫斯" | "披甲龙龟" | "龙龟" | "rammus"
        | "35" | "萨科" | "恶魔小丑" | "小丑" | "shaco"
        | "36" | "蒙多医生" | "蒙多" | "祖安狂人" | "drmundo" | "mundo"
        | "38" | "卡萨丁" | "虚空行者" | "kassadin"
        | "39" | "艾瑞莉娅" | "刀锋舞者" | "刀妹" | "irelia"
        | "41" | "普朗克" | "海洋之灾" | "船长" | "gangplank"
        | "44" | "塔里克" | "瓦洛兰之盾" | "宝石" | "taric"
        | "48" | "特朗德尔" | "巨魔之王" | "巨魔" | "trundle"
        | "53" | "布里茨" | "蒸汽机器人" | "机器人" | "blitzcrank"
        | "54" | "墨菲特" | "熔岩巨兽" | "石头人" | "malphite"
        | "55" | "卡特琳娜" | "不祥之刃" | "卡特" | "katarina"
        | "56" | "魔腾" | "永恒梦魇" | "梦魇" | "nocturne"
        | "57" | "茂凯" | "扭曲树精" | "大树" | "maokai"
        | "58" | "雷克顿" | "荒漠屠夫" | "鳄鱼" | "renekton"
        | "59" | "嘉文四世" | "德玛西亚皇子" | "皇子" | "jarvaniv"
        | "62" | "孙悟空" | "齐天大圣" | "猴子" | "wukong" | "monkeyking"
        | "64" | "李青" | "盲僧" | "leesin"
        | "68" | "兰博" | "机械公敌" | "rumble"
        | "72" | "斯卡纳" | "上古领主" | "蝎子" | "skarner"
        | "75" | "内瑟斯" | "沙漠死神" | "狗头" | "nasus"
        | "77" | "乌迪尔" | "兽灵行者" | "udyr"
        | "78" | "波比" | "圣锤之毅" | "poppy"
        | "79" | "古拉加斯" | "酒桶" | "gragas"
        | "80" | "潘森" | "不屈之枪" | "pantheon"
        | "82" | "莫德凯撒" | "铁铠冥魂" | "铁男" | "mordekaiser"
        | "83" | "约里克" | "牧魂人" | "掘墓" | "yorick"
        | "84" | "阿卡丽" | "离群之刺" | "akali"
        | "86" | "盖伦" | "德玛西亚之力" | "garen"
        | "89" | "蕾欧娜" | "曙光女神" | "日女" | "leona"
        | "91" | "泰隆" | "刀锋之影" | "男刀" | "talon"
        | "92" | "锐雯" | "放逐之刃" | "riven"
        | "98" | "慎" | "暮光之眼" | "shen"
        | "102" | "希瓦娜" | "龙血武姬" | "龙女" | "shyvana"
        | "105" | "菲兹" | "潮汐海灵" | "小鱼人" | "fizz"
        | "106" | "沃利贝尔" | "不灭狂雷" | "狗熊" | "volibear"
        | "107" | "雷恩加尔" | "傲之追猎者" | "狮子狗" | "rengar"
        | "111" | "诺提勒斯" | "深海泰坦" | "泰坦" | "nautilus"
        | "113" | "瑟庄妮" | "北地之怒" | "猪妹" | "sejuani"
        | "114" | "菲奥娜" | "无双剑姬" | "剑姬" | "fiora"
        | "120" | "赫卡里姆" | "战争之影" | "人马" | "hecarim"
        | "121" | "卡兹克" | "虚空掠夺者" | "螳螂" | "khazix"
        | "122" | "德莱厄斯" | "诺克萨斯之手" | "诺手" | "darius"
        | "131" | "黛安娜" | "皎月女神" | "皎月" | "diana"
        | "141" | "凯隐" | "影流之镰" | "kayn"
        | "154" | "扎克" | "生化魔人" | "zac"
        | "157" | "亚索" | "疾风剑豪" | "yasuo"
        | "164" | "卡蜜尔" | "青钢影" | "camille"
        | "200" | "卑尔维斯" | "虚空女皇" | "belveth"
        | "201" | "布隆" | "弗雷尔卓德之心" | "braum"
        | "223" | "塔姆" | "河流之王" | "tahmkench" | "tahm"
        | "233" | "贝蕾亚" | "狂厄蔷薇" | "briar"
        | "234" | "佛耶戈" | "破败之王" | "viego"
        | "238" | "劫" | "影流之主" | "zed"
        | "240" | "克烈" | "暴怒骑士" | "kled"
        | "245" | "艾克" | "时间刺客" | "ekko"
        | "246" | "奇亚娜" | "元素女皇" | "qiyana"
        | "254" | "蔚" | "皮城执法官" | "vi"
        | "266" | "亚托克斯" | "暗裔剑魔" | "剑魔" | "aatrox"
        | "420" | "俄洛伊" | "海兽祭司" | "illaoi"
        | "421" | "雷克塞" | "虚空遁地兽" | "挖掘机" | "reksai"
        | "497" | "洛" | "幻翎" | "rakan"
        | "516" | "奥恩" | "山隐之焰" | "ornn"
        | "517" | "塞拉斯" | "解脱者" | "sylas"
        | "526" | "芮尔" | "镕铁少女" | "rell"
        | "555" | "派克" | "血港鬼影" | "pyke"
        | "777" | "永恩" | "封魔剑魂" | "yone"
        | "799" | "安蓓萨" | "铁血狼母" | "ambessa"
        | "875" | "瑟提" | "腕豪" | "sett"
        | "876" | "莉莉娅" | "含羞蓓蕾" | "lillia"
        | "887" | "格温" | "灵罗娃娃" | "gwen"
        | "895" | "尼菈" | "不羁之悦" | "nilah"
        | "897" | "奎桑提" | "纳祖芒荣耀" | "ksante"
        | "904" | "亚恒" | "不落魔锋" | "zaahen"
        | "950" | "纳亚菲利" | "百裂冥犬" | "naafiri" => Some(true),

        // --- RANGED CHAMPIONS ---
        "1" | "安妮" | "黑暗之女" | "annie"
        | "4" | "崔斯特" | "卡牌大师" | "卡牌" | "twistedfate"
        | "6" | "厄加特" | "无畏战车" | "urgot"
        | "7" | "乐芙兰" | "诡术妖姬" | "妖姬" | "leblanc"
        | "8" | "弗拉基米尔" | "猩红收割者" | "吸血鬼" | "vladimir"
        | "9" | "费德提克" | "远古恐惧" | "稻草人" | "fiddlesticks"
        | "10" | "凯尔" | "正义天使" | "天使" | "kayle"
        | "13" | "瑞兹" | "符文法师" | "ryze"
        | "15" | "希维尔" | "战争女神" | "轮子妈" | "sivir"
        | "16" | "索拉卡" | "众星之子" | "奶妈" | "soraka"
        | "17" | "提莫" | "迅捷斥候" | "teemo"
        | "18" | "崔丝塔娜" | "麦林炮手" | "小炮" | "tristana"
        | "21" | "厄运小姐" | "赏金猎人" | "女枪" | "missfortune"
        | "22" | "艾希" | "寒冰射手" | "寒冰" | "ashe"
        | "25" | "莫甘娜" | "堕落天使" | "morgana"
        | "26" | "基兰" | "时光守护者" | "时光" | "zilean"
        | "29" | "图奇" | "瘟疫之源" | "老鼠" | "twitch"
        | "30" | "卡尔萨斯" | "死亡颂唱者" | "死歌" | "karthus"
        | "34" | "艾尼维亚" | "冰晶凤凰" | "冰鸟" | "anivia"
        | "37" | "娑娜" | "琴瑟仙女" | "琴女" | "sona"
        | "40" | "迦娜" | "风暴之怒" | "风女" | "janna"
        | "42" | "库奇" | "英勇投弹手" | "飞机" | "corki"
        | "43" | "卡尔玛" | "天启者" | "karma"
        | "45" | "维迦" | "邪恶小法师" | "小法" | "veigar"
        | "50" | "斯维因" | "诺克萨斯统领" | "乌鸦" | "swain"
        | "51" | "凯特琳" | "皮城女警" | "女警" | "caitlyn"
        | "60" | "伊莉丝" | "蜘蛛女皇" | "蜘蛛" | "elise"
        | "61" | "奥莉安娜" | "发条魔灵" | "发条" | "orianna"
        | "63" | "布兰德" | "复仇焰魂" | "火男" | "brand"
        | "67" | "薇恩" | "暗夜猎手" | "vayne"
        | "69" | "卡西奥佩娅" | "魔蛇之拥" | "蛇女" | "cassiopeia"
        | "74" | "黑默丁格" | "大发明家" | "大头" | "heimerdinger"
        | "76" | "奈德丽" | "狂野女猎手" | "豹女" | "nidalee"
        | "81" | "伊泽瑞尔" | "探险家" | "ezreal"
        | "85" | "凯南" | "狂暴之心" | "kennen"
        | "90" | "玛尔扎哈" | "虚空先知" | "蚂蚱" | "malzahar"
        | "96" | "克格莫" | "深渊巨口" | "大嘴" | "kogmaw"
        | "99" | "拉克丝" | "光辉女郎" | "光辉" | "lux"
        | "101" | "泽拉斯" | "远古巫灵" | "xerath"
        | "103" | "阿狸" | "九尾妖狐" | "狐狸" | "ahri"
        | "104" | "格雷福斯" | "法外狂徒" | "男枪" | "graves"
        | "110" | "韦鲁斯" | "惩戒之箭" | "varus"
        | "112" | "维克托" | "奥术先驱" | "viktor"
        | "115" | "吉格斯" | "爆破鬼才" | "炸弹人" | "ziggs"
        | "117" | "璐璐" | "仙灵女巫" | "lulu"
        | "119" | "德莱文" | "荣耀行刑官" | "draven"
        | "126" | "杰斯" | "未来守护者" | "jayce"
        | "127" | "丽桑卓" | "冰霜女巫" | "冰女" | "lissandra"
        | "133" | "奎因" | "德玛西亚之翼" | "quinn"
        | "134" | "辛德拉" | "暗黑元首" | "syndra"
        | "136" | "奥瑞利安索尔" | "铸星龙王" | "龙王" | "aurelionsol"
        | "142" | "佐伊" | "暮光星灵" | "zoe"
        | "143" | "婕拉" | "荆棘之兴" | "zyra"
        | "145" | "卡莎" | "虚空之女" | "kaisa"
        | "147" | "萨勒芬妮" | "星籁歌姬" | "seraphine"
        | "150" | "纳尔" | "迷失之牙" | "gnar"
        | "161" | "维克兹" | "虚空之眼" | "大眼" | "velkoz"
        | "163" | "塔莉垭" | "岩雀" | "taliyah"
        | "166" | "阿克尚" | "影哨" | "akshan"
        | "202" | "烬" | "戏命师" | "jhin"
        | "203" | "千珏" | "永猎双子" | "kindred"
        | "221" | "泽丽" | "祖安花火" | "zeri"
        | "222" | "金克丝" | "暴走萝莉" | "jinx"
        | "235" | "赛娜" | "涤魂圣枪" | "senna"
        | "236" | "卢锡安" | "圣枪游侠" | "lucian"
        | "267" | "娜美" | "唤潮鲛姬" | "nami"
        | "268" | "阿兹尔" | "沙漠皇帝" | "沙皇" | "azir"
        | "350" | "悠米" | "魔法猫咪" | "猫咪" | "yuumi"
        | "360" | "莎弥拉" | "沙漠玫瑰" | "samira"
        | "412" | "锤石" | "魂锁典狱长" | "thresh"
        | "427" | "艾翁" | "翠神" | "ivern"
        | "429" | "卡莉丝塔" | "复仇之矛" | "滑板鞋" | "kalista"
        | "432" | "巴德" | "星界游神" | "bard"
        | "498" | "霞" | "逆羽" | "xayah"
        | "518" | "妮蔻" | "万花通灵" | "neeko"
        | "523" | "厄斐琉斯" | "残月之肃" | "aphelios"
        | "711" | "薇古丝" | "愁云使者" | "vex"
        | "800" | "梅尔" | "流光镜影" | "mel"
        | "804" | "芸阿娜" | "不破之誓" | "yunara"
        | "805" | "洛克" | "灰烬驱魔人" | "locke"
        | "888" | "烈娜塔戈拉斯克" | "烈娜塔" | "炼金男爵" | "renata" | "renataglasc"
        | "893" | "阿萝拉" | "双界灵兔" | "aurora"
        | "901" | "斯莫德" | "炽炎雏龙" | "小火龙" | "smolder"
        | "902" | "米利欧" | "明烛" | "milio"
        | "910" | "彗" | "异画师" | "hwei" => Some(false),

        _ => None,
    }
}

fn is_healer_champion(name: &str) -> bool {
    let lower = name.trim().to_lowercase();
    matches!(
        lower.as_str(),
        "aatrox"
            | "剑魔"
            | "暗裔剑魔"
            | "soraka"
            | "索拉卡"
            | "众星之子"
            | "drmundo"
            | "mundo"
            | "蒙多"
            | "祖安狂人"
            | "briar"
            | "贝蕾亚"
            | "狂厄蔷薇"
            | "swain"
            | "斯维因"
            | "诺克萨斯统领"
            | "vladimir"
            | "弗拉基米尔"
            | "猩红收割者"
            | "warwick"
            | "沃里克"
            | "祖安怒兽"
            | "sylas"
            | "塞拉斯"
            | "解脱者"
            | "yuumi"
            | "悠米"
            | "魔法猫咪"
    )
}

fn is_sustain_core_item(item_id: &str) -> bool {
    matches!(
        item_id,
        "3072" // 饮血剑
            | "3153" // 破败王者之刃
            | "3074" // 贪欲九头蛇
            | "6610" // 裂天
            | "4633" // 峡谷制造者
            | "3065" // 振奋盔甲
            | "6333" // 死亡之舞
    )
}

fn is_shield_champion(name: &str) -> bool {
    let lower = name.trim().to_lowercase();
    matches!(
        lower.as_str(),
        "lulu"
            | "璐璐"
            | "仙灵女巫"
            | "karma"
            | "卡尔玛"
            | "天启者"
            | "sett"
            | "瑟提"
            | "腕豪"
            | "tahmkench"
            | "tahm"
            | "塔姆"
            | "河流之王"
            | "shen"
            | "慎"
            | "暮光之眼"
            | "janna"
            | "迦娜"
            | "风暴之怒"
            | "seraphine"
            | "萨勒芬妮"
            | "星籁歌姬"
            | "mordekaiser"
            | "莫德凯撒"
            | "铁铠冥魂"
            | "ivern"
            | "艾翁"
            | "翠神"
            | "nautilus"
            | "诺提勒斯"
            | "深海泰坦"
    )
}

fn is_shield_core_item(item_id: &str) -> bool {
    matches!(
        item_id,
        "3053" // 斯特拉克的挑战护手
            | "3190" // 钢铁烈阳之匣
            | "3107" // 救赎
            | "3119" // 凛冬之临
    )
}

fn is_hard_cc_champion(name: &str) -> bool {
    let lower = name.trim().to_lowercase();
    matches!(
        lower.as_str(),
        "leona"
            | "蕾欧娜"
            | "曙光女神"
            | "nautilus"
            | "诺提勒斯"
            | "深海泰坦"
            | "amumu"
            | "阿木木"
            | "殇之木乃伊"
            | "malzahar"
            | "玛尔扎哈"
            | "虚空先知"
            | "lissandra"
            | "丽桑卓"
            | "冰霜女巫"
            | "morgana"
            | "莫甘娜"
            | "堕落天使"
            | "veigar"
            | "维迦"
            | "邪恶小法师"
            | "sejuani"
            | "瑟庄妮"
            | "北地之怒"
            | "ashe"
            | "艾希"
            | "寒冰射手"
            | "rammus"
            | "拉莫斯"
            | "披甲龙龟"
            | "maokai"
            | "茂凯"
            | "扭曲树精"
            | "blitzcrank"
            | "布里茨"
            | "蒸汽机器人"
            | "thresh"
            | "锤石"
            | "魂锁典狱长"
    )
}

fn is_grievous_item(item_id: &str) -> bool {
    matches!(
        item_id,
        "3123" // 死刑宣告
            | "3916" // 湮灭宝珠
            | "3076" // 棘刺背心
            | "3033" // 凡性的提醒
            | "3165" // 莫雷洛秘典
            | "3075" // 荆棘之甲
            | "6609" // 炼金朋克链锯剑
    )
}

fn filter_existing_items(ids: &[&str], db: &StatsDb) -> Vec<String> {
    ids.iter()
        .filter(|id| db.item_metadata.contains_key(**id))
        .map(|id| (*id).to_string())
        .collect()
}

pub fn process_card_offer(
    prev: &MatchState,
    offered_ids: Vec<String>,
    now_ms: u64,
) -> MatchState {
    process_card_offer_with_flag(prev, offered_ids, now_ms, false)
}

pub fn process_card_offer_with_flag(
    prev: &MatchState,
    offered_ids: Vec<String>,
    now_ms: u64,
    explicit_reroll: bool,
) -> MatchState {
    let elapsed_ms = prev
        .last_offer_ms
        .map(|last| now_ms.saturating_sub(last))
        .unwrap_or(u64::MAX);
    let within_reroll_window = elapsed_ms <= REROLL_GUARD_WINDOW_MS;

    let modal_was_dismissed = prev.last_offer_ms.is_some() && prev.offered_augments.is_empty();
    let unresolved_active_offer =
        prev.last_offer_ms.is_some() && !prev.offered_augments.is_empty();
    let quick_provisional_rollback =
        prev.provisional_auto_lock_id.is_some() && within_reroll_window;
    let stage_not_yet_picked = prev.last_offer_ms.is_some()
        && !modal_was_dismissed
        && (prev.owned_augments.len() < prev.stage as usize);
    let dismissed_recent_reroll_flicker = modal_was_dismissed
        && prev.owned_augments.len() < prev.stage as usize
        && elapsed_ms < 3_500;

    let is_reroll = explicit_reroll
        || unresolved_active_offer
        || quick_provisional_rollback
        || stage_not_yet_picked
        || dismissed_recent_reroll_flicker;

    let mut next = prev.clone();
    if is_reroll {
        if let Some(ref prov_id) = prev.provisional_auto_lock_id {
            next.owned_augments.retain(|x| x != prov_id);
        }
    }

    let next_stage = if is_reroll || prev.last_offer_ms.is_none() {
        prev.stage.clamp(1, MAX_AUGMENT_STAGE)
    } else {
        (prev.stage.saturating_add(1))
            .max((next.owned_augments.len() as u8).saturating_add(1))
            .clamp(1, MAX_AUGMENT_STAGE)
    };

    next.stage = next_stage;
    next.last_offered_augments = offered_ids.clone();
    next.offered_augments = offered_ids;
    if !is_reroll || !prev.stage_manually_locked {
        next.stage_manually_locked = false;
    }
    next.last_offer_ms = Some(now_ms);
    next.reroll_count_in_stage = if is_reroll {
        prev.reroll_count_in_stage + 1
    } else {
        0
    };
    next.provisional_auto_lock_id = None;
    next
}

pub fn lock_augment(prev: &MatchState, augment_id: &str) -> MatchState {
    let mut next = prev.clone();
    if let Some(old_prov) = next.provisional_auto_lock_id.take() {
        if old_prov != augment_id {
            next.owned_augments.retain(|x| x != &old_prov);
        }
    } else if prev.stage_manually_locked
        && !prev.offered_augments.is_empty()
        && next.owned_augments.len() >= prev.stage.max(1) as usize
    {
        if let Some(last) = next.owned_augments.last() {
            if last != augment_id {
                next.owned_augments.pop();
            }
        }
    }
    if next.owned_augments.len() < 6 && !next.owned_augments.iter().any(|x| x == augment_id) {
        next.owned_augments.push(augment_id.to_string());
    }
    next.offered_augments.clear();
    next.provisional_auto_lock_id = None;
    next.stage_manually_locked = true;
    next
}

pub fn auto_lock_augment(prev: &MatchState, augment_id: &str) -> MatchState {
    let mut next = prev.clone();
    if prev.stage_manually_locked {
        next.offered_augments.clear();
        return next;
    }
    if !prev.last_offered_augments.is_empty()
        && !prev.last_offered_augments.iter().any(|x| x == augment_id)
    {
        next.offered_augments.clear();
        return next;
    }
    if prev.provisional_auto_lock_id.is_none() && prev.owned_augments.len() >= prev.stage as usize {
        next.offered_augments.clear();
        return next;
    }
    if let Some(ref old_prov) = prev.provisional_auto_lock_id {
        if old_prov != augment_id {
            next.owned_augments.retain(|x| x != old_prov);
        }
    }
    let already_owned = next.owned_augments.iter().any(|x| x == augment_id);
    if !already_owned && next.owned_augments.len() < 6 {
        next.owned_augments.push(augment_id.to_string());
    }
    next.offered_augments.clear();
    next.provisional_auto_lock_id = if already_owned {
        None
    } else {
        Some(augment_id.to_string())
    };
    next
}

pub fn infer_damage_profile(core_item_ids: &[String], db: &StatsDb) -> DamageProfile {
    let mut ap = 0i32;
    let mut ad = 0i32;
    let mut tank = 0i32;
    for id in core_item_ids {
        if let Some(meta) = db.item_metadata.get(id) {
            if meta
                .types
                .iter()
                .any(|t| t == "SpellDamage" || t == "MagicPenetration")
            {
                ap += 2;
            }
            if meta
                .types
                .iter()
                .any(|t| t == "Damage" || t == "AttackSpeed" || t == "CriticalStrike")
            {
                ad += 2;
            }
            if meta
                .types
                .iter()
                .any(|t| t == "Health" || t == "Armor" || t == "SpellBlock")
            {
                tank += 1;
            }
        }
    }
    if ap > ad && ap >= tank {
        DamageProfile::Ap
    } else if ad >= ap && ad >= tank {
        DamageProfile::Ad
    } else {
        DamageProfile::Tank
    }
}

pub fn hero_default_damage_profile(hero_id: &str, db: &StatsDb) -> DamageProfile {
    let hero_default_items: Vec<String> = db
        .core_builds
        .get(hero_id)
        .and_then(|list| list.iter().find(|b| b.ordered).or_else(|| list.first()))
        .map(|b| b.items.iter().take(3).cloned().collect())
        .unwrap_or_default();
    infer_damage_profile(&hero_default_items, db)
}

fn is_pure_ap_item(item_id: &str) -> bool {
    matches!(item_id, "3089" | "4645" | "3135" | "3157")
}

fn is_pure_ad_crit_item(item_id: &str) -> bool {
    matches!(item_id, "3031" | "3036" | "6676")
}

fn is_pure_tank_item(item_id: &str) -> bool {
    matches!(
        item_id,
        "3084" | "2502" | "3083" | "3065" | "3068" | "6664" | "6665" | "3742" | "8020"
    )
}

fn is_pure_enchanter_item(item_id: &str) -> bool {
    matches!(item_id, "6617" | "3107" | "6621" | "3504" | "6616")
}

fn is_adc_crit_or_lethality_item(item_id: &str) -> bool {
    matches!(
        item_id,
        "3087" // 斯塔缇克电刃 Statikk Shiv
            | "3031" // 无尽之刃 IE
            | "3094" // 疾射火炮 RFC
            | "3046" // 幻影之舞 PD
            | "6676" // 收集者 Collector
            | "3085" // 卢安娜的飓风 Runaan's
            | "3036" // 多米尼克领主的致意 LDR
            | "3033" // 凡性的提醒 Mortal Reminder
            | "3095" // 岚切 Stormrazor
            | "3124" // 鬼索的狂暴之刃 Guinsoo's
            | "6672" // 海妖杀手 Kraken
            | "6673" // 不朽盾弓 Shieldbow
            | "6675" // 纳沃利迅刃 Navori
            | "3142" // 幽梦之灵 Youmuu's
            | "6697" // 傲慢 Hubris
            | "6695" // 巨蛇之牙 Serpent's Fang
            | "6696" // 公理圆弧 Axiom Arc
            | "3814" // 夜之锋刃 Edge of Night
            | "3179" // 黯影阔剑 Umbral Glaive
            | "6701" // 感电三轮刃/机会 Opportunity
            | "6698" // 亵渎九头蛇 Profane Hydra
            | "6699" // 感电三轮刃 Voltaic Cyclosword
    )
}

fn is_flex_item_role_pure(
    item_id: &str,
    hero_profile: DamageProfile,
    hero_id: &str,
    owns_tank_enabling_aug: bool,
    db: &StatsDb,
) -> bool {
    match hero_profile {
        DamageProfile::Tank => {
            if is_adc_crit_or_lethality_item(item_id) {
                return false;
            }
            if let Some(meta) = db.item_metadata.get(item_id) {
                let is_pure_adc_crit = meta
                    .types
                    .iter()
                    .any(|t| t == "CriticalStrike" || t == "ArmorPenetration")
                    && !meta
                        .types
                        .iter()
                        .any(|t| t == "Health" || t == "Armor" || t == "SpellBlock");
                if is_pure_adc_crit {
                    return false;
                }
            }
            true
        }
        DamageProfile::Ad | DamageProfile::Ap => {
            if is_pure_tank_item(item_id) && !owns_tank_enabling_aug {
                return false;
            }
            is_item_compatible_with_profile(item_id, hero_profile, hero_id, db)
        }
    }
}

fn is_item_compatible_with_profile(
    item_id: &str,
    hero_profile: DamageProfile,
    hero_id: &str,
    db: &StatsDb,
) -> bool {
    match hero_profile {
        DamageProfile::Ad if is_pure_ap_item(item_id) => return false,
        DamageProfile::Ap if is_pure_ad_crit_item(item_id) => return false,
        _ => {}
    }
    if let Some(imap) = db.hero_items.get(hero_id) {
        if imap.get(item_id).map(|s| s.games >= 300).unwrap_or(false) {
            return true;
        }
    }
    let Some(meta) = db.item_metadata.get(item_id) else {
        return true;
    };
    let has_ap = meta
        .types
        .iter()
        .any(|t| t == "SpellDamage" || t == "MagicPenetration");
    let has_ad = meta
        .types
        .iter()
        .any(|t| t == "Damage" || t == "AttackSpeed" || t == "CriticalStrike");
    match hero_profile {
        DamageProfile::Ad => !(has_ap && !has_ad),
        DamageProfile::Ap => !(has_ad && !has_ap),
        DamageProfile::Tank => true,
    }
}

struct AugmentMechanicSynergy<'a> {
    boosts: Vec<String>,
    label: Option<(&'a str, &'static str)>,
    zhonya_flex_override: bool,
}

#[allow(clippy::too_many_arguments)]
fn derive_augment_mechanic_synergies<'a>(
    owned_augments: &[String],
    hero_id: &str,
    hero_base_profile: DamageProfile,
    hero_is_melee: Option<bool>,
    hero_default_items: &[String],
    owns_back_to_basics: bool,
    has_locked_track: bool,
    blocked_item_set: &HashSet<String>,
    db: &'a StatsDb,
) -> AugmentMechanicSynergy<'a> {
    let mut mechanic_candidates: Vec<&'static str> = Vec::new();
    let mut label: Option<(&'a str, &'static str)> = None;
    let mut zhonya_flex_override = false;

    if owned_augments.is_empty() {
        return AugmentMechanicSynergy {
            boosts: Vec::new(),
            label: None,
            zhonya_flex_override: false,
        };
    }

    let is_ad_marksman = hero_base_profile == DamageProfile::Ad
        && (hero_is_melee == Some(false)
            || hero_default_items.iter().any(|id| {
                matches!(
                    id.as_str(),
                    "3031" | "3032" | "3094" | "3085" | "3124" | "3046"
                )
            }));
    let is_ad_assassin = hero_base_profile == DamageProfile::Ad
        && !is_ad_marksman
        && hero_default_items.iter().any(|id| {
            matches!(
                id.as_str(),
                "6692" | "6676" | "6694" | "3142" | "126697" | "6696" | "3179" | "3814"
            )
        });
    let is_enchanter = hero_base_profile == DamageProfile::Ap
        && hero_default_items.iter().any(|id| {
            matches!(
                id.as_str(),
                "6617" | "3504" | "3107" | "6620" | "3222" | "2065" | "3011" | "6616"
            )
        });

    let contains_any = |text: &str, patterns: &[&str]| patterns.iter().any(|p| text.contains(p));

    for owned_aug in owned_augments {
        let aug_meta = db.augments.get(owned_aug);
        let aug_name = aug_meta
            .map(|m| m.name.as_str())
            .unwrap_or("海克斯");
        let aug_desc = aug_meta.map(|m| m.desc.as_str()).unwrap_or("");
        let mut matched_explicit = false;

        // 1) Upgrade: Zhonya (1318) -> strongly boost 3157 for AP, flex for others
        if owned_aug == "1318"
            || aug_name.contains("中娅")
            || aug_desc.contains("中娅")
            || aug_desc.contains("金身")
        {
            matched_explicit = true;
            if hero_base_profile == DamageProfile::Ap {
                mechanic_candidates.push("3157");
            } else {
                zhonya_flex_override = true;
            }
            if label.is_none() {
                label = Some((aug_name, "中娅金身联动"));
            }
        }

        // 2) Back to Basics (1004 / sealing ultimate) -> promote non-ult core items
        if owned_aug == "1004"
            || aug_name.contains("回归基本功")
            || aug_desc.contains("不能使用你的终极技能")
        {
            matched_explicit = true;
            match hero_base_profile {
                DamageProfile::Ap => {
                    mechanic_candidates.extend_from_slice(&["6655", "2503", "4645", "3100"]);
                }
                DamageProfile::Ad => {
                    mechanic_candidates.extend_from_slice(&["6692", "3078", "3161"]);
                }
                DamageProfile::Tank => {
                    mechanic_candidates.extend_from_slice(&["3068", "6662", "3110"]);
                }
            }
            if label.is_none() {
                label = Some((aug_name, "小技能特化（已剔除大招装）"));
            }
        }

        // 3) Eureka (1030, AP-to-Haste conversion) -> high-AP raw stat cores
        if (owned_aug == "1030" || aug_name.contains("尤里卡"))
            && hero_base_profile == DamageProfile::Ap
        {
            matched_explicit = true;
            mechanic_candidates.extend_from_slice(&["2503", "3089", "6655", "4645"]);
            if label.is_none() {
                label = Some((aug_name, "高法强转急速"));
            }
        }

        // 4) Twin Flame (1415) / Infernal Conduit (1045) / Pressure Cooker (2102)
        if owned_aug == "1415"
            || aug_name.contains("双生火焰")
            || owned_aug == "1045"
            || aug_name.contains("炼狱导管")
        {
            matched_explicit = true;
            match hero_base_profile {
                DamageProfile::Ap => {
                    mechanic_candidates.extend_from_slice(&["2503", "6653", "3116"]);
                    if label.is_none() {
                        label = Some((aug_name, "双生灼烧联动"));
                    }
                }
                DamageProfile::Ad => {
                    mechanic_candidates.extend_from_slice(&["3071", "6694", "6333"]);
                    if label.is_none() {
                        label = Some((aug_name, "破甲持续联动"));
                    }
                }
                DamageProfile::Tank => {
                    mechanic_candidates.extend_from_slice(&["3068", "2502", "8020"]);
                    if label.is_none() {
                        label = Some((aug_name, "灼烧坦度联动"));
                    }
                }
            }
        } else if owned_aug == "2102" {
            matched_explicit = true;
            match hero_base_profile {
                DamageProfile::Tank => {
                    mechanic_candidates.extend_from_slice(&["6664", "3068", "2502", "3084"]);
                    if label.is_none() {
                        label = Some((aug_name, "贴脸灼烧"));
                    }
                }
                DamageProfile::Ap => {
                    mechanic_candidates.extend_from_slice(&["6653", "2503"]);
                    if label.is_none() {
                        label = Some((aug_name, "持续灼烧"));
                    }
                }
                DamageProfile::Ad => {
                    mechanic_candidates.extend_from_slice(&["3071", "6333"]);
                    if label.is_none() {
                        label = Some((aug_name, "贴脸持续输出"));
                    }
                }
            }
        }

        // 5) Upgrade: Sheen (1996) / Spellblade augments
        if owned_aug == "1996" || aug_name.contains("耀光") || aug_desc.contains("咒刃") {
            matched_explicit = true;
            match hero_base_profile {
                DamageProfile::Ap => mechanic_candidates.extend_from_slice(&["3100", "4645", "3089"]),
                DamageProfile::Ad => mechanic_candidates.extend_from_slice(&["3078", "3161", "6610"]),
                DamageProfile::Tank => mechanic_candidates.extend_from_slice(&["6662", "3068", "3075"]),
            }
            if label.is_none() {
                label = Some((aug_name, "咒刃强化联动"));
            }
        }

        // 6) Upgrade: Infinity Edge (1336) / Upgrade: Collector (1320)
        if (owned_aug == "1336" || aug_name.contains("无尽之刃"))
            && hero_base_profile == DamageProfile::Ad
        {
            matched_explicit = true;
            mechanic_candidates.extend_from_slice(&["3031", "6676", "3036"]);
            if label.is_none() {
                label = Some((aug_name, "无尽暴击强化"));
            }
        }
        if (owned_aug == "1320" || aug_name.contains("收集者"))
            && hero_base_profile == DamageProfile::Ad
        {
            matched_explicit = true;
            mechanic_candidates.extend_from_slice(&["6676", "3031", "3036"]);
            if label.is_none() {
                label = Some((aug_name, "收集者处决联动"));
            }
        }

        // 7) Spell Crit (3123 / 1048 珠光护手)
        if owned_aug == "3123" || owned_aug == "1048" || aug_desc.contains("技能可以暴击") {
            matched_explicit = true;
            match hero_base_profile {
                DamageProfile::Ap => {
                    mechanic_candidates.extend_from_slice(&["4645", "3089", "3135"]);
                    if label.is_none() {
                        label = Some((aug_name, "法爆斩杀联动"));
                    }
                }
                DamageProfile::Ad => {
                    mechanic_candidates.extend_from_slice(&["3031", "3161", "6676"]);
                    if label.is_none() {
                        label = Some((aug_name, "技能暴击联动"));
                    }
                }
                DamageProfile::Tank => {
                    mechanic_candidates.extend_from_slice(&["3068", "3075", "6665"]);
                    if label.is_none() {
                        label = Some((aug_name, "暴击反打联动"));
                    }
                }
            }
        }

        // 8) Ultimate Unstoppable (1112) / Ultimate Revolution (1349) / Ult-haste
        if !owns_back_to_basics
            && (matches!(owned_aug.as_str(), "1112" | "1349" | "1088" | "1058")
                || aug_name.contains("终极不可阻挡")
                || aug_name.contains("终极唤醒"))
        {
            matched_explicit = true;
            match hero_base_profile {
                DamageProfile::Ap => {
                    mechanic_candidates.extend_from_slice(&["3118", "4628", "3157"]);
                }
                DamageProfile::Ad => {
                    mechanic_candidates.extend_from_slice(&["6696", "3161", "6694"]);
                }
                DamageProfile::Tank => {
                    mechanic_candidates.extend_from_slice(&["3190", "3110", "3107"]);
                }
            }
            if label.is_none() {
                label = Some((aug_name, "大招刷新联动"));
            }
        }

        // 9) Near-Death Enlightenment (2107 濒死悟道) -> clutch sustain
        if owned_aug == "2107" || aug_name.contains("濒死悟道") {
            matched_explicit = true;
            match hero_base_profile {
                DamageProfile::Ap => {
                    mechanic_candidates.extend_from_slice(&["4633", "3157", "6653"]);
                }
                DamageProfile::Ad => {
                    mechanic_candidates.extend_from_slice(&["6610", "3053", "6333"]);
                }
                DamageProfile::Tank => {
                    mechanic_candidates.extend_from_slice(&["3065", "3083", "2501"]);
                }
            }
            if label.is_none() {
                label = Some((aug_name, "绝境反打续航"));
            }
        }

        // 10) Steel Your Heart (1152) / Tank Engine (1353) / HP-stacking augments
        if (matches!(owned_aug.as_str(), "1152" | "1353" | "1041" | "1063")
            || aug_name.contains("钢化你心")
            || aug_name.contains("坦克引擎"))
            && (hero_base_profile == DamageProfile::Tank || hero_is_melee == Some(true))
        {
            matched_explicit = true;
            mechanic_candidates.extend_from_slice(&["3084", "2501", "6665"]);
            if label.is_none() {
                label = Some((aug_name, "叠血巨坦联动"));
            }
        }

        // Comprehensive semantic mechanic rules across all 238 augments
        if !matched_explicit {
            // a) Burn / DoT / Fire / Poison
            if contains_any(
                aug_name,
                &["灼烧", "燃烧", "火焰", "炼狱", "腐蚀", "引燃"],
            ) || contains_any(
                aug_desc,
                &["灼烧", "燃烧", "火焰", "炼狱", "腐蚀", "引燃", "持续魔法", "周围敌人"],
            ) {
                match hero_base_profile {
                    DamageProfile::Ap => {
                        mechanic_candidates.extend_from_slice(&["2503", "6653", "3116"]);
                        if label.is_none() {
                            label = Some((aug_name, "灼烧持续联动"));
                        }
                    }
                    DamageProfile::Ad => {
                        mechanic_candidates.extend_from_slice(&["3071", "6694", "6333"]);
                        if label.is_none() {
                            label = Some((aug_name, "破甲持续联动"));
                        }
                    }
                    DamageProfile::Tank => {
                        mechanic_candidates.extend_from_slice(&["3068", "2502", "8020"]);
                        if label.is_none() {
                            label = Some((aug_name, "灼烧坦度联动"));
                        }
                    }
                }
            }
            // b) Crit / Spell-Crit / Execute
            else if contains_any(aug_name, &["暴击", "珠光", "无尽", "收集", "斩杀", "处决"])
                || contains_any(aug_desc, &["暴击", "珠光", "无尽", "收集", "斩杀", "处决"])
            {
                match hero_base_profile {
                    DamageProfile::Ap => {
                        mechanic_candidates.extend_from_slice(&["4645", "3089", "3135"]);
                        if label.is_none() {
                            label = Some((aug_name, "法爆斩杀联动"));
                        }
                    }
                    DamageProfile::Ad if is_ad_marksman => {
                        mechanic_candidates.extend_from_slice(&["3031", "6676", "3036"]);
                        if label.is_none() {
                            label = Some((aug_name, "暴击处决联动"));
                        }
                    }
                    DamageProfile::Ad => {
                        mechanic_candidates.extend_from_slice(&["6676", "126697", "6694"]);
                        if label.is_none() {
                            label = Some((aug_name, "穿甲处决联动"));
                        }
                    }
                    DamageProfile::Tank => {
                        mechanic_candidates.extend_from_slice(&["3068", "3075", "6665"]);
                        if label.is_none() {
                            label = Some((aug_name, "暴击反制联动"));
                        }
                    }
                }
            }
            // c) Ability Haste / Cooldown / Cast-Spam / Mana
            else if contains_any(
                aug_name,
                &["技能急速", "冷却", "面包与", "施放技能", "法力", "蓝量", "魔宗", "炽天使"],
            ) || contains_any(
                aug_desc,
                &["技能急速", "冷却", "面包与", "施放技能", "法力", "蓝量", "魔宗", "炽天使"],
            ) {
                let is_mana = contains_any(aug_name, &["法力", "蓝量", "魔宗", "炽天使"])
                    || contains_any(aug_desc, &["法力", "蓝量", "魔宗", "炽天使"]);
                if is_mana {
                    match hero_base_profile {
                        DamageProfile::Ap => {
                            mechanic_candidates.extend_from_slice(&["3003", "2503", "3089"]);
                        }
                        DamageProfile::Ad => {
                            mechanic_candidates.extend_from_slice(&["3004", "3078", "3161"]);
                        }
                        DamageProfile::Tank => {
                            mechanic_candidates.extend_from_slice(&["3110", "3065", "6662"]);
                        }
                    }
                    if label.is_none() {
                        label = Some((aug_name, "法力转化联动"));
                    }
                } else {
                    match hero_base_profile {
                        DamageProfile::Ap => {
                            mechanic_candidates.extend_from_slice(&["2503", "4629", "3100"]);
                        }
                        DamageProfile::Ad => {
                            mechanic_candidates.extend_from_slice(&["3161", "3071", "6692"]);
                        }
                        DamageProfile::Tank => {
                            mechanic_candidates.extend_from_slice(&["3110", "3065", "6662"]);
                        }
                    }
                    if label.is_none() {
                        label = Some((aug_name, "高频技能联动"));
                    }
                }
            }
            // d) Ultimate Empower
            else if !owns_back_to_basics
                && (contains_any(aug_name, &["终极", "大招"])
                    || contains_any(aug_desc, &["终极", "大招"]))
            {
                match hero_base_profile {
                    DamageProfile::Ap => {
                        mechanic_candidates.extend_from_slice(&["3118", "4628", "3157"]);
                    }
                    DamageProfile::Ad => {
                        mechanic_candidates.extend_from_slice(&["6696", "3161", "6694"]);
                    }
                    DamageProfile::Tank => {
                        mechanic_candidates.extend_from_slice(&["3190", "3110", "3107"]);
                    }
                }
                if label.is_none() {
                    label = Some((aug_name, "大招刷新联动"));
                }
            }
            // e) Attack Speed / On-Hit / Range / Multi-Hit
            else if contains_any(
                aug_name,
                &["攻击速度", "攻速", "攻击特效", "普攻", "射程", "瞄准镜", "闪电", "双刀", "台风"],
            ) || contains_any(
                aug_desc,
                &["攻击速度", "攻速", "攻击特效", "普攻", "射程", "瞄准镜", "闪电", "双刀", "台风"],
            ) {
                match hero_base_profile {
                    DamageProfile::Ad if is_ad_marksman => {
                        mechanic_candidates.extend_from_slice(&["3124", "3153", "3085", "3032", "3094"]);
                    }
                    DamageProfile::Ad => {
                        mechanic_candidates.extend_from_slice(&["3153", "3078", "3091"]);
                    }
                    DamageProfile::Ap => {
                        mechanic_candidates.extend_from_slice(&["3115", "3100", "4645"]);
                    }
                    DamageProfile::Tank => {
                        mechanic_candidates.extend_from_slice(&["3075", "6662", "3068"]);
                    }
                }
                if label.is_none() {
                    label = Some((aug_name, "攻速特效联动"));
                }
            }
            // f) Spellblade / Next-Attack-After-Spell
            else if contains_any(aug_name, &["耀光", "咒刃", "下次攻击", "强化普攻"])
                || contains_any(aug_desc, &["耀光", "咒刃", "下次攻击", "强化普攻"])
            {
                match hero_base_profile {
                    DamageProfile::Ap => {
                        mechanic_candidates.extend_from_slice(&["3100", "4645", "3089"]);
                    }
                    DamageProfile::Ad => {
                        mechanic_candidates.extend_from_slice(&["3078", "3161", "6610"]);
                    }
                    DamageProfile::Tank => {
                        mechanic_candidates.extend_from_slice(&["6662", "3068", "3075"]);
                    }
                }
                if label.is_none() {
                    label = Some((aug_name, "咒刃强化联动"));
                }
            }
            // g) Heal / Shield / Omnivamp / Drain / Sustain
            else if contains_any(
                aug_name,
                &["治疗", "护盾", "全能吸血", "生命偷取", "回复", "吸血", "复苏", "不死"],
            ) || contains_any(
                aug_desc,
                &["治疗", "护盾", "全能吸血", "生命偷取", "回复", "吸血", "复苏", "不死"],
            ) {
                if is_enchanter {
                    mechanic_candidates.extend_from_slice(&["6617", "3504", "3107"]);
                    if label.is_none() {
                        label = Some((aug_name, "治疗护盾联动"));
                    }
                } else {
                    match hero_base_profile {
                        DamageProfile::Ap => {
                            mechanic_candidates.extend_from_slice(&["4633", "6653", "3157"]);
                            if label.is_none() {
                                label = Some((aug_name, "法坦续航联动"));
                            }
                        }
                        DamageProfile::Ad if is_ad_marksman => {
                            mechanic_candidates.extend_from_slice(&["3072", "3153", "3031"]);
                            if label.is_none() {
                                label = Some((aug_name, "续航反打联动"));
                            }
                        }
                        DamageProfile::Ad => {
                            mechanic_candidates.extend_from_slice(&["6610", "6333", "3053"]);
                            if label.is_none() {
                                label = Some((aug_name, "续航反打联动"));
                            }
                        }
                        DamageProfile::Tank => {
                            mechanic_candidates.extend_from_slice(&["3065", "3083", "2501"]);
                            if label.is_none() {
                                label = Some((aug_name, "续航反打联动"));
                            }
                        }
                    }
                }
            }
            // h) Max HP / Size / Resist / Raid-Boss / CC / Immobilize
            else if contains_any(
                aug_name,
                &["生命值", "体型", "护甲", "抗性", "定身", "控制", "眩晕", "击飞", "嘲讽", "护盾强效"],
            ) || contains_any(
                aug_desc,
                &["生命值", "体型", "护甲", "抗性", "定身", "控制", "眩晕", "击飞", "嘲讽", "护盾强效"],
            ) {
                let is_cc = contains_any(aug_name, &["定身", "控制", "眩晕", "击飞", "嘲讽"])
                    || contains_any(aug_desc, &["定身", "控制", "眩晕", "击飞", "嘲讽"]);
                match hero_base_profile {
                    DamageProfile::Tank => {
                        if is_cc {
                            mechanic_candidates.extend_from_slice(&["3068", "3075", "8020"]);
                        } else {
                            mechanic_candidates.extend_from_slice(&["3084", "2501", "6665"]);
                        }
                        if label.is_none() {
                            label = Some((aug_name, "控制重装联动"));
                        }
                    }
                    DamageProfile::Ap => {
                        mechanic_candidates.extend_from_slice(&["4633", "3116", "3157"]);
                        if label.is_none() {
                            label = Some((aug_name, "控制重装联动"));
                        }
                    }
                    DamageProfile::Ad if is_ad_marksman || is_ad_assassin => {
                        mechanic_candidates.extend_from_slice(&["6676", "3036", "6333"]);
                        if label.is_none() {
                            label = Some((aug_name, "穿甲破坦联动"));
                        }
                    }
                    DamageProfile::Ad => {
                        mechanic_candidates.extend_from_slice(&["3053", "6333", "3071"]);
                        if label.is_none() {
                            label = Some((aug_name, "重装反打联动"));
                        }
                    }
                }
            }
            // i) Mobility / Dash / Move Speed / Snowball / Stealth
            else if contains_any(
                aug_name,
                &["移动速度", "移速", "冲刺", "突进", "闪现", "雪球", "隐身"],
            ) || contains_any(
                aug_desc,
                &["移动速度", "移速", "冲刺", "突进", "闪现", "雪球", "隐身"],
            ) {
                match hero_base_profile {
                    DamageProfile::Ap => {
                        mechanic_candidates.extend_from_slice(&["3100", "4629", "3152"]);
                    }
                    DamageProfile::Ad if is_ad_assassin => {
                        mechanic_candidates.extend_from_slice(&["3142", "126697", "6694"]);
                    }
                    DamageProfile::Ad if is_ad_marksman => {
                        mechanic_candidates.extend_from_slice(&["3046", "3094", "3031"]);
                    }
                    DamageProfile::Ad => {
                        mechanic_candidates.extend_from_slice(&["3078", "3071", "6333"]);
                    }
                    DamageProfile::Tank => {
                        mechanic_candidates.extend_from_slice(&["3742", "4401", "3068"]);
                    }
                }
                if label.is_none() {
                    label = Some((aug_name, "机动拉扯联动"));
                }
            }
            // j) Gold / Economy / Anvil / Stat-Scaling / Transmute / Fallback
            // Only apply generic fallback when no pivot track is already locked.
            else if !has_locked_track {
                match hero_base_profile {
                    DamageProfile::Ap => {
                        mechanic_candidates.extend_from_slice(&["4645", "3135", "3089"]);
                    }
                    DamageProfile::Ad if is_ad_marksman => {
                        mechanic_candidates.extend_from_slice(&["6676", "3031", "3036"]);
                    }
                    DamageProfile::Ad => {
                        mechanic_candidates.extend_from_slice(&["3161", "6692", "6694"]);
                    }
                    DamageProfile::Tank => {
                        mechanic_candidates.extend_from_slice(&["6665", "3084", "3075"]);
                    }
                }
                if label.is_none() {
                    label = Some((aug_name, "滚雪球发力联动"));
                }
            }
        }
    }

    let has_item_haste_burst = owned_augments
        .iter()
        .any(|id| matches!(id.as_str(), "1002" | "1156"));
    if has_item_haste_burst {
        match hero_base_profile {
            DamageProfile::Ap => mechanic_candidates.extend_from_slice(&["4645", "6655", "3157"]),
            DamageProfile::Ad => mechanic_candidates.extend_from_slice(&["6692", "6610"]),
            DamageProfile::Tank => mechanic_candidates.extend_from_slice(&["3084", "2502"]),
        }
    }

    let mut boosts: Vec<String> = Vec::new();
    for cid in mechanic_candidates {
        if cid == "3087" && hero_base_profile == DamageProfile::Tank {
            continue;
        }
        if !blocked_item_set.contains(cid)
            && db.item_metadata.contains_key(cid)
            && (hero_default_items.is_empty()
                || is_item_compatible_with_profile(cid, hero_base_profile, hero_id, db))
            && !boosts.iter().any(|x| x == cid)
        {
            boosts.push(cid.to_string());
        }
    }

    // Smart Slot-0 Ordering: keep pure late-game capstone Rabadon's ("3089") behind
    // active/functional synergy items, and prefer placing a synergy item that differs
    // from hero_default_items[0] at index 0 so '下一件购买' visibly updates.
    if boosts.len() > 1 {
        let default_first = hero_default_items.first().map(|s| s.as_str());
        if let Some(best_idx) = boosts
            .iter()
            .position(|id| id != "3089" && Some(id.as_str()) != default_first)
            .or_else(|| boosts.iter().position(|id| id != "3089"))
        {
            if best_idx > 0 {
                let promoted = boosts.remove(best_idx);
                boosts.insert(0, promoted);
            }
        }
    }

    AugmentMechanicSynergy {
        boosts,
        label,
        zhonya_flex_override,
    }
}

pub fn pool_expected_shrunk_delta(
    hero_id: &str,
    rarity: AugmentRarity,
    excluded_ids: &HashSet<String>,
    band: StatBand,
    db: &StatsDb,
) -> f64 {
    let hero_base_wr = match band {
        StatBand::Top => db
            .heroes_top
            .get(hero_id)
            .or_else(|| db.heroes_all.get(hero_id)),
        StatBand::All => db.heroes_all.get(hero_id),
    }
    .map(|h| h.win_rate)
    .unwrap_or(0.5);

    let amap = match band {
        StatBand::Top => db
            .hero_augments_top
            .get(hero_id)
            .or_else(|| db.hero_augments_all.get(hero_id)),
        StatBand::All => db.hero_augments_all.get(hero_id),
    };
    let Some(amap) = amap else {
        return 0.0;
    };

    let prior = match band {
        StatBand::Top => BAYESIAN_PRIOR_TOP,
        StatBand::All => BAYESIAN_PRIOR_ALL,
    };

    let mut sum = 0.0;
    let mut count = 0usize;
    for (aug_id, stat) in amap {
        if excluded_ids.contains(aug_id) || db.meta.excluded_augments.contains_key(aug_id) {
            continue;
        }
        let Some(meta) = db.augments.get(aug_id) else {
            continue;
        };
        if meta.rarity != rarity || stat.games == 0 {
            continue;
        }
        let raw_delta = stat.win_rate - hero_base_wr;
        let shrunk = (stat.games as f64 / (stat.games as f64 + prior)) * raw_delta;
        sum += shrunk;
        count += 1;
    }

    if count == 0 {
        0.0
    } else {
        sum / count as f64
    }
}

fn find_conflict_track<'a>(
    candidate_id: &str,
    owned_augments: &[String],
    locked_track: Option<&'a CompTrack>,
    tracks: &'a [CompTrack],
) -> Option<&'a CompTrack> {
    if let Some(lt) = locked_track {
        if lt.anti_trap_augment_ids.iter().any(|id| id == candidate_id) {
            return Some(lt);
        }
    }
    for track in tracks {
        let owns_pivot = track
            .pivot_augment_ids
            .iter()
            .any(|id| owned_augments.contains(id));
        if owns_pivot
            && track
                .anti_trap_augment_ids
                .iter()
                .any(|id| id == candidate_id)
        {
            return Some(track);
        }
        let owns_trap = track
            .anti_trap_augment_ids
            .iter()
            .any(|id| owned_augments.contains(id));
        if owns_trap && track.pivot_augment_ids.iter().any(|id| id == candidate_id) {
            return Some(track);
        }
    }
    None
}

#[derive(Debug, Clone)]
struct MissingNode {
    comp: RecipeComponent,
    effective_cost: u32,
    children: Vec<MissingNode>,
}

fn take_from_bag(owned_bag: &mut Vec<String>, id: &str) -> bool {
    if let Some(pos) = owned_bag.iter().position(|x| x == id) {
        owned_bag.remove(pos);
        true
    } else {
        false
    }
}

fn deduct_recipe_node(
    comp: &RecipeComponent,
    owned_bag: &mut Vec<String>,
    deducted: &mut Vec<RecipeComponent>,
    db: &StatsDb,
    depth: u8,
) -> Option<MissingNode> {
    if take_from_bag(owned_bag, &comp.id) {
        deducted.push(comp.clone());
        return None;
    }
    if depth >= 4 {
        return Some(MissingNode {
            comp: comp.clone(),
            effective_cost: comp.total,
            children: Vec::new(),
        });
    }
    let Some(sub_recipe) = db.item_recipes.get(&comp.id) else {
        return Some(MissingNode {
            comp: comp.clone(),
            effective_cost: comp.total,
            children: Vec::new(),
        });
    };

    let before_len = deducted.len();
    let mut children = Vec::new();
    for sub in &sub_recipe.components {
        if let Some(missing_child) = deduct_recipe_node(sub, owned_bag, deducted, db, depth + 1) {
            children.push(missing_child);
        }
    }
    let sub_deducted_gold: u32 = deducted[before_len..].iter().map(|c| c.total).sum();
    let effective_cost = comp.total.saturating_sub(sub_deducted_gold);

    Some(MissingNode {
        comp: comp.clone(),
        effective_cost,
        children,
    })
}

fn greedy_buy_nodes(
    nodes: &[MissingNode],
    gold_left: &mut u32,
    recommended_buys: &mut Vec<RecipeComponent>,
) {
    let mut sorted = nodes.to_vec();
    sorted.sort_by_key(|n| std::cmp::Reverse(n.effective_cost));
    for node in &sorted {
        if node.effective_cost > 0 && node.effective_cost <= *gold_left {
            recommended_buys.push(RecipeComponent {
                id: node.comp.id.clone(),
                name: node.comp.name.clone(),
                total: node.effective_cost,
            });
            *gold_left -= node.effective_cost;
        } else if !node.children.is_empty() {
            greedy_buy_nodes(&node.children, gold_left, recommended_buys);
        }
    }
}

pub fn compute_shopping_plan(
    target_core_item_ids: &[String],
    owned_item_ids: &[String],
    current_gold_f: f64,
    db: &StatsDb,
) -> GrayscreenBrief {
    compute_shopping_plan_with_counter(target_core_item_ids, owned_item_ids, current_gold_f, None, db)
}

pub fn compute_shopping_plan_with_counter(
    target_core_item_ids: &[String],
    owned_item_ids: &[String],
    current_gold_f: f64,
    urgent_counter_item_id: Option<&str>,
    db: &StatsDb,
) -> GrayscreenBrief {
    let current_gold = current_gold_f.max(0.0).floor() as u32;
    let mut owned_bag: Vec<String> = owned_item_ids.to_vec();

    let urgent_counter_item = urgent_counter_item_id
        .filter(|cid| !owned_item_ids.iter().any(|o| o == cid))
        .map(|cid| {
            let meta = db.item_metadata.get(cid);
            let recipe = db.item_recipes.get(cid);
            RecipeComponent {
                id: cid.to_string(),
                name: meta
                    .map(|m| m.name.clone())
                    .or_else(|| recipe.map(|r| r.name.clone()))
                    .unwrap_or_else(|| cid.to_string()),
                total: recipe
                    .map(|r| r.total)
                    .or_else(|| meta.map(|m| m.total))
                    .unwrap_or(800),
            }
        });

    let tear_family = &db.comp_tracks.global_rules.tear_family_item_ids;
    let build_needs_tear = target_core_item_ids
        .iter()
        .any(|id| tear_family.contains(id));
    let player_has_tear = owned_item_ids.iter().any(|id| tear_family.contains(id));
    let tear_early_buy_recommended = build_needs_tear && !player_has_tear && current_gold >= 400;

    let target_item_id = target_core_item_ids
        .iter()
        .find(|id| !owned_item_ids.contains(id))
        .cloned();

    let Some(target_id) = target_item_id else {
        let mut gold_left = current_gold;
        let mut recommended_buys = Vec::new();
        if let Some(ref uc) = urgent_counter_item {
            if uc.total <= gold_left {
                recommended_buys.push(uc.clone());
                gold_left -= uc.total;
            }
        }
        return GrayscreenBrief {
            target_item_id: None,
            target_item_name: "核心三件套已成型".to_string(),
            target_item_total: 0,
            remaining_gold_to_finish: 0,
            can_complete_now: false,
            deducted_owned_components: Vec::new(),
            recommended_buys,
            tear_early_buy_recommended,
            gold_left_after_buys: gold_left,
            urgent_counter_item,
        };
    };

    let target_recipe = db.item_recipes.get(&target_id);
    let target_meta = db.item_metadata.get(&target_id);
    let target_item_total = target_recipe
        .map(|r| r.total)
        .or_else(|| target_meta.map(|m| m.total))
        .unwrap_or(3000);
    let target_item_name = target_recipe
        .map(|r| r.name.clone())
        .or_else(|| target_meta.map(|m| m.name.clone()))
        .unwrap_or_else(|| target_id.clone());

    let mut deducted_owned = Vec::new();
    let mut missing_nodes = Vec::new();

    if let Some(recipe) = target_recipe {
        for comp in &recipe.components {
            if let Some(node) = deduct_recipe_node(comp, &mut owned_bag, &mut deducted_owned, db, 0)
            {
                missing_nodes.push(node);
            }
        }
    }

    let deducted_gold: u32 = deducted_owned.iter().map(|c| c.total).sum();
    let gold_needed_after_components = target_item_total.saturating_sub(deducted_gold);
    let can_complete_now = current_gold >= gold_needed_after_components;
    let remaining_gold_to_finish = gold_needed_after_components.saturating_sub(current_gold);

    if can_complete_now {
        let mut gold_left = current_gold - gold_needed_after_components;
        let mut recommended_buys = vec![RecipeComponent {
            id: target_id.clone(),
            name: format!("{target_item_name} (直接合成)"),
            total: gold_needed_after_components,
        }];
        if let Some(ref uc) = urgent_counter_item {
            if uc.id != target_id && uc.total <= gold_left {
                recommended_buys.push(uc.clone());
                gold_left -= uc.total;
            }
        }
        return GrayscreenBrief {
            target_item_id: Some(target_id),
            target_item_name,
            target_item_total,
            remaining_gold_to_finish,
            can_complete_now: true,
            deducted_owned_components: deducted_owned,
            recommended_buys,
            tear_early_buy_recommended: false,
            gold_left_after_buys: gold_left,
            urgent_counter_item,
        };
    }

    let mut gold_left = current_gold;
    let mut recommended_buys = Vec::new();

    // Inject affordable urgent counter component (e.g. 800g anti-heal) first
    if let Some(ref uc) = urgent_counter_item {
        if uc.total <= 1000 && uc.total <= gold_left {
            recommended_buys.push(uc.clone());
            gold_left -= uc.total;
        }
    }

    if tear_early_buy_recommended
        && gold_left >= 400
        && !missing_nodes.iter().any(|n| n.comp.id == "3070")
    {
        let tear_name = db
            .item_metadata
            .get("3070")
            .map(|m| m.name.clone())
            .unwrap_or_else(|| "女神之泪".to_string());
        recommended_buys.push(RecipeComponent {
            id: "3070".to_string(),
            name: tear_name,
            total: 400,
        });
        gold_left -= 400;
    }

    greedy_buy_nodes(&missing_nodes, &mut gold_left, &mut recommended_buys);

    GrayscreenBrief {
        target_item_id: Some(target_id),
        target_item_name,
        target_item_total,
        remaining_gold_to_finish,
        can_complete_now: false,
        deducted_owned_components: deducted_owned,
        recommended_buys,
        tear_early_buy_recommended,
        gold_left_after_buys: gold_left,
        urgent_counter_item,
    }
}

pub struct TacticsEngine;
pub type TacticalEvaluator = TacticsEngine;

impl TacticsEngine {
    pub fn evaluate(state: &MatchState, db: &StatsDb) -> TacticalPlan {
        let heroes_map = match state.band {
            StatBand::Top => &db.heroes_top,
            StatBand::All => &db.heroes_all,
        };
        let hero_aug_map = match state.band {
            StatBand::Top => db
                .hero_augments_top
                .get(&state.hero_id)
                .or_else(|| db.hero_augments_all.get(&state.hero_id)),
            StatBand::All => db.hero_augments_all.get(&state.hero_id),
        };

        let hero_stat = heroes_map
            .get(&state.hero_id)
            .or_else(|| db.heroes_all.get(&state.hero_id));
        let hero_base_wr = hero_stat.map(|h| h.win_rate).unwrap_or(0.5);

        let (bayesian_prior, low_sample_threshold) = match state.band {
            StatBand::Top => (BAYESIAN_PRIOR_TOP, LOW_SAMPLE_THRESHOLD_TOP),
            StatBand::All => (BAYESIAN_PRIOR_ALL, db.meta.low_sample_threshold.max(3000)),
        };

        let is_equip_excluded_aug = |aug_id: &str| -> bool {
            db.meta.equipment.as_ref().is_some_and(|eq| {
                aug_id
                    .parse::<u32>()
                    .ok()
                    .is_some_and(|n| eq.excluded_augment_ids.contains(&n))
            })
        };

        // Heartsteel ("3084") & Steel Your Heart ("1152") Enemy-Melee Feasibility Advisor
        let (effective_enemy_melee_count, hs_source) =
            if let Some(override_cnt) = state.board.enemy_melee_override {
                (Some(override_cnt.min(5)), "manual")
            } else if !state.board.enemies.is_empty() {
                let cnt = state
                    .board
                    .enemies
                    .iter()
                    .filter(|e| {
                        is_melee_champion(&e.champion_name)
                            .or_else(|| {
                                db.resolve_hero_id(&e.champion_name)
                                    .and_then(|hid| is_melee_champion(&hid))
                            })
                            == Some(true)
                    })
                    .count()
                    .min(5) as u8;
                (Some(cnt), "live2999")
            } else {
                (None, "none")
            };

        // 1. Rank Top-3 compatible CompTracks for this hero & resolve active track
        let tracks = &db.comp_tracks.tracks;
        let hero_items_map = db.hero_items.get(&state.hero_id);
        let hero_is_melee = is_melee_champion(&state.hero_id).or_else(|| {
            db.heroes_all
                .get(&state.hero_id)
                .and_then(|h| is_melee_champion(&h.name).or_else(|| is_melee_champion(&h.title)))
        });
        let owns_draw_your_sword = state.owned_augments.iter().any(|id| id == "1134");
        let owns_goliath_or_syh = state
            .owned_augments
            .iter()
            .any(|id| id == "1041" || id == "1152");
        let is_ranged_without_hs_pivot =
            hero_is_melee == Some(false) && !owns_draw_your_sword && !owns_goliath_or_syh;
        let min_affinity_games = match state.band {
            StatBand::Top => 100,
            StatBand::All => 300,
        };
        let has_live_track_signals = !state.owned_augments.is_empty()
            || !state.board.owned_item_ids.is_empty()
            || effective_enemy_melee_count.is_some();
        let static_affinities: Vec<f64> = {
            thread_local! {
                static STATIC_AFFINITY_CACHE: std::cell::RefCell<
                    std::collections::HashMap<(usize, String, u8), Vec<f64>>,
                > = std::cell::RefCell::new(std::collections::HashMap::new());
            }
            let band_key = matches!(state.band, StatBand::Top) as u8;
            let cache_key = (db as *const StatsDb as usize, state.hero_id.clone(), band_key);
            STATIC_AFFINITY_CACHE.with(|cell| {
                let mut cache = cell.borrow_mut();
                if let Some(cached) = cache.get(&cache_key) {
                    return cached.clone();
                }
                let computed: Vec<f64> = tracks
                    .iter()
                    .map(|t| {
                        let mut static_affinity = 0.0f64;
                        if let Some(amap) = hero_aug_map {
                            for pid in &t.pivot_augment_ids {
                                if let Some(s) = amap.get(pid) {
                                    if s.games >= min_affinity_games {
                                        static_affinity += 2.0 + (s.win_rate - hero_base_wr) * 80.0;
                                    }
                                }
                            }
                            for sid in &t.synergy_augment_ids {
                                if let Some(s) = amap.get(sid) {
                                    if s.games >= min_affinity_games {
                                        static_affinity +=
                                            0.6 + (s.win_rate - hero_base_wr).max(0.0) * 40.0;
                                    }
                                }
                            }
                        }
                        if let Some(imap) = hero_items_map {
                            for item_id in &t.core_item_ids {
                                if let Some(is) = imap.get(item_id) {
                                    if is.games >= 300 {
                                        static_affinity += 1.4;
                                    }
                                }
                            }
                        }
                        static_affinity
                    })
                    .collect();
                if cache.len() > 512 {
                    cache.clear();
                }
                cache.insert(cache_key, computed.clone());
                computed
            })
        };
        let mut scored_tracks: Vec<(&CompTrack, f64)> = tracks
            .iter()
            .zip(static_affinities.iter().copied())
            .map(|(t, static_affinity)| {

                // Map static hero affinity smoothly into 58.0 ..= 84.0
                let normalized_static = if static_affinity >= 0.0 {
                    static_affinity / (static_affinity + 8.0)
                } else {
                    static_affinity / (static_affinity.abs() + 8.0)
                };
                let mut raw_affinity = (58.0 + normalized_static * 26.0).clamp(58.0, 84.0);

                if !has_live_track_signals {
                    match t.id.as_str() {
                        "draw_your_sword_melee" => {
                            raw_affinity = (raw_affinity - 28.0).min(56.0);
                        }
                        "back_to_basics_spammer"
                        | "circle_of_death_healer"
                        | "wooglets_witchcap_rush"
                        | "snowball_engage_express" => {
                            raw_affinity = (raw_affinity - 18.0).min(64.0);
                        }
                        "goliath_heartsteel_juggernaut"
                        | "sunfire_immolate_burn_tank"
                        | "warmogs_immortal_tank"
                        | "apex_inventor_item_cd"
                            if is_ranged_without_hs_pivot =>
                        {
                            raw_affinity -= 16.0;
                        }
                        _ => {}
                    }
                    let affinity_score = ((raw_affinity.clamp(35.0, 99.0)) * 10.0).round() / 10.0;
                    return (t, affinity_score);
                }

                let owns_pivot = t
                    .pivot_augment_ids
                    .iter()
                    .any(|pid| state.owned_augments.contains(pid));

                // Live owned augments adjustments
                for owned_aug in &state.owned_augments {
                    if t.anti_trap_augment_ids.contains(owned_aug) {
                        raw_affinity -= 45.0;
                    } else if t.pivot_augment_ids.contains(owned_aug) {
                        raw_affinity += 24.0;
                    } else if t.synergy_augment_ids.contains(owned_aug) {
                        raw_affinity += 13.0;
                    } else {
                        let (fit, _) = db.track_augment_empirical_fit(
                            &state.hero_id,
                            owned_aug,
                            &t.core_item_ids,
                        );
                        if fit.abs() > 1e-4 {
                            raw_affinity += fit * 6.5;
                        }
                    }
                }

                // Live owned items adjustments
                for owned_item in &state.board.owned_item_ids {
                    if t.anti_trap_item_ids.contains(owned_item) {
                        raw_affinity -= 25.0;
                    } else if t.core_item_ids.contains(owned_item) {
                        raw_affinity += 11.0;
                    }
                }

                // Enemy melee count adjustment for Heartsteel / Steel Your Heart tracks
                if let Some(melee_cnt) = effective_enemy_melee_count {
                    let is_heartsteel_track = t.pivot_augment_ids.iter().any(|id| id == "1152")
                        || t.synergy_augment_ids.iter().any(|id| id == "1152")
                        || t.core_item_ids.iter().any(|id| id == "3084");
                    if is_heartsteel_track {
                        if melee_cnt >= 3 {
                            raw_affinity += 10.0;
                        } else if melee_cnt <= 1 {
                            raw_affinity -= 16.0;
                        }
                    }
                }

                // Hard-Prerequisite / Melee-Transform Gate: never let unowned transformative
                // tracks (especially Draw Your Sword on ranged carries) hijack recommendations.
                if !owns_pivot {
                    match t.id.as_str() {
                        "draw_your_sword_melee" => {
                            raw_affinity = (raw_affinity - 28.0).min(56.0);
                        }
                        "back_to_basics_spammer"
                        | "circle_of_death_healer"
                        | "wooglets_witchcap_rush"
                        | "snowball_engage_express" => {
                            raw_affinity = (raw_affinity - 18.0).min(64.0);
                        }
                        _ => {}
                    }
                }
                if is_ranged_without_hs_pivot
                    && (matches!(
                        t.id.as_str(),
                        "goliath_heartsteel_juggernaut"
                            | "sunfire_immolate_burn_tank"
                            | "warmogs_immortal_tank"
                    ) || (t.id == "apex_inventor_item_cd" && !owns_pivot))
                {
                    raw_affinity -= 16.0;
                }

                let affinity_score = ((raw_affinity.clamp(35.0, 99.0)) * 10.0).round() / 10.0;
                (t, affinity_score)
            })
            .collect();
        scored_tracks.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        let recommended_track_details: Vec<RecommendedTrackDetail> = scored_tracks
            .iter()
            .take(6)
            .map(|(t, score)| {
                let mut reasons: Vec<String> = Vec::new();
                if has_live_track_signals {
                    for owned_aug in &state.owned_augments {
                        let aug_name = db
                            .augments
                            .get(owned_aug)
                            .map(|m| m.name.as_str())
                            .unwrap_or(owned_aug.as_str());
                        if t.anti_trap_augment_ids.contains(owned_aug) {
                            reasons.push(format!("与已拿「{aug_name}」冲突"));
                        } else if t.pivot_augment_ids.contains(owned_aug) {
                            reasons.push(format!("已拿核心「{aug_name}」"));
                        } else if t.synergy_augment_ids.contains(owned_aug) {
                            reasons.push(format!("已拿联动「{aug_name}」"));
                        } else {
                            let (fit, best_item) = db.track_augment_empirical_fit(
                                &state.hero_id,
                                owned_aug,
                                &t.core_item_ids,
                            );
                            if fit >= 0.35 {
                                if let Some(item_name) = best_item {
                                    reasons.push(format!("已拿「{aug_name}」契合「{item_name}」"));
                                } else {
                                    reasons.push(format!("已拿「{aug_name}」契合该体系"));
                                }
                            }
                        }
                    }
                    for owned_item in &state.board.owned_item_ids {
                        let item_name = db
                            .item_metadata
                            .get(owned_item)
                            .map(|m| m.name.as_str())
                            .or_else(|| db.item_recipes.get(owned_item).map(|r| r.name.as_str()))
                            .unwrap_or(owned_item.as_str());
                        if t.anti_trap_item_ids.contains(owned_item) {
                            reasons.push(format!("已出冲突装「{item_name}」"));
                        } else if t.core_item_ids.contains(owned_item) {
                            reasons.push(format!("已出「{item_name}」"));
                        }
                    }
                    if let Some(melee_cnt) = effective_enemy_melee_count {
                        let is_heartsteel_track = t.pivot_augment_ids.iter().any(|id| id == "1152")
                            || t.synergy_augment_ids.iter().any(|id| id == "1152")
                            || t.core_item_ids.iter().any(|id| id == "3084");
                        if is_heartsteel_track {
                            if melee_cnt >= 3 {
                                reasons.push(format!("敌方 {melee_cnt} 近战易叠钢"));
                            } else if melee_cnt <= 1 {
                                reasons.push("敌方长手多难叠钢".to_string());
                            }
                        }
                    }
                }
                let live_reason = match reasons.len() {
                    0 => "基于英雄胜率与出装大数据适配".to_string(),
                    1 => reasons.into_iter().next().unwrap_or_default(),
                    _ => format!("{} · {}", reasons[0], reasons[1]),
                };
                RecommendedTrackDetail {
                    track: (*t).clone(),
                    affinity_score: *score,
                    live_reason,
                }
            })
            .collect();
        let recommended_tracks: Vec<CompTrack> = recommended_track_details
            .iter()
            .map(|d| d.track.clone())
            .collect();

        let selected_track = state
            .selected_track_id
            .as_deref()
            .and_then(|sid| tracks.iter().find(|t| t.id == sid).cloned());
        let is_opening_blank = state.owned_augments.is_empty()
            && state.board.owned_item_ids.is_empty()
            && state.board.enemy_melee_override.is_none();
        let auto_locked = if selected_track.is_some() || is_opening_blank {
            None
        } else {
            let pivot_locked = scored_tracks
                .iter()
                .filter_map(|(t, affinity)| {
                    let pivot_matches = t
                        .pivot_augment_ids
                        .iter()
                        .filter(|pid| state.owned_augments.contains(pid))
                        .count();
                    if pivot_matches == 0 {
                        return None;
                    }
                    let synergy_matches = t
                        .synergy_augment_ids
                        .iter()
                        .filter(|sid| state.owned_augments.contains(sid))
                        .count();
                    let score =
                        (pivot_matches as f64 * 6.0) + (synergy_matches as f64 * 2.5) + affinity;
                    Some((*t, score))
                })
                .max_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
                .map(|(t, _)| t.clone());

            pivot_locked.or_else(|| {
                recommended_track_details
                    .first()
                    .filter(|d| {
                        let is_hard_transform = matches!(
                            d.track.id.as_str(),
                            "draw_your_sword_melee"
                                | "back_to_basics_spammer"
                                | "circle_of_death_healer"
                                | "wooglets_witchcap_rush"
                                | "snowball_engage_express"
                                | "apex_inventor_item_cd"
                                | "ethereal_on_hit"
                                | "jeweled_gauntlet_spellcrit"
                        );
                        if is_hard_transform {
                            return false;
                        }
                        let synergy_hits = d
                            .track
                            .synergy_augment_ids
                            .iter()
                            .filter(|sid| state.owned_augments.contains(sid))
                            .count();
                        let core_item_hits = d
                            .track
                            .core_item_ids
                            .iter()
                            .filter(|iid| state.board.owned_item_ids.contains(iid))
                            .count();
                        (synergy_hits + core_item_hits >= 2)
                            || (core_item_hits >= 1 && d.affinity_score >= 82.0)
                    })
                    .map(|d| d.track.clone())
            })
        };
        let locked_track = selected_track.or(auto_locked);

        // 2. Collect blocked items from locked track + Back to Basics (1004) active ult-item exclusion
        let owns_back_to_basics = state.owned_augments.iter().any(|id| {
            id == "1004"
                || db
                    .augments
                    .get(id)
                    .map(|m| {
                        m.name.contains("回归基本功") || m.desc.contains("不能使用你的终极技能")
                    })
                    .unwrap_or(false)
        });
        let mut blocked_item_ids: Vec<String> = locked_track
            .as_ref()
            .map(|t| t.anti_trap_item_ids.clone())
            .unwrap_or_default();
        if owns_back_to_basics {
            for ult_item in ["3118", "6696"] {
                if !blocked_item_ids.iter().any(|id| id == ult_item) {
                    blocked_item_ids.push(ult_item.to_string());
                }
            }
        }
        let blocked_item_set: HashSet<String> = blocked_item_ids.iter().cloned().collect();

        // 3. Layer 1 Core Build (ordered 1->2->3) + Damage-Profile-Safe Layer 2 CompTrack blending
        let hero_core_builds = db.core_builds.get(&state.hero_id);
        let top_ordered_build = hero_core_builds.and_then(|list| {
            list.iter()
                .find(|b| b.ordered && b.items.iter().all(|id| !blocked_item_set.contains(id)))
                .or_else(|| list.first())
        });
        let hero_default_items: Vec<String> = top_ordered_build
            .map(|b| b.items.iter().take(3).cloned().collect())
            .unwrap_or_default();
        let hero_defaults_heartsteel = hero_default_items.iter().any(|id| id == "3084");
        let hero_base_profile = infer_damage_profile(&hero_default_items, db);

        // Multi-augment pairwise item lift aggregation from hero_augment_items.json
        // Weighted by empirical sample confidence games / (games + 150.0) so items shining
        // across multiple owned augments surface first.
        let mut synergy_item_boosts: Vec<String> = Vec::new();
        if !state.owned_augments.is_empty() {
            let mut item_lift_acc: std::collections::HashMap<String, (f64, usize)> =
                std::collections::HashMap::new();
            if let Some(aug_groups) = db.hero_augment_items.get(&state.hero_id) {
                for owned_aug in &state.owned_augments {
                    if db.meta.excluded_augments.contains_key(owned_aug) {
                        continue;
                    }
                    if let Some(group) = aug_groups.get(owned_aug) {
                        let baseline_wr = group
                            .baseline
                            .as_ref()
                            .filter(|b| b.games > 0)
                            .map(|b| b.wins as f64 / b.games as f64)
                            .unwrap_or(hero_base_wr);
                        for entry in &group.items {
                            if blocked_item_set.contains(&entry.item) || entry.games == 0 {
                                continue;
                            }
                            if !hero_default_items.is_empty()
                                && !is_item_compatible_with_profile(
                                    &entry.item,
                                    hero_base_profile,
                                    &state.hero_id,
                                    db,
                                )
                            {
                                continue;
                            }
                            let entry_wr = entry.wins as f64 / entry.games as f64;
                            let ctrl_wr = entry
                                .control
                                .as_ref()
                                .filter(|c| c.games > 0)
                                .map(|c| c.wins as f64 / c.games as f64)
                                .unwrap_or(baseline_wr);
                            let raw_lift = entry_wr - ctrl_wr;
                            if raw_lift >= 0.010 {
                                let confidence = entry.games as f64 / (entry.games as f64 + 150.0);
                                let weighted_lift = raw_lift * confidence;
                                let slot =
                                    item_lift_acc.entry(entry.item.clone()).or_insert((0.0, 0));
                                slot.0 += weighted_lift;
                                slot.1 += 1;
                            }
                        }
                    }
                }
            }
            if !item_lift_acc.is_empty() {
                let mut ranked_synergy_items: Vec<(String, f64, usize)> = item_lift_acc
                    .into_iter()
                    .filter(|(_, (lift, _))| *lift >= 0.012)
                    .map(|(id, (lift, cnt))| (id, lift, cnt))
                    .collect();
                ranked_synergy_items.sort_by(|a, b| {
                    (b.2 >= 2)
                        .cmp(&(a.2 >= 2))
                        .then_with(|| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal))
                        .then_with(|| a.0.cmp(&b.0))
                });
                synergy_item_boosts = ranked_synergy_items
                    .into_iter()
                    .map(|(id, _, _)| id)
                    .collect();
            }
        }

        // Live mechanic boosts into synergy_item_boosts when owned_augments is non-empty (within profile)
        let mech = derive_augment_mechanic_synergies(
            &state.owned_augments,
            &state.hero_id,
            hero_base_profile,
            hero_is_melee,
            &hero_default_items,
            owns_back_to_basics,
            locked_track.is_some(),
            &blocked_item_set,
            db,
        );
        let mechanic_synergy_label = mech.label;
        let mechanic_boosts = mech.boosts;
        let zhonya_flex_override = mech.zhonya_flex_override;
        if !mechanic_boosts.is_empty() {
            let mut merged = mechanic_boosts.clone();
            for existing in synergy_item_boosts {
                if !merged.iter().any(|x| x == &existing) {
                    merged.push(existing);
                }
            }
            synergy_item_boosts = merged;
        }

        let owns_tank_enabling_aug = state.owned_augments.iter().any(|id| {
            matches!(
                id.as_str(),
                "1134" | "1041" | "1152" | "1063" | "1319" | "1329" | "1392"
            )
        });
        let owns_enchanter_enabling_aug = state
            .owned_augments
            .iter()
            .any(|id| matches!(id.as_str(), "1015" | "1118" | "1037"));
        let owns_jeweled_gauntlet = state.owned_augments.iter().any(|id| id == "1048");
        let owns_ethereal_weapon = state.owned_augments.iter().any(|id| id == "1029");
        let is_squishy_unforced = matches!(hero_base_profile, DamageProfile::Ad | DamageProfile::Ap)
            && state.selected_track_id.is_none();
        let is_track_item_allowed_for_carry = |item_id: &str| -> bool {
            if !is_squishy_unforced {
                return true;
            }
            if is_pure_tank_item(item_id) {
                let hero_builds_it = db
                    .hero_items
                    .get(&state.hero_id)
                    .and_then(|m| m.get(item_id))
                    .map(|s| s.games >= 250)
                    .unwrap_or(false);
                return hero_builds_it || owns_tank_enabling_aug;
            }
            if is_pure_enchanter_item(item_id) {
                let hero_builds_it = db
                    .hero_items
                    .get(&state.hero_id)
                    .and_then(|m| m.get(item_id))
                    .map(|s| s.games >= 150)
                    .unwrap_or(false);
                return hero_builds_it || owns_enchanter_enabling_aug;
            }
            true
        };

        // Purity guard for strictly AD / strictly AP heroes (keeps rsi_fitness_harness 100.00% pure)
        let default_has_ap = hero_default_items.iter().any(|id| {
            db.item_metadata
                .get(id)
                .map(|m| m.types.iter().any(|t| t == "SpellDamage" || t == "MagicPenetration"))
                .unwrap_or(false)
        });
        let default_has_ad = hero_default_items.iter().any(|id| {
            db.item_metadata
                .get(id)
                .map(|m| {
                    m.types
                        .iter()
                        .any(|t| t == "Damage" || t == "AttackSpeed" || t == "CriticalStrike")
                })
                .unwrap_or(false)
        });
        let strictly_ad = hero_base_profile == DamageProfile::Ad && !default_has_ap;
        let strictly_ap = hero_base_profile == DamageProfile::Ap && !default_has_ad;
        let is_pure_ap_item = |id: &str| matches!(id, "3089" | "4645" | "3135" | "3157");
        let is_pure_ad_crit_item = |id: &str| matches!(id, "3031" | "3036" | "6676");

        let is_transform_item_unlocked = |item_id: &str| -> bool {
            (owns_jeweled_gauntlet && matches!(item_id, "4645" | "3031" | "3089"))
                || (owns_ethereal_weapon && matches!(item_id, "3153" | "3115" | "3302"))
                || (owns_draw_your_sword && matches!(item_id, "3084" | "3748" | "2501" | "3153"))
        };

        let soft_track = if locked_track.is_none() && !state.owned_augments.is_empty() {
            let is_compatible_soft = |d: &&RecommendedTrackDetail| -> bool {
                if d.track
                    .anti_trap_augment_ids
                    .iter()
                    .any(|aid| state.owned_augments.contains(aid))
                {
                    return false;
                }
                d.track.core_item_ids.iter().any(|item_id| {
                    !blocked_item_set.contains(item_id)
                        && (hero_default_items.is_empty()
                            || is_item_compatible_with_profile(
                                item_id,
                                hero_base_profile,
                                &state.hero_id,
                                db,
                            )
                            || is_transform_item_unlocked(item_id))
                        && is_track_item_allowed_for_carry(item_id)
                })
            };
            recommended_track_details
                .iter()
                .find(|d| {
                    d.track
                        .pivot_augment_ids
                        .iter()
                        .any(|pid| state.owned_augments.contains(pid))
                        && is_compatible_soft(d)
                })
                .or_else(|| {
                    recommended_track_details.iter().find(|d| {
                        d.track
                            .synergy_augment_ids
                            .iter()
                            .any(|sid| state.owned_augments.contains(sid))
                            && is_compatible_soft(d)
                    })
                })
                .map(|d| &d.track)
        } else {
            None
        };

        let mut build_phase_label = if state.owned_augments.len() <= 1 && locked_track.is_none() {
            if state.owned_augments.is_empty() && !state.offered_augments.is_empty() {
                if let Some(top_detail) = recommended_track_details
                    .first()
                    .filter(|d| d.affinity_score >= 70.0)
                {
                    format!("前期万金油过渡 · 预瞄 {}", top_detail.track.name)
                } else {
                    "前期万金油过渡".to_string()
                }
            } else {
                "前期万金油过渡".to_string()
            }
        } else {
            "大数据高胜率核心".to_string()
        };
        let mut pivot_reforge_hint: Option<String> = None;

        let (mut core_item_ids, core_build_source, core_build_win_rate, core_build_pick_rate) =
            if let Some(ref track) = locked_track {
                let mut blended = Vec::new();
                let mut seen = HashSet::new();
                let is_manual_selection = state.selected_track_id.is_some();
                let owns_track_pivot = track
                    .pivot_augment_ids
                    .iter()
                    .any(|pid| state.owned_augments.contains(pid));
                let is_hard_transform = matches!(
                    track.id.as_str(),
                    "draw_your_sword_melee"
                        | "jeweled_gauntlet_spellcrit"
                        | "ethereal_on_hit"
                        | "back_to_basics_spammer"
                        | "circle_of_death_healer"
                        | "wooglets_witchcap_rush"
                );

                let mut skipped_any_track_item = false;
                if is_manual_selection {
                    let is_manual_item_safe = |item_id: &str| -> bool {
                        if owns_track_pivot {
                            return true;
                        }
                        if strictly_ad && is_pure_ap_item(item_id) {
                            return false;
                        }
                        if strictly_ap && is_pure_ad_crit_item(item_id) {
                            return false;
                        }
                        true
                    };

                    if is_hard_transform && !owns_track_pivot && state.owned_augments.len() <= 2 {
                        // Two-Stage Bridge -> Pivot Reforge: Slot 1 = safe bridge opener, Slots 2-3 = track core
                        if let Some(opener) = hero_default_items
                            .iter()
                            .find(|id| !blocked_item_set.contains(*id))
                        {
                            seen.insert(opener.clone());
                            blended.push(opener.clone());
                        }
                        for item_id in &track.core_item_ids {
                            if blended.len() >= 3 {
                                break;
                            }
                            if blocked_item_set.contains(item_id) || seen.contains(item_id) {
                                continue;
                            }
                            if is_manual_item_safe(item_id) {
                                seen.insert(item_id.clone());
                                blended.push(item_id.clone());
                            } else {
                                skipped_any_track_item = true;
                            }
                        }
                        build_phase_label = "前期过渡 → 追梦待成型".to_string();
                        let pivot_name = track
                            .pivot_augment_ids
                            .first()
                            .and_then(|pid| db.augments.get(pid))
                            .map(|m| m.name.as_str())
                            .unwrap_or(track.name.as_str());
                        pivot_reforge_hint = Some(format!(
                            "尚未摸到「{pivot_name}」核心卡：首件先出本命过渡装保战力，S2/S3 摸到核心卡即刻成型"
                        ));
                    } else {
                        for item_id in &track.core_item_ids {
                            if blended.len() >= 3 {
                                break;
                            }
                            if blocked_item_set.contains(item_id) || seen.contains(item_id) {
                                continue;
                            }
                            if is_manual_item_safe(item_id) {
                                seen.insert(item_id.clone());
                                blended.push(item_id.clone());
                            } else {
                                skipped_any_track_item = true;
                            }
                        }
                        build_phase_label = format!("已锁定 · {}", track.name);
                    }
                } else {
                    // Smart Optimal (auto-locked track): seed explicit mechanic-bound boosts first, then track core
                    for item_id in &mechanic_boosts {
                        if blended.len() >= 2 {
                            break;
                        }
                        if !blocked_item_set.contains(item_id)
                            && is_track_item_allowed_for_carry(item_id)
                            && is_flex_item_role_pure(
                                item_id,
                                hero_base_profile,
                                &state.hero_id,
                                owns_tank_enabling_aug,
                                db,
                            )
                            && seen.insert(item_id.clone())
                        {
                            blended.push(item_id.clone());
                        }
                    }
                    for item_id in &track.core_item_ids {
                        if blended.len() >= 3 {
                            break;
                        }
                        if blocked_item_set.contains(item_id) || seen.contains(item_id) {
                            continue;
                        }
                        if (hero_default_items.is_empty()
                            || is_item_compatible_with_profile(
                                item_id,
                                hero_base_profile,
                                &state.hero_id,
                                db,
                            )
                            || is_transform_item_unlocked(item_id))
                            && is_track_item_allowed_for_carry(item_id)
                        {
                            seen.insert(item_id.clone());
                            blended.push(item_id.clone());
                        } else {
                            skipped_any_track_item = true;
                        }
                    }
                }

                // Fill remaining slots with hero_augment_items boosts, then hero default core
                for item_id in &synergy_item_boosts {
                    if blended.len() >= 3 {
                        break;
                    }
                    if !blocked_item_set.contains(item_id) && seen.insert(item_id.clone()) {
                        blended.push(item_id.clone());
                    }
                }
                for item_id in &hero_default_items {
                    if blended.len() >= 3 {
                        break;
                    }
                    if !blocked_item_set.contains(item_id) && seen.insert(item_id.clone()) {
                        blended.push(item_id.clone());
                    }
                }
                let src = if skipped_any_track_item
                    || blended != track.core_item_ids.iter().take(3).cloned().collect::<Vec<_>>()
                {
                    "track_blended"
                } else {
                    "track_core"
                };
                if !is_manual_selection && !state.owned_augments.is_empty() {
                    if let Some((ref aug_name, theme)) = mechanic_synergy_label {
                        build_phase_label = format!("联动「{aug_name}」× {} · {theme}", track.name);
                    } else if let Some(matched_aug_id) = state.owned_augments.iter().find(|id| {
                        track.pivot_augment_ids.contains(id)
                            || track.synergy_augment_ids.contains(id)
                    }) {
                        let aug_name = db
                            .augments
                            .get(matched_aug_id)
                            .map(|m| m.name.as_str())
                            .unwrap_or(matched_aug_id.as_str());
                        build_phase_label = format!("联动「{aug_name}」· {}", track.name);
                    }
                }
                (blended, src.to_string(), None, None)
            } else if !state.owned_augments.is_empty()
                && (!synergy_item_boosts.is_empty()
                    || mechanic_synergy_label.is_some()
                    || soft_track.is_some())
            {
                let mut blended = Vec::new();
                let mut seen = HashSet::new();
                for item_id in &synergy_item_boosts {
                    if blended.len() >= 2 {
                        break;
                    }
                    if !blocked_item_set.contains(item_id)
                        && is_track_item_allowed_for_carry(item_id)
                        && is_flex_item_role_pure(
                            item_id,
                            hero_base_profile,
                            &state.hero_id,
                            owns_tank_enabling_aug,
                            db,
                        )
                        && seen.insert(item_id.clone())
                    {
                        blended.push(item_id.clone());
                    }
                }
                if let Some(track) = soft_track {
                    for item_id in &track.core_item_ids {
                        if blended.len() >= 3 {
                            break;
                        }
                        if blocked_item_set.contains(item_id) || seen.contains(item_id) {
                            continue;
                        }
                        if (hero_default_items.is_empty()
                            || is_item_compatible_with_profile(
                                item_id,
                                hero_base_profile,
                                &state.hero_id,
                                db,
                            )
                            || is_transform_item_unlocked(item_id))
                            && is_track_item_allowed_for_carry(item_id)
                        {
                            seen.insert(item_id.clone());
                            blended.push(item_id.clone());
                        }
                    }
                }
                for item_id in &hero_default_items {
                    if blended.len() >= 3 {
                        break;
                    }
                    if !blocked_item_set.contains(item_id) && seen.insert(item_id.clone()) {
                        blended.push(item_id.clone());
                    }
                }
                if let (Some(track), Some((ref aug_name, theme))) =
                    (soft_track, mechanic_synergy_label)
                {
                    build_phase_label = format!("联动「{aug_name}」× {} · {theme}", track.name);
                } else if let Some((ref aug_name, theme)) = mechanic_synergy_label {
                    build_phase_label = format!("联动「{aug_name}」{theme}出装");
                } else if let Some(track) = soft_track {
                    let matched_aug_id = state
                        .owned_augments
                        .iter()
                        .find(|id| {
                            track.pivot_augment_ids.contains(id)
                                || track.synergy_augment_ids.contains(id)
                        })
                        .or_else(|| state.owned_augments.first());
                    let aug_name = matched_aug_id
                        .and_then(|id| db.augments.get(id).map(|m| m.name.as_str()))
                        .unwrap_or("海克斯");
                    build_phase_label = format!("联动「{aug_name}」× {} 协同出装", track.name);
                } else if let Some(first_aug) = state.owned_augments.first() {
                    let aug_name = db
                        .augments
                        .get(first_aug)
                        .map(|m| m.name.as_str())
                        .unwrap_or(first_aug.as_str());
                    build_phase_label = format!("联动「{aug_name}」协同出装");
                }
                (
                    blended,
                    "augment_synergy".to_string(),
                    top_ordered_build.map(|b| b.win),
                    top_ordered_build.map(|b| b.pick),
                )
            } else {
                (
                    hero_default_items.clone(),
                    "hero_core".to_string(),
                    top_ordered_build.map(|b| b.win),
                    top_ordered_build.map(|b| b.pick),
                )
            };

        // Mid-Game S3 Pivot Reforge & Conflict Swap Hint
        let owns_ult_only_item = state
            .board
            .owned_item_ids
            .iter()
            .any(|id| matches!(id.as_str(), "3118" | "6696"));
        if owns_back_to_basics && owns_ult_only_item {
            pivot_reforge_hint = Some(
                "⚠️ 机制冲突：「回归基本功」已禁用大招，六神装后建议将大招装替换为「朔极之矛/兰德里」"
                    .to_string(),
            );
        } else if let Some(ref track) = locked_track {
            if let Some(trap_item) = state
                .board
                .owned_item_ids
                .iter()
                .find(|id| track.anti_trap_item_ids.contains(id))
            {
                let item_name = db
                    .item_metadata
                    .get(trap_item)
                    .map(|m| m.name.as_str())
                    .unwrap_or(trap_item.as_str());
                pivot_reforge_hint = Some(format!(
                    "⚠️ 装备冲突：已购「{item_name}」与「{}」体系冲突，六神装后建议替换",
                    track.name
                ));
            } else if !state.board.owned_item_ids.is_empty() && state.selected_track_id.is_none() {
                build_phase_label = "动态变阵 · 续出成型".to_string();
                pivot_reforge_hint =
                    Some("已根据已买装备与当前海克斯重排后续出装路线".to_string());
            }
        }

        // Heartsteel ("3084") safety net for ranged heroes without melee-transform / Goliath / Steel Your Heart
        if hero_is_melee == Some(false)
            && !owns_draw_your_sword
            && !owns_goliath_or_syh
            && state.selected_track_id.is_none()
            && core_item_ids.iter().any(|id| id == "3084")
        {
            let hs_genuinely_meta = db
                .hero_items
                .get(&state.hero_id)
                .and_then(|m| m.get("3084"))
                .map(|s| s.games >= 500 && s.win_rate > hero_base_wr)
                .unwrap_or(false);
            if !hs_genuinely_meta {
                core_item_ids.retain(|id| id != "3084");
            }
        }

        // Backfill to 3 core items from compatible hero_default_items if filtering removed any item
        if core_item_ids.len() < 3 {
            for item_id in &hero_default_items {
                if core_item_ids.len() >= 3 {
                    break;
                }
                if !blocked_item_set.contains(item_id)
                    && !core_item_ids.iter().any(|existing| existing == item_id)
                    && is_item_compatible_with_profile(item_id, hero_base_profile, &state.hero_id, db)
                {
                    core_item_ids.push(item_id.clone());
                }
            }
        }

        // Flex items: remaining locked_track items (when manually selected) + threat counters + synergy boosts + hero_items
        let threat_has_tank_stack = state
            .board
            .enemy_threat_tags
            .iter()
            .any(|t| t == "tank_stack");
        let threat_has_heavy_heal = state
            .board
            .enemy_threat_tags
            .iter()
            .any(|t| t == "heavy_heal");
        let threat_has_dive_burst = state
            .board
            .enemy_threat_tags
            .iter()
            .any(|t| t == "dive_burst");

        let mut flex_item_ids = Vec::new();
        let mut flex_seen: HashSet<String> = core_item_ids.iter().cloned().collect();
        if zhonya_flex_override
            && !blocked_item_set.contains("3157")
            && db.item_metadata.contains_key("3157")
            && flex_seen.insert("3157".to_string())
        {
            flex_item_ids.push("3157".to_string());
        }
        if state.selected_track_id.is_some() {
            if let Some(ref track) = locked_track {
                for item_id in &track.core_item_ids {
                    if !blocked_item_set.contains(item_id)
                        && db.item_metadata.contains_key(item_id)
                        && flex_seen.insert(item_id.clone())
                    {
                        flex_item_ids.push(item_id.clone());
                    }
                }
            }
        }
        let damage_profile = infer_damage_profile(&core_item_ids, db);
        if threat_has_tank_stack {
            let anti_tank: &[&str] = match damage_profile {
                DamageProfile::Ap => &["6653", "3135"],
                DamageProfile::Tank => &["3075", "6653"],
                DamageProfile::Ad => &["3153", "3036"],
            };
            for id in anti_tank {
                if !blocked_item_set.contains(*id)
                    && db.item_metadata.contains_key(*id)
                    && flex_seen.insert((*id).to_string())
                {
                    flex_item_ids.push((*id).to_string());
                }
            }
        }
        if threat_has_dive_burst {
            let anti_dive: &[&str] = match damage_profile {
                DamageProfile::Ap => &["3157"],
                DamageProfile::Tank => &["3143", "3075"],
                DamageProfile::Ad => &["6333", "3026", "6673"],
            };
            for id in anti_dive {
                if !blocked_item_set.contains(*id)
                    && db.item_metadata.contains_key(*id)
                    && flex_seen.insert((*id).to_string())
                {
                    flex_item_ids.push((*id).to_string());
                }
            }
        }
        for item_id in synergy_item_boosts {
            if !blocked_item_set.contains(&item_id)
                && is_flex_item_role_pure(
                    &item_id,
                    hero_base_profile,
                    &state.hero_id,
                    owns_tank_enabling_aug,
                    db,
                )
                && flex_seen.insert(item_id.clone())
            {
                flex_item_ids.push(item_id);
            }
        }
        if flex_item_ids.len() < 4 {
            if let Some(rec_map) = db.hero_items.get(&state.hero_id) {
                let mut rec_entries: Vec<(&String, f64)> = rec_map
                    .iter()
                    .filter_map(|(id, stat)| {
                        if stat.games < 500 || flex_seen.contains(id) || blocked_item_set.contains(id) {
                            return None;
                        }
                        let is_complete = db
                            .item_metadata
                            .get(id)
                            .map(|m| m.category == "complete_equipment")
                            .unwrap_or(false);
                        if is_complete {
                            Some((id, stat.win_rate))
                        } else {
                            None
                        }
                    })
                    .collect();
                rec_entries
                    .sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
                for (id, _) in rec_entries {
                    if flex_item_ids.len() >= 4 {
                        break;
                    }
                    if !is_flex_item_role_pure(
                        id,
                        hero_base_profile,
                        &state.hero_id,
                        owns_tank_enabling_aug,
                        db,
                    ) {
                        continue;
                    }
                    if flex_seen.insert(id.clone()) {
                        flex_item_ids.push(id.clone());
                    }
                }
            }
        }
        flex_item_ids.truncate(4);

        // Heartsteel ("3084") & Steel Your Heart ("1152") Enemy-Melee Feasibility Advisor
        let heartsteel_advice = match effective_enemy_melee_count {
            None => HeartsteelAdvice {
                verdict: "unknown".to_string(),
                badge: "点选对面近战人数 · 测算叠钢收益".to_string(),
                enemy_melee_count: None,
                source: hs_source.to_string(),
                reason: "大乱斗出不出「心之钢 / 钢化你心」取决于对面近战人数：3+近战叮当爽叠，0-1近战长手拉扯极易坐牢。点击下方近战人数即可实时重算！".to_string(),
                recommended_alt_item_id: None,
            },
            Some(melee_cnt) if melee_cnt >= 3 => HeartsteelAdvice {
                verdict: "strong_buy".to_string(),
                badge: format!("爽叠神局 · 对面{melee_cnt}近战宜出钢"),
                enemy_melee_count: Some(melee_cnt),
                source: hs_source.to_string(),
                reason: format!(
                    "敌方有 {melee_cnt} 名近战前排频繁贴脸肉搏，「心之钢」与「钢化你心」极易高频触发叠层翻倍，前排/战士强烈建议裸出！"
                ),
                recommended_alt_item_id: Some("3084".to_string()),
            },
            Some(2) => HeartsteelAdvice {
                verdict: "situational".to_string(),
                badge: "均衡对局 · 首件早出可叠钢".to_string(),
                enemy_melee_count: Some(2),
                source: hs_source.to_string(),
                reason: "敌方 2 名近战 + 3 名远程，自身是近战前排且第 1 件早出可叠「心之钢」；若局势偏拉扯或时间已过 8 分钟建议改出狂徒铠甲。".to_string(),
                recommended_alt_item_id: Some("3083".to_string()),
            },
            Some(melee_cnt) => HeartsteelAdvice {
                verdict: "trap_avoid".to_string(),
                badge: format!("叠钢陷阱 · 对面仅{melee_cnt}近战慎出钢"),
                enemy_melee_count: Some(melee_cnt),
                source: hs_source.to_string(),
                reason: format!(
                    "敌方仅 {melee_cnt} 名近战（多长手风筝消耗），走上去蓄力 3 秒极难摸到人，「钢化你心」任务难做完且「心之钢」叠不起来！建议跳过心之钢，改出狂徒铠甲抗消耗。"
                ),
                recommended_alt_item_id: Some("3083".to_string()),
            },
        };

        let player_owns_heartsteel = state.board.owned_item_ids.iter().any(|id| id == "3084");
        let mut swapped_heartsteel_to_warmog = false;
        if let Some(melee_cnt) = effective_enemy_melee_count {
            if melee_cnt <= 1 && !player_owns_heartsteel {
                if let Some(pos) = core_item_ids.iter().position(|id| id == "3084") {
                    let replacement = if !core_item_ids.iter().any(|id| id == "3083") {
                        "3083"
                    } else if !core_item_ids.iter().any(|id| id == "2502") {
                        "2502"
                    } else {
                        "3065"
                    };
                    core_item_ids[pos] = replacement.to_string();
                    swapped_heartsteel_to_warmog = true;
                }
            }
        }

        // Pure OP.GG aram-mayhem profile (with hero_spells fallback for summoner spells)
        let mayhem_profile = db.mayhem_champions.champions.get(&state.hero_id).map(|raw| {
            let resolve_item_name = |id: &str| -> String {
                db.item_metadata
                    .get(id)
                    .map(|m| m.name.clone())
                    .or_else(|| db.mayhem_champions.extra_items_zh.get(id).cloned())
                    .unwrap_or_else(|| id.to_string())
            };
            let skill_order = if !raw.skill_order_str.trim().is_empty() {
                raw.skill_order_str
                    .split('>')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join(" > ")
            } else {
                "以流派/英雄主技能为准".to_string()
            };
            let summoner_spells = if !raw.summoner_spells.is_empty() {
                raw.summoner_spells.iter().map(|s| s.name.clone()).collect()
            } else {
                db.top_summoner_spells(&state.hero_id, state.band)
            };
            MayhemHeroProfile {
                mayhem_tier: raw.tier,
                mayhem_rank: raw.rank,
                skill_order,
                summoner_spells,
                starter_builds: raw
                    .starter_builds
                    .iter()
                    .map(|b| b.iter().map(|id| resolve_item_name(id)).collect())
                    .collect(),
                recommended_boots: raw.boots.iter().map(|id| resolve_item_name(id)).collect(),
                opgg_top_augment_ids: raw.top_augments.iter().map(|a| a.id.to_string()).collect(),
                opgg_top_augment_names: raw.top_augments.iter().map(|a| a.name.clone()).collect(),
            }
        });

        let opgg_tier = mayhem_profile.as_ref().map(|p| p.mayhem_tier).unwrap_or(0);
        let opgg_id_set: HashSet<&str> = mayhem_profile
            .as_ref()
            .map(|p| p.opgg_top_augment_ids.iter().map(|s| s.as_str()).collect())
            .unwrap_or_default();
        let opgg_name_set: HashSet<&str> = mayhem_profile
            .as_ref()
            .map(|p| p.opgg_top_augment_names.iter().map(|s| s.as_str()).collect())
            .unwrap_or_default();

        // 4. Evaluate offered cards
        let max_hand_shrunk_delta: f64 = state
            .offered_augments
            .iter()
            .filter(|aug_id| !db.meta.excluded_augments.contains_key(*aug_id))
            .filter_map(|aug_id| hero_aug_map.and_then(|m| m.get(aug_id)))
            .filter(|s| s.games > 0)
            .map(|s| {
                let rd = s.win_rate - hero_base_wr;
                (s.games as f64 / (s.games as f64 + bayesian_prior)) * rd
            })
            .fold(f64::NEG_INFINITY, f64::max);

        let owned_item_set: HashSet<&str> = state
            .board
            .owned_item_ids
            .iter()
            .map(String::as_str)
            .collect();

        let live_hp_stack_count: usize = state
            .board
            .enemies
            .iter()
            .flat_map(|e| e.items.iter())
            .filter(|id| matches!(id.as_str(), "3084" | "3083"))
            .count();
        let active_tank_stack = threat_has_tank_stack || live_hp_stack_count >= 2;

        let evaluated_cards: Vec<EvaluatedCard> = state
            .offered_augments
            .iter()
            .map(|aug_id| {
                let fallback_meta = AugmentMeta {
                    name: format!("海克斯 #{aug_id}"),
                    rarity: AugmentRarity::Gold,
                    desc: String::new(),
                    icon: String::new(),
                };
                let aug_meta = db.augments.get(aug_id).unwrap_or(&fallback_meta);
                let stat = hero_aug_map.and_then(|m| m.get(aug_id));
                let games = stat.map(|s| s.games).unwrap_or(0);
                let win_rate = stat.map(|s| s.win_rate);
                let low_sample = games < low_sample_threshold;
                let excluded_reason = db.meta.excluded_augments.get(aug_id);
                let excluded = excluded_reason.is_some();
                let is_quest_augment = aug_id == "1337"
                    || excluded_reason
                        .map(|r| r.contains("任务"))
                        .unwrap_or(false);

                let raw_delta = win_rate.map(|wr| wr - hero_base_wr).unwrap_or(0.0);
                let shrunk_delta = if games > 0 {
                    (games as f64 / (games as f64 + bayesian_prior)) * raw_delta
                } else {
                    0.0
                };

                let mut score = shrunk_delta * 100.0;
                let mut tag_type = CardTagType::Neutral;
                let mut badge = "📊 常规过渡".to_string();
                let mut reason = if let Some(wr) = win_rate {
                    let sign = if raw_delta >= 0.0 { "+" } else { "" };
                    format!(
                        "胜率 {:.1}% ({sign}{:.1}%)",
                        wr * 100.0,
                        raw_delta * 100.0
                    )
                } else {
                    "暂无该英雄样本，按流派机制评估".to_string()
                };
                let mut matched_track_id = None;
                let mut matched_track_name = None;

                let conflict_track =
                    find_conflict_track(aug_id, &state.owned_augments, locked_track.as_ref(), tracks);
                let is_pivot_for_selected = locked_track
                    .as_ref()
                    .map(|t| t.pivot_augment_ids.contains(aug_id))
                    .unwrap_or(false);
                let pivot_track = if is_pivot_for_selected {
                    locked_track.as_ref()
                } else {
                    tracks.iter().find(|t| t.pivot_augment_ids.contains(aug_id))
                };
                let is_synergy_for_locked = locked_track
                    .as_ref()
                    .map(|t| t.synergy_augment_ids.contains(aug_id))
                    .unwrap_or(false);

                let scale_track_bonus = |base_bonus: f64| -> f64 {
                    if shrunk_delta < -0.025 {
                        base_bonus * 0.15
                    } else if shrunk_delta < 0.0 {
                        base_bonus * 0.55
                    } else {
                        base_bonus
                    }
                };

                if let Some(ct) = conflict_track {
                    score -= 120.0;
                    tag_type = CardTagType::Trap;
                    badge = "⛔ 废卡冲突警告".to_string();
                    reason = format!("与「{}」硬性冲突，严禁拿取！", ct.name);
                    matched_track_id = Some(ct.id.clone());
                    matched_track_name = Some(ct.name.clone());
                } else if is_pivot_for_selected {
                    if let Some(ref lt) = locked_track {
                        score += scale_track_bonus(5.0);
                        if is_equip_excluded_aug(aug_id) {
                            score += 0.25;
                        }
                        tag_type = CardTagType::Pivot;
                        badge = "🔥 流派转职核".to_string();
                        reason = format!("锁定「{}」：{}", lt.name, lt.archetype_hint);
                        matched_track_id = Some(lt.id.clone());
                        matched_track_name = Some(lt.name.clone());
                    }
                } else if is_synergy_for_locked {
                    if let Some(ref lt) = locked_track {
                        score += scale_track_bonus(4.5);
                        tag_type = CardTagType::Synergy;
                        badge = "✨ 体系强联动".to_string();
                        reason = format!("「{}」核心联动拼图，产生乘算质变", lt.name);
                        matched_track_id = Some(lt.id.clone());
                        matched_track_name = Some(lt.name.clone());
                    }
                } else if let Some(pt) = pivot_track {
                    let is_hard_locked_elsewhere = locked_track
                        .as_ref()
                        .map(|lt| {
                            lt.id != pt.id
                                && (state.selected_track_id.is_some()
                                    || lt
                                        .pivot_augment_ids
                                        .iter()
                                        .any(|pid| state.owned_augments.contains(pid)))
                        })
                        .unwrap_or(false);
                    if !is_hard_locked_elsewhere {
                        let base_bonus = if state.stage <= 2 { 5.0 } else { 2.5 };
                        let mut pivot_bonus = scale_track_bonus(base_bonus);
                        if locked_track.is_none()
                            && max_hand_shrunk_delta.is_finite()
                            && (max_hand_shrunk_delta - shrunk_delta) > 0.020
                        {
                            pivot_bonus *= 0.35;
                        }
                        score += pivot_bonus;
                        if is_equip_excluded_aug(aug_id) {
                            score += 0.25;
                        }
                        tag_type = CardTagType::Pivot;
                        badge = "🔥 流派转职核".to_string();
                        reason = format!("锁定「{}」：{}", pt.name, pt.archetype_hint);
                        matched_track_id = Some(pt.id.clone());
                        matched_track_name = Some(pt.name.clone());
                    }
                } else if raw_delta >= 0.015 && !low_sample {
                    tag_type = CardTagType::StatHigh;
                    badge = "📊 英雄高胜率单卡".to_string();
                    if let Some(wr) = win_rate {
                        reason = format!(
                            "单卡胜率 {:.1}% (+{:.1}%)",
                            wr * 100.0,
                            raw_delta * 100.0
                        );
                    }
                }

                // Empirical Track -> Augment real-time scoring for any candidate card when a track is locked
                if let Some(ref lt) = locked_track {
                    if conflict_track.is_none()
                        && !is_pivot_for_selected
                        && !is_synergy_for_locked
                        && !is_quest_augment
                        && tag_type != CardTagType::Trap
                    {
                        let (emp_fit, best_item_name) =
                            db.track_augment_empirical_fit(&state.hero_id, aug_id, &lt.core_item_ids);
                        let weight = if state.selected_track_id.is_some() {
                            2.4
                        } else {
                            1.4
                        };
                        let raw_delta_score = (emp_fit * weight).clamp(-3.6, 4.2);
                        let delta_score = if state.selected_track_id.is_some() {
                            raw_delta_score
                        } else {
                            raw_delta_score.max(0.0)
                        };
                        if delta_score.abs() >= 0.25 {
                            score += delta_score;
                            if delta_score >= 0.65 {
                                if tag_type == CardTagType::Neutral {
                                    tag_type = CardTagType::Synergy;
                                    badge = "🎯 契合所选流派".to_string();
                                }
                                if let Some(ref item_name) = best_item_name {
                                    reason.push_str(&format!(
                                        " · 契合「{}」核心「{}」",
                                        lt.name, item_name
                                    ));
                                } else {
                                    reason.push_str(&format!(" · 契合「{}」体系", lt.name));
                                }
                                matched_track_id = Some(lt.id.clone());
                                matched_track_name = Some(lt.name.clone());
                            } else if delta_score <= -0.65 {
                                reason.push_str(&format!(
                                    " · 偏离「{}」出装方向 ({:.1})",
                                    lt.name, delta_score
                                ));
                            }
                        }
                    }
                }

                // Reverse Item -> Augment empirical synergy (owned_items -> candidate augment)
                if !owned_item_set.is_empty()
                    && tag_type != CardTagType::Trap
                    && !is_quest_augment
                {
                    if let Some(group) = db
                        .hero_augment_items
                        .get(&state.hero_id)
                        .and_then(|m| m.get(aug_id))
                    {
                        let base_wr = group
                            .baseline
                            .as_ref()
                            .filter(|b| b.games > 0)
                            .map(|b| b.wins as f64 / b.games as f64)
                            .unwrap_or(hero_base_wr);
                        let mut total_weighted_lift = 0.0_f64;
                        let mut top_item_lift = 0.0_f64;
                        let mut top_item_name: Option<String> = None;

                        for entry in &group.items {
                            if entry.games < 30 || !owned_item_set.contains(entry.item.as_str()) {
                                continue;
                            }
                            let ctrl_wr = entry
                                .control
                                .as_ref()
                                .filter(|c| c.games > 0)
                                .map(|c| c.wins as f64 / c.games as f64)
                                .unwrap_or(base_wr);
                            let raw_lift = (entry.wins as f64 / entry.games as f64) - ctrl_wr;
                            let confidence = entry.games as f64 / (entry.games as f64 + 120.0);
                            let weighted = raw_lift * confidence;
                            if weighted > 0.0 {
                                total_weighted_lift += weighted;
                                if weighted > top_item_lift {
                                    top_item_lift = weighted;
                                    top_item_name = Some(entry.name.clone());
                                }
                            }
                        }

                        if total_weighted_lift >= 0.012 {
                            score += (total_weighted_lift * 65.0).min(3.2);
                            if tag_type == CardTagType::Neutral {
                                tag_type = CardTagType::Synergy;
                                badge = "⚔️ 已购装强联动".to_string();
                            }
                            if let Some(ref item_name) = top_item_name {
                                reason.push_str(&format!(" · 契合已出「{item_name}」"));
                            }
                        }
                    }
                }

                let opgg_mayhem_endorsed =
                    opgg_id_set.contains(aug_id.as_str()) || opgg_name_set.contains(aug_meta.name.as_str());
                if opgg_mayhem_endorsed && tag_type != CardTagType::Trap {
                    let opgg_boost = if shrunk_delta < 0.0 {
                        0.0
                    } else {
                        match opgg_tier {
                            1 => 0.55,
                            2 => 0.30,
                            _ => 0.15,
                        }
                    };
                    score += opgg_boost;
                }

                if is_quest_augment {
                    tag_type = CardTagType::Quest;
                    badge = "🎯 任务转化".to_string();
                    score = if score < -1.0 { 0.5 } else { score.min(2.0) };
                    let note = excluded_reason
                        .map(String::as_str)
                        .unwrap_or("任务完成后替换成其他强化，结算存在幸存者偏差");
                    reason = format!("任务转化强化（{note}），按当前局势选择");
                } else if excluded {
                    score -= 50.0;
                    tag_type = CardTagType::Trap;
                    badge = "⚠️ 内部标记/非可选".to_string();
                }

                // Dynamic Heartsteel Augment ("1152" 钢化你心) enemy-melee feasibility adjustment
                if aug_id == "1152" {
                    if let Some(melee_cnt) = effective_enemy_melee_count {
                        let hero_is_melee = is_melee_champion(&state.hero_id) == Some(true);
                        if melee_cnt >= 3 {
                            let bonus = if !hero_is_melee && player_owns_heartsteel {
                                3.5
                            } else {
                                5.5
                            };
                            score += bonus;
                            if tag_type != CardTagType::Pivot {
                                tag_type = CardTagType::Synergy;
                            }
                            badge = format!("🔥 {melee_cnt}近战爽叠");
                            reason = format!("🔥 多近战爽叠 · {reason}");
                        } else if melee_cnt <= 1 && !player_owns_heartsteel {
                            score -= 8.0;
                            tag_type = CardTagType::Trap;
                            badge = "⚠️ 难叠慎选".to_string();
                            reason =
                                format!("⚠️ 对面仅{melee_cnt}近战极难叠满任务 · {reason}");
                        }
                    }
                }

                // Bidirectional Counter System: enemy threat tags + live 2999 scan -> Augment Card Boost
                if tag_type != CardTagType::Trap && !excluded {
                    if active_tank_stack
                        && matches!(aug_id.as_str(), "1195" | "1045" | "1029" | "1225" | "3086")
                    {
                        score += 2.6;
                        if tag_type == CardTagType::Neutral {
                            tag_type = CardTagType::Synergy;
                            badge = "🎯 克制前排巨坦".to_string();
                        }
                        reason.push_str(" · 克制前排巨坦");
                    }
                    if threat_has_heavy_heal
                        && matches!(aug_id.as_str(), "1045" | "1048" | "3086" | "1015")
                    {
                        score += 2.2;
                        if tag_type == CardTagType::Neutral {
                            tag_type = CardTagType::Synergy;
                            badge = "🎯 压制敌方强回血".to_string();
                        }
                        reason.push_str(" · 压制敌方强回血");
                    }
                    if threat_has_dive_burst
                        && matches!(aug_id.as_str(), "1019" | "1063" | "1156")
                    {
                        score += 2.2;
                        if tag_type == CardTagType::Neutral {
                            tag_type = CardTagType::Synergy;
                            badge = "🎯 反制敌方冲脸爆发".to_string();
                        }
                        reason.push_str(" · 反制敌方冲脸爆发");
                    }
                }

                EvaluatedCard {
                    augment_id: aug_id.clone(),
                    name: aug_meta.name.clone(),
                    rarity: aug_meta.rarity,
                    score: (score * 100.0).round() / 100.0,
                    win_rate,
                    delta_vs_hero_base: raw_delta,
                    games,
                    low_sample,
                    excluded,
                    tag_type,
                    badge,
                    reason,
                    matched_track_id,
                    matched_track_name,
                    opgg_mayhem_endorsed,
                    desc: db.augment_desc(aug_id),
                    icon_url: db.augment_icon_url(aug_id),
                }
            })
            .collect();

        let mut sorted_cards = evaluated_cards.clone();
        sorted_cards.sort_by(|a, b| {
            b.score
                .partial_cmp(&a.score)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let best_card = sorted_cards.first();

        // 5. Rarity-Conditional Pool Expected Value (EV) Reroll Signal (with Reroll-Spent Guard)
        let has_good_track_piece = evaluated_cards.iter().any(|c| {
            matches!(c.tag_type, CardTagType::Pivot | CardTagType::Synergy)
                && c.delta_vs_hero_base >= -0.025
        });
        let all_traps =
            !evaluated_cards.is_empty() && evaluated_cards.iter().all(|c| c.tag_type == CardTagType::Trap);
        let reroll_used = state.reroll_count_in_stage > 0;

        let (should_reroll, reroll_advice) = if evaluated_cards.is_empty() {
            (false, "等待局内海克斯发牌...".to_string())
        } else if reroll_used {
            let advice = if let Some(bc) = best_card {
                format!("🎲 本轮骰子已用，建议选「{}」稳住战力", bc.name)
            } else {
                "🎲 本轮骰子已用，请直接锁定最优卡".to_string()
            };
            (false, advice)
        } else if all_traps {
            (true, "当前候选均为冲突/废卡，建议直接刷新".to_string())
        } else if has_good_track_piece {
            let advice = if let Some(bc) = best_card {
                format!("✅ 建议直接拿「{}」({})", bc.name, bc.badge)
            } else {
                "等待局内海克斯发牌...".to_string()
            };
            (false, advice)
        } else {
            let offer_rarity = evaluated_cards[0].rarity;
            let mut pool_excluded: HashSet<String> = state.owned_augments.iter().cloned().collect();
            for aid in &state.offered_augments {
                pool_excluded.insert(aid.clone());
            }
            let pool_ev = pool_expected_shrunk_delta(
                &state.hero_id,
                offer_rarity,
                &pool_excluded,
                state.band,
                db,
            );
            let best_shrunk_delta = evaluated_cards
                .iter()
                .filter(|c| c.tag_type != CardTagType::Trap)
                .map(|c| {
                    if c.games > 0 {
                        (c.games as f64 / (c.games as f64 + bayesian_prior)) * c.delta_vs_hero_base
                    } else {
                        0.0
                    }
                })
                .fold(f64::NEG_INFINITY, f64::max);
            let best_shrunk_delta = if best_shrunk_delta.is_finite() {
                best_shrunk_delta
            } else {
                0.0
            };
            let ev_gain = pool_ev - best_shrunk_delta;
            let do_reroll =
                ev_gain >= 0.012 || (best_shrunk_delta <= -0.008 && ev_gain > 0.0);
            let rarity_zh = match offer_rarity {
                AugmentRarity::Silver => "白银",
                AugmentRarity::Gold => "黄金",
                AugmentRarity::Prismatic => "棱彩",
            };
            let advice = if do_reroll {
                format!("低于{rarity_zh}池均值，刷新期望 +{:.1}% EV", ev_gain * 100.0)
            } else if let Some(bc) = best_card {
                format!("✅ 建议直接拿「{}」({})", bc.name, bc.badge)
            } else {
                "等待局内海克斯发牌...".to_string()
            };
            (do_reroll, advice)
        };

        // 6. Challenger-Grade Role-Aware Enemy CounterTrigger Engine (with Already-Owned Suppression)
        let mut counter_alerts = Vec::new();
        let mut urgent_counter_item_id: Option<String> = None;
        let rules = &db.comp_tracks.global_rules;
        let owned_item_set: HashSet<&str> = state
            .board
            .owned_item_ids
            .iter()
            .map(String::as_str)
            .collect();
        let player_owns_grievous = owned_item_set.iter().any(|id| is_grievous_item(id));

        // 6a. Anti-Heartsteel / HP Stack
        if let Some(hs_rule) = rules
            .counter_triggers
            .iter()
            .find(|r| r.id == "anti_heartsteel_stack")
        {
            let watch_set: HashSet<&str> = if hs_rule.watch_enemy_item_ids.is_empty() {
                ["3084", "3083"].into_iter().collect()
            } else {
                hs_rule
                    .watch_enemy_item_ids
                    .iter()
                    .map(String::as_str)
                    .collect()
            };
            let mut hp_stack_count = 0usize;
            for enemy in &state.board.enemies {
                for item_id in &enemy.items {
                    if watch_set.contains(item_id.as_str()) {
                        hp_stack_count += 1;
                    }
                }
            }
            if hp_stack_count >= 2 || threat_has_tank_stack {
                let raw_injected: Vec<String> = match damage_profile {
                    DamageProfile::Ap => hs_rule.inject_ap_item_ids.clone(),
                    DamageProfile::Tank => {
                        if !hs_rule.inject_tank_item_ids.is_empty() {
                            hs_rule.inject_tank_item_ids.clone()
                        } else {
                            filter_existing_items(&["3075", "6653"], db)
                        }
                    }
                    DamageProfile::Ad => hs_rule.inject_ad_item_ids.clone(),
                };
                let injected: Vec<String> = raw_injected
                    .into_iter()
                    .filter(|id| db.item_metadata.contains_key(id))
                    .collect();
                let already_owned = injected.iter().any(|id| owned_item_set.contains(id.as_str()));
                if !injected.is_empty() && !already_owned {
                    if urgent_counter_item_id.is_none() {
                        urgent_counter_item_id = injected.first().cloned();
                    }
                    let alert_reason = if hp_stack_count >= 2 {
                        format!(
                            "敌方已成型 {hp_stack_count} 件心之钢/狂徒，百分比削血装优先级置顶"
                        )
                    } else {
                        "已标记敌方多前排巨坦，百分比削血与穿甲/法穿装优先级置顶".to_string()
                    };
                    counter_alerts.push(CounterAlert {
                        id: hs_rule.id.clone(),
                        badge: "破钢打坦警报".to_string(),
                        reason: alert_reason,
                        recommended_item_ids: injected,
                    });
                }
            }
        }

        // 6b. Role-Aware Anti-Heal
        if let Some(ah_rule) = rules
            .counter_triggers
            .iter()
            .find(|r| r.id == "anti_heal_urgent")
        {
            if !state.board.ally_has_anti_heal && !player_owns_grievous {
                let healer_count = state
                    .board
                    .enemies
                    .iter()
                    .filter(|e| is_healer_champion(&e.champion_name))
                    .count();
                let has_fed_healer = state
                    .board
                    .enemies
                    .iter()
                    .any(|e| is_healer_champion(&e.champion_name) && e.kills >= 4);
                let sustain_core_count: usize = state
                    .board
                    .enemies
                    .iter()
                    .flat_map(|e| e.items.iter())
                    .filter(|id| is_sustain_core_item(id))
                    .count();

                if has_fed_healer
                    || healer_count >= 2
                    || sustain_core_count >= 2
                    || threat_has_heavy_heal
                {
                    let (injected, urgent_800g) = match damage_profile {
                        DamageProfile::Tank => (filter_existing_items(&["3075", "3076"], db), "3076"),
                        DamageProfile::Ap => (filter_existing_items(&["3165", "3916"], db), "3916"),
                        DamageProfile::Ad => (filter_existing_items(&["3033", "6609", "3123"], db), "3123"),
                    };
                    if !injected.is_empty() {
                        if db.item_metadata.contains_key(urgent_800g) {
                            urgent_counter_item_id = Some(urgent_800g.to_string());
                        } else if let Some(first_ah) = injected.first() {
                            urgent_counter_item_id = Some(first_ah.clone());
                        }
                        counter_alerts.push(CounterAlert {
                            id: ah_rule.id.clone(),
                            badge: "重伤反制刚需警报".to_string(),
                            reason: ah_rule.reason.clone(),
                            recommended_item_ids: injected,
                        });
                    }
                }
            }
        }

        // 6c. Shield-Breaker Alert (`anti_shield_breaker`)
        {
            let shield_champ_count = state
                .board
                .enemies
                .iter()
                .filter(|e| is_shield_champion(&e.champion_name))
                .count();
            let shield_item_count: usize = state
                .board
                .enemies
                .iter()
                .flat_map(|e| e.items.iter())
                .filter(|id| is_shield_core_item(id))
                .count();
            if shield_champ_count >= 2 || shield_item_count >= 2 {
                let injected = match damage_profile {
                    DamageProfile::Ap => filter_existing_items(&["4645"], db),
                    DamageProfile::Ad => filter_existing_items(&["6695"], db),
                    DamageProfile::Tank => Vec::new(),
                };
                let already_owned = injected.iter().any(|id| owned_item_set.contains(id.as_str()));
                if !injected.is_empty() && !already_owned {
                    counter_alerts.push(CounterAlert {
                        id: "anti_shield_breaker".to_string(),
                        badge: "破盾反制警报".to_string(),
                        reason: format!(
                            "敌方高护盾阵容（{}名护盾英雄/{}件护盾装），建议补破盾装克制",
                            shield_champ_count, shield_item_count
                        ),
                        recommended_item_ids: injected,
                    });
                }
            }
        }

        // 6d. Hard-CC Chain Alert (`anti_cc_chain`)
        {
            let cc_champ_count = state
                .board
                .enemies
                .iter()
                .filter(|e| is_hard_cc_champion(&e.champion_name))
                .count();
            if cc_champ_count >= 3 {
                let injected = match damage_profile {
                    DamageProfile::Ad => filter_existing_items(&["3111", "3139"], db),
                    DamageProfile::Ap => filter_existing_items(&["3111", "3157"], db),
                    DamageProfile::Tank => filter_existing_items(&["3111"], db),
                };
                let already_owned = injected.iter().any(|id| owned_item_set.contains(id.as_str()));
                if !injected.is_empty() && !already_owned {
                    counter_alerts.push(CounterAlert {
                        id: "anti_cc_chain".to_string(),
                        badge: "强控链水银警报".to_string(),
                        reason: format!(
                            "敌方存在 {cc_champ_count} 名强控英雄，建议补水银/金身防连控秒杀"
                        ),
                        recommended_item_ids: injected,
                    });
                }
            }
        }

        // 6e. Avoid Heartsteel vs Kite/Poke Comp (`avoid-heartsteel-kite`)
        let should_warn_avoid_heartsteel = swapped_heartsteel_to_warmog
            || (effective_enemy_melee_count.map(|m| m <= 1).unwrap_or(false)
                && hero_defaults_heartsteel
                && !state.board.owned_item_ids.iter().any(|id| id == "3084"));
        if should_warn_avoid_heartsteel {
            if let Some(melee_cnt) = effective_enemy_melee_count {
                counter_alerts.push(CounterAlert {
                    id: "avoid-heartsteel-kite".to_string(),
                    badge: "⚠️ 少近战慎出心之钢".to_string(),
                    reason: format!(
                        "敌方仅 {melee_cnt} 名近战（多长手风筝消耗），心之钢极难蓄力叠层；建议跳过心之钢改出狂徒铠甲(3083)抗消耗保血线"
                    ),
                    recommended_item_ids: vec!["3083".to_string()],
                });
            }
        }

        // 6f. Anti-Dive / Burst Threat Tag Alert (`anti_dive_burst`)
        if threat_has_dive_burst {
            let injected = match damage_profile {
                DamageProfile::Ap => filter_existing_items(&["3157"], db),
                DamageProfile::Ad => filter_existing_items(&["6333", "3026", "6673"], db),
                DamageProfile::Tank => filter_existing_items(&["3143", "3075"], db),
            };
            let already_owned = injected.iter().any(|id| owned_item_set.contains(id.as_str()));
            if !injected.is_empty() && !already_owned {
                counter_alerts.push(CounterAlert {
                    id: "anti_dive_burst".to_string(),
                    badge: "防冲脸保命警报".to_string(),
                    reason: "已标记敌方高爆发冲脸阵容，建议提前补金身/死舞/复活甲防秒杀"
                        .to_string(),
                    recommended_item_ids: injected,
                });
            }
        }

        let late_game_decay_warning = if state.board.game_time_seconds
            > rules.scaling_decay_after_seconds
            && core_item_ids.iter().any(|id| {
                rules.late_game_decay_item_ids.contains(id)
                    && !state.board.owned_item_ids.contains(id)
            }) {
            Some(format!(
                "当前对局已超 {} 分钟，未买心之钢/女神泪建议跳过叠层装直接出即战力！",
                (rules.scaling_decay_after_seconds / 60.0).floor() as u32
            ))
        } else {
            None
        };

        // 7. GrayscreenBrief Shopping Plan (with urgent counter injection + recursive tree deduction)
        let shopping_plan = compute_shopping_plan_with_counter(
            &core_item_ids,
            &state.board.owned_item_ids,
            state.board.current_gold,
            urgent_counter_item_id.as_deref(),
            db,
        );

        let candidate_tracks = if let Some(ref lt) = locked_track {
            vec![lt.clone()]
        } else {
            tracks
                .iter()
                .filter(|t| {
                    evaluated_cards.iter().any(|c| {
                        c.matched_track_id.as_deref() == Some(t.id.as_str())
                            && c.tag_type == CardTagType::Pivot
                    })
                })
                .cloned()
                .collect()
        };

        TacticalPlan {
            hero_id: state.hero_id.clone(),
            hero_name: hero_stat
                .map(|h| h.name.clone())
                .unwrap_or_else(|| format!("英雄 #{}", state.hero_id)),
            hero_title: hero_stat.map(|h| h.title.clone()).unwrap_or_default(),
            hero_base_win_rate: hero_base_wr,
            band: state.band,
            stage: state.stage,
            damage_profile,
            locked_track,
            candidate_tracks,
            recommended_tracks,
            recommended_track_details,
            evaluated_cards,
            best_card_id: best_card.map(|c| c.augment_id.clone()),
            should_reroll,
            reroll_advice,
            core_item_ids,
            core_build_win_rate,
            core_build_pick_rate,
            core_build_source,
            flex_item_ids,
            blocked_item_ids,
            counter_alerts,
            shopping_plan,
            late_game_decay_warning,
            mayhem_profile,
            heartsteel_advice,
            build_phase_label,
            pivot_reforge_hint,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{BoardSnapshot, EnemyPlayerSnapshot};
    use crate::roi::resolve_project_root;

    fn load_db() -> StatsDb {
        let root = resolve_project_root();
        StatsDb::load_from_root(&root).expect("StatsDb must load all 173 heroes and 26 CompTracks")
    }

    #[test]
    fn t02_1_ordinary_hero_default_ordered_build_and_band_switch() {
        let db = load_db();
        assert_eq!(db.heroes_all.len(), 173);
        assert_eq!(db.mayhem_champions.champions.len(), 173);

        let mut st_all = MatchState {
            hero_id: "1".to_string(), // 安妮
            band: StatBand::All,
            ..MatchState::default()
        };
        let plan_all = TacticsEngine::evaluate(&st_all, &db);
        assert_eq!(plan_all.hero_name, "安妮");
        assert_eq!(plan_all.core_item_ids.len(), 3);
        assert_eq!(plan_all.core_build_source, "hero_core");
        assert!(!plan_all.flex_item_ids.is_empty());

        st_all.band = StatBand::Top;
        let plan_top = TacticsEngine::evaluate(&st_all, &db);
        assert!((plan_all.hero_base_win_rate - plan_top.hero_base_win_rate).abs() > 1e-6);
    }

    #[test]
    fn t02_2_pivot_1029_ethereal_weapon_locks_track_and_boosts_round2_synergy() {
        let db = load_db();
        let s0 = MatchState {
            hero_id: "96".to_string(),
            ..MatchState::default()
        };
        let mut s1 = lock_augment(&s0, "1029");
        s1.stage = 2;
        s1.offered_augments = vec!["1225".to_string(), "1037".to_string()];

        let plan = TacticsEngine::evaluate(&s1, &db);
        assert_eq!(
            plan.locked_track.as_ref().map(|t| t.id.as_str()),
            Some("ethereal_on_hit")
        );
        assert_eq!(plan.core_item_ids, vec!["3153", "3124", "3115"]);
        assert!(plan.core_build_win_rate.is_none());

        let syn_card = plan
            .evaluated_cards
            .iter()
            .find(|c| c.augment_id == "1225")
            .expect("1225 card");
        assert_eq!(syn_card.tag_type, CardTagType::Synergy);
    }

    #[test]
    fn t02_3_three_weak_candidates_trigger_reroll_ev_signal() {
        let db = load_db();
        let hero_base = db.heroes_all["1"].win_rate;
        let pivot_set: HashSet<String> = db
            .comp_tracks
            .tracks
            .iter()
            .flat_map(|t| t.pivot_augment_ids.clone())
            .collect();

        let weak_augs: Vec<String> = db.hero_augments_all["1"]
            .iter()
            .filter(|(id, s)| {
                !pivot_set.contains(*id) && s.games >= 3000 && (s.win_rate - hero_base) < -0.02
            })
            .take(3)
            .map(|(id, _)| id.clone())
            .collect();
        assert_eq!(weak_augs.len(), 3);

        let st = MatchState {
            hero_id: "1".to_string(),
            offered_augments: weak_augs,
            ..MatchState::default()
        };
        let plan = TacticsEngine::evaluate(&st, &db);
        assert!(plan.should_reroll);
        assert!(plan.reroll_advice.contains("刷新期望"));
    }

    #[test]
    fn t02_4_back_to_basics_1004_blocks_6696_3118_and_ult_augments() {
        let db = load_db();
        let st = MatchState {
            hero_id: "42".to_string(),
            owned_augments: vec!["1004".to_string()],
            offered_augments: vec!["1349".to_string(), "1088".to_string(), "1058".to_string()],
            ..MatchState::default()
        };
        let plan = TacticsEngine::evaluate(&st, &db);
        assert!(plan.blocked_item_ids.contains(&"6696".to_string()));
        assert!(plan.blocked_item_ids.contains(&"3118".to_string()));
        for ult_aug in ["1349", "1088"] {
            let card = plan
                .evaluated_cards
                .iter()
                .find(|c| c.augment_id == ult_aug)
                .unwrap();
            assert_eq!(card.tag_type, CardTagType::Trap);
        }
    }

    #[test]
    fn t02_5_reroll_40s_delay_stays_same_stage_and_supports_stage_4_to_6() {
        let s0 = MatchState::default();
        let s1 = process_card_offer(
            &s0,
            vec!["1029".to_string(), "1045".to_string(), "1058".to_string()],
            1_000,
        );
        assert_eq!(s1.stage, 1);

        // Player thinks 40s without picking, then rerolls -> MUST stay Stage 1!
        let s2 = process_card_offer(
            &s1,
            vec!["1004".to_string(), "1015".to_string(), "1134".to_string()],
            41_000,
        );
        assert_eq!(s2.stage, 1);
        assert_eq!(s2.reroll_count_in_stage, 1);

        // Player picks 1004, then next offer advances to Stage 2
        let s3 = lock_augment(&s2, "1004");
        let s4 = process_card_offer(
            &s3,
            vec!["1048".to_string(), "1156".to_string(), "3086".to_string()],
            100_000,
        );
        assert_eq!(s4.stage, 2);
        assert_eq!(s4.reroll_count_in_stage, 0);

        // Advance through Stage 3 to Stage 4
        let s5 = lock_augment(&s4, "1048");
        let s6 = process_card_offer(&s5, vec!["1129".to_string()], 200_000);
        assert_eq!(s6.stage, 3);
        let s7 = lock_augment(&s6, "1129");
        let s8 = process_card_offer(&s7, vec!["1068".to_string()], 300_000);
        assert_eq!(s8.stage, 4);
    }

    #[test]
    fn t02_6_grayscreen_1650g_greedy_components_and_enemy_counter_triggers() {
        let db = load_db();
        let st = MatchState {
            hero_id: "96".to_string(),
            owned_augments: vec!["1029".to_string()],
            board: BoardSnapshot {
                hero_id: "96".to_string(),
                is_dead: true,
                respawn_timer: 18.0,
                current_gold: 1650.0,
                game_time_seconds: 540.0,
                owned_item_ids: vec!["1043".to_string()], // already owns 反曲之弓 (700g)
                ally_has_anti_heal: false,
                enemies: vec![
                    EnemyPlayerSnapshot {
                        champion_name: "暗裔剑魔".to_string(),
                        kills: 8,
                        items: vec!["3084".to_string()],
                    },
                    EnemyPlayerSnapshot {
                        champion_name: "祖安狂人".to_string(),
                        kills: 5,
                        items: vec!["3084".to_string()],
                    },
                ],
                enemy_melee_override: None,
                enemy_threat_tags: Vec::new(),
            },
            ..MatchState::default()
        };
        let plan = TacticsEngine::evaluate(&st, &db);
        assert_eq!(plan.shopping_plan.target_item_id.as_deref(), Some("3153"));
        let buy_ids: Vec<&str> = plan
            .shopping_plan
            .recommended_buys
            .iter()
            .map(|c| c.id.as_str())
            .collect();
        // Urgent 800g anti-heal (3123) is injected into recommended_buys alongside core components!
        assert!(buy_ids.contains(&"3123"));
        assert!(!buy_ids.contains(&"1043"));
        assert!(plan.shopping_plan.urgent_counter_item.is_some());

        let alert_ids: Vec<&str> = plan.counter_alerts.iter().map(|a| a.id.as_str()).collect();
        assert!(alert_ids.contains(&"anti_heartsteel_stack"));
        assert!(alert_ids.contains(&"anti_heal_urgent"));
    }

    #[test]
    fn t02_7_auto_lock_augment_and_reroll_rollback() {
        let s0 = MatchState::default();
        let s1 = process_card_offer(
            &s0,
            vec!["1029".to_string(), "1134".to_string(), "1037".to_string()],
            1_000,
        );
        let s2 = auto_lock_augment(&s1, "1029");
        assert_eq!(s2.owned_augments, vec!["1029"]);

        // Reroll 1.5s later rolls back provisional 1029
        let s3 = process_card_offer(
            &s2,
            vec!["3086".to_string(), "1045".to_string(), "1058".to_string()],
            2_500,
        );
        assert!(s3.owned_augments.is_empty());
        assert_eq!(s3.stage, 1);

        // Real pick 3086 survives when Stage 2 arrives 47.5s later (past 45s reroll window)
        let s4 = auto_lock_augment(&s3, "3086");
        let s5 = process_card_offer(
            &s4,
            vec!["1129".to_string(), "1068".to_string(), "1388".to_string()],
            50_000,
        );
        assert_eq!(s5.owned_augments, vec!["3086"]);
        assert_eq!(s5.stage, 2);
    }

    #[test]
    fn t02_8_recursive_second_tier_long_sword_deduction_for_botrk() {
        let db = load_db();
        // 3153 BotRK (3200g) contains 1053 Vamp Scepter (900g), which contains 1036 Long Sword (350g).
        let base = compute_shopping_plan(&["3153".to_string()], &[], 1000.0, &db);
        let with_ls =
            compute_shopping_plan(&["3153".to_string()], &["1036".to_string()], 1000.0, &db);
        assert_eq!(
            base.remaining_gold_to_finish - with_ls.remaining_gold_to_finish,
            350
        );
        assert!(with_ls
            .deducted_owned_components
            .iter()
            .any(|c| c.id == "1036"));
    }

    #[test]
    fn t02_9_top_band_adaptive_prior_preserves_high_wr_signal() {
        let db = load_db();
        let hero_base_top = db.heroes_top["96"].win_rate;
        let top_good = db.hero_augments_top["96"]
            .iter()
            .find(|(_, s)| s.games >= 300 && s.games <= 1200 && (s.win_rate - hero_base_top) >= 0.03)
            .map(|(id, _)| id.clone())
            .expect("Kog'Maw Top 5% should have a mid-sample high-WR augment");

        let st = MatchState {
            hero_id: "96".to_string(),
            band: StatBand::Top,
            offered_augments: vec![top_good.clone()],
            ..MatchState::default()
        };
        let plan = TacticsEngine::evaluate(&st, &db);
        let card = &plan.evaluated_cards[0];
        assert!(!card.low_sample);
        assert!(card.score >= 1.5, "Top 5% prior=250 should preserve strong WR signal, got {}", card.score);
    }

    #[test]
    fn t02_10_quest_augment_1337_not_penalized_minus_50() {
        let db = load_db();
        let st = MatchState {
            hero_id: "96".to_string(),
            offered_augments: vec!["1337".to_string(), "3176".to_string()],
            ..MatchState::default()
        };
        let plan = TacticsEngine::evaluate(&st, &db);
        let c1337 = plan
            .evaluated_cards
            .iter()
            .find(|c| c.augment_id == "1337")
            .unwrap();
        assert_eq!(c1337.tag_type, CardTagType::Quest);
        assert!(c1337.score > -5.0, "1337 must NOT receive -50 penalty");

        let c3176 = plan
            .evaluated_cards
            .iter()
            .find(|c| c.augment_id == "3176")
            .unwrap();
        assert_eq!(c3176.tag_type, CardTagType::Trap);
        assert!(c3176.score <= -40.0);
    }

    #[test]
    fn t02_11_anti_heal_ignores_0_10_soraka_but_triggers_on_5_1_soraka() {
        let db = load_db();
        let st_cold = MatchState {
            hero_id: "96".to_string(),
            board: BoardSnapshot {
                hero_id: "96".to_string(),
                current_gold: 1000.0,
                ally_has_anti_heal: false,
                enemies: vec![EnemyPlayerSnapshot {
                    champion_name: "索拉卡".to_string(),
                    kills: 0,
                    items: vec![],
                }],
                ..BoardSnapshot::default()
            },
            ..MatchState::default()
        };
        let plan_cold = TacticsEngine::evaluate(&st_cold, &db);
        assert!(!plan_cold
            .counter_alerts
            .iter()
            .any(|a| a.id == "anti_heal_urgent"));

        let st_fed = MatchState {
            hero_id: "96".to_string(),
            board: BoardSnapshot {
                hero_id: "96".to_string(),
                current_gold: 1000.0,
                ally_has_anti_heal: false,
                enemies: vec![EnemyPlayerSnapshot {
                    champion_name: "索拉卡".to_string(),
                    kills: 5,
                    items: vec![],
                }],
                ..BoardSnapshot::default()
            },
            ..MatchState::default()
        };
        let plan_fed = TacticsEngine::evaluate(&st_fed, &db);
        assert!(plan_fed
            .counter_alerts
            .iter()
            .any(|a| a.id == "anti_heal_urgent"));
        assert!(plan_fed
            .shopping_plan
            .recommended_buys
            .iter()
            .any(|b| b.id == "3123" || b.id == "3916" || b.id == "3076"));
    }

    #[test]
    fn t02_11_reroll_spent_guard_suppresses_should_reroll() {
        let db = load_db();
        let hero_base = db.heroes_all["1"].win_rate;
        let pivot_set: HashSet<String> = db
            .comp_tracks
            .tracks
            .iter()
            .flat_map(|t| t.pivot_augment_ids.clone())
            .collect();
        let weak_cards: Vec<String> = db.hero_augments_all["1"]
            .iter()
            .filter(|(id, s)| {
                !pivot_set.contains(*id) && s.games >= 3000 && (s.win_rate - hero_base) < -0.02
            })
            .take(3)
            .map(|(id, _)| id.clone())
            .collect();
        assert_eq!(weak_cards.len(), 3);

        let fresh = process_card_offer_with_flag(
            &MatchState {
                hero_id: "1".to_string(),
                ..MatchState::default()
            },
            weak_cards.clone(),
            10_000,
            false,
        );
        assert_eq!(fresh.reroll_count_in_stage, 0);
        let plan_fresh = TacticsEngine::evaluate(&fresh, &db);
        assert!(plan_fresh.should_reroll, "fresh weak hand should suggest reroll");
        assert!(!plan_fresh.reroll_advice.contains("建议摇骰子"));

        // After player spends their reroll in this stage (`explicit_reroll: true`)
        let rerolled = process_card_offer_with_flag(&fresh, weak_cards, 12_000, true);
        assert_eq!(rerolled.reroll_count_in_stage, 1);
        let plan_rerolled = TacticsEngine::evaluate(&rerolled, &db);
        assert!(
            !plan_rerolled.should_reroll,
            "spent reroll must suppress should_reroll"
        );
        assert!(plan_rerolled.reroll_advice.contains("本轮骰子已用"));
    }

    #[test]
    fn t02_12_challenger_counter_engine_tank_anti_heal_shield_cc_and_owned_suppression() {
        let db = load_db();

        // 1. Tank (Dr. Mundo = 36) vs fed healer -> recommends 3075 (Thornmail)
        let st_tank = MatchState {
            hero_id: "36".to_string(),
            board: BoardSnapshot {
                hero_id: "36".to_string(),
                current_gold: 1200.0,
                ally_has_anti_heal: false,
                enemies: vec![EnemyPlayerSnapshot {
                    champion_name: "索拉卡".to_string(),
                    kills: 6,
                    items: vec![],
                }],
                ..BoardSnapshot::default()
            },
            ..MatchState::default()
        };
        let plan_tank = TacticsEngine::evaluate(&st_tank, &db);
        let ah_alert = plan_tank
            .counter_alerts
            .iter()
            .find(|a| a.id == "anti_heal_urgent")
            .expect("tank should get anti_heal_urgent");
        assert_eq!(ah_alert.recommended_item_ids.first().map(String::as_str), Some("3075"));

        // 2. Already-Owned Suppression: owning 3076 (Bramble Vest) suppresses anti_heal_urgent
        let mut st_tank_owned = st_tank.clone();
        st_tank_owned.board.owned_item_ids = vec!["3076".to_string()];
        let plan_tank_owned = TacticsEngine::evaluate(&st_tank_owned, &db);
        assert!(
            !plan_tank_owned
                .counter_alerts
                .iter()
                .any(|a| a.id == "anti_heal_urgent"),
            "owning 3076 should suppress anti_heal_urgent"
        );

        // 3. Shield-Breaker (AD Caitlyn = 51 -> 6695 Serpent's Fang; AP Lux = 99 -> 4645 Shadowflame)
        let shield_enemies = vec![
            EnemyPlayerSnapshot {
                champion_name: "璐璐".to_string(),
                kills: 1,
                items: vec!["3190".to_string()],
            },
            EnemyPlayerSnapshot {
                champion_name: "卡尔玛".to_string(),
                kills: 1,
                items: vec!["3107".to_string()],
            },
        ];
        let st_ad_shield = MatchState {
            hero_id: "51".to_string(),
            board: BoardSnapshot {
                hero_id: "51".to_string(),
                enemies: shield_enemies.clone(),
                ..BoardSnapshot::default()
            },
            ..MatchState::default()
        };
        let plan_ad_shield = TacticsEngine::evaluate(&st_ad_shield, &db);
        let sb_ad = plan_ad_shield
            .counter_alerts
            .iter()
            .find(|a| a.id == "anti_shield_breaker")
            .expect("AD should get anti_shield_breaker");
        assert_eq!(sb_ad.recommended_item_ids, vec!["6695"]);

        // Already owning 6695 suppresses anti_shield_breaker
        let mut st_ad_shield_owned = st_ad_shield.clone();
        st_ad_shield_owned.board.owned_item_ids = vec!["6695".to_string()];
        assert!(!TacticsEngine::evaluate(&st_ad_shield_owned, &db)
            .counter_alerts
            .iter()
            .any(|a| a.id == "anti_shield_breaker"));

        let st_ap_shield = MatchState {
            hero_id: "99".to_string(),
            board: BoardSnapshot {
                hero_id: "99".to_string(),
                enemies: shield_enemies,
                ..BoardSnapshot::default()
            },
            ..MatchState::default()
        };
        let plan_ap_shield = TacticsEngine::evaluate(&st_ap_shield, &db);
        let sb_ap = plan_ap_shield
            .counter_alerts
            .iter()
            .find(|a| a.id == "anti_shield_breaker")
            .expect("AP should get anti_shield_breaker");
        assert_eq!(sb_ap.recommended_item_ids, vec!["4645"]);

        // 4. Hard-CC Chain (>= 3 hard-CC enemies) -> 3111 / 3139 for AD
        let st_cc = MatchState {
            hero_id: "96".to_string(),
            board: BoardSnapshot {
                hero_id: "96".to_string(),
                enemies: vec![
                    EnemyPlayerSnapshot {
                        champion_name: "蕾欧娜".to_string(),
                        kills: 0,
                        items: vec![],
                    },
                    EnemyPlayerSnapshot {
                        champion_name: "诺提勒斯".to_string(),
                        kills: 0,
                        items: vec![],
                    },
                    EnemyPlayerSnapshot {
                        champion_name: "阿木木".to_string(),
                        kills: 0,
                        items: vec![],
                    },
                ],
                ..BoardSnapshot::default()
            },
            ..MatchState::default()
        };
        let plan_cc = TacticsEngine::evaluate(&st_cc, &db);
        let cc_alert = plan_cc
            .counter_alerts
            .iter()
            .find(|a| a.id == "anti_cc_chain")
            .expect("3 hard-CC enemies should trigger anti_cc_chain");
        assert!(cc_alert.recommended_item_ids.contains(&"3111".to_string()));
    }

    #[test]
    fn t02_13_reverse_owned_items_boost_synergistic_candidate_augment() {
        let db = load_db();
        // Find a real (hero_id, aug_id, item_id) triple in hero_augment_items with strong positive lift (>= 0.012)
        let mut found: Option<(String, String, String, String)> = None;
        for (hero_id, aug_map) in &db.hero_augment_items {
            for (aug_id, group) in aug_map {
                if db.meta.excluded_augments.contains_key(aug_id) {
                    continue;
                }
                let base_wr = group
                    .baseline
                    .as_ref()
                    .filter(|b| b.games > 0)
                    .map(|b| b.wins as f64 / b.games as f64)
                    .unwrap_or(0.5);
                for entry in &group.items {
                    if entry.games < 30 {
                        continue;
                    }
                    let ctrl_wr = entry
                        .control
                        .as_ref()
                        .filter(|c| c.games > 0)
                        .map(|c| c.wins as f64 / c.games as f64)
                        .unwrap_or(base_wr);
                    let raw_lift = (entry.wins as f64 / entry.games as f64) - ctrl_wr;
                    let conf = entry.games as f64 / (entry.games as f64 + 120.0);
                    if raw_lift * conf >= 0.015 {
                        found = Some((
                            hero_id.clone(),
                            aug_id.clone(),
                            entry.item.clone(),
                            entry.name.clone(),
                        ));
                        break;
                    }
                }
                if found.is_some() {
                    break;
                }
            }
            if found.is_some() {
                break;
            }
        }
        let (hero_id, aug_id, item_id, item_name) =
            found.expect("hero_augment_items should contain at least one positive-lift pair");

        let st_bare = MatchState {
            hero_id: hero_id.clone(),
            offered_augments: vec![aug_id.clone()],
            board: BoardSnapshot {
                hero_id: hero_id.clone(),
                owned_item_ids: vec![],
                ..BoardSnapshot::default()
            },
            ..MatchState::default()
        };
        let st_with_item = MatchState {
            hero_id: hero_id.clone(),
            offered_augments: vec![aug_id.clone()],
            board: BoardSnapshot {
                hero_id,
                owned_item_ids: vec![item_id],
                ..BoardSnapshot::default()
            },
            ..MatchState::default()
        };

        let bare_card = &TacticsEngine::evaluate(&st_bare, &db).evaluated_cards[0];
        let boosted_card = &TacticsEngine::evaluate(&st_with_item, &db).evaluated_cards[0];
        assert!(
            boosted_card.score > bare_card.score + 0.5,
            "Owning synergistic item `{item_name}` should boost candidate augment score (bare={}, boosted={})",
            bare_card.score,
            boosted_card.score
        );
        assert!(
            boosted_card.reason.contains(&format!("契合已出「{item_name}」")),
            "Reason should cite owned item synergy: {}",
            boosted_card.reason
        );
    }

    #[test]
    fn t02_14_is_melee_champion_covers_all_173_heroes_cn_en_and_ids() {
        let db = load_db();
        for (id, stat) in &db.heroes_all {
            assert!(
                is_melee_champion(id).is_some(),
                "Hero ID `{id}` ({}) must be classified",
                stat.name
            );
            assert!(
                is_melee_champion(&stat.name).is_some(),
                "Hero CN name `{}` (ID {id}) must be classified",
                stat.name
            );
            assert!(
                is_melee_champion(&stat.title).is_some(),
                "Hero CN title `{}` (ID {id}) must be classified",
                stat.title
            );
        }

        for melee in [
            "盖伦", "德莱厄斯", "塞恩", "赛恩", "瑟提", "阿木木", "劫", "盲僧", "Garen", "Sett",
            "86", "122",
        ] {
            assert_eq!(
                is_melee_champion(melee),
                Some(true),
                "`{melee}` should be Melee"
            );
        }
        for ranged in [
            "泽拉斯", "伊泽瑞尔", "艾希", "拉克丝", "吉格斯", "维克兹", "凯特琳", "Xerath",
            "Ezreal", "101", "81",
        ] {
            assert_eq!(
                is_melee_champion(ranged),
                Some(false),
                "`{ranged}` should be Ranged"
            );
        }
        assert_eq!(is_melee_champion(""), None);
    }

    #[test]
    fn t02_15_heartsteel_advisor_dynamic_impact_and_unknown_baseline() {
        let db = load_db();
        // Use Sion ("14") who builds Heartsteel ("3084") in core build
        let base_state = MatchState {
            hero_id: "14".to_string(),
            offered_augments: vec!["1152".to_string(), "1045".to_string(), "1058".to_string()],
            board: BoardSnapshot {
                hero_id: "14".to_string(),
                ..BoardSnapshot::default()
            },
            ..MatchState::default()
        };

        // 1. Unknown baseline (enemies empty, override None)
        let plan_unknown = TacticsEngine::evaluate(&base_state, &db);
        assert_eq!(plan_unknown.heartsteel_advice.verdict, "unknown");
        assert_eq!(plan_unknown.heartsteel_advice.source, "none");
        assert_eq!(plan_unknown.heartsteel_advice.enemy_melee_count, None);
        let base_1152 = plan_unknown
            .evaluated_cards
            .iter()
            .find(|c| c.augment_id == "1152")
            .expect("1152 card");

        // 2. 0 melee -> trap_avoid, 1152 penalized, 3084 swapped to 3083 + CounterAlert
        let mut st_zero = base_state.clone();
        st_zero.board.enemy_melee_override = Some(0);
        // Ensure core build has 3084 via tank track if needed; check Sion's default or select heartsteel track
        if !plan_unknown.core_item_ids.iter().any(|id| id == "3084") {
            st_zero.selected_track_id = db
                .comp_tracks
                .tracks
                .iter()
                .find(|t| t.core_item_ids.iter().any(|id| id == "3084"))
                .map(|t| t.id.clone());
        }
        let plan_zero = TacticsEngine::evaluate(&st_zero, &db);
        assert_eq!(plan_zero.heartsteel_advice.verdict, "trap_avoid");
        assert_eq!(plan_zero.heartsteel_advice.source, "manual");
        assert_eq!(plan_zero.heartsteel_advice.enemy_melee_count, Some(0));
        let zero_1152 = plan_zero
            .evaluated_cards
            .iter()
            .find(|c| c.augment_id == "1152")
            .expect("1152 card");
        assert!(zero_1152.score < base_1152.score - 5.0);
        assert_eq!(zero_1152.tag_type, CardTagType::Trap);
        assert_eq!(zero_1152.badge, "⚠️ 难叠慎选");
        assert!(!plan_zero.core_item_ids.iter().any(|id| id == "3084"));
        assert!(plan_zero
            .counter_alerts
            .iter()
            .any(|a| a.id == "avoid-heartsteel-kite"));

        // 3. 4 melee -> strong_buy, 1152 boosted
        let mut st_four = base_state.clone();
        st_four.board.enemy_melee_override = Some(4);
        let plan_four = TacticsEngine::evaluate(&st_four, &db);
        assert_eq!(plan_four.heartsteel_advice.verdict, "strong_buy");
        assert_eq!(plan_four.heartsteel_advice.enemy_melee_count, Some(4));
        let four_1152 = plan_four
            .evaluated_cards
            .iter()
            .find(|c| c.augment_id == "1152")
            .expect("1152 card");
        assert!(four_1152.score > base_1152.score + 4.0);
        assert!(four_1152.reason.starts_with("🔥 多近战爽叠 · "));
    }

    #[test]
    fn corki_never_auto_locks_draw_your_sword_or_heartsteel_without_owning_1134() {
        let db = load_db();
        let firefox_id = db
            .augments
            .iter()
            .find(|(_, a)| a.name == "火狐")
            .map(|(id, _)| id.clone())
            .unwrap_or_else(|| "1416".to_string());

        let state = MatchState {
            hero_id: "42".to_string(),
            band: StatBand::All,
            stage: 2,
            owned_augments: vec![firefox_id.clone()],
            selected_track_id: None,
            ..MatchState::default()
        };
        let plan = TacticsEngine::evaluate(&state, &db);
        assert_ne!(
            plan.locked_track.as_ref().map(|t| t.id.as_str()),
            Some("draw_your_sword_melee"),
            "Corki must NEVER auto-lock draw_your_sword_melee without owning 1134"
        );
        assert!(
            !plan.core_item_ids.iter().any(|id| id == "3084"),
            "Corki must NOT be recommended Heartsteel (3084) without owning 1134"
        );

        let mut state_with_1134 = state;
        state_with_1134.owned_augments.push("1134".to_string());
        let plan_with_1134 = TacticsEngine::evaluate(&state_with_1134, &db);
        assert_eq!(
            plan_with_1134.locked_track.as_ref().map(|t| t.id.as_str()),
            Some("draw_your_sword_melee"),
            "Once Corki acquires 1134 (亮出你的剑), draw_your_sword_melee must auto-lock"
        );
    }

    #[test]
    fn is_melee_champion_handles_raw_champion_name_prefix() {
        assert_eq!(
            is_melee_champion("game_character_displayname_Corki"),
            Some(false)
        );
        assert_eq!(
            is_melee_champion("game_character_displayname_Darius"),
            Some(true)
        );
    }

    #[test]
    fn lock_augment_evicts_provisional_auto_lock_without_dual_lock() {
        let db = load_db();
        let firefox_id = db
            .augments
            .iter()
            .find(|(_, a)| a.name == "火狐")
            .map(|(id, _)| id.clone())
            .expect("火狐 augment exists in stats db");
        assert_ne!(firefox_id, "1416");

        let s0 = MatchState::default();
        let s1 = process_card_offer(
            &s0,
            vec!["1416".to_string(), firefox_id.clone(), "1029".to_string()],
            1_000,
        );
        let s2 = auto_lock_augment(&s1, "1416");
        assert_eq!(s2.owned_augments, vec!["1416"]);
        assert_eq!(s2.provisional_auto_lock_id.as_deref(), Some("1416"));

        let s3 = lock_augment(&s2, &firefox_id);
        assert_eq!(
            s3.owned_augments,
            vec![firefox_id],
            "Manual lock_augment must evict provisional 1416 instead of dual-locking"
        );
        assert!(s3.provisional_auto_lock_id.is_none());
        assert!(s3.stage_manually_locked);
    }

    #[test]
    fn squishy_carries_with_apex_inventor_do_not_leak_pure_tank_items() {
        let db = load_db();
        for (hero_id, hero_label) in [("99", "Lux"), ("42", "Corki")] {
            let state = MatchState {
                hero_id: hero_id.to_string(),
                band: StatBand::All,
                stage: 2,
                owned_augments: vec!["1002".to_string()], // 尖端发明家
                selected_track_id: None,
                ..MatchState::default()
            };
            let plan = TacticsEngine::evaluate(&state, &db);
            assert_eq!(
                plan.core_item_ids.len(),
                3,
                "{hero_label} owning 1002 should still receive 3 compatible core items"
            );
            assert!(
                !plan.core_item_ids.iter().any(|id| id == "3084" || id == "2502"),
                "{hero_label} owning 1002 must NOT leak Heartsteel (3084) or Unending Despair (2502), got {:?}",
                plan.core_item_ids
            );
        }
    }

    #[test]
    fn back_to_basics_1004_with_malignance_3118_emits_pivot_reforge_conflict_hint() {
        let db = load_db();
        let state = MatchState {
            hero_id: "99".to_string(), // 拉克丝
            stage: 3,
            owned_augments: vec!["1004".to_string()], // 回归基本功
            board: BoardSnapshot {
                hero_id: "99".to_string(),
                owned_item_ids: vec!["3118".to_string()], // 残疫
                ..BoardSnapshot::default()
            },
            ..MatchState::default()
        };
        let plan = TacticsEngine::evaluate(&state, &db);
        let hint = plan
            .pivot_reforge_hint
            .as_deref()
            .expect("1004 + 3118 must emit pivot_reforge_hint");
        assert!(
            hint.contains("回归基本功") && hint.contains("机制冲突"),
            "Unexpected conflict hint: {hint}"
        );
    }

    #[test]
    fn tahm_kench_2102_pressure_cooker_s1_synergy_and_tank_flex_purity() {
        let db = load_db();
        let state = MatchState {
            hero_id: "223".to_string(), // 塔姆 Tahm Kench
            band: StatBand::All,
            stage: 1,
            owned_augments: vec!["2102".to_string()], // 高压锅
            selected_track_id: None,
            ..MatchState::default()
        };
        let plan = TacticsEngine::evaluate(&state, &db);
        assert!(
            !plan.core_item_ids.iter().any(|id| id == "3087")
                && !plan.flex_item_ids.iter().any(|id| id == "3087"),
            "Tank hero 223 must NEVER get Statikk Shiv (3087) in core ({:?}) or flex ({:?})",
            plan.core_item_ids,
            plan.flex_item_ids
        );
        assert!(
            plan.core_item_ids
                .iter()
                .any(|id| matches!(id.as_str(), "6664" | "3068" | "2502")),
            "Tahm Kench with 2102 (高压锅) must include a burn/aura tank item (6664/3068/2502) in core_item_ids: {:?}",
            plan.core_item_ids
        );
        assert!(
            plan.build_phase_label.contains("高压锅"),
            "build_phase_label should cite 高压锅, got: {}",
            plan.build_phase_label
        );
    }

    #[test]
    fn grayscreen_brief_subtracts_current_cash_from_remaining_gold_to_finish() {
        let db = load_db();
        // 3084 Heartsteel is 3000g; with 1954g cash and 0 components, remaining_gold_to_finish == 1046.
        let brief = compute_shopping_plan(&["3084".to_string()], &[], 1954.0, &db);
        assert_eq!(brief.target_item_total, 3000);
        assert_eq!(brief.remaining_gold_to_finish, 1046);
        assert!(!brief.can_complete_now);
    }

    #[test]
    fn stage_advances_s1_to_s4_after_offer_dismissed_even_with_zero_auto_picks() {
        let db = load_db();
        let mut state = MatchState {
            hero_id: "99".to_string(),
            ..MatchState::default()
        };

        let offers = [
            (1_000u64, vec!["1002".to_string(), "1029".to_string(), "1037".to_string()]),
            (5_000u64, vec!["1004".to_string(), "1134".to_string(), "1416".to_string()]),
            (25_000u64, vec!["2102".to_string(), "1046".to_string(), "1308".to_string()]),
            (45_000u64, vec!["1061".to_string(), "2018".to_string(), "1002".to_string()]),
        ];

        for (idx, (ts_ms, cards)) in offers.into_iter().enumerate() {
            let expected_stage = (idx + 1) as u8;
            state = process_card_offer(&state, cards, ts_ms);
            assert_eq!(
                state.stage, expected_stage,
                "Stage must advance cleanly to S{expected_stage} even when owned_augments is empty"
            );
            assert!(state.owned_augments.is_empty());
            let plan = TacticsEngine::evaluate(&state, &db);
            assert_eq!(
                plan.evaluated_cards.len(),
                3,
                "S{expected_stage} must evaluate all 3 offered augments"
            );
            // Simulate OfferDismissed without CardAutoPicked recording an owned augment
            state.offered_augments.clear();
        }
    }

    #[test]
    fn viktor_112_augment_mechanic_item_synergies_and_back_to_basics_exclusion() {
        let db = load_db();

        // 1) 尤里卡 (1030) -> promotes high-AP core (3089/2503/6655) and cites 尤里卡
        let eureka_plan = TacticsEngine::evaluate(
            &MatchState {
                hero_id: "112".to_string(),
                stage: 1,
                owned_augments: vec!["1030".to_string()],
                ..MatchState::default()
            },
            &db,
        );
        assert!(
            eureka_plan
                .core_item_ids
                .iter()
                .any(|id| matches!(id.as_str(), "3089" | "2503" | "6655")),
            "Viktor + 尤里卡 must promote high-AP core (3089/2503/6655), got {:?}",
            eureka_plan.core_item_ids
        );
        assert!(
            eureka_plan.build_phase_label.contains("尤里卡"),
            "build_phase_label should mention 尤里卡, got: {}",
            eureka_plan.build_phase_label
        );

        // 2) 升级：中娅 (1318) -> core_item_ids contains 3157 and cites 升级：中娅
        let zhonya_plan = TacticsEngine::evaluate(
            &MatchState {
                hero_id: "112".to_string(),
                stage: 1,
                owned_augments: vec!["1318".to_string()],
                ..MatchState::default()
            },
            &db,
        );
        assert!(
            zhonya_plan.core_item_ids.iter().any(|id| id == "3157"),
            "Viktor + 升级：中娅 must include 3157 in core_item_ids, got {:?}",
            zhonya_plan.core_item_ids
        );
        assert!(
            zhonya_plan.build_phase_label.contains("升级：中娅"),
            "build_phase_label should mention 升级：中娅, got: {}",
            zhonya_plan.build_phase_label
        );

        // 3) 双生火焰 (1415) -> core_item_ids contains both 2503 and 6653
        let twin_flame_plan = TacticsEngine::evaluate(
            &MatchState {
                hero_id: "112".to_string(),
                stage: 1,
                owned_augments: vec!["1415".to_string()],
                ..MatchState::default()
            },
            &db,
        );
        assert!(
            twin_flame_plan.core_item_ids.iter().any(|id| id == "2503")
                && twin_flame_plan.core_item_ids.iter().any(|id| id == "6653"),
            "Viktor + 双生火焰 must include 2503 and 6653 in core_item_ids, got {:?}",
            twin_flame_plan.core_item_ids
        );

        // 4) 回归基本功 (1004) -> NEVER recommend 3118 in core, flex, or shopping_plan.target_item_id
        let btb_plan = TacticsEngine::evaluate(
            &MatchState {
                hero_id: "112".to_string(),
                stage: 1,
                owned_augments: vec!["1004".to_string()],
                ..MatchState::default()
            },
            &db,
        );
        assert!(
            !btb_plan.core_item_ids.iter().any(|id| id == "3118")
                && !btb_plan.flex_item_ids.iter().any(|id| id == "3118")
                && btb_plan.shopping_plan.target_item_id.as_deref() != Some("3118"),
            "Viktor + 回归基本功 must NEVER recommend 3118 (core={:?}, flex={:?}, next={:?})",
            btb_plan.core_item_ids,
            btb_plan.flex_item_ids,
            btb_plan.shopping_plan.target_item_id
        );

        // 5) 终极不可阻挡 (1112) -> promotes 3118 for Viktor
        let ult_plan = TacticsEngine::evaluate(
            &MatchState {
                hero_id: "112".to_string(),
                stage: 1,
                owned_augments: vec!["1112".to_string()],
                ..MatchState::default()
            },
            &db,
        );
        assert!(
            ult_plan.core_item_ids.iter().any(|id| id == "3118"),
            "Viktor + 终极不可阻挡 must promote 3118 in core_item_ids, got {:?}",
            ult_plan.core_item_ids
        );
    }

    #[test]
    fn augment_picks_genuinely_shift_builds_across_238_augments() {
        let db = load_db();
        let all_aug_ids: Vec<String> = db.augments.keys().cloned().collect();
        assert!(
            all_aug_ids.len() >= 230,
            "expected ~238 augments, got {}",
            all_aug_ids.len()
        );

        let heroes = [
            ("112", "Viktor"),
            ("222", "Jinx"),
            ("81", "Ezreal"),
            ("238", "Zed"),
            ("223", "Tahm Kench"),
        ];

        for (hero_id, hero_name) in heroes {
            let base = TacticsEngine::evaluate(
                &MatchState {
                    hero_id: hero_id.to_string(),
                    stage: 1,
                    ..MatchState::default()
                },
                &db,
            );
            let hero_profile = infer_damage_profile(&base.core_item_ids, &db);

            let mut shifted_count = 0usize;
            let mut next_buy_shifted_count = 0usize;
            let mut label_cited_count = 0usize;

            for aug_id in &all_aug_ids {
                let plan = TacticsEngine::evaluate(
                    &MatchState {
                        hero_id: hero_id.to_string(),
                        stage: 1,
                        owned_augments: vec![aug_id.clone()],
                        ..MatchState::default()
                    },
                    &db,
                );
                let aug_name = db
                    .augments
                    .get(aug_id)
                    .map(|m| m.name.as_str())
                    .unwrap_or(aug_id.as_str());

                if plan.build_phase_label.contains(aug_name) {
                    label_cited_count += 1;
                }

                let changed = plan.core_item_ids != base.core_item_ids
                    || plan.shopping_plan.target_item_id != base.shopping_plan.target_item_id
                    || plan.flex_item_ids != base.flex_item_ids;
                if changed {
                    shifted_count += 1;
                }
                if plan.shopping_plan.target_item_id != base.shopping_plan.target_item_id {
                    next_buy_shifted_count += 1;
                }

                // Strict compatibility check for every recommended core item
                for item_id in &plan.core_item_ids {
                    assert!(
                        db.item_metadata.contains_key(item_id),
                        "{hero_name} + {aug_name}({aug_id}) recommended unknown item {item_id}"
                    );
                    if hero_profile == DamageProfile::Tank {
                        assert_ne!(
                            item_id, "3087",
                            "{hero_name} (Tank) + {aug_name}({aug_id}) must NEVER recommend 3087"
                        );
                    }
                }
            }

            let shift_pct = (shifted_count as f64 / all_aug_ids.len() as f64) * 100.0;
            let next_buy_pct = (next_buy_shifted_count as f64 / all_aug_ids.len() as f64) * 100.0;
            let label_pct = (label_cited_count as f64 / all_aug_ids.len() as f64) * 100.0;
            eprintln!(
                "[S1 Diff] {hero_name} ({hero_id}): build_shift={shifted_count}/{} ({shift_pct:.1}%), next_buy_shift={next_buy_shifted_count}/{} ({next_buy_pct:.1}%), label_cited={label_cited_count}/{} ({label_pct:.1}%)",
                all_aug_ids.len(),
                all_aug_ids.len(),
                all_aug_ids.len()
            );

            assert!(
                shift_pct >= 80.0,
                "{hero_name} Stage-1 build differentiation was only {shift_pct:.1}% (< 80%)"
            );
            assert_eq!(
                label_cited_count,
                all_aug_ids.len(),
                "{hero_name} build_phase_label must cite picked augment name for 100% of augments ({label_cited_count}/{})",
                all_aug_ids.len()
            );
        }
    }
}
