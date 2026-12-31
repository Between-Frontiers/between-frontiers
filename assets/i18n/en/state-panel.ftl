## State panel: the state clicked on the map, with its country above
state-panel-country = { $country } ›
state-panel-up = Back to the country
state-panel-none = The simulation does not run this state.
state-panel-colony = Colony
state-panel-gdp = GDP (estimated)
state-panel-gdp-note = share of the country's GDP by household income
state-panel-income = Income per head
state-panel-income-own-food = { $food } of it in food they grow
state-panel-hand-pay = land { $land } · towns { $town }
state-panel-hand-pay-label = Weekly wage
state-panel-hand-pay-tip = What a hand earns. Farms weigh their machines against what the land pays in the whole country, averaged over a year.
state-panel-urban = Urbanization
state-panel-buildings = Buildings: { N($levels, "level", "levels") } ({ $state } state), { $output } of output a year
state-panel-switch-month = Methods reviewed in { $month } · gradual change
state-panel-no-buildings = No buildings.
state-panel-plant = { N($levels, "level", "levels") } · { N($workers, "worker", "workers") }
state-panel-more = and { $n } more kinds of building (Economy › Buildings)
state-panel-works = Under construction here: { $public } public, { $private } private
state-panel-deposits = Known deposits
state-panel-no-deposits = No known deposits.
state-panel-deposit = { $resource } { $size }/5
state-panel-employed = At work in plants and for the state
state-panel-employed-share = { $share } of the labour force
state-panel-subsistence = On their own plot
state-panel-subsistence-note = peasants with no job in a plant, living off what they grow
state-panel-unemployment = Unemployment (without peasants)
state-panel-unemployment-note = { $n } without a job, among those who are not peasants
state-panel-search = Search a building in this state
state-panel-search-none = No building by that name here.
state-panel-owned = the state's: { $levels ->
    [one] 1 level
   *[other] { $levels } levels
}; its profit or loss is the treasury's
state-panel-close = Close the state's levels…
state-panel-close-what = Closes the state's { $levels ->
    [one] level
   *[other] { $levels } levels
} of { $building } here: the workers lose their posts and the treasury no longer gets the profit, or covers the loss. It cannot be undone; a restore point is saved first if the Settings ask for it.
state-panel-close-yes = Close the state's levels
state-panel-close-no = Keep
# The resistance in occupied land.
state-panel-resistance = Resistance against { ART($by) }
state-panel-resistance-support = Popular support
state-panel-resistance-armed = Armed fighters
state-panel-resistance-week = Last week, ambushes killed or wounded { $occupier } of the garrison, and the resistance lost { $fighters }.
state-panel-resistance-note = Support follows the people's hostility to the occupier, little by little, and only some of those who back it take up arms. Each fighter calls for more garrison.
# The hands that are short (EW1).
state-panel-uniform = In uniform, by the trade they left
state-panel-uniform-others = Other trades
state-panel-uniform-note = In brackets, the share of each trade of the state that is in uniform.
state-panel-scarcity = Short of hands
state-panel-scarcity-manual = Empty manual jobs
state-panel-scarcity-manual-note = { $empty } of { $places } jobs for farm labourers and labourers
state-panel-scarcity-factor = Wage from the shortage
state-panel-scarcity-wage = Wages' share
state-panel-scarcity-wage-note = How much of the value made goes to wages, from the building that pays least to the one that pays most: without the shortage and with it.
state-panel-scarcity-relative = Wage against the average
state-panel-scarcity-relative-note = × 1 is the country's average, colonies included. This is the wage investors and changes of method weigh here: above the average, a building that employs many people earns less and machines pay off sooner.
state-panel-scarcity-pull = Pull on migrants within the country
state-panel-scarcity-pull-note = Immigration from abroad follows the empty manual jobs of the whole territory, not of this state alone.
state-panel-scarcity-none = No empty job in the buildings here.
state-panel-scarcity-by-prof = Empty jobs by profession
state-panel-scarcity-closed = A new building that asks for a profession with { $limit } or more of its jobs empty cannot hire from the others: it opens only if there are enough idle hands.
# Selling the state's levels (rule `state_sales`).
state-sale-start = Sell the state's levels…
state-sale-change = Change the sale…
state-sale-stop = Stop the sale
state-sale-yes = Put on sale
state-sale-no = Cancel
state-sale-open = On sale: { $sold } of { $asked } levels sold, { $money } received. Lowest price: { $floor } of the cost.
state-sale-levels = Levels to sell
state-sale-levels-tip = A twelfth of the order goes on sale each month, one level at least, at the month's price.
state-sale-floor = Lowest price, as a part of what the level costs to replace
state-sale-floor-tip = Below it the month's lot does not go and the order waits. Nobody pays more than the level costs to replace.
state-sale-worth = A level costs { $cost } to build and is worth { $worth } today.
state-sale-worth-tip = It earns its owner { $yearly } a year, and the country's fund asks { $least } a year: the price is the one divided by the other. Where fares are low for what it cost to build, as on the railway, a level goes cheap.
state-sale-pace = Today { $n ->
    [one] 1 level goes
   *[other] { $n } levels go
} a month: { $months ->
    [one] 1 month
   *[other] { $months } months
} to the last one, and { $total } in all.
state-sale-buyer = { $who }: { $n ->
    [one] 1 level
   *[other] { $n } levels
} a month, at { $price } each
state-sale-own-fund = The country's investment fund
state-sale-abroad = Foreign capital ({ $country })
state-sale-buyers-more = and { $n ->
    [one] 1 more buyer
   *[other] { $n } more buyers
} from abroad
state-sale-gives-up = The treasury gives up { $money } of profit a year.
state-sale-years = What comes in now is worth { $years } years of that profit.
state-sale-rid-of = The treasury is rid of { $money } of losses a year.
state-sale-works = The country's fund puts { $money } a month into the purchase instead of new works: the cost of { $works } levels of this building.
state-sale-groups = It is { $part } of the state's capital. For: { $for }. Against: { $against }. If all goes within a year, January's legitimacy changes by { $effect }.
state-sale-groups-tip = Each group weighs the sale as it weighs the state's ownership in a law, by its political weight.
state-sale-nobody = nobody
state-sale-movement = There is already a movement for nationalization: while there is unemployment, the sale makes it grow.
state-sale-planned = In a planned economy no buyer is independent of the state.
state-sale-law = See the law on ownership
state-sale-occupied = The enemy holds the state: nobody buys.
state-sale-no-level = The state has no level of this building left here.
state-sale-loss = It runs at a loss: nobody buys. Change the method or close it.
state-sale-no-money = No buyer has the money for a level this month: the sale waits.
state-sale-below = Worth { $worth } of its cost today, and the lowest price is { $floor }: lower it or change the method.
