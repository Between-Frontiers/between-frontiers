## Name and numbers

game-title = Between Frontiers
game-subtitle = Political and economic simulator, 1925–2025
game-version = Version { $version } · foundation phase

number-thousands = { $value } thousand
number-millions = { $value } million
number-billions = { $value } billion
number-millions-of = { $value } million
number-billions-of = { $value } billion
money-intl-dollars = ${ $value }
date-long = { $month } { $day }, { $year }
month-1 = January
month-2 = February
month-3 = March
month-4 = April
month-5 = May
month-6 = June
month-7 = July
month-8 = August
month-9 = September
month-10 = October
month-11 = November
month-12 = December

## Main menu

menu-continue = Continue
menu-continue-detail = { $save } · { $date }
menu-continue-empty = No saved campaign
menu-play = Play
menu-settings = Settings
menu-quit = Quit
menu-home = Main menu

## Settings

settings-title = Settings
settings-language = Language
settings-language-hint = Changes every text at once, country names included.
settings-ui-scale = Interface size
settings-ui-scale-value = { $percent }%
settings-map-labels = Country names on the map
settings-autosave = Autosave
settings-autosave-off = Off
settings-autosave-monthly = Monthly
settings-autosave-yearly = Yearly
settings-saves-folder = Campaign folder
settings-done = Done

## Saved campaigns

saves-title = Campaigns
saves-subtitle = Continue a campaign or start a new one on January 1, 1925.
saves-empty = No saved campaign yet.
saves-empty-hint = Create the first one on the right.
saves-country-pending = Country not chosen yet
saves-last-played = Played { $when }
saves-load = Load
saves-delete = Delete
saves-delete-confirm = Delete “{ $name }”? This cannot be undone.
saves-delete-yes = Delete campaign
saves-delete-no = Keep
saves-new-title = New campaign
saves-new-name = Campaign name
saves-new-name-default = Campaign { $n }
saves-new-start = Start
saves-new-start-value = January 1, 1925
saves-new-seed = World seed
saves-new-seed-hint = To replay a history, use the same seed and make the same decisions.
saves-new-create = Create and choose a country
saves-new-name-taken = A campaign with this name already exists.
saves-new-name-empty = Give the campaign a name.
saves-new-rule-on = The historical entries, the pressure of history, the casus belli, the agendas and the characters come in together. The century tends to follow history and deviates with what changes in the run.
saves-new-rule-off = History follows the simulated causes, with no promise of a historical result.
saves-new-rule-choice-on = Historical pressure
saves-new-rule-choice-off = No historical pressure
saves-new-rule-fixed = It holds for the whole campaign and cannot change later.
saves-rule-files = the game files' rule
saves-new-rules-shared = The other rules come from the game's files and apply to every campaign.
saves-new-rules-advanced = { $n ->
    [one] Advanced: 1 rule on
   *[other] Advanced: { $n } rules on
}
saves-error-io = Could not write the campaign: { $error }

## Country choice

pick-title = Choose your country
pick-hint = Click a country on the map. Drag to pan, use the mouse wheel to zoom.
pick-back = Back to campaigns
pick-start = Start campaign
pick-none = No country selected
pick-switch-title = Play another country
pick-switch-hint = Click any country that exists in this campaign. The campaign goes on where it stopped, with the country you choose.
pick-switch = Play this country
game-country-gone = Your country no longer exists. Choose another to go on with the campaign.

## Country panel

country-status-sovereign = Sovereign country
country-status-subject = { $kind } of { ART($overlord) }
subject-kind-Dominion = Dominion
subject-kind-Mandate = Mandate
subject-kind-Protectorate = Protectorate
subject-kind-Satellite = Satellite
subject-kind-CrownColony = Crown colony
stat-capital = Capital
stat-government = Government
stat-population = Population
stat-gdp = GDP
stat-gdp-per-capita = GDP per capita
stat-gdp-unit = 2011 international dollars
stat-gdp-unit-live = US$ at simulation base prices
stat-area = Area
stat-area-value = { $value } km²
stat-states = States
stat-subjects = Subjects
borders-subject-detail = As a subject it yields { $gives } and receives { $receives }. It leaves by negotiation or by denunciation, once the pressure to leave passes the overlord's control.
decisions-title = Decisions
decisions-hint = Rare and hard to undo: each asks for confirmation.
liberate-title = Free territory
liberate-intro = A part of your country becomes a country of its own, independent or your subject. The decision stands for good: only a treaty or a war brings the land back.
liberate-none = There is no land your country can free without being left with no state.
liberate-choose = What
liberate-choose-hint = A country of the catalogue whose land is yours, or a single state.
liberate-option-detail = { $states ->
        [one] 1 state
       *[other] { $states } states
    } · { $people } people
