# SOMA: World, Setting & Watchtower 7

> *"The Wall keeps the warmth in and the monsters out. Keep your post clean, Junior Ranger!"*  
> — Watchtower 7 Stencil

---

## 1. The Setting: Simple, Timeless Dystopia

*SOMA* is set in a stark, timeless winter dystopia—stripped of heavy real-world historical lore so the contrast between **cartoon cheer** and **human suffering** stays front and center.

* **The Empire:** Controls the heated interior behind massive concrete border walls. Its propaganda frames authoritarian control as a bright, cheerful children's adventure under a smiling Sun emblem.
* **The Great Wall:** An endless line of weathered gray concrete and granite dividing the warm cities from the freezing wilderness, watched by isolated two-story sentry towers.
* **The Frozen Wastes:** The bitter, snow-swept expanse outside the wall where displaced civilians and starving families struggle to survive the cold.

---

## 2. The Loyalty Chip & Soma's Past

To keep young border sentries compliant when ordered to turn away—or shoot—starving civilians:

* **The Loyalty Chip:** A small subcutaneous neural device implanted behind a sentry's right temple. It actively filters sight and sound into a colorful Saturday-morning cartoon while suppressing natural empathy.
* **Kenji & Keiko (Soma's Parents):** Ordinary citizens who **refused to install the Loyalty Chip** and secretly worked with an underground resistance group to help refugees and build a chip-shutoff transmitter.
* **Soma's Implantation:** After Imperial agents took his parents away, young Soma was forcibly implanted with a Loyalty Chip and posted alone to **Watchtower 7**.
* **External Shutoff:** The chip's filter is strong enough to rationalize away small contradictions on its own. It takes a **physical shutoff pulse** from a resistance transmitter to kill the chip—causing Soma to black out briefly and wake up to unfiltered reality.

---

## 3. The Refugees (Outside the Wall)

### Through the Loyalty Chip
* **Appearance:** Goofy, bulbous purple and green *Slime Sprouts* and *Slime Stalkers* shambling out of the mist.
* **Audio:** Alien hisses, squelches, and gurgling squeaks.
* **Framing:** Mindless "bio-creeps" trying to ruin the clubhouse.

### Unchipped Reality
* Desperate, freezing families in layered rags, patched coats, and worn boots trying to reach shelter behind the Wall.
* The "husks" Soma clears from the ditch and feeds into the furnace are the frozen bodies of people who fell in the snow.
* Small personal items—a carved wooden sparrow, a child's coat, a handwritten family diary—quietly betray the truth to the player long before Soma's chip is shut off.

---

## 4. Watchtower 7 & The Exterior

Watchtower 7 is a brutalist concrete border post hastily dressed in chipped yellow paint and cheerful stencils.

```
[ Level 2: Roof Ledge (watchtower_top) ]
  • Iron gun mount overlooking the ditch
  • Flared brass megaphone horn
  • Soma's bunk, desk, and tiny onion seedling in a tin can
                │
         (Iron Stairs)
                │
[ Level 1: Gatehouse (gatehouse_lower) ]
  • Two iron holding stalls ("SLOT A: PIP", "SLOT B: BUMBLE")
  • Heavy iron portcullis & manual gate lever
  • Cast-iron reclamation furnace (crematorium kiln)
  • Gatehouse control box (holds the Collar Master Key)
                │
           (Iron Gate)
                │
[ Exterior Nodes ]
  • The Wall Base (exterior_gate) — dark threshold beneath the wall
  • The Ditch (exterior_ditch) — sunken snow moat & mine trap zone
  • The Edge of the Mist (exterior_mist) — boundary of the searchlights
      ├── West → Makeshift Shelter (makeshift_shelter) [Act 2 Scout]
      └── North → Signal Clearing (signal_clearing) [Act 3 Scientist]
```

---

## 5. The Fail-Safe: Protocol Zero

Beneath the flagstones of the gatehouse sits a sealed steel demolition drum wired into the tower's security relay:
* **Breach Trigger:** If hostiles force their way into `gatehouse_lower`, Protocol Zero detonates the tower immediately.
* **Dead-Chip Trigger (Act 4):** When Command detects that Soma's Loyalty Chip has gone offline, the megaphone drops its cartoon cheer and starts a **turn-based purge countdown**—forcing Soma to unlock Toby and Sam's collars, raise the gate, and escape into the snow before Watchtower 7 blows.
