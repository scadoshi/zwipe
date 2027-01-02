//! The Magic pieces of the Zwipe UI, over [orangui](https://github.com/scadoshi/orangui).
//!
//! orangui is the generic kit: themes, panels, nav, charts, the entrance
//! effects and the app and site kits. This crate re-exports, by name, the
//! orangui items `zwiper` (the app) and `zite` (the site) use, so they keep one
//! import path, and adds what needs `zwipe-core`: [`CardDetails`], [`CardRow`] and the `CardListFold` that holds a list of them, with Show more ([`ListMore`]) and its [`MoreGhostRows`],
//! [`CardRoleChips`], [`RoleTags`], [`OtagDef`], [`KeywordChips`],
//! [`OracleText`], [`FlippableCardImage`], [`ChangelogFilters`] and
//! [`ChangelogReleases`], the deck charts ([`TagCounts`], [`DeckColors`], [`TypesLine`], [`ManaCurve`],
//! [`RoleOdds`], [`ChartLabel`], with [`Fold`] and [`SeeMore`] behind their
//! long rows), the deck page the sites share ([`DeckPage`],
//! [`DeckHead`], [`FeaturedCard`], [`DeckControls`], [`DeckBand`],
//! [`DeckFold`] and [`sections`]), and the [`hint`]
//! renderer that draws zwipe-ui's typed hint copy. orangui's [`icons`] and
//! dock come through by name like the rest of the kit. The pieces the two
//! clients' chrome shares sit here too: [`MenuSection`], the main menu's
//! section list, and Home's [`HomePage`] with its parts ([`HomeCounts`], [`HomeHand`],
//! [`HomeRecentDecks`], [`HomeExplore`], [`HomeColors`] and [`HomeWeek`]) and [`ColorsEmpty`], the line the
//! colors show before any deck has a card.
//! [`SiteFooter`] is zwipe.net's footer, which the web app draws too.
//!
//! Styling ships as string constants to inline through `document::Style`.
//! orangui's sheets come through as they are; [`MAGIC_CSS`] holds this crate's
//! own rules (oracle text, keyword chips, card rows, the flippable card image,
//! the changelog, the color bars, the mana colors and the mana glyph inside a
//! chip). **CSS cascade order
//! matters:** `THEMES_CSS`, then `COMPONENTS_CSS`, then `MAGIC_CSS`, then
//! `APP_CSS` or `SITE_CSS`, then [`SCREENS_CSS`] in the app and the web, then
//! the host's own stylesheet, so component rules
//! resolve theme variables and host rules override shared defaults at equal
//! specificity.
//!
//! The hosts hold orangui's [`ThemeConfig`]; [`theme_from_settings`] builds
//! it from a user's saved settings, and a test in `theme.rs` keeps
//! zwipe-core's theme list equal to orangui's.
//!
//! These components deliberately depend only on base `dioxus` (no platform
//! features), orangui, `zwipe-core` and `zwipe-ui`, so any Dioxus target can
//! consume them. The `toast` feature enables orangui's toast stack with
//! `use_toast`, `Toasts` and `ToastOptions`, and `links` its in-app browser
//! (`open_url`, `use_in_app_links`).