liberate-how = How
liberate-independent = Independent
liberate-subject = Your subject
liberate-review = Review the decision
liberate-pick-first = Choose on the left what to free to see what leaves your country.
# A country history did not make, named after its most peopled state.
liberate-born = Country born
newborn-republic = Republic of { ART($name) }
newborn-republic-article = the
newborn-unnamed = New country
liberate-leaves = What leaves your country
liberate-people = People
liberate-plants = Plant and farm levels
liberate-fund = Share of the investment fund
liberate-debt = Public debt that goes with it
liberate-debt-stays = none: the debt stays with your treasury
liberate-debt-metropole = The share of the debt that matches the income of the metropole states leaves; a colonial state leaves without debt.
liberate-debt-by-income = The share of the debt that matches the income of every state that leaves, colonies included, leaves with them.
liberate-states = States: { $names }.
liberate-confirm = Free { $name } as an independent country?
liberate-confirm-subject = Free { $name } as your subject?
liberate-final = The new country is born recognized by whoever signs its creation: your country.
liberate-yes = Confirm the liberation
liberate-no = Back
stat-rank-population = #{ $rank } in the world by population
stat-rank-gdp = #{ $rank } economy in the world
stat-difficulty = Difficulty
difficulty-great = Great power
difficulty-major = Regional power
difficulty-minor = Minor country
difficulty-subject = Subject

## Map

map-sea = Sea
map-unowned = Unowned
map-tooltip-province = { $province }, { $country }

## Campaign

game-paused = Paused
game-speed = Speed { $speed }
game-menu = Menu
game-menu-save = Save
game-menu-saved = Campaign saved
game-menu-resume = Resume
game-menu-exit = Exit to main menu
game-unsaved-title = The campaign was not saved
game-unsaved-text = { $error }. Leaving now goes back to the last save that worked.
game-unsaved-late = The save is still being written
game-unsaved-again = Try again
game-unsaved-go = Leave without saving
game-unsaved-stay = Stay in the game

## Top bar

number-short-thousands = { $value }K
number-short-millions = { $value }M
number-short-billions = { $value }B
bar-gdp = GDP
bar-population = Population
bar-quality = Quality of life
bar-literacy = Literacy
bar-life = Life expectancy
bar-urban = Urbanization
bar-unknown = —
bar-years = { $value } years
bar-percent = { $value }%
bar-of-hundred = { $value } of 100
bar-rank = #{ $rank } in the world
bar-gdp-tip = Value of everything the country produces in a year.
bar-gdp-per-capita = Per person: { $value }
bar-population-tip = People living in the metropole. Colonies count apart.
bar-density = Density: { $value } per km²
bar-quality-tip = Geometric mean of income, health and education, from 0 to 100. One weak dimension pulls the whole index down.
bar-quality-income = Income
bar-quality-health = Health
bar-quality-education = Education
bar-quality-missing = Data is missing to compute this country's index.
bar-literacy-tip = Adults (15 and older) who can read and write.
bar-life-tip = Years a newborn would live at today's mortality.
bar-urban-tip = Share of the population living in urban areas.
bar-country-tip = Your country. Click for its summary.
bar-speed-down = Slower
bar-speed-up = Faster
bar-pause = Pause
bar-play = Resume
bar-date-tip = Speed { $speed } of 5. Click to pause or resume.
bar-menu = Menu
source-economy = Sources: Maddison Project 2023 and Our World in Data; own estimates where data is missing.
source-social = Sources: Our World in Data and HYDE; own estimates where data is missing.

## Corner panel

hud-per-capita = GDP per capita
hud-per-capita-tip = GDP divided by population.
hud-density = Density
hud-density-value = { $value }/km²
hud-density-tip = People per km² of territory.
hud-area = Area
hud-area-tip = Territory of the metropole. Colonies count apart.
hud-states = States
hud-states-tip = States of the metropole, the unit of the simulation. Colonies count apart.
hud-subjects = Subjects
hud-subjects-tip = Countries under this one's overlordship: dominions, mandates, protectorates and satellites.
hud-subjects-none = No subjects.
hud-gdp-share = Share of world GDP
hud-gdp-share-tip = Part of everything the world produces that comes from this country.
hud-pop-share = Share of world population
hud-pop-share-tip = Part of humanity living in this country.
hud-rank-quality = Rank in quality of life
hud-rank-population = Rank in population
hud-rank-value = #{ $rank }
hud-due-to = This is due to:
hud-world-total = World total: { $value }
hud-medal-tip = #{ $rank } economy in the world
hud-metropole = Metropole
hud-colonies = Colonies
hud-total = Total
hud-includes-colonies = Colonies included.
country-colonies = Colonies
country-colonies-value = { $population } · { N($states, "state", "states") }
settings-map-relief = Terrain relief on the map
settings-map-ground = Terrain and farmland on the map up close
settings-map-vector = Smooth borders on the map up close
settings-map-vector-hint = Off, the map is lighter on a computer without a graphics card, but it zooms in less and, up close, has no rivers, cities or monuments.
settings-map-quality = Map quality
settings-map-quality-low = Low
settings-map-quality-medium = Medium
settings-map-quality-high = High
settings-map-quality-hint = Low is the lightest and zooms in less. Medium adds hills with volume, shallow water and waves. High also adds furrows, sand and smaller trees up close.
settings-map-water = Moving water on the map up close
settings-map-table = Table around the map when zooming out
settings-map-tilt = Lean the map when zooming in
settings-sound = Sound
settings-volume-master = General volume
settings-volume-effects = Effects
settings-volume-music = Music
settings-volume-tip = From 0 to 100%. Effects and music play within the general volume.
settings-muted = Mute
settings-sound-none = This build of the game has no sound output.
settings-sound-no-music = There is no music in the game yet.
saves-error-load = Could not open the campaign: { $error }
hud-engine = Simulation day { $tick } · state { $hash }

