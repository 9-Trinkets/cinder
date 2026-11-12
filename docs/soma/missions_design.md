# SOMA: Missions & Interlude Design

> **Philosophy**: Pacing defense waves with active **field missions** between attacks. Instead of endless siege grinding, the space between waves becomes an open exploration window where Soma is dispatched outside Watchtower 7 to complete official Imperial tasks—inadvertently unearthing pieces of his forgotten past.

---

## 1. Pacing & Wave Flow Architecture

To allow missions to breathe, the defense cycle is structured around alternating **Combat Incursions** and **Extended Interlude Windows (Mission Cooldowns)**:

```
[Wave 1: Initial Perimeter Contact] (Combat / Sentry Defense)
                 │
                 ▼
[Interlude Window 1: Extended Perimeter Lull] (Cooldown: 30–40 Mins)
 └── Mission 1: "Operation Golden Courier" (Old Rail Depot)
                 │
                 ▼
[Wave 2: Heavy Approach] (Combat / Gate Defense)
                 │
                 ▼
[Interlude Window 2: Extended Perimeter Lull] (Cooldown: 40–50 Mins)
 └── Mission 2: [Field Recon / Relay Salvage]
                 │
                 ▼
[Wave 3: Desperate Breach & Climax] (Convergence & Awakening)
```

### Why Extending Cooldowns Between Waves Works:
1. **Breathing Room:** The player isn't trapped on the parapet firing endlessly; they have an active reason to leave the tower, explore adjacent nodes, and solve puzzles.
2. **Narrative Grounding:** In real military sentry posts, attacks come in sporadic surges separated by hours of silence and maintenance shifts.
3. **Controlled Psychological Drip:** Each mission feeds Soma exactly **one** small, personal revelation about his past, without overwhelming him or shattering the entire cult illusion at once.

---

## 2. Mission 1: "Operation Golden Courier"

### Overview
* **When:** Triggers during Interlude Window 1 (after the first perimeter wave is cleared and the perimeter falls quiet).
* **Command's Framing:**
  * The rooftop megaphone horn crackles with an urgent priority fanfare:
    > *"ATTENTION RANGER SOMA! Priority Sun-Directive! Major Watanabe's courier sled was ambushed near the Old Rail Depot in Sector 3! He was carrying the Imperial Dispatch Cylinder. Recover the cylinder immediately for +100 Star Points! Sentry honor is on the line!"*
* **Soma's Mindset:** A heroic rescue/salvage quest to recover an invaluable military artifact for the Solar Dawn.

### Map & Route
Soma must pass through the lower gatehouse and travel east along the perimeter rail line:
```
[Gatehouse Lower] ──► [Exterior Gate] ──► [Depot Tracks] ──► [Wrecked Dispatch Shed]
```

* **`depot_tracks` (The Approach Yard):**
  * Frozen narrow-gauge railway tracks half-swallowed by snowdrifts.
  * Overturned wooden freight cars with peeling imperial sun logos.
  * Frost-crusted telegraph poles with snapped wires whistling in the gale.
* **`dispatcher_shed` (The Crash Site):**
  * A collapsed wooden depot shack with blown-out windows.
  * The wreckage of a propeller-driven motor sled, radiator steaming weakly in the cold.

### The Encounter: Major Watanabe
* Pinned beneath fallen roof timbers beside a cold potbelly stove is **Major Watanabe**, an aging imperial communications officer, mortally wounded with blood freezing on his graying mustache and chin.
* Soma enters and snaps a rigid, proud salute:
  > *"Junior Ranger Soma, responding to distress beacon! Ready to secure the Imperial Dispatch Cylinder!"*
* **The Fatal Leak:**
  The dying officer blinks through crusted frost, his eyes widening as he reads the name stencil on Soma's chest and recognizes the shape of his jaw and eyes:
  > *"Soma...? ...Kenji's boy? God in heaven... they put Kenji's boy on the Wall...?"*
* The officer coughs violently, reaching a trembling, bloody mitten toward Soma's uniform:
  > *"Your father... he never... the rail tunnels..."*
* His breath shudders and stops. His arm drops limp into the snow. He is dead before he can say another word.

### The Retrieval & The Physical Clue
* Soma retrieves the **Imperial Dispatch Cylinder** from Watanabe's heavy greatcoat.
* The brass cylinder's wax seal was shattered in the sled crash, allowing Soma to inspect the contents:
  * Official garrison troop deployment orders.
  * **The Physical Document:** A stamped logistical survey map from 10 years ago detailing the construction of the Great Wall's railway foundation:
    > *"Northern Siberian Expansion — Section 7 Rail Bed. Chief Surveyor: Kenji Soma (相馬 健二)."*
* **What Soma Learns:**
  * His father's name was **Kenji Soma**.
  * Kenji was an imperial railway engineer who personally helped survey this very sector.
  * He was not "born from the Great Sun with no ancestors"—he had a father of flesh and blood.

### Mission Resolution & Return
* Soma returns to Watchtower 7 and feeds the cylinder into the comms chute.
* The loudspeaker rings with celebratory nursery chimes:
  > *"FANTASTIC EFFORT, CADET SOMA! Priority Dispatch recovered! You have earned +100 Star Points and the Sun-Hero Ribbon! Watchtower 7 shines bright!"*
* **The Lingering Question:** The mission is an official success, but Soma's mind is left reeling with a single, burning question: *Who was Kenji Soma, and why did that officer look at me with horror instead of pride?*

---

## 3. Mission 2: [Draft Placeholder] "The Silent Relay"

* **When:** Triggers during Interlude Window 2 (after Wave 2).
* **Concept:** Command reports that an automated signal repeater beacon at a nearby weather station has gone dark. Soma is dispatched to "clear ice from the Solar transmitter."
* **The Reality:** The weather station was used as a civilian radio haven by smugglers (the *Winter Thaw*). In restoring the relay, Soma uncovers a taped recording or an equipment log containing his mother's voice (**Dr. Keiko Soma**) or a reference to refugee evacuation train schedules.

---

## 4. Technical Engine Requirements for Missions

1. **Waves Controller Configuration (`content/soma/waves.json`):**
   * Increase `duration_minutes` or add inter-wave delay states (`delay_minutes`) to create substantial 30–40 minute lulls between wave alarms.
2. **New Rooms & Features (`content/soma/locales/en/rooms.json`):**
   * `depot_tracks`: Perimeter rail siding.
   * `dispatcher_shed`: Crash site with `sled_wreckage`, `watanabe_body`, and `dispatch_cylinder`.
3. **Items & Actions (`content/soma/items.json`):**
   * `dispatch_cylinder`: Inspectable item containing the survey document signed by *Kenji Soma*.
4. **Quest Signals & Story Vars:**
   * `mission_watanabe_active = "true"`
   * `mission_watanabe_completed = "true"`
   * `clue_father_name_known = "true"`
