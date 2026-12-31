# Armed forces (phase 5, slice A).

gov-tab-forces = Defence
defence-ministry = Ministry of Defence
defence-signs-clout = The military: { $share } of political weight
defence-signs-revision = Support for revisionism: { $share }
defence-signs-goods = Military share of state purchases: fixed at { $share }
defence-signs-reported = Reported: { $reported } · { $callable } can still be called
defence-signs-reported-all = Reported: { $reported } · whole reserve called up
defence-signs-tip = What weighs for arms in the government. The military share of state purchases shows only when you fix it, in the Budget.
defence-page-strength = Strength
defence-page-contingents = Contingents
defence-page-people = Personnel
defence-page-supplies = Supplies
defence-page-doctrine = Doctrine and models
defence-page-nuclear = Nuclear programme
defence-doctrine-none = No doctrine or model in force.
defence-gauge-men = In service
defence-gauge-men-tip = Men in uniform in the whole country, in every force. Those of orders still to be delivered are left out.
defence-gauge-forming = { $men } forming
defence-gauge-reserve = Trained reserve
defence-gauge-reserve-tip = Men at home who have served. Click to see the classes and how many can be called.
defence-reserve-classes = { N($n, "year class", "year classes") }
defence-reserve-class = Year class of { $year }
defence-reserve-older = Year classes up to { $year }
defence-reserve-training = Training: { $share }
defence-reserve-callable = Can be called now
defence-reserve-every = All
defence-reserve-ceiling = The ceiling of the call-up is { $top } men in uniform; the rest of the reserve stays at home.
defence-reserve-kit = With equipment in the depot
defence-reserve-lacks = What the depot lacks ›
defence-reserve-ready = Time to call up
defence-reserve-weeks = { $weeks ->
    [one] { $weeks } week
   *[other] { $weeks } weeks
}
defence-reserve-all = All year classes ›
defence-reserve-mobilize = Mobilize, in Agendas ›
defence-reserve-mobilization = Mobilization, in Agendas ›
defence-reserve-level = Level of mobilization ›
defence-reserve-none-left = There is no reservist to call.
defence-reserve-at-ceiling = The call-up is already at its ceiling.
defence-gauge-equipment = Equipment
defence-gauge-equipment-tip = The country’s equipment: what the troops have over what they need, averaged by men. The line below is the type furthest short, or how many are under 80%. Click to go to the worst.
defence-gauge-training = Training
defence-gauge-training-tip = The country’s training, averaged by men. The line below is the least trained type, or how many are under 80%. Click to go to the worst.
defence-gauge-worst = { $unit } · { $share } ›
defence-gauge-worst-short = worst { $share } ›
defence-gauge-short-types = { $n } types under { $limit } · { $men } men ›
defence-gauge-short-few = { $n } types · { $men } men ›
defence-gauge-ammunition = Ammunition
defence-gauge-ammunition-tip = Weeks of combat the depot covers, on top of what the market delivers. The line below is the share of the front’s demand both cover.
defence-gauge-weeks = { $weeks } wk
defence-gauge-front = { $share } before transport
defence-gauge-reservists = Reservists
defence-gauge-war-only = only at war
defence-gauge-kit-all = all without arms
defence-gauge-kit-some = { $men } without arms
defence-gauge-kit-pace = equips { $men } per week
defence-gauge-kit-good = { $good } { $men } per week
defence-gauge-kit-falls = { $good } down { $men } per week
defence-gauge-kit-tip = Reservists the depot cannot equip yet: they cannot be called up. The pace is that of the item furthest short.
defence-gauge-depot = Depot
defence-gauge-depot-tip = War reserve of equipment and ammunition, at this week’s prices.
defence-gauge-goods = Purchases per year
defence-gauge-goods-tip = What the state asks of the market for the forces in equipment, supplies and ammunition: this week’s pace for a year. The market may deliver less. The GDP is last year’s; in a country with colonies it counts theirs too.
defence-gauge-goods-week = { $week }/wk
defence-gauge-goods-colonies = with the colonies · { $week }/wk
defence-gauge-goods-colonies-short = with the colonies
defence-gauge-level = Mobilization
defence-gauge-level-tip = Level in force and reservists in uniform.
defence-gauge-called = { $men } called up
defence-gauge-support = War support
defence-gauge-support-tip = The people’s support this week, in the war where it is lowest.
defence-gauge-falls = { $weeks ->
    [one] government falls in { $weeks } wk
   *[other] government falls in { $weeks } wk
}
defence-gauge-tends = tends to { $target }
defence-alarm-share = In red: the types under { $limit } of what they should have add up to 1% of the men or more.
defence-alarm-weeks = In red: under { $weeks } weeks of combat.
defence-alarm-kit = In red: equipment is short for over { $limit } of the reserve.
defence-alarm-support = In red: under { $limit }, the government may fall.
forces-none = No armed forces loaded.
defence-filter-all = All
defence-order = + New forces
defence-generation = Gen. { $n }
defence-col-units = Units
defence-worst = worst { $share }
defence-standard = standard { $share }
defence-said-men = { $men } men
defence-subtotal = Subtotal: { $domain }
defence-total = National total
defence-conscripts = of whom doing military service
defence-conscripts-tip = Conscripts of the peacetime army at home. They are already in the total.
defence-forming = In formation
defence-forming-out = not in the total
defence-forming-tip = Men of the orders still to be delivered. They are not in the total. Click to see the queue.
defence-mark-tip = Click to mark these troops and disband some of them.
defence-mark-first = Mark the types to disband in the table.
defence-disband-marked = { $n ->
    [one] Disband… · { $n } type marked
   *[other] Disband… · { $n } types marked
}
defence-disband-all = All { $most }
defence-to-orders = New forces ›
defence-goods-total = Total
defence-goods-week = Purchases per year
defence-goods-met = { $share } met
defence-goods-good = Good
defence-goods = Depot and purchases
defence-disband-depot-one = Back to the depot, in { $good }
defence-disband-back-never = only by a new order
defence-disband-back-volunteers = no (volunteer army)
defence-disband-back-year = up to { $men } per year, in January
defence-disband-back-january = in January
defence-disband-back = Replacement
defence-disband-back-ships = Ships
defence-disband-back-aircraft = Aircraft
defence-disband-back-ships-aircraft = Ships and aircraft
defence-disband-back-rest = The others
defence-disband-leave = Leave the service
defence-disband-leave-none = { $men } men · none join the reserve
defence-disband-leave-reserve = { $men } men · { $reserve } join the reserve
defence-disband-leave-tip = Only the men of land troops raised by order join the reserve, with the training they had. The others go home.
defence-disband-yes = { $n ->
    [one] Disband { $units } unit · { $men } men
   *[other] Disband { $units } units · { $men } men
}
defence-disband-of-units = { $n ->
    [one] of { $most } unit
   *[other] of { $most } units
}
defence-disband-row-men = { $n ->
    [one] { $men } man leaves
   *[other] { $men } men leave
}
defence-disband-marked-short = Disband… · { $n }
defence-marked-in = { $n ->
    [one] { $n } marked
   *[other] { $n } marked
}
defence-marked-out-tip = Marked types the filter hides. They will be disbanded too. Click to see them.
defence-marked-out = { $n } outside the filter ›
defence-marked-out-one = 1 outside the filter · { $unit } ›
defence-lack-tip = It is furthest short of { $good }: { $value }. It is made good first from the depot, then from the market, which last week met { $share } of the demand for that good.
defence-lack-tip-unasked = It is furthest short of { $good }: { $value }. It is made good first from the depot, then from the market, where no one asked for that good last week.
defence-lack-market = lacks { $good } · market met { $share } of demand
defence-lack = lacks { $good }
defence-gauge-goods-gdp = { $share } of GDP
defence-gauge-men-country = National strength
defence-none-land = No land forces in service.
defence-none-sea = No ships in service.
defence-none-air = No aircraft in service.
defence-none-strategic = No strategic forces in service.
forces-basis = The state replaces equipment little by little. In peace, the money left over modernizes part of the troops every week, and the rest stocks the depot. Units short of equipment draw on the depot first. Training rises every week until it is complete.
forces-reading-month = Monthly reading · { $month } { $year }
forces-reading-week = week of { $date }
forces-men-home = Land, at home
forces-men-raised = Land, raised by order
forces-men-colonial = Land, in the colonies
forces-men-called = Reservists called up
forces-men-sea = Navy
forces-men-air = Air force
forces-men-strategic = Strategic forces
forces-share = Peacetime strength · % of service-age men
forces-came-from-tip = The count is settled on the 1st. Anyone called up or discharged since then enters at the next one, so the total may not match the strip.
forces-peace = At peace · reserves not mobilized
forces-war-unmobilized = At war · reserves not mobilized
forces-war = At war
forces-peace-mobilized = At peace · reserves mobilized
forces-col-unit = Origin / type
forces-col-men = Men
forces-col-equipment = Equipment
forces-col-training = Training
forces-called-up = { $unit } (reservists)
levels-title = Level of mobilization
levels-col-level = Level
levels-col-men = Reservists, up to
levels-col-power = Land power
levels-col-cost = Cost per year (estimate)
levels-col-cap = Military spending ceiling
levels-name-0 = 0. Only the army in service
levels-name-1 = 1. Partial
levels-name-2 = 2. Broad
levels-name-3 = 3. General
levels-now = { $level } (in force)
levels-cap = up to { $share } of GDP
levels-cap-peace = as in peace
levels-note = Men from today's reserve; they report over weeks and leave work. The cost is an estimate, that of equipped infantry: it counts pay, consumption and wear and leaves out combat ammunition. When money is short, the treasury pays less and the army gets less.
levels-note-power = Land power compares each level with the army in service, which counts as 100%. It counts only the equipment the units and the depot hold today: without it, more men add almost no power.
levels-capped = The ceiling of the call-up cuts the count: the higher levels call no more men than it allows.
levels-no-reserve = There is no reservist to call up: no level puts more men in uniform now. The level stands for whoever enters the reserve later.
levels-slack = More reservists are under arms than the level asks for, but nobody goes home: the return starts only when they pass it by more than a tenth.
levels-down = The reservists above the level go back home and to work the following week.
levels-down-parts = { $parts ->
    [one] The reservists above the level go back home and to work in { $parts } monthly batch.
   *[other] The reservists above the level go back home and to work in { $parts } monthly batches.
}
levels-suspends = At this level the peace army stops: the yearly class of recruits, the size in peace, the modernization and the new ships and aircraft.
levels-colonial = In a colonial war, more reservists in uniform tire the people faster.
levels-no-deficit = At level 0, the Treasury folder does not open the deficit cap of a war.
levels-confirm = Move to level { $level }
levels-sent = Order given: it takes effect as soon as time runs.
forces-umbrella-title = Nuclear umbrella
forces-umbrella = { ART($country, caps: 1) } defends you by agreement and has a tested weapon: in the balance of deterrence, its arsenal counts on your side.
forces-umbrella-ai = Under an umbrella, the AI opens no nuclear programme and does not test the weapon.
forces-disband = Disband…
forces-disband-count-tip = Units to disband: 1,000 men on land, one ship, one aircraft, one weapon
forces-disband-depot = Back to the depot
forces-disband-good = { $good } { $value }
forces-disband-no-goods = nothing, no equipment
forces-disband-note-peace = The peace army comes back to its size in peace in January: disbanding now eases the budget until then. To be smaller for good, change the military service law.
forces-by-class = Land, at home, in peacetime
forces-by-class-here = Strength today
forces-by-class-target = The law's target
forces-by-class-age = Men per year of age
forces-by-class-months = Service
forces-by-class-months-value = { N($months, "month", "months") }
forces-by-class-there = It is already at the law's size.
forces-by-class-next = Next January
forces-by-class-next-value = { $next } ({ $change })
forces-by-class-later = In { $januaries } Januaries
forces-by-class-chart = Today and after each of the next { $januaries } Januaries, with today's men of service age and law. The dashed line is the law's target.
forces-by-class-room = Places to grow each January
forces-by-class-stuck = Next January does not change the size: the class that leaves takes the whole intake.
forces-by-class-refill = A January brings in only the share of the class the law takes. The places to grow are those left after replacing the class that leaves.
forces-by-class-budget = The budget pays for no more.
forces-budget = Budget ceiling, on land
forces-budget-pays = Men the budget pays for
forces-budget-pays-value = { $afford } ({ $share } of GDP)
forces-budget-cost = A man's pay and upkeep, per year
forces-budget-army = Cost of today's army, per year
forces-budget-army-value = { $cost } ({ $share } of GDP)
forces-budget-step = Most a January cuts
forces-budget-over = Over the ceiling: next January cuts the army to { $next } men.
forces-budget-note = The cut is part of the men whose term ends; the rest get a successor.
forces-pay = Pay of the men called
forces-pay-conscript = Conscripts
forces-pay-called = Reservists called up
forces-pay-value = { $share } of a soldier's wage ({ $men } men)
forces-pay-family = A man called up earns the conscript's pay ({ $pay }) and an allowance for his family ({ $family }).
forces-pay-note = Volunteers and the cadre earn the full wage. The pay rises with the country's income; the army feeds and clothes the conscripts and the men called up.
forces-room = Ceiling of the call-up
forces-room-uniform = Men in uniform
forces-room-value = { $uniform } of { $top }
forces-room-work = Of { $of_age } men aged 18 to 45 at home, { $work } stay at work: mines, railways, factories and farms.
forces-room-full = New call-ups only replace losses. The other { $reserve } reservists stay in civilian work.
forces-ammo = The front's ammunition
forces-ammo-available = Available to the front, before transport
forces-ammo-market = The market met
forces-ammo-market-value = { $share } of the demand
forces-ammo-left = The depot covers what is missing for
forces-ammo-alone = On the depot alone, the front fights for
forces-ammo-weeks = { N($weeks, "week", "weeks") }
forces-ammo-rationed = Ammunition rationed. The market and the depot cover { $share } of the order, before transport. Less than a week of combat is left in the depot.
forces-ammo-empty = No ammunition in the depot: the front gets only what the market delivers, { $share } of what it asked for.
forces-ammo-note = Last week's pace including call-ups. The route may deliver less.
forces-ammo-fronts = See the fronts ›
forces-depot-cap = Depot against its ceiling
forces-depot-cap-value = { $held } of { $top }
forces-depot-cap-weeks = { $held } of { N($top, "week", "weeks") } of combat
forces-depot-cap-unused = { $held }, no formation uses it
forces-depot-unspent = Unspent at the ceiling
forces-depot-unspent-value = { $unspent } of { $left } per week
forces-depot-cap-note = At the ceiling the state stops buying the good for the depot, and the money stays in the Treasury. The ceiling follows the standing formations, without the called-up men; the one for ammunition also counts the called-up men and the reservists a mobilization would call today.
forces-depot-week = ({ $week } per week)
forces-depot-week-top = ({ $week } per week, ceiling in { N($weeks, "week", "weeks") })
forces-depot-week-full = (at the ceiling)
forces-depot-week-note = A week: what is bought for the depot less the wear and what the formations lack. Left out: the reservists a mobilization equips and the ammunition of the front.
forces-depot-cap-over = What is above the ceiling does not vanish: it leaves by wear and by the formations' use.
forces-came-from = Men in uniform, by the trade they left
forces-came-from-share = { $share } with no recorded trade
forces-came-from-settled = As of { $date }.
forces-came-from-unsettled = Initial figures. Call-ups and discharges count from the first of next month.
forces-came-from-unrecorded = No recorded trade
forces-came-from-colonies = In the colonies
forces-came-from-note = In brackets, the share of each trade at home that is in uniform. Discharged, each goes back to the trade they left.
forces-came-from-unrecorded-note = Those with no recorded trade were soldiers before the count began; discharged, they spread over the trades of their state.
forces-came-from-colonies-by-trade = Men of the colonies in uniform, by the trade they left
forces-came-from-colonies-note = In brackets, the share of each trade in the colonies that is in uniform. Each state's panel shows its own.
forces-kit-short = The reserve reports only as far as the depot equips it: today there are arms for { $equipped } of the { $reserve } reservists. The rest wait for the depot to fill.
forces-kit-good-still = equips { $men } reservists · no change
forces-kit-good-grows = equips { $men } reservists · up { $week } per week
forces-kit-good-falls = equips { $men } reservists · down { $week } per week
forces-kit-enough = The depot equips { $equipped } reservists as infantry: enough for the whole reserve ({ $reserve }).
forces-kit-none-needed = The infantry needs no equipment: the reserve reports without waiting for the depot.
forces-disband-note-peace-refill = The army in peace comes back to its size in peace slowly: each January brings in only the share of the class the law takes, after the class that leaves. Disbanding now eases the budget, but the army takes years to come back. To stay smaller for good, change the law of military service.
forces-disband-note-service = Only the peacetime army at home makes itself up again. The other troops, ships, aircraft and weapons come back only by a new order, which takes months.
forces-disband-waiting = Disband sent; the table updates next week.
forces-disband-yes = Disband
forces-disband-no = Keep
forces-domain-land = Land
forces-domain-sea = Sea
forces-domain-air = Air
forces-domain-strategic = Strategic