mod account_lists;
mod activity_parts;
mod auth_forms;
mod back_arrow;
mod back_online;
mod badge_ease;
mod buy;
mod card_actions;
mod card_column;
mod card_details;
mod card_details_sheet;
mod card_face_buttons;
mod card_filter;
mod card_group;
mod card_icon_button;
mod card_lift;
mod card_motion;
mod card_proxy;
mod card_results_grid;
mod card_role_chips;
mod card_row;
mod card_search;
mod card_sheen;
mod card_skeleton;
mod card_stack;
mod card_stats_widget;
mod card_tilt;
mod change_fields;
mod changelog;
mod charts;
mod chip_ghost;
mod chip_table;
mod clear_x;
mod clone_name_input;
mod commander_quick_add;
mod compact_field;
mod confirm_words;
mod copy_room;
mod counts_strip;
mod cover_flow;
mod cut_text;
pub mod data_action;
mod data_bar;
mod deck_cards_view;
mod deck_charts_ghost;
mod deck_colors;
pub mod deck_cursor;
mod deck_drawer;
mod deck_entry;
mod deck_fold_ghost;
mod deck_form;
mod deck_group;
mod deck_head_ghost;
mod deck_hover_keys;
mod deck_list_controls;
mod deck_list_create;
mod deck_list_empty;
mod deck_list_ghost;
mod deck_more_menu;
mod deck_page;
mod deck_stats;
mod deck_warning_row;
mod details_eye;
mod dock_count;
mod dock_filter;
mod docked_details;
mod drawer_sheet;
mod drawer_swap;
mod dynamic_focus;
mod dynamic_swipe;
mod entry_ease;
mod export_drawer;
pub mod featured_strip;
mod finish_toggle;
mod flagged;
mod flippable_card_image;
mod fold;
mod from_row;
mod ghost_card;
mod group_buy;
mod guides;
mod head_fade_hold;
mod heat_cells_ghost;
mod held_confirm_dialog;
pub mod hint;
mod home_colors;
mod home_counts;
mod home_explore;
mod home_hand;
mod home_page;
mod home_recent_decks;
mod home_week;
mod hover_stack;
mod hover_tilt;
mod identity_pips;
mod import_drawer;
mod kept;
mod kept_scroll;
pub mod keys;
mod keyword_chips;
pub mod known_decks;
mod layer_presence;
mod leave_prompt;
pub mod list_end;
mod list_more;
mod load_failed;
mod logo_art;
mod logout_dialog;
mod long_value;
mod mana_fill;
mod match_pane;
mod maybeboard_controls;
mod media;
mod media_frame;
mod meld;
mod menu_foot;
mod menu_section;
mod mode_switch;
mod more_ghost_rows;
mod more_menu;
mod my_counts;
mod no_match;
mod opening;
mod opening_art;
mod oracle_tag_dictionary;
mod oracle_tag_examples;
mod oracle_text;
mod overlay_wait;
mod password_fields;
mod pick_row;
mod picker_search;
mod picker_sheet;
mod plain_section;
mod playstyle_empty;
mod playstyle_parts;
mod popout;
mod press_slop;
mod pressable;
mod printing_face;
mod printing_sheet;
mod remount;
pub mod render_count;
mod result_chips_ghost;
pub mod results_place;
mod role_odds;
mod role_tags;
mod root_model;
pub mod screen_return;
mod screen_task;
mod screen_title;
mod segment_bar;
mod send_to;
mod set_cards;
mod set_chip;
mod set_list;
mod settings_lists;
mod settings_previews;
pub mod settle;
mod share_url;
mod site_footer;
mod sleep;
mod sort_direction_chips;
mod stack_push;
mod stacks_ghost;
mod staple_decks_chip;
mod stats_strip_ghost;
mod step_glyph;
mod suggested_bolt;
mod suggestion_reasons;
mod swipe_labels;
mod swipe_lean;
mod swipe_panel;
pub mod swipe_stack;
mod tag_counts;
mod tag_selector;
mod target_bars;
#[cfg(test)]
mod test_render;
mod theme;
#[cfg(feature = "toast")]
mod toast_bridge;
mod toast_screen;
pub mod tune;
mod turn_mark;
mod two_sided;
mod type_icon;
mod types_line;

