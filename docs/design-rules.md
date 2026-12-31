# Interface design rules

Each rule reads **when → then** and names the `bf-ui-kit` component that keeps it. A screen puts components
together and does not draw what one of them already does. The kit's gallery shows them all side by side:
`cargo test -p bf-client --release --test shots_design_kit -- --ignored`.

A rule marked **pending** holds for the design, but no component or test guarantees it yet.

Where the table names no module, the component is at the root of the kit; those of `figures::` draw data.

## A. From the data to its form

| # | When the data is | Then | Component |
|---|---|---|---|
| A1 | a number that sums up the country, the state or the window | short label, number, unit; no bar | `Stat` |
| A2 | a share with a known ceiling (0 to 100 %) | one bar with its ceiling; never for years, dollars or counts | `figures::meter` |
| A3 | part of a whole, up to 5 parts | a 100 % strip with the parts, the total of each written once, in the key. Where the parts take sides (who loses, who stays the same, who gains), each name is under its end of the strip | `figures::share_bar`, `figures::sides` |
| A4 | part of a whole, more than 5 parts | bars from the largest to the smallest, the rest together in "others", which opens | `figures::RankedBars` with `rest` |
| A5 | items of one kind to compare | ordered bars, one zero, one scale for the whole list; values on both sides start at the same zero | `figures::RankedBars` |
| A5b | items on one scale, each with its own ceiling (the parts of readiness) | the track of each ends at its ceiling; ordered by what is lacking | `figures::RankedBars` with `room` |
| A5c | for and against, with a weight beside it (groups before a law) | length = weight, side = sign of the stance, its strength only in the number; the zero in the middle, one scale and one order in the whole folder; the weight in its own column, never in brackets in the name; the ends say what each side is, and the stance is in the tip of the bar | `figures::RankedBars` with `sides` |
| A6 | a distribution over bands with an order of their own (age, income) | bars in that order, not by size; bands of one meaning painted alike, their total written once | `figures::Bands` |
| A6b | the same distribution at another date or place | a thin outline over the bars, in the same unit | `figures::Bands` with `outline` |
| A7 | change over time | a line; only with two stored years or more; one measure per axis, never two axes | `Trend` |
| A7b | what changes within a year or two and is compared with the same months a year before | a line month by month, as a change, with the months compared shaded at both ends, the limit dashed and a mark where something happened; nothing until there are the months of both ends | `Months` |
| A8 | the same value in every item | a single line ("All classes · 6.50"); never N equal bars | `figures::RankedBars` with `all` |
| A8b | the same measure of several items that differ by little (children per woman by class) | a dot per item on one axis, from the least to the most and not from zero, with the mean marked; no bars, which would come out nearly alike | `figures::dots` |
| A9 | progress towards a threshold | a bar with the threshold marked and "N to go" | `figures::Threshold` |
| A9b | signs that light an alarm by a rule with "or" and "and" | one row each: now and lights at, in columns; the rule written between the rows; the lit one has an icon and the word; what only goes along stays out of the table | `signs` |
| A10 | before against after, or alternatives against the one in force (law, treaty, method) | aligned columns; what is in force and what is proposed have their own mark; the difference with its sign. Columns of one family share a head (`Head::over`), the base of a percentage is in the tip of the head, and the columns that do not fit go on in another table below: none is left out. An option that waits for something has a padlock in place of the ring, and under its name what it waits for, as a link (`CompareRow::needs`). The head stays at the top while the rows scroll | `figures::compare` |
| A10b | what can be done about a problem, with the control in another folder | one row each: how it stands, the answer, today's number, how soon it counts, a link; what it does and costs opens under the row, one at a time, and the columns do not move (K9) | `Choices` |
| A11 | data that does not exist | a dash (`figures::NONE`) and no bar; zero is zero and has its place on the scale | all |
| A12 | a series with no stored years | the chart goes away; no line of zeros is drawn | `Trend` |

## B. Text