journal-group-forces = Armed forces
journal-forces-title = Armed forces in peace
journal-forces-mobilizing-title = Mobilization under way
journal-forces-cause = The army in peace follows the men of service age and the conscription law. Mobilizing calls up the reserve, which reports over { N($weeks, "week", "weeks") } and leaves work.
journal-force-in-service = Men in service
journal-force-reserve = Reserve still at home
journal-force-reported = Reservists reported
journal-forces-returning-title = Reservists going home
journal-forces-level = { $called } under arms; the level keeps { $keeps }
journal-forces-progress = { $reported } of { $total } reported
journal-open-forces = Open the forces
journal-decision = Decision
journal-mobilize = Mobilize the reserve…
journal-mobilize-confirm = Confirm the mobilization
journal-mobilize-explain = The reserve leaves work and reports little by little; output feels the loss. A restore point is saved first.
journal-mobilize-no-reserve = There is no reservist at home: mobilizing now calls no one. The order stands, and whoever enters the reserve later is called up.
journal-mobilize-where = The level of mobilization is chosen in the Government's Defence, under Level of mobilization.
journal-demobilize = Send the reserve home…
journal-demobilize-confirm = Confirm the demobilization
journal-demobilize-explain = The reservists go back home and to work.
journal-decision-cancel = Cancel

