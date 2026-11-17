# SOMA — Rewards, Defenses, and Intermission Progression Design

> **Theme**: Saturday-morning cartoon rewards ("Merit Badges", "Solar Care Packages", "Lens Upgrades") masking improvised military scrap, barbed wire, cordite cartridges, and industrial kiln maintenance along a frozen Siberian frontier.  
> **Core Purpose**: Keep Soma engaged and empowered between assault waves by providing tactile defense preparation, tactical trap deployment, weapon tuning, and station maintenance during the 30-minute inter-wave lull.

---

## 1. Design Principles & The Intermission Loop

Between perimeter waves, the loudspeaker sounds an "Operational Lull" (30-minute peaceful cooldown). During this window, players transition from frantic defense to active preparation.

```
       [ Wave Ends: Klaxon Lull Announced ]
                       │
       ┌───────────────┴───────────────┐
       ▼                               ▼
 [ Scavenge & Clean ]           [ Claim Rewards ]
 • Batch-collect husks          • Retrieve roof drop pod
 • Batch-feed furnace           • Receive Solar Merit gifts
       │                               │
       └───────────────┬───────────────┘
                       │
                       ▼
             [ Fortify & Upgrade ]
             • String Barbed Wire in ditch/gate
             • Arm Solar Spark Mines
             • Tune Sniper Rifle (reduce cooldown)
             • Repair / Direct Pip
                       │
                       ▼
           [ Next Wave Alert Sounds ]
```

### Core Design Rules
1. **No Tedium / Single-Item Chores**:
   - The player must never be forced to pick up 10 husks one-by-one or feed them into the kiln one-by-one. Batch actions (`take all`, `take all husks`, `feed all husks into furnace`) allow fast, satisfying maintenance so the player spends time on tactical decisions.
2. **Tactical Depth Over Stat Bloat**:
   - Every reward changes how a wave plays out:
     - **Mines**: Instant burst damage wiping out swarms.
     - **Barbed Wire**: Chokepoint delay and crowd control, keeping fast enemies off the gate.
     - **Rifle Tuning**: Reduced cooldown between shots, increasing Soma's personal rate of fire.
     - **Bot Kits**: Sustaining Pip's HP to keep automated gate repairs and spotter bonuses active.
3. **Dual Reality Contrast**:
   - Every shiny toy has a tragic, grounded double in the physical world.

---

## 2. Defensive Arsenal & Item Catalog

### 1. Solar Spark Mines (Anti-Personnel Pressure Blast)
* **Little Ranger Perception**: *"Solar Spark Mine"* — bright round disc that releases friendly solar electricity when bio-creeps step near.
* **Bleak Reality**: Cold-stamped iron blast mine packed with blasting powder, salvaged bolts, and an anti-disturbance pressure fuse.
* **Mechanics**:
  * **Placement**: Arm via `plant`, `arm`, `set`, `lay`, `deploy`, or `use` in any room (`exterior_ditch`, `exterior_gate`, etc.).
  * **Smart IFF Blast**: Detonates when hostiles enter the room (or instantly if planted in an already hostile-occupied room).
  * **Blast Yield**: 30 AoE damage to all hostiles in the room. Kills `slime_mite` (15 HP) and `slime_stalker` (25 HP) in one hit; drops collectible husks.

### 2. Cryo-Tangle Wire Spools (Barbed Wire Obstacles)
* **Little Ranger Perception**: *"Solar Ribbon Snares"* — bright yellow spools of sticky safety ribbon meant to politely entangle misbehaving bio-sponges.
* **Bleak Reality**: Heavy coils of rusted concertina barbed wire strung between notched iron angle-posts driven into the frozen earth.
* **Mechanics**:
  * **Placement**: Deployed in `exterior_ditch` or `exterior_gate` (`deploy wire`, `string wire`, `plant wire`).
  * **Tactical Effect**:
    * **Advance Delay**: Hostile units entering the room are slowed, delaying their breakthrough to the gatehouse by **2 full turns**.
    * **Bleed / Laceration**: Rips through unarmored chargers (10 physical damage on entry).
    * **Durability**: Holds against 2–3 hostiles before tangling slack, requiring replacement between waves.

### 3. Sniper Rifle Action Tuning (Bolt Tuning Kit / Solar Lens Focus)
* **Little Ranger Perception**: *"Prismatic Focus Crystal"* & *"High-Frequency Solar Coils"* — upgrades that recharge the Solar Zapper's capacitors twice as fast.
* **Bleak Reality**: A hardened steel match-bolt, polished extractor claw, and high-tension recoil spring hand-fitted into the Mosin-Nagant rifle receiver.
* **Mechanics**:
  * **Tuning Levels**:
    * **Tier 1 (Stock Rifle)**: Standard fire, 2-turn cooldown between heavy shots (or standard AP cost).
    * **Tier 2 (Tuned Bolt / Solar Focus I)**: Polished bolt cycle; reduces cooldown between shots to **1 turn** (or reduces action point cost by 30%), allowing rapid follow-up shots on fast-moving targets.
    * **Tier 3 (Hair-Trigger & Heavy Chamber / Solar Focus II)**: +5 base damage, +20% critical strike chance from the parapet mount.

