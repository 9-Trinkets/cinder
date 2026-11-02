# SOMA — Pilot Level Specification

> **Theme**: An absurd, cartoony arcade tower-defense front concealing a brutal authoritarian cult.
> **Setting**: Watchtower 7 on the Great Wall.

---

## 1. High-Level Concept & Tone

* **The Protagonist**: Soma, a border patrol agent stationed at Watchtower 7.
* **The Aesthetic**: Childish, Saturday-morning cartoon military propaganda.
  * Bright neon lasers ("Zapper"), glowing blue force shields, 8-bit jingles, and "Star Points".
  * The cult treats border defense like an arcade game to keep wardens detached and compliant.
* **The Stakes**: **Zero-Tolerance Protocol**. If any enemy breaches the wall, an automated cult fail-safe detonates the watchtower. Everyone inside dies.

---

## 2. Map Layout (5 Connected Nodes)

```
[Watchtower Top]
       │ (Stairs)
       ▼
[Gatehouse Lower] ── (Heavy Gate) ──► [Exterior Gate] ──► [The Ditch] ──► [Mist Field]
 (Bot Stalls)                           (Distance 1)        (Distance 2)    (Distance 3 - Spawn)
```

1. **`watchtower_top` (Battlements)**:
   * **Radar Console**: Sweeps a 3-room radius, displaying blips through the fog of war on the minimap.
   * **Sniper Rail**: High vantage point allowing ranged attacks with the Zapper.
   * **Stairs**: Connects down to the Gatehouse.

2. **`gatehouse_lower` (Ground Level)**:
   * **Bot Bay**: Two disposable "bots" (*Pip* and *Bumble*) idling in charging stalls.
   * **Gate Lever**: Opens/closes the reinforced wall barrier to the outside.
   * **Gear Locker**: Equips Soma's **Force Shield** for frontline defense.

3. **`exterior_gate`** (Distance 1): Directly in front of the wall. If enemies reach here and are unopposed, they breach the wall.
4. **`exterior_ditch`** (Distance 2): Open frozen ditch on the approach path.
5. **`exterior_mist`** (Distance 3): The edge of radar range where alien zombies emerge.

---

## 3. Soma's Arsenal & Stances

Soma can tackle the wave in two ways:

### Stance A: Sniping from the Top
* **Action**: `snipe <target>` / `zap <target>` from the watchtower rail.
* **Pro**: Complete physical safety behind the parapet.
* **Con**: Limited shots per turn; enemies might advance through blind spots before all are killed.

### Stance B: Sallying Out Downstairs with "Bots"
* **Action**: Go down the stairs to `gatehouse_lower`. The two "bots" (*Pip* and *Bumble*) automatically join Soma's party.
* **The "Bots"**:
  * Presented to Soma as cute wind-up toy helpers with cheerful chirps (*"Ready to help, Ranger!"*).
  * In truth: Disposable lower-class conscripts used as expendable meat shields.
  * Directives: `order <bot> tackle <target>`, `order <bot> guard gate`.
* **Close Combat**: Soma raises his **Force Shield** (absorbs hits) and finishes off zombies at the gate.

---

## 4. The Enemies: Wave 1 (The Sorokin Family)

Rather than anonymous random mobs, Wave 1 is a single refugee family desperate to escape the sub-zero permafrost:

* **Mob Types (2 Classes)**:
  1. **`slime_stalker` (Alpha Slime Stalker — The Mother: Elena, age 36)**:
     * **HP**: 14.
     * **HUD Mask**: A towering, neon-purple biped with glowing bulbous eyes and dripping mandibles.
     * **Reality**: A freezing mother in a patched quilted overcoat, clutching a rusted tire iron to protect her children.
     * **Behavior**: Guides the family; if the gate is closed, she pounds frantically to be let in out of the storm (-10 Gate Durability per turn).
  2. **`slime_mite` (Goo Mites x2 — The Children: Ilya, age 11 & Masha, age 6)**:
     * **HP**: 5 each.
     * **HUD Mask**: Bouncy neon-green blobs with stubby legs and cartoonish eyes.
     * **Reality**: Two ragged children clinging to their mother's coat hem.
     * **Behavior**: Tethered to the mother. If Elena falls, they do not fight; they drop to their knees in the snow weeping over her body.

* **Turn Cadence & Advancement**:
  * **Turn 1**: Emerge together from `exterior_mist` (Distance 3).
  * **Turn 2**: Advance together into `exterior_ditch` (Distance 2) under sniper range.
  * **Turn 3**: Reach `exterior_gate` (Distance 1).
  * **Turn 4+**:
    * If Gate is **CLOSED**: Elena pounds on the gate for shelter (-10 Durability/turn).
    * If Gate is **OPEN**: They rush into `gatehouse_lower` to escape the cold $\rightarrow$ **Protocol Zero trips $\rightarrow$ Instant Game Over**.

---

## 5. Corpses, Clues & The Reclamation Furnace

* **Defeated Enemies Leave Stackable Husks**:
  * Defeating enemies leaves physical, portable corpses on the snow:
    * `slime_stalker_husk` (*"Slime Stalker Husk"*): Carried or stacked on the ground. Inspecting reveals a tarnished brass wedding ring and a pocket photograph of two smiling children half-melted into the scorched goo.
    * `slime_mite_husk` (*"Slime Mite Husk"*): Carried or stacked. Inspecting reveals a child's hand-embroidered floral headscarf and a carved wooden sparrow toy.
  * **Inventory Stacking**: Husks are fully stackable in inventory (`Slime Stalker Husk (x2)`) and on the ground, allowing Soma or the bots to haul them back from the approach nodes.

* **The Solar Reclamation Furnace (`gatehouse_lower`)**:
  * A roaring cast-iron incinerator stenciled with a smiling sun mascot: *"FEED THE SUN! RECYCLE BIO-SLIME FOR WARMTH!"*
  * **Disposal Loop**:
    * Soma or the bots bring husks to the furnace and select **"Feed furnace"** from the **Interact** menu.
    * Burning a husk destroys the evidence, fuels the tower's generators, and awards **Star Points** (+100 for a stalker husk, +50 for a mite husk).
    * When burned, harrowing telltale artifacts (the wedding ring, the sparrow toy) clink into the ash grate before vanishing into the smoke.

---

## 6. Win / Lose Conditions

* **Victory (All Enemies Eliminated)**:
  * Upbeat 8-bit fanfare blares from the loudspeaker:
    > *"WAVE CLEARED! +50 STAR POINTS! Watchtower 7 remains pure and shiny!"*
  * If a bot was killed during combat, a cheerful message plays:
    > *"Pip got booped! Awarded Hero Ribbon! Stalls will print a new helper for next shift!"*

* **Defeat (Wall Breached)**:
  * If an enemy passes the gate:
    > *"PURITY COMPROMISED. CULT PROTOCOL 0 ACTIVATED."*
    > *Sirens howl. The fail-safe charges beneath the floorboards.*
    > *The watchtower detonates in a blinding flash. Everyone dies.*
    > **GAME OVER.**
