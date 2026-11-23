# SOMA: Missions & Interlude Design

> **Philosophy**: Pacing defense waves with active **field missions** between attacks. Instead of endless siege grinding, the space between waves becomes an open exploration window where Soma is dispatched outside Watchtower 7 to complete official Imperial tasks—inadvertently unearthing pieces of his forgotten past.

---

## 1. Pacing & Wave Flow Architecture

To allow missions to breathe, the defense cycle is structured around alternating **Combat Incursions** and **Extended Interlude Windows (Mission Cooldowns)**:

```
[Game Start: Morning Routine]
 └── Mission 0: "Morning Station Prep" (Tutorial: Seedling, Gate Welding, Husk Disposal)
                 │
                 ▼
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
[Interlude Window 2: Extended Perimeter Lull] (Cooldown: 30–40 Mins)
 └── Mission 2: "Gate Maintenance at Watchtower 6" (Lending Pip to Rin)
                 │
                 ▼
[Wave 3: Coordinated Probe] (Combat / Sentry Defense)
                 │
                 ▼
[Interlude Window 3: Extended Perimeter Lull] (Cooldown: 30–40 Mins)
 └── Mission 3: "The Sunken Greenhouse" (Infiltrating the Ravine Walipini)
                 │
                 ▼
[The Final Approach & Climax] (Elena's Family / Convergence & Awakening)
```

### Why Extending Cooldowns Between Waves Works:
1. **Breathing Room:** The player isn't trapped on the roof ledge firing endlessly; they have an active reason to leave the tower, explore adjacent nodes, and solve puzzles.
2. **Narrative Grounding:** In real military sentry posts, attacks come in sporadic surges separated by hours of silence and maintenance shifts.
3. **Controlled Psychological Drip:** Each mission feeds Soma exactly **one** small, personal revelation about his past, without overwhelming him or prematurely short-circuiting the Loyalty Chip at once.

---

## 2. Mission 0: "Morning Station Prep" (Tutorial Onboarding)

### Overview
* **When:** Immediately at game start, before the first alarm sounds or any active enemies appear.
* **Objective:** Introduce Cinder's core mechanical verbs in a zero-danger, 5-minute loop while establishing the horrific retroactive irony of Soma's daily life.

### Step 1: Tender Beginnings (Watering the Plant)
* **Location:** `watchtower_top` (beside the cot and cadet desk).
* **Mechanics Taught:** Room navigation, inspecting features, the `Do` menu.
* **The Gameplay:**
  * Soma wakes up to the brass chime of the rooftop megaphone.
  * The player uses `water seedling` on the `cadet_desk`.
  * *Prose:* Soma catches fresh powder snow on his mitten, lets it melt in his palm, and gently drips water onto the frail green sprout under the kerosene lamp.
  * *Narrative Impact:* Establishes Soma's gentle, nurturing nature before any violence occurs.

### Step 2: Station Maintenance (Ordering Pip to Repair the Gate)
* **Location:** `gatehouse_lower`
* **Mechanics Taught:** Moving between floors (`go downstairs`), inspecting structures, companion party directives (`order pip repair`).
* **The Gameplay:**
  * Soma descends to the lower gatehouse.
  * The iron portcullis shows overnight frost strain: **Gate Integrity: 80%**.
  * The player issues the directive: `order pip repair` (or clicks **Order Pip to repair gate** in the Do panel).
  * Pip unlatches from his stall with his welding torch, bright blue sparks flying as he reinforces the heavy bars until **Gate Integrity: 100%**.
  * *Narrative Impact:* Introduces the companion order system and gate health with zero combat risk.

### Step 3: Fuel Gathering (The Frozen Husks & The Furnace)
* **Location:** `gatehouse_lower` $\rightarrow$ `exterior_gate` $\rightarrow$ `exterior_ditch`
* **Mechanics Taught:** Lever operation (opening/closing the gate), outdoor movement, picking up items (`take`), carrying inventory, and the furnace disposal loop.
* **Command's Cheerful Framing:**
  * The rooftop megaphone horn blares:
    > *"ATTENTION RANGER SOMA! Overnight freeze update! Long-range scanners report two inert bio-sponges collapsed in the ditch! Retrieve them and feed the Happy Hearth Furnace to earn your morning +25 Star Points!"*
