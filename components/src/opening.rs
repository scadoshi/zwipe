//! The opening sequence of the signed-out entry: the logo alone on a blank
//! page, then the cards swoop in to form a sphere behind the screen, then the
//! header appears, the logo dissipates and the pane eases in.
//!
//! [`OpeningState`] is the whole sequence as a pure machine; [`Opening`] runs
//! it. The layer is the inside of a ball of small art tiles in CSS 3D (the
//! rules are in `magic.css`): rows by latitude, as many tiles on a row as its
//! circumference holds, each tile smaller than its spacing both ways so no two
//! can touch, bent to the ball by a few strips, with the eye off the ball's
//! center as in the approved mock, dimmed behind the page color. Nothing shows
//! before it is loaded: the cards stay hidden until every image has settled;
//! one that fails is dropped and the rest still form the sphere, and if none
//! loads a still picture of the sphere stands in. The host holds its header and
//! footer back through the `data-header` attribute on the `.opening` element,
//! which keeps their boxes so nothing shifts when they appear.

use std::collections::HashSet;
use std::time::Duration;

use dioxus::prelude::*;
use zwipe_core::domain::logo;

use crate::{Decode, swipe_stack};

/// Small card images from Scryfall's CDN, the same host the card images come from. Each tile
/// shows the art box of one (about 13KB), so no two tiles on a window show the same card.
const ART: [&str; 130] = [
    "https://cards.scryfall.io/small/front/a/8/a808868f-aea8-4651-9357-85a4d7b4f290.jpg?1783932632",
    "https://cards.scryfall.io/small/front/b/6/b6af9894-95b5-4c8e-902f-a9ba70f02e4a.jpg?1783909067",
    "https://cards.scryfall.io/small/front/5/9/59faa45d-868b-4bc7-934c-0e077642e129.jpg?1783920128",
    "https://cards.scryfall.io/small/front/c/9/c9f88a40-a6ed-4c1f-a309-011aca1acddd.jpg?1783913732",
    "https://cards.scryfall.io/small/front/b/f/bf4b9a8a-b42a-46fb-b0d0-9cf800f63c8a.jpg?1783932660",
    "https://cards.scryfall.io/small/front/1/c/1cb06c70-7ff2-4c88-9931-1bfe8a3226d9.jpg?1783903742",
    "https://cards.scryfall.io/small/front/b/c/bc6ffc1c-575b-4116-83c9-d13b29886c35.jpg?1783908915",
    "https://cards.scryfall.io/small/front/5/8/58f311e7-7ebf-4428-b5a3-154255eb3ba1.jpg?1783938179",
    "https://cards.scryfall.io/small/front/6/6/66898970-b99b-48f2-9240-68c301c95500.jpg?1783909431",
    "https://cards.scryfall.io/small/front/5/1/51710b19-68e3-4853-901f-e618bde61161.jpg?1783909052",
    "https://cards.scryfall.io/small/front/a/9/a934590b-5c70-4f07-af67-fbe817a99531.jpg?1783922689",
    "https://cards.scryfall.io/small/front/6/2/621cfd79-be4e-41e3-95ce-62b0eeff5baf.jpg?1783936010",
    "https://cards.scryfall.io/small/front/9/2/92ea1575-eb64-43b5-b604-c6e23054f228.jpg?1783932546",
    "https://cards.scryfall.io/small/front/5/a/5aa75f2b-53c5-47c5-96d2-ab796358a96f.jpg?1783935269",
    "https://cards.scryfall.io/small/front/8/3/83f43730-1c1f-4150-8771-d901c54bedc4.jpg?1783932548",
    "https://cards.scryfall.io/small/front/5/9/594cb7dc-ea88-4909-ab40-1d40fecc9817.jpg?1783932950",
    "https://cards.scryfall.io/small/front/b/4/b475b071-5545-483e-a397-89451f258602.jpg?1783907325",
    "https://cards.scryfall.io/small/front/e/8/e83e6d7a-3af0-4955-8004-2310f051e306.jpg?1783923225",
    "https://cards.scryfall.io/small/front/8/b/8bf3929c-957f-4ea2-a27d-7d53979844af.jpg?1783911211",
    "https://cards.scryfall.io/small/front/5/b/5b483db6-b614-4af1-820a-42a4ee0c8707.jpg?1783937083",
    "https://cards.scryfall.io/small/front/a/9/a9738cda-adb1-47fb-9f4c-ecd930228c4d.jpg?1791803835",
    "https://cards.scryfall.io/small/front/f/9/f9e79b59-94c8-4697-bf88-f0a0433170f5.jpg?1783928203",
    "https://cards.scryfall.io/small/front/7/b/7b7a348a-51f7-4dc5-8fe7-1c70fea5e050.jpg?1783915686",
    "https://cards.scryfall.io/small/front/6/f/6f3d2dc5-7b9d-4af6-9f3b-4de90fbf63c9.jpg?1783934125",
    "https://cards.scryfall.io/small/front/8/9/89511ab5-8ea6-4f07-a80b-c1ec7e89924e.jpg?1783915411",
    "https://cards.scryfall.io/small/front/2/2/22e08a78-55b7-46b0-bd1a-a51548fc1861.jpg?1789599789",
    "https://cards.scryfall.io/small/front/e/e/ee0e17cb-a729-4be9-9fe3-e71ba45f0a6e.jpg?1783910704",
    "https://cards.scryfall.io/small/front/0/2/02784619-5c2a-4aab-9acc-a8edb99ab46b.jpg?1783925868",
    "https://cards.scryfall.io/small/front/1/c/1c9675fb-1a89-420f-aea8-50e0642f549c.jpg?1783918516",
    "https://cards.scryfall.io/small/front/e/1/e1f723a8-0be9-4270-b451-a52d6b2fda4e.jpg?1783903809",
    "https://cards.scryfall.io/small/front/a/4/a47d6756-400c-4d45-8708-8a8e95c926c8.jpg?1789752818",
    "https://cards.scryfall.io/small/front/0/6/0663dcc8-2f72-4439-bfa9-06c4ef06c54d.jpg?1783911391",
    "https://cards.scryfall.io/small/front/a/b/ab135925-d924-456d-851a-6ccdaaf27271.jpg?1783909083",
    "https://cards.scryfall.io/small/front/4/2/42ce2d7f-5924-47c0-b5ed-dacf9f9617a0.jpg?1783909087",
    "https://cards.scryfall.io/small/front/3/d/3d6eacf2-f6c7-4ede-b5a5-7463602699ae.jpg?1783903797",
    "https://cards.scryfall.io/small/front/c/7/c70d3706-9d28-49ac-8718-4a516413e727.jpg?1783903809",
    "https://cards.scryfall.io/small/front/9/a/9a52c265-6920-4929-ba0a-70da08df01f1.jpg?1783936544",
    "https://cards.scryfall.io/small/front/0/2/02c961cc-99d7-42e7-97c7-1b5f3e2b9929.jpg?1783908432",
    "https://cards.scryfall.io/small/front/2/7/27554761-8d6e-4de4-8ce3-f31b2c03708c.jpg?1783906046",
    "https://cards.scryfall.io/small/front/1/b/1b323e2c-59dd-4d70-9a48-b10f807bb818.jpg?1783936777",
    "https://cards.scryfall.io/small/front/d/9/d96266b3-a7cb-40ce-a328-ac13719fe5f0.jpg?1783936677",
    "https://cards.scryfall.io/small/front/1/8/18092f68-b96e-4084-9eba-b240d2195d81.jpg?1783925668",
    "https://cards.scryfall.io/small/front/a/8/a829747f-cf9b-4d81-ba66-9f0630ed4565.jpg?1783909078",
    "https://cards.scryfall.io/small/front/9/f/9f37c5b6-a59c-45cd-9a99-e9357fe9ea1b.jpg?1783919146",
    "https://cards.scryfall.io/small/front/f/f/ff3b0dba-0207-4249-bdab-e807c76ce39e.jpg?1783908893",
    "https://cards.scryfall.io/small/front/8/3/83d0b761-d694-4232-9f40-5bd8c82a05f1.jpg?1783906053",
    "https://cards.scryfall.io/small/front/e/c/ec7d6864-7b6b-4f74-8474-9b9ec96b1d33.jpg?1789599806",
    "https://cards.scryfall.io/small/front/a/1/a1c71f3e-16be-492a-8a3e-5911867270bd.jpg?1783907106",
    "https://cards.scryfall.io/small/front/e/f/efc52d02-7d22-4ff6-b104-a6fe704e8ef2.jpg?1789752915",
    "https://cards.scryfall.io/small/front/3/c/3c429c40-2389-41e5-8681-4bb274e25eba.jpg?1783921913",
    "https://cards.scryfall.io/small/front/4/1/4131fa63-5afc-4b63-a4b4-f47b4bced87f.jpg?1783907100",
    "https://cards.scryfall.io/small/front/9/c/9ce7113b-08f7-4584-b65f-a7b5caa90c2f.jpg?1783911933",
    "https://cards.scryfall.io/small/front/8/9/89f612d6-7c59-4a7b-a87d-45f789e88ba5.jpg?1789015964",
    "https://cards.scryfall.io/small/front/d/d/dd29a0e5-c1de-4e8a-8866-715e9f9cde1f.jpg?1783907099",
    "https://cards.scryfall.io/small/front/5/8/58d26b54-0093-4e90-a2b1-b57c64340f9c.jpg?1788489457",
    "https://cards.scryfall.io/small/front/1/8/1825a719-1b2a-4af9-9cd2-7cb497cd0317.jpg?1783921916",
    "https://cards.scryfall.io/small/front/f/2/f21a70d2-53ec-4fee-b7bc-b459309fe657.jpg?1783914955",
    "https://cards.scryfall.io/small/front/5/2/52d3005f-a1c7-4ef5-911f-ccc0752f4181.jpg?1783917037",
    "https://cards.scryfall.io/small/front/e/0/e01367cb-79f4-4ed9-b12c-66f3c30264a0.jpg?1783938704",
    "https://cards.scryfall.io/small/front/a/5/a564c2e8-f49f-4ed7-850f-7c8bc92e4926.jpg?1783906041",
    "https://cards.scryfall.io/small/front/2/0/20fec71b-a9e8-4b2d-b480-6a977e29a5a6.jpg?1783925680",
    "https://cards.scryfall.io/small/front/a/1/a1c2a8da-56b0-4cab-b07b-10cac92c72c5.jpg?1783903819",
    "https://cards.scryfall.io/small/front/e/6/e66d4541-160c-4137-98e7-0eaa692c7d7a.jpg?1783908893",
    "https://cards.scryfall.io/small/front/0/e/0e13f735-54fa-42b6-aea4-ced33811d7d4.jpg?1783915679",
    "https://cards.scryfall.io/small/front/3/4/34a0203f-9cce-43a4-9cb7-8ce6647895cd.jpg?1783918468",
    "https://cards.scryfall.io/small/front/e/e/ee008d81-df28-49a8-917d-44f66527e469.jpg?1783907079",
    "https://cards.scryfall.io/small/front/7/3/7373fe95-ad1c-44b9-8c7f-464ce8cbffc6.jpg?1783926501",
    "https://cards.scryfall.io/small/front/b/7/b7d4377e-d96f-475b-9512-0a1c4fbcd4e3.jpg?1789753240",
    "https://cards.scryfall.io/small/front/0/f/0fab9ee8-776a-48e5-b309-bcd381e67bf7.jpg?1783928238",
    "https://cards.scryfall.io/small/front/c/8/c87ebffe-5907-427b-9f9b-7c36a12b4a03.jpg?1783935307",
    "https://cards.scryfall.io/small/front/5/c/5c963d97-c948-45d9-84cc-58e246d35970.jpg?1783938198",
    "https://cards.scryfall.io/small/front/7/c/7c1a7dd8-8034-4f59-a351-33666b26ff5a.jpg?1783931566",
    "https://cards.scryfall.io/small/front/f/5/f511830b-1c1f-4d30-aa5d-4314726d142e.jpg?1783903780",
    "https://cards.scryfall.io/small/front/3/8/38048d14-3463-4157-951f-1d68ec78a64e.jpg?1783909473",
    "https://cards.scryfall.io/small/front/f/1/f11d7311-4066-4a5d-ba28-9857fa707a0b.jpg?1783909073",
    "https://cards.scryfall.io/small/front/d/2/d2124603-d20e-40eb-97f0-a66323397ac2.jpg?1783933451",
    "https://cards.scryfall.io/small/front/2/d/2dd354dd-939e-4b1a-8ed6-fe89a7fd64bf.jpg?1783931067",
    "https://cards.scryfall.io/small/front/4/0/40ca082c-22e2-4edd-b4c2-a07032d4e360.jpg?1789753069",
    "https://cards.scryfall.io/small/front/b/4/b4b36435-55b3-4615-8812-af41d4fc64d9.jpg?1783915656",
    "https://cards.scryfall.io/small/front/e/7/e781b55f-6388-4ab8-be74-7c56eaba1c4d.jpg?1783911914",
    "https://cards.scryfall.io/small/front/9/9/99e0c371-1024-4432-9fd9-3bc29c8d38e4.jpg?1783912996",
    "https://cards.scryfall.io/small/front/5/4/548947dc-a5ca-43b5-9531-bcef20fa4ae5.jpg?1783909069",
    "https://cards.scryfall.io/small/front/0/8/0852f9f3-d7ef-4d31-93e3-93bc7c5a4ec9.jpg?1789753088",
    "https://cards.scryfall.io/small/front/4/2/42acbf52-b137-44f0-a815-2817fe8d2da2.jpg?1783923119",
    "https://cards.scryfall.io/small/front/8/8/882b348c-076b-41d8-b505-063480636669.jpg?1783909062",
    "https://cards.scryfall.io/small/front/8/e/8e37fae5-ddd0-4e16-8581-71579f89d9c5.jpg?1783918462",
    "https://cards.scryfall.io/small/front/b/a/bae6a5fb-39f5-4cf8-85f7-661cb4570507.jpg?1783926470",
    "https://cards.scryfall.io/small/front/f/4/f493ce26-005c-4ddc-80f0-47bea4fd013a.jpg?1783927539",
    "https://cards.scryfall.io/small/front/e/d/ed8d665e-9df6-4ae9-a567-977c687fa8e2.jpg?1789753065",
    "https://cards.scryfall.io/small/front/0/e/0e51d796-7279-4c06-87f0-37adbdaa41df.jpg?1783931543",
    "https://cards.scryfall.io/small/front/1/e/1e82aa17-1eac-49e8-8a63-50357e564997.jpg?1789599820",
    "https://cards.scryfall.io/small/front/e/c/eca092fc-7c67-4a73-989e-5297bbaaea76.jpg?1783912883",
    "https://cards.scryfall.io/small/front/7/0/70a45e9b-699e-425a-9f3d-267274830d3e.jpg?1783935140",
    "https://cards.scryfall.io/small/front/7/d/7d4c90de-49aa-43ed-a18a-f7f96268e5eb.jpg?1783938332",
    "https://cards.scryfall.io/small/front/4/a/4a433310-3fe2-4156-864d-7a6b2638340b.jpg?1783930678",
    "https://cards.scryfall.io/small/front/c/d/cd6d61e9-239d-472b-a603-94290efbdad9.jpg?1789753258",
    "https://cards.scryfall.io/small/front/4/3/43c037e3-7d1a-48ca-8ecc-276696592f62.jpg?1783930674",
    "https://cards.scryfall.io/small/front/b/7/b7c47024-5e08-4b17-b41a-7647f8b814b9.jpg?1783907042",
    "https://cards.scryfall.io/small/front/d/7/d74f59cd-0b58-4dbc-a4e7-742b012ba749.jpg?1783903759",
    "https://cards.scryfall.io/small/front/9/0/90c423cc-1264-4067-9c50-e7c88c68ef2d.jpg?1783904544",
    "https://cards.scryfall.io/small/front/4/8/4805c303-e73b-443b-a09f-49d2c2c88bb5.jpg?1783909059",
    "https://cards.scryfall.io/small/front/7/a/7a8b1c49-8594-426d-b585-41140235bb0e.jpg?1783903761",
    "https://cards.scryfall.io/small/front/f/1/f13553a6-d565-4c18-a60d-20021bc813e7.jpg?1783911370",
    "https://cards.scryfall.io/small/front/b/8/b88a4943-bd1b-4d10-9cd3-b2ab91b25c10.jpg?1783932604",
    "https://cards.scryfall.io/small/front/7/d/7dcdf1db-bfaf-4160-8003-1fa2e56b00dc.jpg?1783939069",
    "https://cards.scryfall.io/small/front/5/d/5dbc2162-238d-492b-b629-94f771230d92.jpg?1783908616",
    "https://cards.scryfall.io/small/front/f/9/f9f617e9-4142-4c49-ad6e-aaaeee91d59c.jpg?1789753271",
    "https://cards.scryfall.io/small/front/5/2/523414cb-f8db-407a-808a-01454e03d8b9.jpg?1783918448",
    "https://cards.scryfall.io/small/front/a/f/af915ed2-1f34-43f6-85f5-2430325b720f.jpg?1783932609",
    "https://cards.scryfall.io/small/front/5/d/5d58ba68-05c1-4cd8-a93d-321cd1739ccb.jpg?1783936738",
    "https://cards.scryfall.io/small/front/b/a/ba86688d-18f0-4b5c-a797-42bf125a6c9f.jpg?1783904436",
    "https://cards.scryfall.io/small/front/3/e/3e76be46-cf81-4fef-bc5b-f87666cb0413.jpg?1783906034",
    "https://cards.scryfall.io/small/front/8/e/8ee443cc-e17a-493b-9c93-1f9e141a30e4.jpg?1789644446",
    "https://cards.scryfall.io/small/front/4/1/41040541-b129-4cf4-9411-09b1d9d32c19.jpg?1783909047",
    "https://cards.scryfall.io/small/front/0/8/08005be9-fbf4-43e6-a742-b1fb8196c4a5.jpg?1783903738",
    "https://cards.scryfall.io/small/front/d/d/ddd26152-5e1f-4c48-99e0-a4fdc5155d98.jpg?1789753352",
    "https://cards.scryfall.io/small/front/6/2/62901ae9-98dd-466b-8358-f5abd765b3c0.jpg?1789753333",
    "https://cards.scryfall.io/small/front/5/3/5383f45e-3da2-40fb-beee-801448bbb60f.jpg?1783909048",
    "https://cards.scryfall.io/small/front/e/a/ea123356-3055-4e42-b816-ac3c4e9087d1.jpg?1783934108",
    "https://cards.scryfall.io/small/front/f/8/f85ab5f9-508e-45de-8fa1-ce1f16552ffc.jpg?1783938446",
    "https://cards.scryfall.io/small/front/3/2/32fd8b7c-baf3-4d3d-be6f-044a917b11a0.jpg?1783913723",
    "https://cards.scryfall.io/small/front/c/1/c1a31d52-a407-4ded-bfca-cc812f11afa0.jpg?1783921790",
    "https://cards.scryfall.io/small/front/d/5/d5ba6786-c812-4744-bb2e-f180010b18b7.jpg?1789753327",
    "https://cards.scryfall.io/small/front/c/b/cbc25725-1485-4d98-abe1-906520f868d8.jpg?1783907011",
    "https://cards.scryfall.io/small/front/6/6/66024e69-ad60-4c9a-a0ca-da138d33ad80.jpg?1783934955",
    "https://cards.scryfall.io/small/front/a/8/a8a982c8-bc08-44ba-b3ed-9e4b124615d6.jpg?1783910786",
    "https://cards.scryfall.io/small/front/e/5/e5142b7a-e580-4737-a4aa-2590f6610ceb.jpg?1783921788",
    "https://cards.scryfall.io/small/front/5/6/56001a36-126b-4c08-af98-a6cc4d84210e.jpg?1783930101",
    "https://cards.scryfall.io/small/front/9/3/93f827e8-1cc4-4a15-a4be-2e74323963b9.jpg?1783937155",
    "https://cards.scryfall.io/small/front/e/4/e4ed0052-d6dd-4f69-8313-10863baefac9.jpg?1783906021",
];

