use rand::{Rng, SeedableRng, rngs::StdRng, seq::SliceRandom};

const OPENING_SOUNDS: &[&str] = &[
    "Ah", "Br", "Ch", "Dra", "Fe", "Gha", "Ivo", "Jhe", "Kel", "Lu", "Mav", "Nes", "Or", "Pha",
    "Qu", "Rhu", "Shi", "Th", "Ur", "Vae", "Wen", "Ysa", "Zho",
];
const CADENCES: &[&str] = &[
    "one syllable",
    "two syllables with an open vowel ending",
    "two syllables with a firm consonant ending",
    "three syllables",
];

pub(super) fn npc_name_briefs(seed: u64, count: usize) -> String {
    let mut rng = StdRng::seed_from_u64(seed);
    let sounds = OPENING_SOUNDS
        .choose_multiple(&mut rng, count)
        .copied()
        .collect::<Vec<_>>();
    sounds
        .into_iter()
        .enumerate()
        .map(|(slot, sound)| {
            let cadence = CADENCES[rng.gen_range(0..CADENCES.len())];
            format!("{}. Opening sound {sound}; {cadence}.", slot + 1)
        })
        .collect::<Vec<_>>()
        .join("\n")
}