* **The Gameplay Steps:**
  1. Pull `gate_lever` to raise the heavy portcullis.
  2. Walk outside: `gatehouse_lower` $\rightarrow$ `exterior_gate` $\rightarrow$ `exterior_ditch`.
  3. In the ditch, half-buried in the snowdrifts, lie two stiff, silent "husks" (refugees who froze to death in the night).
  4. The player types: `take husk` (takes both into inventory).
  5. Walk back inside to `gatehouse_lower`.
  6. Push `gate_lever` to seal the gate shut.
  7. Interact with `reclamation_furnace`: select **Feed husk into furnace**.
  8. *Prose:* The iron hatch clangs open. Soma heaves the stiff, frozen bundles into the roaring coals. Flames flare bright orange, venting cozy warmth into the room, and the rooftop megaphone rings out with nursery chimes:
     > *"CHORE COMPLETE! +25 STAR POINTS! The Sun thanks you for keeping the clubhouse warm!"*
* **Thematic Gut Punch:**
  * Before Soma ever fires a bullet, his very first "tutorial chore" is casually picking up the frozen corpses of people who died of exposure and throwing them into an incinerator for warmth, completely believing he is just "gathering inert fuel sponges."

---

## 3. Mission 1: "Operation Golden Courier"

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

## 4. Mission 2: "Gate Maintenance at Watchtower 6"

### Overview
* **When:** Triggers during Interlude Window 2 (after Wave 2 has been repelled and the perimeter quietens).
* **Command's Framing:**
  * The rooftop megaphone blares an official mutual-aid order:
    > *"ATTENTION RANGER SOMA! Mutual Aid Directive! Watchtower 6 reports severe portcullis stress following the blizzard. Dispatch Helper Unit Model A (Pip) to assist Ranger Tachibana with gate reinforcement! Cooperation earns +50 Star Points!"*
* **Soma's Mindset:** A routine equipment transfer to lend his "maintenance droid" to a neighboring sentry post.

### Map & Route
Soma takes Pip and walks west along the elevated wall walkway:
```
[Watchtower 7 Gatehouse] ──► [Wall Walkway West] ──► [Watchtower 6 Gatehouse]
```

* **`wall_walkway_west`:**
  * Narrow, windswept flagstone walkway atop the Great Wall connecting towers 7 and 6.
  * Ice-caked iron safety railings overlooking the sheer drop into the frozen perimeter ditch.
* **`watchtower_6_gatehouse`:**
  * A grim mirror of Watchtower 7, but messier: grease rags, tools scattered on crates, and a single empty holding stall where an iron neck ring hangs unlatched.
  * Ranger Rin is using a prybar to clear frozen ice from her jammed iron portcullis.

### The Encounter: Ranger Rin & The Task
* **Meeting Rin (`talk to rin`):**
  * Rin looks up, exhausted, wiping soot from her forehead with a greasy sleeve.
  * She explains that her own laborer collapsed from frostbite two days ago and didn't survive the freeze, leaving her with no one to handle heavy welding.
* **The Gameplay Action:**
  * Soma commands Pip to weld: `order pip repair` (or selects **Repair Gate** from the Do menu).
  * Pip fires up his welding torch. Bright blue sparks hiss against the frosted steel as Pip reinforces the gate fractures, restoring its durability.

### The Climax: The Baked Potato
* When Pip finishes, he steps back, trembling with exhaustion, his chemical-burned hands shaking violently.
* Rin watches him, turns to her small iron coal stove, and pulls out **a steaming baked potato wrapped in newspaper**.
* She walks over and hands it directly to Pip:
  > *"Good job, kid. Eat it while it's hot."*
