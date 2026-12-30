# The gold standard: exchange, reserves and capital (Money and debt tab)
points-reason-exchange = Before changing the exchange regime or capital controls
gold-points = { $value } { $n ->
    [one] percentage point
   *[other] percentage points
}
gold-title = Exchange and reserves
gold-regime-float = Floating exchange rate
gold-regime-gold = Gold standard
gold-regime-control = Fixed rate with controls
gold-regime-float-tip = The exchange rate drifts to purchasing-power parity; the interest rate follows inflation and employment.
gold-regime-gold-tip = The exchange rate holds the parity; the reserves' cover sets the interest rate: below the legal cover, it rises beyond what inflation and employment ask for and the bank creates no money.
gold-regime-control-tip = The parity holds, behind exchange control: no cover rule and no exit by it; what the country cannot pay stays blocked abroad in its own currency.
gold-by-rule = decided by the central bank
gold-by-government = set by the government
gold-pending = Asked of the government: { $choice }. Takes effect next week.
gold-regime-by = Regime { $by }.
gold-worth-value = { $share } of its 1925 worth
gold-chart-worth = The currency's worth since this game was opened, % of its 1925 worth. Upward, a stronger currency.
gold-chart-reserves = Reserves since this game was opened
gold-cover-line = The reserves cover { $cover } of the money issued · legal minimum { $legal } · limit for leaving gold { $floor }
gold-cover-line-off = The reserves cover { $cover } of the money issued · legal minimum { $legal } · limit for leaving gold { $floor } · it only weighs on gold
gold-cover-tip = Cover: the central bank's gold and foreign exchange, at the real exchange rate, over the monetary base (the bank's notes and deposits: what the game issued, bonds and credit, plus the rest of the 1925 base). It runs from −1000% to +1000%. The white mark is the legal cover; the red one, the floor.
gold-below-legal = Below the legal cover for { $weeks } { $weeks ->
    [one] week
   *[other] weeks
}:
gold-below-floor-rule = Below the floor for { $weeks } { $weeks ->
    [one] week
   *[other] weeks
}: the central bank leaves gold in { $left } { $left ->
    [one] week
   *[other] weeks
}.
gold-below-floor-defend = Below the floor for { $weeks } { $weeks ->
    [one] week
   *[other] weeks
}: the government holds the parity with the rule's rate and leaves gold only when the reserves (gold and foreign exchange) run out.
gold-below-floor-devalue = Below the floor for { $weeks } { $weeks ->
    [one] week
   *[other] weeks
}: in { $left } { $left ->
    [one] week
   *[other] weeks
} the government moves the parity by { $share } and stays on gold; the count starts again after.
gold-posture = Below the floor
gold-posture-rule = Central bank: leaves gold
gold-posture-fixed = Set by the government
gold-posture-defend = Defend
gold-posture-devalue = Devalue
gold-posture-rule-means = After some weeks below the floor the country leaves gold and the rate floats; the risk premium rises for some years.
gold-posture-defend-means = Holds the parity with the rule's rate until the reserves (gold and foreign exchange) run out: deflation and unemployment instead of a devaluation.
gold-posture-devalue-means = Moves the parity by { $share } and stays on gold: holders of our currency lose, and the cover rises again.
gold-premium = Risk premium
gold-premium-tip = Points an exit from gold left on the bonds' rate; they fall to zero within some years.
gold-reserves = Central bank reserves
gold-reserves-tip = Gold and foreign exchange, in dollars at base prices, as in the balance of payments. The campaign opens with the stocks of December 1925.
gold-reserves-gold = Gold
gold-reserves-fx = In the currency of { ART($country) }
gold-reserves-fx-tip = Foreign exchange of { ART($country) }. It loses value when { ART($country) }'s currency falls, by a devaluation or floating: if its parity rises { $share }, these reserves lose { $loss }.
gold-owed = Our currency in other reserves
gold-owed-tip = What other central banks hold in our currency: it comes off our net reserves and loses value with it.
gold-capital = Private capital
gold-capital-tip = Capital follows the expected return: the rate without the premium, less inflation and the exchange risk. Short-term money leaves faster.
gold-controls = Capital controls
gold-controls-on = on
gold-controls-off = off
gold-controls-tip = With capital controls the country neither lends abroad nor takes new capital, and positions freeze; interest is still paid.
gold-controls-ask-on = Turn capital controls on…
gold-controls-ask-off = Turn capital controls off…
gold-controls-on-means = Turning them on freezes every position, ours abroad and those from abroad here, and stops new capital both ways; the risk premium rises { $points }. A restore point is saved first, if the settings ask for it.
gold-controls-off-means = Turning them off frees the positions: capital follows the rates again, and short-term money may leave fast if the return here is low. A restore point is saved first, if the settings ask for it.
gold-controls-turn-on = Turn controls on
gold-controls-turn-off = Turn controls off
gold-choice-prewar = adhere to gold at the prewar parity
gold-choice-market = adhere to gold at today's rate
gold-choice-float = leave gold and float
gold-choice-control = hold the parity behind exchange control
gold-choice-devalue = devalue and stay on gold
gold-reserves-rest = In { $n } other currencies
gold-capital-abroad-long = Our savers abroad, long term
gold-capital-abroad-short = Our savers abroad, short term
gold-capital-here-long = From abroad, here, long term
gold-capital-here-short = From abroad, here, short term
gold-below-legal-rate = the interest rate is { $points } higher because of the cover;
gold-below-legal-rate-fixed = the government fixed the interest rate, without the cover's addition;
gold-below-legal-stop = the bank creates no money and, in { $left } { $left ->
    [one] week
   *[other] weeks
}, starts withdrawing money.
gold-below-legal-withdrawing = the bank is withdrawing money: { $share } of GDP a year.
gold-reserves-net = Net reserves
gold-reserves-net-tip = Reserves less our currency in other reserves: what is left if others exchanged the currency of ours they hold. The cover counts the gross reserves, without this.