unit-irregular = Militia and guerrillas
unit-garrison = Garrison
unit-infantry = Infantry
unit-light_infantry = Light infantry
unit-cavalry = Cavalry
unit-artillery = Artillery
unit-engineers = Engineers
unit-anti_air = Anti-aircraft
unit-armor = Armour
unit-mechanized = Motorized and mechanized
unit-airborne = Airborne
unit-battleship = Battleships
unit-carrier = Aircraft carriers
unit-cruiser = Cruisers
unit-destroyer = Destroyers
unit-submarine = Submarines
unit-escort = Escorts
unit-coastal = Coastal defence
unit-mine_warfare = Mine warfare
unit-transport = Transports
unit-fighter = Fighters
unit-attack = Attack and tactical bombers
unit-strategic_bomber = Strategic bombers
unit-patrol = Reconnaissance and patrol
unit-air_transport = Air transport
unit-naval_aviation = Naval aviation
unit-helicopter = Helicopters
unit-drone = Drones
unit-ballistic_missile = Ballistic missiles
unit-missile_submarine = Missile submarines
unit-nuclear_warhead = Nuclear warheads
unit-satellite = Satellites
unit-missile_defense = Missile defence

# New forces, in the Defence folder: the catalogue, the sheet of a type and the queue.
orders-new = New forces
orders-queue = Under way
orders-queue-open = See the whole queue ›
orders-queue-close = Hide queue
orders-count-stalled = { $n } stalled
orders-count-no-maker = { $n ->
    [one] 1 waits for a maker
   *[other] { $n } wait for a maker
}
orders-col-type = Type
orders-col-order = Order
orders-col-progress = Progress
orders-col-expected = Expected delivery
orders-col-undated = Delivery · no forecast
orders-ordinal = { $n ->
    [1] 1st
    [2] 2nd
    [3] 3rd
   *[other] { $n }th
}
orders-unit-land = a thousand men
orders-unit-sea = one ship
orders-unit-air = one aircraft
orders-to-research = { $n ->
    [one] 1 type to research
   *[other] { $n } types to research
}
orders-research = Research ›
orders-lacks = Needs: { $techs }
orders-barred = The treaty’s cap: { $cap }
orders-unknown = No country makes this equipment yet.
orders-room-tip = What the week’s military budget leaves once the standing forces are supplied.
orders-rule = Orders are paid in queue order, after keeping the existing forces supplied; when the military budget is not enough, they wait.
orders-room = Left of this week’s budget
orders-room-none = { $room } · joins the queue and waits
orders-no-room = This week’s military budget goes all to keeping the existing forces. The order joins the queue and starts when there is room left.
orders-threat = Automatic purchases
orders-threat-on = on
orders-threat-off = off
orders-threat-suspended = suspended by the mobilization
orders-threat-detail-on = In January the government orders ships and aircraft with { $share } of the year's room, as the AI does. The room over the needs is { $room } of GDP a year; over the peace ceiling of { $cap } of GDP, it gives a threat ratio of { $ratio }. At a full ratio the order is { $full } of the room.
orders-threat-detail-off = Ships and aircraft only by your own orders. On, in January the government would order { $share } of the year's room: the room over the needs is { $room } of GDP a year, a threat ratio of { $ratio } over the peace ceiling of { $cap }; at a full ratio, { $full }.
orders-threat-mobilized = Mobilized, the government does not order by the threat.
orders-threat-start = Turn on the automatic purchases by the threat
orders-threat-stop = Turn off the automatic purchases by the threat
orders-none = No order under way.
orders-delivered = { $done } of { $ordered } delivered · { $share } of the remainder built
orders-reported = { $done } of { $ordered } reported
orders-raising = Their training comes after they report.
orders-waits-maker = Waits for a maker
orders-waiting = { $n ->
    [one] Stalled for 1 week for want of budget
   *[other] Stalled for { $n } weeks for want of budget
}
orders-waiting-why = The military ceiling goes all to keeping and supplying the forces. The order moves when there is room left, or if the ceiling rises in the state's purchases.
orders-waiting-war = The military ceiling goes all to keeping and supplying the forces (at war, the ammunition of combat). The order moves when there is room left, or if the ceiling rises in the state's purchases.
orders-no-forecast-short = no forecast
orders-no-maker-short = No maker
orders-abroad = Bought abroad: { $makers }{ $more ->
    [0] {""}
    [one] {" "}and one more country
   *[other] {" "}and { $more } more countries
}
orders-bought = bought abroad
orders-colonial = colonial
orders-no-maker = No maker: the country does not make this equipment, and no one it trades with sells it (an embargo, a war, or a technology no one makes).
orders-cancel = Cancel
orders-cancel-land = The men who have reported stay; the others are not called up.
orders-cancel-sea = What was built goes to the depot. No men were called up: the crew only joins when the ship is ready.
orders-cancel-air = Those delivered stay. What was built and not delivered goes to the depot; the men only join on delivery.
orders-cancel-yes = Cancel the order
orders-cancel-all = Cancel the { $n } orders
orders-cancel-last = Only the last
orders-together = { $n } equal orders
orders-keep = Keep it
orders-nothing = Nothing to order yet.
orders-count-land = Thousands of men
orders-count-air = Aircraft
orders-count-escort = Escort ships
orders-count-coastal = Coastal ships
orders-count-mine_warfare = Mine warfare ships
orders-count-transport = Transport ships
orders-count-missile_defense = Missile defence batteries
orders-count-tip = How many to order: each is 1,000 men on land, one ship, one aircraft or one weapon
orders-amount-men = { $men } men
orders-amount-ships = { $count ->
    [one] { $n } ship
   *[other] { $n } ships
}
orders-amount-aircraft = { $count ->
    [one] { $n } aircraft
   *[other] { $n } aircraft
}
orders-amount-weapons = { $count ->
    [one] { $n } weapon
   *[other] { $n } weapons
}
orders-amount-battleship = { $count ->
    [one] { $n } battleship
   *[other] { $n } battleships
}
orders-amount-carrier = { $count ->
    [one] { $n } aircraft carrier
   *[other] { $n } aircraft carriers
}
orders-amount-cruiser = { $count ->
    [one] { $n } cruiser
   *[other] { $n } cruisers
}
orders-amount-destroyer = { $count ->
    [one] { $n } destroyer
   *[other] { $n } destroyers
}
orders-amount-submarine = { $count ->
    [one] { $n } submarine
   *[other] { $n } submarines
}
orders-amount-escort = { $count ->
    [one] { $n } escort ship
   *[other] { $n } escort ships
}
orders-amount-coastal = { $count ->
    [one] { $n } coastal ship
   *[other] { $n } coastal ships
}
orders-amount-mine_warfare = { $count ->
    [one] { $n } mine warfare ship
   *[other] { $n } mine warfare ships
}
orders-amount-transport = { $count ->
    [one] { $n } transport ship
   *[other] { $n } transport ships
}
orders-amount-helicopter = { $count ->
    [one] { $n } helicopter
   *[other] { $n } helicopters
}
orders-amount-drone = { $count ->
    [one] { $n } drone
   *[other] { $n } drones
}
orders-amount-ballistic_missile = { $count ->
    [one] { $n } ballistic missile
   *[other] { $n } ballistic missiles
}
orders-amount-missile_submarine = { $count ->
    [one] { $n } missile submarine
   *[other] { $n } missile submarines
}
orders-amount-nuclear_warhead = { $count ->
    [one] { $n } nuclear warhead
   *[other] { $n } nuclear warheads
}
orders-amount-satellite = { $count ->
    [one] { $n } satellite
   *[other] { $n } satellites
}
orders-amount-missile_defense = { $count ->
    [one] { $n } missile defence battery
   *[other] { $n } missile defence batteries
}
orders-home = Home country
orders-colonies = Colonies
orders-cost-build = Initial cost · { $amount }
orders-cost-build-tip = The equipment, at this week’s market prices. With no buyers the price falls; in a shortage it rises.
orders-cost-yearly = Per year
orders-cost-yearly-of = Per year · { $amount }
orders-cost-yearly-share = { $yearly } · { $share } of the military budget
orders-yearly-parts = Per year: { $pay } of pay and { $upkeep } of upkeep and wear; it stays as long as the force does.
orders-lead = Time to service
orders-lead-land = { $weeks } wk + { $training } of training
orders-lead-build = { N($weeks, "week", "weeks") }
orders-do-raise = Recruit { $amount }
orders-do-build = Build { $amount }
orders-do-make = Produce { $amount }
orders-do-buy = Buy { $amount }
orders-confirm = { $amount } · { $lead }
orders-confirm-cost = Initial cost { $build } · { $yearly } per year
orders-sent = Ordered on this visit: { $amount } · { $when }
orders-sent-month = delivery by { $month }
orders-sent-month-land = reported by { $month }
orders-sent-waits = joins the queue and waits
orders-sent-see = See it in the queue ›
orders-undo = Undo
orders-undo-tip = Takes the last order, of { $amount }, out of the queue. Nothing has been paid yet.
orders-comes-in = the order comes in this one
orders-generation = { $unit }, generation { $generation }
orders-serving = { $amount } in service
orders-from-seller = Comes when the seller makes it.
orders-rung-build-land = Per thousand men
orders-rung-build-sea = Per ship
orders-rung-build-air = Per aircraft
orders-rung-build-strategic = Per weapon
orders-rung-same = same
orders-rung-yearly = Per year
orders-rung-training = Training
orders-weeks = { $weeks } wk
orders-modernizing = Of the { $from } generation, up to { $most } a year pass to the { $to } by themselves while there is budget left.

