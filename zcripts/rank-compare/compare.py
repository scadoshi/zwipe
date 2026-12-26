"""Deals each deck list's Add pile from two local zervers and writes one page per deck.

run.sh starts the servers and calls this. `compare.py --check <folder>` only reads the inputs."""

import argparse
import json
import os
import re
import subprocess
import sys
import time
import urllib.error
import urllib.request
import uuid
from pathlib import Path
from urllib.parse import urlsplit

import page
from decks import BadInput, DeckCard, cut, parse_caps, parse_deck, parse_sizes, parse_swipes
from orders import PileCard, deck_size, pick, split_probe, standing

TOP = 25
# zerver's MAX_SEARCH_LIMIT: as far down an order as one search reads.
DEPTH = 250
LOCAL = {"localhost", "127.0.0.1", "::1"}
# The seed's public local account (zcripts/development/seed.sql).
ACCOUNT = {"identifier": "seed_tester", "password": "Seedling.Local.42"}
# Decks take the same id on both servers, and the shuffle is by deck and day, so both shuffle alike.
DECK_IDS = uuid.UUID("6f1c7c1e-3d0b-4b57-9a39-2c5f6f1a7e10")

# zerver cuts its order into hands of 25 with `(rank - 1) / 25` and shuffles inside a hand. In these
# throwaway databases another `/` for that pair of types, found first, answers the rank itself: every
# hand is one card, so the order comes back unshuffled from the same query.
UNSHUFFLE = """
create schema rank_order;
create function rank_order.whole_rank(bigint, integer) returns bigint language sql immutable as 'select $1';
create operator rank_order./ (leftarg = bigint, rightarg = integer, function = rank_order.whole_rank);
"""


def require_local(url):
    """Stops unless `url` is http on this machine."""
    parts = urlsplit(url or "")
    if parts.scheme != "http" or parts.hostname not in LOCAL or parts.username:
        raise BadInput("the servers have to be http on this machine")


def require_copy(url):
    """Stops unless `url` is one of run.sh's own database copies on this machine."""
    parts = urlsplit(url)
    local = parts.hostname is None or parts.hostname in LOCAL
    if not local or re.search(r"host[^=&]*=(?!/)", parts.query) or not re.fullmatch(r"/zwipe_rank_(main|cand)", parts.path):
        raise BadInput("the databases have to be run.sh's own copies on this machine")


class Server:
    """One zerver and its database."""

    def __init__(self, name, base, db):
        require_local(base)
        require_copy(db)
        self.name, self.base, self.db, self.token = name, base, db, None
        # No proxy: a request never leaves this machine.
        self.http = urllib.request.build_opener(urllib.request.ProxyHandler({}))

    def call(self, method, path, body=None, tries=8):
        """Sends one request and answers its JSON, waiting out rate limits and dropped connections."""
        headers = {"content-type": "application/json", "x-time-zone": "UTC"}
        if self.token:
            headers["authorization"] = f"Bearer {self.token}"
        data = None if body is None else json.dumps(body).encode()
        request = urllib.request.Request(self.base + path, data=data, headers=headers, method=method)
        try:
            with self.http.open(request, timeout=60) as reply:
                text = reply.read()
        except urllib.error.HTTPError as error:
            if error.code in (429, 500, 503) and tries > 1:
                time.sleep(3)
                return self.call(method, path, body, tries - 1)
            if error.code == 401 and self.token and tries > 1:
                self.sign_in()
                return self.call(method, path, body, 1)
            detail = error.read().decode(errors="replace")[:300]
            raise BadInput(f"{self.name}: {method} {path} answered {error.code}: {detail}") from None
        return json.loads(text) if text else None

    def sign_in(self):
        """Signs the seeded account in."""
        self.token = None
        self.token = self.call("POST", "/api/auth/login", ACCOUNT)["access_token"]["value"]

    def sql(self, script, **values):
        """Runs `script` through psql, with `values` as its variables, and answers rows of text."""
        args = ["psql", self.db, "-XAtq", "-F", "\x1f", "-v", "ON_ERROR_STOP=1"]
        for key, value in values.items():
            args += ["-v", f"{key}={value}"]
        done = subprocess.run(args, input=script, capture_output=True, text=True, check=False)
        if done.returncode != 0:
            raise BadInput(f"{self.name}'s database refused a query: {done.stderr.strip()[:300]}")
        return [line.split("\x1f") for line in done.stdout.splitlines() if line]

    def shuffled(self, on):
        """Turns the shuffle inside a hand on or off, on fresh connections."""
        path = "reset search_path" if on else "set search_path = rank_order, public, pg_catalog"
        name = urlsplit(self.db).path.lstrip("/")
        self.sql(
            f"alter database {name} {path};"
            "select pg_terminate_backend(pid) from pg_stat_activity"
            " where datname = current_database() and pid <> pg_backend_pid();"
        )