| # | When | Then | Component |
|---|---|---|---|
| B1 | an indicator appears | only label, number and unit in sight | `Stat`, `stat_row` |
| B2 | a block needs help | one short line per block at most | `small` |
| B3 | the text explains a sum, a source, a method or a definition | it goes to the tip of the label, which gets a dotted line | `noted`, or the component's `tip` |
| B4 | the value is estimated, inherited from 1925 or out of date | a short seal beside the value, with the reason in the tip; the warning never goes away | `seal` |
| B5 | the text says where to do something | it becomes a link or a button, never a sentence | `link`, `warn_link`, `Button` |
| B6 | the text only repeats the label | it goes away | |
| B7 | any text | exists in both languages with the same meaning | |
| B8 | the text explains what a button will do | it is the button's tip; fixed text only for how things stand now or for a block, with the action that solves it | `on_hover_text`, `tooltip_text` |

**Pending in B3:** the tip opens under the mouse. Opening it from the keyboard focus and by touch does not
work on every screen yet.

## C. Show and hide

| # | When | Then | Component |
|---|---|---|---|
| C1 | a window opens | the summary first: up to four numbers and one main chart | `figures::summary` |
| C2 | the player wants the detail of an item | a click on it opens its detail (country → state → class or building); going back restores filter and scroll | `clicks` of the lists; the way back is **pending** |
| C3 | there is a full table | it stays behind "see numbers" | `collapse` |
| C4 | a list passes some eight rows | it shows the first ones and folds the rest; it never folds a single row | `figures::RankedBars` with `rest` |
| C5 | several items show no difference (indifferent groups, equal classes) | one line that opens ("8 indifferent groups") | `collapse` |
| C6 | a summary number appears in a bar or a panel | it links to the window that explains it, at the right section | `Stat` with `opens` |
| C7 | the exact number of each mark of a chart | shows under the pointer, not on every mark | `Bands`, `Trend` |

In an ordered list (A4, A5) the number is written on each row: the rows are few and it is what one compares.
C7 is for charts with many marks.

## D. Action and map

| # | When | Then |
|---|---|---|
| D1 | the same action would fit in two panels | one panel does it, the other leads there with a link |
| D2 | the action picks a state, a country, a zone or a front | it can also be done on the map ("pick on the map") and comes back to the panel with the choice |
| D3 | something is selected on the map | the selection is visibly lit; from afar a click takes the country, from near the state |
| D4 | the decision is rare | it stays out of the common flow (Agendas, ⋯ menu) |
| D5 | the action depends on another country's yes | it shows, before confirming, how far the yes is; a chance in % only where the rule draws lots |
| D6 | a screen has many tabs on different subjects | each subject is an icon at the side with a folder of its own |

## E. Keys

| # | When | Then |
|---|---|---|
| E1 | without Alt | no key drawn on the screen; the mouse tip tells it |
| E2 | after Alt | one tag per element, with the key that also works without Alt |

## F. Style

| # | Rule |
|---|---|
| F1 | Mid-century paper and dossier. Colour, size, space and radius come only from `tokens` and `palette`; a screen has no literal colour or measure. Colours and type sizes are kept by `tests/style_tokens.rs`. Literal spaces and widths: **pending**. |
| F2 | Colour by its job. Identity: `palette::SERIES`, in a fixed order, five at most. Size: a single colour. Good and bad: reserved colours, always with a sign, an icon or a label. Text never takes the colour of the series. |
| F2b | The ring of the red pen is for the open page (`page_tabs`) and, in a strip of methods, for the one the government fixed (`methods::strip`); for nothing else. A filter, a mode or a value in force has a thick underline in the common ink (`segmented`). What goes wrong has an icon and words in red (`warn`; `warn_row` when the whole row leads to it), or the sign of the number. |
| F3 | Our own engraved icons first. Photographs only from the public domain or CC0, with a file of sources. |
| F4 | Another game's mechanics may inspire; its drawing is not copied. |
| F5 | A group of laws has an emblem (`areas::paint`): one solid figure in one ink, read at 24 px, in its row of the list and nowhere else. It copies no emblem that exists and is no political symbol. What is chosen on the left is not named again in the middle. No empty frame waits for a photograph. |
| F6 | The production methods of a building are a strip of symbols (`methods::strip`), one engraving each, the same wherever the building is listed. How each stands has a sign besides its colour: a full square in use, the red ring fixed by the government, an outline available, a padlock without the technology, an alarm short of an input. What a choice changes is in its card, under the pointer, with the keyboard on the symbol and in place with "see". |

