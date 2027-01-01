# Notices between the two bars at the top: the stack, the sheet of each and the page in the Agendas.

notices-name = Notices
notices-remove = Take off the stack
notices-fold = Fold into the icon
# On the disc: the time left to answer, in few letters.
notices-left-days = { $n ->
    [0] today
    [1] 1 day
   *[other] { $n } days
}
notices-left-weeks = { $n ->
    [0] < 1 wk
   *[other] { $n } wk
}
notices-more = { $n ->
    [one] 1 more notice
   *[other] { $n } more notices
}
notices-open-all = See them all
notices-history-title = Notices of this session
notices-history-none = No notice since the campaign was opened.
notices-nature-asks = Awaits an answer
notices-nature-bad = Going badly
notices-nature-own = Change
notices-nature-good = Good news
notices-since = { $nature }, since { $date }
notices-on = { $nature }, { $date }
notices-and-more = { $n ->
    [one] and 1 more
   *[other] and { $n } more
}

## Where the notice leads
notices-go-entry = See in the Agendas
notices-go-proposal = See the proposal
notices-go-surrender = See the surrender
notices-go-demand = See the demand
notices-surrender = { ART($country, caps: 1) } { V($country, "surrenders", "surrender") }
notices-surrender-line = { V($country, "It accepts", "They accept") } being annexed by your country. If you accept, the war ends.
notices-yields = { ART($country, caps: 1) } { V($country, "asks", "ask") } for peace
notices-yields-line = { V($country, "It yields", "They yield") } what is in the agreement and { V($country, "asks", "ask") } nothing in return. If you accept, the war ends.
notices-peace = { ART($country, caps: 1) } { V($country, "proposes", "propose") } peace
notices-peace-line = If you accept, the war ends.
notices-answer-by = { $days ->
    [0] Answer by { $date } (today).
    [1] Answer by { $date } (1 day).
   *[other] Answer by { $date } ({ $days } days).
}
notices-go-war = Open the War window
notices-go-fleet = Open the Navy
notices-go-supplies = See the supplies
notices-go-mobilize = See the mobilization
notices-go-money = See Money
notices-go-debt = See Debt
notices-go-budget = See the Budget
notices-go-payroll = See the payroll
notices-payroll-late = State payroll in arrears
notices-payroll-late-line = Cash is low: the state pays { $share } of the wages. The rest is lost.
notices-payroll-paid = State payroll paid in full
notices-payroll-paid-line = The state pays its wages in full again.
notices-go-history = See the historical track
notices-go-research = Open Research
notices-go-tech = See the technology
notices-go-works = See the Works
notices-go-line = Open the border
notices-go-laws = See the Laws
notices-go-trade = See on the trade map

## Several of one kind
notices-many-agenda-against = { $n } agendas against us
notices-many-push-against = { $n } peoples press for war against us
notices-many-border-refused = { $n } border changes did not happen
notices-many-order-refused = { $n } works did not begin
notices-many-partner-left = { $n } pacts broken
notices-many-table-answer = { $n } answers to our proposals
notices-many-trade-deal = { $n } pieces of news of trade agreements
notices-many-law = { $n } new laws
notices-many-character = News of { $n } characters
notices-many-technology = { $n } technologies ready for industry
notices-many-large-work = { $n } large works completed

