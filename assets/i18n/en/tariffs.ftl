# The government's Trade tab: the tariff by good and by partner (docs/trade.pt-BR.md, section 13).
gov-tab-trade = Trade
cmd-gov-tab-trade = Government: tariff by good and by partner
    .short = Trade
tariff-mean = Mean tariff { $rate }
tariff-mean-tip = The mean tariff is the plain mean of the goods on sale this year, each good weighing the same, before the agreements.
tariff-revenue = Customs revenue { $amount }
tariff-revenue-would = Customs revenue it would collect { $amount }
tariff-off = The tariff that counts is off in this game: the table weighs only on the choice between sellers, and nothing goes to the treasury.
tariff-law = Law: { $law }
tariff-basis = Each good pays the historical rule (the trade law in force, from the 1925 tariff) or the rate the government fixed. A partner's points add to every good's tariff, and the agreements in force hold the result. The AI keeps the historical rule.
tariff-rows = In the table, { $amount } on net imports
tariff-total-tip = In the table: the sum of the Revenue/year column, last week's net imports × 52 times each good's tariff. It follows the rates as you change them.
tariff-total-collected = Customs revenue: what the customs took in last week × 52, the same as in the Budget. It is charged on all that comes in, also on a good the country buys from one partner and sells to another, under the agreements in force.
tariff-total-partners = On the purchases from each partner in { $year }: { $amount }, already within the agreements in force.
tariff-total-partners-so-far = On the purchases from each partner in { $year } so far: { $amount }, already within the agreements in force.
tariff-line = Tariff by good, with imports and revenue per year at 1925 base prices.
tariff-col-good = Good
tariff-col-rate = Tariff
tariff-col-net-imports = Net imports/year
tariff-col-exports = Exports/year
tariff-col-imports = Imports/year
tariff-imports-tip = By good: last week's net imports (what the country bought abroad less what it sold), × 52, at base prices. A good the country exports more than it imports shows a dash. By partner: what was bought from it in the year.
tariff-col-revenue = Revenue/year
tariff-revenue-col-tip = The good's tariff on the net imports beside it: what it would collect in a year. The top shows the sum of this column.
tariff-range = { $low } to { $high }
tariff-fixed-count = { $n } of { $of } fixed
tariff-back-to-rule = Back to the rule
tariff-back-tip = The rate you fixed ends, and the good pays the general rate again: { $rate } today.
tariff-rate-limits = From 0% to 200%. The buttons move one percentage point; a typed rate may have a tenth.
tariff-col-made = Made/year
tariff-made-tip = What the country makes of the good, at last week's pace × 52, at base prices. A dash: nobody makes it here.
tariff-goods-not-made = Not made here
tariff-goods-fixed = Fixed tariff
tariff-goods-by-category = By group
tariff-goods-search-hint = E.g. coal
tariff-goods-one-rate = One tariff for all:
tariff-goods-apply = { $n ->
    [1] Apply to 1 good
   *[other] Apply to { $n } goods
}
tariff-goods-made = The country makes { $value } a year.
tariff-goods-open = Click to see the good in Economy › Goods.
tariff-goods-no-market = Nobody in the country makes, buys or sells this good.
tariff-goods-effect = The tariff brings revenue to the treasury and, where the country has makers of its own, moves purchases from foreign ones to them. It does not change the price plants pay.
tariff-goods-effect-tip = Each market has a single price for a good, home-made and imported alike: a lower tariff does not make the input cheaper, nor a higher one dearer. Between makers at home and abroad, what counts is the mean tariff of the goods the same kind of industry makes, not this good's alone.
tariff-partners = By partner
tariff-partners-basis = The country's { $n } largest partners, by purchases and by sales, in { $year }, at base prices, plus those with an adjustment and those picked by name.
tariff-partners-basis-so-far = The country's { $n } largest partners, by purchases and by sales, in { $year } so far (the first year has not closed yet), plus those with an adjustment and those picked by name.
tariff-partners-none = No trade with another country yet; pick one by name to adjust its tariff.
tariff-col-partner = Partner
tariff-col-agreement = Agreement in force
tariff-col-points = Adjustment
tariff-col-effective = Effective tariff
tariff-agreement-none = none
tariff-points = { $sign }{ $n } { $n ->
    [one] point
   *[other] points
}
tariff-points-none = no adjustment
tariff-points-tip = Points on every good's tariff for this partner: positive, a surcharge; negative, a preference. From −100 to +100 points. The effective tariff is the mean of the goods, already within the agreements in force.
tariff-limit-cap = The agreement caps the tariff at { $rate }: the surcharge above it does not count.
tariff-limit-union = The customs union charges this partner no tariff: the surcharge does not count.
tariff-breach-cap = Going past { $rate } with { ART($partner) } ({ $points }) breaks the tariff clause of the agreement in force: your general reputation for honouring agreements falls, { ART($partner) } gains a cause against you and the clause no longer holds between you. A restore point is written first.
tariff-breach-union = Charging { ART($partner) } a tariff ({ $points }) breaks the customs union of the agreement in force: your general reputation for honouring agreements falls, { ART($partner) } gains a cause against you and the union no longer holds between you. A restore point is written first.
tariff-breach-confirm = Break the clause
tariff-breach-cancel = Cancel

## Embargo (decision CT6), in the Agendas
embargo-open = Trade embargo ({ $n } in force)
embargo-title = Trade embargo
embargo-basis = A rare decision: an embargo closes all trade with a country, both ways, while it stands. Choose the country by name; the decision asks for confirmation.
embargo-impose = Impose an embargo
embargo-on = Embargo on { ART($country) }
embargo-explain = Embargo on { ART($country) }: trade between the two closes both ways from next week.
embargo-trade = Last year the country sold { $sold } to { ART($country) } and bought { $bought } from it.
embargo-trade-so-far = This year so far the country sold { $sold } to { ART($country) } and bought { $bought } from it.
embargo-lifted-slowly = Lifted, trade comes back slowly (about six months to rebuild the network).
embargo-restore-point = A restore point is written first.
embargo-already = The country already holds an embargo on { ART($country) }.
embargo-yes = Impose the embargo
embargo-no = Cancel
embargo-sent = Order sent: the embargo on { ART($country) } holds from next week.
embargo-lift-sent = Order sent: the embargo on { ART($country) } ends next week.
embargo-in-force = Embargoes in force ({ $n })
embargo-none = No embargo in force, neither by the country nor on it.
embargo-by-us = Our embargo on { ART($country) }
embargo-on-us = Embargo by { ART($country) } on us
embargo-on-us-note = Only who imposed it can lift it; trade between the two stays closed.
embargo-lift = Lift…
embargo-lift-explain = Lift the embargo on { ART($country) }: trade comes back slowly, about six months to rebuild the network.
embargo-lift-yes = Lift
embargo-lift-no = Keep
