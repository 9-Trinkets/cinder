use cinder_core::content::loader::load_named_pack;

#[test]
fn isla_pack_loads_and_validates() {
    let pack = load_named_pack("isla", Some("en"))
        .unwrap_or_else(|e| panic!("isla pack failed to load: {e}"));
    assert!(!pack.rooms.is_empty(), "isla: rooms absent");
    assert!(!pack.actors.is_empty(), "isla: actors absent");

    let zh_pack = load_named_pack("isla", Some("zh-TW"))
        .unwrap_or_else(|e| panic!("isla zh-TW pack failed to load: {e}"));
    assert!(!zh_pack.rooms.is_empty(), "isla zh-TW: rooms absent");
    assert!(!zh_pack.actors.is_empty(), "isla zh-TW: actors absent");
}