## Simulation figures

unit-scenario = In 2011 international dollars (Maddison Project), those of the 1925 scenario.
unit-live = In dollars at the simulation's base prices: fixed catalogue prices, no inflation. Not to be added to or compared directly with the scenario's 2011 dollars.
source-live = Source: the simulation, read every month.
source-live-gdp-year = { $year } GDP · last full year
source-live-gdp-calibration = GDP calibrated to 1925 until the first full year ends.
hud-gdp-split = Metropole and colonies trade in the same market: its GDP is split between them by people's income, and in the first year as in the scenario.
hud-life-scenario = 1925 value. Life expectancy is not yet simulated.
hud-life-inherited = A country born in the game: that of its states' 1925 owners, weighted by the people of each state.
hud-quality-life-scenario = Health uses 1925 life expectancy, which is not yet simulated.

## Map modes

lens-title = Map mode
lens-political = Political
lens-resources = Resources
lens-climate = Climate
lens-farms = Farming
lens-no-data = Resource and land data are not loaded yet.
legend-deposit = Deposit size
legend-small = Small
legend-large = World class
legend-suitability = Suitability
legend-low = Low
legend-high = High
tip-deposit = { $resource }: deposit of size { $size } of 5
tip-climate = { $climate } climate on { $share } of the land
tip-farm = { $farm }: suitability { $value }
lens-infrastructure = Infra
legend-local = Demand met in the state
legend-unmet = Short
legend-met = Met
tip-local = { $good }: { $share } of demand met
lens-systems = Power systems
legend-systems = Your system
legend-systems-tip = Each colour is a system of your country: the states that lines in service join. There are five colours; with more systems they repeat between those farthest apart.
legend-systems-count = { $systems ->
    [0] No system yet
    [one] { $systems } system in the world
   *[other] { $systems } systems in the world
}
legend-systems-home = { $systems ->
    [0] No system
    [one] { $systems } system
   *[other] { $systems } systems
}
legend-systems-linked = { $linked }/{ $states } joined
legend-systems-full = { $lines ->
    [0] No line at its limit
    [one] { $lines } at its limit
   *[other] { $lines } at their limit
}
legend-systems-works = { $lines } under construction
legend-systems-lacking = { $states } short
legend-systems-alone = Your state, no line
legend-systems-foreign = Another country
legend-systems-short = Short of power
legend-systems-short-tip = The system, or the state without a line, had less than { $share } of its demand met last week.
legend-node-joined = State joined
legend-node-alone = State without a line
legend-line-working = In service
legend-line-working-tip = It takes power from one state to the other, with room to spare.
legend-line-full = At its limit
legend-line-full-tip = In the country: it carried { $share } or more of what it can last week.
legend-line-cut = Cut
legend-line-cut-tip = In the country: a front of the war or a border parts its ends, and no power crosses.
legend-line-going-up = Under construction
legend-line-going-up-tip = Ordered or being built: it carries no power yet.
tip-systems = System of { $name }, { $states } states
tip-systems-short = Short of power: less than { $share } of the demand met
tip-systems-alone = No line in service
tip-systems-use = The system asks for { $demand } GWh/week · it got { $got } ({ $met })
tip-systems-waiting = Factories need another { $waiting } GWh/week to switch methods
tip-node-start = Click: start a line here
tip-node-end = Click: see the line's preview
map-line-preview = Preview
map-short-system =
    System: { $met } met
    { $lack } GWh short
map-short-state =
    { $met } met
    { $lack } GWh short
legend-trade-zone = Trade zone, on the close-up map: the stronger the glow, the more it buys and sells.
tip-trade-zone = Trade zone: { $city } · { $share } of world trade · { $states ->
    [one] { $states } state
   *[other] { $states } states
}
tip-trade-zone-sells = Ships out: { $goods }
tip-trade-zone-buys = Brings in: { $goods }
tip-landmark-year = Completed in { $year }
tip-landmark-ad = Completed in AD { $year }
tip-landmark-bc = Completed around { $year } BC