* Pyotr stares at the food in utter disbelief. His raw, blistered fingers wrap around the warm potato, tears cutting through the coal soot on his cheeks, and he whispers:
  > *"...Spasibo. Spasibo, gospozha..."* (Thank you. Thank you, ma'am...)
  * He hungrily bites into it, burning his tongue on the steam.

### The Perplexing Collision for Soma
* Soma watches this scene unfold in complete bewilderment:
  > *"Ranger Tachibana! What are you doing?! Helper Bot Model A doesn't have an organic combustion tract! You're wasting precious calorie rations on a maintenance droid!"*
* Rin turns around, looks at the trembling 19-year-old boy stuffing hot potato into his mouth, then looks at Soma standing rigidly in his spotless yellow-trimmed uniform.
* She pauses, her voice quiet and tired:
  > *"Soma... he's nineteen years old, his hands are bleeding, and he's freezing to death. He's a human being, not a toaster."*
* Soma freezes. There is no script in his Sun-Ranger Handbook for this response.
* Rin doesn't argue or yell; she quietly tells Soma to take Pip back before the next freeze sets in.

### Mission Resolution & The Lingering Crack
* Soma and Pip walk back along the wall to Watchtower 7.
* In `gatehouse_lower`, Pip returns to his stall, quietly holding the leftover potato skin in his pocket.
* Soma stands in the dark room, his brain trying to reconcile what he just witnessed:
  * *Robots don't eat potatoes.*
  * *Robots don't cry when handed food.*
  * *Why did Pip say 'Spasibo'?*
  * *Why does Rin see a person where the Handbook says there is only a machine?*

---

## 5. Mission 3: "The Sunken Greenhouse"

### Overview
* **When:** Triggers during Interlude Window 3 (after Wave 3 has been repelled).
* **Command's Framing:**
  * The rooftop megaphone blares an aggressive offensive order:
    > *"ATTENTION RANGER SOMA! Offensive Sortie Directive! A Class-A Bio-Nest has been detected in the sunken ravine of Sector 5! Infiltrate the hive and neutralize the spawning cluster for +100 Star Points! Scorched earth, Little Ranger!"*
* **Soma's Mindset:** A heroic extermination raid into the heart of an alien bio-nest.

### Map & Route
Soma leaves the wall through the exterior gate and treks into a sheltered ravine beyond the outer tundra ridge:
```
[Exterior Gate] ──► [Exterior Mist] ──► [Sheltered Ravine] ──► [Sunken Greenhouse]
```

* **`sheltered_ravine`:**
  * A steep, wind-sheltered gully cutting through the permafrost, protected from the worst of the arctic gales.
  * A stovepipe made of stacked, rusted oil drums pokes through the snow, venting sweet, gray birch smoke.
* **`sunken_greenhouse`:**
  * A **walipini**—an earth-bermed underground pit greenhouse built into the permafrost.
  * The roof is constructed of double-layered glass and transparent acrylic sheets salvaged from old passenger train windows, half-covered in snow.
  * An insulated blanket curtain serves as the airlock doorway.

### The Atmosphere & Discovery
* When Soma slips through the insulated curtain with his rifle raised, the sensory contrast hits him immediately:
  * **Warmth & Humidity:** The air is warm (65°F), humid, and thick with the rich scent of dark, damp soil, birch ash, and living green leaves.
  * **Cultivation Boxes:** Long wooden crates filled with thawed permafrost soil enriched with compost. Creeping strawberry runners, leafy potato greens, and tomato vines tied to upright willow stakes with rag strips.

### The Observation: Peaceful Farming
* Concealed behind a row of wooden stakes, Soma observes the "monsters" through the Do panel (`observe targets`):
  * An older "Stalker" (a middle-aged Siberian man in patched overalls) kneels in the black dirt, gently using small iron shears to prune yellowed leaves off a vine.
  * A small "Goo Mite" (a 7-year-old child) carefully carries a dented tin can of warm snowmelt, pouring water at the roots of a leafy seedling.
  * They pass a hand-carved wooden trowel between them. The child laughs silently at something the adult whispers.
* **The Cognitive Shock:**
  * There are no fangs, no acid pods, and no bloodlust.
  * **Monsters do not farm.** Parasites do not cultivate seedlings with patience and tenderness in the middle of a frozen wasteland.

### The Fruit: A Sensory Breakthrough
* Near the entrance by an empty packing crate sits a small wicker basket of freshly harvested **wild greenhouse strawberries / cherry tomatoes**.
* In the Do panel, the player has the choice to examine and taste: `eat berry` / `take fruit`.
* **The Taste:**
  * Soma puts one in his mouth.
  * The fruit bursts with warm, sweet, tangy juice—the undeniable taste of real sunlight, living earth, and summer.
  * After eighteen months of chalky, chemical "Citrus Paste" from squeeze tubes, the taste makes his eyes water. It is miraculously, undeniably real food.
* Soma pockets a handful of berries (`greenhouse_fruit`).
* **The Inability to Fire:**
  * He has his rifle. He was ordered to scorch the nest.
  * But looking at the leafy vines and the child watering the dirt, his hands tremble on the wooden stock. He cannot pull the trigger.
  * He backs out through the blanket curtain into the blizzard without firing a single shot.

### Mission Resolution & The Seedling Connection
* Soma returns to Watchtower 7.
* When Command asks for a debrief, Soma files an evasive report: *"Sector 5 sweep complete. Bio-signatures dispersed into the ravine."*
* Back at his desk in `watchtower_top`:
  * Soma takes out the fresh red berries and places one directly beside **his own stunted onion seedling in the tin can**.
  * The connection is undeniable: *I nurture my plant. They nurture theirs. How can something evil grow something so sweet?*
* Downstairs in `gatehouse_lower`:
  * Soma has the option to secretly give a berry to Arthur or Pyotr (`give greenhouse_fruit to bot_pip`):
    * Pyotr closes his eyes as he tastes it, tears rolling down his cheeks: *"A strawberry... I haven't tasted a strawberry since Irkutsk..."*
    * Arthur smiles faintly, his voice a low rumble: *"Where did you find this, kid?"*

---

## 6. Technical Engine Requirements for Missions

1. **Waves Controller Configuration (`content/soma/waves.json`):**
   * Increase `duration_minutes` or add inter-wave delay states (`delay_minutes`) to create substantial 30–40 minute lulls between wave alarms.
2. **New Rooms & Features (`content/soma/locales/en/rooms.json`):**
   * `depot_tracks`: Perimeter rail siding.
   * `dispatcher_shed`: Crash site with `sled_wreckage`, `watanabe_body`, and `dispatch_cylinder`.
   * `wall_walkway_west`: Elevated wall passage connecting Watchtowers 7 and 6.
   * `watchtower_6_gatehouse`: Rin's gatehouse with `iron_gate`, `empty_stall`, and `coal_stove`.
   * `sheltered_ravine`: Sunken valley path leading to the refugee farm.
   * `sunken_greenhouse`: The walipini greenhouse with `soil_beds`, `vegetation_vines`, and `fruit_basket`.
3. **New Actors & NPC Definitions (`content/soma/locales/en/actors.json`):**
   * `rin_tachibana`: Allied sentry stationed at Watchtower 6, with dialogue topics regarding the gate and laborers.
   * `greenhouse_farmer`: Sentry/refugee tending vines peacefully in the walipini.
4. **Items & Actions (`content/soma/items.json`):**
   * `dispatch_cylinder`: Inspectable item containing the survey document signed by *Kenji Soma*.
   * `baked_potato`: Food item used in the cutscene interaction.
   * `greenhouse_fruit`: Edible item that can be tasted, kept, or shared with Pip/Arthur.
5. **Quest Signals & Story Vars:**
   * `mission_watanabe_active = "true"` / `mission_watanabe_completed = "true"`
   * `clue_father_name_known = "true"`
   * `mission_gate_repair_active = "true"` / `mission_gate_repair_completed = "true"`
   * `clue_pip_eats_food = "true"`
   * `mission_greenhouse_active = "true"` / `mission_greenhouse_completed = "true"`
   * `clue_monsters_farm = "true"`