## What each notice tells
notices-answer-weeks = { $weeks ->
    [0] Answer this week.
    [1] Answer within 1 week.
   *[other] Answer within { $weeks } weeks.
}
notices-refused-line = Ours to declare or back down.
notices-offer-line = A folder of the government asks for your signature.
notices-war-allies = { $allies ->
    [1] With 1 ally.
   *[other] With { $allies } allies.
}
notices-mobilized-line = We have not.
notices-agenda-line = { $name }, { $weight }.
notices-crowd-cause = { $country }: shares fell { $fall } or more from their peak.
notices-partner-left-line = { ART($country, caps: 1) } left the agreement.
notices-table-signed = { ART($country, caps: 1) } signed
notices-deal-union = Customs union in force with { ART($country) }
notices-deal-tariffs = Tariff agreement in force with { ART($country) }
notices-deal-theirs = Their mean tariff on us: { $change }
notices-deal-ours = Our mean tariff on them: { $change }
notices-deal-later = Five months of agreement with { ART($country) }
notices-deal-exports = Exports per year, { $last } → pace of { $year }: { $change }
notices-deal-imports = Imports per year, { $last } → pace of { $year }: { $change }
notices-table-refused = { ART($country, caps: 1) } refused our proposal
notices-table-lapsed = { ART($country, caps: 1) } did not answer
notices-table-failed = Agreement with { ART($country) } not carried out
notices-tech = New technology
notices-tech-line = Ready for use in industry.
notices-practice-line = The practice already works.
notices-order-title = { $tech }: { $stage }
notices-order-prototype = The prototype ordered is ready; the order goes on to industry
notices-order-industry = Industry can use it now; the order is over
notices-order-practice = The practice works; the order is over
notices-order-innovation = The practice works; the programme goes on to the whole country
notices-order-everywhere = The whole country applies it; the programme is over
notices-work-line = Large public work completed.
notices-law = New law
notices-law-line = In force { $by }.
notices-law-movement = under the pressure of a movement
notices-border = A border change did not happen
notices-border-transfer = { ART($from, caps: 1) } would have ceded { $n ->
    [one] 1 state
   *[other] { $n } states
} to { ART($to) }.
notices-border-secede = { ART($country, caps: 1) } would have broken away from { ART($from) }.
notices-border-annex = { ART($into, caps: 1) } would have annexed { ART($from) }.
notices-border-subject = { ART($country, caps: 1) } would have come under { ART($overlord) }.
notices-border-free = { ART($country, caps: 1) } would have become sovereign.
notices-border-grade = The bond of { ART($country) } to its overlord would have changed.
notices-border-dissolve = { ART($country, caps: 1) } would have split into new countries.
notices-border-terms = An agreement without a change of territory was not carried out.

## Arrow of the country card
hud-change-line = { $year }: { $now }. { $before }: { $was }.

settings-reduce-motion = Reduce motion in the notices
settings-pause-urgent = Pause on an urgent notice
settings-pause-urgent-tip = When a peace offer, a demand or the call of an ally has 7 days or less left, time stops. Each notice stops it only once.

## The clock stopped by itself
bar-stopped-peace-offer = { $days ->
    [0] Peace: last day
    [1] Peace: 1 day left
   *[other] Peace: { $days } days left
}
bar-stopped-answer = A demand is due
bar-stopped-call = An ally is waiting
bar-stopped-tip-peace-offer = { $days ->
    [0] Time stopped: the peace offered by { ART($country) } lapses today.
    [1] Time stopped: the peace offered by { ART($country) } lapses in 1 day.
   *[other] Time stopped: the peace offered by { ART($country) } lapses in { $days } days.
}
bar-stopped-tip-answer = Time stopped: the demand of { ART($country) } lapses this week. Without an answer, it counts as a refusal.
bar-stopped-tip-call = Time stopped: the call to war of { ART($country) } lapses this week.
bar-stopped-resume = When you resume, the speed is what it was. This pause can be turned off in Settings.

## Occupied land
notices-go-state = See the state
notices-go-garrison = Order a garrison
notices-many-state-taken = We took { $n } states
notices-many-state-lost = We lost { $n } states
notices-taken = We took { $state }
notices-taken-line = A state of { ART($country) }, occupied until the peace.
notices-lost = We lost { $state }
notices-lost-line = Occupied by { ART($country) }.
notices-garrison = { $n ->
    [1] Garrison short in { $state }
   *[other] Garrison short in { $n } states
}
notices-garrison-men = { $kept } of { $need } men needed.
notices-garrison-line = Without a garrison, the resistance grows.
notices-resistance = { $n ->
    [1] Resistance growing in { $state }
   *[other] Resistance growing in { $n } states
}
notices-resistance-line = { $state }: { $level }, rising { $step } points a week.
notices-resistance-why = It grows with what is taken from the land and with a short garrison.
