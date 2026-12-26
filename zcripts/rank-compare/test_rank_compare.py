"""python3 -m unittest discover -s zcripts/rank-compare"""

import subprocess
import sys
import unittest
from pathlib import Path

import compare
import page
from decks import BadInput, DeckCard, Swipe, cut, parse_caps, parse_deck, parse_sizes, parse_swipes
from orders import PileCard, moved, movement, pick, split_probe, standing

HERE = Path(__file__).parent


def card(name, *roles, land=False):
    return PileCard(f"id-{name}", f"oracle-{name}", name, roles, land)


def names(cards):
    return [c.name for c in cards]


class Lists(unittest.TestCase):
    def test_reads_archidekt_moxfield_and_plain_lists(self):
        archidekt = "1x Shorikai, Genesis Engine (neo) 234 [Commander{top}]\n2x Island (neo) 1 *F* [Land]\n1x Opt (xln) 65 [Maybeboard{noDeck}]"
        sections = "Commander (1)\n1 Shorikai, Genesis Engine\n\nDeck\n2 Island\n\nSIDEBOARD:\n1 Opt"
        plain = "Commander: Shorikai, Genesis Engine\r\n2 Island\r\n// Maybeboard\r\n1 Opt"
        for text in (archidekt, sections, plain):
            deck = parse_deck(text)
            self.assertEqual(deck.commanders, ["Shorikai, Genesis Engine"], text)
            self.assertEqual(deck.cards, [(2, "Island")], text)

    def test_a_double_faced_name_keeps_both_faces(self):
        deck = parse_deck("Commander: X\n1 Birgi, God of Storytelling // Harnfel, Horn of Bounty")
        self.assertEqual(deck.cards, [(1, "Birgi, God of Storytelling // Harnfel, Horn of Bounty")])

    def test_a_list_with_no_commander_is_refused(self):
        with self.assertRaisesRegex(BadInput, "no commander"):
            parse_deck("1 Island")

    def test_swipe_lines(self):
        self.assertEqual(
            parse_swipes("skip 10 wipe\nadd Sol Ring # mine\n\n"),
            [Swipe("skip", 10, role="wipe"), Swipe("add", name="Sol Ring")],
        )
        with self.assertRaisesRegex(BadInput, "line 2"):
            parse_swipes("skip 1 ramp\nmaybe Opt")

    def test_sizes_and_caps(self):
        self.assertEqual(parse_sizes("60, 30"), [30, 60])
        self.assertEqual(parse_caps("removal=3,wipe=0"), {"removal": 3, "wipe": 0})
        for bad in (lambda: parse_sizes("half"), lambda: parse_caps("removal")):
            with self.assertRaises(BadInput):
                bad()


class Cuts(unittest.TestCase):
    cards = [DeckCard("Island", 20, (), True)] + [DeckCard(f"Spell {n}", 1, ("removal",) if n < 10 else (), False) for n in range(40)]

    def test_a_smaller_cut_sits_inside_a_larger_one_and_repeats(self):
        small, large = (dict((c.name, c.copies) for c in cut(self.cards, n)) for n in (20, 40))
        self.assertEqual(sum(small.values()), 20)
        self.assertEqual(sum(large.values()), 40)
        self.assertTrue(all(large[name] >= copies for name, copies in small.items()))
        self.assertEqual(cut(self.cards, 20), cut(self.cards, 20))

    def test_a_cap_holds_and_other_cards_fill_the_size(self):
        held = cut(self.cards, 45, {"removal": 2})
        self.assertEqual(sum(c.copies for c in held), 45)
        self.assertEqual(sum(1 for c in held if "removal" in c.roles), 2)


