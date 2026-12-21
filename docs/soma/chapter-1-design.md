# SOMA — Chapter 1 Design Bible: *Watchtower 7*

> **North Star:** Keep both the **story** and the **gameplay** razor-sharp. Every room, item, wave, and action exists to build one unforgettable emotional turn: *the cheerful cartoon hero realizing what he has actually been doing.*

---

## 1. Premise, Setting & Tone

* **Setting (Simple & Timeless Dystopia):**
  * **The Empire** — rules the warm interior behind bright sun propaganda, cheerful nursery chimes, and strict obedience.
  * **The Great Wall** — a towering frozen concrete border lined with solitary sentry towers.
  * **The Frozen Wastes** — the bitter wasteland outside the wall where starving **refugees** try to reach shelter.
  * **The Loyalty Chip** — a small imperial brain chip implanted behind a sentry's right temple. It filters sight and sound into a bright Saturday-morning cartoon, replacing empathy with synthetic pride ("Star Points!").
* **Soma's Backstory (Simple & Clear):**
  * Soma's parents, **Kenji and Keiko**, refused to install the Loyalty Chip and secretly helped refugees.
  * After the Empire took his parents away, young Soma was forcibly fitted with a Loyalty Chip and stationed alone at **Watchtower 7**.
* **Consistent Scope:** Keep the world stripped down and timeless. Let the stark contrast between **cartoony cheer** and **human tragedy** carry the entire chapter without sprawling geopolitical lore.

---

## 2. Focused World Map (7 Rooms Total)

Every room in Chapter 1 has a clear narrative and tactical job:

```mermaid
flowchart TD
    WT["Watchtower 7: Roof Ledge<br/>(watchtower_top)<br/>Desk, Seedling, Gun Mount, Megaphone"]
    GH["Watchtower 7: Gatehouse<br/>(gatehouse_lower)<br/>Pip & Bumble's Stalls, Iron Gate, Lever, Furnace, Collar Key"]
    EG["The Wall Base<br/>(exterior_gate)<br/>Outside the Iron Gate"]
    ED["The Ditch<br/>(exterior_ditch)<br/>Mine Zone & Wave Chokepoint"]
    EM["The Edge of the Mist<br/>(exterior_mist)<br/>Fork Into the Wastes"]
    MS["Makeshift Shelter<br/>(makeshift_shelter)<br/>Act 2 Scout: Warm Ashes, Child's Coat, Family Diary"]
    SC["Signal Clearing<br/>(signal_clearing)<br/>Act 3 Turn: The Resistance Scientist"]

    WT <-->|stairs| GH
    GH <-->|iron gate| EG
    EG <--> ED
    ED <--> EM
    EM <-->|west| MS
    EM <-->|north| SC
```

---

## 3. Beat-by-Beat 4-Act Story Arc

Waves are **strictly story-triggered**—never on a real-time timer. The player always has breathing room to explore, read, and feel the atmosphere.

