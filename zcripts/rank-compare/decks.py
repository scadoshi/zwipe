"""Deck lists and swipe scripts as text, and the smaller decks cut from a full list."""

import hashlib
import re
from dataclasses import dataclass, field

SKIPPED_SECTIONS = {"sideboard", "maybeboard", "considering", "tokens"}
COMMANDER_SECTIONS = {"commander", "commanders"}
MAIN_SECTIONS = {"deck", "mainboard", "main"}


class BadInput(Exception):
    """A list or script that can't be used, worded for the person who wrote it."""


@dataclass
class DeckList:
    """One deck list: its command zone, and its main board as (copies, card name)."""

    commanders: list = field(default_factory=list)
    cards: list = field(default_factory=list)
    format: str = "commander"


@dataclass(frozen=True)
class Swipe:
    """One scripted line: `count` cards of `role` from the top of the pile, or one named card."""

    verb: str
    count: int = 1
    role: str = None
    name: str = None


@dataclass(frozen=True)
class DeckCard:
    """One card of an imported deck, as the server answered it."""

    name: str
    copies: int
    roles: tuple
    is_land: bool


def parse_deck(text):
    """Reads a Moxfield, Archidekt or plain list. `Commander: Name` works on a line of its own."""
    deck = DeckList()
    section = "main"
    for raw in text.lstrip("\ufeff").splitlines():
        line = raw.strip()
        if not line:
            continue
        named = re.match(r"(commander|partner|format)\s*:\s*(\S.*)$", line, re.I)
        if named:
            if named[1].lower() == "format":
                deck.format = named[2].strip().lower()
            else:
                deck.commanders.append(card_name(named[2]))
            continue
        header = re.sub(r"\s*\(\d+\)$", "", line.removeprefix("//").strip()).rstrip(":").lower()
        if header in COMMANDER_SECTIONS:
            section = "commander"
            continue
        if header in MAIN_SECTIONS:
            section = "main"
            continue
        if header in SKIPPED_SECTIONS:
            section = "skip"
            continue
        if line.startswith("//") or section == "skip":
            continue
        counted = re.match(r"(\d+)x?\s+(\S.*)$", line)
        copies, rest = (int(counted[1]), counted[2]) if counted else (1, line)
        tag = re.search(r"\[([^\]]*)\]", rest)
        tag = tag[1].lower() if tag else ""
        if tag.startswith(("maybeboard", "sideboard")):
            continue
        if section == "commander" or tag.startswith("commander"):
            deck.commanders.append(card_name(rest))
        elif copies > 0:
            deck.cards.append((copies, card_name(rest)))
    if not deck.commanders:
        raise BadInput("no commander: add a line like `Commander: Shorikai, Genesis Engine`")
    if len(deck.commanders) > 2:
        raise BadInput(f"{len(deck.commanders)} commanders: a deck has one, or two partners")
    if not deck.cards:
        raise BadInput("no cards on the main board")
    return deck


def card_name(text):
    """The name before a set code, a category or a foil mark, as zerver's importer reads it."""
    return re.split(r"\(|\[| \*", text, maxsplit=1)[0].strip()


def parse_swipes(text):
    """Reads lines such as `skip 10 wipe`, `add 3 ramp` and `skip Damnation`."""
    swipes = []
    for number, raw in enumerate(text.splitlines(), 1):
        line = raw.split("#")[0].strip()
        if not line:
            continue
        by_role = re.match(r"(skip|add)\s+(\d+)\s+([a-z_]+)$", line, re.I)
        by_name = re.match(r"(skip|add)\s+(\S.*)$", line, re.I)
        if by_role:
            swipes.append(Swipe(by_role[1].lower(), int(by_role[2]), role=by_role[3].lower()))
        elif by_name:
            swipes.append(Swipe(by_name[1].lower(), name=by_name[2].strip()))
        else:
            raise BadInput(f"line {number}: `{line}` isn't `skip` or `add`, then a card or a count and a role")
    return swipes


def parse_caps(text):
    """`removal=3,wipe=0` as {"removal": 3, "wipe": 0}: the most copies of a kind a cut deck keeps."""
    caps = {}
    for part in filter(None, (p.strip() for p in text.split(","))):
        kind, _, most = part.partition("=")
        if not most.isdigit():
            raise BadInput(f"cap `{part}` isn't a role and a number, such as removal=3")
        caps[kind.strip().lower()] = int(most)
    return caps


def parse_sizes(text):
    """`30,60` as [30, 60]."""
    parts = [p.strip() for p in text.split(",") if p.strip()]
    if not parts or not all(p.isdigit() and int(p) > 0 for p in parts):
        raise BadInput(f"sizes `{text}` aren't numbers, such as 30,60")
    return sorted({int(p) for p in parts})


def kinds(card):
    """What a card counts as: its roles, plus land."""
    return {*card.roles, "land"} if card.is_land else set(card.roles)


def cut(cards, size, caps=None):
    """`size` copies of the deck, picked by a hash of each copy, so a list always cuts the same way
    and a smaller cut sits inside a larger one. A kind in `caps` keeps at most that many."""
    copies = [(card, n) for card in cards for n in range(card.copies)]
    copies.sort(key=lambda copy: hashlib.sha256(f"{copy[0].name}#{copy[1]}".encode()).digest())
    left = dict(caps or {})
    kept = {}
    for card, _ in copies:
        if sum(kept.values()) == size:
            break
        capped = kinds(card) & left.keys()
        if any(left[kind] == 0 for kind in capped):
            continue
        for kind in capped:
            left[kind] -= 1
        kept[card] = kept.get(card, 0) + 1
    return [DeckCard(card.name, n, card.roles, card.is_land) for card, n in kept.items()]
