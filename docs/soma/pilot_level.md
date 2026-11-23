# SOMA — Pilot Level Specification

> **Theme**: A child's Sunday-morning cartoon fantasy masking a brutal, low-tech imperial frontier outpost.  
> **Setting**: Watchtower 7 on the Great Wall.

---

## 1. High-Level Concept & Tone

* **The Protagonist**: **Soma (相馬)**, a Japanese youth stationed at Watchtower 7.
* **The Aesthetic**: Childish, Saturday-morning cartoon military propaganda mapped over early-to-mid 20th-century frontier reality.
  * Bright yellow labels ("Zapper"), iron shields ("Force Shield"), 8-bit mental fanfares, and "Star Points".
  * The **Loyalty Chip** acts as the Empire's sensory filter, shielding Soma from the reality of his duties and ensuring compliance.
* **The Stakes**: **Zero-Tolerance Protocol**. If any entity breaches the gate, the imperial failsafe detonates the watchtower. Everyone inside dies.

---

## 2. Map Layout (5 Connected Nodes)

```
[Watchtower Top]
       │ (Stairs)
       ▼
[Gatehouse Lower] ── (Heavy Gate) ──► [Exterior Gate] ──► [The Ditch] ──► [Mist Field]
 (Holding Stalls)                       (Distance 1)        (Distance 2)    (Distance 3 - Approach)
```

1. **`watchtower_top` (Battlements)**:
   * **Sniper Rail**: High iron vantage point allowing ranged attacks with the bolt-action rifle.
   * **Megaphone Horn**: Cast-iron loudspeaker wired to rooftop rafters, blaring imperial directives.
   * **Bunk & Desk**: Soma's personal quarters with his cadet logbook and interactive `onion_seedling` feature (supports the `water seedling` Do action to melt snow on his palms and nurture his sprout).
   * **Stairs**: Connects down to the Gatehouse.

2. **`gatehouse_lower` (Ground Level)**:
   * **Holding Stalls**: Two iron-shackled prisoners (**Arthur** and **Pyotr**) resting against the cold wall.
   * **Gate Lever**: Heavy manual iron lever opening and closing the portcullis.
   * **Reclamation Furnace**: Massive coal stove and crematorium kiln venting heat into the stone chamber.
   * **Gear Locker**: Stores Soma's steel riot shield and maintenance supplies.

3. **`exterior_gate`** (Distance 1): Directly in front of the wall. If enemies reach here and are unopposed, they pound on the gate.
4. **`exterior_ditch`** (Distance 2): Open frozen ditch on the approach path.
5. **`exterior_mist`** (Distance 3): The edge of visual range where refugees emerge from the blizzard.

---

## 3. Soma's Arsenal & Stances

Soma can approach defense through two tactical stances:

### Stance A: Sniping from the Battlements
* **Action**: `snipe <target>` from the watchtower rail.
* **Pro**: Physical safety behind the stone roof ledge.
* **Con**: Bolt-action rifle has realistic reload cadence and kickback; targets advancing through the fog may reach blind spots.

### Stance B: Sallying Out Downstairs with Companions
* **Action**: Descend the stairs to `gatehouse_lower`. Arthur and Pyotr can be unlatched and ordered to assist.
* **The Companions**:
  * Through Soma's Loyalty Chip: Cute wind-up toy helpers (*"Pip and Bumble"*).
  * In reality: Chained, terrified penal laborers trying to keep themselves and the outpost alive so Protocol Zero does not detonate.
  * Directives: `order bumble guard`, `order pip repair`.
* **Close Defense**: Soma raises his **steel riot shield** and engages at the gate threshold.

---

## 4. The Encounter: The Sorokin Family

Rather than anonymous random monsters, the initial approach is a single refugee family desperate to escape the sub-zero permafrost:

* **The Figures (2 Roles)**:
  1. **`slime_stalker` (Elena Sorokina, age 36)**:
     * **HP**: 14.
     * **Through the Loyalty Chip**: A towering, neon-purple biped with glowing bulbous eyes and dripping mandibles.
     * **Physical Reality**: A freezing mother in a patched quilted overcoat, clutching a rusted iron bar to protect her children.
     * **Behavior**: Guides the children; if the gate is closed, she pounds frantically to be let in out of the blizzard (-10 Gate Durability per turn).
  2. **`slime_mite` (Ilya, age 11 & Masha, age 6)**:
     * **HP**: 5 each.
     * **Through the Loyalty Chip**: Bouncy neon-green blobs with stubby legs and cartoonish eyes.
     * **Physical Reality**: Two ragged children clinging to their mother's coat hem.
     * **Behavior**: If Elena falls, they do not fight; they drop to their knees in the snow weeping over her body.

---

## 5. Corpses, Clues & The Reclamation Furnace

* **Defeated Figures Leave Portable Clues**:
  * Defeating targets leaves physical, inspectable bodies in the snow:
    * `slime_stalker_husk` (*"Slime Stalker Husk"*): Inspecting reveals a tarnished brass wedding ring and a scorched family photograph of two smiling children tucked into a wool pocket.
    * `slime_mite_husk` (*"Slime Mite Husk"*): Inspecting reveals a child's hand-embroidered floral headscarf and a carved wooden sparrow toy.
  * **Inventory Stacking**: Husks can be carried back to the outpost.

* **The Reclamation Furnace (`gatehouse_lower`)**:
  * A roaring cast-iron incinerator stenciled with an imperial sun logo: *"FEED THE SUN! RECYCLE BIO-SLIME FOR WARMTH!"*
  * **Disposal Loop**:
    * Burning a husk destroys physical evidence, heats the lower tower, and triggers the automated system's praise (+100 "Star Points").
    * When burned, harrowing telltale artifacts (the wedding ring, the sparrow toy) clink into the ash grate before vanishing into the smoke.

---

## 6. Win / Lose Conditions

* **Sentry Victory (Threat Eliminated)**:
  * The brass megaphone barks:
    > *"WAVE CLEARED! +50 STAR POINTS! Watchtower 7 remains pure and shiny!"*
* **Post Defeat (Gate Breached)**:
  * If an unauthorized entity crosses the inner threshold:
    > *"PURITY COMPROMISED. PROTOCOL ZERO ACTIVATED."*
    > *Sirens howl. The mining charges beneath the floorboards detonate.*
    > **GAME OVER.**
