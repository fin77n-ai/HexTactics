import { describe, expect, it, vi } from 'vitest';
import { createBrowserFallback } from '../browserFallback';
import {
  filterAugments,
  filterHeroes,
  pickRandomOffer,
  pickShowcaseOffer,
} from '../catalogHelpers';
import { createSessionClient } from '../sessionClient';

describe('browserFallback & sessionClient', () => {
  it('loads all 5 simulation presets and computes anti-trap / counter alerts', () => {
    const fb = createBrowserFallback();
    const catalog = fb.getCatalog();
    expect(catalog.presets.map((p) => p.id)).toEqual([
      'kogmaw_prismatic_open',
      'corki_anti_trap',
      'grayscreen_1650g',
      'vs_heartsteel_soraka',
      'brand_infernal',
    ]);
    for (const hero of catalog.heroes) {
      expect(hero.tier).toBeGreaterThanOrEqual(1);
      expect(['AD', 'AP', 'Hybrid', 'Tank']).toContain(hero.damageProfile);
    }

    const corki = fb.dispatch({ type: 'load_preset', presetId: 'corki_anti_trap' });
    expect(corki.state.heroId).toBe('42');
    const trapCard = corki.plan.scoredCards.find((c) => c.augmentId === '1349');
    expect(trapCard?.tag).toBe('trap');

    const counter = fb.dispatch({ type: 'load_preset', presetId: 'vs_heartsteel_soraka' });
    expect(counter.plan.counterAlerts.map((a) => a.id)).toEqual(['anti_heartsteel', 'anti_heal']);
    expect(counter.plan.shoppingPlan.urgentCounterItem?.id).toBe('3123');

    const gray = fb.dispatch({ type: 'load_preset', presetId: 'grayscreen_1650g' });
    expect(gray.state.board.isDead).toBe(true);
    expect(gray.plan.shoppingPlan.deductedGold).toBe(700);

    fb.dispose();
  });

  it('preserves enemies when switching heroes and updates band win rates', () => {
    const fb = createBrowserFallback();
    fb.dispatch({ type: 'load_preset', presetId: 'vs_heartsteel_soraka' });
    const switched = fb.dispatch({ type: 'select_hero', heroId: '63' });
    expect(switched.state.heroId).toBe('63');
    expect(switched.state.board.enemies.length).toBe(3);

    const baseWr = switched.plan.heroBaseWinRate;
    const topBand = fb.dispatch({ type: 'set_band', band: 'top' });
    expect(topBand.state.band).toBe('top');
    expect(topBand.plan.heroBaseWinRate).toBeGreaterThan(baseWr);
    fb.dispose();
  });

  it('handles stage progression, 4-card offers, reroll EV banner, and Ctrl+Alt+C toggle', () => {
    const fb = createBrowserFallback();
    const s1 = fb.dispatch({ type: 'lock_augment', augmentId: '1029' });
    expect(s1.state.ownedAugments.map((a) => a.id)).toContain('1029');
    expect(s1.state.offeredAugments).toEqual([]);

    const offered4 = fb.dispatch({
      type: 'offer_cards',
      augmentIds: ['1225', '1045', '1058', '1068'],
      isReroll: false,
    });
    expect(offered4.state.stage).toBe(2);
    expect(offered4.plan.scoredCards).toHaveLength(4);
    expect(offered4.plan.shouldReroll).toBe(false);

    // Low-EV non-key silver/gold cards should trigger shouldReroll without advancing stage
    const rerolledLowEv = fb.dispatch({
      type: 'offer_cards',
      augmentIds: ['1068', '1088', '1349'],
      isReroll: true,
    });
    expect(rerolledLowEv.state.stage).toBe(2);
    expect(rerolledLowEv.plan.shouldReroll).toBe(true);

    const removed = fb.dispatch({ type: 'remove_augment', augmentId: '1029' });
    expect(removed.state.ownedAugments).toEqual([]);

    const toggled = fb.dispatch({ type: 'set_overlay_interactive' });
    expect(toggled.ui.overlayInteractive).toBe(false);
    fb.dispose();
  });

  it('evaluates Heartsteel & 钢化你心 (1152) by enemy melee count, toggles owned items, and dismisses/rescans offers', () => {
    const fb = createBrowserFallback();
    fb.dispatch({ type: 'offer_cards', augmentIds: ['1152', '1029', '1068'], isReroll: false });

    // 0-1 melee -> trap_avoid, recommends Warmog's (3083), penalizes 钢化你心 (1152)
    const lowMelee = fb.dispatch({ type: 'set_enemy_melee_count', count: 1 });
    expect(lowMelee.plan.heartsteelAdvice.verdict).toBe('trap_avoid');
    expect(lowMelee.plan.heartsteelAdvice.recommendedAltItem?.id).toBe('3083');
    const trapHeart = lowMelee.plan.scoredCards.find((c) => c.augmentId === '1152');
    expect(trapHeart?.tag).toBe('trap');
    expect(trapHeart?.score).toBeLessThan(50);

    // 3+ melee -> strong_buy, boosts 钢化你心 (1152)
    const highMelee = fb.dispatch({ type: 'set_enemy_melee_count', count: 4 });
    expect(highMelee.plan.heartsteelAdvice.verdict).toBe('strong_buy');
    expect(highMelee.plan.heartsteelAdvice.recommendedAltItem).toBeNull();
    const boostedHeart = highMelee.plan.scoredCards.find((c) => c.augmentId === '1152');
    expect(boostedHeart?.tag).toBe('synergy');
    expect(boostedHeart?.score).toBeGreaterThanOrEqual(90);

    // Reset to auto
    const autoMelee = fb.dispatch({ type: 'set_enemy_melee_count', count: null });
    expect(autoMelee.state.board.enemyMeleeOverride).toBeNull();
    expect(autoMelee.plan.heartsteelAdvice.verdict).toBe('unknown');

    // Toggle owned item on and off
    const ownedOn = fb.dispatch({ type: 'toggle_owned_item', itemId: '3124' });
    expect(ownedOn.state.board.ownedItems.map((i) => i.id)).toContain('3124');
    const ownedOff = fb.dispatch({ type: 'toggle_owned_item', itemId: '3124' });
    expect(ownedOff.state.board.ownedItems.map((i) => i.id)).not.toContain('3124');

    // Rescan & dismiss offer purely via mouse-click commands
    const rescanned = fb.dispatch({ type: 'trigger_rescan' });
    expect(rescanned.ui.coachTip).toContain('手动重扫');
    const dismissed = fb.dispatch({ type: 'dismiss_offer' });
    expect(dismissed.state.offeredAugments).toEqual([]);
    expect(dismissed.plan.scoredCards).toEqual([]);

    // Track previews populated
    expect(dismissed.plan.recommendedTracks[0]?.coreItemPreviews.length).toBeGreaterThanOrEqual(3);

    fb.dispose();
  });

  it('syncs state across BroadcastChannel and ignores malformed messages', () => {
    const originalBC = globalThis.BroadcastChannel;
    const channels: Array<{
      name: string;
      onmessage: ((ev: MessageEvent) => void) | null;
      postMessage: (data: unknown) => void;
      close: () => void;
    }> = [];

    class MockBroadcastChannel {
      name: string;
      onmessage: ((ev: MessageEvent) => void) | null = null;
      constructor(name: string) {
        this.name = name;
        channels.push(this);
      }
      postMessage(data: unknown) {
        for (const ch of channels) {
          if (ch !== this && ch.name === this.name && ch.onmessage) {
            ch.onmessage({ data } as MessageEvent);
          }
        }
      }
      close() {
        const idx = channels.indexOf(this);
        if (idx >= 0) channels.splice(idx, 1);
      }
    }

    (globalThis as unknown as Record<string, unknown>).BroadcastChannel = MockBroadcastChannel;
    try {
      const a = createBrowserFallback();
      const b = createBrowserFallback();
      const onUpdateB = vi.fn();
      b.subscribe(onUpdateB);

      a.dispatch({ type: 'select_hero', heroId: '63' });
      expect(onUpdateB).toHaveBeenCalledTimes(1);
      expect(b.getSession().state.heroId).toBe('63');

      // Malformed message should not throw or overwrite state
      channels[1]?.onmessage?.({ data: { type: 'unknown' } } as MessageEvent);
      expect(b.getSession().state.heroId).toBe('63');

      a.dispose();
      b.dispose();
    } finally {
      (globalThis as unknown as Record<string, unknown>).BroadcastChannel = originalBC;
    }
  });

  it('disposes async Tauri listener cleanly when unmounted before listen resolves', async () => {
    const unlistenSpy = vi.fn();
    let resolveListen!: (fn: () => void) => void;
    const originalWindow = globalThis.window;

    (globalThis as unknown as Record<string, unknown>).window = {
      __TAURI__: {
        core: { invoke: vi.fn() },
        event: {
          listen: vi.fn(
            () =>
              new Promise<() => void>((resolve) => {
                resolveListen = resolve;
              }),
          ),
        },
      },
    };

    try {
      const client = createSessionClient();
      const unsub = client.subscribe(() => {});
      unsub();
      resolveListen(unlistenSpy);
      await Promise.resolve();
      expect(unlistenSpy).toHaveBeenCalledTimes(1);
      client.dispose();
    } finally {
      (globalThis as unknown as Record<string, unknown>).window = originalWindow;
    }
  });
});