class Orders(unittest.TestCase):
    def test_a_full_page_gives_up_its_deep_card_and_a_topped_up_one_has_none(self):
        full = [card(str(n)) for n in range(25)]
        rest, probe = split_probe(full, 25, None)
        self.assertEqual(probe.name, "17")
        self.assertEqual(len(rest), 24)
        self.assertEqual(split_probe(full, 25, 24), (full, None))
        self.assertEqual(split_probe(full[:20], 25, None), (full[:20], None))

    def test_movement_names_arrivals_and_departures(self):
        a, b, c, d = (card(n) for n in "abcd")
        rows, gone = movement([a, b, c], [c, d, a, b], 2)
        self.assertEqual([(r[0].name, moved(r[1], r[2], 2)) for r in rows], [("c", "in, was 3"), ("d", "new")])
        self.assertEqual([(g[0].name, g[1], g[2]) for g in gone], [("a", 1, 3), ("b", 2, 4)])
        self.assertEqual([moved(1, 4, 5), moved(4, 1, 5), moved(2, 2, 5)], ["up 3", "down 3", "same"])

    def test_standing_paces_a_target_by_how_full_the_deck_is(self):
        cards = [DeckCard("Island", 30, (), True), DeckCard("Bolt", 1, ("removal",), False), DeckCard("Bear", 19, (), False)]
        rows = {r["label"]: r for r in standing(cards, {"format": "commander", "ramp_target": 0, "draw_target": None})}
        self.assertEqual((rows["Removal"]["pace"], rows["Removal"]["behind"]), (4, 3))
        self.assertEqual((rows["Lands"]["held"], rows["Lands"]["behind"]), (30, 0))
        self.assertEqual((rows["Ramp"]["target"], rows["Ramp"]["behind"]), (0, 0))
        self.assertEqual(rows["Card draw"]["target"], 10)
        sixty = {r["label"]: r for r in standing(cards, {"format": "modern"})}
        self.assertEqual((sixty["Lands"]["target"], sixty["Removal"]["target"]), (24, None))

    def test_scripted_swipes_take_the_top_of_the_pile_once(self):
        pile = [card("Wrath", "wipe", "removal"), card("Path", "removal"), card("Pyre", "wipe")]
        picked = pick([Swipe("skip", 1, role="wipe"), Swipe("add", 5, role="removal"), Swipe("skip", name="opt")],
                      pile, lambda name: card(name.title()))
        self.assertEqual([(v, c.name) for v, c in picked], [("skip", "Wrath"), ("add", "Path"), ("skip", "Opt")])


class LocalOnly(unittest.TestCase):
    def test_only_this_machine_and_the_runs_own_databases(self):
        ok = "postgres://u@localhost:5433/zwipe_rank_main"
        compare.Server("main", "http://127.0.0.1:3301", ok)
        compare.Server("main", "http://127.0.0.1:3301", "postgres:///zwipe_rank_cand?user=u")
        for base, db in [
            ("https://api.zwipe.net", ok), ("http://api.zwipe.net", ok), ("http://localhost@evil.test", ok), (None, ok),
            ("http://localhost:3301", "postgres://u@db.test/zwipe_rank_main"),
            ("http://localhost:3301", "postgres:///zwipe_rank_main?host=db.test"),
            ("http://localhost:3301", "postgres:///zwipe_rank_main?hostaddr=10.0.0.1"),
            ("http://localhost:3301", "postgres://u@localhost/zwipe"),
        ]:
            with self.assertRaises(BadInput, msg=f"{base} {db}"):
                compare.Server("main", base, db)


