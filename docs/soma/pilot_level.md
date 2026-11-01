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

## 4. The Enemies (Alien Zombies)

* **Appearance**: Goofy, cartoony, neon-green shamblers groaning silly synthesized noises (*"Blargh... zzzzt..."*).
* **Movement**: Advance 1 node per turn toward the wall:
  * **Turn 1**: Spawn at `exterior_mist` (Distance 3).
  * **Turn 2**: Advance to `exterior_ditch` (Distance 2).
  * **Turn 3**: Advance to `exterior_gate` (Distance 1).
  * **Turn 4 (Breach)**: If not destroyed or blocked at the gate, they breach the wall.

---

## 5. Win / Lose Conditions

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
