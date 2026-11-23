# SOMA: Characters & Companions

> *"Slot A: PIP. Slot B: BUMBLE. Powered by the Great Sun! Keep your helpers wound tight and your wall clean!"*  
> — Watchtower 7 Lower Maintenance Stencil

---

## 1. Overview & The Loyalty Chip Filter

Through Soma's **Loyalty Chip**, his two companions appear as loyal clockwork automatons from a cheerful Saturday-morning cartoon: **Helper Bot Model A ("Pip")** and **Helper Bot Model B ("Bumble")**, complete with bright yellow chassis, chirpy telemetry, and clockwork helper tools.

**The Grounded Reality:**
* They are **not robots**. They are two exhausted, starving human penal laborers locked into heavy iron neck shackles bolted into the cold stone walls of the lower gatehouse under high-voltage shock collars.
* **They do not play along with a game.** They do not pretend to be machines. They are terrified of an armed, chipped sentry who smiles inappropriately, repeats cheerful cartoon slogans, and holds a loaded military rifle.
* They speak carefully, quietly, and sparingly. The audio filter of Soma's Loyalty Chip translates their fearful Russian whispers, coughs, and grunts into synthesized bot chimes and telemetry hums.

---

## 2. Character Profiles

### Commander Soma (相馬) — The Sentry
* **Identity:** A Japanese youth, approximately 16–17 years old.
* **Backstory & Parents:**
  * Born to **Kenji and Keiko Soma**, respected rail engineers and medics in the northern settlements.
  * When the Empire mandated Loyalty Chips to condition citizens into supporting the blockade and extermination of refugees, his parents **refused to install the chip** and secretly aided the underground refugee resistance.
  * Following his parents' capture and execution, the Empire seized young Soma, forcibly implanted a **Loyalty Chip** behind his temple to eradicate his family's rebellion, and posted him as a solitary sentry at Watchtower 7.
* **Role:** Lone sentry at Watchtower 7, serving eighteen months of isolated duty.
* **Gear:** 
  * Heavy padded white-and-yellow military winter coat (weathered, stained with soot and grease).
  * Standard imperial bolt-action rifle (Arisaka-pattern) with wooden stock, iron sights, and heavy kickback (rendered by the chip as a *"Solar Zapper"*).
  * Steel riot shield for close-quarters gate defense (rendered by the chip as a *"Force Shield"*).
* **Conditioning:** 
  * Controlled by the state-mandated Loyalty Chip, which floods his neural receptors with synthetic comfort and dopamine rewards for following orders.
  * Desperately eager to earn praise from the disembodied voice in the rooftop megaphone.

---

### Pyotr "Petya" Morozov — Conscript A ("Pip")
* **Designation in Soma's Mind:** Helper Bot Model A (*"Pip"*)
* **Real Identity:** **Pyotr Morozov** (age 19)
* **Origin:** A Russian railway apprentice from the occupied Amur industrial corridor.
* **His "Crime":** Convicted of unlawful sympathy for attempting to smuggle an electric heating coil and hardtack to a freezing civilian group outside the perimeter.
* **Appearance & Condition:**
  * A gaunt, trembling youth with matted straw-blond hair and hollow, frightened blue eyes.
  * Hands covered in chemical burns, frostbite blisters, and welding scars.
  * Wears a threadbare, oil-stained Soviet quilted wool jacket (*vatnik*) and patched trousers tied with wire.
* **Dynamic with Chipped Soma:**
  * Terrified that Soma will panic or that Command's shock leads will trip.
  * Speaks in hoarse, chattering Russian whispers (*"Gospodi... derzhis..."*). When Soma approaches, Pyotr freezes in place to avoid sudden movements.
  * Understands the gate mechanisms and knows that if the gate falls, Protocol Zero will kill them all.
* **Combat / Practical Role:** Mechanical maintenance, iron gate welding, and support.

---

### Arthur "Artie" Kowalski — Conscript B ("Bumble")
* **Designation in Soma's Mind:** Helper Bot Model B (*"Bumble"*)
* **Real Identity:** **Arthur Kowalski** (age 54)
* **Origin:** A veteran American industrial mechanic and sailor stranded in the Far East when the Pacific and Siberian borders closed.
* **His "Crime":** Sentenced to the penal frontier after striking an imperial overseer who was beating a sick young laborer.
* **Appearance & Condition:**
  * A massive, barrel-chested laborer with scarred forearms and a frostbitten gray beard.
  * Wears a ragged sheepskin vest over faded US Navy work denim.
  * Heavy iron wrist cuffs linked by a short chain.
* **Dynamic with Chipped Soma:**
  * Stoic, protective, and weary.
  * Speaks in a low, gravelly Detroit rumble through his teeth: *"Easy, kid. We're right here. Watch where you point that muzzle."*
  * Treats young Pyotr like his own son, physically stepping between the boy and any danger.
  * Harbors no hatred toward Soma; he views the boy with profound pity as a brainwashed, chipped victim who has no idea what he is doing.
* **Combat / Practical Role:** Heavy physical vanguard, gate bracing, and physical human shield.

---

## 3. Skill & Directive Specifications

Built on Cinder's declarative skill and party systems:

### Pyotr's Skill Set (`bot_pip`)
1. **`wrench_strike` (Attack)**:
   * Swings a heavy cast-iron pipe wrench with desperate speed to defend himself.
2. **`field_repair` (Support / Gate Maintenance)**:
   * Uses welding rods and scrap iron from the gatehouse locker to weld stress fractures on the gate, restoring **+20 Gate Durability**.
3. **`heal` (First Aid / Wrench Rest):**
   * Uses clean rags and snow-water to bandage wounds and restore physical vitality.

### Arthur's Skill Set (`bot_bumble`)
1. **`heavy_slam` (Attack / Counterattack)**:
   * Slams forward with his massive frame and iron-cuffed forearms to knock back charging breachers. Counterattacks automatically when guarding.
2. **`intercept` (Defend / Human Shield)**:
   * Under directive `"guard"`, Arthur steps in front of attacks aimed at Soma or Pyotr, absorbing the blow with his heavy build and sheepskin padding.
3. **`brace_gate` (Defend / Chokepoint Wall)**:
   * Braces his massive bulk against the iron gate during swarms to reduce battering damage by 50%.

---

## 4. Party Directives & Commands

Soma directs Arthur and Pyotr using standard party orders:
* `order bumble guard`: Arthur takes up a defensive position, actively intercepting strikes aimed at Soma or Pyotr.
* `order pip repair`: Pyotr focuses on welding and reinforcing the iron gate, restoring lost durability.
* `order all follow`: They accompany Soma when moving between rooms (if the gate is open and they are unchained).
* `order all standby`: They hold their current positions.