class FakeServer:
    """Answers as zerver would over a fixed order, so a whole page renders without one."""

    def __init__(self, name, order, scored=True):
        self.name, self.order, self.has_scores = name, order, scored
        self.unshuffled, self.decks, self.gone, self.calls = False, {}, set(), []

    def shuffled(self, on):
        self.unshuffled = not on

    def sql(self, script, **values):
        if "commander_synergy" in script:
            return [["1"]] if self.has_scores else []
        if "jsonb_array_elements_text" in script:
            return [["U"], ["W"]]
        name = values["name"]
        return [[f"id-{name}", f"oracle-{name}", name, "Instant", "[]"]]

    def full(self, c):
        return {"scryfall_data": {"id": c.id, "oracle_id": c.oracle_id, "name": c.name, "type_line": "Land" if c.is_land else "Instant"},
                "card_profile": {"card_roles": list(c.roles)}}

    def call(self, method, path, body=None):
        self.calls.append((method, path.split("/")[-1], body))
        if path == "/api/deck":
            self.decks[body["id"]], self.gone = [], set()
        elif path.endswith("/import"):
            deck = path.split("/")[3]
            for line in body["text"].splitlines():
                copies, name = line.split(" ", 1)
                self.decks[deck].append((int(copies), card(name, land=name in ("Island", "Plains"))))
            return {"imported": [], "unresolved": [{"name": "Nope"}]}
        elif path.endswith("/search"):
            left = [c for c in self.order if c.oracle_id not in self.gone]
            band = left[: body["limit"] - 1]
            if not self.unshuffled:
                band = band[::-1]
            cards = band[:17] + [left[-1]] + band[17:]
            return {"cards": [self.full(c) for c in cards], "synergy_applied": True}
        elif path.endswith(("/suppressions", "/card")):
            self.gone.add(body["oracle_id"])
        elif method == "GET":
            entries = [{"card": self.full(c), "deck_card": {"board": "deck", "quantity": n}} for n, c in self.decks[path.split("/")[-1]]]
            return {"entries": entries, "deck_profile": {"format": "commander"}}
        elif method == "DELETE":
            del self.decks[path.split("/")[-1]]
        return None


class Pages(unittest.TestCase):
    def setUp(self):
        order = [card(f"Card {n}", *(("wipe",) if n % 5 == 0 else ("ramp",) if n % 3 == 0 else ())) for n in range(400)]
        self.main = FakeServer("main", order)
        self.cand = FakeServer("cand", order[30:35] + order[:30] + order[35:])
        self.path, self.deck, self.swipes = compare.read_inputs(HERE / "example")[0]

    def test_a_deck_page_shows_both_orders_and_the_swipes(self):
        result = compare.compare_deck([self.main, self.cand], self.path, self.deck, self.swipes, [10, 30], {"land": 20})
        html = page.render(result)
        self.assertEqual([head for head, _ in result["sections"]],
                         ["10 cards", "10 cards, after some swipes", "30 cards", "30 cards, after some swipes"])
        for text in ("in, was 31", "Fell out of the first 25", "Where it should be by now", "Skipped Card 0", "Added Card 3",
                     "Not found, so left out: Nope", "20 cards are in both hands"):
            self.assertIn(text, html)
        self.assertFalse(self.main.decks or self.cand.decks, "every test deck is deleted")
        self.assertEqual([c for c in self.main.calls if c[1] in ("suppressions", "card")],
                         [c for c in self.cand.calls if c[1] in ("suppressions", "card")])

    def test_lands_leave_the_pile_at_the_target(self):
        deck = parse_deck("Commander: X\n40 Island\n5 Opt")
        compare.compare_deck([self.main, self.cand], self.path, deck, [], [45], {})
        bodies = [c[2] for c in self.main.calls if c[1] == "search"]
        self.assertTrue(bodies and all(b["card_type_excludes_any"] == ["Land"] for b in bodies))

    def test_an_order_that_does_not_match_its_hand_stops(self):
        self.cand.shuffled = lambda on: setattr(self.cand, "order", self.cand.order[::-1])
        with self.assertRaisesRegex(BadInput, "doesn't match the hand"):
            compare.compare_deck([self.main, self.cand], self.path, self.deck, [], [30], {})

    def test_a_commander_without_scores_stops_by_name(self):
        self.main.has_scores = False
        with self.assertRaisesRegex(BadInput, "Shorikai, Genesis Engine.*SYNERGY_CSV"):
            compare.require_scores(self.main, compare.read_inputs(HERE / "example"))

    def test_names_are_escaped(self):
        html = page.order_section([card("<b>")], [card("<b>")], 25, ["Today", "New"])
        self.assertNotIn("<td><b>", html)

    def test_check_reads_without_servers(self):
        done = subprocess.run([sys.executable, HERE / "compare.py", "--check", HERE / "example"], capture_output=True, text=True)
        self.assertEqual((done.returncode, done.stdout), (0, "1 deck list(s) read\n"), done.stderr)


if __name__ == "__main__":
    unittest.main()