/// How long the page waits for the cards before the header and screen come in without them.
const CAP: Duration = Duration::from_millis(1200);

/// How long one tile takes to fly in, which `--flight` hands to the swoop rule in `magic.css`.
const FLIGHT_MS: u64 = 580;

/// How long the first tile's start waits against the last one's.
const STAGGER_MS: u64 = 320;

/// How long the swoop takes to land the last tile, after which the header comes in: the last
/// tile's flight after its stagger, 900ms, so the cards have formed when the header starts.
const SWOOP: Duration = Duration::from_millis(FLIGHT_MS + STAGGER_MS);

/// The fade that stands in for the swoop on a visit that skips it.
const FADE: Duration = Duration::from_millis(900);

/// The session flag that marks the sequence as played.
const SEEN_KEY: &str = "zwipe.opening";

/// The narrowest window that gets the larger ball.
const WIDE_FROM: f32 = 600.0;

/// The ball a window sees, in CSS pixels: the eye sits `eye` in front of the screen plane and
/// `depth` in front of the ball's center, the ball has radius `radius`, and a tile is `tile` wide.
/// The proportions are the approved mock's; the wide tile is a little smaller so the wall runs
/// past a hundred tiles.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Ball {
    radius: f32,
    eye: f32,
    depth: f32,
    tile: f32,
}