## Research
bar-research = Research
research-title = Research
research-close = Close
research-points = { $points } points a month
research-goal = Goal
research-set-goal = Set goal
research-swap-goal = Change goal
research-unset-goal = Clear goal
research-queued = Queued
research-after-block = After the block
research-stops-here = The queue stops here
research-now = Now
research-no-goal = No goal: research goes to the cheapest open science today. Click a technology to set it.
research-goal-reached = Goal reached: { $goal }. Research goes to the cheapest open science today.
research-queue-goal = Goal: { $goal }
research-queue-stopped = stopped
research-queue-count = { $n ->
    [one] 1 technology
   *[other] { $n } technologies
}
research-queue-until = blocked ≈ { $year }
research-queue-all = See the whole queue
research-span-months = ≈ { $m ->
    [one] 1 month
   *[other] { $m } months
}
research-span-years = ≈ { $y ->
    [one] 1 year
   *[other] { $y } years
}
research-span = ≈ { $y ->
    [one] 1 year
   *[other] { $y } years
} and { $m ->
    [one] 1 month
   *[other] { $m } months
}
research-span-century = over 100 years
research-queue-rule = Research follows the order of the numbers. What is copied from abroad can shorten the time.
research-queue-rule-stopped = When blocked, research switches to the cheapest open science.
research-queue-step = { $n } · { $name } · { $points } points · { $span }
research-queue-sum = Total: { $points } points · { $span }
research-queue-pace = { $science } of { $points } points a month go to new science.
research-queue-early = The points already include the extra cost of research ahead of its time. It falls every year and ends three years before the prototype: { $list }.
research-queue-early-one = { $name } in { $year }
research-queue-by = by ≈ { $year }
research-queue-year = ≈ { $year }
research-points-to-science = { $points } points to reach science
research-points-until-block = { $points } points to the block
research-before = before: { $goal }
research-undo-tip = Back to { $goal }. Lasts until the month turns.
research-undo = undo
research-needs-programme = Needs nuclear programme
research-needs-programme-short = Needs programme
research-programme-off = Nuclear programme off in this campaign
research-programme-off-short = Programme off
research-queue-blocked = Only a nuclear programme opens: { $list }. The click leads to it, in Government → Defence.
research-queue-blocked-off = This campaign has no nuclear programme, and only one opens: { $list }.
research-locked = Needs other technologies
# The card of the tree: the stage reached and the one under way; "-short" where width is scarce.
tech-card-unknown = Unknown, toward Science
tech-card-unknown-short = Toward Science
tech-card-science = Science, toward Prototype
tech-card-science-short = At Science
tech-card-practice-science = Science, toward Innovation
tech-card-practice-science-short = At Science
tech-card-prototype = Prototype, toward Industrial
tech-card-prototype-short = At Prototype
tech-card-industrial = Industrial, toward Diffused
tech-card-industrial-short = At Industrial
tech-card-innovation = Innovation, toward Diffused
tech-card-innovation-short = At Innovation
tech-card-diffused = Diffused
tech-card-diffused-short = Diffused
tech-card-year = hist. { $year }
research-locked-short = Locked
research-requires = Requires: { $list }
research-unlocks = Unlocks: { $list }
research-unlocks-mines = { $method } in { $n } mines
research-unlocks-many = { $method } in { $n } buildings
research-history = In history: prototype in { $demonstrated } (the year on the card), industry in { $industrialized }
research-history-practice = In history: applied widely from { $industrialized }
research-first-innovation = First applied in this game in { $year }
research-first-industrial = First made at scale in this game in { $year }
research-state-buyer = The state can be the first buyer
research-level = Level { $n } · base ≈ { $cost } points
research-level-short = Level { $n }
research-cost = Level { $n } · base cost of { $cost } points to reach science
research-cost-today = Level { $n } · costs { $cost } points today to reach science
research-cost-turn = In its turn ({ $years }): { $points } points · { $span }
research-as-goal = As the goal: { $takes }
research-cost-early = Costs more before { $year }, { $ahead } years before the prototype ({ $prototype }); without the extra, { $cost } points
research-zoom-in = Zoom in
research-zoom-out = Zoom out
research-fit = Fit
research-fit-hint = Show the whole tree
research-all-fields = All fields
research-fields-tip = Light one field on the tree

# The state's order (tech_orders), beside the tree.
order-title = State order
order-why = The state pays a laboratory to take a technology already understood to the prototype and to industry. The country has one order at a time.
order-close = Close the sheet
order-stage = Stage today
order-share = Money a year (% of GDP)
order-share-tip =
    The share of GDP the state pays a year.
    It comes out of the state's other purchases, the forces' included. What the market does not deliver is not paid for.
order-yearly = Up to { $money } a year, out of the state's other purchases
order-yearly-mean = About { $mean } a year (at most { $money }), out of the state's other purchases
order-priority = National priority
order-priority-tip = The order holds some of the country's researchers: up to { $low } of the research points, or up to { $high } with priority. Other research slows down.
order-without = No order
order-if-cancelled = If cancelled today
order-with = With the order
order-prototype = Prototype
order-industry = Industry
order-sooner = Industry sooner by
order-total = Total cost
order-nothing = Nothing
order-never = No date
order-forecast-tip =
    A forecast with today's GDP, research and purchases. It changes every month.
    No date: it does not get there in the next 75 years.
