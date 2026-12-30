# The works (D8), in the government window: how the queue goes, the public works, the private
# ones and ordering a new work.

gov-tab-works = Works
cmd-gov-tab-works = Government: works
    .short = Works
works-stat-public = Public works
works-stat-private = Private works
works-stat-left = Left to pay
works-stat-pace = Last week's pace
works-stat-end = The queue ends in
works-held-none = Nothing holds the queue back: each work gets its full share of points.
works-held-cement = Holding the queue back: cement is short ({ $met } of the order met). Every work goes slower until it comes.
works-held-steel = Holding the queue back: steel is short ({ $met } of the order met). Every work goes slower until it comes.
works-held-price = Holding the queue back: construction costs { $price } of its base price, because the queue is long.
works-held-cash = Holding the queue back: the treasury pays in arrears ({ $paid } of the payroll paid), { $short } short of paying in full again; no new public work starts until then.
works-queue = Public works: { $n }
works-basis = When materials run short, the works at the top get points first.
works-order-arrival = Order of arrival (rule)
works-order-mine = My order
works-only-mine = Only my list (the rule proposes no new work)
works-weights = What the rule builds
works-weights-note = The weight of each kind divides the money for new works.
works-progress-tip = { $done } of { $points } construction points delivered.
works-none = No public work in the queue.
works-col-building = Work
works-col-state = State
works-col-progress = Progress
works-col-ready = Ready in
works-col-has = Has
works-col-cost = Cost
works-fixed = { $building } (position fixed)
works-ready-month = { $month } { $year }
works-ready-tip = { N($weeks, "week", "weeks") } with last week's construction points, after the works ahead of it; { $full } if nothing held the queue back. { $cost } left to pay.
works-ready-far = over 10 years
works-ready-far-tip = With last week's construction points it is not ready within 10 years: the works ahead of it get theirs first. { $cost } left to pay.
works-stopped-tip = It gets no points while the territory is occupied. { $cost } left to pay.
works-cancel = Cancel the work
works-queue-any-state = Any state
works-queue-any-kind = Any building
works-queue-tip = { $n } works alike, one after another. { $cost } left to pay in all. The first: { $first }
works-cancel-many = How many to take out:
works-cancel-all = All { $n }
works-cancel-type = Or type how many
works-cancel-range = Type a number from 1 to { $n }.
works-cancel-lost = { $points } points already delivered are lost, worth about { $cost }.
works-cancel-free = No construction point has been delivered to them yet: nothing is lost.
works-cancel-elsewhere = The queue has other works like these further down: those last ones leave first.
works-cancel-yes = Cancel { N($n, "work", "works") }
works-move-some = Move the first
works-move-to = to place
works-keep = Keep it
works-private-show = Show { N($n, "private work", "private works") } of the same queue
works-private-hide = Hide { N($n, "private work", "private works") }
works-private-note = Private projects share builders. The government cannot move or cancel them.
works-new = Order a work
works-new-note = The work joins the end of your order at once, if the rule allows it. The date for each state counts the works already ahead of it.
works-new-here = Only what fits in { $state }
works-new-everywhere = Every state
works-new-here-none = Nothing the rule accepts now fits in this state.
works-new-step-building = 1. What to build
works-new-step-state = 2. Where to build: { $building }
works-kind = { $building } · { $states ->
    [one] 1 state
   *[other] { $states } states
} · from { $cost }
works-levels-queued = { $levels } +{ $queued }
works-order = Order it
works-nothing-buildable = No work the rule allows now.
works-asked-row = Asked for: { $building } in { $state }. It joins the queue with the next day.
works-new-public = Public works
works-new-factories = State factories
works-new-factories-note = The treasury pays the work, and the levels are the state's: their profit or loss goes to the budget, and they do not close for losses (only you close them, in the state's panel). The factory runs the method of the country's other plants of the kind, or the one the government fixed.
works-search = Search a building
works-search-none = No building by that name.
works-sector = { $marker } { $sector } · { $n }
works-fits = { $states ->
    [one] fits 1 state
   *[other] fits { $states } states
}
works-from = from { $cost }
works-up = Up one line. With Shift, to the top.
works-down = Down one line. With Shift, to the end.
works-to-top = To the top of the list
works-to-end = To the end of the list
