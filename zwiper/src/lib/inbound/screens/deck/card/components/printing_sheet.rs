//! Bottom sheet for browsing and selecting card printings.
//!
//! What the sheet knows and does is `zwipe_ui::screens::printing_sheet`;
//! this file draws its state as components' cover flow, keeps the shown
//! index, and performs its effects.

use components::{
    BottomSheet, CoverFlow, DockAction, FaceTurn, FinishChips, LoadFailed, PickedCopy,
    PrintingChips, PrintingChipsGhost, PrintingFaceButton, PrintingImageButton, SheenMotion,
    TOAST_NORMAL, ToastOptions, Toasts, icons, use_opening_face, use_printing_face, use_toast,
};
use dioxus::prelude::*;
use zwipe_client::ZwipeClient;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::card_finish::CardFinish;
use zwipe_core::domain::card::scryfall_data::{ImageSize, ScryfallData};
use zwipe_ui::card::finish::Finish;
use zwipe_ui::screens::printing_sheet::{self as model, Action, Effect, Mode, State, Status};

use super::flippable_card_image::FlippableCardImage;
use super::image_preview::ImagePreview;
use crate::inbound::components::telemetry::usage_buffer::UsageBuffer;
use crate::inbound::components::telemetry::vocabulary::component;
use crate::inbound::components::ui_toast;

/// The sheet's model with the handles that perform its effects. Copy, so
/// every handler and task holds its own.
#[derive(Clone, Copy)]
struct Driver {
    model: Signal<State>,
    /// The printing the cover flow shows in its middle.
    index: Signal<usize>,
    open: Signal<bool>,
    on_save: Option<EventHandler<Card>>,
    on_save_copy: Option<EventHandler<PickedCopy>>,
    host_screen: &'static str,
    client: Signal<ZwipeClient>,
    toast: Toasts,
    usage_buffer: Signal<UsageBuffer>,
}

impl Driver {
    /// Applies `action` to the model and performs what it returns.
    fn dispatch(self, action: Action) {
        let mut model = self.model;
        let effects = model.write().update(action);
        for effect in effects {
            self.perform(effect);
        }
    }

    /// Performs one effect, feeding any reply back through [`Self::dispatch`].
    fn perform(self, effect: Effect) {
        match effect {
            Effect::FetchPrintings { ticket, oracle_id } => {
                let client = self.client;
                spawn(async move {
                    match client().fetch_printings(oracle_id).await {
                        Ok(printings) => {
                            self.dispatch(Action::Loaded { ticket, printings });
                        }
                        Err(e) => {
                            self.usage_buffer.peek().report_error(
                                self.host_screen,
                                component::PRINTING_SHEET,
                                "load_printings",
                                &e,
                            );
                            self.toast.error(
                                components::carry_title(&e.to_user_message()),
                                ToastOptions::default().duration(TOAST_NORMAL),
                            );
                            self.dispatch(Action::Failed { ticket });
                        }
                    }
                });
            }
            Effect::Show(at) | Effect::Rewind(at) => {
                let mut index = self.index;
                index.set(at);
            }
            Effect::Pick(card) => {
                if let Some(on_save) = self.on_save {
                    on_save.call(*card);
                }
            }
            Effect::PickCopy(card, finish) => {
                if let Some(on_save_copy) = self.on_save_copy {
                    on_save_copy.call(PickedCopy {
                        card: *card,
                        finish,
                    });
                }
            }
            Effect::Toast(toast) => ui_toast::raise(self.toast, toast),
            Effect::Close => {
                let mut open = self.open;
                open.set(false);
            }
        }
    }
}