### Act 1 — Cheerful Duty *(Establish Innocence & Teach the Controls)*
1. **Morning Routine (`watchtower_top` → `gatehouse_lower` → `exterior_ditch`):**
   * Soma wakes to the jaunty megaphone chime.
   * **Beat 1:** Water the tiny onion seedling on his desk *(establishes Soma's gentle nature)*.
   * **Beat 2:** Go downstairs and tell **Pip** to weld the overnight frost cracks in the iron gate *(teaches companion help & gate integrity)*.
   * **Beat 3:** Pull the gate lever, walk to the ditch, collect **2 frozen husks**, return inside, close the gate, and feed them to the **Furnace** for Star Points *(establishes the horrific retroactive irony before a single shot is fired)*.
2. **Wave 1 — First Perimeter Defense *(Story-Triggered)***:
   * Finishing the furnace chore sounds the alarm: *"BIO-CREEPS SPOTTED! SHOW 'EM YOUR SPARKLE, RANGER!"*
   * Soma can plant a **Solar Spark Mine** in the ditch, tell **Bumble** to guard, and **snipe** the approaching "Slime Sprouts" from the roof ledge with his **Solar Zapper**.
   * Victory feels brisk, clear, and heroic.
3. **Crack #1 *(Subtle Unease)***:
   * While clearing the ditch after Wave 1, Soma notices a small oddity tangled in a husk (a carved wooden sparrow or wool mitten).
   * The megaphone breezily laughs it off (*"Silly slimes hoard shiny junk!"*). Soma buys it; *the player starts wondering.*

### Act 2 — Cracks in the Picture *(Mounting Suspicion & Complicity)*
1. **Quiet Interlude — Scout the "Bio-Nest" (`makeshift_shelter`):**
   * Command declares a lull, drops fresh **Solar Spark Mines** onto the roof, and sends Soma just outside the mist to inspect a heat signature ("a slime nest").
   * In the **Makeshift Shelter**, Soma finds a still-warm tin stove, a patched child's coat, and a **Family Diary** written by starving travelers trying to cross the wall for warmth.
   * Soma's Loyalty Chip rationalizes it away (*"Old pre-wall debris! Nothing to worry about!"*), **but the player now suspects the truth.**
2. **Optional Gatehouse Crack (`gatehouse_lower`):**
   * If Bumble took hits in Wave 1, returning to the gatehouse catches Pip kneeling beside Bumble, whispering softly in a trembling human voice—which the chip scrambles into "bot static" as Soma blames a frequency glitch.
3. **Wave 2 — The Desperate Push *(Story-Triggered)***:
   * Returning to Watchtower 7 from the shelter triggers a larger, heavier wave pushing right up to the iron gate.
   * **Emotional Hook:** The *player* now dreads who these "monsters" really are—yet must still plant **Solar Spark Mines**, hold the gate with Pip & Bumble, and fire the **Solar Zapper** to prevent a breach (Protocol Zero).

### Act 3 — The Resistance Scientist *(The External Shutoff)*
1. **The Signal Order (`signal_clearing`):**
   * After Wave 2 falls quiet, Command's megaphone crackles sharply: *"ILLEGAL FREQUENCY DETECTED BEYOND THE MIST! SMASH THE ROGUE BIO-BEACON!"*
   * Soma heads out past the mist to the **Signal Clearing**.
2. **The Confrontation:**
   * Cornered beside a humming handmade transmitter is a lone figure—perceived at first through Soma's chip as a strange, hunched "Rogue Controller" clutching a glowing gadget.
   * Soma raises his Zapper. The figure freezes, spots the name badge on Soma's coat, and lowers their hands:
     > *"Wait... Soma? Kenji and Keiko's boy? They told us the Empire took you... Don't shoot—your parents built half of this transmitter. Hold still, kid."*
   * Before Soma can pull the trigger, the Scientist triggers the **Shutoff Pulse**.
3. **The Blackout:**
   * A blinding white snap pierces behind Soma's right temple. The cheerful cartoon music tears into static. Soma collapses unconscious into the snow.
4. **Waking Up Alone:**
   * Soma wakes some time later in freezing silence. The sky is iron gray. The wind burns his skin.
   * **The Loyalty Chip is dead.**
   * The **Scientist is already gone**—only hurried bootprints fade into the blizzard, beside a hurried scrap of paper weighted under a spent battery: *"Command will know your chip is dead soon. Free the prisoners in your tower and run east. — Friends of Kenji & Keiko."*
   * Soma looks down at the "Solar Zapper" in his mittens: it is a cold, heavy, cordite-smelling **bolt-action rifle**.

### Act 4 — The Walk Back & Escape Together *(Chapter 1 Finale)*
1. **The Walk Back (`signal_clearing` → `exterior_mist` → `exterior_ditch` → `exterior_gate`):**
   * Soma walks back to Watchtower 7 alone, seeing everything **without the filter** for the first time:
     * Any unexploded mines he planted are jagged iron shrapnel bombs half-buried in the snow.
     * The "husks" in the ditch are fallen, freezing refugees in patched coats.
2. **Unmasking Pip & Bumble (`gatehouse_lower`):**
   * Stepping inside the gatehouse, Soma sees the truth of his "helper bots": **Toby** and **Sam**, two gaunt, shivering human prisoners locked in iron shock collars.
   * They flinch back in terror, expecting Soma to shoot—until Sam notices the scorched mark behind Soma's temple and the horror on his face: *"Your chip... it's off."*
3. **The Fail-Safe Countdown:**
   * Overhead, the megaphone drops its cartoon cheer completely, shifting into a flat, cold security alarm:
     > *"LOYALTY SIGNAL LOST. SENTRY COMPROMISED. PROTOCOL ZERO INITIATED. TOWER PURGE IMMINENT."*
   * A **turn-based countdown** (e.g., 6 turns—tense, readable, zero real-time panic) begins.
4. **The Escape *(Chapter 1 Ending)*:**
   * Soma grabs the **Collar Master Key** from the gatehouse control box, unlocks **Toby** and **Sam's** shackles, pulls the **Gate Lever** to raise the iron portcullis, and leads all three out past the wall into the snow just as Watchtower 7 erupts behind them.
   * **End of Chapter 1:** Triggers `end_game: true` with a crisp epilogue and Chapter 2 preview (*following the Scientist's trail east into the frozen wastes*).

---

## 4. Simplified Gameplay Toolkit

### What Stays (Lean, Tactile, Story-Serving)
* **Story-Triggered Waves (2 Total):** Wave 1 after Morning Prep; Wave 2 after returning from the Makeshift Shelter. No real-time clock, no infinite dynamic wave loop.
* **Basic Combat:**
  * **Solar Zapper / Rifle:** Snipe from the roof ledge or fight at close range.
  * **Force Shield / Steel Riot Shield:** Passive defense when fighting up close.
* **1 Trap Type — Solar Spark Mines / Iron Blast Mines:**
  * Plant in the ditch or at the wall base before a wave; detonates automatically when hostiles enter.
* **Simple Companions (Pip/Toby & Bumble/Sam):**
  * Basic helpful roles (`repair` gate, `guard`, `heal` with repair kits) without complex RTS micro-management.
* **Gate Lever & Furnace:**
  * Opening/closing the iron gate, collecting husks (`take all husks`), and feeding the furnace (`feed all husks into furnace`).

### Intentionally Cut from Chapter 1
* Real-time wave timers & infinite dynamic wave expansion
* Extra traps and upgrade trees (barbed wire, sun jars, bolt tuning kit, spotter relay, heavy chamber)
* 5-rank supply drop ladder, XP/level stat grind, & 5 tactical training side-quests
* The 6-room empty fog-of-war tundra maze

---

## 5. Full Dual-Reality Mapping (Chipped vs. Unchipped)

To make Act 4 hit as hard as possible, every visible element transforms once `soma_awakened=true`:

| Element | Chipped (Acts 1–3) | Unchipped (Act 4) |
| :--- | :--- | :--- |
| **Weapon** | *Solar Zapper* (bright yellow laser carbine) | *Imperial Rifle* (battered bolt-action steel & pine) |
| **Off-Hand** | *Force Shield* (glowing blue energy disc) | *Steel Riot Shield* (scratched iron & leather straps) |
| **Trap** | *Solar Spark Mine* (sparkly zapper disc) | *Iron Blast Mine* (shrapnel tin packed with powder) |
| **Heal Item** | *Bot Repair Kit* (colorful oil & tune-up wrench) | *First-Aid Roll* (clean gauze, iodine & pliers) |
| **Enemies / Husks** | *Slime Sprouts & Stalkers / Bio-Husks* | *Starving Refugees / Fallen Bodies* |
| **Companions** | *Pip & Bumble* (yellow helper bots) | *Toby & Sam* (human prisoners in iron shock collars) |
| **Watchtower & Exterior** | Cheerful Sun-Ranger clubhouse & glowing snow moat | Freezing concrete bunker, blood-stained ditch, rusted wire |
| **Megaphone** | Boisterous Saturday-morning cartoon mascot | Cold, flat imperial security voice |

---

## 6. Shelved Ideas for Future Chapters

Good story ideas set aside to keep Chapter 1 tight and focused:
* **Neighboring Sentry (Ranger Rin):** Meeting another border sentry who treats prisoners kindly—now fits naturally into Chapter 2 as Soma, Toby, and Sam travel along the outer wall.
* **The Sunken Greenhouse:** Discovering an underground refugee farm in the frost—a warm, hopeful Act for Chapter 2.
* **Kenji & Keiko's Story:** Uncovering how Soma's parents helped build the resistance transmitter network alongside the Scientist.
