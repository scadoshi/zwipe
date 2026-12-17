//! The clone deck dialog's new name field.

use dioxus::prelude::*;
use orangui::TextInput;
use zwipe_core::domain::deck::deck_name;
use zwipe_ui::screens::deck_view;

/// Scrolls the clone name box to its text's end unless it has focus, and again each time it loses
/// focus, so the waiting box always reads the name's end, " (clone)" included. The box clips
/// rather than ending in an ellipsis (its CSS), which would cover that end. Its left edge rests on
/// the first word whose rest of the name fits, so the box never opens on half a word or a comma;
/// one last word longer than the box rests on the very end. A box can't scroll past its end, so a
/// rest the scroll can't reach is the text's indent instead, which focus takes off.
const SHOW_END_JS: &str = "requestAnimationFrame(() => { const box = document.getElementById('clone_name'); if (!box) return; const end = () => { const s = getComputedStyle(box), ctx = (window.__zwipeMeasure ||= document.createElement('canvas').getContext('2d')); box.style.textIndent = ''; ctx.font = s.font; ctx.letterSpacing = s.letterSpacing; const text = box.value, room = box.clientWidth - parseFloat(s.paddingLeft) - parseFloat(s.paddingRight); const width = (t) => ctx.measureText(t).width; let x = null; for (let i = 0; i < text.length; i++) { if (i > 0 && !(text[i - 1] === ' ' && text[i] !== ' ')) continue; if (width(text.slice(i)) <= room) { x = i === 0 ? 0 : width(text.slice(0, i)); break; } } if (x === null || x <= box.scrollWidth - box.clientWidth) { box.scrollLeft = x === null ? box.scrollWidth : x; } else { box.scrollLeft = 0; box.style.textIndent = -x + 'px'; } }; if (!box.dataset.showsEnd) { box.dataset.showsEnd = '1'; box.addEventListener('blur', () => requestAnimationFrame(end)); box.addEventListener('focus', () => { box.style.textIndent = ''; }); } if (document.activeElement !== box) end(); });";

/// The clone dialog's new name field under its label, with its line under it: the name judged as
/// Create judges one, or that the user already has a deck called `taken`. Its own component so it
/// reads the name where the dialog host draws it.
#[component]
pub fn CloneNameInput(name: Signal<String>, taken: ReadSignal<Option<String>>) -> Element {
    // The prefill ends in " (clone)", so a name too long for the box shows its end while the
    // field waits; once it has focus, the caret keeps its own place.
    use_effect(move || {
        let _prefill = name();
        document::eval(SHOW_END_JS);
    });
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
