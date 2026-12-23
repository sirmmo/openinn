# OpenInn rulesets

A ruleset is a folder of `*.inn` and `*.gbx` files, read in name order. Every file is a list of
blocks:

```text
kind name
    key values...
end
```

`#` and `//` start comments (so colours are written without `#`: `colour b5734a`), except that
free text keeps `//`, so it can hold addresses: every line of the `look`, and `name`, `text`,
`model`, `source`, `kind`, `form`, `ref`, a calendar's `season` and a room's `finish` lines.
There only `#` starts a comment.

Blocks of GlassBox kinds (`unitRule`, `mapRule`, `agentRule`, `rule`) are compiled by the
[glassbox](https://crates.io/crates/glassbox) crate; see Lilienstern's SCRIPTING.md for them.
OpenInn's own kinds are below. All OpenInn declarations are read before the GlassBox rules, so a
`unitRule` may name a unit declared in any file. Every error names its file and line.

Inside a block, avoid lines made of a block kind and one more word (`need Thirst`): the splitter
takes them for a block that is missing its `end`. Lines with more words are fine.

## inn

```text
inn dungeon
    name The Gilded Mimic
    grid 12 9                  # cells you can dig
    entrance 6 0 hall          # the first cell, dug as this room kind; guests come in here
    money Gold                 # global resource for prices and costs
    reputation Reputation 3    # global resource; a review moves it by up to ±3
    start Gold 320             # global resources at the start (any number of lines)
    nights 7                   # the season ends after this many night phases
    guests 14                  # at most this many guests at once
    levels 2 down              # levels to dig in a season, joined by stairs: `down` or `up`
    endless 18 14 5 30         # the endless mode's grid, levels and most guests at once
    wall 4                     # an inner wall between two dug cells costs this
    door 8                     # and a door
end
```

The **endless mode** has no last night: the inn opens night after night on the larger grid,
with more levels to dig. Each mode keeps its own save.

## phase

Phases run in the order they are declared, then the day starts again.

```text
phase night
    name Night: the doors are open
    length 180                 # ticks; without length the phase waits for the player (next)
    build                      # digging and building allowed
    open                       # guests arrive and are served
    night                      # counts towards the season's nights
    set Night 1                # global resources set when the phase starts
    arrive 0.06 per Reputation 0.003   # chance per tick of a guest, plus per unit of a global
end
```

When an open phase ends, every guest still inside leaves (and reviews the inn).

## layer

A GlassBox map over the dug cells.

```text
layer Noise
    decay 0.25                 # fraction lost per tick
    diffuse 0.15               # fraction spread to neighbouring cells per tick
    min 0
    max 30
    colour ff9f1c              # for the overlay in the game
end
```

## room

```text
room taproom
    name Taproom
    cost 10                    # money per cell dug
    colour b5734a              # for maps and the interface
    floor floor_wood_large     # a hint for the view: a model (see Model hints)
    dwellings living-room room *       # Dwellings rooms that import as this (see Dwellings)
    text Where the drinking is done.   # for the interface (several lines are joined)
    finish boards floor_wood_large_dark 3 Dark boards   # a floor the player can lay instead
end
```

`finish <id> <model> <cost> <name>` lines are floors a player can lay on a cell of the room
(the `paint` command), at that cost per cell: a choice of looks, with no effect on the rules.

### Outdoor rooms

```text
room terrace
    outdoor                    # out of doors: no walls of its own
end

room portico
    outdoor covered            # out of doors under a roof: an arcade, a porch
end
```

An **outdoor** room belongs to the inn (it is dug, furnished and served like any other) but sits
outside its walls. Its cells are joined to each other and to other outdoor cells as usual, but to
a room indoors only through a **door** (the `wall` command with `door`, or a plan's door): an
indoor room has its outer wall towards it, so guests and layers (noise, heat, smoke) pass only
where there is a door. Taking such a door away (`unwall`) closes the gap again. A ruleset without
`outdoor` rooms plays exactly as before.

In the view an outdoor room has no walls; an indoor room next to it is drawn with its outer wall
on that side, except where a wall or door stands on the edge. A **covered** one has a see-through
canopy overhead, an eave along each open edge (towards cells that are not dug: the street) and a
column at each end of it: the look's `column` model, or a plain post, and between them the
look's `arch` model, if it names one (an arcade; see `look`).

## unit

A GlassBox unit kind: the engine adds one GlassBox unit per piece built.

```text
unit bar
    name Bar counter
    in taproom                 # room kinds it may stand in (none: anywhere)
    cost 50
    seats 3                    # guests it serves at once
    start Mugs 4               # local stock it is built with
    model bar_straight_A       # a hint for the view (see Model hints)
    text Three stools and a tap.       # for the interface
end
```

Players can turn a unit a quarter at a time (the `turn` command); it changes only how it looks.

A guest is served in the cell of the unit serving them (a unit takes one cell, one to a cell),
and no more guests at once than its `seats`. Between services they are free to go.

## Seats held for the visit

A unit with the line `hold` is a place a guest sits down at and keeps (a table, a stool at the
counter): the first time one is served there, the guest takes one of its seats and holds it for
the rest of the visit. Every later need that unit gives is served at that seat (the food comes
to the table); for the others (the toilet, a smoke outside) the guest goes where they are given
and comes back, still holding the seat, and with nothing to do they return to it. A unit that
`hold`s seats takes as many guests as its `seats`, served or not, so a full house turns
newcomers away.

```text
unit table4
    seats 4
    hold                       # a guest keeps a seat here for the whole visit
end

guest couple
    sits table2,private 0.6    # points for a seat at these when choosing (negative: avoided)
end

inn izakaya
    seating 0.05 100           # choosing a seat: −0.05 a step away, +100 per unit of mood a tick
end
```

A guest without a seat who needs something these units give does not take the nearest
one: of all the free seats they can reach that give it, they choose the one that scores best,
adding their `sits` points for its unit, the `seating` mood weight (100 by default) times the mood
a tick its cell would give them (their `like` lines that hold there, less their `dislike` lines:
the noise, the heat, the smoke and the appeal at that seat), and taking away the `seating` walk
weight (0.05 by default) for every step to it; on a tie, the nearest. A seat is theirs from the
moment they choose it, while they walk there. Nobody leaves for want of a seat while one that
gives what they need is free and in reach. Rulesets without `hold` play as before: guests go
to the nearest free unit for each need. (Guests come one at a time: there are no parties yet,
so a couple is one guest, who likes tables for two.)

### Turned away at a full house

A guest who waits out their patience leaves with a review like any other: their mood moves the
reputation by `(m - 0.5) × 2 × review`, and after a long wait that is a bad one. A ruleset can
treat a full house more kindly:

```text
inn izakaya
    turned-away 0.02           # reputation lost per guest turned away at a full house
end
```

With the line, a guest who has never been served and leaves for want of something that every
unit in reach would give them, but has no seat free (stock, menu and price all there), is
**turned away**, and so is one still waiting for that first seat when the doors close: they write no review (they count as neither happy nor angry, and leave the
regulars alone) and the reputation drops by the line's amount instead. The `leave` event says
`turned: true`, and the snapshot's `turned` counts them for the season. A guest who was served
and then waits in vain, or who finds nothing that gives what they want, still leaves with a
review. Without the line nothing changes.

A unit with the line `stairs` joins its cell to the same cell on the next level (below in an
inn whose levels go `down`, above in one that goes `up`). A cell on another level can be dug
next to a dug cell on its own level, or where stairs lead. Guests take the stairs, and so do
noise, heat and the rest: stairs are a link in the GlassBox graph like any other.

## Walls and doors

Dug cells next to each other are open to each other. A **wall** on the edge between them (the
`wall` command, at the inn's `wall` cost) cuts the link: guests walk round it, and layers no
longer spread across it, so a wall between the taproom and the dormitory keeps the noise out.
A **door** (`door` cost) lets guests and layers through, and marks a room's way in.

## need

```text
need Thirst
    name Thirst
    urgent 50                  # a guest goes looking at this value
    max 100
end
```

## service

What a unit gives a guest.

```text
service ale
    name A mug of ale
    at bar                     # unit kinds that offer it
    need Thirst 60             # takes this much off the need
    global Ale in 1            # what it uses up: the inn's stores (global) or the unit's (local)
    price 3                    # paid from the guest's purse into the inn's money
    time 4                     # ticks the guest stays at the unit
    map Noise out 3 radius 1   # emitted when it starts
end
```

## guest

```text
guest wizard
    name Wizard
    weight 2                   # how often, against the other guests who may come
    if global Reputation atLeast 25    # comes only when all `if` tests hold
    purse 50 110               # money, between these
    stay 80 140                # ticks, between these
    patience 20                # ticks they will wait for an urgent need before leaving angry
    need Rest 0.9 50           # need, growth per tick, starting value
    dislike map Noise greater 4 0.01   # each tick where this holds, mood drops by 0.01
    like map Comfort greater 2 0.004   # ... and here it rises by 0.004
    map Noise out 0.1          # emitted where they stand, every tick
    model character-wizard     # a hint for the view
end
```

Tests (in `if`, `like` and `dislike`) are `map <layer> <cmp> <value>` (at the guest's cell, or the
entrance for `if`) or `global <resource> <cmp> <value>`, with GlassBox's comparisons: `atLeast`,
`atMost`, `greater`, `less`, `is`.

A guest's mood starts at 0.6, rises by 0.1 with every service (and by the `mood` of the combos
that hold where they were served), drops by 0.01 for every tick spent waiting for something
nobody offers, and moves with their likes and dislikes. A guest leaving with mood `m` moves
reputation by `(m - 0.5) × 2 × review`.

## combo

Furniture that works better together. A unit of one of the `at` kinds has the combo while every
`near` holds (enough units of those kinds within the radius, on the same level, counting
diagonals), it stands in one of the `in` room kinds (if any are given) and every `if` test holds at
its cell.

```text
combo snug
    name Snug corner
    text A table by the hearth: stew sells for a fifth more, and guests warm to the place.
    at table                   # the units that get it
    near hearth 2              # a hearth within 2 cells
    near candles,banner 1 2    # and two candles or banners beside it (kinds, radius, how many)
    in taproom                 # standing in a taproom
    if map Noise less 6        # tests at the unit's cell, now
    price 1.2                  # its services cost this much more
    relief 1.25                # take this much more of the need away
    time 0.75                  # take this part of the time
    mood 0.05                  # the guests it serves are this much happier
    map Comfort out 0.3 radius 1   # emitted every tick while it holds
end
```

Combos on the same unit multiply. A guest pays the price at the unit they are served at, combos
and all; the client shows which combos hold, and where a piece about to be placed would make one.

## The workshop

An inn that **makes things** (an apothecary's shop, a herbalist's stall, a kitchen, an
alchemist's den) adds the workshop's blocks. They give the game a calendar of seasons and years, a
stock of ingredients kept in **lots** (each with its age, and, hidden, whether it is false), markets
to buy from, sites to gather at, techniques and recipes to prepare remedies with, guests who come
in with an **ailment** and wait to be given one, staff to hire, and inspectors who fine false,
spoiled and unlocked goods. A ruleset without them plays exactly as before.
`crates/openinn/tests/workshop/stall.inn` uses every block; Spezieria (a Bolognese apothecary
of 1570) is the full example.

### calendar

```text
calendar bologna
    year 1570                  # the year of day 1
    days 6                     # days in a season
    season primavera Primavera # id and name, in order
    season estate Estate
    season autunno Autunno
    season inverno Inverno
end
```

The engine's day becomes a date: the snapshot's `shop` has `year`, `season`, `season_day`; a
`season` event marks each new one. Anywhere a test is allowed, `if season inverno primavera` holds
in those seasons. A game lasts the inn's `nights` (four seasons of six days for five years: 120).

### axis and virtue

```text
axis caldo                     # a quality, from one pole to the other
    name Caldo e freddo
    poles freddo caldo         # the negative and the positive pole
    range 4                    # degrees each way: -4 .. 4
end

virtue purga                   # a named property: purging, soothing, cordial...
    name Purgativa
end
```

Every ingredient has a value on every axis (0 if not given), and a strength in each virtue. A
mixture's qualities and virtues are the **weighted mean** of its **active** parts, so a remedy is a
point in the space of the axes (Galen's qualities, hot to cold and dry to moist, in Spezieria). A
technique's vehicle (its `needs`, such as honey or sugar) carries the remedy and dilutes its
toxicity, but adds no qualities or virtues of its own (unless there is nothing else in it).

### ingredient

```text
ingredient cannella
    name Cannella
    kind spezia
    quality caldo 3            # hot in the third degree
    quality secco 3
    virtue cordiale 2
    toxic 0                    # harm per dose, against a guest's tolerance
    poison                     # must be kept locked (a unit with `locks`)
    keeps 720                  # days before a lot spoils (0: never)
    price 6                    # a unit's worth: a market's default price, a preparation's cost
    ref Wikidata www.wikidata.org/wiki/Q28165     # a link for the card: label, address
    text Bark of an Indian laurel, by way of Venice.
end
```

`ref` lines are for the client (the catalog gives them as `{label, url}`): the address may be
written whole (`https://www.wikidata.org/wiki/Q28165`) or without its scheme, and then gets
`https://` in front. It cannot hold `#`, which starts a comment. `_` in a label is a space. A
dataset of ingredients with their references is best generated into its own `.inn` file by a
script, as Spezieria's is.

### technique

```text
technique distillare
    name Distillare
    at alambicco 1             # units that can do it, and how well (the best one built counts)
    at lambicco_rame 1.3
    time 3                     # work time it takes (the workshop's `time` resource)
    shift secco 1              # added to the mixture's qualities
    strength 1.1               # the product's potency
    toxic 1.2                  # its toxicity, times this
    keeps 360                  # days the product keeps (0: for ever)
    yield 0.5                  # doses per part
    needs miele,zucchero 0.3   # at least this share of the parts must be one of these
    min 2                      # the fewest parts
    form acqua                 # what the product is called when no recipe matches
    if global Reputation atLeast 10
end
```

### recipe

```text
recipe teriaca
    name Teriaca d'Andromaco
    method mescolare           # the technique (`technique` would start a block)
    part vipera 4              # ingredient and parts
    part oppio 1
    part cannella 2
    part miele 6
    tolerance 0.25             # each part's share may stray by this fraction of itself
    bonus 1.25                 # potency and virtues, times this: made by the book
    price 30                   # a dose (0: its ingredients' cost times the workshop's markup)
    public collegio 3          # made only before this inspection, which takes 3 days
    for peste veleno           # ailments it is written for: physicians prescribe it
    if global Reputation atLeast 40
    source Antidotarium Bononiense, Bologna 1574, p. 50
    ref Scan books.google.com/books?id=XXXX
    invented                   # not from a historical source: the ruleset's own
end
```

A preparation **is** a recipe when it uses the recipe's technique, exactly its ingredients, and
each in its share within the tolerance; otherwise it is a nameless product of its form. A **public**
preparation is inspected as it is made: a false or spoiled lot among its parts condemns the batch
(the parts are lost, and fined); a clean one is approved (`approved` on the lot) and praised three
times over. Either way the doors stay shut for its days.

### ailment

```text
ailment catarro
    name Catarro
    quality caldo -2           # the distemper: cold and moist in the second degree
    quality secco -2
    wants pettorale 1          # virtues the remedy should have
    season inverno 4           # how often, by season (or `weight 2` all year)
    season autunno 2
    if global Reputation atLeast 5
end
```

An ailment with the line `quality any` is a **request** rather than a distemper (a collector
asking for a rarity): only the virtues it wants count.

A remedy's **efficacy** against an ailment (0 to 1) is how near its qualities are to the
**contrary** of the distemper, times how well it carries the virtues wanted, times its potency:

    fit      = 1 - sqrt(sum over axes of ((remedy + distemper) / range)²)   (at least 0)
    virtues  = mean over `wants` of min(1, remedy's virtue / wanted)
    efficacy = fit × (0.4 + 0.6 × virtues) × min(potency, cap)              (0 .. 1)

One degree off on one axis of range 4 costs a quarter. `cap` is the workshop's `potency` (1.25
by default): strength beyond it does no more good.

### Guests with ailments

```text
guest popolano
    ailment catarro 3          # what they may come in with, and how often (always with a weight)
    ailment terzana 1
    prescription 0.3           # chance of a physician's prescription for a recipe written for it
    tolerance 1                # harm per dose they bear unhurt (children less)
    once                       # comes at most once in a game (a famous visitor)
    patience 60
    purse 2 12
end
```

Such a guest stands at the entrance and waits, `patience` ticks, for a dose (`dispense`); then
leaves, reviewing the inn by their mood: `0.2 + 0.8 × efficacy`, or at least `0.3 + 0.7 × 0.75`
when given what their physician prescribed, a quarter less when given something else, a tenth more
when given it free. A dose's **harm** is its toxicity (a quarter more if spoiled) less the guest's
tolerance: any harm makes the mood 0 and costs reputation (the workshop's `harm` per point); at
`lethal` the guest dies (`death` more), and the inspection named by `inquiry` calls at once.

### market and site

```text
market venezia
    name Mercanti veneziani
    sells cannella 6           # ingredient and stock at each restock, at the ingredient's price
    sells zafferano 2 9        # ... or at this price
    sells pepe 8 season primavera autunno   # ... only in these seasons
    restock 0                  # every this many days (0: at the start of each season)
    vary 0.2                   # prices vary by up to a fifth
    false 0.12                 # chance that a batch on offer is false
    if global Reputation atLeast 0
end

site colli
    name Colli bolognesi
    days 1                     # the trip shuts the doors this many days
    cost 1
    find salvia 2 5            # ingredient, between this many and that, every season
    find genziana 1 3 season estate autunno
    helper Garzoni 0.5         # one of these can go instead, bringing back half
end
```

A market's batches are false or not when it restocks; whatever is bought from a false batch is
false. Only an **assay** (work time) or an inspection tells. A market's supply can also come from
**outside**: the `supply` command puts goods on offer (another game's trade, say Venetian galleys
unloading at the Rialto), and they stay until they are bought.

Gathered goods, and what garden beds grow, join the lot of the same thing from the same place
(their ages averaged); bought goods are a lot each.

### unit lines for the workshop

```text
unit aiuola_salvia
    in orto
    grows salvia 1 season primavera estate   # every morning in these seasons
end

unit armadio
    locks 8                    # poison lots it keeps locked
    if global Reputation atLeast 20          # can be built only while this holds
end
```

### staff

```text
staff garzone
    name Garzone
    global Garzoni             # the global resource that counts them
    cost 20                    # to take one on
    wage 1                     # every morning (one leaves when the wage cannot be paid)
    max 2
    time 3                     # work time each adds every morning
end
```

### inspection

```text
inspection collegio
    name Visita del Collegio dei Medici
    every 30                   # days between visits on average (0: only inquiries and ceremonies)
    first 10                   # never before this day
    fine false 20              # per false lot found (taken away)
    fine spoiled 5             # per spoiled lot (thrown away)
    fine unlocked 10           # per poison lot beyond what the locked cupboards hold
    detect 0.8                 # chance of finding a false lot
    praise 2                   # reputation for a clean visit
    shame 1                    # reputation lost per fault
end
```

A lot that spoiled this very morning is not fined yet: the apothecary has the day to throw it
away. Fines are paid even into debt.

### workshop

```text
workshop bottega
    time Ore 8                 # the work-time global, refilled every morning (plus staff's)
    assay 1                    # work time an assay takes
    markup 2                   # a dose's price: its ingredients' cost times this
    harm 4                     # reputation lost per point of harm
    death 20                   # and for a death
    lethal 2                   # harm at which a guest dies
    inquiry collegio           # the inspection that calls after harm
    cured 0.6                  # efficacy from which a guest counts as cured
    simple 0.8                 # potency of an ingredient dispensed as it is
    year Anno                  # a global set to the calendar's year every morning
    potency 1.25               # the most potency counts for in efficacy
end
```

**Every morning** (the first phase of each day) lots age and may spoil, the season may turn,
markets restock, garden beds yield, staff are paid and the work time refilled, and inspectors may
call. Work time is spent by preparing and assaying, any time of day.

## Running a business: menus, crew, stock, placement

A ruleset that runs a business (Izakaya Nagori, a bar, a restaurant) adds these lines. A ruleset
without them plays exactly as before. `crates/openinn/tests/tycoon/bar.inn` uses every one.

### Menus and prices

```text
service yakitori
    menu OnYakitori            # on the player's menu: this global is 1 while it is (`off`: starts off)
    if season inverno          # offered only while this holds at the unit (a seasonal special)
    unless need Tipsy atLeast 45   # never given to a guest for whom this holds
    also Tipsy 20              # changes another need (negative: takes some away)
end

inn izakaya
    pricing 0.3 ease Appeal 0.1   # how guests feel about the prices set: see below
    upkeep 60 2                # paid every morning from day 2: 60, and 2 per dug cell (rent)
    move 1                     # moving a unit to another cell costs this
    refund 0.6                 # removing (selling) a unit gives back this part of its cost
end
```

The `menu` command (`{"do": "menu", "service": "yakitori", "on": true, "price": 7}`) puts a service
on or off the menu and sets its price (between a quarter and four times the written price). A
guest served at a price `p` instead of the written `w` gets `pricing × (w − p) / w` of mood
(cheaper pleases, dearer displeases), clamped to ±0.25; where the `ease` layer is high a dearer
price is forgiven (the displeasure is divided by `1 + per × layer` at the unit): appeal lets you
charge more. GlassBox rules can test the `menu` global (a kitchen cooks only what is on the menu).

When a guest is refused a service by its `unless`, the engine says so once (a `refuse` event):
it is how a ruleset stops serving alcohol to the visibly drunk.

### Guests

```text
guest student
    need Cold 0.3 30 if season inverno    # a need only in some seasons (tested at arrival)
    need Tipsy -0.2 0          # a need that falls by itself (never below 0)
    weight 1 per Regulars 0.3  # comes more often as a global rises
    fond karaage,beer 0.05     # takes these first when a unit offers several, and is happier for it
    ease Cold 0.5 map Heat atLeast 2      # a need eased every tick where a test holds
    map Noise out 1 if need Tipsy atLeast 45   # an emission only while a test holds
    dislike need Tipsy atLeast 60 0.01    # tests may be on the guest's own needs
    regular Regulars 0.75 1 0.35 1        # leaving with mood ≥ 0.75 adds 1; ≤ 0.35 takes 1 away
end
```

A `leave` event says where the guest was, what they spent and the dislike that cost them the most
mood (`cause`: a layer's name), so a client can tell the player which placements hurt.

### Placement

```text
unit grill
    blocks                     # guests cannot walk through its cell (they go round)
    chills 20                  # cold storage: holds this much of cold ingredients
end

layer Appeal
    total ShopAppeal mean      # a global kept equal to the layer's mean (or max, or sum)
end

phase night
    draw Curb 0.01             # the chance of a guest rises with this layer at the entrance
end
```

The `move` command (`{"do": "move", "x": 2, "y": 1, "tx": 4, "ty": 1}`) moves a unit to another dug
cell while building (stairs stay put); `remove` sells it for the inn's `refund`. Positions matter
through what is already there: layers spread from units and stop at walls, combos need neighbours,
units that `block` make guests walk round, a layer at the entrance draws passers-by.

### score: the shop's value

```text
score value
    name Shop value
    seats 2                    # per seat
    layer Appeal 20            # the layer's mean over the dug cells, times this
    entrance Curb 5            # the layer at the entrance
    combo pass 3               # per unit where the combo holds
    units lantern,noren 1      # per unit of these kinds
    global Reputation 0.5
    visitors 1                 # expected guests served a night
    income 0.05                # expected takings a night
end
```

The score is worked out by a **forecast** (`Game::forecast`, the `forecast` message): the game is
copied, a command may be applied to the copy (a placement the player is about to make), the copy's
layers are settled by running an open phase's rules for a while with nobody in, and the forecast
gives the settled layers of every cell, the combos that hold, the seats, the guests expected
(`visitors`, `capacity`, `served`), what one spends (from the menu and the guests' needs, never more
than their purse), the night's takings, the comfort (the mean mood the combos give at the seats)
and each score with its terms. Nothing in the game changes.

### Stock as globals, cold storage

```text
ingredient chicken
    global Chicken             # a global kept equal to the sound stock of it
    cold 2                     # a lot out of cold storage ages 2 more days every morning
end
```

What GlassBox rules or services take from the global comes out of the lots, oldest first; what they
add becomes a lot from `kitchen`. Cold lots fill the cold storage (units with `chills`) in the order
they came, each whole or not at all.

### Crew

```text
staff cook
    name Cook
    global Cooks               # how many are on tonight's shift
    cost 60
    wage 45                    # each, every morning (one who cannot be paid leaves)
    max 3
    crew                       # people, not a count
    skill 1 3                  # a new hand's skill (1 to 5)
    train 40                   # training one a level costs this times the level reached
    work Kitchen 0.5           # while open, this global is set every tick to the sum of
                               # skill × 0.5 × (1 − tiredness / 200) over the cooks on shift
    tire 0.4                   # tiredness per open tick on shift (0 to 100)
    rest 35                    # lost every morning (two and a half times as much after a night off)
    names Aiko Bruno Carla     # their names (`_` for a space)
    start 1                    # there from the start, free, and cannot be let go (the owner)
end
```

Rules spend the work globals (`global Kitchen in 1`): a cook's hands are the kitchen's capacity.
Commands: `hire`, `dismiss {staff, member?}`, `train {member}`, `shift {member, on}` (while building).
The browser game draws the crew on shift at work, at the stations and serving the guests (see
[The crew in the view](#the-crew-in-the-view)).

### occasion

```text
occasion derby
    name Bologna at home
    text After the match the fans come down the street.
    day 3                      # on these days; or `every 7 3`; or `chance 0.1` each morning
    if season inverno
    set Fans 1                 # globals for the day (0 again the next morning)
    arrive 1.6                 # the chance of a guest, times this, for the day
end
```

### Inspections of the place

```text
inspection asl
    day 5                      # calls on these days for certain (besides `every`)
    fine map Dirt 4 15 in kitchen dishes   # per cell of these rooms above 4
    fine map Heat 3 10 at fridge           # per cell with these units above 3
    fine warm 8                # per cold lot out of cold storage
    fine exit 20               # per seat whose way out is blocked by units that `block`
end
```

## look

How a client draws the inn. The engine passes these lines to the client untouched (in the
catalog's `look`) and reads none of them, so a ruleset plays the same without one. One block per
ruleset; every key is optional. The browser game reads these:

```text
look station
    models station glb         # furniture, floors and walls: web/models/station/<name>.glb
    characters guests glb      # guests: web/models/guests/<name>.glb (animated: idle, walk, sit)
    scale 4                    # size of floors, walls and the entrance (a cell is 4 units)
    furniture 3                # size of the units' models
    floor-y -1.17              # raise or sink the floors
    wall wall                  # on the edges between dug and undug cells
    window wall-window 3       # instead of a wall on some back walls (about one in 3)
    decor torch_mounted 3 0.8 2.6 0.5   # on every 3rd north wall, at x, height, distance from it
    entrance wall-door-wide 1 0         # on the entrance's north edge: model, scale, degrees
    background 080b17          # colours, hex without `#`
    ground none                # under the grid: a colour, or none
    stars 900                  # a starfield underneath
    grid 26304f 1a2140         # the grid's lines
    edge 3d4a7a                # the grid's border
    light dfe8ff 1c2340        # sky and ground colours of the light
    loading Pressurising the airlock    # shown while the models load
    arrive comes aboard through the airlock   # "A Freighter pilot comes aboard through the airlock."
    seeds orbit comet nebula   # words for new seeds (orbit-4821)
    inner 0.55                 # inner walls and doors, at this part of a wall's height
    door wall_doorway          # the model for doors
    level 7                    # how far apart levels are drawn
    levelname Deck             # "Deck 2/5"
    wallname Bulkhead          # the names of the wall and door tools
    doorname Hatch
    help help.html             # the help window's text: an HTML file in the ruleset's folder
    style style.css            # a stylesheet for the page, in the ruleset's folder
    achievements achievements.json triggers.json   # achievements: see below
    column column-stone 1      # covered outdoor rooms: the column model, and its scale
    arch arch-brick 1          # and an arch between each edge's two columns (spanning x)
    canopy 6b5a4a 1.25         # and their canopy: colour, height in cells
    cast-pilot character-female-a character-male-d    # varied guests: see below
    licence-station CC0 Kenney's Space Station Kit (https://kenney.nl)   # Export to Foundry: see below
    model-base https://example.org/my-inn/   # where Foundry fetches the models (else the page's own folder)
end
```

### Export to Foundry

The menu's **Export to Foundry…** writes a level of the inn as a scene for Foundry VTT (format
`ofm-scene/1`, read by the FantasyMaps Map Canvas module 2.2 or later):

* the rooms as floors in their colours;
* walls where an indoor room meets rock, nothing or an outdoor room, and the inner walls and
  doors, with the front door on the entrance's north edge;
* light at fires, ranges, lamps and candles;
* the furniture as props, and the rooms' names as notes.

**In 3D.** With theripper93's 3D Canvas in Foundry, the scene also gets:

* the floors and the furniture as the ruleset's own models, placed and turned as the view
  places them;
* each level's floor height;
* the wall heights.

**Licence lines.** A model goes out only when a `licence-<folder>` or
`licence-<folder>/<model>` line in the look gives its licence, `CC0` or `CC-BY-4.0`, and its
credit.

* The most precise line wins, so a folder of CC0 models can name its one CC BY model apart.
* A model without a line is never exported: bought art, or anything unmarked. Neither is anything
  that is not a glTF model.

**Where the models are fetched from.** Foundry fetches them from where the page is, or from
`model-base`. Foundry must be able to reach that site; GitHub Pages works.

The words for money and reputation in the interface are the names of their resources
(`money Credits`: "3 credits").

## Achievements

A ruleset can have achievements and stats, kept and reported by
[openachievements](https://ingmmo.com/openachievements/) (saved in the browser, and sent to
Wavedash or Badge Collector where the manifest names them). The look's `achievements` line names
two files in the ruleset's folder; without it, the page has no achievements for the ruleset.

* `achievements.json`: openachievements' manifest, as its README describes: the stats, the
  achievements (title, description, an icon relative to the manifest, a stat and a threshold or
  none, `secret`) and the platforms. The Wheatsheaf's (`games/village-inn/`) has its icons in
  `achievements/`.
* `triggers.json`: when each happens, in terms of what the engine already says (its events and
  its snapshot), so a ruleset needs no code for its achievements:

```json
{
  "stats": {
    "nights_opened": { "on": "phase", "where": { "phase": "night" } },
    "silver_earned": { "on": "serve", "add": "price" },
    "guests_served": { "delta": "stats.served" },
    "best_reputation": { "best": "global.Reputation" }
  },
  "achievements": {
    "ROYAL_SNUB": { "on": "leave", "where": { "kind": "messenger", "why": "shown the door" } },
    "FULL_HOUSE": { "when": { "guests": ">= 14" } },
    "MUCKED_OUT": { "night": { "max.Muck.stables": "< 2" }, "tonight": { "served.stabling": ">= 3" } }
  }
}
```

A stat adds 1 for every event `on` that matches `where` (or the event's field named by `add`),
adds what a fact gained (`delta`; a fact that falls back, as at a new season, counts again from
0), or keeps a fact's highest value (`best`). An achievement unlocks on a matching event (`on`,
`where`, and `when` if given), the moment the facts in `when` hold, or at closing time after an
evening all through which `night` held and whose tallies pass `tonight`. One with a `stat` and a
`threshold` in the manifest needs no trigger. A test is a value (equal, or for a list, in it) or
`"<op> <value>"` with `>=`, `>`, `<=`, `<`, `==` or `!=`.

* Events: the engine's (`phase`, `arrive`, `serve`, `leave`, `over`, `idle`, `away`,
  `restart`, see [Engine](ENGINE.md#events)), with their fields; a `serve` also has the guest's
  `kind` and the `combos` that hold at the unit, and an `idle` event has the market's `kind`
  (`milestone`, `upgrade`, `prestige`, `unlock`) and `id`.
* Facts, from the snapshot: `guests` (inside now), `day`, `run`, `open` (1 while the door is
  open), `global.<resource>`, `stats.<arrived|served|happy|angry|earned>`, `units.<unit>` and
  `cells.<room>` (how many), `combos` (how many different combos hold) and `combos.<combo>` (at
  how many units), `max.<layer>` and `max.<layer>.<room>` (the highest value on any cell, or on
  the room's), `idle.<id>` (a resource's amount, how many of a generator, 1 for an upgrade bought
  or a milestone reached, a prestige's count) and `idle.milestones` (how many reached).
* Tallies of the evening, in `tonight`: `served`, `served.<service>`, `arrived`,
  `arrived.<guest>`, `happy`, `angry`, `kinds` (how many kinds of guest were served).

Only what the player does counts: a save replayed when the page loads, or a new inn, is looked at
but not counted, so nothing is counted twice. `cargo test` checks that every name a trigger uses
is one the ruleset has, that every achievement has a way to unlock and that its icon is there
(`crates/openinn/tests/achievements.rs`); `openachievements check achievements.json` checks the
manifest, and `openachievements wavedash achievements.json` writes Wavedash's import.

## idle: the incremental layer

An inn can have an incremental layer: an [OpenIdle](https://github.com/sirmmo/openidle) game in
the same folder, played by the inn as its one player. `idle.toml` is OpenIdle's `game.toml` (its
name, its scripts, the length of its tick and of the progress given for time away), next to
`params.toml` and `*.idle` scripts in OpenIdle's own language (resources, generators, rules,
upgrades, actions, milestones, prestiges; see OpenIdle's
[SCRIPTING.md](https://github.com/sirmmo/openidle/blob/main/docs/SCRIPTING.md)). The `idle`
block says how the two meet:

```text
idle ledger
    tick 0.25                  # seconds of the idle game per tick of the night
    share Gold                 # one resource for both: the inn's global and the idle game's
    feed Served served         # the idle resource Served gets 1 for every guest served
    feed Renown happy          # ... 1 for every guest who leaves happy
    feed Renown angry -0.5     # ... -0.5 for every angry one (also: arrived, earned, night)
    feed Faith service heal    # ... 1 for every guest served this service
    feed Renown combo snug 0.2 # ... 0.2 for every guest served where this combo holds
    price ale 1 + 0.5 * Stout  # the ale's price, times this (an OpenIdle expression)
    price * 1 + 0.05 * Legend  # every price, times this
    arrive (1 + 0.25 * Signboard) * (1 + bell)   # the chance of a guest, times this
    patience 1 + 0.5 * Benches # how long guests wait, times this
    unlock bed Featherbeds     # the unit (or room) can be built only while this holds
    unlock snug Bellows        # a combo works only while this holds
    boost snug 1 + Bellows     # the combo's effects, times this (2: twice as strong)
    set Fame Renown            # the inn's global Fame is this, after every step
    restart sell               # taking this prestige sells the inn: the building starts over
    away 1000 + 4000 * Coffer  # the most money time away can bring (no line: no cap)
end
```

The idle game runs at night with the inn's ticks, and in real time the rest of the time: through
the day, a pause, a season that is over, and the time a player is away (up to its
`offline_max`). Time away is capped twice: in time by `offline_max`, and in money by `away`,
read when the player comes back, so ledger upgrades in the expression raise it (the Gilded
Mimic's starts at 1000 gold and climbs to 5000, 10000 and 15000). Expressions are OpenIdle's, so an upgrade is 1 once bought, an action 1 while it
lasts, a resource its amount. A `restart` prestige keeps the idle game (what its `keep` lists)
and starts the inn over: a new building, from the ruleset's `start`, with new dice.

## Seats in the view

The browser game sits a guest on a chair of the unit serving them (or, at units that `hold` seats, the
unit whose seat they hold) when the `look` block names the unit's seats: a line
`seats-<unit>` with one anchor per seat, `x:z:degrees:y`, in cells from the cell's centre like a
model hint's parts (before the unit turns; towards the wall behind is −z). `degrees` is the way
the seated guest faces, as a model part's turn (0 faces +z; a chair drawn at `chair:0:-0.3:0`
faces the table at the centre, so its seat is `0:-0.3:0`); left empty (`0:-0.3::0.24`), the guest
faces the cell's centre. `y` is the height they sit at: the seat's top, for guests whose `sit`
clip sits on the floor (Kenney's Mini Characters). A fifth part, `stand`, makes the anchor a
place to stand at, as at a standing table (`0:-0.3:0:0:stand`): the guest stands there instead.

```text
look dungeon
    seats-cardtable 0:-0.25:0:0.12 0:0.25:180:0.12
end
```

Each guest takes the free anchor nearest them and keeps it while they stay in that cell (or hold
the seat); two guests never share one. (A page that passes the engine's seat numbers, the
`seating` op, to `view.setSeatSlots` sits a guest holding a seat on anchor number `slot` instead.) They walk to the chair, sit facing the table, and stand
before walking off. Units without the line, or guests beyond its anchors, stand round the cell
as before.

## Varied guests

Without more, every guest of a kind is its `model`, the same each time. The browser game can draw
each guest as their own person instead: one of several models, in colours of the ruleset's
palettes, a little taller or shorter, maybe in glasses. Everything comes from the game's seed and
the guest's id, so the same game always shows the same people, and none of it reaches the rules,
saves or fingerprints. Players can turn it off in the menu (*Varied guests*); off, a guest is their
kind's model as it comes, as before.

```text
look station
    dress dress.json                         # which parts of each model are which (below)
    pool-crew character-female-a character-male-d character-female-f
    cast-pilot @crew character-male-a        # a pilot is one of these four models
    cast-tourist character-female-c character-female-b character-male-f
    palette-skin f6d5bd e3b08c c68a63 93603f 5c3825    # colours for a part, for every kind
    palette-hair 1f1b1a 3b2a20 7a5233 dcbf86 a8a29a
    palette-top e6e3dc 2e3a59 d9772f 3f7fbf
    palette-top-pilot 2e3a59 26272b @hivis   # for one kind, instead; @hivis: palette-hivis's colours
    palette-hivis d9772f e0b64a
    palette-bottom 2e3a59 26272b 5a6a7a
    vary 0.06 0.06 0.08                      # height, width and walking pace, ± (the defaults)
    wear-glasses aid-glasses head 0:0.107:0.08 0.2 pilot !character-male-a
    wear-suitcase item-luggage-upright floor -0.32:0:0.05 0.6 tourist
    pin-captain                              # this kind is a person: always looks the same
    pin-envoy model:character-alien skin:9b6fd0 size:1.1 wear:glasses
end
```

- `cast-<kind> <model>...` lists the models a guest of that kind may be; each guest is one of them
  (a model twice is twice as likely). `pool-<name>` names a list that casts use as `@name`. A kind
  without a cast line is its `model`.
- `palette-<part> <colour>...` gives the colours a part of a guest is drawn in (`skin`, `hair`,
  `top`, `bottom`, `shoes`, or any part the dress map names); `palette-<part>-<kind>` gives one
  kind its own, instead. `@name` in a palette adds `palette-name`'s colours. A part without a
  palette keeps the model's colour. A guest's clothes are picked apart: one colour head to foot
  only when the palettes leave little else.
- `vary <height> <width> <pace>`: how much guests differ in size and in their walk (0.06 is ±6%;
  the defaults are 0.06 0.06 0.08). Sizes grow from the feet, so seated guests stay on their seats.
- `wear-<name> <model> <bone> <x:y:z:degrees:scale> <chance> [<kind>...] [!<model>...]`: an
  accessory, from the characters' folder, on a bone of the guest's model (at that place in the
  bone's own units), or `floor`: on the floor beside them, where it stays when they sit (a
  suitcase). Each guest of the kinds named (every kind, without) wears it at that chance, never on
  the models after `!` (one with glasses of its own), and one thing per bone.
- `pin-<kind> [model:<m>] [<part>:<colour>]... [size:<height>:<width>] [pace:<p>] [wear:<name>]...`
  makes a kind a person (a regular with a name): always that model (its own `model` if not given),
  those colours (the model's own for the parts not given), that size (1), and only what the line
  says they wear.

### The dress map

Which parts of a model are skin, hair or clothes is the **dress map**: the `dress` line names a
JSON file in the characters' folder, and `dress-<model>` lines in the look add to it or replace a
model's entry. OpenInn's `web/models/guests/dress.json` maps Kenney's Mini Characters:

```json
{
  "grid": [16, 4],
  "regions": { "face": [-0.125, 0.38, 0.155, 0.125, 0.52, 0.175] },
  "models": { "character-male-a": "skin:3:2 hair:7:3@head!face top:9:2 bottom:1:1 shoes:1:3" }
}
```

Models whose colours come from one palette texture (Kenney's, KayKit's) are mapped by its cells:
`part:x:y` is the cell in column x, row y of the texture divided into `grid` columns and rows (the
look's `dress-grid 16 4` sets it too); `@head` or `@torso,arm` keeps a part to the vertices that
follow those bones (`arm` is also `arm-left` and `arm-right`); `!face` leaves out the vertices
inside a region, a box `[x0, y0, z0, x1, y1, z1]` in the mesh's own coordinates (in the look,
`dress-region-face -0.125 0.38 0.155 0.125 0.52 0.175`): Kenney draws the eyes and mouth in the
same dark grey as some hair. Models without a palette texture name their materials:
`top:=Shirt`. A part keeps its shading in its new colour: the view gives each vertex a colour that
turns its texture's colour into the new one, so guests share their model's textures and one
material per model, and guests in the same colours share their geometry; there is one draw call
more per guest only for what they wear.

## The crew in the view

A ruleset with crew (`crew` in a staff block) gets its people drawn at work while the doors are
open: whoever is on shift, at the station the engine says they are working, carrying a dish to the
guest they serve, clearing a seat a guest has left, or waiting. Off shift, not hired, or by day,
nobody is drawn. What each is doing comes from the engine (the snapshot's `staff`, see
[the engine](ENGINE.md#snapshot)): when a unit rule takes a crew work global at a unit (`global
Kitchen in 1` at the grill), someone whose kind works that global is at that unit; when a service
takes one (`global Floor in 1`), someone is serving that guest; the station nobody has seen to for
longest comes first, so an owner alone goes from station to station. It is a picture of the work
the rules did, never more: the rules, the dice and the guests are the same with it or without it.

The crew walk a finer grid than the guests (half a unit a step): round the furniture, along the
aisle behind a counter and between the stations, through doors but not walls. A guest they cannot
reach (on a stool across the counter) is served from the nearest place they can stand. The crew
are cast like guests (Varied guests, above): their kinds take `cast-`, `palette-…-<staff>`, `pin-`
and `wear-` lines like guest kinds (a staff kind and a guest kind should not share an id), each
member drawn from the seed and their number. A kind of crew without a cast or a pin is drawn from
the `crew` line's models. The look adds:

```text
look nagori
    crew character-male-a character-female-b      # crew kinds without a cast of their own
    pin-owner model:character-female-f top:2f5a46 wear:workapron
    palette-top-server 1d1d20 26272b
    wear-workapron apron torso 0:0:0:0:1 1 cook dishwasher
    work-grill 0:0.45:180                         # where a hand stands to work at a unit
    serve-counter_seat -0.22:0.62:180 0.22:0.62:180   # where a guest there is served, per seat
    post-owner counter_seat:0.5:0.62:180          # where an idle hand of the kind waits
    post-cook grill fryer coldboard
    pass coldboard grill fryer                    # where a server picks up the dish
    carry tray torso 0:0.08:0.27:0:1              # what a server carries
end
```

- `work-<unit> x:z[:degrees]`: where a hand stands to work at the unit, in cells from its centre
  before it turns (as seats' anchors); `degrees` is the way they face (0 faces +z; left out,
  towards the unit). Without the line, just in front of the unit (on its +z side, away from the
  wall behind), facing it. They play the characters' `interact-right` clip there.
- `serve-<unit> x:z[:degrees]...`: where a hand stands to serve a guest at the unit, one spot per
  seat anchor (`seats-<unit>`, by the same order; one spot for all, if one is given). Without the
  line, beside the guest's chair, facing them. A spot across a counter is the counter's other side:
  the crew serve over it.
- `post-<staff> <unit>[:x:z[:degrees]]...`: where an idle hand of that kind waits: at the first of
  these units the inn has (of several of a kind, the one nearest their middle), at that spot (or
  its work spot). An idle hand who last worked at a unit of this list tonight stays there. A kind
  without the line stays at the unit they last worked, or waits at the entrance.
- `pass <unit>[:x:z[:degrees]]...`: on the way to a guest with empty hands, a server first goes to
  the nearest of these units and picks the dish up (`pick-up`), unless the guest is right there.
- `carry <model> <bone> x:y:z:degrees:scale`: what a server carries (a model from the characters'
  folder, on a bone, in its own units): shown from the pass to the guest, and from a cleared seat
  back. They walk and stand with it in both hands (the walk's legs with `holding-both`'s arms).

Every spot is taken to the nearest place a body fits, and no two of the crew end at the same spot.
Players can hide the crew (fewer people to draw on a slow phone): the page's `setStaff(false)`.

## Model hints

`floor` in a room and `model` in a unit or guest name models for the client. A unit or room
may use several models, separated by spaces, each as `name:x:z:degrees:scale`, with x and z in
cells from the centre of the cell (towards the wall behind it is −z). A table with two chairs:

```text
    model table chair:0:-0.3:0 chair:0:0.3:180
```

Units turn their back to a wall when they have one. A name with a folder is a model from another
pack: `ruins/Statue_Fox` is `web/models/ruins/Statue_Fox.glb`, whatever the `look` block's
`models` folder is (the Gilded Mimic's old ruins use it).

## Dwellings

Buildings import from and export to the JSON format of watabou's
[Dwellings](https://watabou.github.io/dwellings/) generator (its "Export as JSON"). On import,
the house is turned so its exit faces north and moved so the exit is the inn's entrance. Each
room becomes the room kind whose `dwellings` line lists its name (lower case, `-` for spaces:
`living-room`), else the kind with that name, else the kind listing `*`. Rooms are walled from
each other; their doors become doors and their doorways stay open. The house's floors stack the
way the inn's levels go, and its stairs become the ruleset's first `stairs` unit. Cells that do
not fit, or that cannot be reached from the entrance, are left out. The game starts with the
building already built, at no cost.

Dwellings names its rooms: room, corridor, stairhall, armoury, attic, bathroom, bedroom, cellar,
chapel, gallery, greenhouse, hall, kitchen, laboratory, library, lookout, observatory, secret
passage, living room, study, workshop, studio, trophy room, vault, storage.

## Testing a ruleset

`cargo test` plays a season of every folder in `games/` with a simple bot, which needs a
`bot.plan` in the folder: `dig x y room` and `build x y unit` lines that it works down each day,
doing what it can afford. `cargo run --example season -- games/<id> 1 2` prints what happens
night by night.

## Commands

`dig {x, y, z, room}`, `build {x, y, z, unit}`, `remove {x, y, z}` (half the cost back),
`wall {x, y, z, side, door}`, `unwall {x, y, z, side}`, `turn {x, y, z}` and
`paint {x, y, z, finish}` in building phases (`z` is the level,
0 by default; `side` is `n`, `e`, `s` or `w`); `next` ends a phase that waits for the player;
`tick {n}` runs a timed phase on; `eject {guest}` shows a guest the door without a review;
`plan {cells, walls, stairs}` builds a whole building, free, as a game's first command (an
import); `rename {name}` gives the inn a name of the player's own. The workshop adds `buy`,
`supply`, `gather`, `prepare`, `dispense`, `assay`, `discard`, `hire` and `dismiss`; a business
adds `menu`, `move`, `train` and `shift`. See [the engine](ENGINE.md).
