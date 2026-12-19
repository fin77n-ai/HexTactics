import { useEffect, useState } from 'react';
import type { AugmentRarity } from '../types/session';

interface GameAvatarProps {
  src: string;
  name: string;
  size?: 'xs' | 'sm' | 'md' | 'lg';
  rounded?: 'full' | 'md';
  className?: string;
}

const SIZE_MAP = {
  xs: 'h-6 w-6 text-[10px]',
  sm: 'h-8 w-8 text-xs',
  md: 'h-10 w-10 text-sm',
  lg: 'h-12 w-12 text-base',
};

export function GameAvatar({
  src,
  name,
  size = 'md',
  rounded = 'md',
  className = '',
}: GameAvatarProps) {
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    setFailed(false);
  }, [src]);

  const shape = rounded === 'full' ? 'rounded-full' : 'rounded-md';
  const monogram = (name || '?').slice(0, 2);

  if (!src || failed) {
    return (
      <div
        title={name}
        className={`flex shrink-0 items-center justify-center border border-[#C89B3C]/50 bg-gradient-to-br from-[#132238] to-[#08101D] font-bold text-[#F0E6D2] shadow-inner ${SIZE_MAP[size]} ${shape} ${className}`}
      >
        {monogram}
      </div>
    );
  }

  return (
    <img
      src={src}
      alt={name}
      title={name}
      loading="lazy"
      onError={() => setFailed(true)}
      className={`shrink-0 border border-[#C89B3C]/45 bg-[#091220] object-cover ${SIZE_MAP[size]} ${shape} ${className}`}
    />
  );
}

const RARITY_STYLES: Record<AugmentRarity, { badge: string; label: string; dot: string }> = {
  prismatic: {
    badge:
      'border-cyan-300/60 bg-gradient-to-r from-cyan-500/20 via-fuchsia-500/20 to-amber-400/20 text-cyan-100',
    label: '棱彩',
    dot: 'bg-cyan-300',
  },
  gold: {
    badge: 'border-amber-400/60 bg-amber-500/15 text-amber-200',
    label: '黄金',
    dot: 'bg-amber-400',
  },
  silver: {
    badge: 'border-slate-400/50 bg-slate-500/15 text-slate-200',
    label: '白银',
    dot: 'bg-slate-300',
  },
};

export function AugmentBadge({
  name,
  rarity,
  removable,
  onRemove,
}: {
  name: string;
  rarity: AugmentRarity;
  removable?: boolean;
  onRemove?: () => void;
}) {
  const style = RARITY_STYLES[rarity] ?? RARITY_STYLES.silver;
  return (
    <span
      className={`inline-flex items-center gap-1.5 rounded-md border py-0.5 pl-2 ${
        removable && onRemove ? 'pr-1' : 'pr-2'
      } text-xs font-semibold ${style.badge}`}
    >
      <span className={`h-1.5 w-1.5 shrink-0 rounded-full ${style.dot}`} />
      <span className="max-w-[116px] truncate">{name}</span>
      {removable && onRemove && (
        <button
          type="button"
          onClick={onRemove}
          title="点击移除此海克斯"
          aria-label={`移除 ${name}`}
          className="ml-0.5 inline-flex items-center justify-center rounded border border-white/15 bg-black/30 px-1.5 py-0.5 text-xs font-extrabold leading-none text-white/85 transition hover:border-rose-400 hover:bg-rose-500/85 hover:text-white"
        >
          ✕
        </button>
      )}
    </span>
  );
}

export function rarityTopBorder(rarity: AugmentRarity): string {
  if (rarity === 'prismatic') {
    return 'bg-gradient-to-r from-cyan-400 via-fuchsia-400 to-amber-300';
  }
  if (rarity === 'gold') {
    return 'bg-gradient-to-r from-amber-500 via-yellow-300 to-amber-500';
  }
  return 'bg-gradient-to-r from-slate-500 via-slate-300 to-slate-500';
}
