export interface MovieFrameData {
  text: string
  duration_ms: number
  /** A line set apart above the text, such as a date. */
  heading?: string
  /** Background tint for this frame: a theme color name or a CSS color. */
  tint?: string
  /** Text color for this frame. Empty keeps the card's. */
  text_color?: string
  /** A slow layer for this frame. Empty keeps the card's. */
  ambient?: string
  /** Hold the frame until the player clicks or taps. */
  wait_for_click?: boolean
}

/** Look of a card movie. Empty settings use the pack theme. */
export interface MovieCardData {
  background: string
  text_color: string
  font: string
  align: string
  ambient: string
  reveal: string
  fade_ms: number
}

export interface MovieData {
  title: string
  /** `card` (cards in the pack's look covering the transcript). */
  style: 'card'
  card: MovieCardData
  frames: MovieFrameData[]
  narrative_lines: NarrativeLine[]
  paced?: boolean
}

export type LineKind =
  | 'narration'
  | 'heading'
  | 'player'
  | 'error'
  | 'system'
  | 'channel'
  | 'speech'
  | 'note'

export interface NarrativeLine {
  kind: LineKind
  text: string
  speaker?: string
  target?: string
}

export interface PendingTransitionInfo {
  floor_number: number
  heading: string
  subtitle: string
}

export interface CommandResponse {
  lines: NarrativeLine[]
  game_over: boolean
  movie: MovieData | null
  ui_snapshot: UiSnapshot | null
  paced?: boolean
  pending_transition?: PendingTransitionInfo | null
}

export interface LocaleItem {
  code: string
  label: string
}

export interface ObjectiveItem {
  stage_id?: string
  summary: string
  message: string
  quest_id?: string
  quest_title?: string
  quest_kind?: 'main' | 'side' | string
}

export interface QuestItem {
  quest_id: string
  title: string
  kind: string
  status: 'active' | 'completed' | 'failed'
  summary: string
  message: string
  patron?: string
  target_floor?: number
  progress?: string
  reward_summary?: string
  ready_to_turn_in?: boolean
  lore?: string
  arc_title?: string
  chain_step?: number
}

export interface MenuOptionItem {
  id: string
  title: string
  menu_text: string
}

export type ActionTone = 'neutral' | 'observe' | 'move' | 'combat' | 'social' | 'craft' | 'item'

export interface ActionBarAction {
  id: string
  label: string
  tone?: ActionTone
  panel?: string
  panel_config?: PanelConfigData
  shortcut?: number
  cooldown_remaining?: number
  direct_command?: string
}

export interface PanelConfigData {
  title: string
  prompt: string
  data_source:
    | 'actors_in_room'
    | 'exits'
    | 'features'
    | 'craftable_items'
    | 'loose_room_items'
    | 'inventory_items'
    | 'follow_actors'
    | 'teleport_anchors'
    | 'actor_interactions'
    | 'feature_interactions'
    | 'ranged_targets'
    | 'castable_skills'
    | (string & {})
  on_select: 'execute_command' | 'prefill_input'
  /** 'list': one option per row, in the player's own words. */
  layout?: 'list' | string
}

export interface PanelOptionData {
  id: string
  title: string
  subtitle?: string
  command?: string
  disabled?: boolean
  selected?: boolean
  group?: string
  panel?: string
  prefill?: string
  count?: number
}

export interface OverflowAction {
  id: string
  label: string
  group: string
  group_label?: string
  usage: string
  panel?: string
  panel_config?: PanelConfigData
}

export interface LookOptionData {
  id: string
  title: string
  command: string
  /** Heading of the item group this option is listed under, e.g. "Journal". */
  group?: string
}

export interface ActiveMenuData {
  prompt: string
  options: MenuOptionItem[]
  max_selections?: number
  min_selections?: number
  selected_ids?: string[]
}

export interface InventoryItem {
  label: string
  count: number
  /** Set for loose room items or inventory items so the UI can dispatch commands. */
  id?: string
  usable?: boolean
  equippable?: boolean
  use_command?: string
  use_label?: string
  /** Heading of the item group this item is listed under, e.g. "Journal". */
  group?: string
  items?: InventoryItem[]
}

export interface EquippedItem {
  slot: string
  label: string
  id?: string
}

export type SkillKind = 'attack' | 'defend' | 'heal' | 'spell' | 'passive' | 'support'

export interface PartySkill {
  id: string
  label: string
  kind: SkillKind | null
  level?: number
}

export interface PlayerSkillItem {
  id: string
  label: string
  kind?: SkillKind | null
  level: number
  sp: number
  sp_level_min: number
  sp_level_max: number
  scalar_summary: string
}