const BALL_WIDE: Ball = Ball {
    radius: 1400.0,
    eye: 600.0,
    depth: 900.0,
    tile: 360.0,
};
const BALL_NARROW: Ball = Ball {
    radius: 820.0,
    eye: 450.0,
    depth: 540.0,
    tile: 230.0,
};

/// The gap between tiles, along a row and between rows, as a share of the tile's width.
const GAP: f32 = 0.06;

/// A tile's height over its width: the shape of a card's art.
const ART_SHAPE: f32 = 0.73;

/// How many strips bend a tile to the ball: each is a flat piece tangent to the ball at its own
/// spot, so a wide tile near the viewer follows the curve instead of cutting a chord.
const STRIPS: u8 = 1;

/// How far a strip reaches under its neighbor, in pixels, so the seam between flat pieces at an
/// angle shows no gap.
const SEAM: u8 = 3;

/// Rows stop this far from the poles (degrees), where a row's circumference shrinks to nothing.
const POLE_LIMIT_DEG: f32 = 85.0;

/// Tiles this near the eye or behind it are never in view.
const NEAR_LIMIT: f32 = 140.0;

/// How far around the ball from straight ahead tiles are built (degrees).
const REACH_DEG: f32 = 135.0;

/// What the drift can bring into view past the window's edge, in pixels at the screen plane.
const DRIFT_MARGIN: f32 = 80.0;

