# SOMA: Characters & Helper Bots

> *"Slot A: PIP. Slot B: BUMBLE. Powered by the Great Sun! Keep your helpers wound tight and your wall clean!"*  
> — Watchtower 7 Lower Maintenance Stencil

---

## 1. Overview & Thematic Role

In the Solar Dawn's alternate-history empire, the Imperial Japanese order triumphed in the mid-20th century and descended into an extreme technocratic sun-worshiping cult. To maintain the purity of the interior empire, the conquered peoples of the defeated Western powers (Americans, British, Soviets) are classified by Imperial edict not as humans, but as **Biological Mechanical Units (BMUs)** or **"Helper Bots."**

To insulate young pureborn wardens like **Soma** from the horrific reality of human enslavement:
* Conscripts are forced into heavy burlap hoods with painted cartoon smiles.
* Humiliating 14-inch hollow stamped-iron "wind-up keys" are welded to their cervical collars.
* High-voltage pneumatic shock collars enforce absolute obedience and suppress unapproved speech.
* Sensory conditioning and HUD overlays present them to Soma as cute, faithful toy robots (*"Pip"* and *"Bumble"*).

---

## 2. Character Profiles

### Pip — The Scout Bot / Railway Welder

* **Designation**: Helper Bot Model A (*"Pip"*)
* **Real Identity**: **Pyotr "Petya" Morozov** (age 19)
* **Origin**: Trans-Siberian railway maintenance apprentice from the occupied Amur/Vladivostok industrial corridor.
* **His "Crime"**: Convicted of *Unlawful Sympathy* for attempting to smuggle an electric heating element and dry hardtack to a freezing refugee encampment outside the wire.
* **Appearance Under the Mask**:
  * A gaunt, shivering youth with matted straw-blond hair and hollow, frightened blue eyes.
  * Hands scarred with chemical burns and welding marks.
  * Beneath his oil-soaked burlap smock, he wears threadbare Soviet quilted wool trousers tied with copper wire.
* **Psychological State**:
  * Terrified of death and physical punishment. His vocal cords are scarred from collar shocks, reducing his voice to choked, hoarse Russian whispers (*"Gospodi... derzhis..."*) and grunts.
  * In Soma's presence, he forces himself to emit clicking, robotic-sounding vocalizations to avoid triggering the warden's disciplinary reports.
  * Intensely focused on machine integrity; he understands that if the gate fails, Protocol Zero vaporizes the outpost.
* **Combat Role**: Field Engineer & Support.

---

### Bumble — The Bulldozer Bot / Heavy Quarryman

* **Designation**: Helper Bot Model B (*"Bumble"*)
* **Real Identity**: **Arthur "Artie" Kowalski** (age 54)
* **Origin**: A veteran American heavy industrial laborer and descendant of Allied Pacific POWs interned in northern Manchurian work camps.
* **His "Crime"**: Sentenced to the sacrificial border battalions after striking an Imperial labor overseer who was beating a sick teenage girl.
* **Appearance Under the Mask**:
  * A massive, broad-shouldered man built like a brick kiln, with scarred forearms and a frostbitten gray beard tucked into his heavy iron yoke.
  * Beneath his heavy burlap robe, fragments of faded US Navy work denim are visible.
  * His iron wrist cuffs are weighted, doubling as blunt striking implements.
* **Psychological State**:
  * Weary, stoic, and fiercely protective.
  * Speaks in a low, gravelly Detroit rumble through clenched teeth.
  * Treats Pyotr (Pip) like his own son, stepping between the terrified youth and any threat.
  * harbors no illusions about their fate, but views Soma with pity rather than malice—seeing him as an indoctrinated child who has no idea what he is participating in.
* **Combat Role**: Vanguard & Meatshield.

---

## 3. Skill & Directive Specifications

Built on Cinder's declarative skill and party systems ([`cinder-core/src/content/types/skills.rs`](file:///Users/li-hsuanlung/Projects/cinder/cinder-core/src/content/types/skills.rs) and [`party_defs.rs`](file:///Users/li-hsuanlung/Projects/cinder/cinder-core/src/content/types/party_defs.rs)):

### Pip's Skill Set (`bot_pip`)

1. **`wrench_strike` (Attack)**
   * **Target**: `single_enemy`
   * **Behavior**: Swings a heavy cast-iron pipe wrench with desperate speed, dealing standard physical strike damage.
2. **`field_repair` (Support / Gate Maintenance)**
   * **Target**: `self_actor`
   * **Behavior**: Active when Pip is assigned the `"repair"` directive. Pip uses welding rods and scrap iron from the gatehouse locker to weld stress fractures on the gate, restoring **+20 Gate Durability** per turn (up to maximum 100).
3. **`battery_boost` (Support / Shield Recharging)**
   * **Target**: `single_ally` (Soma)
   * **Behavior**: Reroutes an auxiliary power cell from his toolkit to overcharge Soma's Force Shield, restoring **+3 Shield**.

### Bumble's Skill Set (`bot_bumble`)

1. **`heavy_slam` (Attack / Counterattack)**
   * **Target**: `single_enemy`
   * **Behavior**: Slams forward with his immense mass and iron wrist cuffs to knock back charging breachers. Re-acts autonomously as a counterattack when attacked under `"guard"`.
2. **`intercept` (Defend / Human Shield)**
   * **Target**: `single_ally` (Soma)
   * **Behavior**: Under directive `"guard"`, Artie steps in front of incoming zombie attacks aimed at Soma, soaking the damage with his padded sackcloth and physical resilience before the strike hits the player.
3. **`brace_gate` (Defend / Chokepoint Wall)**
   * **Target**: `self_actor`
   * **Behavior**: Braces his massive bulk against the iron gate during enemy swarms, reducing battering damage dealt to the gate by 50%.

---

## 4. Party Directives & Commands

Soma commands the bots using standard party orders:
* `order bumble guard`: Artie takes up a defensive position, actively intercepting strikes aimed at Soma or Pip.
* `order pip repair`: Pyotr focuses on welding and reinforcing the iron gate, restoring lost durability each turn.
* `order all follow`: The bots fall in behind Soma when moving between rooms (subject to the gate being open/unlocked).
* `order all standby`: The bots hold their current positions.