def find_card(server, name):
    """The printing a search would show for `name`: (id, oracle id, name, type line, roles)."""
    rows = server.sql(
        """select l.id, l.oracle_id, l.name, l.type_line, p.card_roles
           from latest_cards l join card_profiles p on p.scryfall_data_id = l.id
           where not p.is_token and l.layout not in ('art_series', 'token', 'double_faced_token', 'emblem')
             and (lower(l.name) = lower(:'name') or lower(split_part(l.name, ' // ', 1)) = lower(:'name'))
           order by lower(l.name) = lower(:'name') desc limit 1;""",
        name=name,
    )
    if not rows:
        raise BadInput(f"no card is named `{name}` in the local catalog")
    return rows[0]


def scored(server, oracle_id):
    """Whether the commander has synergy scores."""
    return bool(server.sql(
        "select 1 from commander_synergy where oracle_id = :'oracle'::uuid"
        " and jsonb_array_length(payload -> 'lists') > 0;",
        oracle=oracle_id,
    ))


def pile_card(card, related):
    """A card as the server answered it, down to what the page shows."""
    data, profile = card["scryfall_data"], card["card_profile"]
    return PileCard(
        id=data["id"], oracle_id=data["oracle_id"], name=data["name"],
        roles=tuple(profile.get("card_roles") or ()),
        is_land="land" in (data.get("type_line") or "").lower(), related=related,
    )


def query(format_name, colors, no_lands):
    """The search the Add screen sends when it opens on a deck with a commander."""
    body = {
        "is_token": False, "is_playable": True, "digital": False, "oversized": False,
        "content_warning": False, "language": "en", "synergy": True, "include_skipped": False,
        "legalities_contains_any": [format_name], "color_identity_within": colors, "offset": 0,
    }
    if no_lands:
        body["card_type_excludes_any"] = ["Land"]
    return body


def deal(server, deck_id, body):
    """One page: its cards in order, and the same without its deep-pool card."""
    reply = server.call("POST", f"/api/deck/{deck_id}/card/search", body)
    if not reply["synergy_applied"]:
        raise BadInput(f"{server.name} answered without synergy scores, so there is no order to compare")
    related_from = reply.get("related_from")
    cards = [
        pile_card(card, related_from is not None and place >= related_from)
        for place, card in enumerate(reply["cards"])
    ]
    return cards, split_probe(cards, body["limit"], related_from)[0]


def fetch_cards(server, deck_id):
    """The deck's main board and its profile."""
    deck = server.call("GET", f"/api/deck/{deck_id}")
    cards = []
    for entry in deck["entries"]:
        if entry["deck_card"]["board"] == "deck":
            card = pile_card(entry["card"], related=False)
            cards.append(DeckCard(card.name, entry["deck_card"]["quantity"], card.roles, card.is_land))
    return cards, deck["deck_profile"]


