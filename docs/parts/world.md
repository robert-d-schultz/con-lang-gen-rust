# The world

`engine/src/world/`, `data/world.toml`. The world tells the engine why languages part, who meets whom and how fast inflection wears down. Nearly all its numbers are guesses, and the data file says so.

Things are played in this order, each over the finished result of those before it: the tree, the land, the lands of the family's peoples, realms, the settlement of the rest, boundaries, the states of today, contacts, the archaeological culture.

## The land

`land.rs`. A grid of 44 by 32 hexagons with their corners moved about a little, so that a line along the cells looks drawn by hand. Land rises from noise, mountain ranges are folded into it, water runs down and makes rivers, and forest grows. It runs on beyond the edge of the maps.

The cells fall into 21 to 26 **regions** around a seat. Regions grow over easy ground first, so their borders come to lie in the mountains. They drive the simulation and are named in the prose, but no map draws them.

## Peoples

Each language has a people with a home and a way of life. Its lands are gained and lost over time (`expansion.rs`).

How a people lives (`society.rs`) is told by five traits, chosen after those of Murdock's *Ethnographic Atlas*:

| Trait | Values | Depends on |
| --- | --- | --- |
| Subsistence | foraging, herding, shifting fields, mixed or intensive farming | the land, the forebears; foraging gets rarer from era to era, and nobody goes back to it |
| Settlement | camps, seasonal villages, homesteads, villages, towns | subsistence; towns on the polity |
| Polity | bands, self-governing villages, clans, a confederacy, chiefdoms, city-states, a kingdom | the era, subsistence, the forebears |
| Descent | patrilineal, matrilineal, bilateral | subsistence, the forebears; clans are never bilateral |
| Pursuit | fishing, seafaring, caravans, metalwork, salt, weaving, horses, wood, bees, or none | the land and subsistence |

Before the industrial age nearly everybody farmed or herded, so no people lives by trade. A pursuit is what a few do besides. Seafarers and caravans extend a people's reach, may be the reason for a split, and lend their words. A polity's `scale`, 0 to 3, is how many people it brings together, and decides who presses on whom.

When a language splits, most daughters arise in lands its speakers held already. If all do, the reason is distance: the language was spoken too widely to stay one. Otherwise the reason may be crowding, drought, war, pasture, trade or the end of a realm.

**All land is settled at every date** (`settlement.rs`). The other holders are known families (one to three) and peoples whose language is unknown. A newcomer meets someone. Those who move about give way and may push the next people out in turn; settled peoples fight, and are conquered, flee, are destroyed or merge. A people of the family is never driven from its home while its language lives.

**Boundaries** (`boundaries.rs`). Who holds a region is who holds its seat. Every other cell but those nearest the seat goes to the neighbour with the best claim, so boundaries creep between the dated events. A language depends on them only for the things of the land that its speakers know.

## Contact

A people may meet a neighbour as its branch begins and at the start of every later epoch, up to three on one branch. The lands held at the date decide who is in reach.

- **Words** are [borrowed](words.md).
- **Laws.** One that a neighbour had in the last thousand years is likelier to be drawn. Its `trigger` names the neighbour.
- **Settings of the syntax** that a neighbour has are likelier to arise as rivals.

In a survey of 200 families (December 2026) 7% of laws and 15% of new rival settings had a neighbour behind them.

**Other families** (`x1` to `x3`) lend and never borrow. Each stands for a whole family whose words are cited in one conventional form, and it does not change.

**New lands.** `[[lands]]` says which things are known only near the sea, mountains, marshes or forests. A people that comes there gets a word for them, and one that leaves forgets it in time. What counts is the country it held at any time, cell by cell, as the maps show it (any shore of the open sea, three cells of mountains), and the kind of the regions beside it.

## Realms

`realms.rs`. A confederacy, chiefdoms, city-states or a kingdom may found a realm, once in its language's branch. It takes neighbouring lands while it is young and loses them when it is old; with six lands, its rulers' own among them, it is called an empire. That is counted at the end, from who held which land. It ends with its language's split, by conquest, revolt or strife, or with the last texts of its language. The first people founds none, since it is known only from reconstruction.

Realms don't move the splits. But one that is near the split of its language mostly lasts until then, and is likelier to take the lands where the daughters are spoken later, as Rome did. What it leaves behind:

- *Words,* the more the longer the rule, most of all those of government, war and religion. Influence comes before armies, by up to `lead_years`: such a contact is dated to the first influence and has the date of the conquest beside it, which the book gives first.
- *Simpler inflection,* in the language of the empire as well as in those under it.
- *Writing.* Rulers nearly always write, and their subjects mostly take their script.
- *Language death.* The land of a language that ends under foreign rule goes over to its rulers' language.

## Modern states

`states.rs`. In the last 500 years all land comes under a state, and no people takes land from another any more, but that of a language that dies goes over to its neighbours without a war. The states follow the model of the Caucasus: states of one people, states with minorities, and powers whose centre is beyond the map. A people may have a state of its own, likelier the larger its polity; the rest divide the land over easy ground first. About half the states are young, and their land belonged to an older one before. A state's language, if known, lends as a realm's does and is nearly always written.

## The archaeological culture

`culture.rs`. The evidence for the homeland: some two dozen sites, most of them in it, with finds that suit the subsistence of the first people. The book cites the reconstructed words for them. It is drawn last, so nothing else depends on it.