order-held = Research held
order-held-value = up to { $share } of the points
order-limit-money = Money holds it back: more of it brings the date closer.
order-limit-money-most = Money holds it back, and the order already has the most it may.
order-limit-people = Too few researchers hold it back: more money does not help. National priority holds more of them.
order-limit-people-most = Too few researchers hold it back: neither money nor priority helps. More laboratories and universities train more.
order-to-universities = Build universities
order-limit-time = Only the time of the work holds it back: more money does not help.
order-no-use = The order brings no date closer: the country gets there by itself just as soon.
order-over-purchases = That is more than all the state buys in a year ({ $money }). See the Budget
order-no-room = The nuclear programme already takes all the money the state may put into technology.
order-to-programme = Open the nuclear programme
order-replaces = It takes the place of the order under way ({ $tech }): its progress stays, and the { $spent } spent does not come back.
order-sign = Sign the order
order-change = Change the order
order-cancel = Cancel the order
order-cancel-keeps = Cancelling keeps the progress; the money spent does not come back.
order-toward = Toward: { $stage }
order-since = Since
order-spent = Spent so far
order-needs-science =
    { $n ->
        [one] The state orders only what science already explains. The science of { $tech } is missing.
       *[other] The state orders only what science already explains. { $n } sciences are missing, { $tech } first.
    }
order-set-goal = Research { $tech }
order-goal-set = It is already the research goal.
order-needs-programme = The state orders only what science already explains, and part of that science only the nuclear programme reaches.
order-bomb = Nuclear weapons are not ordered: the nuclear programme makes them.
order-in-programme = The nuclear programme under way already works on this technology.
order-done = The country already makes it at scale: there is nothing to order.
order-done-practice = The whole country already applies it: there is nothing the state could add.
order-school = This practice moves with school enrolment, not with an order.
order-to-schools = Build schools
order-programme-title = Public programme
order-programme-why = The treasury pays for the service that applies this practice to reach more people. The country keeps one programme at a time.
order-programme-priority-tip = The service reaches { $low } more of the people, or { $high } more with priority, which costs three times as much.
order-programme-cost = Cost a year
order-programme-yearly = { $money } · { $share } of GDP
order-programme-reach = Added reach
order-programme-pace = At this month's pace, { $stage }: { $when }.
order-programme-pace-alone = Without the programme, { $stage }: { $when }.
order-programme-sign = Open the programme
order-programme-end = End the programme
order-programme-keeps = Ending it keeps the progress; the money spent does not come back.
order-hint = Click for the state to order it
order-hint-programme = Click to open a public programme
order-hint-later = The state may order it once the science is ready
outliner-order = Order: { $tech }
outliner-order-tip =
    The state ordered { $tech }. Spent so far: { $spent }.
    Click to change the money or cancel.
outliner-programme-tip =
    Public programme: { $tech }. Spent so far: { $spent }.
    Click to change or end it.

## Government window
bar-economy = Economy
gov-tab-budget = Budget
gov-tab-money = Money
gov-tab-laws = Laws
gov-tab-governing = Government

# Each folder's tip: what is in it.
gov-folder-budget = Taxes, spending and balance.
gov-folder-works = What the state builds, and in what order.
gov-folder-money = Central bank, prices, exchange, gold and confidence.
gov-folder-ledger = What the state owes, what it costs and how much more it may borrow.
gov-folder-trade = Tariffs by good and by partner.
gov-folder-laws = Laws in force and proposals.
gov-folder-governing = Legitimacy, interest groups and movements.
gov-folder-forces = Troops, orders and military service.
folder-agendas = Entries open to a decision, treaties and monuments.
folder-economy = Buildings, their methods, states and goods.
folder-research-tip = The technology tree and the goal.
folder-population = Who lives in the country, and how.
gov-close = Close
gov-coming = Not built yet.

## Government (government tab)
# Government folder: who governs, the legitimacy, the interest groups and the movements.
governing-in-laws = Laws › { $name }
governing-regime = Regime
governing-in-agendas = Agendas › Monuments
governing-monuments = Monuments
governing-of-adults = { $value } of adults
governing-vote-tip = Who votes. The more people vote, the more a group's numbers count for its clout; the rest comes from income.
governing-points = { $value } pp
governing-measured = measured on { $date }
governing-legitimacy-tip = Consent to the laws in force. It is measured once a year, on 1 January.
governing-unrest-tip = In this country, the movement for another form of government grows with legitimacy of { $at } or less and unemployment of { $idle } or more among the people it draws.
governing-civil-war = Civil war · legitimacy ≤ { $at } · { $stands }
    and support for a change of regime ≥ { $mark } · now { $now }
governing-civil-war-above = { $gap } pp above
governing-civil-war-reached = at or under the limit
governing-civil-war-support = Civil war · support ≥ { $at }
    { $gap } pp under the limit
governing-civil-war-support-now = Civil war · support ≥ { $at }
    At or over the limit