# The generation as a method of production (`generation_choice`)
orders-ladder-order = Generation of the order
orders-change-to = Change to the { $generation } ›
orders-change-replace = Replace with the { $generation } ›
orders-change-see = See the change to the { $generation } ›
orders-change-land = Generation of the troops
orders-change-built = Generation of the replacements
orders-change-tip-land = The troops change by weekly classes, the oldest first. Each class loses part of its training, hands in what the new generation does not use and is back in service only when its training ends.
orders-change-tip-built = Ships and aircraft do not change generation: the old one leaves when the one ordered in its place arrives.
orders-change-newest = Always the newest
orders-change-newest-now = Always the newest (today, the { $generation })
orders-change-only = Only generation
orders-change-left = Left to change
orders-change-left-tip = What serves in earlier generations and has not entered the change yet.
orders-change-ready = Last one ready
orders-change-ready-tip = At the pace marked below, if the military budget covers the equipment every week.
orders-change-cost = Equipment
orders-change-cost-tip = What is left to buy, at this week's prices. What the depot already holds comes free.
orders-change-done = nothing to change
orders-change-never = no date
orders-change-pace-normal = Normal
orders-change-pace-fast = Fast
orders-change-pace-hold = On hold
orders-change-held = Nobody new enters the change. Those already in it finish.
orders-change-classes = { $class } enter each week; at most { $together } out of service at once.
orders-change-january = Every January { $class } are ordered in place of the oldest.
orders-change-by-age = Each one is ordered again when it leaves service by age.
orders-change-moving = In the change now: { $amount }.
orders-change-sent = Chosen. It takes effect as the days go by.
orders-change-none = Without a choice of yours, nothing is ordered in place of what leaves service by age. Choose a generation to replace it.
orders-change-mobilized = The mobilization stopped the change. It goes on when the mobilization ends.
orders-change-cannot-equip = The country can no longer equip the generation chosen. Choose another or win the supplier back.
orders-change-treaty-cap = A treaty limits this category: the change goes only as far as the cap.
orders-change-composition = The composition of the army you fixed has no room for more troops on wheels or tracks.
orders-change-money = The military budget does not cover this week's equipment. The change goes slower, and the date moves away.

## The war on land (slice C): the war window
cmd-window-war = War
    .short = War
