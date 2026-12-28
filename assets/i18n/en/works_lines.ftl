# The power lines in the Works tab (switch power_lines): those going up, and those that would bring
# power to a state that lacks it.
lines-title = Power lines
lines-note = A line takes what a state has to spare to a neighbour that lacks power.
lines-way = { $from } → { $to }
lines-stopped = stopped: ends parted
lines-tip-public = Government work: { $class }, { N($circuits, "circuit", "circuits") }, { $km } km. It will bring { $brings } GWh a week. { N($weeks, "week", "weeks") } to go at today's pace, and { $cost } to pay.
lines-tip-fund = Work of the investment fund, which the government cannot cancel: { $class }, { N($circuits, "circuit", "circuits") }, { $km } km. It will bring { $brings } GWh a week. { N($weeks, "week", "weeks") } to go at today's pace, and { $cost } to pay.
lines-cancel = Cancel the line
lines-none-served = No state lacks power that a line would bring.
lines-none-spare = Power is lacking, but no neighbour has enough to spare for a line. The way out is a power plant in the state itself.
lines-none-tech = The first line needs the technology { $tech }
lines-more = { N($n, "more line", "more lines") }
lines-col-brings = Delivered
lines-col-brings-tip = The power that arrives each week, without what is lost on the way.
lines-col-lack = Shortfall
lines-col-lack-tip = The demand unmet last week, plus what factories are waiting for to switch methods, less the lines under construction.
lines-col-cost = Line
lines-col-cost-tip = The cost of the line, at today's price of construction.
lines-col-plant = Share of a plant, without fuel
lines-col-plant-tip = What the part of a steam power plant that gives the same power would cost in the state itself. Fuel is not counted.
lines-what = { $class }, { N($circuits, "circuit", "circuits") }, { $km } km
lines-what-more = { $class }, { N($circuits, "more circuit", "more circuits") }, { $km } km; reinforces the line already there
lines-build = Build the line · { $cost }
lines-on-map = See on the map
# The card of the line chosen on the map of the power systems.
line-map-title = Choose the other end
line-map-pick = From { $state }, the line can go to { $n ->
    [one] { $n } neighbouring state, lit on the map
   *[other] { $n } neighbouring states, lit on the map
}.
line-map-what = { $class }, { N($circuits, "circuit", "circuits") }
line-map-load = It carried { $flow } of the { $capacity } GWh a week it can carry.
line-map-working = In service, at { $share } of what it can carry.
line-map-full = At its limit: it carried { $flow } GWh last week and no more fits.
line-map-fought = Cut: a front of the war parts its ends.
line-map-parted = Cut: the border between { $a } and { $b } parts its ends.
line-map-asked = Under construction: ordered today, it begins the next day.
line-map-going-up = Under construction: { $done } done.
line-map-stronger = A stronger line is under construction: { $done } done.
line-map-fund = A project of the investment fund
line-map-works = Open in Works
line-map-joins-two = Once built, the systems of { $a } and { $b } become one, of { $states } states.
line-map-joins-in = Once built, { $state } comes into the system of { $system }, then of { $states } states.
line-map-joins-new = Once built, the two states form a system.
line-map-joins-within = Once built, it strengthens the system of { $system }. It joins no other.
line-map-foreign = { $state } is another country's: a line only joins states of one country.
line-map-apart = The two states are not neighbours: a line only joins neighbours.
line-map-served = Neither state lacks power.
line-map-spare = Power is lacking, but the neighbour has none to spare.
line-map-room = The line there can take all that the neighbour has to spare.
lines-anchor = Power lines: { N($offers, "proposal", "proposals") }, { $works } under construction
lines-row-asked = { $line } · ordered today
lines-row-fund = { $line } · fund project
lines-col-line = Line
lines-cancel-loses = Loses the { $paid } already paid.
lines-cancel-free = Nothing has been paid yet: nothing is lost.
lines-unit-power = GWh/week
lines-unit-money = US$ m
lines-col-pays = Yearly return ↓
lines-col-pays-tip = What the power delivered is worth in a year, as a share of the cost of the line. The list is in this order, the highest first.
lines-detail = { $what }. It loses { $lost } on the way. Ordered today, ready { $when }.
lines-lost = { $lost } is lost on the way
lines-lack-both = Short today: { $unmet } unmet · { $waiting } awaited by factories
lines-lack-unmet = Short today: { $unmet } unmet
lines-lack-waiting = Short today: { $waiting } awaited by factories
line-map-close = Close
line-map-pick-way = Power goes from where there is some to spare to where it lacks. Nothing is asked for until you build.
line-map-pick-none = No line from { $state } would bring power that lacks today.
line-map-system = In the system of { $system }, of { $states } states, with { $met } of the demand met.
line-map-theirs = Under construction, by another country.
line-map-stopped = Work stopped: a front or a border parts its ends.
line-map-starts = Ordered today: it begins the next day, ready { $when }.
line-map-ready = { $done } done · { $when }
line-map-will-bring = It will bring { $brings } GWh a week to { $to }.
line-map-when = Ordered today, ready { $when }.
line-map-cannot = No line fits here.
lines-col-ratio = Line ÷ plant
lines-col-ratio-tip = The cost of the line over that of the share of a plant. Above 1×, the plant at the destination is cheaper, its fuel not counted.
lines-unit-pays = % of the cost
lines-plant-none = { $of ->
    [one] The one proposal is no cheaper than a power plant at the destination.
   *[other] None of the { $of } is cheaper than a power plant at the destination.
}
lines-plant-some = { $n } of { $of } { $n ->
    [one] is
   *[other] are
} cheaper than a power plant at the destination, its fuel not counted.
lines-millions = US$ { $value } m
lines-costs = Line { $line } · plant there { $plant }, without fuel
lines-costs-line = Line { $line }
lines-delivers = Delivers { $brings } GWh a week · shortfall { $lack } → { $left }
lines-delivers-all = Delivers { $brings } GWh a week · covers the shortfall
lines-delivers-short = Delivers { $brings } · shortfall { $lack } → { $left }
lines-delivers-all-short = Delivers { $brings } · covers the shortfall
lines-lack-tip = In GWh a week. Unmet: the demand that went without power last week. Awaited: what factories will ask for to switch methods, once there is power.
lines-also = Another line to { $state } under construction · { $when }, already off the shortfall
lines-also-asked = Another line to { $state } ordered today · { $when }, not yet off the shortfall
lines-fund-tip = The country's investment fund gathers part of the profits and of the households' savings, and builds factories and private works. The government neither pays for it nor cancels it.
line-map-parted-ends = Cut: a border parts its ends.
line-map-short = { $delivers } · { $when }