governing-civil-war-tip = Civil war: it starts when legitimacy is { $at } or less, support for { $movement } is { $mark } or more (now { $now }), the country is not at war and its form of government is not yet { $regime }.
governing-part-base = Base
governing-parts-tip = The parts add to a base of 100%.
governing-part-movements-tip = The sum of the movements in the list. Each 1% of the people in the street takes 3 pp.
governing-part-head-tip = A head of government the game has a name for, in office on the day of the measure, adds 5 pp.
governing-part-monuments-tip = A finished monument adds, and fades over the years.
governing-part-sales = Sale of the state's levels
governing-part-sales-tip = What the groups made of the state's levels sold last year, by the weight of each.
governing-part-strike = Answer to the last strike
governing-part-strike-tip = Giving in to a strike or repressing it costs legitimacy, which comes back over the weeks.
governing-part-ceiling = Ceiling of 100%
governing-part-floor = Floor of 0%
governing-part-since = Changed since the measure
governing-part-since-tip = The movements are counted with the people and the laws of today; the legitimacy is of the day of the measure. The difference counts in the next, on 1 January.
governing-no-head-tip = The game does not have the name of who governs this country at this date yet.
governing-unmeasured = Measured from 1 January on.
governing-force-on = Political clout on { $date }
governing-force-tip = Share of the country's political clout: it comes from how many people the group speaks for and from their income, more from the numbers where more people vote. The bars go from 0 to { $full }.
governing-inside = In government
governing-outside = Out of government
governing-no-effect = Does not count for legitimacy.
governing-no-group = No group.
governing-others = { $n } others · { $value }
governing-movements = Movements
governing-measured-on = Measured on { $date }
governing-taken = Taken from legitimacy
governing-counts-on = { $value } on { $date }
governing-no-movement = No movement with support.
governing-quiet = { $n } others, nobody in the street
governing-wants-independence = A state of their own
governing-wants-revision = The lost lands back
governing-wants-peace = The end of the war
governing-since-label = In office since
governing-historical = historical
governing-adds = Adds to legitimacy
governing-worth = After the ceiling
governing-worth-tip = How far legitimacy would fall without the head of government: the sum passes 100%, and what passes does not count.
governing-adds-from = Adds to legitimacy from { $date }.
governing-leader = Leader
governing-of-people = Share of the people it speaks for
governing-of-income = Share of income it speaks for
governing-weight-tip = The clout of the group is an average of the two shares: the more people vote, the more that of the people counts.
governing-formed = Composition since { $date }
governing-formed-tip = The day the groups in government became these; at the start of the campaign, the day it starts.
governing-balance = Balance of the laws since { $date }
governing-laws-points = { $value } points
governing-balance-tip = Whether the laws changed since the government has had this composition pleased the group, from −100 to +100 points.
governing-wants-most = Wants in place of today's law, in points
governing-rejects-most = Rejects in place of today's law, in points
governing-in-force-now = In force now: { $name }
governing-wants-tip = The sum of what each effect of the change weighs for the group. Over zero it wants the law; under zero it rejects it.
governing-support = Support among those who could join
governing-support-tip = Of the people who could join the movement, the share that backs it.
governing-mobilizes = In the street, of the people
governing-mobilizes-colonies = In the street, of the people of the colonies
governing-mobilized-tip = Share of the people the movement brings to the street: its support among those who could join times how many they are.
governing-costs-nothing = Brings nobody to the street for a law already in force or that cannot be given yet.
governing-proposed = { $more ->
    [0] Law proposed: { $law } · takes effect on { $date }
   *[other] Laws proposed: { $law } and { $more } more · take effect on { $date }
}
governing-open-laws = Open in Laws

## Laws (government tab)
laws-missing = The law data was not found.
laws-not-held = Does not apply: no colonies
laws-in-force = In force
laws-targeted = Targeted
laws-source = 1925 legal sources
laws-col-scope = Reach
laws-indifferent = { $n ->
    [one] 1 indifferent group
   *[other] { $n } indifferent groups
 }