class Deck:
    """One deck on every server in `servers`, deleted on the way out."""

    def __init__(self, servers, title, zone, format_name, lines):
        self.servers, self.id = servers, str(uuid.uuid5(DECK_IDS, title))
        self.body = {"name": title[-40:], "id": self.id, "format": format_name, **zone}
        self.text = "\n".join(f"{copies} {name}" for copies, name in lines)
        self.unresolved = []

    def __enter__(self):
        for server in self.servers:
            server.call("POST", "/api/deck", self.body)
            done = server.call("POST", f"/api/deck/{self.id}/card/import", {"text": self.text, "board": "deck"})
            self.unresolved = [card["name"] for card in done["unresolved"]]
        return self

    def __exit__(self, *_):
        for server in self.servers:
            try:
                server.call("DELETE", f"/api/deck/{self.id}")
            except (BadInput, OSError) as error:
                print(f"couldn't delete a test deck on {server.name}: {error}", file=sys.stderr)

    def deal_all(self, bodies):
        """Each server's page as the app gets it, then its order with the shuffle off."""
        hands = {s.name: deal(s, self.id, {**bodies[s.name], "limit": TOP}) for s in self.servers}
        orders = {}
        for server in self.servers:
            server.shuffled(False)
            try:
                orders[server.name] = deal(server, self.id, {**bodies[server.name], "limit": DEPTH})[1]
            finally:
                server.shuffled(True)
            # A dealt page is most of the first hand, so its cards have to lead the unshuffled order.
            first = {card.oracle_id for card in orders[server.name][:TOP]}
            if not {c.oracle_id for c in hands[server.name][1] if not c.related} <= first:
                raise BadInput(f"{server.name}'s unshuffled order doesn't match the hand it dealt")
        return {name: hand[0] for name, hand in hands.items()}, orders


def zone_of(server, deck):
    """The command zone's fields, its colors, and its cards."""
    found = [find_card(server, name) for name in deck.commanders]
    zone = {"commander_id": found[0][0]}
    if len(found) == 2:
        slot = "background_id" if "Background" in found[1][3] else "partner_commander_id"
        zone[slot] = found[1][0]
    rows = server.sql(
        "select distinct jsonb_array_elements_text(to_jsonb(color_identity)) from scryfall_data"
        " where id = any(:'ids'::uuid[]);",
        ids="{" + ",".join(card[0] for card in found) + "}",
    )
    return zone, sorted(row[0] for row in rows), found


def compare_deck(servers, path, deck, swipes, sizes, caps):
    """Everything one page shows."""
    main, _ = servers
    zone, colors, found = zone_of(main, deck)
    name = path.stem
    notes = []
    with Deck([main], f"{name} whole", zone, deck.format, deck.cards) as whole:
        cards, _ = fetch_cards(main, whole.id)
        if whole.unresolved:
            notes.append("Not found, so left out: " + ", ".join(whole.unresolved))
    if caps:
        notes.append("Cut decks keep at most " + ", ".join(f"{n} {kind}" for kind, n in caps.items()))
    sections = []
    done = set()
    for size in sizes:
        stage = cut(cards, size, caps)
        held = sum(card.copies for card in stage)
        if held in done or held == 0:
            continue
        done.add(held)
        with Deck(servers, f"{name} {size}", zone, deck.format, [(c.copies, c.name) for c in stage]) as built:
            both = {s.name: fetch_cards(s, built.id) for s in servers}
            rows = {s.name: standing(*both[s.name]) for s in servers}
            bodies = {}
            for server in servers:
                lands = rows[server.name][0]
                target = lands["target"]
                if server is main and deck_size(deck.format) == 60:
                    # Main's own default for a 60-card deck.
                    target = 17
                # The app drops lands from the pile once the deck reaches its land target.
                bodies[server.name] = query(deck.format, colors, lands["held"] >= target)
            hands, orders = built.deal_all(bodies)
            html = page.standing_table(rows["cand"])
            html += "<h3>In rank order</h3>"
            html += page.order_section(orders["main"], orders["cand"], TOP, ["Today", "New"])
            html += page.hand_section(hands["main"], hands["cand"])
            sections.append((f"{held} cards", html))
            if swipes:
                sections.append(swiped(servers, built, bodies, orders, swipes, held))
    return {
        "title": name.replace("_", " ").replace("-", " ").capitalize(),
        "commander": " and ".join(card[2] for card in found),
        "notes": notes, "sections": sections,
    }


