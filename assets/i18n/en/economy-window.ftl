## Economy window: what the country has built
cmd-window-economy = Economy: buildings and works
    .short = Economy
economy-title = Economy
economy-tab-buildings = Buildings
economy-waiting = The figures arrive at the end of the first week.
economy-basis = Annual output and profit at this month's prices. Use = capacity in operation.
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
economy-none = No buildings in this sector.
economy-goto-state = Open the state panel
economy-tab-methods = Methods
methods-basis = How each building produces. Under the historical rule the owners pick the method that earns most on its capital and switch once a year if another earns 10% more, the country's investment fund paying the equipment. Figures per level and per year, at this month's prices.
methods-gradual = Gradual switching: each state reviews its methods in one month of the year. This month { $now } { $now ->
    [one] state did
   *[other] states did
}, next month { $next }, of the country's { $states }.
methods-none = The country has no building with more than one method.
methods-kind = { $building } · { $levels }
methods-best = Owners would pick today, where the state has transport and power: { $method }
methods-best-none = No method runs today: an input is missing from the market.
methods-owners-pick = owners' pick today
methods-needs = needs { $tech }
methods-not-yet = not available yet
methods-inputs = Uses
methods-outputs = Makes
methods-jobs = Employs
methods-profit = Owners' profit
economy-state-firms = State firms: { N($levels, "level", "levels") } (their profit and loss go to the treasury)
economy-state-firm-name = { $building } · state
methods-who = Who picks the method:
methods-rule = Historical rule (the owners)
methods-fixed = Fixed by the government
methods-fixed-off = In this game the owners choose the production method. The government cannot fix it.
methods-fixed-can = The government may fix one method for every plant of this building in the country. Plants switch { $when }, the investment fund paying the equipment ahead of new works; the owners lose the profit of the difference.
methods-fixed-laissez = Under laissez-faire the government fixes no method. Change the ownership law (Laws) to fix one.
methods-own = { $count ->
    [one] { $own } of the { $all } levels is the state's: you pick its method.
   *[other] { $own } of the { $all } levels are the state's: you pick their method.
} { $private ->
    [0] {""}
    [one] The other one is private and picks its own under laissez-faire.
   *[other] The other { $others } are private and pick their own under laissez-faire.
}
methods-own-when = The switch starts { $when } and the treasury pays for it.
methods-own-done = The state's levels already run this method.
methods-own-progress = { $on } of { $own } switched; waiting for their machines: { $coming }.
methods-own-cash = Not started for lack of cash in the treasury: { $n }.
methods-own-cannot = Without the technology, inputs, power or transport where they are: { $n }.
methods-fixed-now = Fixed: { $method }. States that already run it: { $on } of { $states }; the rest switch { $when }, as the investment fund pays the equipment.
methods-fixed-when-january = in January
methods-fixed-when-turn = in the month each state reviews its methods
methods-fixed-when-monday = from next Monday on
methods-fixed-resting = Suspended by the law: under laissez-faire the fixed method does not hold, and the owners choose until the ownership law changes.
methods-fixed-badge = fixed by the government
methods-fix-this = Fix
economy-search = Search a building or a state
economy-place-all = All states
economy-place-metropole = Metropole
economy-place-colonies = Colonies
economy-state-owned-name = { $building } · { $levels } the state's