laws-propose = Propose law · takes effect on { $date }
laws-propose-not-held = Holds only in colonies, and the country has none.
laws-no-way-back = Research missing to return to the law in force: { $tech }, stage { $stage }.
laws-changes = What changes
laws-changes-from = Against the law in force, { $law }:
laws-changes-part = { $over }: { $part }
laws-changes-cap = Ceiling, { $part } class
laws-changes-none = Effects unchanged
laws-stances = Interest groups
laws-stances-hint = The bar measures the clout of the group in the country and points to the side it takes on the law in force. The stance, in points, adds up what each effect of the law weighs for the group: the weight it gives the effect times the difference between this law and no law.
laws-stances-hint-change = The bar measures the clout of the group in the country and points to the law it prefers. The stance, in points, adds up what each effect of the change weighs for the group: the weight it gives the effect times how much the effect moves, with every law in force counted.
laws-value-cap = { $value }%
laws-value-no-cap = no ceiling
laws-value-share = { $value }%
laws-value-multiplier = ×{ $value }
laws-pending = Proposed
laws-history = Changes in the campaign
laws-history-line = { $date }: { $from } → { $to } ({ $by })
laws-by-command = by the government
laws-by-groups = by the interest groups
laws-by-programme = by the programme of the government
laws-by-movement = by the { $movement } movement
laws-by-led = by the { $movement } movement, led by { $name }
laws-effects-inert = A new law acts on the economy as soon as it is in force.
laws-proposed = Proposed · takes effect on { $date }
laws-stances-none = No group prefers one of the two laws.
laws-col-clout = clout
laws-sides-lose = Prefer the current law
laws-sides-even = indifferent
laws-sides-gain = Prefer the proposal
laws-sides-tip = Share of the country's political clout in the groups that prefer the law in force, in the indifferent ones and in those that prefer the proposal. For now the groups' stances neither stop the law nor move the legitimacy.
laws-changes-all = { $effect }, every law counted
laws-points-tip = pp are percentage points: the difference between two percentages.
laws-change-points = { $value } ({ $change } pp)
laws-change-times = { $value } ({ $change })
laws-change-from = { $value } (today { $from })
laws-movement-tip = { $movement } asks for: { $law }. Backed by { $value } of the people who could join.
laws-holds-in = Applies in: { $where }
laws-in-metropole = metropole
laws-in-targeted = communities the law targets
laws-in-colonies = colonies
laws-over-tax-cap = Tax ceiling, by class
laws-under-lower = lower
laws-under-middle = middle
laws-under-upper = upper
laws-over-enrolment = Enrolment targets
laws-under-primary = primary
laws-under-secondary = secondary
laws-under-tertiary = higher
laws-over-state-share = State share
laws-under-investment = investment
laws-under-research = research
laws-over-migration = Migration
laws-under-within = within the state
laws-under-between = between states
laws-propose-shut = Propose law
laws-needs = Needs research: { $tech } →
laws-needs-stage = Stage the law asks for: { $stage }.
laws-asked = asked for by a movement · { $value }
laws-own = { $effect }, this law
laws-own-tip = The number is of this law alone; other laws in force move the same effect.
laws-unread = { $effect } *
laws-unread-tip = * Counts for the groups and movements; no effect on the economy yet.
laws-stance-against = against
laws-stance-for = in favour
laws-stance-line = Stance: { $value }
laws-stances-none-in-force = No group takes a stance on this law.
laws-tax-rates = Tax rates: Budget →
laws-over-state-firms = State firms
laws-under-ownership = ownership
laws-under-profit = profit to treasury
laws-short-foreign = Foreign capital
laws-short-research = Research priority
laws-short-hospitals = State in hospitals
laws-short-schools = State in schooling
laws-short-church = Church
laws-short-rent = Land rent
laws-short-frontier = Frontier access
laws-short-bargaining = Union bargaining
laws-army-size = Land army in peace
laws-army-target = The law's target
laws-army-later = In { $januaries } Januaries
laws-army-note = Reckoned with today's men of service age and months of service.
laws-army-budget = Today's budget pays for { $men } men; the army does not grow past that.

cmd-system-pick-find = Find a country by name
    .short = Find country
pick-find = Find a country

## Choosing a country by name (keyboard)
find-country = Choose a country by name…
find-country-cancel = Cancel
find-country-change = change
cmd-window-scroll-down = Scroll the window down
    .short = Scroll ↓
cmd-window-scroll-up = Scroll the window up
    .short = Scroll ↑

country-of = { ART($name) }

# The objects on the table around the map.
desk-telegram = Telegram
desk-folder-1 = Debt
desk-folder-2 = War
desk-folder-3 = Treaties
# What a click on each object opens or does.
desk-due = Agendas: due { $date }
desk-proposal = Proposal from { ART($name) }
desk-call = Call from { ART($name) }
desk-demand = Demand from { ART($name) }
desk-bill = Laws: bill under way
desk-pen = Draw on the map
desk-sound-off = Turn the sound off
desk-sound-on = Turn the sound on

## What each effect measures