def swiped(servers, built, bodies, before, swipes, held):
    """Plays the swipes on both servers, then deals again."""

    def elsewhere(name):
        found = find_card(servers[0], name)
        return PileCard(found[0], found[1], found[2], tuple(json.loads(found[4] or "[]")), "Land" in found[3])

    picked = pick(swipes, before["main"], elsewhere)
    for server in servers:
        for verb, card in picked:
            if verb == "skip":
                server.call("POST", f"/api/deck/{built.id}/suppressions", {"oracle_id": card.oracle_id})
            else:
                server.call("POST", f"/api/deck/{built.id}/card", {
                    "scryfall_data_id": card.id, "oracle_id": card.oracle_id, "quantity": 1, "board": "deck",
                })
    _, after = built.deal_all(bodies)
    gone = {card.oracle_id for _, card in picked}
    left = [card for card in before["cand"] if card.oracle_id not in gone]
    items = "".join(
        f"<li>{'Added' if verb == 'add' else 'Skipped'} {page.escape(card.name)}"
        f' <span class="muted">({page.escape(page.roles_text(card))})</span></li>'
        for verb, card in picked
    )
    html = f"<p>The same swipes on both sides:</p><ul>{items}</ul>"
    html += "<h3>New order before and after the swipes</h3>"
    html += "<p>The swiped cards are left out of the first list, so only the ranking moves.</p>"
    html += page.order_section(left, after["cand"], TOP, ["Before", "After"])
    html += "<h3>Today and new, both after the swipes</h3>"
    html += page.order_section(after["main"], after["cand"], TOP, ["Today", "New"])
    return f"{held} cards, after some swipes", html


def read_inputs(folder):
    """Every `<name>.txt` list in `folder`, with `<name>.swipes` when there is one."""
    out = []
    for path in sorted(Path(folder).glob("*.txt")):
        try:
            deck = parse_deck(path.read_text(encoding="utf-8"))
            script = path.with_suffix(".swipes")
            swipes = parse_swipes(script.read_text(encoding="utf-8")) if script.exists() else []
        except BadInput as error:
            raise BadInput(f"{path.name}: {error}") from None
        out.append((path, deck, swipes))
    if not out:
        raise BadInput(f"no .txt deck lists in {folder}")
    return out


def require_scores(server, inputs):
    """Stops, naming every commander the local database has no synergy scores for."""
    missing = set()
    for _, deck, _ in inputs:
        found = find_card(server, deck.commanders[0])
        if not scored(server, found[1]):
            missing.add(found[2])
    if missing:
        raise BadInput(
            "no synergy scores in the local database for " + "; ".join(sorted(missing))
            + ". Without them the pile has no order to compare. Export them as the README says and "
            "pass the file as SYNERGY_CSV."
        )


def run(args):
    """Reads the inputs and, unless only checking, writes a page per deck."""
    inputs = read_inputs(args.folder)
    sizes, caps = parse_sizes(args.sizes), parse_caps(args.cap)
    if args.check:
        print(f"{len(inputs)} deck list(s) read")
        return
    servers = [
        Server("main", args.main, os.environ["RANK_MAIN_DB"]),
        Server("cand", args.cand, os.environ["RANK_CAND_DB"]),
    ]
    require_scores(servers[0], inputs)
    for server in servers:
        server.sql(UNSHUFFLE)
        server.sign_in()
    for path, deck, swipes in inputs:
        result = compare_deck(servers, path, deck, swipes, sizes, caps)
        result["notes"] += [
            f"Today is {args.main_sha}, new is {args.cand_sha}.",
            "Everyone's swipes come from the export." if args.swipes_source == "real"
            else "Everyone's swipes are the local seed's few, so today's order misses their real pull (about 0.09 at most).",
        ]
        out = Path(args.out) / f"{path.stem}.html"
        out.write_text(page.render(result), encoding="utf-8")
        print(out)


def main():
    """The command line."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder")
    parser.add_argument("--check", action="store_true", help="only read the inputs")
    parser.add_argument("--main")
    parser.add_argument("--cand")
    parser.add_argument("--main-sha", default="main")
    parser.add_argument("--cand-sha", default="the branch")
    parser.add_argument("--sizes", default="30,60,90")
    parser.add_argument("--cap", default="")
    parser.add_argument("--swipes-source", default="")
    parser.add_argument("--out", default=".")
    try:
        run(parser.parse_args())
    except BadInput as error:
        sys.exit(f"rank-compare: {error}")


if __name__ == "__main__":
    main()