The five colours of `SERIES` were checked on the sheet, in that order: each stands apart from its neighbour
for a reader who cannot tell red from green too, and all have a contrast of 3:1 with the paper.

## G. Components and upkeep

1. Every component of the tables lives in `bf-ui-kit`, with a unit test and a sample in the gallery.
2. A screen puts components together. Direct drawing in `screens/` only in what has not come over yet and in
   the files that draw on the map.
3. Ratchet (`crates/bf-client/tests/drawing_ratchet.rs`): it counts direct drawing and literal colours in
   `screens/`; the number only goes down, and whoever lowers it writes the new one.
4. Every screen PR says which rule (A1 to K15) each block keeps. A block that fits none becomes a new rule or
   a new component before it goes in.
5. Migration by steps: each change brings over the screen it touches; no screen is rewritten only for that.
   Text that comes over follows B2 and B3 in the same change: between "as it was" and B2, B2 wins.

## H. Navigation and size

| # | When | Then | Component |
|---|---|---|---|
| H1 | the window shows a screen inside it (a detail, a form, a step) | the title becomes the path, "Agendas › Propose a treaty"; the upper part is a link that goes back. No loose "← back" line in the body | `TitlePath` |
| H2 | the title has a path | Esc goes up one level; on the first level it closes | `TitlePath` |
| H3 | the screen has two sides that are compared or bind each other | two equal columns, and only two; what binds both has a strip of its own; each line names its subject ("The United Kingdom defends France") | **pending** in the kit; today only in `treaty_sheet` |
| H4 | there is a catalogue to take things from and put on the sides | it is a tray, not a column: another ground, its own label, outside the grid of the sides | **pending** in the kit; today only in `treaty_sheet` |
| H5 | two gestures do the same to the same object (click and drag) | the click is in sight, dragging is the shortcut. Not for the map (D2) | |
| H6 | the choice is made (country, target) | the selector shrinks to one line with "change"; if the title already names the choice, not even that line | `country_find::chosen` |
| H7 | the window opens | width and height come from the class of its content: narrow, medium, wide or table | `WindowSize` |
| H8 | the content is taller than the window | the body scrolls; the title, the verdict and the main action stay in sight, and the fixed part takes no more than a third of the window at 1280 × 720 | |
| H9 | two controls belong to one step (pick by name, pick on the map) | they share the line: the main one at the left, the alternative at the right | `row2`, `country_find::row` |
| H10 | the screen is ready | it goes through two independent reviews of its prints; what is not taken is noted with the reason | |
| H11 | the screen is to be redone | before the code, a visual prototype that was approved | |

## I. Building, comparing and deciding

| # | When | Then |
|---|---|---|
| I1 | something is dragged | source and target are in sight together, with no scrolling; what is dragged has a grip, the target lights up and an invalid one says why |
| I2 | a balance can be negative, pass the threshold or be vetoed | a scale with fixed ends, zero and threshold labelled, labels outside the fill; with no stable scale, text alone |
| I3 | there is a veto | it is no point on the scale: it names the clause and the object, with a link to it |
| I4 | the other side's decision is deterministic | the distance to a yes ("US$ X short"), never an invented chance |
| I5 | a value is good or bad | from the player's point of view; the other side's goes in neutral ink, with its sign |
| I6 | the screen is for building (a table, a form) | the verdict and the action are at the top, not the summary of C1; what the player is signing never folds: it fits one line and opens one at a time |
| I7 | a value is on the screen | once per role; a percentage names its base and brings the amount in money |
| I8 | a button is only an icon | only for a universal act (close, delete); the same icon on every row of a list goes away |
| I9 | an option has no effect today | it is off, with the reason in one sentence; the game's text never cites a development phase |
| I10 | there is nothing yet | one line and one target, not a panel |
| I11 | the screen has different states | its test of prints shows them all in the same frame: empty, full, error and the largest case |