law-effect-base-migration_within_state = Share of the moves there would be without restrictions.
law-effect-base-migration_between_states = Share of the moves there would be without restrictions.
law-effect-base-tax_cap_lower = Largest share of the lower class's income that taxes may take.
law-effect-base-tax_cap_middle = Largest share of the middle class's income that taxes may take.
law-effect-base-tax_cap_upper = Largest share of the upper class's income that taxes may take.
law-effect-base-tax_collection = Share of the tax assessed that reaches the treasury.
law-effect-base-health_state_share = Share of the cost of hospital care paid by the treasury.
law-effect-base-education_state_share = Share of the cost of schooling paid by the treasury.
law-effect-base-school_enrolment_target = Share of the children of primary school age.
law-effect-base-secondary_enrolment_target = Share of those aged 15 to 19.
law-effect-base-tertiary_enrolment_target = Share of those aged 20 to 24.
law-effect-base-landowner_rent = Landowners' part of farm income; 1 is that of the free tenancy of 1925.
law-effect-base-medicine_subsidy = Share of the price of medicines paid by the state. For now it only counts for the groups' stances and the movements.
law-effect-base-pension = Share of the average wage. For now it only counts for the groups' stances and the movements.
law-effect-base-unemployment_benefit = Share of the average wage. For now it only counts for the groups' stances and the movements.
law-effect-base-wage_floor = Share of the average wage. For now it only counts for the groups' stances and the movements.
law-effect-base-union_bargaining = Weight of the unions in setting wages. For now it only counts for the groups' stances and the movements.
law-effect-base-working_hours = Hours worked; 1 is the average of 1925. For now it only counts for the groups' stances and the movements.
law-effect-base-child_labour = Share of the children aged 10 to 14 at work. For now it only counts for the groups' stances and the movements.
law-effect-base-unfree_labour = Share of the labour that is not free: serfdom, slavery and corvée. For now it only counts for the groups' stances and the movements.
law-effect-base-state_ownership = Share of the existing industry owned by the state.
law-effect-base-state_investment_share = Share of new investment made by the state. Half of this share of the state firms' profit goes back to works instead of the treasury.
law-effect-base-state_profit_to_treasury = Share of the profit of state firms that goes to the treasury.
law-effect-base-tariff = Share of the value of imports.
law-effect-base-foreign_investment = Pull of foreign capital; 1 is without restrictions.
law-effect-base-immigration = Share of those who want to enter; 1 is without restrictions.
law-effect-base-emigration = Share of those who want to leave; 1 is without restrictions.
law-effect-base-discrimination = In the colonies, share of the revenue spent on the colonizers instead of the natives. In the metropole, cut in the wages of the targeted communities, which for now only counts for the stances of the groups and the movements.
law-effect-base-segregation = Share of the jobs closed to the communities the law targets. For now it only counts for the groups' stances and the movements.
law-effect-base-assimilation = Speed of assimilation; 1 is the pace without the law.
law-effect-base-franchise = Share of the adults whose vote can change the government.
law-effect-base-repression = How hard the state puts down movements and strikes, from 0 to 100%.
law-effect-base-church_privilege = Legal privilege and public money of the established religion, from −100% to 100%; negative is restriction. In the colonies it keeps the religious schools.
law-effect-base-corruption = Share of the budget lost to graft. For now it only counts for the groups' stances and the movements.
law-effect-base-censorship = Share of what is printed and broadcast that the state vets. It slows the movements and the change of support for a war.
law-effect-base-state_media = Share of the media owned by the state.
law-effect-base-conscription = Share of the class that comes of service age each year. Up to 2%, volunteers only.
law-effect-base-colonial_tribute = Share of colonial revenue sent to the metropole.
law-effect-base-colonial_self_rule = Share of the colonial offices held by the colonized.
law-effect-base-frontier_access = Share of the land pioneers clear that they may keep; 1 is public land open to settlement.
law-effect-base-research_state_share = Share of the spending on research paid by the treasury. It is who pays; how much the state wants to spend is the research priority.
law-effect-base-research_priority = How much the state wants to spend on research above the usual 1% of revenue. It is the size of the spending; who pays is the state share of research.
law-effect-base-deposit_insurance = Share of bank deposits insured by the state.
tip-node-line = There is a line between the two already. Click: see it
legend-line-full-abroad = At its limit, abroad
tip-node-crowded = Click: come closer to choose between { $a } and { $b }
tip-systems-own = This state asks for { $demand } GWh/week · it got { $got } ({ $met })
tip-systems-own-waiting = Its factories wait for { $waiting } GWh/week more
tip-systems-use-alone = Asks for { $demand } GWh/week · it got { $got } ({ $met })
tip-systems-waiting-all = In the system, factories wait for { $waiting } GWh/week more
legend-line-full-abroad-tip = It carried { $share } or more of what it can last week.
map-system-name = System of { $name }

## Opening a campaign

loading-data = Reading the data
loading-data-done = Data read
loading-data-next = Read the data
loading-world = Building the world
loading-world-done = World built
loading-world-next = Build the world
loading-month = Working out the first month
loading-month-done = First month worked out
loading-month-next = Work out the first month
loading-save = Opening the saved world
loading-save-done = Saved world opened
loading-save-next = Open the saved world
loading-figures = Working out the first figures
loading-figures-done = First figures done
loading-figures-next = Work out the first figures
loading-file = Saving the campaign
loading-file-done = Campaign saved
loading-file-next = Save the campaign
loading-stopped = the loading stopped halfway
loading-new = New campaign: { $name }
loading-continue = Continuing { $name }
loading-back = Going back to the point: { $name }
loading-point-damaged = the restore point is damaged. The campaign stays as it was
loading-point-newer = the restore point is from a newer version of the game. The campaign stays as it was
loading-time = Loading for { $seconds } s
