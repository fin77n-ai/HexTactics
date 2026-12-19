# HexTactics

Real-time tactical coaching for League of Legends ARAM: Mayhem. Guides augment selection, composition pivoting, itemization, and enemy counter-building across a live match.

## Language

### Match & Augments

**Hero**:
A playable champion piloted by a player in an ARAM: Mayhem match.
_Avoid_: Champion, character, unit

**Augment**:
A selectable power-up card granted during an ARAM: Mayhem match that modifies a **Hero**'s stats, abilities, or mechanics.
_Avoid_: Hex, card, perk, rune

**AugmentTier**:
The rarity grade of an **Augment**—Silver, Gold, or Prismatic—determining its power budget and offer pool.
_Avoid_: Rarity, quality, grade, color

**OfferStage**:
A single augment-selection round in a match where three or four candidate **Augment**s of the same **AugmentTier** are presented to the player.
_Avoid_: Draft round, pick phase, card popup

**Reroll**:
Replacing the current candidate **Augment**s within the same **OfferStage** without advancing to the next selection round.
_Avoid_: Refresh, dice, shuffle

### Composition & Strategy

**CompTrack**:
A named build archetype for a **Hero**—anchored by one or more defining **Augment**s—that prescribes a cohesive item trajectory and playstyle.
_Avoid_: Build path, archetype, route, guide

**PivotAugment**:
An early **Augment** that reshapes a **Hero**'s core mechanics enough to lock in or switch to a specialized **CompTrack**.
_Avoid_: Pivot enabler, build-defining card, core hex

**SynergyAugment**:
An **Augment** whose value multiplies when paired with an active **CompTrack** or previously owned **Augment**s, even if its standalone win rate is modest.
_Avoid_: Synergy piece, combo card, puzzle piece

**AntiTrap**:
A mutual-exclusion rule that flags or blocks an **Augment** or item made ineffective or redundant by the player's owned **Augment**s or inventory.
_Avoid_: Conflict lock, blacklist rule, trap penalty

### Builds & In-Match Guidance

**CoreBuild**:
The ordered three-item foundation recommended for a **Hero** under the active **CompTrack**.
_Avoid_: Three-piece set, main items, core three

**FlexItem**:
A situational fourth-through-sixth-slot item chosen to round out a **CoreBuild** based on match state.
_Avoid_: Swing item, filler item, situational slot

**CounterAlert**:
A high-priority item recommendation triggered when enemy **Hero**es cross a threat threshold such as heavy healing or stacked health items.
_Avoid_: Counter trigger, enemy warning, tech alert

**ShoppingPlan**:
The set of affordable item components toward the next **CoreBuild** or **CounterAlert** item calculated from the player's current gold while dead in fountain.
_Avoid_: Grayscreen brief, fountain buy list, component solver

**SkillOrder**:
The recommended ability leveling sequence for a **Hero**, adjusted when an active **CompTrack** shifts ability priority.
_Avoid_: Ability max order, level-up path

**RatingBand**:
The player skill bracket used to filter statistical baselines—either top-percentile players or all players.
_Avoid_: Elo tier, rank filter, MMR bracket

### Overlay & Sensing

**OverlayInteractionMode**:
Whether the in-game overlay ignores pointer clicks (pass-through) or accepts direct clicks (interactive).
_Avoid_: Click-through state, mouse lock, focus mode

**SensorHealth**:
The live operational status of match telemetry and screen-recognition inputs, indicating normal tracking, degraded fallback, or disconnected state.
_Avoid_: Connection status, capture state, pipeline health