## J. Proposing a treaty: a table with two sides

These hold over A to I where they disagree.

| # | Amends | It becomes |
|---|---|---|
| J1 | H3 | the line says verb and object; its subject comes from the head of the sheet. On the drop target and in the strip that binds both, the subject returns |
| J2 | I1 | a selection that lasts shows in the head; the outline is only for the real target during a drag |
| J3 | H5 | where a click will put the thing is in sight before the click ("Goes to: France gives") |
| J4 | H8 | in the table class there is a floor of rows in sight (seven at 1280 × 720), not the ceiling of a third. Only whole rows of the body count, not the one under the fade nor the fixed foot |
| J5 | I2, I4, A9 | the scale names whose balance it is and carries the number in writing, with its sign and the side of the threshold; "short" only when reaching the number is enough |
| J6 | I3 | a veto offers the act that undoes it; a link only when the line is out of sight. A veto on part of a compound item: the act states its whole reach and offers the edit |
| J7 | I5 | the other side's yes is no gain for the player: when only the yes is known, neutral ink. A column of signed values says whose account it is, even without the scale |
| J8 | A11 | three cases: data that does not exist (a dash), exists and is not counted (a dash with a tip), vetoed (the word) |
| J9 | I7 | one number has no more than two roles in one view; the open line puts the control in the place of the number in its text |
| J10 | I9 | the reason why something is off is the same text at every resolution |
| J11 | I11 | the prints include the worst case combined: full, with an error and with a line open at once |
| J12 | C3 | what "see numbers" opens does not repeat what is already in sight |
| J13 | new | changing tab or folder, or opening a detail, does not change the size or the place of the window, nor the height of the fixed area: the control stays under the pointer. What expands in the fixed area opens over it. One folder is open at a time: another one, from the rack, its key or a link, takes the place of the open one; the open one's icon or key closes it, and so does Escape. What was being made in the one that left is there when it comes back. They all open with the same middle and the same top, whatever their width: that of the room beside the rack, which always shows and answers, or the one the player left the last folder dragged or resized with. A wide one that does not fit there is pushed into the screen, and the next narrow one is back in place. Resized by its corner, a window keeps its left and its top. A window moves by all that is not a control: its paper, its edge, its page tabs and the mark at its top, which two clicks put back; it may leave the screen in part, never out of reach nor over the rack; 1040 wide and as tall as the screen leaves, up to 900. The laws and the table of an agreement grow to both sides up to 1440, and the research takes all the width beside the rack. Opening a folder ends a choice on the map and the lens of works. Test: `one_folder`. On a large sheet the letters and the rows grow (`surface::roomy`) instead of leaving bare paper. One exception: on a tall screen (900 px or more) the Government folder is as tall as what it holds, up to 900: what opens and closes in it moves only its foot |
| J14 | new | a selection and a scale of outcomes do not share a colour: a choice is in the common ink (F2b) |
| J15 | new | text of at least 13 px at 1280 × 720. **Pending**: no test measures it |
| J16 | new | the main button loses its emphasis when a refusal is expected |

## K. Defence: a folder of command

These hold over A to J where they disagree.