war-title = War
war-off = The war on land is off in this game.
war-none = The country is not at war.
war-sides = { $ours } against { $theirs }
list-and = { $first } and { $last }
war-since-declared = Declared on { $date }, { $count ->
    [one] { $weeks } week
   *[other] { $weeks } weeks
} ago.
war-since-declared-on = Declared on us on { $date }, { $count ->
    [one] { $weeks } week
   *[other] { $weeks } weeks
} ago.
war-at-stake = At stake
war-at-stake-value = { $clauses } (from { ART($giver) } to { ART($receiver) })
war-ammo-rationed = Ammunition rationed: the front gets { $share } of what it asks for, before transport.
war-ammo-place = The depot and its purchases are in the Government's Defence.
war-ammo-place-keys = The depot and its purchases are in the Government's Defence ({ $tab }).
war-support = Support for the war
war-support-soon = Each side's support, which decides peace and surrender, shows after the war's first week.
war-occupation = Occupation
war-taken = Held by us
war-lost = Ours, held by the enemy
war-occupied-none = No territory is occupied.
war-taken-none = We hold no enemy territory.
war-lost-none = None of our territory is occupied.
war-fronts = Fronts
war-fronts-basis = One front per enemy country, read from the last week of combat: segments, forces, losses and advance.
war-front = Front with { ART($country) }
war-posture = Posture:
war-posture-mixed = Mixed order: { $n } of { $m } fronts attacking
war-posture-link = Change in Fronts
war-attacking = Attacking
war-holding = Holding
war-hold = Hold
war-attack = Attack
war-hold-note = Holding: the troops defend and fight only if the enemy attacks.
war-attack-note = Attacking: the troops advance on every segment, with losses on both sides.
war-front-none = No land border with this enemy this week.
war-men = Men at the front
war-us = Us
war-them = Them
war-power = Firepower
war-week-losses = Losses this week
war-advance-tip = Mean, in km, of what the front gained or lost over its segments this week; in brackets, the segment that moved the most. Each segment advances up to the depth of the next state, which then changes hands.
war-enemy-losses = Enemy losses since the start
war-our-losses = Our land losses since the start
war-advance-value = Advance this week: { $mean } on average (up to { $most } km on one segment)
war-advance-still = The front stood still this week
war-overrun = People under the enemy
war-overrun-value = { $share }, of { $threshold } that bring the government down
war-overrun-capital-taken = The capital is taken: the threshold falls from { $plain } to { $capital }.
war-overrun-capital-held = The capital is free; taken, the threshold falls from { $plain } to { $capital }.
war-overrun-fall = Past the threshold, the government falls at once and the new government withdraws from the war.
war-overrun-colony = A colony still free holds the government: while there is one, occupation does not bring it down.
war-overrun-ally = An ally still fights: while it does, occupation does not bring the government down.
war-km-gained = gained { $km } km
war-km-lost = lost { $km } km
war-km-none = still
war-segments-show = Show { $count ->
    [one] { $n } segment
   *[other] { $n } segments
}
war-segments-hide = Hide { $count ->
    [one] { $n } segment
   *[other] { $n } segments
}
war-segment = { $ours } – { $theirs }
war-quiet = no fighting
war-us-them = { $ours } / { $theirs }
war-segments-hint = In each pair, us and then them. Point at a number to see what is behind it.
war-seg-col-states = Our state – their state
war-seg-col-power = Power
war-seg-col-losses = Losses
war-seg-col-advance = Advance
war-seg-col-density = Men per km
war-seg-col-dug = Dug in
war-seg-col-supply = Supply
war-seg-col-taken = Taken
war-seg-into-theirs = +{ $share }
war-seg-into-ours = −{ $share }
war-terms-ours = Our terms:
war-terms-theirs = Their terms:
war-term = { $term }: { $value }
war-term-number = Number (thousands of men)
war-term-equipment = Equipment
war-term-training = Training
war-term-supply = Supply
war-term-terrain = Terrain
war-term-air = Air
war-into-theirs = We advanced { $share } into their state; at 100% it passes to us.
war-into-ours = They advanced { $share } into our state; at 100% it passes to them.
war-segment-density = Front of { $width } km · full line: { $full } men per km
war-segment-density-tip = The denser the defender, the slower the attacker advances: against a full line, at the base speed; against a line five times as dense, 25 times slower; against a thin line, up to 1.75 times faster. The width is the border between the two states.
war-segment-dug = Still for { $weeks ->
    [one] { $weeks } week
   *[other] { $weeks } weeks
}; full at { N($full, "week", "weeks") }, when the defender's terrain counts double.
war-peace = Propose peace to { ART($country) }…
war-see-surrender = See the surrender
war-see-peace = See the peace proposal
war-peace-offered = The enemy has already proposed peace: answer at the top of this page.
war-peace-note = Peace is an agreement at the negotiation table, in the Agendas; signed between the leaders, the war ends and the occupation between them ends.
war-peace-led = On our side only { ART($leader) }, who { V($leader, "leads", "lead") } it, can end this war. An agreement of ours with { ART($enemy) } does not stop it.
war-support-thresholds = On the bar, the light tick is peace and the red one, collapse. An AI government below { $peace } asks for peace; below { $collapse }, it counts down to its fall.
war-support-you = { $country } (you)
war-support-tends-down = Tends to fall to { $target }
war-support-tends-up = Tends to rise to { $target }
war-support-tends-still = Tends to stay at { $target }
war-support-why-start = Cause of the war
war-support-why-casualties = The dead
war-support-why-duration = A long war
war-support-why-deprivation = Hardship at home
war-support-why-territory-lost = Land lost
war-support-why-territory-won = Land taken
war-support-why-result-down = A front falling back
war-support-why-result-up = A front moving forward
war-support-measure-killed = { $killed } per thousand people
war-support-measure-basic = { $basic } of basic needs
war-support-measure-occupied = { $occupied } of the people under the enemy
war-support-measure-front = { $km } km a week
war-support-col-term = Reason
war-support-col-points = Points
war-support-col-measure = Measure
war-support-col-group = Group
war-support-col-support = Support
war-support-col-clout = Weight
war-support-pace = half the way in { $count ->
    [one] { $weeks } week
   *[other] { $weeks } weeks
}
war-support-censored = The censorship in force slows the change.
war-support-censored-fall = The censorship in force slows the fall.
war-support-vote-wide = With a wide vote, support reacts faster.
war-support-vote-narrow = With a narrow vote, opinion weighs in slowly.
war-support-you-thresholds = For you: below { $peace } the AI would ask for peace, but you decide; below { $collapse }, the government falls in { $count ->
    [one] { $weeks } week
   *[other] { $weeks } weeks
} and the new one asks for peace.
war-devastation-ours = Our side
war-devastation-theirs = Their side
war-devastation-total = { $count ->
    [one] { $civilians } civilian killed
   *[other] { $civilians } civilians killed
} in { $n ->
    [one] { $regions } region
   *[other] { $regions } regions
}
war-devastation-more = and { $count ->
    [one] { $n } more region with a smaller loss
   *[other] { $n } more regions with smaller losses
}
war-support-speed-tip = The support moves toward its target little by little. A free vote makes opinion weigh in faster; the censorship of the laws in force slows it. Changing the press or the voting law changes this speed.
war-support-countdown = Below the collapse: the government falls in { $count ->
    [one] { $weeks } week
   *[other] { $weeks } weeks
}; until then, peace may still be made on its own terms.
war-support-fallen-regime = The government fell and another form of government came ({ $form }); the new government asks for peace. The security reputation was halved.
war-support-fallen-cabinet = The cabinet fell; the new government asks for peace.
war-occupied-tip = Resistance rises with what the occupier takes and with a short garrison; the garrison is the share kept of the troops the territory asks for. The occupier takes a share of the output that grows with the weeks up to the cap, cut when the garrison runs short. Click a name to open the state's panel.
war-occupied-col-state = State
war-occupied-col-by = Occupier
war-occupied-col-weeks = Weeks
war-occupied-col-resistance = Resistance
war-occupied-col-garrison = Garrison
war-occupied-col-share = Share of output
war-occupied-col-taken = Takes a week
war-occupied-share = { $extraction } (up to { $cap })
war-occupied-total = Total
war-devastation = Devastation
war-wreck-ours = { $state } (ours): { $share } of the buildings destroyed, { $count ->
    [one] { $civilians } civilian killed
   *[other] { $civilians } civilians killed
}
war-wreck-theirs = { $state } (theirs): { $share } of the buildings destroyed, { $count ->
    [one] { $civilians } civilian killed
   *[other] { $civilians } civilians killed
}
war-wreck-ours-civilians = { $state } (ours): { $count ->
    [one] { $civilians } civilian killed
   *[other] { $civilians } civilians killed
}
war-wreck-theirs-civilians = { $state } (theirs): { $count ->
    [one] { $civilians } civilian killed
   *[other] { $civilians } civilians killed
}

