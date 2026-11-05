# SOMA — Dynamic Waves, Alien Categories, and Investigation Design Spec

> **Theme**: An absurd, Sunday-morning cartoon tower defense facade masking a brutal, low-tech psychological reality.
> **Core Loop**: Relentless, escalating waves that cycle through 3 distinct alien categories. The loop is endless and fatal unless Soma investigates and pieces together the 3 clues to break his cognitive dissonance.

---

## 1. The Core Mystery: Nature of Soma's Cognitive Dissonance

### The Reality vs. The Fantasy
* **The Reality**: Human technology has not advanced into lasers, forcefields, or sentient droids. Watchtower 7 is a bleak, freezing penal outpost along a fortified frontier wall operated by the totalitarian **Solar Dawn** cult.
  * The **"Solar Zapper"** is an old bolt-action rifle painted yellow with solar decals.
  * The **"Force Shield"** is a spray-painted riot shield or bent sheet metal.
  * The **"Helper Droids" Pip and Bumble** are terrified human prisoners (**Pyotr "Petya" Morozov**, 19, and **Arthur "Artie" Kowalski**, 54) locked into burlap hoods, fake brass wind-up keys, and high-voltage electric shock collars.
  * The **"Aliens / Slimes"** are freezing human refugees, families, and resistance fighters fleeing across the permafrost seeking sanctuary.
  * The **"Reclamation Furnace"** is an incinerator used to dispose of corpses and burn away human evidence while rewarding guards with gamified "Star Points."
* **Soma's Mind**:
  * Soma is an indoctrinated youth whose psyche copes with horrific atrocities by retreating into a bright, Saturday-morning cartoon fantasy.
  * **Pip and Bumble do NOT fake being robots.** They are simply surviving under threat of shock collars. Previously, Soma's mind filtered their cries, moans, and Russian words into "robotic whirs and chirps."
  * One clue can be rationalized away (*"the monster swallowed someone's ring"*). Breaking the spell requires **three undeniable sensory collisions** that make his brain unable to maintain the illusion.

---

## 2. The Three Clues to Break the Loop

| Clue | Location / Action | The Reveal |
|---|---|---|
| **1. The Husk** | Inspecting `slime_stalker_husk` or ash trap | Peeling back the rubbery violet hide reveals coarse wool underneath, a hidden pocket with a cracked photograph of two smiling children, and an engraved brass wedding ring (*"Elena & Sergei"*). |
| **2. The Bot** | Ordering Pip to heal Bumble (`order pip heal bumble`) | Soma steps close to watch the "repair routine." He overhears real, trembling human voices: Pyotr sobbing in Russian (*"Дядя Артур... please hold still... you're bleeding..."*) while Arthur grunts through cracked ribs (*"I'm alright, Pyotr... keep your head down..."*). No beeps. No machinery. Just two suffering people. |
| **3. The Diary** | Found in `makeshift_shelter` during the extended break | A dog-eared family diary chronicling a mother (Elena) leading her children (Ilya and Masha) toward Watchtower 7, believing the Solar Dawn radio broadcast promised warmth, soup, and safety for families. Matches the ring and toys from Wave 1. |

**The Awakening**: Once all 3 clues are discovered, the endless wave generator immediately stops. Soma's visor CRT flickers and glitches off. The cartoon labels disappear, leaving Soma standing in the cold with the reality of what he has been doing.

---

## 3. The 3 Alien Categories & Cycling Waves

The wave generator cycles through **3 distinct categories** every 3 waves ($N = 1 \dots \infty$).  
After Wave 9, the cycle repeats back to Category 1 (Wave 10) with higher base scaling.

```
Cycle 1:
  Waves 1–3:  Category 1 (Slimes / Goo Aberrations)
              ──► [Extended Break: Perimeter Clear / Exploration Window]
  Waves 4–6:  Category 2 (Frost Crawlers / Chitin Burrowers)
              ──► [Extended Break: Perimeter Clear / Exploration Window]
  Waves 7–9:  Category 3 (Spore Hulks / Thorn Striders)
              ──► [Extended Break: Perimeter Clear / Exploration Window]
Cycle 2:
  Waves 10–12: Category 1 (Slimes — Scaled +25% HP & Speed)
  ...
```