| # | Amends | It becomes |
|---|---|---|
| K1 | B1, C1, C3, I6, J12 | a folder of command may have a strip of gauges of the whole country at the top and an open table below. Each gauge has an icon, a name, a number and at most one short consequence; a measure from 0 to 100 has a thin bar. The method stays in the tip. Under a filter, a gauge that does not follow it says it is the country's |
| K2 | C6 | the whole gauge is the link and leads to the row that explains the number, not only to the tab. An arrow to the right says it leads elsewhere; an arrow down, that it opens in place. It explains and does not act: the act is in the row's button |
| K3 | A11, J8 | two more cases. It does not exist in peace: a dash with "only at war". The rule is off in this campaign: the gauge goes away, and a tab that loses all it holds goes with it |
| K4 | B4 | "≈" only on an estimate of the game. A cut computed by law takes no "≈"; its base goes to the tip. A number the game cannot read does not enter the screen. A default, the player's choice and what in fact happened have different names: "ceiling of 30%" is not "bought 30%" |
| K5 | I7, J9 | the line below does not repeat the number in another unit, nor does another place of the same view. An equivalent in money only for a financial percentage. A tendency says its period ("tends to 39%" only with the date or the pace in the tip; **pending**) |
| K6 | F2, I5 | the alarm goes on the item that passed the threshold, with its name, and not on the average that holds it; the average turns red only when it passes itself. In the country's gauge only an item that weighs lights it (1% of the men or more), and the click leads to it. With the parent closed, the icon and "worst N %" show on the parent's row. The threshold is in the tip |
| K7 | A2 | the bar of a table is at least 6 px high and away from the link. If the column has no room for a bar that informs, the bar goes away and the number stays. A8 does not hold for a column of a table: equal values stay, since the row that differs is read against them |
| K8 | H8, J4 | the country's total stays at the foot while the table scrolls. A row outside the total says so in sight, on the row itself |
| K9 | J13 | opening a row or changing the filter does not change the width of the columns, nor the way a value that did not change is written |
| K10 | J15 | the smallest size holds with normal spacing: tightening the letters does not count |
| K11 | H1 | a step inside a tab (Disband, Order) has "‹ name of the tab" in the place of the filter and is called what the button that opens it says; the title of the folder does not change. Each step keeps its own scroll and opens at its start |
| K12 | A10, J9 | a selection of many says how many types are marked and keeps the marks when the filter changes and when a row closes. A mark out of sight shows beside the button, with a link to it, and on the closed parent's row; the last button states the whole reach |
| K13 | J11 | the prints of the folder include, at 1280 × 720, a filter on, a mark outside it, a queue and a subtotal at once |
| K14 | F1 | the gauges go to two rows where one would cut a name or a number; a name cut short is no name |
| K15 | A2, C4 | a list of goods: the bar is of one measure only and the other is a number beside it, with the head saying which is which |
| K16 | C3, I9 | a catalogue of what can be ordered: every type in sight, by domain, with its full name (it wraps, it is never cut). One that cannot be had says why and leads to what opens it; "bought abroad" is one mark in a column of its own | `orders::Entry`, `orders::catalogue_head` |
| K17 | A10 | a ladder of generations: the one an order gets under a thick band, the next with what changes and its sign, the rest only by name. A type of one generation has no ladder | `orders::ladder` |
| K18 | F2, K6 | an order under way: type and origin, amount, how far or why it is stopped, month of delivery, each in its column. The head counts the stopped ones, also when closed | `orders::Queued`, `orders::queued_heads` |
| K19 | I6, H8 | what limits or delays an order is beside its numbers and never pushes the button: danger ink for what cuts it, common ink for a delay | `orders::notice` |
| K20 | new | a folder of the rack that is empty for most countries has no place of its own: it becomes a section of the folder on its subject, the last one, and when empty shows one line and what can be done. A section that starts out of sight needs a reason to be in that folder; a small one in constant use moves up within its folder | `screens::debt`, `measure_folders` |

## L. Long lists

These hold over A to K where they disagree.

| # | When | Then | Component |
|---|---|---|---|
| L1 | a list may pass twenty items | it has a search by name that leaves accents aside, a filter where the items differ in kind, an order and the count "12 of 160". No exception: a grouped list keeps its groups and gains the search and at least "the game's order" and "A to Z" | `list::tools`; in a screen, `list_tools::ListTools` |
| L2 | the list holds twenty items or fewer now | the tools stay out, unless one of them is in use | `ListTools` |
| L3 | the search or the filter leaves nothing | it says so and offers "Clear"; the order stays | `list::none` |
| L4 | the items are also picked on the map | the search holds for both | `list_tools::finds` |
| L5 | a line out of sight is marked or picked | the mark stays and the last button states the whole reach (K12) | |
| L6 | a list is cut in the code | it says how many are left out, never in silence | |

Ratchet (`crates/bf-client/tests/long_lists.rs`): each file of `screens/` declares the long lists it draws,
and the ones that still lack the tools only go down.