export interface PartyMember {
  id: string
  label: string
  title?: string
  level: number
  hp: number
  hp_max: number
  order: string
  order_panel: string
  inventory?: InventoryItem[]
  equipped_items?: EquippedItem[]
  skills?: PartySkill[]
  in_room?: boolean
}

export interface StatValue {
  id: string
  value: number
}

export interface CurrencyBalance {
  label: string
  amount: number
}

export interface PlayerStatus {
  hp: number
  hp_max: number
  mp?: number
  mp_max?: number
  attack?: number
  defense?: number
  currency?: CurrencyBalance
  stats: StatValue[]
  level: number
  xp: number
  xp_max: number
  level_label?: string
  xp_label?: string
}

export interface MinimapRoom {
  id: string
  label: string
  x: number
  y: number
  current: boolean
  visited: boolean
  has_teleport?: boolean
  has_stairs?: boolean
  ally_count?: number
  hostile_count?: number
  ally_names?: string[]
  hostile_names?: string[]
}

export interface MinimapConnection {
  from: string
  to: string
}

export interface MinimapData {
  id: string
  label: string
  fully_revealed: boolean
  visited_count: number
  total_count: number | null
  rooms: MinimapRoom[]
  connections: MinimapConnection[]
  entity_tracking?: boolean
  has_teleports?: boolean
  has_stairs?: boolean
}

export interface RelationshipPair {
  actor_a: string
  actor_b: string
  connection: number
  attraction: number
  safety: number
}

export interface ThemeDefinition {
  base: string
  surface: string
  overlay: string
  muted: string
  text: string
  love: string
  gold: string
  rose: string
  pine: string
  foam: string
  iris: string
  highlight_high: string
  crafted_highlight: string
  crt_glow: string
  crt_dim: string
  crt_bez: string
  font_prose?: string
  font_mono?: string
  font_hand?: string
}

export interface UiSnapshot {
  pack_id: string
  turn_number: number
  title: string
  time_label: string
  npc_tick_interval_ms: number
  day_number: number
  current_room_name: string
  current_room_floor?: string
  followed_actor_name: string | null
  help_text: string
  about_body: string
  current_locale: string
  locale_options: LocaleItem[]
  objectives: ObjectiveItem[]
  quests: QuestItem[]
  objective_message: string
  secrets_found: number
  secrets_total: number
  rooms: MenuOptionItem[]
  follow_options: MenuOptionItem[]
  show_player_input: boolean
  show_clock?: boolean
  action_bar_actions: ActionBarAction[]
  overflow_actions: OverflowAction[]
  sidebar_actions?: string[]
  look_options: LookOptionData[]
  interactable_labels: string[]
  transcript_highlight_labels?: string[]
  talk_options: MenuOptionItem[]
  panel_options: Record<string, PanelOptionData[]>
  active_menu: ActiveMenuData | null
  game_over?: boolean
  inventory: InventoryItem[]
  equipped_items: EquippedItem[]
  party: PartyMember[]
  player: PlayerStatus
  skills?: PlayerSkillItem[]
  minimap: MinimapData | null
  sidebar_sections: string[]
  current_room_items: InventoryItem[]
  relationship_pairs: RelationshipPair[]
  theme: ThemeDefinition
  pending_transition?: PendingTransitionInfo | null
  ui_text: {
    language_name: string
    menu_button_label: string
    shell_menu_title: string
    help_label: string
    resume_label: string
    about_label: string
    exit_label: string
    language_menu_label: string
    room_switcher_label: string
    room_switcher_title: string
    follow_actor_title: string
    about_body: string
    language_modal_title: string
    modal_close_hint: string
    commands_panel_title: string
    commands_panel_empty: string
    commands_group_other: string
    commands_group_support: string
    commands_group_act: string
    look_panel_title: string
    look_group_room: string
    look_group_things: string
    look_group_items?: string
    quests_sidebar_label?: string
    quests_menu_title?: string
    quests_active_label?: string
    quests_completed_label?: string
    quests_failed_label?: string
    quests_empty?: string
    look_group_people: string
    look_group_party?: string
    room_items_sidebar_label: string
    minimap_sidebar_label: string
    minimap_revealed_label: string
    minimap_charted_label: string
    trace_mark_present_label: string
    talk_panel_title: string
    talk_panel_prompt: string
    menu_option_list_title: string
    channel_header_label?: string
    exit_confirm_title: string
    exit_confirm_body: string
    shell_menu: {
      items: { id: string; label: string; children?: { id: string; label: string }[] }[]
    }
    [key: string]: unknown
  }
}
