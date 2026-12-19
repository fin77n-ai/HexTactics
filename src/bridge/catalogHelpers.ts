import type { AugmentBrief, AugmentRarity, HeroBrief } from '../types/session';

export type RarityFilter = 'all' | AugmentRarity;

const CN_HERO_NICKNAME_TO_SLUGS: Record<string, string[]> = {
  大嘴: ['kogmaw'],
  飞机: ['corki'],
  火男: ['brand'],
  ez: ['ezreal'],
  伊泽: ['ezreal'],
  vn: ['vayne'],
  薇恩: ['vayne'],
  瞎子: ['leesin'],
  盲僧: ['leesin'],
  小法: ['veigar'],
  狗头: ['nasus'],
  女枪: ['missfortune'],
  奥巴马: ['lucian'],
  圣枪: ['lucian'],
  金克丝: ['jinx'],
  萝莉: ['jinx'],
  卡莎: ['kaisa'],
  烬: ['jhin'],
  女警: ['caitlyn'],
  老鼠: ['twitch'],
  寒冰: ['ashe'],
  泽拉斯: ['xerath'],
  吉格斯: ['ziggs'],
  炸弹人: ['ziggs'],
  光辉: ['lux'],
  大头: ['heimerdinger'],
  提莫: ['teemo'],
  塞恩: ['sion'],
  老司机: ['sion'],
  大虫子: ['chogath'],
  蒙多: ['drmundo'],
  奶妈: ['soraka'],
  星妈: ['soraka'],
  猫咪: ['yuumi'],
  风女: ['janna'],
  仙灵: ['lulu'],
  露露: ['lulu'],
  扇子妈: ['karma'],
  腕豪: ['sett'],
  铁男: ['mordekaiser'],
  剑魔: ['aatrox'],
  塞拉斯: ['sylas'],
  偷男: ['sylas'],
  吸血鬼: ['vladimir'],
  石头人: ['malphite'],
  日女: ['leona'],
  泰坦: ['nautilus'],
  机器人: ['blitzcrank'],
  狐狸: ['ahri'],
  发条: ['orianna'],
  卡牌: ['twistedfate'],
  男枪: ['graves'],
  船长: ['gangplank'],
  杰斯: ['jayce'],
  豹女: ['nidalee'],
  剑圣: ['masteryi'],
  小丑: ['shaco'],
  派克: ['pyke'],
  劫: ['zed'],
  亚索: ['yasuo'],
  快乐风男: ['yasuo'],
  永恩: ['yone'],
};

export function filterHeroes(heroes: HeroBrief[], query: string, limit = 30): HeroBrief[] {
  const q = query.trim().toLowerCase();
  if (!q) return heroes.slice(0, limit);
  const aliasSlugs = new Set<string>();
  for (const [alias, slugs] of Object.entries(CN_HERO_NICKNAME_TO_SLUGS)) {
    if (alias.includes(q) || q.includes(alias)) {
      for (const s of slugs) aliasSlugs.add(s);
    }
  }
  return heroes
    .filter(
      (h) =>
        h.name.toLowerCase().includes(q) ||
        h.title.toLowerCase().includes(q) ||
        h.slug.toLowerCase().includes(q) ||
        h.id.toLowerCase() === q ||
        aliasSlugs.has(h.slug.toLowerCase()),
    )
    .slice(0, limit);
}

export function filterAugments(
  augments: AugmentBrief[],
  ownedIds: ReadonlySet<string>,
  query: string,
  rarity: RarityFilter = 'all',
  limit = 24,
): AugmentBrief[] {
  const q = query.trim().toLowerCase();
  return augments
    .filter((a) => {
      if (ownedIds.has(a.id)) return false;
      if (rarity !== 'all' && a.rarity !== rarity) return false;
      if (!q) return true;
      return a.name.toLowerCase().includes(q) || a.id.toLowerCase() === q;
    })
    .slice(0, limit);
}

export function pickRandomOffer(
  augments: AugmentBrief[],
  ownedIds: ReadonlySet<string>,
  count: 3 | 4 = 3,
  rarity: RarityFilter = 'all',
  rng: () => number = Math.random,
): string[] {
  const pool = augments.filter(
    (a) => !ownedIds.has(a.id) && (rarity === 'all' || a.rarity === rarity),
  );
  const copy = [...pool];
  for (let i = copy.length - 1; i > 0; i -= 1) {
    const j = Math.floor(rng() * (i + 1));
    const tmp = copy[i]!;
    copy[i] = copy[j]!;
    copy[j] = tmp;
  }
  return copy.slice(0, count).map((a) => a.id);
}

export function pickShowcaseOffer(
  augments: AugmentBrief[],
  ownedIds: ReadonlySet<string>,
  count: 3 | 4,
  variant: 'mixed' | AugmentRarity | 'low_ev',
): string[] {
  const available = augments.filter((a) => !ownedIds.has(a.id));
  if (variant === 'low_ev') {
    const silvers = available.filter((a) => a.rarity === 'silver');
    const golds = available.filter((a) => a.rarity === 'gold');
    return [...silvers, ...golds, ...available].slice(0, count).map((a) => a.id);
  }
  if (variant === 'mixed') {
    const prism = available.find((a) => a.rarity === 'prismatic');
    const gold = available.find((a) => a.rarity === 'gold');
    const silver = available.find((a) => a.rarity === 'silver');
    const picked = [prism, gold, silver].filter((a): a is AugmentBrief => Boolean(a));
    const used = new Set(picked.map((a) => a.id));
    for (const a of available) {
      if (picked.length >= count) break;
      if (!used.has(a.id)) {
        picked.push(a);
        used.add(a.id);
      }
    }
    return picked.slice(0, count).map((a) => a.id);
  }
  const byRarity = available.filter((a) => a.rarity === variant);
  return [...byRarity, ...available.filter((a) => a.rarity !== variant)]
    .slice(0, count)
    .map((a) => a.id);
}