composition-title = Composition of the forces
composition-basis = Once a year the infantry changes equipment toward the target share on wheels and on tracks: at most 2% of the land men a year, paid from what the military budget leaves. The army does not grow: the men are the same, with the training they had.
composition-target-none = No target: the country does not make the infantry's equipment yet.
composition-wheels-now = On wheels today
composition-tracks-now = On tracks today
composition-target = Composition target
composition-rule-line = Historical rule: { $wheels } on wheels and { $tracks } on tracks, by what the country can already make.
composition-fixed-note = The government fixes both shares; the conversion keeps its pace, only the destination changes.
composition-step-tip = One percentage point per click; the two shares add up to at most 100%.
composition-converting = Converting to { $unit }
composition-converting-done = { $done } of { $of } thousand men
composition-stall-maker = Stalled for { $count ->
    [one] { $weeks } week
   *[other] { $weeks } weeks
}: the country cannot make this type's equipment yet.
composition-stall-room = Stalled for { $count ->
    [one] { $weeks } week
   *[other] { $weeks } weeks
}: the military ceiling of state purchases all goes to supplying the forces and the orders; nothing is left to convert.
composition-stall-infantry = Stalled for { $count ->
    [one] { $weeks } week
   *[other] { $weeks } weeks
}: no infantry is left at home to convert.
composition-stall-prices = Stalled for { $count ->
    [one] { $weeks } week
   *[other] { $weeks } weeks
}: what is left of the military budget does not pay for the vehicles at today's market prices.
composition-no-wheels = No type on wheels the country can equip: the target's part on wheels stays unconverted.
composition-no-tracks = No type on tracks the country can equip: the target's part on tracks stays unconverted.
composition-wheels = On wheels
composition-tracks = On tracks

nuclear-balance = Balance of deterrence
nuclear-warheads = { N($n, "warhead", "warheads") }
nuclear-warheads-opaque = { N($n, "warhead", "warheads") }, as you read an arsenal never tested
nuclear-umbrella = Under the umbrella of { ART($who) }: if { ART($foe) } attacks, the defence by agreement calls them in, and their arsenals count on this side.
nuclear-unarmed-allies = Allies without the bomb that the same defence calls in: { $who }.
nuclear-joining = Joining this country in the war it declares on { ART($foe) }: { $who }; their arsenals count on this side. The umbrella of those who only defend it does not count in an attack.
nuclear-unarmed-joining = Allies without the bomb that join the attack: { $who }.
nuclear-joining-none = No ally joins this country in the war it declares on { ART($foe) }: the umbrella of those who only defend it does not count in an attack.
nuclear-second-strike = After suffering the first strike, it still delivers { N($delivered, "warhead", "warheads") }; the other holds { $needed } as unacceptable.
nuclear-secure = A secure second strike: the other cannot escape the answer.
nuclear-not-secure = No secure second strike: a first strike by the other leaves it without an answer that counts.
nuclear-first-strike = It gains by striking first: only it holds a secure second strike.
nuclear-ceiling = How far it can climb against the other: { $rung }.
nuclear-reach = To { $capital }, the capital of { ART($country) }:
nuclear-reach-bomber = bombers: { $reaching } of { $armed } armed reach it
nuclear-reach-missile = missiles: { $reaching } of { $armed } armed reach it
nuclear-reach-submarine = submarines: { $reaching } of { $armed } armed reach it (from the nearest coast)
nuclear-reach-mobile = mobile launchers: { $reaching } of { $armed } armed reach it
nuclear-reach-from-home = The bombers and missiles launch from home territory; the submarine, from the sea.
nuclear-reach-from-bases = The bombers and missiles launch from home territory and from bases in { $hosts }; the submarine, from the sea.
nuclear-escalation = In { N($weeks, "week", "weeks") } of direct war, a { $chance }% chance of escalating to use of the weapon. Above { $max }%, the AI neither declares nor joins the war.
nuclear-mutual = Mutual deterrence: direct war stays open, but carries { $risk }% a week of escalation risk; coercion has no credit.
nuclear-not-mutual = Deterrence is not mutual: each side's ceiling is above.
nuclear-opacity-note = An arsenal never tested counts { $share }% for the others; yours counts whole for you. Warheads fit on launchers (submarines, missiles, bombers); without a launcher, they do not count.
nuclear-rung-tension = tension
nuclear-rung-rivalry = rivalry
nuclear-rung-arms_race = arms race
nuclear-rung-crisis = crisis, no war
nuclear-rung-war = conventional war
nuclear-rung-coercion = nuclear coercion
nuclear-rung-use = use of the weapon

war-expedition = Expedition to { ART($country) }
war-expedition-by-land = The colony is reached by land: the army gets there without landing and without a cap.
war-expedition-landed = Men landed
war-expedition-goal = Expedition goal
war-expedition-ordered = The goal is the government's. The men land, or come back, through the ports, at each week's pace.
war-expedition-landed-value = { $landed } of at most { $cap } (half the land men)
war-expedition-rule-line = Historical rule: { $goal } men, enough to cover 20 per thousand of the people you hold in the unit (people hostile to the occupation). On the bar, the tick is the goal.
war-expedition-rule-line-fixed = Historical rule: enough men to cover 20 per thousand of the people you hold in the unit (people hostile to the occupation).
war-expedition-men = Men to keep there
war-expedition-step-tip = Ten thousand men a click, up to half the land men.
war-expedition-tied = Tied in the unit
war-expedition-tied-value = { $men } ({ $share }% of the land army)
war-expedition-armed = The enemy's armed irregulars
war-expedition-note = More men cover the unit better (the guerrilla loses more for each of your casualties), but they tie the army and weigh more on the war's weariness, in proportion to the army committed.
composition-apply = Apply
army-heading = Army generation
army-basis = A second-generation army fights on a linear front, by fire and attrition, commanded from the centre; a third-generation one acts on the commander's intent, concentrates on one point, breaks through and exploits. The generation comes from the readiness, summed term by term and read at the start of each month.
army-terms = Where the readiness comes from
army-second = 2nd generation · readiness { $total } of 1,000; moves to the 3rd at { $up } ({ $short } to go)
army-third = 3rd generation · readiness { $total } of 1,000; falls back to the 2nd below { $down }
army-short-second = 2nd generation, moving to the 3rd
army-short-third = 3rd generation
army-war-tip = The generation our army fights with. In the 3rd, the front puts six tenths of its free men on the weakest segment, sends the mobile troops there and breaks through at three times the power. The way there is in the Government's Defence.
army-points = { $points } of { $most }
army-points-taken = −{ $points } of { $most }
army-term-officer_education = Officers trained to act on intent
army-term-training = Training
army-term-radio = Radio
army-term-motorization = Motorization
army-term-experience = Experience of war
army-term-central_control = Political control of the officers
army-do-officer_education = A class of officers a year leaves trained in what the school teaches, as far as the training goes.
army-do-training = Keep the army trained; new recruits dilute the training.
army-do-radio = The military budget's surplus replaces equipment with the new generation, which brings radio.
army-do-motorization = Order mechanized and armoured formations.
army-do-experience = It comes only from war; half of it fades every five years.
army-do-central_control = Changing the form of government puts the officer corps under politics for five years.
army-hold-school = The school does not teach the doctrine yet: armoured warfare is at { $stage }. Researching it to the industrial stage makes the new classes leave trained in it.
army-hold-school-unknown = Armoured warfare not researched yet
army-hold-school-stage = Armoured warfare still at the { $stage } stage
army-hold-tradition = No tradition on record: it counts half the people's literacy. Teaching people to read raises this term.
army-hold-training = Training incomplete: new recruits dilute it.
army-hold-equipment = No formation in equipment newer than 1925's; the military budget's surplus modernizes it little by little.
army-hold-motorized = No formation on wheels or tracks.
army-hold-experience = Only war grants experience.
army-hold-regime = The form of government changed: the officer corps answers to politics for { $count ->
    [one] { $years } more year
   *[other] { $years } more years
}.

war-expedition-cut = Landing stopped: the route { $from }–{ $to } is cut at { $zone }, a zone the enemy controls.

