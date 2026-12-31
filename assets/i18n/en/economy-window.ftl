## Economy window: what the country has built
cmd-window-economy = Economy: buildings and works
    .short = Economy
economy-title = Economy
economy-tab-buildings = Buildings
economy-waiting = The figures arrive at the end of the first week.
economy-basis = Annual output and profit at last week's prices. Use = capacity in operation.
economy-group-all = All
economy-group-chip = { $group } · { $levels }
economy-col-building = Building
economy-col-levels = Levels
economy-col-workers = Workers
economy-col-output = Output
economy-col-use = Use
economy-col-profit = Profit
economy-col-states = States
economy-levels-building = { $levels } +{ $building }
economy-building-note = The “+” after the levels counts those under construction ({ $n } in the country).
economy-none = No buildings match the filters.
economy-goto-state = Open the state panel
methods-basis = Figures of one level over a year, at last week's prices, with the country's wage and mean productivity.
economy-missing = Public services the country does not have yet
economy-none-yet = { $building }: none yet.
economy-build-first = Build
economy-no-work-offered = The works do not offer it today.
economy-public = Public services
economy-public-note = The state picks the method and pays for it; there are no owners and no profit.
economy-filter-better = Better method ({ $n })
economy-filter-better-tip = Only the buildings where another available method would earn more than the one some state uses; among public services, those that would deliver more.
economy-filter-other = Can switch ({ $n })
economy-filter-other-tip = Only the buildings with another method the country knows and whose inputs the market has.
economy-sort-gain = Sort by gain
economy-sort-gain-tip = First the buildings whose owners would earn most more a year if every state used the method that pays best today.
methods-see = see
methods-see-tip = Opens the page of the method in use, with what each switch would come to in a year.
methods-numbers = See numbers
methods-in-use = in use in { $on } of { N($states, "state", "states") }
methods-in-use-here = in use in this state
methods-free = available, not in use
methods-short = an input is short in the market
methods-short-why = The market fills only part of the orders: { $goods }.
methods-short-good = { $good } ({ $share })
methods-level = One level, a year
methods-level-cost = Cost: { $value }
methods-level-profit = Owners' profit: { $value }
methods-level-makes = Delivers: { $value }
methods-level-uses = Uses: { $value }
methods-level-hands = Jobs: { $value }
methods-cost = Cost to the state and the users
methods-single = It is the only method of this building: there is nothing to choose.
methods-who-owners = The owners pick, unless the government fixes a method. The country's investment fund pays for the switch.
methods-who-public = The state picks. The country's investment fund pays for the switch; the treasury and the users pay for the service, as the law says.
methods-reach = Fixing holds for { $states ->
    [1] the only state
   *[other] the { $states } states
} with this building.
methods-fixed-on = Already on the fixed method: { $on } of { N($states, "state", "states") }.
methods-when-state = This state reviews its methods in { $month }.
methods-when-january = Switches happen in January.
methods-when-first = In the first year of the game nobody switches methods.
methods-when-levels = The switch goes level by level, as the machines arrive.
methods-click-see = Click to open the method's page.
methods-do-research = See in Research
methods-do-fix = Fix in the whole country
methods-do-law = Change the ownership law
methods-do-release = Hand back to the owners
methods-do-release-public = Stop fixing it
methods-gradual = Gradual switching: each state reviews its methods in one month of the year. This month { $now } { $now ->
    [one] state did
   *[other] states did
}, next month { $next }, of the country's { $states }.
methods-best-none = No method runs today: an input is missing from the market.
methods-owners-pick = owners' pick today
methods-needs = needs { $tech } at the industrial stage (today: { $stage })
methods-not-yet = not available yet
methods-inputs = Uses
methods-outputs = Makes
methods-jobs = Employs
methods-profit = Owners' profit
economy-state-firms = State firms: { N($levels, "level", "levels") } (their profit and loss go to the treasury)
economy-state-firm-name = { $building } · state
methods-fixed-off = In this game the owners choose the production method. The government cannot fix it.
methods-fixed-laissez = Under laissez-faire the government fixes no method.
methods-fixed-laissez-public = Under laissez-faire the government does not impose one method on the whole country: in each state, the service keeps the one that yields most.
methods-own = { $count ->
    [one] { $own } of the { $all } levels is the state's: you pick its method.
   *[other] { $own } of the { $all } levels are the state's: you pick their method.
} { $private ->
    [0] {""}
    [one] The other one is private and picks its own under laissez-faire.
   *[other] The other { $others } are private and pick their own under laissez-faire.
}
methods-own-pays = The treasury pays for the switch of the state's levels.
methods-own-done = The state's levels already run this method.
methods-own-progress = { $on } of { $own } switched; waiting for their machines: { $coming }.
methods-own-cash = Not started for lack of cash in the treasury: { $n }.
methods-own-cannot = Without the technology, inputs, power or transport where they are: { $n }.
methods-when-order = The fixed method starts next Monday.
methods-fixed-resting = Suspended by the law: under laissez-faire the fixed method does not hold, and the owners choose until the ownership law changes.
methods-fixed-badge = fixed by the government
economy-search = Search a building or a state
economy-place-all = All states
economy-place-metropole = Metropole
economy-place-colonies = Colonies
economy-state-owned-name = { $building } · { $levels } the state's

# The page of a method: what the switch comes to in a year (method_sheet.rs)
ahead-back = Back to the buildings
ahead-reading = Reading a year ahead…
ahead-in-use = It is the method in use already: nothing changes.
ahead-none-built = The country has none of this building yet: nothing changes.
ahead-none-own = None of the levels here is the state's: the order would change nothing.
ahead-no-shortage = No shortage or steep rise in sight
ahead-short-states = { $good } runs short in ≈ { $n } of { $states } states
ahead-short-country = { $good } runs short in the country
ahead-dear-states = { $good } tends to get much dearer in ≈ { $n } of { $states } states
ahead-dear-country = { $good } tends to get much dearer
ahead-build = Build: { $building }
ahead-col-good = Good · change a year
ahead-col-left = Missing or left over, a year
ahead-col-price = Price · without → with the switch
ahead-uses-more = Uses ≈ { $n } more
ahead-uses-less = Uses ≈ { $n } less
ahead-makes-more = Makes ≈ { $n } more
ahead-makes-less = Makes ≈ { $n } less
ahead-missing = { $n } missing
ahead-spare = { $n } left over
ahead-even = balanced
ahead-then = ≈ { $left }
ahead-without = without the switch: { $left }
ahead-lacks = Short in ≈ { $n } of { $states } states
ahead-lacked = Short already in { $n } of { $states } states
ahead-no-lack = Not short
ahead-worst = Worst: { $state }
ahead-dearest = Highest rise: { $state }
ahead-more-states = and { $n ->
    [one] another state
   *[other] { $n } other states
}
ahead-falls-much = tends to fall a lot
ahead-falls = tends to fall
ahead-same = about the same
ahead-rises = tends to rise
ahead-rises-much = tends to rise a lot
ahead-doubles = tends to more than double
ahead-price = { $still } → ≈ { $then } of usual
ahead-brief = { $word } · { $still } → ≈ { $then }
ahead-how = Who picks, who pays and when
ahead-hands = Jobs with the switch complete: { $n }
ahead-profit = Difference in the owners' profit a year, if prices stayed as today
ahead-profit-note = The switch moves prices, and the profit with them.
ahead-left-out = Only the direct effect of this switch, complete, a year ahead. The rest of the economy and the world abroad move prices too, and that is not counted.