/// A tile whose middle is off the window still shows its near half; its tilt makes it this much
/// wider on the screen than flat on.
const TILT_ALLOWANCE: f32 = 0.65;

/// The most rows and columns either side of the middle the layout walks.
const MAX_ROW: i16 = 8;
const MAX_COL: i16 = 12;

/// Steps through the arts that no neighbor shares: coprime with the list's length, so the first
/// `ART.len()` tiles show different cards.
const ART_STRIDE: usize = 37;

impl Ball {
    fn of_width(width: f32) -> Self {
        if width < WIDE_FROM {
            BALL_NARROW
        } else {
            BALL_WIDE
        }
    }

    /// A tile's width in pixels, the same on every row.
    fn tile_width(self) -> f32 {
        self.tile
    }

    /// A tile's height in pixels.
    fn tile_height(self) -> f32 {
        self.tile * ART_SHAPE
    }

    /// The distance between neighbors along a row, in pixels: a tile and the gap.
    fn cell_width(self) -> f32 {
        self.tile * (1.0 + GAP)
    }

    /// The angle between rows, in radians: a tile's height and the gap.
    fn row_step(self) -> f32 {
        (self.tile_height() + self.tile * GAP) / self.radius
    }
}

/// Where the sequence stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Phase {
    /// The logo alone on a blank page, waiting for the cards.
    Logo,
    /// Every image has loaded and the cards are swooping in; the header and screen follow.
    CardsIn,
    /// The header and screen are in, and so are the cards.
    Settled,
    /// The cap passed first: the header and screen are in and the cards are not.
    Capped,
}

/// What happens to the sequence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Input {
    /// Every card image has loaded.
    ImagesLoaded,
    /// The swoop has landed.
    Landed,
    /// The cap timer ran out.
    Cap,
    /// The visitor asks for reduced motion.
    ReducedMotion,
}

/// How the cards come in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Motion {
    /// Flying in and turning slowly.
    Swoop,
    /// Fading in, still.
    Fade,
}

/// The opening sequence as a pure machine: [`Self::on`] takes an [`Input`] and
/// the questions say what shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct OpeningState {
    phase: Phase,
    reduced: bool,
    quick: bool,
}

impl OpeningState {
    /// The start of a visit. One that has seen the sequence skips it: the
    /// header and screen are in at once and the cards fade in when ready.
    #[must_use]
    pub(crate) fn start(seen: bool) -> Self {
        Self {
            phase: if seen { Phase::Capped } else { Phase::Logo },
            reduced: false,
            quick: seen,
        }
    }

    /// The state after `input`.
    #[must_use]
    pub(crate) fn on(self, input: Input) -> Self {
        let phase = match (self.phase, input) {
            (Phase::Logo, Input::ImagesLoaded) => Phase::CardsIn,
            (Phase::Logo, Input::Cap) => Phase::Capped,
            // The cap only judges cards that are not ready: ones already flying finish forming
            // before the header comes in.
            (Phase::CardsIn, Input::Landed) | (Phase::Capped, Input::ImagesLoaded) => {
                Phase::Settled
            }
            (
                Phase::Logo | Phase::CardsIn | Phase::Settled | Phase::Capped,
                Input::ImagesLoaded | Input::Landed | Input::Cap | Input::ReducedMotion,
            ) => self.phase,
        };
        Self {
            phase,
            reduced: self.reduced || input == Input::ReducedMotion,
            quick: self.quick,
        }
    }

    /// Where the sequence stands.
    #[must_use]
    pub(crate) fn phase(self) -> Phase {
        self.phase
    }

    /// Whether the header, the footer and the screen are in.
    #[must_use]
    pub(crate) fn header_shown(self) -> bool {
        matches!(self.phase, Phase::Settled | Phase::Capped)
    }

