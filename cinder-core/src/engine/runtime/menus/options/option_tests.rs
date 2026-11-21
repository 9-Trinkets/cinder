use super::sort_panel_options;
use crate::engine::runtime::PanelOption;

#[test]
fn move_panel_options_are_sorted_by_title_then_id() {
    let mut options = vec![
        panel_option("west", "West"),
        panel_option("north-b", "North"),
        panel_option("east", "east"),
        panel_option("north-a", "North"),
    ];

    sort_panel_options(&mut options);

    assert_eq!(
        options
            .into_iter()
            .map(|option| option.id)
            .collect::<Vec<_>>(),
        vec!["east", "north-a", "north-b", "west"]
    );
}

fn panel_option(id: &str, title: &str) -> PanelOption {
    PanelOption {
        id: id.to_string(),
        title: title.to_string(),
        command: id.to_string(),
        menu_text: title.to_string(),
        group: None,
    }
}