# The exchange regime decision (Agendas)
gold-decision-open = Exchange regime…
gold-decision-title = Exchange regime
gold-decision-no-prewar = The data has no prewar price for this country: it can only join at today's price.
gold-decision-confirm = Confirm
gold-regime-float-is = The government does not choose the rate. It follows the difference between prices here and abroad, and the reserves pay the external deficit.
gold-regime-gold-is = The currency's price is tied to gold. The reserves must cover the share of the money issued that the law asks for.
gold-regime-control-is = The government holds the currency's price and blocks capital from coming in and going out.
regime-as-today = { $regime }, as it is today
regime-today = { $regime } · today
regime-by-folder = The Ministry of Finance decides today. Choosing a regime hands the decision to the government.
regime-by-bank = The central bank decides today. Choosing a regime hands the decision to the government.
regime-by-government = The government decides today.
regime-back-folder = Let the Ministry of Finance decide
regime-back-bank = Let the central bank decide
regime-choose = Choose
regime-cancel = Cancel the choice
regime-pick-prewar = Gold, at the prewar price
regime-pick-market = Gold, at today's price
regime-price-market = Today's price
regime-price-prewar = Prewar price
regime-price-rate = interest rate { $rate }
regime-rate = { $now } → ≈ { $next }
regime-ends = leaves gold in { $weeks } { $weeks ->
    [one] week
   *[other] weeks
} if it stays so
regime-ends-defend = below the limit: held until the reserves run out
regime-ends-devalue = the currency's price falls in { $weeks } { $weeks ->
    [one] week
   *[other] weeks
} if it stays so
regime-row-gain = Gains
regime-row-cost = Loses
regime-row-worth = Currency's worth
regime-row-worth-tip = What the currency is worth today against what it was worth in 1925. Above 100%, it is stronger.
regime-row-rate = Interest a year
regime-row-rate-tip = A forecast with today's reserves and prices. Off gold, the rate follows inflation and employment. On gold, it rises when the reserves cover less than the legal minimum. If the government fixed the rate, it stays where it was put.
regime-row-cover = Reserves, % of money issued
regime-row-cover-tip = How much of the money issued the central bank's gold and foreign exchange cover. It only weighs on gold.
regime-row-money = Money for the treasury
regime-row-money-tip = Whether the central bank may create money to cover the government's deficit.
regime-row-capital = Capital
regime-row-capital-tip = What the regime does to the money that enters and leaves the country looking for a return.
regime-gain-float = The reserves oblige nothing
regime-gain-gold = A fixed price, with no discount for floating
regime-gain-control = A fixed price that does not rest on the reserves
regime-cost-float = Borrowing abroad costs more
regime-cost-gold = The reserves limit the money issued
regime-cost-gold-short = Higher interest and no new money
regime-cost-gold-stopped = No new money
regime-cost-control = Frozen capital and a higher risk
regime-worth-float = Market · { $worth }
regime-worth-gold = Fixed in gold · { $worth }
regime-worth-control = Held by the government at { $worth }
regime-worth-times = { $times } times today's value
regime-cover-float = { $cover } · oblige nothing. They fall when the country pays abroad more than it receives.
regime-cover-control = { $cover } · oblige nothing
regime-cover-floor = { $cover } · below the limit
regime-cover-legal = { $cover } · below the minimum
regime-cover-room = { $cover } · above the minimum
regime-money-lends = May receive: the central bank obeys the government
regime-money-apart = Does not receive: independent central bank
regime-money-stopped = Suspended
regime-capital-float = Moves, at the risk of the float
regime-capital-gold = Moves, without the risk of the float
regime-capital-leaves = Near the limit, capital draws back
regime-capital-flees = Below the limit, capital flees
regime-capital-control = Blocked both ways
regime-limits = On gold: legal minimum { $legal } · limit for leaving gold { $floor }. A forecast with today's reserves and prices.
regime-result-none = The currency's price may move with the market or stay fixed. On gold, the reserves hold it. Under control, the government holds today's price and blocks capital.
regime-result-dearer = If it joins gold with the currency at { $times } times today's value, the same reserves cover { $cover } of the money issued. Debt in foreign currency weighs less.
regime-result-cheaper = If it joins gold with the currency at { $times } of today's value, the same reserves cover { $cover } of the money issued. Debt in foreign currency weighs more.
regime-result-falls = The reserves would cover { $cover }, and the limit for staying on gold is { $floor }. If it stays so for { $weeks } weeks, the country leaves gold: the rate floats, or is held under control if the debt in foreign currency passes { $debt } of GDP.
regime-result-falls-defend = The reserves would cover { $cover }, below the limit of { $floor }. The government ordered the price defended: the country leaves gold only when the reserves run out.
regime-result-falls-devalue = The reserves would cover { $cover }, below the limit of { $floor }. The government ordered a devaluation: if it stays so for { $weeks } weeks, the price in gold moves { $share } and the country stays on gold.
regime-result-short = The reserves would cover { $cover }, and the legal minimum is { $legal }. While they fall short, the central bank creates no money. After { $weeks } weeks it starts withdrawing money, and prices fall.
regime-result-room = The reserves would cover { $cover }, above the legal minimum of { $legal }. If they fall below it, the interest rate rises and no new money is issued.
regime-to-confirm = { $choice } · to be confirmed
regime-when = Takes effect the week after. The game saves a restore point before the change.
gold-choice-float-means = The rate starts following the difference between prices here and abroad, and interest follows inflation and employment again. Coming off gold, holders of our currency lose if it falls, and the risk premium rises for some years.
gold-choice-control-means = The government holds today's price. The reserves oblige nothing, capital is frozen both ways, and what the country cannot pay stays blocked abroad.
gold-choice-rule-means = The central bank decides again: it leaves gold below the limit and returns with low inflation and enough reserves.

