"""What two card orders say about each other, and how a deck stands against its targets."""

from dataclasses import dataclass

# zerver slots one card from deep in the pool at this place in a full page (WILDCARD_POSITION).
PROBE_PLACE = 17

# The kinds with a target, as (role slug, the deck's field, the label).
TARGETS = [
    ("land", "land_target", "Lands"),
    ("ramp", "ramp_target", "Ramp"),
    ("draw", "draw_target", "Card draw"),
    ("removal", "removal_target", "Removal"),
    ("wipe", "wipe_target", "Board wipes"),
]

# zwipe-core's defaults, which a deck reply doesn't carry.
DEFAULTS = {
    100: {"land": 37, "ramp": 10, "draw": 10, "removal": 8, "wipe": 3},
    60: {"land": 24},
}
SIXTY = {
    "standardbrawl", "oathbreaker", "standard", "pioneer", "modern", "legacy", "vintage", "pauper",
    "oldschool", "premodern", "explorer", "alchemy", "historic", "timeless", "future", "penny",
}


@dataclass(frozen=True)
class PileCard:
    """A card the pile served. `related` marks one from past the commander's own list."""

    id: str
    oracle_id: str
    name: str
    roles: tuple
    is_land: bool
    related: bool = False


def split_probe(cards, limit, related_from):
    """The page without its deep-pool card, and that card, or None when the page has none.

    zerver tops a short synergy page up with related cards, so a full page without `related_from`
    is one that found a deep-pool card."""
    if related_from is None and len(cards) == limit and limit > PROBE_PLACE:
        return cards[:PROBE_PLACE] + cards[PROBE_PLACE + 1 :], cards[PROBE_PLACE]
    return list(cards), None


def deck_size(format_name):
    """The size a format builds toward."""
    return 60 if format_name in SIXTY else 100


def standing(cards, profile):
    """One row per kind with a target: held, target, where a deck this full should be, and behind."""
    size = deck_size(profile.get("format"))
    total = sum(card.copies for card in cards)
    rows = []
    for kind, column, label in TARGETS:
        held = sum(c.copies for c in cards if (c.is_land if kind == "land" else kind in c.roles))
        target = profile.get(column)
        if target is None:
            target = DEFAULTS[size].get(kind)
        pace = None if target is None else target * min(total / size, 1)
        behind = 0 if pace is None else max(pace - held, 0)
        rows.append({"label": label, "held": held, "target": target, "pace": pace, "behind": behind})
    return rows


def movement(before, after, top):
    """The first `top` of `after`, each with its place in `before`, and what fell out of the top.

    Places start at 1. None is a card the other order doesn't hold."""
    old = {card.oracle_id: place for place, card in enumerate(before, 1)}
    new = {card.oracle_id: place for place, card in enumerate(after, 1)}
    rows = [(card, place, old.get(card.oracle_id)) for place, card in enumerate(after[:top], 1)]
    gone = [
        (card, place, new.get(card.oracle_id))
        for place, card in enumerate(before[:top], 1)
        if new.get(card.oracle_id) is None or new[card.oracle_id] > top
    ]
    return rows, gone


def moved(place, old, top):
    """What happened to a card now at `place` that was at `old`, in a few words."""
    if old is None:
        return "new"
    if old > top:
        return f"in, was {old}"
    if old == place:
        return "same"
    return f"up {old - place}" if old > place else f"down {place - old}"


def role_counts(cards):
    """Cards per kind with a target in a list, as (label, count)."""
    return [
        (label, sum(1 for c in cards if (c.is_land if kind == "land" else kind in c.roles)))
        for kind, _, label in TARGETS
    ]


def pick(swipes, pile, extra):
    """Turns scripted swipes into (verb, card) pairs, taking a role's cards from the top of `pile`.

    `extra` finds a named card the pile doesn't hold. No card is swiped twice."""
    taken, picked = set(), []

    def take(verb, card):
        taken.add(card.oracle_id)
        picked.append((verb, card))

    for swipe in swipes:
        if swipe.name:
            wanted = swipe.name.lower()
            found = next(
                (c for c in pile if wanted in (c.name.lower(), c.name.lower().split(" // ")[0])), None
            ) or extra(swipe.name)
            if found.oracle_id not in taken:
                take(swipe.verb, found)
            continue
        role = [c for c in pile if swipe.role in c.roles and c.oracle_id not in taken]
        for card in role[: swipe.count]:
            take(swipe.verb, card)
    return picked