    /// Whether the logo is still on the page.
    #[must_use]
    pub(crate) fn logo_shown(self) -> bool {
        matches!(self.phase, Phase::Logo | Phase::CardsIn)
    }

    /// Whether the cards are in or on their way.
    #[must_use]
    pub(crate) fn cards_shown(self) -> bool {
        matches!(self.phase, Phase::CardsIn | Phase::Settled)
    }

    /// Whether this visit already saw the sequence, so the header needs no fade of its own.
    #[must_use]
    pub(crate) fn seen(self) -> bool {
        self.quick
    }

    /// Whether the visitor asked for reduced motion.
    #[must_use]
    pub(crate) fn reduced(self) -> bool {
        self.reduced
    }

    /// How the cards come in: a visit that already saw the sequence, or one that asks for reduced
    /// motion, gets a fade.
    #[must_use]
    pub(crate) fn motion(self) -> Motion {
        if self.reduced || self.quick {
            Motion::Fade
        } else {
            Motion::Swoop
        }
    }

    /// How long the cards take to come in before the header follows.
    #[must_use]
    pub(crate) fn landing(self) -> Duration {
        match self.motion() {
            Motion::Swoop => SWOOP,
            Motion::Fade => FADE,
        }
    }
}

/// One tile of the sphere.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Spot {
    /// Which row it is on, counting up from the equator (negative below it).
    row: i16,
    /// Turn about the vertical axis, in degrees.
    yaw: f32,
    /// Tilt up or down, in degrees.
    pitch: f32,
    /// The angle the tile spans along its row, in degrees, which its strips share out.
    span: f32,
    /// Which art it shows.
    art: usize,
    /// How long its swoop waits, in milliseconds, so they land from the middle outward.
    delay: u64,
    /// Where its swoop starts, across and up, in tile sizes.
    from: (f32, f32),
}

impl Spot {
    /// The turn of strip `i` of the tile's `STRIPS`, in degrees.
    fn strip_yaw(&self, i: u8) -> f32 {
        let middle = f32::from(STRIPS.saturating_sub(1)) / 2.0;
        self.yaw + (f32::from(i) - middle) * self.span / f32::from(STRIPS)
    }
}

/// The tiles of the ball a window of `width` by `height` sees from inside: rows by latitude, as
/// many tiles on each as its circumference holds, odd rows half a tile over, and only the ones
/// that show in the window, with a margin for the drift.
fn layout(width: f32, height: f32) -> Vec<Spot> {
    let ball = Ball::of_width(width);
    let step_b = ball.row_step();
    let pole = POLE_LIMIT_DEG.to_radians();
    let reach = REACH_DEG.to_radians();
    let mut out = Vec::new();
    for row in -MAX_ROW..=MAX_ROW {
        let b0 = f32::from(row) * step_b;
        if b0.abs() > pole {
            continue;
        }
        let step_a = ball.cell_width() / (ball.radius * b0.cos());
        let shift = if row.rem_euclid(2) == 1 { 0.5 } else { 0.0 };
        for col in -MAX_COL..=MAX_COL {
            let a0 = (f32::from(col) + shift) * step_a;
            if a0.abs() > reach {
                continue;
            }
            let x = ball.radius * b0.cos() * a0.sin();
            let y = ball.radius * b0.sin();
            let depth = ball.depth + ball.radius * b0.cos() * a0.cos();
            if depth <= NEAR_LIMIT {
                continue;
            }
            // Its middle on the screen, less the near half of its width, against the window.
            let scale = ball.eye / depth;
            let off_x = (x.abs() - TILT_ALLOWANCE * ball.tile_width()) * scale;
            let off_y = (y.abs() - TILT_ALLOWANCE * ball.tile_height()) * scale;
            if off_x >= width / 2.0 + DRIFT_MARGIN || off_y >= height / 2.0 + DRIFT_MARGIN {
                continue;
            }
            out.push(Spot {
                row,
                yaw: a0.to_degrees(),
                pitch: b0.to_degrees(),
                span: (ball.tile_width() / (ball.radius * b0.cos())).to_degrees(),
                art: 0,
                delay: 0,
                from: (0.0, 0.0),
            });
        }
    }
    // Land from the middle outward: rank by distance from the view's center.
    let mut order: Vec<usize> = (0..out.len()).collect();
    order.sort_by(|&p, &q| {
        let far = |i: usize| out.get(i).map_or(0.0, |s| s.yaw.hypot(s.pitch));
        far(p).total_cmp(&far(q))
    });
    let last = u64::try_from(out.len().saturating_sub(1))
        .unwrap_or(1)
        .max(1);
    for (rank, &i) in order.iter().enumerate() {
        if let Some(spot) = out.get_mut(i) {
            let rank = u64::try_from(rank).unwrap_or(0);
            spot.delay = rank
                .saturating_mul(STAGGER_MS)
                .checked_div(last)
                .unwrap_or(0);
        }
    }
    for (i, spot) in out.iter_mut().enumerate() {
        let wrap = |spread: usize, scale: f32| {
            let slot = i.wrapping_mul(spread).checked_rem(11).unwrap_or(0);
            (f32::from(u16::try_from(slot).unwrap_or(0)) - 5.0) * scale
        };
        spot.art = i
            .wrapping_mul(ART_STRIDE)
            .checked_rem(ART.len())
            .unwrap_or(0);
        spot.from = (wrap(5, 0.16), wrap(3, 0.12));
    }
    out
}

/// What the page tells the sequence at the start: whether this tab saw it, whether motion is
/// reduced, and the window.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Probe {
    seen: bool,
    reduced: bool,
    width: f32,
    height: f32,
}

impl Probe {
    /// What the probe answers when the page cannot be asked: a visit that has seen the sequence,
    /// with reduced motion, so the page shows at once and quietly.
    const FALLBACK: Self = Self {
        seen: true,
        reduced: true,
        width: 0.0,
        height: 0.0,
    };

    /// From the page's `[seen, reduced, width, height]`, flags as 0 or 1.
    fn of(sent: [f32; 4]) -> Self {
        let [seen, reduced, width, height] = sent;
        Self {
            seen: seen > 0.5,
            reduced: reduced > 0.5,
            width,
            height,
        }
    }
}

/// Whether the cards can form: every one of the `total` has loaded (`ready`) or failed (`dead`),
/// and at least one is up to show.
fn cards_settled(total: usize, ready: usize, dead: usize) -> bool {
    total > 0 && ready > 0 && ready.saturating_add(dead) >= total
}

/// The `data-header` value: the header, footer and screen are held until the probe has answered
/// and the sequence says they are in.
fn header_mark(state: OpeningState, known: bool) -> &'static str {
    if known && state.header_shown() {
        "show"
    } else {
        "hold"
    }
}