# The gold standard's lens and the journal's notice
lens-ties-gold = Gold standard: who is on gold
legend-gold-off = The gold standard is off in this game.
legend-gold-on = On the gold standard
legend-gold-control = Parity behind exchange control
legend-gold-float = Floating exchange rate
legend-gold-count = { $gold } on gold · { $control } under control · { $float } floating
tip-gold-on = On the gold standard: parity { $parity } (1925 = 100), cover { $cover } against a legal { $legal }
tip-gold-control = Parity { $parity } (1925 = 100) behind exchange control
tip-gold-float = Floating exchange rate
journal-gold-title = Gold standard
journal-gold-cause-below = The reserves cover less than the legal cover: by the rule, the rate rises and the bank creates no money. Below the floor, the country leaves gold.
journal-gold-cause-world = Who joined and who left the gold standard in the last twelve months. When the main issuer of a country's foreign exchange leaves, the country may leave with it.
journal-gold-cond-cover = Cover above the legal one
journal-gold-join = { $month } { $year } · { $country } joined the gold standard
journal-gold-leave = { $month } { $year } · { $country } left the gold standard by its cover
journal-gold-contagion = { $month } { $year } · { $country } left the gold standard with the issuer of its foreign exchange
journal-gold-control = { $month } { $year } · { $country } went to hold its parity behind exchange control
journal-gold-devalue = { $month } { $year } · { $country } devalued its parity and stayed on gold
journal-gold-abandon = { $month } { $year } · { $country } left the gold standard by the government's choice
journal-gold-cond-below = Cover below the legal one