war-fleet = Fleet
war-fleet-blockading = Stronger on the surface than { ART($country) }: it holds the zone most of the enemy's routes pass and cuts the trade that passes there.
war-fleet-home = Weaker on the surface than { ART($country) }: it stays in the zone most of our routes pass, a fleet in being, without seeking battle.
war-fleet-home-alone = The enemy has no fleet: yours stays in the zone most of our routes pass.
war-fleet-ships = Ships
war-fleet-zone = Zone
war-fleet-zone-value = { $zone } · mission: control
war-fleet-week = At the end of the week
war-fleet-holds-short = the zone is yours
war-fleet-contested-short = contested: the enemy has more power there
war-fleet-blockade-head = Under our blockade: { $countries } · { $count ->
    [one] { $pairs } pair cut
   *[other] { $pairs } pairs cut
}
war-fleet-pair = { ART($a, caps: 1) } and { ART($b) }
war-fleet-pair-value = { $value } a year
war-fleet-col-partner = Trade with
war-fleet-col-trade = Value
war-fleet-pairs-more = and { $count ->
    [one] { $n } more pair
   *[other] { $n } more pairs
}
war-fleet-blockade-note = The value is what the pair traded in the last year, both ways, before the cut. Pairs by land, and routes that do not pass the zones you control, stay open.
# FN14: the enemy navies against the player.
war-against-us = Enemy navies against us
war-against-us-blockade = { ART($country, caps: 1) } blockades our gateway in the { $zone }, with { $ships } { $count ->
    [one] ship.
   *[other] ships.
}
war-against-us-raid = { ART($country, caps: 1) } raids our trade with submarines in the { $zone }, with { $ships } { $count ->
    [one] boat
   *[other] boats
}: it cuts the routes that pass only there. An escort in the zone takes them on.
war-against-us-held = Nothing of ours is cut this week: our navy or the escort keeps the routes open.
war-blockaded = Blockade against us
war-blockaded-basis = The enemy fleet cuts { $count ->
    [one] { $pairs } pair
   *[other] { $pairs } pairs
} of our sea trade, worth { $total } a year. By land, trade goes on.
programme-title = Nuclear programme
programme-line = 0.1% of GDP per year or more.
programme-line-ceiling = 0.1% of GDP per year or more, outside the military ceiling.
programme-basis = A share of GDP per year. Until the bomb, the money buys the laboratory and moves fission, enrichment and the bomb ahead; after it, three quarters go to the warhead order, which grows as far as that money buys; each warhead takes a weapon core (less in the thermonuclear) and an assembly, and they join one by one.
programme-start = Start the programme
programme-share = Share of GDP per year
programme-step-tip = A tenth of a point of GDP a year
programme-cost = Cost per year at this share
programme-spent = Delivered so far
programme-stage-unknown = not yet studied ({ $progress })
programme-stage-science = understood; prototype at { $progress }
programme-stage-prototype = prototype; industry at { $progress }
programme-stage-industrial = in production
programme-stage-diffused = diffused
programme-months = At last month's pace, the step under way ends in about { N($months, "month", "months") }.
programme-months-none = No credit last month yet, or the whole chain is in production.
programme-warheads = Warheads
programme-warheads-value = { $n } ready, { $ordered } on order
programme-fissile = Weapon cores on the market
programme-fissile-value = { $price } a unit; the market delivered { $delivered } of what was asked
programme-end = End the programme
programme-note = The cores come from the country's core plants and from the market. The plant makes cores by high enrichment or by a production reactor (which needs the reactor technology, a programme's only); both run on uranium ore, from the country's mines, the market's stock or abroad.

programme-test = Test the weapon
programme-test-note = The test makes the arsenal known to all: until it, the others count half your warheads. The whole world hears it, and it cannot be undone.
programme-test-whole = The test needs a whole warhead, and the first is still being assembled. The button opens when it is ready.
programme-test-asked = Test set: it happens next week.
programme-tested = Weapon tested: the arsenal is known to all.

# The use of the nuclear weapon (step 4; N5, N6, N7)
strike-title = Nuclear use
strike-counterforce = Counterforce
strike-countervalue = Countervalue
strike-warheads = Warheads
strike-warheads-tip = How many warheads to launch, up to what the launchers carry
strike-ready = Warheads ready on launchers
strike-reaching = Of these, reach { $capital }
strike-none-reaches = No launcher reaches { $capital }: { $n ->
    [one] the warhead ready has no way to leave
   *[other] the { $ready } warheads ready have no way to leave
}.
strike-short = { $launcher }: range of { $range } km. { $capital } lies { $away } km from the nearest launch site.
strike-short-sea = { $launcher }: range of { $range } km. { $capital } lies { $away } km from the nearest coast.
strike-would-reach = These would reach the target:
strike-would = See { $launcher } (range of { $range } km)
strike-would-anywhere = See { $launcher } (reaches anywhere)
strike-base-would = A base granted by treaty within { $range } km of { $capital } would do too, with the launchers you already have.
strike-dead = Estimated dead, if all arrive
strike-men = Men of the enemy's land forces put out of the war
strike-stain = The security reputation loses the equivalent of { $years } years of our forces' cost.
strike-answer = If the enemy has warheads ready, it answers the next week on the same rung and with the same number; without land forces, with everything on the cities.
strike-taboo-since = Taboo: { $taboo }; { $years ->
    [one] { $years } year since the last use in the world
   *[other] { $years } years since the last use in the world
}. Each use cuts the taboo by half, for all.
strike-taboo-never = Taboo: { $taboo }; the weapon has never been used in the world. Each use cuts the taboo by half, for all.
strike-launch = Launch…
strike-confirm = Confirm the launch
strike-confirm-line = { $n ->
    [one] { $warheads } warhead
   *[other] { $warheads } warheads
} on { ART($country) }, about { $dead } dead. It cannot be undone. A restore point is saved first.
strike-confirm-part = { $warheads } of the { $ready } warheads ready { $n ->
    [one] leaves
   *[other] leave
}: only { $reaching } can reach the target.