/// The `data-logo` value: "show" while the logo is on the page, after the probe has answered, and
/// "gone" before that and once it dissipates.
fn logo_mark(state: OpeningState, known: bool) -> &'static str {
    if known && state.logo_shown() {
        "show"
    } else {
        "gone"
    }
}

/// Asks which of the tiles' images finished before the page could listen (a prerendered page
/// hydrates after the cache has them, and sends no load event): `[tile, loaded]` for each.
const COMPLETE_JS: &str = "const out = []; document.querySelectorAll('.opening .sphere-pic').forEach((img) => { if (img.complete) out.push([Number(img.dataset.n), img.naturalWidth > 0]); }); dioxus.send(out);";

/// Sends `[0, 0, 0]` when reduced motion is asked for after load and `[1, width, height]` when the
/// window's width changes, and keeps the sphere still while the tab is hidden.
const WATCH_JS: &str = "const mq = matchMedia('(prefers-reduced-motion: reduce)'); mq.addEventListener('change', (e) => { if (e.matches) dioxus.send([0, 0, 0]); }); let last = innerWidth, timer = 0; addEventListener('resize', () => { clearTimeout(timer); timer = setTimeout(() => { if (innerWidth !== last) { last = innerWidth; dioxus.send([1, innerWidth, innerHeight]); } }, 200); }); const pause = () => { const o = document.querySelector('.opening'); if (o) { if (document.hidden) o.setAttribute('data-paused', ''); else o.removeAttribute('data-paused'); } }; document.addEventListener('visibilitychange', pause); pause();";