pub use account_lists::{AccountLists, AccountShown};
pub use activity_parts::{
    ActivityHeatmap, ActivityPassesGhost, ActivityRatesGhost, ActivityTotalsGhost,
    ActivityYearGhost, OutcomeTable, OutcomeTotals,
};
pub use auth_forms::{AuthPress, CheckEmail, ForgotForm, LoginForm, RegisterErrors, RegisterForm};
pub use back_arrow::{BackArrow, FoldCaret};
pub use back_online::use_back_online;
pub use badge_ease::BADGE_EASE_JS;
pub use buy::{CART, CartButton, StoreDialog, store_actions};
pub use card_actions::{CardEdit, CardEditButtons};
pub use card_column::{CardColumn, prints_sideways};
pub use card_details::{
    CardDetails, CardDetailsCost, CardDetailsPanel, CardDetailsPanelSkeleton, card_face_count,
    next_card_face, share_face, turn_face, use_shared_face,
};
pub use card_details_sheet::CardDetailsSheet;
pub use card_filter::{CardFilterPanel, DictionarySlot, OPEN_SECTION_SCROLL_JS, open_at_name};
pub use card_group::{GroupTitle, HeadingLevel, TailPlace, group_tail, split_count};
pub use card_icon_button::{
    CardIconButton, FLAG, FLAG_LABEL, FLAG_ON, FlagButton, FlagMark, IMAGE_ICON, IMAGE_LABEL,
    ImageButton, MELD, STAR, STAR_ON, StarButton, StarMark, UNFLAG_LABEL, USER_PLUS,
};
pub use card_lift::{CARD_LIFT_MS, CardLift, LiftReopen, use_card_lift, use_lift_reopen};
pub use card_motion::{MOTION_JS, use_card_motion};
pub use card_proxy::{CardProxy, FIT_JS as CARD_PROXY_FIT_JS, ProxyFace, use_card_proxy_fit};
pub use card_results_grid::{CardResultsGrid, CardResultsGridGhost};
pub use card_role_chips::CardRoleChips;
pub use card_row::CardRow;
pub use card_search::{
    CardSearch, CardSearchBar, HEADER_ALWAYS, NAV_GROWN_PX, SEARCH_ICON, SearchHost,
    focus_card_search, use_card_search, use_page_query,
};
pub use card_sheen::{
    CardSheen, CopyFinishes, SheenMotion, copy_finishes, use_copy_finish, use_pile_finishes,
    use_shown_finish,
};
pub use card_skeleton::CardSkeleton;
pub use card_stack::{CardStack, StackCard};
pub use card_stats_widget::{
    CardStatsFolds, CardStatsGhost, CardStatsList, CardStatsSource, CardStatsWidget, StatsPlace,
};
pub use change_fields::{ChangeFields, change_focus};
pub use changelog::{
    Changelog, ChangelogCollapseAll, ChangelogFilters, ChangelogReleases,
    Filter as ChangelogFilter, Revealed as ChangelogRevealed,
};
pub use charts::{ChartLabel, ManaCurve};
pub use chip_ghost::{ChipGhost, ChipGhostItem, ChipRowGhost, IconButtonGhost};
pub use chip_table::{ChipTable, ChipTableGhost, ChipTableGhostRow, ChipTableRow};
pub use clear_x::ClearX;
pub use clone_name_input::CloneNameInput;
pub use commander_quick_add::{CommanderQuickAdd, QuickAddGhost};
pub use compact_field::CompactField;
pub use confirm_words::ConfirmWords;
pub use copy_room::{CopyRoom, can_add_copy};
pub use counts_strip::CountsStrip;
pub use cover_flow::{CoverFlow, FlowMelds};
pub use data_bar::{DataBar, DataBarGhost};
pub use deck_cards_view::{
    CardsViewSwitch, DRAWER_CLASSES, DeckCardsView, DeckEditActions, DeckRow, DeckRowHost,
    DeckStackDrawer, DeckStacks, OnPrinting, StackDetails, deck_sections, use_stack_details,
    use_stack_details_sync,
};
pub use deck_colors::DeckColors;
pub use deck_drawer::{DeckDrawerBody, DeckDrawerGhost, DeckDrawerSheet, DeckOpener};
pub use deck_entry::{DeckEntry, DeckGroups, DeckUngrouped};
pub use deck_fold_ghost::{DeckBandsGhost, DeckFoldGhost};
pub use deck_form::{
    DeckFields, DeckFormPickers, DeckFormSkeleton, DeckTargetsDrawer, DiscardAsking, TargetsEditor,
    TargetsSave, show_price_error, use_targets_editor,
};
pub use deck_group::DeckGroupSection;
pub use deck_head_ghost::{DeckHeadGhost, FeaturedRowGhost, GhostPhrase, GhostWords};
pub use deck_hover_keys::{DeckHoverKeys, use_deck_hover_keys};
pub use deck_list_controls::DeckListControls;
pub use deck_list_create::CreateDeckButton;
pub use deck_list_empty::DeckListEmpty;
pub use deck_list_ghost::{DeckListControlsGhost, DeckListGhost, DeckRowsGhost, DeckShapesGhost};
pub use deck_more_menu::DeckMoreActions;
pub use deck_page::{
    DeckBand, DeckControls, DeckControlsGhost, DeckEmpty, DeckFacts, DeckFeatured, DeckFold,
    DeckHead, DeckPage, DeckSection, DeckViewSwitch, DeckViewSwitchGhost, FeaturedCard, GroupFold,
    NO_CARDS, sections,
};
pub use deck_stats::{
    BudgetBody, CardsBody, CurrencyChips, DeckStats, InfoRow, ManaBody, StatHints, StatTopic,
    TagsBody, average_pt, charted, first_folded, use_stat_hints,
};
pub use deck_warning_row::{DeckUnpricedRow, DeckWarningFix, DeckWarningRow, WarningRowKind};
pub use details_eye::{DetailsEye, DockEye, use_details_eye};
pub use dock_count::{DockButtonGhost, DockCountGhost};
pub use dock_filter::DockFilter;
pub use docked_details::DockedDetails;
pub use drawer_sheet::{DrawerEdge, DrawerSheet, use_content_held};
pub use dynamic_swipe::{DynamicSwipe, Gesture, Throw, use_dynamic_swipe};
pub use entry_ease::{ENTRY_MS, Entry, EntryEase, EntryPhase, keyed_by_text, use_entries};
pub use export_drawer::ExportDrawer;
pub use flagged::{Flagged, is_flagged};
pub use flippable_card_image::{FlipControls, FlippableCardImage, reset_image_ease};
pub use fold::{FOLD_AT, Fold, SeeMore, fold_split};
pub use from_row::{FromRow, FromSource, LastRow};
pub use ghost_card::{CardGhost, CardImageGhost, CardPageDockGhost, CardRowGhost, GhostCard};
pub use group_buy::{GroupBuy, GroupBuyDialog, use_group_buy};
pub use guides::{GuideArticle, GuideIndex, replace_search_js};
pub use head_fade_hold::use_after_head_fade;
pub use heat_cells_ghost::HeatCellsGhost;
pub use held_confirm_dialog::HeldConfirmDialog;
pub use home_colors::{ColorsEmpty, HomeColors};
pub use home_counts::HomeCounts;
pub use home_explore::HomeExplore;
pub use home_hand::{HAND_REFOCUS, HandLiftGo, HandLiftLabel, HomeHand};
pub use home_page::HomePage;
pub use home_recent_decks::HomeRecentDecks;
pub use home_week::HomeWeek;
pub use hover_stack::{HoverStack, HoverStackHost, use_hover_stack};
pub use hover_tilt::{HOVER_TILT_CLASS, use_hover_tilt};
pub use identity_pips::{IdentityPips, PipChipFace};
pub use import_drawer::ImportDrawer;
pub use kept::{KeptChips, KeptHistory, use_kept, use_kept_if, use_kept_open};
pub use kept_scroll::use_kept_scroll;
pub use keyword_chips::{KeywordChips, KeywordReminders};
pub use known_decks::KnownDeck;
pub use layer_presence::{LAYER_OUT, LayerPresence, use_layer_presence};
pub use leave_prompt::{LeaveCopy, LeavePrompt};
pub use list_more::{ListMore, ends_list_more_leave};
pub use load_failed::{LoadFailed, ScreenLoadFailed};
pub use logo_art::{Logo, LogoArt, LogoDecode};
pub use logout_dialog::LogoutDialog;
pub use long_value::LongValue;
pub use match_pane::{MatchButton, MatchNote, MatchPane};
pub use maybeboard_controls::{
    COMMANDER_LIST_CLASS, MaybeboardGhost, ShowArtRow, SortRow, SuggestedGhost,
};
pub use media::{
    COMPUTER_QUERY, DECK_SIDE_PX, KIT_MODAL_PX, POINTER_QUERY, STATS_COLUMN_PX, WIDE_PX,
    use_min_width, use_pointer, use_wide, use_wide_crossing,
};
pub use media_frame::{MediaFrame, MediaSize};
pub use meld::{MeldFetch, MeldSource, MeldToggle, use_meld};
pub use menu_foot::{MenuFoot, SupportDialog};
pub use menu_section::MenuSection;
pub use mode_switch::ModeSwitch;
pub use more_ghost_rows::MoreGhostRows;
pub use more_menu::{MORE_DOTS, MORE_OPTIONS, MoreMenu, MoreMenuGhost, MoreMenuItem};
pub use my_counts::MyCounts;
pub use no_match::{CLEAR_FILTERS, NoMatch};
pub use opening::{
    Input as OpeningInput, Motion as OpeningMotion, Opening, OpeningState, Phase as OpeningPhase,
};
pub use oracle_tag_dictionary::OracleTagDictionary;
pub use oracle_tag_examples::{ExamplesPage, ExamplesSource, OracleTagExamples};
pub use oracle_text::{ManaCost, OracleText};
pub use orangui::{
    ALLOWED_THEMES, APP_CSS, ActionBar, ActionButton, ActionDock, AlertDialog, AppLifecycle,
    AppPhase, BOOT_BG, BOOT_HEAD, BRAND_RESET_JS, Banner, BootReveal, BottomSheet, Button,
    ButtonVariant, COMPONENTS_CSS, ChartTip, Chip, ClearWrap, CollapseSet, CountUp,
    DARK_ONLY_THEMES, DIALOG_CSS, DarkModeButton, Decode, DialogAction, DialogHostView, DockAction,
    DockPlace, Feed, FeedChannel, FeedSection, Font, FontChoice, FontFaces, GalleryFooter,
    GalleryFrame, GhostText, HEADER_HIDE_JS, HEAT_CELL, HEAT_ROWS, HeatCell, HeatGhost, HeatGrid,
    HeatHit, HeatReadout, HeatScrollParts, HeatWeekdays, Heatmap, HintBullet, HintBullets,
    HintDialog, HintKey, HintLine, IconButton, IconText, InfoButton, KEYBOARD_INSET_JS, LinkButton,
    ModeIcon, ModePair, ModeSquare, NAV_FOLD_CSS, NAV_GLIDE_JS, NavBar, NavCtaIcon, OpenFocus,
    OverlayBackStack, PageHeader, PageMeta, PaletteIcon, Panel, PasswordInput, RETIRED_THEMES,
    REVEAL_JS, Replay, SCROLL_FADE_JS, SITE_CSS, SheetDim, SheetFrame, SheetWide, SiteMeta,
    Skeleton, SkeletonBar, Splash, SplashGate, StatsStrip, THEME_GROUPS, THEMES_CSS, TOAST_LONG,
    TOAST_NORMAL, TOAST_QUICK, TextInput, ThemeConfig, ThemePicker, ThemeSheet, WEB_FONT_FILES,
    carry_title, font_first_paint_js, heat_span, icons, is_dark_only, open_on_newest_js, overlay_z,
    peak_indices, theme_classes, use_app_lifecycle, use_app_lifecycle_root, use_collapse_set,
    use_dialog_host, use_heat_pick, use_hold_countdown, use_on_resume, use_open_on_newest,
    use_os_back, use_overlay_back, use_overlay_back_action, use_overlay_back_stack,
    use_page_kill_recovery, use_persisted_font, use_persisted_theme, use_theme_ease,
    with_separators,
};
#[cfg(feature = "links")]
pub use orangui::{OpenUrlError, open_url, use_in_app_links};
#[cfg(feature = "toast")]
pub use orangui::{TOAST_CSS, ToastOptions, ToastStack, Toasts, use_toast};
pub use overlay_wait::{OverlayWait, use_overlay_wait};
pub use password_fields::{PasswordFields, ResetLinkButton};
pub use pick_row::PickRow;
pub use picker_search::use_picker_search;
pub use picker_sheet::{PickerChoice, PickerSearch, PickerSheet};
pub use plain_section::{PlainSection, PlainSectionGhost};
pub use playstyle_empty::PlaystyleEmpty;
pub use playstyle_parts::{
    IdentityName, ProfileColors, ProfileSectionGhost, RoleTable, RoleTableGhost, StapleColorChips,
    StapleTypeChips, StaplesControlsGhost, SummaryGhost, SummaryRows, TagTable, TagTableGhost,
};
pub use pressable::{Pressable, is_press};
pub use printing_face::{
    FaceTurn, PrintingFace, PrintingFaceButton, PrintingsFace, hand_face_then, open_on_shown_face,
    use_opening_face, use_printing_face, use_printings_face_root,
};
pub use printing_sheet::{
    FinishChoice, PRINTING_SHEET_BODY, PickedCopy, PrintingDock, PrintingDockGhost, PrintingInfo,
    PrintingInfoGhost, PrintingSheet, PrintingSteps, PrintingsFetch, PrintingsSource,
};
pub use remount::Remount;
pub use result_chips_ghost::ResultChipsGhost;
pub use role_odds::RoleOdds;
pub use role_tags::{NoRoleTags, OtagDef, RoleTags};
pub use root_model::RootModel;
pub use screen_task::{
    MAYBEBOARD, MAYBEBOARD_EDITS, Mounted, SETTLE_WAIT, once_settled, spawn_deck_write,
    spawn_in_order, spawn_write, spawn_write_in_order, use_mounted, writes_begun, writes_out,
    writes_settled,
};
pub use screen_title::{
    HeaderTitle, ScreenHint, ScreenHintButton, ScreenTitle, TitleAction, TitleInHeader,
    use_screen_hint, use_title_in_header,
};
pub use send_to::{SEND_TO_ACTION, SendTo, SendToButton, SendToPopup};
pub use set_cards::{PileEnd, SetCardsGrid, SwipePile};
pub use set_chip::{
    SETS_GLYPH, SetChip, SetChips, SetLabel, SetSymbol, SetsGlyph, use_set_page_chips,
};
pub use set_list::{SetFacts, SetFactsGhost, SetList, SetTitleGhost};
pub use settings_lists::{Exception, Loaded, SettingRow, SettingsLists, Shown};
pub use settle::use_settle;
pub use share_url::{ShareUrl, shared_link_actions};
pub use site_footer::{ExternalLink, ExternalLinkButton, SiteFooter, current_year};
pub use sort_direction_chips::{SortDirectionChips, SortDirectionGhost};
pub use stacks_ghost::DeckStacksGhost;
pub use staple_decks_chip::StapleDecksChip;
pub use stats_strip_ghost::StatsStripGhost;
pub use suggested_bolt::SuggestedBolt;
pub use suggestion_reasons::{OtagDescribe, OtagExamplesOpen, SuggestionReasons};
pub use swipe_labels::{
    ADD_LABELS, CUTS_LABELS, REMOVE_LABELS, SELECT_LABELS, SUGGESTED_LABELS, SwipeLabels, Tone,
};
pub use swipe_lean::{Lean, SwipeArrows};
pub use swipe_panel::{PanelSide, SwipePanel};
pub use tag_counts::TagCounts;
pub use tag_selector::{PickOrder, TagChoice, TagSearch, TagSelector};
pub use target_bars::Targets;
pub use theme::{foil_effect_class, game_colors_class, theme_from_settings};
#[cfg(feature = "toast")]
pub use toast_bridge::raise_toast;
pub use toast_screen::moving_screen;
pub use types_line::TypesLine;

