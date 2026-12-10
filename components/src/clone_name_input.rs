//! The clone deck dialog's new name field.

use dioxus::prelude::*;
use orangui::TextInput;
use zwipe_core::domain::deck::deck_name;
use zwipe_ui::screens::deck_view;

/// The clone dialog's new name field under its label, with its line under it: the name judged as
/// Create judges one, or that the user already has a deck called `taken`. Its own component so it
/// reads the name where the dialog host draws it.
#[component]
pub fn CloneNameInput(name: Signal<String>, taken: ReadSignal<Option<String>>) -> Element {
    let error = deck_view::clone_name_error(&name(), taken().as_deref());
    rsx! {
        div { class: "form-plain dialog-field",
            TextInput {
                value: name,
                id: "clone_name",
                label: deck_view::CLONE_NAME_LABEL,
                maxlength: deck_name::MAX_LENGTH,
                error,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use zwipe_ui::screens::deck_form;

    use super::*;

    /// The field holding `name`, with `taken` the name the server turned down.
    fn rendered(name: &'static str, taken: Option<&'static str>) -> String {
        #[component]
        fn Host(name: &'static str, taken: Option<&'static str>) -> Element {
            let name = use_signal(|| name.to_owned());
            let taken = use_signal(|| taken.map(str::to_owned));
            rsx! {
                CloneNameInput { name, taken }
            }
        }
        let mut dom = VirtualDom::new_with_props(Host, HostProps { name, taken });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn a_name_the_user_already_has_says_so_under_the_field() {
        let html = rendered("Elves", Some("Elves"));
        assert!(html.contains("input input-error"), "{html}");
        assert!(html.contains(deck_form::NAME_TAKEN), "{html}");
    }

    #[test]
    fn a_fresh_name_shows_no_line() {
        let html = rendered("Elves", Some("Goblins"));
        assert!(!html.contains("input-error"), "{html}");
        assert!(!html.contains("message-error"), "{html}");
        assert!(
            html.contains(r#"<label class="label" for="clone_name">New deck name</label>"#),
            "{html}"
        );
        assert!(!html.contains("placeholder"), "{html}");
    }
}