# The fallout (N8)
war-fallout = Nuclear fallout
war-fallout-basis = The productivity each state lost to the fallout. The loss falls with caesium-137: half in 30 years.
war-fallout-ours = { $state }: we lost { $share } of the productivity; it halves in { N($half, "year", "years") }, under 1% in { $year }
war-fallout-theirs = { $state }: they lost { $share } of the productivity; it halves in { N($half, "year", "years") }, under 1% in { $year }
war-support-asked = It proposed peace { $weeks ->
    [one] 1 week
   *[other] { $weeks } weeks
} ago; it may propose again from { $again }.
war-support-first-ask = It has not proposed peace yet: the first proposal may come from { $again }, and the front decides before the table.
war-support-next-regime = If it falls, { $form } comes in: a change of regime, and the security reputation is halved.
war-support-next-cabinet = If it falls, only the cabinet goes: the form of government stays, with no cut to the reputation.
war-rebuild-ours = Rebuilding our land (levels back, of those destroyed):
war-rebuild-theirs = Rebuilding their land (levels back, of those destroyed):
war-rebuild-building = { $building } { $back } of { $destroyed }
war-rebuild-more = and { $n } more { $count ->
    [one] building
   *[other] buildings
}
war-rebuild-done = { $count ->
    [one] 1 building rebuilt
   *[other] { $n } buildings rebuilt
}
# Late deaths of the fallout (N11)
war-late-ours = Our land: { $committed } deaths committed by the fallout; { $dead } late dead so far, apart from the strikes' dead.
war-late-theirs = Their land: { $committed } deaths committed by the fallout; { $dead } late dead so far, apart from the strikes' dead.
war-late-basis = Radiation cancer comes years later: each year's dose commits deaths, and the stock falls as the deaths come, a tenth a year.
war-late-state = { $line }; { $committed } deaths committed
state-panel-fallout = Nuclear fallout
state-panel-fallout-loss = It lost { $share } of its productivity to the fallout.
state-panel-fallout-late = { $committed } deaths committed here by radiation cancer. The country has had { $dead } late dead so far, apart from the strikes' dead.
## FN1 and FN1b: the path to the front and the transport the army buys
war-route-path = { $states ->
    [0] { $sea }no land leg
    [one] { $sea }{ $n } state, { $km } km by land
   *[other] { $sea }{ $n } states, { $km } km by land
}
war-route-sea = { $km } km by sea, then{" "}
war-route-full = Route: all the front asks arrives ({ $path }).
war-route-short = Route: { $fill } of what the front asks arrives; the bottleneck is { $state } ({ $path }).
war-route-short-sea = Route: { $fill } of what the front asks arrives ({ $path }).
war-route-cut = No route from the capital or a port: the front lives on { $fill } of what it asks, what the troops carry and take from the land.
war-route-tip = Supply is the ammunition the market delivered times what the route carries. The route runs from the capital, through the states the country controls, to the front's state; a front with no land link starts at a port, after the sea. In each state the army uses a share of its transport, split among the routes that pass there. The bottleneck is the state whose leg carries least.
war-route-tip-depot = Supply is the ammunition the market delivered, plus what the depot made up, times what the route carries. The route runs from the capital, through the states the country controls, to the front's state; a front with no land link starts at a port, after the sea. In each state the army uses a share of its transport, split among the routes that pass there. The bottleneck is the state whose leg carries least.
war-supply-full = Supply: the routes carry all the front asks, { $need } t a week in { $count ->
    [one] { $n } state.
   *[other] { $n } states.
}
war-supply-whole = Supply in full
war-supply = Supply: { $fill } in { $state }, the worst-served state
war-supply-short = Supply: the front asks { $need } t a week. The worst-served state, { $state }, gets { $fill } by its route; the bottleneck is { $bottleneck } ({ $path }): the army may take only { $share } of the state's freight.
war-supply-short-sea = Supply: the front asks { $need } t a week. The worst-served state, { $state }, gets { $fill } by its route ({ $path }).
war-supply-cut = Supply: the front asks { $need } t a week. { $state } has no route from the capital or a port and lives on { $fill }, what the troops carry and take from the land.
war-transport = The army's transport
war-transport-basis = This week the army orders { $lots } lots of transport in { $count ->
    [one] { $n } state
   *[other] { $n } states
} its routes cross, up to { $share } of what the other buyers ask there. Paid by the treasury, it costs about { $cost } a week.
war-transport-col-state = State
war-transport-col-lots = Lots
war-transport-col-met = Met
war-transport-more = { $count ->
    [one] and { $n } more state.
   *[other] and { $n } more states.
}

# IU1: the share of the freight the army takes.
war-requisition = The army's freight
war-requisition-lever = Share of each state's freight
war-requisition-rule-line = By the rule, the army takes up to { $share } of the freight of each state its routes cross.
war-requisition-rule-line-fixed = The share the government fixed holds on every route from next week.
war-requisition-ordered = Fixed by the government
war-requisition-share = Share of the freight
war-requisition-step-tip = Five points a click; type for another value.
war-requisition-note = More freight for the front is less freight for the factories and the other buyers of the states the routes cross.
war-transport-taken = The factories and the other buyers of those states go without { $lots } lots of freight a week.
# The war that ended: the final record in place of a war of zeros.
war-ended = War against { $theirs }: ended
war-ended-declared = Declared on { $date }; it lasted { $count ->
    [one] { $weeks } week.
   *[other] { $weeks } weeks.
}
war-ended-declared-on = Declared on us on { $date }; it lasted { $count ->
    [one] { $weeks } week.
   *[other] { $weeks } weeks.
}
war-ended-peace = Peace signed on
war-ended-terms = Terms of the peace
war-ended-gone = Ended on
war-ended-states = States occupied at the end
war-ended-states-value = { $lost } of ours, { $taken } of theirs
war-ended-withdrawn-ours = No peace signed: we gave up the war, and it ended as it began, without clauses. The occupations end.
war-ended-withdrawn-theirs = No peace signed: the enemy gave up the war, and it ended as it began, without clauses. The occupations end.

# The colony's account: its value against the war's cost.
war-colony-account = The colony's account
war-colony-value = Worth a year
war-colony-cost = The war costs a year
war-colony-term = { $term } { $value }
war-colony-term-tribute = tribute
war-colony-term-trade = trade
war-colony-term-capital = capital
war-colony-term-settlers = settlers
war-colony-costlier = The war costs more than the colony is worth: an AI government would give it up.
war-colony-worth = The colony is still worth more than the war costs: an AI government would fight on.

# The player's warhead cap.
programme-cap = Warhead cap
programme-cap-none = No cap
programme-cap-set = Capped
programme-cap-value = Warheads at the cap
programme-cap-step-tip = Moves the cap by ten warheads.
programme-cap-line = The programme orders warheads only up to the cap, counting those it holds.
programme-cap-line-none = Without a cap, the programme orders warheads while there are money and cores.
programme-cap-reached = At the cap: the warhead order closes at what was delivered, and the stock's money is not spent.

school-title = Staff school
school-lever = Officer training
school-rule-line = Historical rule: each year a class of 1/{ $years } of the officer corps leaves the schools, at no cost to the budget.
school-fixed-note = Fixed by the government: the school buys services (instructors and courses) from the military budget, before the rest of the forces.
school-share = Share of the military budget
school-step-tip = Changes the share by 1%.
school-pace = Costs { $cost } per week; the year's class comes out { $speed }× as fast as by the rule (at most { $max }×, from { $at }).
school-none = Nothing in the school: no new class; the corps stays as it is.
school-note = The class learns what the school teaches: the new doctrine once armored warfare reaches the industrial stage, the tradition until then. An army without a recorded tradition that pays for the school founds one, from the corps it has.

# The Defence folder, the army by theatre (switch `contingents`).
contingents-by-type = By type
contingents-by-theatre = By theatre
contingents-col-theatre = Theatre
contingents-col-count = Contingents
contingents-col-state = Standing
contingents-fighting = { $men } on a front
contingents-moving = { $men } on the way
contingents-stationed = Stationed
contingents-cohesion = { $place } · cohesion { $share }
contingents-cohesion-tip = Cohesion: how much of the training counts in combat. It falls when others join and comes back in about { $weeks } weeks.
contingents-marked-in = { $n ->
    [one] 1 marked
   *[other] { $n } marked
}
contingents-mark-all = Mark all: { $theatre }
contingents-none = No contingent on land.
contingents-total = { $n ->
    [one] Total: 1 contingent
   *[other] Total: { $n } contingents
} · { $men } men
contingents-hint = Mark contingents to join, split or name them. With Shift, marks up to the last one clicked.
contingents-chosen = { $n ->
    [one] 1 marked
   *[other] { $n } marked
} · { $men } men
contingents-merge = Join
contingents-merge-said = Together in { $into }, with cohesion { $share }.
contingents-merge-tip = They become one contingent, with the number and the name of the largest.
contingents-split = Split in { $parts }
contingents-split-short = In { $parts }
contingents-split-tip = { $n ->
    [one] { $parts } contingents of { $men } men each. The cohesion does not change.
   *[other] Each one marked becomes { $parts } equal ones. The cohesion does not change.
}
contingents-name = Name
contingents-name-tip = The name comes before the number. Empty takes it off.
contingents-name-one = Mark only one to name it.
contingents-name-field = Name of the contingent
contingents-name-help = Up to { $most } letters. Enter saves, Esc gives up, empty takes the name off.
contingents-name-save = Save
contingents-name-cancel = Give up
contingents-clear = Clear
contingents-to-fronts = Orders in the Fronts tab ›
contingents-no-front = Those on a front are not joined or split: send them to the reserve first.
contingents-no-moving = Those on the way are not joined or split: wait until they arrive.
contingents-no-apart = To join, mark contingents of the same theatre and standing.
contingents-no-pair = To join, mark two or more.
contingents-no-small = Each part would have under a thousand men.
contingents-no-many = The country would pass { $most } contingents.
contingents-no-gone = One of those marked no longer exists.
