# The power lines in the Works tab (switch power_lines): those going up, and those that would bring
# power to a state that lacks it.
lines-title = Power lines
lines-note = A line takes what a state has to spare to a neighbour that lacks power.
lines-way = { $from } → { $to }
lines-stopped = stopped: ends parted
lines-tip-public = Government work: { $class }, { N($circuits, "circuit", "circuits") }, { $km } km. It will bring { $brings } GWh a week. { N($weeks, "week", "weeks") } to go at today's pace, { $due ->
    [no] all of it paid.
   *[yes] and { $cost } to pay.
}
lines-tip-fund = Work of the investment fund, which the government cannot cancel: { $class }, { N($circuits, "circuit", "circuits") }, { $km } km. It will bring { $brings } GWh a week. { N($weeks, "week", "weeks") } to go at today's pace, { $due ->
    [no] all of it paid.
   *[yes] and { $cost } to pay.
}
lines-cancel = Cancel the line
lines-none-served = No state lacks power that a line would bring.
lines-none-spare = Power is lacking, but no neighbour has enough to spare for a line. The way out is a power plant in the state itself.
lines-none-tech = The first line needs the technology { $tech }
lines-more = { N($n, "more line", "more lines") }
lines-col-brings = Delivered
lines-col-brings-tip = The power that arrives each week, without what is lost on the way.
lines-col-lack = Unmet
lines-col-lack-tip = The shortage of last week plus what factories are waiting for to switch methods, less the lines under construction.
lines-col-cost = Line
lines-col-cost-tip = The cost of the line, at today's price of construction.
lines-col-plant = Share of a plant, fuel not counted
lines-col-plant-tip = What the part of a steam power plant that gives the same power would cost at the destination, its fuel not counted.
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
line-map-working = In service: it carried { $flow } of the { $capacity } GWh a week it can carry ({ $share }).
line-map-full = At its limit: it carried { $flow } GWh last week and no more fits.
line-map-fought = Cut: a front of the war parts its ends.
line-map-parted = Cut: the border between { $a } and { $b } parts its ends.
line-map-asked = Under construction: ordered today, it begins the next day.
line-map-going-up = Under construction: { $done } done.
line-map-stronger = A stronger line is under construction: { $done } done.
line-map-second = Reinforcing line:
line-map-fund = A project of the investment fund
line-map-works = Open in Works
line-map-joins-two = Once built, the systems of { $a } and { $b } become one, of { $states } states.
line-map-joins-in = Once built, { $state } comes into the system of { $system }, which grows to { $states } states.
line-map-joins-new = Once built, the two states form a system.
line-map-joins-within = Once built, it strengthens the system of { $system }. It joins no other.
line-map-foreign = { $state } is another country's: a line only joins states of one country.
line-map-apart = The two states are not neighbours: a line only joins neighbours.
line-map-served = Neither state lacks power.
line-map-spare = Power is lacking, but the neighbour has none to spare.
line-map-room = The line there can take all that the neighbour has to spare: no other can be ordered here.
lines-anchor = Power lines: { N($offers, "proposal", "proposals") }, { $works } under construction
lines-row-asked = { $line } · ordered today
lines-row-fund = { $line } · fund project
lines-col-line = Line
lines-cancel-loses = Cancelling loses { $paid } already paid.
lines-cancel-free = Nothing has been paid yet: nothing is lost.
lines-unit-power = GWh/week
lines-unit-money = $ million
lines-col-pays = Yearly return, % of the cost ↓
lines-col-pays-tip = What the power delivered is worth in a year, as a share of the cost of the line. The list is in this order, the highest first.
lines-detail = { $what }. It loses { $lost } on the way. Ordered today, ready { $when }.
lines-lost = { $lost } is lost on the way
lines-lack-both = Unmet today: { $unmet } short · { $waiting } factories waiting
lines-lack-unmet = Unmet today: { $unmet }, all of it short
lines-lack-waiting = Unmet today: { $waiting }, all of it factories waiting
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
lines-col-ratio = Line ÷ plant
lines-col-ratio-tip = The cost of the line over that of the share of a plant, fuel not counted. Above 1×, the plant at the destination is cheaper.
lines-plant-none = { $of ->
    [one] The one proposal is no cheaper than a power plant at the destination, its fuel not counted.
   *[other] None of the { $of } is cheaper than a power plant at the destination, its fuel not counted.
}
lines-plant-some = { $n } of { $of } { $n ->
    [one] is
   *[other] are
} cheaper than a power plant at the destination, its fuel not counted
lines-millions = ${ $value } million
lines-costs = Line { $line } · share of a plant at the destination { $plant }
lines-costs-line = Line { $line }
lines-delivers = Delivers { $brings } GWh a week · unmet { $lack } → { $left }
lines-delivers-all = Delivers { $brings } GWh a week · meets all that is short or waiting
lines-delivers-short = Delivers { $brings } GWh · unmet { $lack } → { $left }
lines-delivers-all-short = Delivers { $brings } GWh · meets it all
lines-lack-tip = In GWh a week. Short: the demand that went without power last week. Waiting: what factories will ask for to switch methods, once there is power.
lines-also = Another line to { $state } under construction · { $when }, already off the unmet
lines-also-asked = Another line to { $state } ordered today · { $when }, not yet off the unmet
lines-fund-tip = The country's investment fund gathers part of the profits and of the households' savings, and builds factories and private works. The government neither pays for it nor cancels it.
line-map-parted-ends = Cut: a border parts its ends.
line-map-short = { $delivers } · { $when }
lines-plant-all = Show all { $of }
lines-decides = “Line ÷ plant” tells which of the two to build; “Yearly return” only puts the lines in order.
lines-verdict-plant = A plant in { $state } is { $times }× cheaper, fuel not counted.
lines-verdict-line = The line is { $times }× cheaper than a plant in { $state }, its fuel not counted.
lines-verdict-same = The line and a plant in { $state } cost the same, fuel not counted.
line-map-served-line = Neither state lacks power: no other line can be ordered here.
line-map-outside = { $n } out of view · show