/// Bottom sheet for browsing all printings of a card and selecting one.
#[component]
pub(crate) fn PrintingSheet(
    card: Card,
    open: Signal<bool>,
    /// Takes the picked printing. Without one the sheet only browses: no
    /// Save and no toast, as where nothing would keep the pick (Remove cards,
    /// whose delete is keyed on the printing already on the deck, a staple,
    /// Activity, Examples).
    #[props(default)]
    on_save: Option<EventHandler<Card>>,
    /// Takes the picked copy in place of `on_save`, for a deck entry: the sheet then offers the
    /// finishes, opening on `finish`, the entry's.
    #[props(default)]
    on_save_copy: Option<EventHandler<PickedCopy>>,
    #[props(default)] finish: Option<CardFinish>,
    /// Host screen const (`vocabulary::screen`) for error-report breadcrumbs,
    /// this sheet serves several screens, and the report's aggregation axis is
    /// always the host, never the component.
    host_screen: &'static str,
    /// Confirmation shown after Save. Host-specific because only some hosts
    /// persist: the deck view sends a `PATCH` for the deck card, while the add screen just
    /// re-skins the card still sitting in the swipe stack, where "saved" would
    /// claim a deck change that never happened.
    #[props(default = model::SAVED)]
    saved_message: &'static str,
) -> Element {
    // Every printing opens on the face the row or details drawer that opened
    // it shows; the Flip or Meld button in Save's dock turns them all together.
    let face = use_opening_face(None, open);
    let mode = if on_save_copy.is_some() {
        Mode::PickCopy(CardFinish::or_default_for(finish, &card.scryfall_data))
    } else if on_save.is_some() {
        Mode::Pick
    } else {
        Mode::ReadOnly
    };
    let driver = Driver {
        model: use_signal(|| State::new(mode, saved_message)),
        index: use_signal(|| 0usize),
        open,
        on_save,
        on_save_copy,
        host_screen,
        client: use_context(),
        toast: use_toast(),
        usage_buffer: use_context(),
    };
    let index = driver.index;

    let current_scryfall_id = card.scryfall_data.id;
    let oracle_id = card.scryfall_data.oracle_id;

    // Fetch printings when the sheet opens; the model reuses the last fetch
    // when it was for this oracle_id.
    use_effect(move || {
        if !open() {
            return;
        }
        driver.dispatch(Action::Open {
            printing_id: current_scryfall_id,
            oracle_id,
        });
    });

    let current_idx = index();
    let (status, printings, visible_card, can_save, shows_save, picks_copy, shown_finish) = {
        let sheet = driver.model.read();
        (
            sheet.status(),
            sheet.printings().to_vec(),
            sheet.visible(current_idx).cloned(),
            sheet.can_save(current_idx),
            sheet.shows_save(),
            sheet.picks_copy(),
            sheet.shown_finish(current_idx),
        )
    };
    // The card in view shines as the copy is: a foil printing picked nonfoil stays matte.
    let flow_finish = visible_card
        .as_ref()
        .zip(shown_finish)
        .filter(|_| picks_copy)
        .map(|(c, f)| Finish::shown(&c.scryfall_data, Some(f)));
    let choose = use_callback(move |f: CardFinish| driver.dispatch(Action::ChooseFinish(f)));
    let printings_count = printings.len();
    let printing_face = use_printing_face(&card, face, open, &printings);
    let shown = printing_face.shown(&printings);
    let shown_face = (printing_face.face)();
    let several = status == Status::Several;
    // The printing in view lifted up close from the dock's Image button, without picking it; the
    // sheet stays on it.
    let mut lifted: Signal<Option<(ScryfallData, usize)>> = use_signal(|| None);
    let lift_dismissing = use_signal(|| false);
    let liftable = visible_card.clone().filter(|c| {
        c.scryfall_data
            .primary_image_url(ImageSize::Large)
            .is_some()
    });
    let can_lift = liftable.is_some();
    let lift = use_callback(move |()| {
        if let Some(card) = liftable.clone() {
            lifted.set(Some((card.scryfall_data, shown_face)));
        }
    });
    let turns = several && printing_face.turn != FaceTurn::None;

    rsx! {
        // `sheet-over` lifts the backdrop and sheet above a details sheet
        // already open under them. A backdrop tap, the ×, a drag down or the
        // OS back gesture leave the same way, warning when an unsaved printing
        // is about to be lost.
        div { class: "sheet-over app-printing-sheet",
            BottomSheet {
                open,
                title: model::TITLE,
                closable: true,
                on_dismiss: move |()| driver.dispatch(Action::Dismiss { at: current_idx }),

                div { class: "printing-sheet-body",
                    if status == Status::Failed {
                        LoadFailed { message: model::LOAD_FAILED, on_retry: move |()| driver.dispatch(Action::Retry) }
                    } else if matches!(status, Status::Loading | Status::Several) {
                        // The same flow is the ghost while the printings load
                        // and then takes them, so the fan stays in place.
                        CoverFlow { printings: shown, index, loading: status == Status::Loading, face: shown_face, finish: flow_finish }

                        // The printing in the middle as one row of chips.
                        if status == Status::Loading {
                            PrintingChipsGhost {}
                        } else if let Some(card) = visible_card {
                            PrintingChips { card: card.clone(), at: current_idx, count: printings_count, finish: shown_finish }
                            if picks_copy && let Some(finish) = shown_finish {
                                FinishChips { card, finish, on_choose: choose }
                            }
                        }
                    } else if let Some(card) = visible_card {
                        // Single printing: just show the image, no carousel
                        if card.scryfall_data.primary_image_url(ImageSize::Large).is_some() {
                            div { style: "display: flex; justify-content: center; margin-bottom: var(--space-3);",
                                FlippableCardImage {
                                    sd: card.scryfall_data.clone(),
                                    size: ImageSize::Large,
                                    initial_face: shown_face,
                                    class: "carousel-card-image".to_string(),
                                    sheen: SheenMotion::Drift,
                                    finish: flow_finish,
                                }
                            }
                        }

                        PrintingChips { card: card.clone(), at: 0, count: 1, finish: shown_finish }
                        if picks_copy && let Some(finish) = shown_finish {
                            FinishChips { card, finish, on_choose: choose }
                        }
                    }
                }

                // Save floats at the sheet's bottom right whenever saving is
                // possible at all, grayed until the carousel has moved off the
                // printing it opened on.
                if (turns || can_lift) && !shows_save {
                    div { class: "action-dock action-dock-right sheet-dock",
                        if can_lift {
                            PrintingImageButton { on_click: lift }
                        }
                        if several {
                            PrintingFaceButton { printing_face, divided: false }
                        }
                    }
                }
                if shows_save {
                    div { class: "action-dock action-dock-right sheet-dock",
                        // Image, Flip or Meld, then a rule, then Save.
                        if can_lift {
                            PrintingImageButton { on_click: lift }
                        }
                        if several {
                            PrintingFaceButton { printing_face, divided: false }
                        }
                        if can_lift || turns {
                            span { class: "action-dock-divider" }
                        }
                        DockAction {
                            label: model::SAVE,
                            icon: icons::CHECK,
                            disabled: !can_save,
                            onclick: move |()| driver.dispatch(Action::Save { at: current_idx }),
                        }
                    }
                }
            }
        }
        ImagePreview { card: lifted, dismissing: lift_dismissing, finish: flow_finish }
    }
}
