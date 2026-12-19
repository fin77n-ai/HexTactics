import { renderToStaticMarkup } from 'react-dom/server';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { clearLcuItemIconCache, requestLcuItemIcons } from '../../bridge/tauriBridge';
import {
  buildItemIconCandidates,
  extractBadgeLabel,
  ItemIcon,
  normalizeBase4ItemId,
} from '../ItemIcon';

describe('ItemIcon ID normalization, multi-CDN cascade & HexTech fallback', () => {
  afterEach(() => {
    clearLcuItemIconCache();
    vi.useRealTimers();
    if ('window' in globalThis) {
      delete (globalThis as unknown as { window?: unknown }).window;
    }
  });

  it('normalizes 6-digit mode variant item IDs and special 228002 -> 3089', () => {
    expect(normalizeBase4ItemId('223089')).toBe('3089');
    expect(normalizeBase4ItemId('443153')).toBe('3153');
    expect(normalizeBase4ItemId('228002')).toBe('3089');
    expect(normalizeBase4ItemId('3124')).toBe('3124');
  });

  it('builds deduplicated ordered candidates with exact 228002 on CDragon and 3089 on gtimg/ddragon', () => {
    const urls = buildItemIconCandidates(
      '228002',
      'https://game.gtimg.cn/images/lol/act/img/item/3089.png',
      'data:image/png;base64,LCU_DATA',
    );
    expect(urls).toEqual([
      'data:image/png;base64,LCU_DATA',
      'https://game.gtimg.cn/images/lol/act/img/item/3089.png',
      'https://cdn.communitydragon.org/latest/item/228002/icon',
      'https://cdn.communitydragon.org/latest/item/3089/icon',
      'https://ddragon.leagueoflegends.com/cdn/15.6.1/img/item/3089.png',
    ]);
  });

  it('extracts first 2 Chinese characters for HexTech fallback badge', () => {
    expect(extractBadgeLabel('灭世者的死亡之帽', '3089')).toBe('灭世');
    expect(extractBadgeLabel('兰德里的折磨', '6653')).toBe('兰德');
    expect(extractBadgeLabel(undefined, '2510')).toBe('2510');
  });

  it('renders first candidate image for normal items and HexTech badge when no candidates exist', () => {
    const html = renderToStaticMarkup(
      <ItemIcon itemId="228002" name="灭世者的死亡之帽" />,
    );
    expect(html).toContain('data-testid="item-icon-228002"');
    expect(html).toContain('https://game.gtimg.cn/images/lol/act/img/item/3089.png');

    const fallbackHtml = renderToStaticMarkup(
      <ItemIcon itemId="" name="灭世者的死亡之帽" />,
    );
    expect(fallbackHtml).toContain('data-testid="item-icon-fallback-"');
    expect(fallbackHtml).toContain('灭世');
    expect(fallbackHtml).not.toContain('<img');
  });

  it('micro-batches concurrent requestLcuItemIcons calls into a single Tauri IPC invoke and caches results', async () => {
    vi.useFakeTimers();
    const invoke = vi.fn().mockResolvedValue({
      '2510': 'data:image/png;base64,ITEM_2510',
      '228002': 'data:image/png;base64,ITEM_228002',
    });
    (globalThis as unknown as { window: unknown }).window = { __TAURI__: { core: { invoke } } };

    const p1 = requestLcuItemIcons(['2510']);
    const p2 = requestLcuItemIcons(['228002']);

    vi.advanceTimersByTime(30);

    const [r1, r2] = await Promise.all([p1, p2]);
    expect(invoke).toHaveBeenCalledTimes(1);
    expect(invoke).toHaveBeenCalledWith('cmd_get_lcu_item_icons', {
      itemIds: ['2510', '228002'],
    });
    expect(r1).toEqual({ '2510': 'data:image/png;base64,ITEM_2510' });
    expect(r2).toEqual({ '228002': 'data:image/png;base64,ITEM_228002' });

    const r3 = await requestLcuItemIcons(['2510']);
    expect(r3).toEqual({ '2510': 'data:image/png;base64,ITEM_2510' });
    expect(invoke).toHaveBeenCalledTimes(1);
  });

  it('returns {} safely when not in Tauri runtime', async () => {
    const res = await requestLcuItemIcons(['3089']);
    expect(res).toEqual({});
  });
});