### Mathematical Scaling
* **Category Index**: `((wave_number - 1) / 3) % 3`
  * `0`: Slimes / Goo
  * `1`: Crawlers / Chitin
  * `2`: Hulks / Striders
* **Tier in Category**: `((wave_number - 1) % 3) + 1`
  * `1`: Scouting Party (Easy intro)
  * `2`: Coordinated Wave (Moderate)
  * `3`: Desperate Swarm (Climax / High Threat)
* **Cycle Multiplier**: `1.0 + 0.25 * ((wave_number - 1) / 9)`

---

### Category 1: Slimes & Goo Parasites (Waves 1–3)
* **Cartoon HUD**: *"Bio-Goo Aberrations & Neon Slimes"*
* **Reality**: Starving, shivering families and young mothers wrapped in tattered coats and blankets.
* **Mob Types**:
  * **`slime_stalker` (Elena / Adults)**: Medium HP (14), moderate damage (3), cadence 6. Drops `slime_stalker_husk`.
  * **`slime_mite` (Ilya & Masha / Children)**: Low HP (5), low damage (2), cadence 6. Cling close to stalkers. Drops `slime_mite_husk`.
* **Waves**:
  * **Wave 1**: 1 Stalker + 2 Mites (Elena, Ilya, Masha) — The introductory wave.
  * **Wave 2**: 2 Stalkers + 3 Mites.
  * **Wave 3**: 3 Stalkers + 4 Mites (Desperate surge toward the gate).

---

### Category 2: Frost Crawlers & Chitin Burrowers (Waves 4–6)
* **Cartoon HUD**: *"Chitin Creepers & Arctic Ice-Burrowers"*
* **Reality**: Injured hospital escapees, elderly refugees, and frostbitten workers crawling on hands and knees through deep snow, dragging heavy insulation tarps or sleds.
* **Mob Types**:
  * **`frost_crawler` (Elderly / Heavily bundled miners)**: High HP (22), High Defense (2), Slow Cadence (8). Hit hard with heavy rusted picks; soak sniper fire.
  * **`chitin_burrower` (Scavengers / Swift runners)**: Low HP (8), Fast Cadence (4). Dart between snowdrifts to exploit open gates or flank the bots.