describe('catalogHelpers', () => {
  it('filters heroes by Chinese name, title, slug, and id', () => {
    const fb = createBrowserFallback();
    const { heroes } = fb.getCatalog();

    expect(filterHeroes(heroes, '克格莫')).toHaveLength(1);
    expect(filterHeroes(heroes, '大嘴').map((h) => h.slug.toLowerCase())).toContain('kogmaw');
    expect(filterHeroes(heroes, '火男').map((h) => h.id)).toEqual(['63']);
    expect(filterHeroes(heroes, '飞机').map((h) => h.slug.toLowerCase())).toContain('corki');
    expect(filterHeroes(heroes, 'brand').map((h) => h.id)).toEqual(['63']);
    expect(filterHeroes(heroes, '光辉女郎').map((h) => h.slug)).toEqual(['Lux']);
    expect(filterHeroes(heroes, '42').map((h) => h.slug)).toEqual(['Corki']);
    fb.dispose();
  });

  it('filters augments by rarity and excludes owned augments', () => {
    const fb = createBrowserFallback();
    const { augments } = fb.getCatalog();
    const owned = new Set(['1029']);

    const prism = filterAugments(augments, owned, '', 'prismatic');
    expect(prism.every((a) => a.rarity === 'prismatic')).toBe(true);
    expect(prism.some((a) => a.id === '1029')).toBe(false);

    const random4 = pickRandomOffer(augments, owned, 4, 'all', () => 0.25);
    expect(random4).toHaveLength(4);
    expect(random4).not.toContain('1029');

    const mixed3 = pickShowcaseOffer(augments, owned, 3, 'mixed');
    expect(mixed3).toHaveLength(3);
    const rarities = mixed3.map((id) => augments.find((a) => a.id === id)?.rarity);
    expect(new Set(rarities)).toEqual(new Set(['prismatic', 'gold', 'silver']));
    fb.dispose();
  });
});