/// The `JetBrains Mono` faces at 400, 500 and 700, from the complete font files,
/// which each client bundles unhashed at `/assets/`. Load it before every
/// other sheet. The logos' block characters need the complete files: a
/// Latin subset leaves them to a system font, which draws them heavier.
pub const FONTS_CSS: &str = include_str!("../assets/fonts.css");

/// The guide pages' rules (components' `GuideIndex`, `GuideArticle` and
/// [`MediaFrame`]), with the card grid, media frame and gallery chrome
/// zwipe.net's other pages share. A host loads it after its own sheet and
/// before the kit's `SITE_CSS`, with [`MEDIA_FRAME_JS`].
pub const GUIDES_CSS: &str = include_str!("../assets/guides.css");

/// Lets a mouse drag every sideways chip row (`.chip-scroller`) to scroll it, past a small
/// threshold so a plain click still picks; a fast release flings and the ends rubber-band, both
/// off under reduced motion. Touch keeps the browser's own scroll. A host runs it once per page.
pub const CHIP_DRAG_JS: &str = include_str!("../assets/chip_drag.js");

/// Marks a [`MediaFrame`]'s image or video ready once it can paint, which
/// fades it in over its skeleton. A host runs it once per page.
pub const MEDIA_FRAME_JS: &str = include_str!("../assets/media_frame.js");

