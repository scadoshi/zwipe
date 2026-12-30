//! Server writes a screen starts that must land whatever the screen does next.
//!
//! A task from `spawn` belongs to the screen that started it and ends when the
//! screen goes, dropping a request it has not sent yet. [`spawn_write`] runs a
//! write in the root instead, so it is sent exactly once and runs to its end. A
//! screen's own signals end with it, so such a task checks [`Mounted`] before it
//! touches them; root state and toasts it may touch at any time.

use std::future::Future;

use dioxus::core::spawn_forever;
use dioxus::prelude::*;
use futures_channel::oneshot;
use uuid::Uuid;

/// Runs `write` in the root, so it is sent and runs to its end even when the screen
/// that started it goes first. For writes only: a read whose screen is gone has no one
/// to answer.
pub fn spawn_write(write: impl Future<Output = ()> + 'static) {
    let _task = spawn_forever(write);
}

/// Runs `write` as [`spawn_write`] does, after every earlier write given the same `key` has
/// run to its end: writes for one card reach the server in the order they were made, so an
/// undo can never land before the write it undoes. Writes under different keys run at once.
pub fn spawn_write_in_order(key: Uuid, write: impl Future<Output = ()> + 'static) {
    spawn_write(in_order(None, key, write));
}

/// Runs `write` as [`spawn_write_in_order`] does, counted as one of `deck`'s writes out for
/// [`writes_settled`].
pub fn spawn_deck_write(deck: Uuid, key: Uuid, write: impl Future<Output = ()> + 'static) {
    spawn_write(in_order(Some(deck), key, write));
}

/// Runs `write` as a task of the current screen, after every earlier write given the same
/// `key` has run to its end or been dropped with its screen, so writes for one card reach the
/// server in the order they were made.
pub fn spawn_in_order(key: Uuid, write: impl Future<Output = ()> + 'static) {
    let _task = spawn(in_order(None, key, write));
}

/// The per-thread state that orders each key's writes.
#[cfg_attr(
    target_os = "android",
    expect(
        clippy::missing_const_for_thread_local,
        reason = "fires on Android for the const-initialized NEXT, which is already const"
    )
)]
mod slots {
    use std::cell::{Cell, RefCell};
    use std::collections::HashMap;

    use futures_channel::oneshot;
    use uuid::Uuid;

    /// A deck's writes out, and who waits for them to end.
    pub(super) type DeckWrites = (usize, Vec<oneshot::Sender<()>>);

    thread_local! {
        /// Each key's latest write while it is out, by its number: the next write for the key
        /// waits on it. The app's tasks all run on one thread, the web's and the phone's alike.
        pub(super) static LATEST: RefCell<HashMap<Uuid, (u64, oneshot::Receiver<()>)>> = RefCell::new(HashMap::new());
        /// The number the next write takes.
        pub(super) static NEXT: Cell<u64> = const { Cell::new(0) };
        /// Each deck's writes out.
        pub(super) static DECKS: RefCell<HashMap<Uuid, DeckWrites>> = RefCell::new(HashMap::new());
    }
}

use slots::{DECKS, LATEST, NEXT};

/// `write`, once the key's previous write has ended. A write ends when it finishes or when its
/// task is dropped, since dropping it drops its sender, so a write whose screen or root went
/// never holds the next one back.
fn in_order(
    deck: Option<Uuid>,
    key: Uuid,
    write: impl Future<Output = ()> + 'static,
) -> impl Future<Output = ()> {
    let number = NEXT.with(|next| {
        let number = next.get();
        next.set(number.wrapping_add(1));
        number
    });
    let (done, finished) = oneshot::channel::<()>();
    let previous = LATEST.with(|latest| latest.borrow_mut().insert(key, (number, finished)));
    if let Some(deck) = deck {
        DECKS.with(|decks| {
            let mut decks = decks.borrow_mut();
            let (out, _) = decks.entry(deck).or_default();
            *out = out.saturating_add(1);
        });
    }
    let out = Out { deck, key, number };
    async move {
        let _out = out;
        let _done = done;
        if let Some((_, previous)) = previous {
            let _ = previous.await;
        }
        write.await;
    }
}

/// An ordered write out, which leaves the key's latest slot as it ends or is dropped, and wakes
/// whoever waits on its deck once it is the deck's last. The thread's state may already be gone
/// when the runtime drops it on exit.
struct Out {
    deck: Option<Uuid>,
    key: Uuid,
    number: u64,
}

