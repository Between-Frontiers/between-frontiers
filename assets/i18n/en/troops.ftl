# The troops' screen, over the map: where the men stand and where to send them.
troops-title = Troops
troops-close = Close the troops
troops-close-tip = Back to the map. What is chosen is dropped; the orders given stand.
troops-back = Back
troops-sides = us { $men } · them ≈{ $enemy }
troops-sides-map = { $men } · ≈{ $enemy }
troops-density = { $n } men per km, { $how ->
    [thin] too few to hold (firm with { $full })
    [crowded] more than helps to hold
   *[enough] enough to hold
}
troops-density-tip = With fewer than { $full } men per km, an enemy that breaks the line advances faster. Above { $dense }, more men hold no better.
troops-attack = Attack
troops-hold = Hold
troops-coming = +{ $men } on the way
troops-coming-in = +{ $men } on the way, the first in { $weeks ->
    [1] 1 week
   *[other] { $weeks } weeks
}
troops-sign-empty = No troops
troops-sign-over = No line to defend
troops-sign-lost = Lost ground
troops-sign-lost-reinforced = Lost ground · the reserve sent men
troops-sign-fewer = Fewer men than the enemy
troops-sign-crowded = Too many men for this line
troops-sign-goal = { $men } short of the goal
troops-gap = Line with no front · { $enemy }
troops-gap-km = { $km } km
troops-gap-act = Cover it: choose the states on the map
troops-new = New front
troops-new-against = Against { ART($enemy) }
troops-reserve = Reserve
troops-reserve-tip = Each week part of the reserve goes to the front that loses ground.
troops-idle = No front
troops-idle-tip = They neither fight nor reinforce: they wait for your order.
troops-over = Occupied land · { $enemy }
troops-under-way = On the way
troops-count = { $army ->
    [contingents] { $n ->
        [1] 1 contingent
       *[other] { $n } contingents
    }
   *[other] { $n ->
        [1] 1 division
       *[other] { $n } divisions
    }
}
troops-count-men = { $count } · { $men } men
troops-none-here = Nobody here.
troops-kind = { $unit }, generation { $n } · { $size }
troops-mixed = Mixed · { $size }
troops-size-large = 20 thousand or more each
troops-size-middle = 10 to 19 thousand each
troops-size-small = up to 9 thousand each
troops-choose = Choose { $n }
troops-choose-all = All chosen
troops-choose-more = { $n } more
troops-open = One by one ›
troops-cohesion-group = cohesion { $share }
troops-cohesion-least = cohesion { $share }, the least { $least }
troops-step = Step
troops-step-all = All
troops-step-other = other
troops-chosen = { $chosen } chosen · { $men } men
troops-chosen-tip = Of a group, those with the most cohesion go first.
troops-send = Send to…
troops-send-back = Close the places
troops-clear = Clear
troops-send-title = Send { $men } men
troops-pick-hint = Choose how many to send, in a group of a place. Then click where to, on the map or in the list.
troops-aim-hint = Click where to, on the map or under "Send to…".
troops-order-last = { $count } to { $place }
troops-undo = Undo
troops-undo-tip = Only until the week turns: once they leave, they take another order on arrival.
troops-legend = ≈ enemy men, of the last week read
troops-here = Send here
troops-here-now = Send here · at once
troops-then = Comes to { $men }
troops-then-km = { $n } per km
troops-theatre-what = Off the fronts, in the theatre.
troops-destination = Destination
troops-here-weeks = Send here · { $weeks } wk
troops-here-undated = No date of arrival
troops-here-none = No way there
troops-origin = From here
troops-slip-title = { $men } men → { $place }
troops-col-place = Place
troops-col-now = Today
troops-col-coming = On the way
troops-col-after = After
troops-enemy = Enemy: ≈{ $men } men
troops-reserve-week = The reserve can send each week, to fronts that lose ground: { $now } → { $after }.
troops-arrives-now = Holds at once, with no journey.
troops-arrives = They arrive by { $date }.
troops-arrives-undated = No date of arrival: the way is closed.
troops-lost = { $n } with no way there: they stay.
troops-holds-distance = What takes longest is the distance.
troops-holds-embark = What takes longest is embarking: { $ports ->
    [0] no port
    [1] 1 port
   *[other] { $ports } ports
} in { $theatre }.
troops-holds-land = What takes longest is landing: { $ports ->
    [0] no port
    [1] 1 port
   *[other] { $ports } ports
} in { $theatre }.
troops-holds-cut = The enemy closes the sea at { $zone } ({ $by }).
troops-after-leaving = It can be undone until the week turns. After that, they take another order on arrival.
troops-reading = Working out the journey…
troops-confirm-empty = { $place } is left with nobody: the enemy walks in.
troops-confirm-title = Confirm the order
troops-confirm-yes = Send them
troops-confirm-no = Do not send
troops-front-line = { $enemy } · { $km } km · { $count }
troops-redraw = Redraw
troops-way = { $from } → { $to }
troops-way-left = already left
troops-way-back = Call back
troops-goal = Goal, in thousands of men
troops-goal-tip = The government sends men here, from where there are more than wanted, up to the goal. The least is 5 thousand. Those pinned stay.
troops-goal-set = Set the goal
troops-goal-none = No goal
troops-goal-today = Today: { $men } men, no goal
troops-goal-now = Goal: { $men } men
troops-goal-short = { $men } men short.
troops-goal-met = The goal is met, with those on the way.
troops-new-size = Size of the new ones, in thousands of men
troops-new-size-tip = Men of each contingent formed from now on, in thousands. Those there are do not change.
troops-search = Name or number
troops-order-cohesion = Cohesion
troops-order-men = Men
troops-order-number = Number
troops-number = No. { $id }
troops-page = { $page } of { $pages }
troops-hidden = { $n } chosen out of sight
troops-range-tip = With Shift, chooses up to the last one clicked.
troops-merge = Join
troops-merge-said = { $n } → 1 of { $men } · cohesion { $from } → { $to }, back in about { $weeks } weeks.
troops-split = Split in { $parts }
troops-split-short = In { $parts }
troops-split-no = To cut: { $why }
troops-regroup = Level
troops-regroup-tip = Makes the { $n } chosen again, all of one size.
troops-name = Name it
troops-disband = Disband…
troops-disband-ask = { $count }, { $men } men: the equipment goes back to the depot and the men go home. It cannot be undone.
troops-disband-yes = Disband
troops-disband-no = Keep
troops-pin = Pin here
troops-unpin = Unpin
troops-pin-tip = Pinned, it does not leave to meet the goal of another theatre.
troops-pinned = { $name } · pinned
troops-front-held = On a front they are neither joined nor split.
troops-to-reserve = Send to the reserve
troops-link = Open the troops on the map ›
troops-link-tip = The fronts, the reserve and the journeys, over the map.
troops-front-click = Click to open the troops of this front.
