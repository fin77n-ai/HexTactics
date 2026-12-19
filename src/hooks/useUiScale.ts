import { useCallback, useEffect, useState } from 'react';

export type UiScale = '100' | '115' | '130';

export const UI_SCALE_STORAGE_KEY = 'hextactics.uiScale';

export const UI_SCALE_OPTIONS: Array<{ id: UiScale; label: string; px: string }> = [
  { id: '100', label: '标准', px: '16px' },
  { id: '115', label: '大字', px: '18px' },
  { id: '130', label: '特大', px: '20px' },
];

function parseUiScale(raw: string | null): UiScale {
  if (raw === '100' || raw === '115' || raw === '130') return raw;
  return '115';
}

function applyRootFontSize(scale: UiScale) {
  if (typeof document === 'undefined' || !document.documentElement) return;
  const opt = UI_SCALE_OPTIONS.find((o) => o.id === scale) ?? UI_SCALE_OPTIONS[1]!;
  document.documentElement.style.fontSize = opt.px;
}

export function useUiScale() {
  const [uiScale, setUiScaleState] = useState<UiScale>(() => {
    try {
      return parseUiScale(typeof localStorage !== 'undefined' ? localStorage.getItem(UI_SCALE_STORAGE_KEY) : null);
    } catch {
      return '115';
    }
  });

  useEffect(() => {
    applyRootFontSize(uiScale);
  }, [uiScale]);

  useEffect(() => {
    if (typeof window === 'undefined') return;
    const onStorage = (ev: StorageEvent) => {
      if (ev.key === UI_SCALE_STORAGE_KEY) {
        const next = parseUiScale(ev.newValue);
        setUiScaleState(next);
        applyRootFontSize(next);
      }
    };
    window.addEventListener('storage', onStorage);
    return () => window.removeEventListener('storage', onStorage);
  }, []);

  const setUiScale = useCallback((next: UiScale) => {
    setUiScaleState(next);
    applyRootFontSize(next);
    try {
      if (typeof localStorage !== 'undefined') {
        localStorage.setItem(UI_SCALE_STORAGE_KEY, next);
      }
    } catch {
      // ignore storage quota / private mode errors
    }
  }, []);

  const cycleUiScale = useCallback(() => {
    setUiScale(uiScale === '100' ? '115' : uiScale === '115' ? '130' : '100');
  }, [uiScale, setUiScale]);

  return { uiScale, setUiScale, cycleUiScale };
}