impl Drop for Out {
    fn drop(&mut self) {
        let _ = LATEST.try_with(|latest| {
            let mut latest = latest.borrow_mut();
            if latest
                .get(&self.key)
                .is_some_and(|(at, _)| *at == self.number)
            {
                latest.remove(&self.key);
            }
        });
        let Some(deck) = self.deck else { return };
        let woken = DECKS.try_with(|decks| {
            let mut decks = decks.borrow_mut();
            let (out, _) = decks.entry(deck).or_default();
            *out = out.saturating_sub(1);
            if *out == 0 {
                decks.remove(&deck).map(|(_, waiting)| waiting)
            } else {
                None
            }
        });
        for waiting in woken.ok().flatten().unwrap_or_default() {
            let _ = waiting.send(());
        }
    }
}

/// What [`writes_settled`] counts the commander maybeboard's saves and skips under, which belong
/// to no deck. Also the key every edit of the list is ordered under, so a Clear lands after the
/// adds and removals made before it.
pub const MAYBEBOARD: Uuid = Uuid::nil();

/// The deck and card key [`crate::RootModel::write`] takes for an edit of the commander maybeboard.
pub const MAYBEBOARD_EDITS: (Uuid, Uuid) = (MAYBEBOARD, MAYBEBOARD);

/// How long a read waits on [`writes_settled`] before it goes ahead.
pub const SETTLE_WAIT: std::time::Duration = std::time::Duration::from_secs(4);

/// Ends once none of `deck`'s writes is out, so a read that follows them sees what they wrote,
/// or when `give_up` ends first, so a stalled write never holds the read back. True when a write
/// was out, so the read had to wait.
pub async fn writes_settled(deck: Uuid, give_up: impl Future<Output = ()>) -> bool {
    let settled = DECKS.with(|decks| {
        let mut decks = decks.borrow_mut();
        let (out, waiting) = decks.get_mut(&deck)?;
        (*out > 0).then(|| {
            let (wake, settled) = oneshot::channel();
            waiting.push(wake);
            settled
        })
    });
    let Some(settled) = settled else {
        return false;
    };
    let mut settled = std::pin::pin!(settled);
    let mut give_up = std::pin::pin!(give_up);
    std::future::poll_fn(|cx| {
        if settled.as_mut().poll(cx).is_ready() || give_up.as_mut().poll(cx).is_ready() {
            std::task::Poll::Ready(())
        } else {
            std::task::Poll::Pending
        }
    })
    .await;
    true
}

/// Whether any of `deck`'s writes is out, for a read that went ahead of a slow one.
#[must_use]
pub fn writes_out(deck: Uuid) -> bool {
    DECKS.with(|decks| decks.borrow().get(&deck).is_some_and(|(out, _)| *out > 0))
}

/// Runs `again` once `deck`'s writes out are in, for a page whose read went ahead of a slow one,
/// unless its screen has gone by then.
pub async fn once_settled(deck: Uuid, mounted: Mounted, again: impl FnOnce()) {
    writes_settled(deck, std::future::pending()).await;
    if mounted.get() {
        again();
    }
}

/// How many ordered writes have begun, for any deck. A read whose reply finds the count moved on
/// may be older than a write, even one that has already ended.
#[must_use]
pub fn writes_begun() -> u64 {
    NEXT.with(std::cell::Cell::get)
}

/// Whether the screen that made it is still up, for a [`spawn_write`] task that
/// touches the screen's own signals once its answer lands. It holds a signal of the
/// screen's own, which ends with the screen, so it reads false from then on.
#[derive(Clone, Copy, Debug)]
pub struct Mounted(Signal<()>);

impl Mounted {
    /// True until the screen goes.
    #[must_use]
    pub fn get(self) -> bool {
        self.0.try_peek().is_ok()
    }
}