/// The cards on the two web sites: the deck page's wide page, the list's two columns from
/// 75rem, the rows' rules and the Stacks view, then the swipe stack's size, the large overlays
/// (a tag's examples) and the card's details docked beside a swiped card on a wide window. Load
/// it after [`MAGIC_CSS`] and the screen rules. The phone apps draw their stacks with their own
/// rules and leave it out.
pub const DECK_PAGE_CSS: &str = include_str!("../assets/deck_page.css");

/// The Magic rules: oracle text, keyword chips, card rows, the flippable card
/// image, the changelog, the color bars and the mana glyph inside a chip. Load it after
/// orangui's [`COMPONENTS_CSS`] and before [`APP_CSS`] or [`SITE_CSS`]. orangui's rules for its
/// [`MoreMenu`] open the sheet, so a host that loads this one has the menu's too.
pub const MAGIC_CSS: &str = match std::str::from_utf8(MAGIC_BYTES) {
    Ok(css) => css,
    Err(_) => MAGIC_OWN_CSS,
};

/// This crate's own rules, the part of [`MAGIC_CSS`] after the menu's.
const MAGIC_OWN_CSS: &str = include_str!("../assets/magic.css");

/// [`MAGIC_CSS`] as bytes: `concat!` takes literals only, and the kit's sheet is a constant.
const MAGIC_BYTES: &[u8; orangui::MORE_MENU_CSS.len() + MAGIC_OWN_CSS.len()] = &{
    let mut css = [0; orangui::MORE_MENU_CSS.len() + MAGIC_OWN_CSS.len()];
    let (menu, own) = css.split_at_mut(orangui::MORE_MENU_CSS.len());
    menu.copy_from_slice(orangui::MORE_MENU_CSS.as_bytes());
    own.copy_from_slice(MAGIC_OWN_CSS.as_bytes());
    css
};