### 4. Bot Maintenance Kits & Modules (Pip Support)
* **Little Ranger Perception**: *"Junior Mechanic Overhaul Kits"* — sparkling grease and colorful tune-up chips for companion droid Pip.
* **Bleak Reality**: Clean bandages, iodine, boiled water, and iron key turners to loosen neck-shackle tension and dress Pyotr's frostbitten hands.
* **Mechanics**:
  * **`bot_repair_kit`**: Restores 50 HP to Pip when used downstairs.
  * **Spotter Optical Relay**: When installed, Pip takes the roof watch, highlighting high-threat targets and granting Soma +25% hit accuracy against concealed or distant targets.
  * **Auto-Weld Actuator**: Enables Pip to automatically reinforce the iron gate whenever it takes damage during a wave.

### 5. Incendiary Sun-Jars (Improvised Fire Pots)
* **Little Ranger Perception**: *"Radiant Sun-Jars"* — glowing jars of bottled dawn that illuminate and purify dark shadows.
* **Bleak Reality**: Mason jars filled with dirty kerosene drained from the reclamation furnace, sawdust, and a cotton rag wick.
* **Mechanics**:
  * **Placement / Throw**: Placed at chokepoints or thrown from the watchtower parapet.
  * **Effect**: Creates a persistent fire patch for 4 turns. Deals 8 fire damage per turn to all creatures crossing through.

---

## 3. Reward Schedule & Progression Matrix

Rewards scale alongside Soma's Star Point level (Rank) and wave completions:

| Milestone / Wave | Requisition Method | Rewards Granted | Tactical Purpose |
|---|---|---|---|
| **Mission 0 (Morning Prep)** | Locker / Station Stash | • 2x `solar_spark_mine`<br>• 1x `bot_repair_kit` | Baseline defense tutorial for gate & ditch. |
| **Post-Wave 1 Lull (Rank 2–3)** | **Supply Drop Pod 1** (parachuted onto Watchtower roof) | • 3x `solar_spark_mine`<br>• 2x `barbed_wire_spool`<br>• 1x `rifle_bolt_tuning_kit` (Tier 2 Rifle: -1 cooldown)<br>• 1x `bot_repair_kit` | Introduces barbed wire crowd control and sniper rifle cooldown reduction for Wave 2. |
| **Post-Wave 2 Lull (Rank 4–5)** | **Supply Drop Pod 2** (roof parachute drop) | • 4x `solar_spark_mine`<br>• 3x `barbed_wire_spool`<br>• 1x `pip_spotter_relay`<br>• 2x `sun_jar_incendiary`<br>• 2x `bot_repair_kit` | Prepares for faster Frost Crawlers & Stalkers with spotter optics and area-denial fire pots. |
| **Post-Wave 3 Lull (Rank 6–7)** | **Armory Requisition Pod** | • 5x `solar_spark_mine`<br>• 4x `barbed_wire_spool`<br>• 1x `heavy_chamber_upgrade` (Tier 3 Rifle: +damage/crit)<br>• 2x `sun_jar_incendiary`<br>• 3x `bot_repair_kit` | Heavy fortified defense against elite Chitin Burrowers and armored swarms. |

---

## 4. Batch Quality-of-Life Actions

### 1. `take all` / `take all husks`
* **Trigger Verbs**: `take all`, `get all`, `pickup all`, `take all husks`, `get all husks`, `take husks`.
* **Behavior**:
  * Scans all takeable ground and feature items in the current room.
  * Takes every count of all matching items in a single turn.
  * Narrative feedback summarizes the haul concisely (e.g., *"You collect 6 items from the ditch: 4x Slime Mite Husk, 2x Slime Stalker Husk."*).
* **UI**:
  * Surfaces `"Take All ({N} items)"` and `"Take All Husks ({N} husks)"` at the top of the Take Panel when 2+ items exist.

### 2. `feed all husks into furnace`
* **Trigger Verbs**: `feed all husks`, `feed all husks into furnace`, `burn all husks`, `burn all`, `do reclamation_furnace:burn_all_husks`.
* **Behavior**:
  * Gathers all husk items from the player's inventory.
  * Emits furnace incineration narration and sums all Star Points (XP).
  * Clears the husks and awards the total XP in one smooth action.
* **UI**:
  * Surfaces `"Feed all husks into furnace ({N} husks)"` at the top of the Reclamation Furnace Interaction menu.