/// The layer: runs the sequence, draws the logo and the sphere, and wraps `children`, the page, in
/// an element that says what shows through `data-header` ("hold" or "show") for the host's rules.
/// Mount it above the screens that keep the sphere from one to the next. `still` is the url of
/// the sphere's still picture, which stands in for the tiles under reduced motion and when none
/// of their images loads.
#[component]
pub fn Opening(#[props(default)] still: String, children: Element) -> Element {
    let mut state = use_signal(|| OpeningState::start(/* seen */ false));
    let mut view = use_signal(|| None::<(f32, f32)>);
    let mut ready = use_signal(HashSet::<usize>::new);
    let mut dead = use_signal(HashSet::<usize>::new);
    use_future(move || async move {
        let mut probe = document::eval(&format!(
            "let seen = false;\
             try {{ seen = sessionStorage.getItem('{SEEN_KEY}') === '1'; sessionStorage.setItem('{SEEN_KEY}', '1'); }} catch (_) {{}}\
             dioxus.send([seen ? 1 : 0, matchMedia('(prefers-reduced-motion: reduce)').matches ? 1 : 0, innerWidth, innerHeight]);"
        ));
        let probe = probe
            .recv::<[f32; 4]>()
            .await
            .map_or(Probe::FALLBACK, Probe::of);
        let mut next = OpeningState::start(probe.seen);
        if probe.reduced {
            next = next.on(Input::ReducedMotion);
        }
        state.set(next);
        view.set(Some((probe.width, probe.height)));
        if !probe.seen {
            swipe_stack::sleep(CAP).await;
            let now = state();
            state.set(now.on(Input::Cap));
        }
    });
    use_future(move || async move {
        let mut watch = document::eval(WATCH_JS);
        while let Ok([kind, width, height]) = watch.recv::<[f32; 3]>().await {
            if kind < 0.5 {
                let now = state();
                state.set(now.on(Input::ReducedMotion));
            } else {
                // A new window size builds a new ball, whose tiles load afresh.
                ready.write().clear();
                dead.write().clear();
                view.set(Some((width, height)));
            }
        }
    });
    let reduced = use_memo(move || state().reduced());
    // The tiles, laid out once per window; none under reduced motion, which shows the still.
    let tiles = use_memo(move || match view() {
        Some((width, height)) if !reduced() => layout(width, height),
        _ => Vec::new(),
    });
    let tiles_dead =
        use_memo(move || !tiles.read().is_empty() && dead.read().len() >= tiles.read().len());
    // Tiles that finished before the page could listen send no load event, so ask each one once
    // they are on the page.
    use_effect(move || {
        if tiles.read().is_empty() {
            return;
        }
        spawn(async move {
            let mut done = document::eval(COMPLETE_JS);
            let Ok(finished) = done.recv::<Vec<(usize, bool)>>().await else {
                return;
            };
            for (n, loaded) in finished {
                if loaded {
                    ready.write().insert(n);
                } else {
                    dead.write().insert(n);
                }
            }
        });
    });
    // Every tile has settled and at least one image is up: the rest of the sphere forms without
    // the ones that failed.
    use_effect(move || {
        let total = tiles.read().len();
        if cards_settled(total, ready.read().len(), dead.read().len()) {
            let now = *state.peek();
            state.set(now.on(Input::ImagesLoaded));
        }
    });
    use_effect(move || {
        if state().phase() == Phase::CardsIn {
            let wait = state.peek().landing();
            spawn(async move {
                swipe_stack::sleep(wait).await;
                let now = state();
                state.set(now.on(Input::Landed));
            });
        }
    });
    let now = state();
    let known = view().is_some();
    let gone = dead.read().clone();
    let sphere_style = view().map_or_else(String::new, |(width, _)| {
        let ball = Ball::of_width(width);
        format!(
            "--eye:{:.0}px;--center:{:.0}px;--radius:{:.0}px;--tw:{:.0}px;--th:{:.0}px;--strips:{STRIPS};--overlap:{}px;--flight:{FLIGHT_MS}ms;",
            ball.eye,
            ball.eye - ball.depth,
            ball.radius,
            ball.tile_width(),
            ball.tile_height(),
            if STRIPS > 1 { SEAM } else { 0 }
        )
    });
    let show_still = known && !still.is_empty() && (reduced() || tiles_dead());
    rsx! {
        div {
            class: "opening",
            "data-header": header_mark(now, known),
            "data-cards": if now.cards_shown() { "in" } else { "out" },
            "data-motion": if now.motion() == Motion::Fade { "fade" } else { "swoop" },
            "data-logo": logo_mark(now, known),
            "data-pace": if now.seen() { "quick" } else { "full" },
            div { class: "opening-logo", "aria-hidden": "true",
                // The ghost holds the art's full size while it decodes, so the logo never drifts.
                div { class: "logo opening-logo-ghost", {logo::ZWIPE} }
                div { class: "logo", Decode { text: logo::ZWIPE } }
            }
            div { class: "opening-sphere", style: "{sphere_style}", "aria-hidden": "true",
                if show_still {
                    img {
                        class: "opening-still",
                        src: "{still}",
                        alt: "",
                        draggable: false,
                        onload: move |_| {
                            let now = *state.peek();
                            state.set(now.on(Input::ImagesLoaded));
                        },
                    }
                }
                div { class: "sphere-spin",
                    div { class: "sphere-tilt",
                        div { class: "sphere-ball",
                            for (n , spot) in tiles.read().iter().enumerate().filter(|(n, _)| !gone.contains(n)) {
                                div {
                                    key: "{n}",
                                    class: "sphere-card",
                                    style: "--pitch:{spot.pitch:.2}deg;--delay:{spot.delay}ms;--fx:{spot.from.0:.2};--fy:{spot.from.1:.2};--art:url({art_url(spot.art)});",
                                    // The loader: the strips draw the picture, this tells when it is
                                    // there.
                                    img {
                                        class: "sphere-pic",
                                        src: art_url(spot.art),
                                        alt: "",
                                        "data-n": "{n}",
                                        decoding: "async",
                                        "fetchpriority": "low",
                                        onload: move |_| {
                                            ready.write().insert(n);
                                        },
                                        onerror: move |_| {
                                            dead.write().insert(n);
                                        },
                                    }
                                    for i in 0..STRIPS {
                                        div {
                                            key: "{i}",
                                            class: "sphere-strip",
                                            "data-edge": edge(i),
                                            style: "--yaw:{spot.strip_yaw(i):.2}deg;--i:{i};",
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            {children}
        }
    }
}

/// Which part of its tile strip `i` is: "only" when the tile is one piece, else its "first", its
/// "last" or one in the "mid"dle, so the house corner rounds the tile's outer corners alone.
fn edge(i: u8) -> &'static str {
    if STRIPS == 1 {
        "only"
    } else if i == 0 {
        "first"
    } else if i == STRIPS.saturating_sub(1) {
        "last"
    } else {
        "mid"
    }
}

/// The picture of art number `art`.
fn art_url(art: usize) -> &'static str {
    ART.get(art).copied().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(start: OpeningState, inputs: &[Input]) -> OpeningState {
        inputs.iter().fold(start, |state, input| state.on(*input))
    }

    /// A window is a desktop, a laptop, a large screen or a phone.
    const WINDOWS: [(f32, f32); 4] = [
        (1440.0, 900.0),
        (900.0, 700.0),
        (1920.0, 1080.0),
        (390.0, 844.0),
    ];

    #[test]
    fn a_first_visit_starts_on_the_logo_alone() {
        let state = OpeningState::start(/* seen */ false);
        assert_eq!(state.phase(), Phase::Logo);
        assert!(state.logo_shown());
        assert!(!state.header_shown() && !state.cards_shown());
        assert_eq!(state.motion(), Motion::Swoop);
    }

    #[test]
    fn loaded_images_swoop_the_cards_in_and_the_header_follows_the_landing() {
        let state = OpeningState::start(/* seen */ false).on(Input::ImagesLoaded);
        assert_eq!(state.phase(), Phase::CardsIn);
        assert!(state.cards_shown() && state.logo_shown() && !state.header_shown());
        let state = state.on(Input::Landed);
        assert_eq!(state.phase(), Phase::Settled);
        assert!(state.header_shown() && state.cards_shown() && !state.logo_shown());
    }

    #[test]
    fn the_cap_brings_the_header_in_without_the_cards() {
        let state = OpeningState::start(/* seen */ false).on(Input::Cap);
        assert_eq!(state.phase(), Phase::Capped);
        assert!(state.header_shown() && !state.cards_shown() && !state.logo_shown());
    }

    #[test]
    fn cards_that_arrive_after_the_cap_swoop_in_behind_the_screen() {
        let state = run(
            OpeningState::start(/* seen */ false),
            &[Input::Cap, Input::ImagesLoaded],
        );
        assert_eq!(state.phase(), Phase::Settled);
        assert!(state.header_shown() && state.cards_shown());
        assert_eq!(state.motion(), Motion::Swoop);
    }

    #[test]
    fn the_cap_during_the_swoop_waits_for_the_cards_to_land() {
        let state = run(
            OpeningState::start(/* seen */ false),
            &[Input::ImagesLoaded, Input::Cap],
        );
        assert_eq!(state.phase(), Phase::CardsIn);
        assert!(!state.header_shown());
        assert_eq!(state.on(Input::Landed).phase(), Phase::Settled);
    }

    #[test]
    fn a_failed_image_never_loads_so_only_the_cap_moves_the_page() {
        let state = run(
            OpeningState::start(/* seen */ false),
            &[Input::Landed, Input::Cap],
        );
        assert_eq!(state.phase(), Phase::Capped);
        assert!(!state.cards_shown());
    }

    #[test]
    fn inputs_out_of_turn_change_nothing() {
        let logo = OpeningState::start(/* seen */ false);
        assert_eq!(logo.on(Input::Landed), logo);
        let settled = run(logo, &[Input::ImagesLoaded, Input::Landed]);
        for input in [Input::ImagesLoaded, Input::Landed, Input::Cap] {
            assert_eq!(settled.on(input), settled);
        }
        let capped = logo.on(Input::Cap);
        assert_eq!(capped.on(Input::Cap), capped);
        assert_eq!(capped.on(Input::Landed), capped);
        let cards = logo.on(Input::ImagesLoaded);
        assert_eq!(cards.on(Input::ImagesLoaded), cards);
    }

    #[test]
    fn reduced_motion_fades_in_every_phase_and_keeps_the_order() {
        let start = OpeningState::start(/* seen */ false).on(Input::ReducedMotion);
        assert!(start.reduced());
        assert_eq!(start.phase(), Phase::Logo);
        assert_eq!(start.motion(), Motion::Fade);
        let cards = start.on(Input::ImagesLoaded);
        assert_eq!(
            (cards.phase(), cards.motion(), cards.landing()),
            (Phase::CardsIn, Motion::Fade, FADE)
        );
        assert_eq!(cards.on(Input::Landed).phase(), Phase::Settled);
        let late = start.on(Input::Cap).on(Input::ImagesLoaded);
        assert_eq!(
            (late.phase(), late.motion()),
            (Phase::Settled, Motion::Fade)
        );
        // Arriving mid-sequence, or after the sequence is over, only changes the motion.
        let mid = OpeningState::start(/* seen */ false)
            .on(Input::ImagesLoaded)
            .on(Input::ReducedMotion);
        assert_eq!((mid.phase(), mid.motion()), (Phase::CardsIn, Motion::Fade));
        let settled = run(
            OpeningState::start(/* seen */ false),
            &[Input::ImagesLoaded, Input::Landed],
        )
        .on(Input::ReducedMotion);
        assert_eq!(
            (settled.phase(), settled.motion()),
            (Phase::Settled, Motion::Fade)
        );
        let capped = OpeningState::start(/* seen */ false)
            .on(Input::Cap)
            .on(Input::ReducedMotion);
        assert_eq!(
            (capped.phase(), capped.motion()),
            (Phase::Capped, Motion::Fade)
        );
    }

    #[test]
    fn a_seen_visit_skips_the_logo_and_fades_the_cards_in_when_ready() {
        let state = OpeningState::start(/* seen */ true);
        assert!(state.seen());
        assert!(!OpeningState::start(/* seen */ false).seen());
        assert_eq!(state.phase(), Phase::Capped);
        assert!(state.header_shown() && !state.logo_shown() && !state.cards_shown());
        assert_eq!(state.motion(), Motion::Fade);
        let state = state.on(Input::ImagesLoaded);
        assert_eq!(state.phase(), Phase::Settled);
        assert!(state.cards_shown());
        assert_eq!(state.landing(), FADE);
    }

    #[test]
    fn the_swoop_is_every_flight_after_its_stagger_inside_the_cap() {
        assert_eq!(OpeningState::start(/* seen */ false).landing(), SWOOP);
        for (width, height) in WINDOWS {
            let last = layout(width, height)
                .iter()
                .map(|s| s.delay)
                .max()
                .unwrap_or(0);
            assert!(last <= STAGGER_MS);
            assert!(Duration::from_millis(last + FLIGHT_MS) <= SWOOP);
        }
        assert!(SWOOP < CAP);
        assert!(include_str!("../assets/magic.css").contains("sphere-swoop var(--flight"));
    }

    #[test]
    fn the_cards_form_once_every_image_settled_and_one_is_up() {
        assert!(cards_settled(12, 12, 0));
        assert!(cards_settled(12, 10, 2));
        assert!(!cards_settled(12, 10, 1));
        assert!(!cards_settled(0, 0, 0));
        assert!(!cards_settled(12, 0, 12));
    }

    #[test]
    fn nothing_shows_before_the_probe_answers() {
        let state = OpeningState::start(/* seen */ false);
        assert_eq!(header_mark(state, false), "hold");
        assert_eq!(logo_mark(state, false), "gone");
        assert_eq!(logo_mark(state, true), "show");
        let capped = state.on(Input::Cap);
        assert_eq!(header_mark(capped, false), "hold");
        assert_eq!(header_mark(capped, true), "show");
        assert_eq!(logo_mark(capped, true), "gone");
    }

    #[test]
    fn a_page_that_cannot_be_probed_is_seen_and_quiet() {
        let probe = Probe::FALLBACK;
        let state = OpeningState::start(probe.seen);
        assert!(state.header_shown() && probe.reduced);
        assert_eq!(state.motion(), Motion::Fade);
        assert!((Probe::of([1.0, 0.0, 1440.0, 900.0]).width - 1440.0).abs() < f32::EPSILON);
        assert!(!Probe::of([0.0, 0.0, 1.0, 1.0]).seen);
    }

    #[test]
    fn the_sphere_is_a_dense_wall_with_a_different_card_on_every_tile() {
        let wide = layout(1440.0, 900.0);
        assert!(wide.len() > 100, "{}", wide.len());
        let phone = layout(390.0, 844.0);
        assert!(phone.len() > 50, "{}", phone.len());
        for tiles in [&wide, &phone] {
            let arts: HashSet<usize> = tiles.iter().map(|s| s.art).collect();
            assert_eq!(arts.len(), tiles.len(), "an art repeats");
        }
        for (width, height) in WINDOWS {
            assert!(
                layout(width, height)
                    .iter()
                    .all(|s| s.art < ART.len() && s.row.abs() < MAX_ROW)
            );
        }
        let rows = |tiles: &[Spot], row: i16| tiles.iter().filter(|s| s.row == row).count();
        assert!(rows(&wide, 0) > rows(&wide, 3));
        assert!(rows(&wide, 3) >= rows(&wide, 5));
    }

    #[test]
    fn no_tile_can_touch_a_neighbor_along_its_row_or_in_the_next_row() {
        for (width, height) in WINDOWS {
            let ball = Ball::of_width(width);
            let all = layout(width, height);
            let mut rows: Vec<i16> = all.iter().map(|s| s.row).collect();
            rows.sort_unstable();
            rows.dedup();
            for row in &rows {
                let mut tiles: Vec<&Spot> = all.iter().filter(|s| s.row == *row).collect();
                tiles.sort_by(|a, b| a.yaw.total_cmp(&b.yaw));
                for pair in tiles.windows(2) {
                    if let [a, b] = pair {
                        let apart =
                            (b.yaw - a.yaw).to_radians() * ball.radius * a.pitch.to_radians().cos();
                        assert!(
                            apart > ball.tile_width(),
                            "row {row}: {apart}px apart, tile {}px wide",
                            ball.tile_width()
                        );
                    }
                }
            }
            for row in &rows {
                let (Some(low), Some(high)) = (
                    all.iter().find(|s| s.row == *row),
                    all.iter().find(|s| s.row == row.saturating_add(1)),
                ) else {
                    continue;
                };
                let apart = (high.pitch - low.pitch).to_radians() * ball.radius;
                assert!(
                    apart > ball.tile_height(),
                    "rows {row}: {apart}px apart, tile {}px tall",
                    ball.tile_height()
                );
            }
        }
    }

    #[test]
    fn the_strips_of_a_tile_share_its_span_evenly() {
        let tile = layout(1440.0, 900.0).into_iter().next().unwrap();
        let yaws: Vec<f32> = (0..STRIPS).map(|i| tile.strip_yaw(i)).collect();
        let mean = yaws.iter().sum::<f32>() / f32::from(STRIPS);
        assert!((mean - tile.yaw).abs() < 1e-3);
        let step = tile.span / f32::from(STRIPS);
        assert!(yaws.windows(2).all(|w| ((w[1] - w[0]) - step).abs() < 1e-3));
    }

    #[test]
    fn the_swoop_lands_from_the_middle_outward() {
        let all = layout(1440.0, 900.0);
        assert!(all.iter().any(|s| s.delay == STAGGER_MS));
        let by_distance = |s: &&Spot| s.yaw.hypot(s.pitch);
        let mut tiles: Vec<&Spot> = all.iter().collect();
        tiles.sort_by(|a, b| by_distance(a).total_cmp(&by_distance(b)));
        assert_eq!(tiles.first().map(|s| s.delay), Some(0));
        assert!(tiles.windows(2).all(|w| w[0].delay <= w[1].delay));
    }

    #[test]
    fn the_tiles_are_the_art_s_shape_with_a_thin_even_gap() {
        for ball in [BALL_WIDE, BALL_NARROW] {
            let across = ball.cell_width() - ball.tile_width();
            let down = ball.row_step() * ball.radius - ball.tile_height();
            assert!((across - down).abs() < 0.01, "{across} against {down}");
            assert!(across < ball.tile_width() * 0.1);
        }
    }
}
