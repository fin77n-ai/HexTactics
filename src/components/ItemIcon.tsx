import { useEffect, useMemo, useState } from 'react';
import { requestLcuItemIcons } from '../bridge/tauriBridge';

export interface ItemIconProps {
  itemId: string;
  name?: string;
  iconUrl?: string;
  className?: string;
  imgClassName?: string;
  alt?: string;
}

const MODE_VARIANT_6_RE = /^(?:12|22|32|44|66|99)(\d{4})$/;

/**
 * Normalizes 6-digit ARAM/Mayhem/Arena mode variant item IDs into their 4-digit base ID
 * for CDN endpoints that only host 4-digit item icons.
 */
export function normalizeBase4ItemId(itemId: string): string {
  const trimmed = itemId.trim();
  if (trimmed === '228002') {
    return '3089';
  }
  const match = MODE_VARIANT_6_RE.exec(trimmed);
  if (match && match[1]) {
    return match[1];
  }
  return trimmed;
}

/**
 * Builds a deduplicated, priority-ordered list of image URL candidates for an item.
 * Order:
 *  1) LCU native client data URL
 *  2) Provided iconUrl
 *  3) Tencent gtimg CDN (base 4-digit ID)
 *  4) CommunityDragon CDN (exact itemId)
 *  5) CommunityDragon CDN (base 4-digit ID, if different)
 *  6) Riot Data Dragon CDN (base 4-digit ID)
 */
export function buildItemIconCandidates(
  itemId: string,
  iconUrl?: string,
  lcuDataUrl?: string | null,
): string[] {
  const trimmedId = itemId.trim();
  const base4Id = normalizeBase4ItemId(trimmedId);
  const raw: Array<string | null | undefined> = [
    lcuDataUrl,
    iconUrl?.trim(),
    base4Id ? `https://game.gtimg.cn/images/lol/act/img/item/${base4Id}.png` : null,
    trimmedId ? `https://cdn.communitydragon.org/latest/item/${trimmedId}/icon` : null,
    base4Id && base4Id !== trimmedId
      ? `https://cdn.communitydragon.org/latest/item/${base4Id}/icon`
      : null,
    base4Id ? `https://ddragon.leagueoflegends.com/cdn/15.6.1/img/item/${base4Id}.png` : null,
  ];

  const seen = new Set<string>();
  const candidates: string[] = [];
  for (const url of raw) {
    if (typeof url === 'string' && url.length > 0 && !seen.has(url)) {
      seen.add(url);
      candidates.push(url);
    }
  }
  return candidates;
}

export function extractBadgeLabel(name?: string, itemId?: string): string {
  const trimmedName = (name ?? '').trim();
  if (trimmedName.length > 0) {
    const chineseChars = trimmedName.match(/[\u4e00-\u9fff]/g);
    if (chineseChars && chineseChars.length > 0) {
      return chineseChars.slice(0, 2).join('');
    }
    return trimmedName.slice(0, 2);
  }
  return (itemId ?? '').trim().slice(0, 4) || '装';
}

export function ItemIcon({
  itemId,
  name,
  iconUrl,
  className = 'h-6 w-6 rounded',
  imgClassName,
  alt,
}: ItemIconProps) {
  const [lcuUrl, setLcuUrl] = useState<string | null>(null);
  const [candidateIndex, setCandidateIndex] = useState(0);

  useEffect(() => {
    let cancelled = false;
    setLcuUrl(null);
    const id = itemId.trim();
    if (!id) return undefined;

    void requestLcuItemIcons([id]).then((map) => {
      if (!cancelled && map[id]) {
        setLcuUrl(map[id]);
      }
    });

    return () => {
      cancelled = true;
    };
  }, [itemId]);

  const candidates = useMemo(
    () => buildItemIconCandidates(itemId, iconUrl, lcuUrl),
    [itemId, iconUrl, lcuUrl],
  );

  useEffect(() => {
    setCandidateIndex(0);
  }, [itemId, iconUrl, lcuUrl]);

  const currentSrc = candidates[candidateIndex];
  const label = alt ?? name ?? itemId;

  if (!currentSrc) {
    const badgeText = extractBadgeLabel(name, itemId);
    return (
      <span
        data-testid={`item-icon-fallback-${itemId}`}
        title={label}
        aria-label={label}
        className={`inline-flex shrink-0 items-center justify-center overflow-hidden border border-amber-300/75 bg-gradient-to-br from-[#141D33] via-[#0B1222] to-[#1D1810] font-extrabold leading-none text-amber-200 shadow-inner ${className}`}
      >
        <span className="hud-text-shadow scale-90 text-[10px] tracking-tighter">{badgeText}</span>
      </span>
    );
  }

  return (
    <img
      data-testid={`item-icon-${itemId}`}
      src={currentSrc}
      alt={label}
      loading="lazy"
      onError={() => setCandidateIndex((idx) => idx + 1)}
      className={imgClassName ? `${className} ${imgClassName}` : `shrink-0 object-cover ${className}`}
    />
  );
}