/// The screen rules the app and the web both draw with, in `main.css`'s
/// order. zwiper and zwiper-web load it right after [`APP_CSS`] and before
/// their own stylesheets; zite loads it scoped to its screens.
pub const SCREENS_CSS: &str = concat!(
    include_str!("../assets/screens/base.css"),
    include_str!("../assets/screens/components.css"),
    include_str!("../assets/screens/screens-a.css"),
    include_str!("../assets/screens/screens-b.css"),
    include_str!("../assets/card_lift.css"),
);

/// The card filter's rules, for the app's filter sheet and for
/// [`DrawerSheet`] and [`CardFilterPanel`]: the label rows, compact boxes,
/// stepper, floating picker results, small chips and clear buttons, the
/// layout helpers its rows use, the section accordion, and the sheet's own
/// `?`, focus ring, chip wrappers and highlighted result. Every host that
/// draws the filter loads it after [`SCREENS_CSS`] (zite, which has none,
/// after `SITE_CSS`) and before its own stylesheet.
pub const FILTER_CSS: &str = include_str!("../assets/filter.css");

/// The on-screen keyboard's helper for the apps and the web's phone layout:
/// it keeps the focused field in view above the keyboard and marks the root
/// `keyboard-up` while the keyboard shows, which hides the floating docks.
/// Inline it once with `document::Script`, beside orangui's
/// `KEYBOARD_INSET_JS`.
pub const KEYBOARD_JS: &str = include_str!("../assets/keyboard.js");
