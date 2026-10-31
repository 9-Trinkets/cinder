use cinder_core::content::loader::load_named_pack;
use cinder_core::content::types::MovieStyle;

#[test]
fn ella_pack_loads_and_validates() {
    for locale in ["en", "zh-TW"] {
        let pack = load_named_pack("ella", Some(locale))
            .unwrap_or_else(|e| panic!("ella pack failed to load for {locale}: {e}"));
        assert!(!pack.rooms.is_empty(), "ella: rooms absent for {locale}");
        assert!(!pack.actors.is_empty(), "ella: actors absent for {locale}");
        assert_eq!(pack.movies.len(), 3, "ella: expected 3 movies for {locale}");
        for movie in &pack.movies {
            assert_eq!(movie.style, MovieStyle::Card, "ella: expected Card style");
            assert_eq!(movie.frames.len(), 1, "ella: expected 1 frame per movie");
            for frame in &movie.frames {
                assert!(!frame.heading.is_empty(), "ella: frame heading is empty");
            }
        }
    }
}