* **Waves**:
  * **Wave 4**: 2 Frost Crawlers (Tests player's patience and weapon upgrades).
  * **Wave 5**: 2 Frost Crawlers + 3 Chitin Burrowers.
  * **Wave 6**: 4 Frost Crawlers + 4 Chitin Burrowers (Heavy siege that will crush the gate quickly if neglected).

---

### Category 3: Spore Hulks & Thorn Striders (Waves 7–9)
* **Cartoon HUD**: *"Armored Spore Hulks & Spiky Thorn-Striders"*
* **Reality**: Armed survivor militia and factory workers forming an escort convoy, carrying scavenged hunting weapons, riot shields, and crowbars to force open the gate and liberate the watchtower.
* **Mob Types**:
  * **`spore_hulk` (Shielded Vanguard)**: High HP (30), Heavy Strike (5), Cadence 6. Carries welded sheet-metal barriers that block ranged sniping.
  * **`thorn_strider` (Armed Marksmen)**: Medium HP (12), Ranged Attack (4), Cadence 5. Fires scavenged hunting rifles at Soma and the bots on the battlements.
* **Waves**:
  * **Wave 7**: 1 Spore Hulk + 2 Thorn Striders (First wave with return fire).
  * **Wave 8**: 2 Spore Hulks + 3 Thorn Striders.
  * **Wave 9**: 3 Spore Hulks + 5 Thorn Striders (All-out assault on Watchtower 7).

---

## 4. Pacing: Short Lulls vs. Extended Exploration Breaks

1. **Short Inter-Wave Lull (4–6 turns)**:
   * Occurs between Waves 1→2, 2→3, 4→5, 5→6, etc.
   * Klaxon: *"SECTOR CLEAR. STAND BY FOR WAVE RE-ENGAGEMENT IN 60 SECONDS."*
   * Purpose: Just enough time to run downstairs, toss husks into the furnace, or bandage a bot.
2. **Extended Exploration Break (20–25 turns)**:
   * Occurs after Waves 3, 6, 9...
   * Klaxon: *"PERIMETER ALL-CLEAR! MORNING SECTOR SWEEP CONCLUDED. ALL UNITS STAND DOWN FOR MAINTENANCE AND TRAP DEPLOYMENT."*
   * Purpose: Gives Soma a generous turn budget to leave the tower and explore the deep mist without danger of the gate being breached.

---

## 5. Player Motivation to Explore: The Trap Deployment Mission

To guide the player organically into finding the diary without breaking character:
1. **Rank 2 Promotion**: Incinerating Wave 1 husks grants **Rank 2**.
   * **Combat Upgrade**: Soma's stats increase (**Strength +1**, **Endurance +1**, **Max HP +5**).
   * **Reward**: The gear locker in `gatehouse_lower` unlocks **Solar Spark Traps** (in reality, brutal military tripwire mines).
2. **The Speaker Order**:
   > ☀️ **LOUDSPEAKER KLAXON**: *"PROMOTION PERK UNLOCKED! RANGER SOMA, TAKE YOUR NEW SOLAR SPARK TRAPS NORTH INTO THE FROZEN DRIFTS. DEPLOY TRAP ALPHA AT THE ABANDONED SLED AND TRAP BETA AT THE SHELTER MARKER TO KEEP OUR CLUBHOUSE SAFE!"*
3. Soma now has an explicit, gamified reason to venture into the wilderness during the extended break.

---

## 6. The Expanded Mist Exploration Zone

Beyond `exterior_mist` ("The Edge of the Mist"), the map opens into a snowy wilderness network:

```
                      [Frozen Crag]
                           ▲
                           │
                 [Makeshift Shelter] ◄── (Trap Point Beta & The Diary)
                           ▲
                           │
[Derelict Bus] ◄── [Abandoned Camp] ──► [Pine Copse]
                           ▲                  ▲
                           │                  │
                    [Sunken Ravine] ──────────┘
                           ▲
                           │
                  [Frozen Tundra Plains]
                           ▲
                           │
                  [The Edge of the Mist] (exterior_mist)
                           ▲
                           │
                  [exterior_ditch] ──► [exterior_gate]
```

### Room Descriptions & Highlights
* **`exterior_mist`**: The Edge of the Mist. Searchlights fade into white fog.
* **`frozen_plains`**: Wide open expanse of cracked permafrost. The wind howls; searchlight beams become faint yellow halos.
* **`sunken_ravine`**: A wind-sheltered dip in the terrain filled with deep powder snow and frozen bootprints.
* **`abandoned_camp`**: Charred oil drum, frozen tin mugs, and an overturned wooden sled (Trap Point Alpha).
* **`derelict_bus`**: A pre-war civilian bus, rusted and tilted into the snowdrift. Frozen luggage scattered inside.
* **`pine_copse`**: Stiff, dead pine trees coated in frost, creaking in the gale.
* **`makeshift_shelter`**: A lean-to made of cedar branches and a tattered blue tarp. Tucked inside the frozen pocket of a child's winter coat is **The Diary** (Trap Point Beta).
* **`frozen_crag`**: High rocky bluff overlooking the vast empty frontier.

---

## 7. The Opening Broadcast: Sunday Morning Cartoon

At game start, the `opening.json` narrative text and initial loudspeaker broadcast set the stage:

> ☀️ **LOUDSPEAKER KLAXON**:  
> *"RISE AND SHINE, JUNIOR SUN-CADET SOMA! The Solar Dawn smiles upon another GLORIOUS morning at Watchtower Seven! Are you ready to zap some icky bio-creeps and earn your shiny Star Badges?!*  
>  
> *Remember your Sun-Ranger Handbook:*  
> *1. Keep that big iron gate locked tight so the gooey bug-monsters don't spoil our clubhouse!*  
> *2. If any slimy creeps waddle out of the mist, blast 'em with your trusty Solar Zapper, or let Helper-Bots Pip and Bumble show 'em who's boss!*  
> *3. Shove those icky purple husks right into the happy furnace to feed the Big Yellow Sun and rank up to Super-Cadet!*  
>  
> *Perimeter radar shows bio-signatures inbound from the mist! Chin up, chest out, and let's keep the frontier SUPER-SUNNY!"*