/// This screen's [`Mounted`].
pub fn use_mounted() -> Mounted {
    Mounted(use_signal(|| ()))
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};
    use std::time::Duration;

    use dioxus::dioxus_core::NoOpMutations;

    use super::*;

    thread_local! {
        static LOG: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
        static HOLD: RefCell<Option<tokio::sync::oneshot::Receiver<()>>> = const { RefCell::new(None) };
    }

    fn log(entry: &'static str) {
        LOG.with(|l| l.borrow_mut().push(entry));
    }

    /// Lets `dom`'s tasks run for a little while.
    fn run(rt: &tokio::runtime::Runtime, dom: &mut VirtualDom) {
        rt.block_on(async {
            for _ in 0..10 {
                tokio::select! {
                    () = dom.wait_for_work() => {}
                    () = tokio::time::sleep(Duration::from_millis(5)) => {}
                }
            }
        });
        dom.render_immediate(&mut NoOpMutations);
    }

    #[test]
    fn a_later_write_for_the_same_card_waits_for_the_earlier_one() {
        fn app() -> Element {
            use_hook(|| {
                let card = Uuid::from_u128(1);
                let hold = HOLD.with(|h| h.borrow_mut().take());
                spawn_write_in_order(card, async move {
                    if let Some(hold) = hold {
                        let _ = hold.await;
                    }
                    log("dismiss");
                });
                spawn_write_in_order(card, async { log("undismiss") });
                spawn_write_in_order(Uuid::from_u128(2), async { log("other card") });
            });
            rsx! {}
        }
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        let _guard = rt.enter();
        let (release, hold) = tokio::sync::oneshot::channel();
        HOLD.with(|h| *h.borrow_mut() = Some(hold));
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        run(&rt, &mut dom);
        assert_eq!(
            LOG.with(|l| l.borrow().clone()),
            ["other card"],
            "the undo waits while the dismiss is out; another card's write does not"
        );
        release.send(()).unwrap();
        run(&rt, &mut dom);
        assert_eq!(
            LOG.with(|l| l.borrow().clone()),
            ["other card", "dismiss", "undismiss"]
        );
    }

    #[test]
    fn a_read_after_the_writes_waits_until_the_last_one_ends() {
        thread_local! {
            static SEEN: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
            static GATE: RefCell<Option<tokio::sync::oneshot::Receiver<()>>> = const { RefCell::new(None) };
        }
        fn app() -> Element {
            use_hook(|| {
                let gate = GATE.with(|g| g.borrow_mut().take());
                let deck = Uuid::from_u128(70);
                spawn_deck_write(deck, Uuid::from_u128(7), async move {
                    if let Some(gate) = gate {
                        let _ = gate.await;
                    }
                    SEEN.with(|s| s.borrow_mut().push("delete"));
                });
                spawn_write_in_order(Uuid::from_u128(8), std::future::pending());
                spawn(async move {
                    writes_settled(deck, std::future::pending()).await;
                    SEEN.with(|s| s.borrow_mut().push("fetch"));
                });
                spawn(async move {
                    writes_settled(Uuid::from_u128(71), std::future::pending()).await;
                    SEEN.with(|s| s.borrow_mut().push("other deck"));
                });
            });
            rsx! {}
        }
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        let _guard = rt.enter();
        let (open, gate) = tokio::sync::oneshot::channel();
        GATE.with(|g| *g.borrow_mut() = Some(gate));
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        run(&rt, &mut dom);
        assert_eq!(
            SEEN.with(|s| s.borrow().clone()),
            ["other deck"],
            "the read waits on its deck's writes only"
        );
        open.send(()).unwrap();
        run(&rt, &mut dom);
        assert_eq!(
            SEEN.with(|s| s.borrow().clone()),
            ["other deck", "delete", "fetch"]
        );
    }

    #[test]
    fn a_read_knows_whether_it_waited() {
        thread_local! {
            static WAITED: RefCell<Vec<(&'static str, bool)>> = const { RefCell::new(Vec::new()) };
        }
        fn app() -> Element {
            use_hook(|| {
                let deck = Uuid::from_u128(90);
                spawn_deck_write(deck, Uuid::from_u128(10), tokio::task::yield_now());
                for (name, id) in [("write out", deck), ("none out", Uuid::from_u128(91))] {
                    spawn(async move {
                        let waited = writes_settled(id, std::future::pending()).await;
                        WAITED.with(|w| w.borrow_mut().push((name, waited)));
                    });
                }
            });
            rsx! {}
        }
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        let _guard = rt.enter();
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        run(&rt, &mut dom);
        let mut waited = WAITED.with(|w| w.borrow().clone());
        waited.sort_unstable();
        assert_eq!(waited, [("none out", false), ("write out", true)]);
    }

    #[test]
    fn a_read_gives_up_on_a_stalled_write() {
        thread_local! {
            static READ: Cell<bool> = const { Cell::new(false) };
        }
        fn app() -> Element {
            use_hook(|| {
                let deck = Uuid::from_u128(80);
                spawn_deck_write(deck, Uuid::from_u128(9), std::future::pending());
                spawn(async move {
                    writes_settled(deck, tokio::time::sleep(Duration::from_millis(1))).await;
                    READ.with(|r| r.set(true));
                });
            });
            rsx! {}
        }
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        let _guard = rt.enter();
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        run(&rt, &mut dom);
        assert!(READ.with(Cell::get), "the read went ahead");
    }

    #[test]
    fn a_read_that_gave_up_knows_a_save_is_out() {
        thread_local! {
            static SEEN: RefCell<Vec<bool>> = const { RefCell::new(Vec::new()) };
        }
        fn app() -> Element {
            use_hook(|| {
                let deck = Uuid::from_u128(81);
                let (release, held) = oneshot::channel::<()>();
                spawn_deck_write(deck, Uuid::from_u128(10), async move {
                    let _ = held.await;
                });
                spawn(async move {
                    writes_settled(deck, std::future::ready(())).await;
                    SEEN.with(|s| s.borrow_mut().push(writes_out(deck)));
                    let _ = release.send(());
                    writes_settled(deck, std::future::pending()).await;
                    SEEN.with(|s| s.borrow_mut().push(writes_out(deck)));
                });
            });
            rsx! {}
        }
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        let _guard = rt.enter();
        let mut dom = VirtualDom::new(app);
        let before = writes_begun();
        dom.rebuild_in_place();
        assert_ne!(writes_begun(), before, "the write counts as begun");
        run(&rt, &mut dom);
        assert_eq!(SEEN.with(RefCell::take), [true, false]);
    }

    #[test]
    fn a_page_reads_again_once_a_slow_save_is_in_unless_it_has_gone() {
        thread_local! {
            static AGAIN: Cell<u32> = const { Cell::new(0) };
            static UP: Cell<Option<Signal<bool>>> = const { Cell::new(None) };
            static SAVE: RefCell<Option<oneshot::Sender<()>>> = const { RefCell::new(None) };
        }
        #[component]
        fn Page() -> Element {
            let mounted = use_mounted();
            use_hook(|| {
                let deck = Uuid::from_u128(82);
                let (release, held) = oneshot::channel::<()>();
                SAVE.with(|s| s.replace(Some(release)));
                spawn_deck_write(deck, Uuid::from_u128(11), async move {
                    let _ = held.await;
                });
                // In the root, as the read after a failed write is, so it outlives the page.
                spawn_write(once_settled(deck, mounted, || {
                    AGAIN.with(|a| a.set(a.get().wrapping_add(1)));
                }));
            });
            rsx! {}
        }
        fn app() -> Element {
            let up = use_signal(|| true);
            use_hook(|| UP.with(|u| u.set(Some(up))));
            rsx! {
                if up() {
                    Page {}
                }
            }
        }
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        let _guard = rt.enter();
        for (leaves, reads) in [(false, 1), (true, 0)] {
            AGAIN.with(|a| a.set(0));
            let mut dom = VirtualDom::new(app);
            dom.rebuild_in_place();
            run(&rt, &mut dom);
            assert_eq!(AGAIN.with(Cell::get), 0, "the save is still out");
            if leaves {
                dom.in_runtime(|| UP.with(Cell::get).unwrap().set(false));
                run(&rt, &mut dom);
            }
            let save = SAVE.with(RefCell::take).unwrap();
            save.send(()).unwrap();
            run(&rt, &mut dom);
            assert_eq!(AGAIN.with(Cell::get), reads, "left: {leaves}");
        }
    }

    #[test]
    fn a_card_s_writes_still_run_after_the_runner_of_its_earlier_ones_is_dropped() {
        thread_local! {
            static RAN: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
        }
        fn holding() -> Element {
            use_hook(|| {
                spawn_write_in_order(Uuid::from_u128(7), async {
                    std::future::pending::<()>().await;
                });
            });
            rsx! {}
        }
        fn saving() -> Element {
            use_hook(|| {
                spawn_write_in_order(Uuid::from_u128(7), async {
                    RAN.with(|r| r.borrow_mut().push("save"));
                });
            });
            rsx! {}
        }
        let card = Uuid::from_u128(7);
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        let _guard = rt.enter();
        let mut first = VirtualDom::new(holding);
        first.rebuild_in_place();
        run(&rt, &mut first);
        drop(first);
        let mut second = VirtualDom::new(saving);
        second.rebuild_in_place();
        run(&rt, &mut second);
        assert_eq!(
            RAN.with(|r| r.borrow().clone()),
            ["save"],
            "the dropped runner let go of card {card}"
        );
    }
}
