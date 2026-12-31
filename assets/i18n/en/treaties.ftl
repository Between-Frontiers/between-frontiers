### SPDX-License-Identifier: CC-BY-SA-4.0
### Treaties as sets of clauses (phase 4). Keys: clause-<key> (name), clause-<key>-effect (what it
### does, for the giver), front-<key> (why the clause has no effect and what wakes it),
### term-<key> (terms of the account), bundle-<key> (subject grades).

## Clauses: name and effect
clause-cede_states = Cession of states
clause-cede_states-effect = The states pass to the receiver, with their people, plants and works; the debt stays with the giver.
clause-release_country = New country
clause-release_country-effect = The states become a new country, sovereign or a subject, born without debt unless a debt clause says so.
clause-union = Union
clause-union-effect = The giver ceases to exist and joins the receiver, with its treasury and debt.
clause-debt = Debt between governments
clause-debt-effect = The giver comes to owe the receiver, with interest and an annuity; the service leaves the treasury every week.
clause-assume_debt = Assumption of debt
clause-assume_debt-effect = The receiver takes over part of the giver's market debt.
clause-revise_debt = Revision of debt
clause-revise_debt-effect = The creditor changes the annuity, rate or term, suspends the service or forgives part of the debt.
clause-payment = Payment
clause-payment-effect = One payment from the giver's treasury to the receiver's.
clause-techniques = Techniques
clause-techniques-effect = Techniques, people and designs pass from the giver to the receiver.
clause-recognition = Recognition
clause-recognition-effect = The giver recognises the receiver as a state (and, with borders, its present borders); without it there is no alliance, tariff or government loan between the two.
clause-non_aggression = Non-aggression
clause-non_aggression-effect = The giver opens no crisis and no war against the receiver.
clause-defence = Defence
clause-defence-effect = The giver goes to war if the receiver is attacked.
clause-consultation = Consultation
clause-consultation-effect = The giver consults the receiver before acting in the region.
clause-border_guarantee = Border guarantee
clause-border_guarantee-effect = The giver defends the receiver's border against anyone.
clause-demilitarized = Demilitarised zone
clause-demilitarized-effect = The giver keeps no troops nor fortifications in the states.
clause-arms_limit = Arms limit
clause-arms_limit-effect = The giver keeps its army and fleet under the ceilings.
clause-base = Base
clause-base-effect = The receiver keeps a base and a garrison on the giver's territory.
clause-passage = Passage
clause-passage-effect = The giver lets the receiver's forces through.
clause-occupation = Occupation
clause-occupation-effect = The receiver occupies states of the giver as a guarantee, until the term or the condition.
clause-tariff_cap = Tariff ceiling
clause-tariff_cap-effect = The giver's tariff on the receiver's goods stays under the ceiling.
clause-tariff_preference = Tariff preference
clause-tariff_preference-effect = The giver charges the receiver a lower tariff than the others.
clause-customs_union = Customs union
clause-customs_union-effect = The giver applies the receiver's tariff and joins its customs territory.
clause-currency_peg = Pegged currency
clause-currency_peg-effect = The giver's currency follows the receiver's, with reserves deposited.
clause-monetary_union = Monetary union
clause-monetary_union-effect = The parties use a common currency.
clause-capital_protection = Protection of capital
clause-capital_protection-effect = The giver does not take the receiver's capital without paying.
clause-financial_control = Financial control
clause-financial_control-effect = Officials of the receiver collect and spend part of the giver's revenue.
clause-tribute = Tribute
clause-tribute-effect = The giver pays the receiver a sum every year.
clause-supply = Supply contract
clause-supply-effect = The giver sells the receiver a quantity of a good every year, ahead of its own buyers.
clause-foreign_policy = Foreign policy
clause-foreign_policy-effect = The giver signs no treaty without the receiver's consent.
clause-intervention = Right of intervention
clause-intervention-effect = The receiver may impose a law or a government on the giver.
clause-minorities = Protection of minorities
clause-minorities-effect = The giver applies no law aimed at the protected community.
clause-troops_quota = Contingent
clause-troops_quota-effect = The giver puts troops at the receiver's disposal.
clause-offence = Offensive alliance
clause-offence-effect = The giver joins the war the receiver starts, against the parties named.
clause-neutrality = Neutrality
clause-neutrality-effect = The giver does not help whoever is at war with the receiver.
clause-military_cooperation = Military cooperation
clause-military_cooperation-effect = The giver lets the receiver make and test arms and train men on its territory, out of sight of the receiver's other treaties.

## Fronts: what the table does not price yet in a clause that acts
front-borders = It acts, but the table puts no price on a change of borders yet.
front-ledger = It acts, but the table puts no price on debt between governments yet.
front-recognition = It acts, but the table puts no price on recognition yet.
front-trade = It acts, but the table puts no price on trade yet.
front-money = It acts, but the table puts no price on currency yet.
front-war = It acts, but the table puts no price on security yet.
front-communities = It acts, but the table puts no price on communities yet.
front-foreign_capital = It acts, but the table puts no price on foreign capital yet.
front-research = It acts, but the table puts no price on techniques yet.
front-politics = It acts, but the table puts no price on politics yet.

## The clause told with who gives and who receives
say-cede_states = { ART($giver, caps: 1) } { V($giver, "cedes", "cede") } states to { ART($receiver) }
say-release_country = { ART($giver, caps: 1) } { V($giver, "makes", "make") } a new country of its own land
say-union = { ART($giver, caps: 1) } { V($giver, "joins", "join") } { ART($receiver) }
say-debt = { ART($giver, caps: 1) } { V($giver, "comes", "come") } to owe { ART($receiver) }
say-assume_debt = { ART($receiver, caps: 1) } { V($receiver, "takes", "take") } over debt of { ART($giver) }
say-revise_debt = { ART($giver, caps: 1) } { V($giver, "changes", "change") } the debt of { ART($receiver) }
say-payment = { ART($giver, caps: 1) } { V($giver, "pays", "pay") } { ART($receiver) }
say-techniques = { ART($giver, caps: 1) } { V($giver, "passes", "pass") } techniques to { ART($receiver) }
say-recognition = { ART($giver, caps: 1) } { V($giver, "recognises", "recognise") } { ART($receiver) }
say-non_aggression = { ART($giver, caps: 1) } { V($giver, "does", "do") } not attack { ART($receiver) }
say-defence = { ART($giver, caps: 1) } { V($giver, "defends", "defend") } { ART($receiver) }
say-consultation = { ART($giver, caps: 1) } { V($giver, "consults", "consult") } { ART($receiver) }
say-border_guarantee = { ART($giver, caps: 1) } { V($giver, "guarantees", "guarantee") } the border of { ART($receiver) }
say-demilitarized = { ART($giver, caps: 1) } { V($giver, "demilitarises", "demilitarise") } states
say-arms_limit = { ART($giver, caps: 1) } { V($giver, "limits", "limit") } its own arms
say-base = { ART($giver, caps: 1) } { V($giver, "gives", "give") } a base to { ART($receiver) }
say-passage = { ART($giver, caps: 1) } { V($giver, "gives", "give") } passage to { ART($receiver) }
say-occupation = { ART($receiver, caps: 1) } { V($receiver, "occupies", "occupy") } states of { ART($giver) }
say-tariff_cap = { ART($giver, caps: 1) } { V($giver, "caps", "cap") } the tariff on goods of { ART($receiver) }
say-tariff_preference = { ART($giver, caps: 1) } { V($giver, "lowers", "lower") } the tariff on goods of { ART($receiver) }
say-customs_union = { ART($giver, caps: 1) } { V($giver, "adopts", "adopt") } the tariff of { ART($receiver) }
say-currency_peg = { ART($giver, caps: 1) } { V($giver, "follows", "follow") } the currency of { ART($receiver) }
say-monetary_union = { ART($giver, caps: 1) } { V($giver, "uses", "use") } the same currency as { ART($receiver) }
say-capital_protection = { ART($giver, caps: 1) } { V($giver, "protects", "protect") } the capital of { ART($receiver) }
say-financial_control = { ART($receiver, caps: 1) } { V($receiver, "controls", "control") } the revenue of { ART($giver) }
say-tribute = { ART($giver, caps: 1) } { V($giver, "pays", "pay") } tribute to { ART($receiver) }
say-supply = { ART($giver, caps: 1) } { V($giver, "supplies", "supply") } a good to { ART($receiver) }
say-foreign_policy = { ART($giver, caps: 1) } { V($giver, "signs", "sign") } treaties only with the consent of { ART($receiver) }
say-intervention = { ART($receiver, caps: 1) } may impose a law on { ART($giver) }
say-minorities = { ART($giver, caps: 1) } { V($giver, "protects", "protect") } the community named
say-troops_quota = { ART($giver, caps: 1) } { V($giver, "lends", "lend") } troops to { ART($receiver) }
say-offence = { ART($giver, caps: 1) } { V($giver, "attacks", "attack") } alongside { ART($receiver) }
say-neutrality = { ART($giver, caps: 1) } { V($giver, "does", "do") } not help enemies of { ART($receiver) }
say-military_cooperation = { ART($giver, caps: 1) } { V($giver, "shelters", "shelter") } arms and training of { ART($receiver) }

## Why a clause changes nothing today
idle-assume_debt = Market debt does not pass from one treasury to another yet.
idle-techniques = Techniques do not pass from one country to another by treaty yet.
idle-recognition = Recognition without today's borders changes nothing yet.
idle-consultation = Consulting does not change what governments do yet.
idle-demilitarized = War does not look at zones without troops yet.
idle-passage = Passage does not change where forces move yet.
idle-occupation = Occupation by treaty does not put troops in the states yet.
idle-currency_peg = The exchange rate does not follow another country's currency yet.
idle-monetary_union = There is no common currency yet.
idle-capital_protection = Protection does not change what a government does with foreign capital yet.
idle-financial_control = One country's revenue is not collected by another yet.
idle-intervention = No country imposes a law or a government on another by treaty yet.
idle-minorities = Laws do not look at the protected community yet.
idle-troops_quota = Troops do not pass to another country's command yet.
idle-tariff = Treaty tariffs are off in this campaign.
idle-supply = Supply contracts are off in this campaign.
idle-war = It only counts with war on in this campaign.
empty-union = The customs union in force already took the tariff between the two to zero.
empty-union-here = The customs union in this proposal already takes the tariff between the two to zero.
empty-tariff = The tariff between the two is already { $rate }: this clause does not lower it.
empty-tariff-none = The tariff between the two is already zero.
empty-until = An agreement in force already says the same until { $year }. A term past that extends it.
empty-in-force = An agreement in force already says the same, with no end.
empty-twice = Another clause of this proposal already says the same.
empty-stills = While the union lasts, the tariff preference or cap already in force between the two has no effect.
empty-dropped = The tariff preference or cap left the proposal: the customs union already takes the tariff to zero.

## Terms of each side's account
term-money = Money (present value)
term-trade = Trade
term-territory = Territory
term-security = Security
term-sovereignty = Sovereignty
term-politics = Politics at home
term-trust = Trust in the other party

## Subject grades
bundle-crown_colony = Crown colony
bundle-protectorate = Protectorate
bundle-mandate = Mandate
bundle-dominion = Dominion
bundle-satellite = Satellite

## The negotiation table (Agendas): propose, answer, counter
table-title = Propose an agreement…
table-loan-title = Loan between governments
table-propose-to = Propose an agreement to { ART($country) }…
table-counter-title = Counterproposal
table-off = The negotiation table is off in this game.
table-pick-country = Pick on the map the country to propose to, or choose it by name.
table-gives = { ART($country, caps: 1) } gives
table-gives-side = The side of { ART($country) } gives
table-gives-nothing = Nothing yet.
table-once = Once, on signature
table-in-force = While the agreement is in force
table-remove = Remove
table-param-amount = Amount
table-param-yearly = Per year
table-param-principal = Principal
table-param-rate = Interest
table-param-tariff = Highest tariff
table-param-years = Term of the debt
table-param-deferrable = Deferrable share
table-param-share = Share
table-param-margin = Margin
table-param-quantity = Quantity a year
table-param-price = Price agreed
table-param-discount = Difference from the world price
table-per-year = { $money } a year
table-annuity = Annuity: { $money }
table-recognition-border = With today's borders
table-out-of-limits = { $param } outside the catalogue's limit.
table-unrecognised = The parties do not recognise each other: this clause cannot be signed without mutual recognition.
table-at-sight = { ART($country, caps: 1) } can pay up to { $limit } at sight.
table-at-sight-credit = Cash { $cash } plus credit { $credit }. Credit: a year of the deficit the budget rule already allows.
table-at-sight-over = The treasury of { ART($country) } can pay up to { $limit } at sight: the rest is missing.
table-accept-at-sight = There is not enough money at sight to accept.
table-accept-at-sight-counter = { table-accept-at-sight } Counter it.
table-clause-mine = Worth { $value } to you.
table-term = Term of the agreement
table-term-none = No term
table-term-tip = How long the agreement is in force
table-years = { $n ->
    [1] 1 year
   *[other] { $n } years
}
table-notice = Notice to denounce
table-notice-tip = Years of notice to leave the agreement without a breach
table-notice-some = With notice, either side may leave at the end of the notice, without a breach.
table-notice-none = Without notice, leaving the agreement before its term is a breach.
table-account = Account of { ART($country) }:
table-account-empty = Nothing to weigh yet.
table-account-unpriced = Account of { ART($country) }: the table does not price these clauses yet.
table-mutual = Mutual: both sides give and receive.
table-coalition = The peace of the two coalitions
table-coalition-hint = Each member accepts its own part by its own account, which adds the war's end. The peace is signed only if every member of your side without a player accepts.
table-coalition-mine = On your side
table-coalition-theirs = On the other side
table-coalition-member = { $country }: { $part }
table-coalition-war-end-only = the war's end alone
table-coalition-war-end = Includes the war's end: { $value }
table-coalition-accepts = { ART($country, caps: 1) } accepts its part.
table-coalition-refuses = { ART($country, caps: 1) } refuses its part; { $term } weighed most. The peace is not signed.
table-coalition-refuses-even = { ART($country, caps: 1) } refuses its part, which gives it no gain. The peace is not signed.
table-meter-no = Refuses
table-meter-yes = Accepts
table-meter-empty = Put a clause on the table: the pointer shows what is missing for { ART($country) } to accept.
table-meter-unpriced = { ART($country, caps: 1) } { V($country, "refuses", "refuse") }: the table puts no price on these clauses, so the other side still needs something of worth.
table-meter-accepts = { ART($country, caps: 1) } { V($country, "accepts", "accept") }: a gain of { $money }.
table-meter-short = { $money } short of what { ART($country) } would accept.
table-meter-own = It is the proposal of { ART($country) }, accepted as it is.
table-meter-own-even = { ART($country, caps: 1) } { V($country, "accepts", "accept") }: worth the same as the original proposal.
table-meter-even = { ART($country, caps: 1) } { V($country, "refuses", "refuse") }: no gain and no loss. Any gain is enough.
table-meter-even-accepts = { ART($country, caps: 1) } { V($country, "accepts", "accept") }: no gain and no loss, and the war ends.
table-meter-land = { ART($country, caps: 1) } { V($country, "refuses", "refuse") }: { $land } { $count ->
    [one] is
   *[other] are
} not for sale.
table-meter-union = { ART($country, caps: 1) } { V($country, "refuses", "refuse") } to stop being a country.
table-meter-release = { ART($country, caps: 1) } { V($country, "refuses", "refuse") } to give land to a new country.
table-meter-border = { ART($country, caps: 1) } { V($country, "refuses", "refuse") } to recognise the border, with a claim on land across it.
table-meter-clause = Review the clause
table-meter-line = 0: acceptance starts here
table-states-none = pick the states
table-states-more = { $first } and { $n } more
table-meter-cash = { ART($country, caps: 1) } cannot pay this at sight.
table-meter-loan = { ART($country, caps: 1) } will not lend: the debtor is out of the market or already owes too much.
table-meter-member = Another member on the side of { ART($country) } refuses its part.
table-meter-victory = { ART($country, caps: 1) } { V($country, "accepts", "accept") }: this is what the war was for.
table-term-war-end = End of the war
table-drawer-money = Money
table-drawer-land = Territory
table-drawer-security = Security
table-drawer-trade = Trade and currency
table-drawer-politics = Politics
table-deadline = { ART($country, caps: 1) } has { N($weeks, "week", "weeks") } to answer; its government answers the next Monday.
table-refusal-empty = Add a clause to propose.
table-refusal-recognition = Remove the marked clauses: without mutual recognition, only recognition and one-off exchanges may be signed.
table-refusal-nothing = Remove the marked clause: it changes nothing between the two.
table-refusal-limits = Adjust the marked parameters: they are outside the catalogue's limits.
table-refusal-good = Pick the good of the marked contract, or remove the clause.
table-refusal-at-sight = Lower the marked payment or move the rest to a debt.
table-refusal-cannot = Remove or change the clause that cannot be carried out.
table-refusal-cooldown = Change the proposal: the identical one is blocked.
table-weighing = Weighing…
table-propose = Propose
table-accept-as-is = Accept as it is
table-send-counter = Send the counterproposal
table-counter-drop = Drop the counterproposal
table-received-title = Proposal from { ART($country) }
table-surrender-title = Surrender: { ART($country) }
table-peace-received-title = Peace proposal: { ART($country) }
table-surrender = { ART($country, caps: 1) } { V($country, "surrenders", "surrender") } (answer by { $date })
table-yields = { ART($country, caps: 1) } { V($country, "asks", "ask") } for peace and { V($country, "yields", "yield") } what is in the agreement (answer by { $date })
table-peace-received = { ART($country, caps: 1) } { V($country, "proposes", "propose") } peace (answer by { $date })
table-surrender-what = { ART($country, caps: 1) } { V($country, "surrenders", "surrender") } and { V($country, "accepts", "accept") } being annexed by your country. If you accept, the war ends.
table-yields-what = { ART($country, caps: 1) } { V($country, "asks", "ask") } for peace and { V($country, "yields", "yield") } what is below. If you accept, the war ends.
table-peace-what = { ART($country, caps: 1) } { V($country, "proposes", "propose") } peace. If you accept, the war ends.
table-surrender-refuse = If you refuse, the war goes on, and { ART($country) } will not repeat this surrender for { $months } months.
table-peace-refuse = If you refuse, the war goes on, and { ART($country) } will not repeat this proposal for { $months } months.
table-round = Round { $round } of 3.
table-peace-stays = The request stands while its maker wants out of the war. Refused, the same request may only come back in six months.
table-peace-doubts = Its maker no longer wants out of the war and takes the request back on { $date }. Accept before that.
table-answer-by = Answer by { $date }; without an answer the proposal lapses as refused.
table-accept = Accept
table-refuse = Refuse
table-counter = Counter…
table-accept-confirm = Accepting signs the agreement: the one-off clauses act on signature, the others hold while it is in force.
table-refuse-confirm = Refusing closes the proposal; an identical one may come back only in 6 months.
table-accept-yes = Sign the agreement
table-refuse-yes = Refuse the proposal
table-answer-back = Back
table-last-round = Third round: no more counterproposals.
table-received = { ART($country, caps: 1) } proposes an agreement ({ $count ->
    [one] { $weeks } week
   *[other] { $weeks } weeks
})
table-asks-guarantee = { ART($country, caps: 1) } asks { ART($me) } to guarantee its border
table-gives-guarantee = { ART($country, caps: 1) } offers to guarantee our border
table-received-asks-guarantee = { ART($country, caps: 1) } asks for our guarantee ({ $count ->
    [one] { $weeks } week
   *[other] { $weeks } weeks
})
table-received-gives-guarantee = { ART($country, caps: 1) } offers a guarantee ({ $count ->
    [one] { $weeks } week
   *[other] { $weeks } weeks
})
table-pact-why-enemy = Why: { ART($enemy) } is the main enemy of both countries.
table-pact-why-free = Why: the other side's main enemy is { ART($enemy) }, and the pact avoids a second front with us.
table-pact-why-gone = The reason for the proposal no longer holds: the main enemies of the two sides have changed.
table-pact-sends = What we can send today
table-pact-receives = What the other side can send us today
table-pact-by-land = { $men } men, by land
table-pact-by-sea = { $men } men, by sea
table-pact-nothing = Nothing: no way by land, and no port and navy
table-land-received-buy = { ART($country, caps: 1) } wants to buy land ({ $count ->
    [one] { $weeks } week
   *[other] { $weeks } weeks
})
table-land-received-sell = { ART($country, caps: 1) } wants to sell land ({ $count ->
    [one] { $weeks } week
   *[other] { $weeks } weeks
})
table-land-buys = { ART($country, caps: 1) } wants to buy: { $land }
table-land-sells = { ART($country, caps: 1) } wants to sell: { $land }
table-land-why-history = A case from history: an offer for this land was really made around this time.
table-land-why-claim = Why: { ART($country) } claims this land.
table-land-why-arrears = Why: { ART($country) } is in arrears with another government.
table-land-price = Price of the land
table-land-price-rule = The price is what the land produces in { $years } years.
table-land-offer = Payment offered
table-land-treasury = Your treasury today
table-land-treasury-after = Your treasury after
table-land-map = See on the map
table-section = Negotiation table
table-outgoing = Proposal to { ART($country) } on { $date }: waiting for the answer.
table-closed-signed = Agreement with { ART($country) } signed on { $date }.
table-closed-refused-them = { ART($country, caps: 1) } refused on { $date }; { $term } weighed most.
table-closed-refused-nothing = { ART($country, caps: 1) } refused on { $date }: the agreement brought no gain at all. Offer something.
table-closed-refused-me = You refused the proposal from { ART($country) } on { $date }.
table-closed-countered = Counterproposal in the round with { ART($country) } on { $date }.
table-closed-lapsed = The proposal with { ART($country) } lapsed on { $date }.
table-closed-failed = The proposal with { ART($country) } could not be carried out ({ $date }): { $why }. Nothing was paid or ceded.
table-closed-again = The same proposal may go again on { $back }; changing any value, term or clause frees it now.
table-why-cash = { ART($country) } { V($country, "has", "have") } less cash at sight than the agreement asks
table-why-not-held = { ART($country) } no longer { V($country, "holds", "hold") } { $state }, which is in the agreement
table-why-gone = { ART($country) } no longer { V($country, "exists", "exist") } as a country
table-why-exists = the country the agreement would create already exists
table-why-whole = { ART($country) } would be left with no state; for that, propose the union
table-why-limits = one of the amounts in the agreement is past what is allowed
table-why-union = the customs union already took the tariff between the two to zero
table-why-tariff = one of the clauses does not lower the tariff of today
table-why-agreed = an agreement in force already says the same as one of the clauses
table-why-no-state = the states are still to be chosen
table-why-other = one of the clauses cannot be carried out
table-takes-whole = It takes the whole country: { ART($country) } { V($country, "ceases", "cease") } to exist and { V($country, "becomes", "become") } part of { ART($into) }.
table-revise-of = Debt: { $treaty }
table-annuity-label = Annuity
table-param-grace = Grace
table-renegotiate-title = Renegotiate the debt
table-peace-title = Propose peace

## The country's agreements (Agendas): in force, breaches, reputation, denouncing
agreements-open = The country's agreements ({ $n } in force)
agreements-title = The country's agreements
agreements-basis = The agreements in force the country is party to, the breaches that touch it and each country's reputation. An agreement is denounced from here.
agreements-in-force = In force ({ $n })
agreements-none = No agreement in force.
agreements-in-play = Agreement of { $year }
treaty-in-play = Agreement signed in play
treaty-overlord_defence = Defence owed to the subject
agreements-parties = { ART($a, caps: 1) } with { ART($b) }, signed in { $year }
agreements-term = term of { N($years, "year", "years") }, until { $end }
agreements-term-clauses = until { $end }
agreements-term-none = no term
agreements-notice = { N($years, "year's", "years'") } notice to denounce
agreements-notice-none = no notice: denouncing is a breach
agreements-clause = { $clause }: { $givers } gives to { $receivers }
agreements-clause-until = { $line } (until { $until })
agreements-done = { $line } (done on signing)
agreements-not-done = { $line } (did not happen)
agreements-failed = Accepted and not carried out
agreements-failed-line = Agreement with { ART($country) }, { $date }
agreements-denounce = Denounce…
agreements-denounce-off = With the negotiation table off, a denunciation is not carried out in this game.
agreements-denounce-sent = Denunciation sent; the table carries it out on Monday.
agreements-denounce-notice = With { N($years, "year's", "years'") } notice, the agreement ends in { $year }, without a breach: until then its clauses hold.
agreements-denounce-breach = This agreement has no notice: denouncing it now breaks every clause the country gives ({ $clauses }). Each party harmed gains a cause against the country, and the reputation suffers.
agreements-denounce-nothing-given = the country gives no clause
agreements-denounce-breach-last = Last step: the agreement ends now, as a breach. A restore point is written first.
agreements-denounce-yes = Denounce with notice
agreements-denounce-breach-next = I want to break the agreement…
agreements-denounce-breach-yes = Break the agreement
agreements-keep = Keep the agreement
agreements-breaches = Breaches
agreements-breaches-none = No breach touching the country.
agreements-breaches-only-exits = None besides the exits told under Ended.
agreements-breach = { $date }: { ART($by) } broke { $clause } ({ $treaty }), against { ART($harmed) }; { $cause }; value: { $value }.
agreements-breach-repeated = From { $since } to { $date }, { N($times, "time", "times") }: { ART($by) } broke { $clause } ({ $treaty }), against { ART($harmed) }; { $cause }; value of the last: { $value }.
agreements-cause-held = The country holds a cause against { ART($country) } (value: { $value }).
agreements-cause-faced = { ART($country, caps: 1) } holds a cause against the country (value: { $value }).
agreements-reputation = Reputation
agreements-reputation-off = The reputation is off in this game: breaches stay on the record but do not weigh on promises.
agreements-reputation-basis = What each country's broken promises weigh, in money and as a share of its GDP: the general one, and the security one (defence, alliance, neutrality, non-aggression). A promise is worth less in proportion; it loses a tenth a year.
agreements-col-country = Country
agreements-col-general = General
agreements-col-security = Security
agreements-reputation-value = { $money } ({ $share } of GDP)
agreements-us = { $country } (us)
agreements-ended = Ended
agreements-ended-line = { $name }: { $parties }, from { $signed } to { $ended }.
agreements-left = Broken on { $date }: { ART($by) } left without notice, against { ART($harmed) }; breach worth { $value }.
agreements-left-clauses = Clauses broken: { $clauses }.
agreements-peace-holds = The peace holds the pair against the AI's crises ({ $countries }): none against us while this agreement holds, nor for { $months ->
    [one] 1 month
   *[other] { $months } months
} after it ends.
agreements-peace-holds-years = The peace holds the pair against the AI's crises ({ $countries }): none against us while this agreement holds, nor for { $years ->
    [one] 1 year
   *[other] { $years } years
} after it ends.
agreements-peace-held-until = The peace still holds the pair against the AI's crises ({ $countries }): none against us until { $until }.
breach-call-unanswered = call to war unanswered
breach-service-unpaid = debt service unpaid
breach-test-failed = clause failed its monthly test
breach-repudiated = debt repudiated
breach-attacked = attack on a party promised non-aggression
breach-denounced = denounced without notice
breach-undelivered = goods of the contract not delivered
agreements-parties-all = Among { ART($a) }, signed in { $year }
agreements-clause-mutual = { $clause }: each party to the others
agreements-value-unmeasured = not measured yet

# FN16: the pacts other countries left.
agreements-exits = Pacts broken between other countries
agreements-exits-basis = The AI leaves a security pact whose defence it would not honour. Without notice in the treaty it breaks it, and the breach weighs on its security reputation.
agreements-exits-none = None between other countries.
agreements-exit = { $date }: { ART($by) } left { $treaty }, with { ART($partners) }; breach worth { $value }.

# The sheet of the agreement: what each side gives, a clause a line, without saying who again.
sheet-cede_states = { V($giver, "cedes", "cede") } { $value }
sheet-release_country = { V($giver, "creates", "create") } a country out of its land
sheet-union = { V($giver, "becomes", "become") } part of { ART($receiver) }
sheet-debt = { V($giver, "owes", "owe") } { $value }
sheet-assume_debt = { V($giver, "hands", "hand") } over { $value } of its market debt
sheet-assume_debt-set = { V($giver, "hands", "hand") } over market debt
sheet-revise_debt = { V($giver, "revises", "revise") } the debt, to { $value }
sheet-payment = { V($giver, "pays", "pay") } { $value } at sight
sheet-techniques = { V($giver, "shares", "share") } techniques
sheet-recognition = { V($giver, "recognises", "recognise") } { ART($receiver) }
sheet-recognition-border = { V($giver, "recognises", "recognise") } { ART($receiver) } and today's borders
sheet-non_aggression = { V($giver, "does", "do") } not attack { ART($receiver) }
sheet-defence = { V($giver, "defends", "defend") } { ART($receiver) }
sheet-consultation = { V($giver, "consults", "consult") } { ART($receiver) }
sheet-border_guarantee = { V($giver, "guarantees", "guarantee") } the border of { ART($receiver) }
sheet-demilitarized = { V($giver, "keeps", "keep") } troops out of { $value }
sheet-arms_limit = { V($giver, "limits", "limit") } its own arms
sheet-base = { V($giver, "grants", "grant") } a base in { $value }
sheet-passage = { V($giver, "grants", "grant") } passage to the troops of { ART($receiver) }
sheet-occupation = { V($giver, "accepts", "accept") } occupation in { $value }
sheet-tariff_cap = { V($giver, "caps", "cap") } at { $value } the tariff on goods of { ART($receiver) }
sheet-tariff_cap-set = { V($giver, "caps", "cap") } the tariff on goods of { ART($receiver) }
sheet-tariff_preference = { V($giver, "lowers", "lower") } by { $value } the tariff on goods of { ART($receiver) }
sheet-tariff_preference-set = { V($giver, "lowers", "lower") } the tariff on goods of { ART($receiver) }
sheet-customs_union = { V($giver, "adopts", "adopt") } the tariff of { ART($receiver) }
sheet-currency_peg = { V($giver, "follows", "follow") } the currency of { ART($receiver) }
sheet-monetary_union = { V($giver, "uses", "use") } the same currency as { ART($receiver) }
sheet-capital_protection = { V($giver, "protects", "protect") } the capital of { ART($receiver) }
sheet-financial_control = { V($giver, "hands", "hand") } over control of its revenue
sheet-tribute = { V($giver, "pays", "pay") } tribute of { $value } a year
sheet-supply = { V($giver, "supplies", "supply") } { $value } a year
sheet-supply-pick = { V($giver, "supplies", "supply") } a good, still to pick
sheet-foreign_policy = { V($giver, "signs", "sign") } treaties only with the consent of { ART($receiver) }
sheet-intervention = { V($giver, "accepts", "accept") } laws imposed from outside
sheet-minorities = { V($giver, "protects", "protect") } the community named
sheet-troops_quota = { V($giver, "lends", "lend") } troops
sheet-offence = { V($giver, "attacks", "attack") } alongside { ART($receiver) }
sheet-neutrality = { V($giver, "does", "do") } not help enemies of { ART($receiver) }
sheet-military_cooperation = { V($giver, "hosts", "host") } arms and training of { ART($receiver) }
sheet-states-none = states still to pick

sheet-gives = { $country } { V($country, "gives", "give") }
sheet-gives-count = { sheet-gives } · { $n }
sheet-gives-part = { sheet-gives } · { $from }–{ $to } of { $n }
sheet-on-account = on { ART($country) }'s account
sheet-on-account-tip = What each clause weighs on the account of { ART($country) }, in international dollars.
sheet-make-active = Clauses clicked go here from now on.
sheet-empty-active = The clause you click goes here
sheet-empty-other = Click to put clauses on this side
sheet-above = { $n } more above
sheet-below = { $n } more below
sheet-no-weight = It exists and does not weigh in the answer.
sheet-veto = veto
sheet-veto-all = Not for sale
sheet-veto-land = Not for sale: { $land }
sheet-veto-other = No price
sheet-off-limits = out of limits
sheet-unrecognised = not recognised
sheet-nothing = changes nothing
sheet-no-cash = not enough cash
sheet-swap = Hand to { ART($country) }
sheet-remove = Remove
sheet-states-map = Pick on the map
sheet-states-list = Pick from the list
sheet-param-of-gdp = { $param } (% of GDP)

sheet-both = Both are bound
sheet-notice = Notice
sheet-more = +{ $n }
sheet-landing = + { $clause }

sheet-clauses = Clauses
sheet-puts-in = Goes to: { $country } { V($country, "gives", "give") }
sheet-puts-in-both = Goes to: both
sheet-puts-in-tip = Changes the side a clicked clause goes to.
sheet-drawer-politics = Government
sheet-idle = No effect: { N($n, "clause", "clauses") }
sheet-idle-assume_debt = No effect: moves no debt
sheet-idle-techniques = No effect: shares nothing yet
sheet-idle-recognition = No effect: lacks the border
sheet-idle-consultation = No effect: binds to nothing
sheet-idle-demilitarized = No effect: war ignores it
sheet-idle-passage = No effect: opens no way
sheet-idle-occupation = No effect: sends no troops
sheet-idle-currency_peg = No effect: fixes no rate
sheet-idle-monetary_union = No effect: no common money
sheet-idle-capital_protection = No effect: protects nothing
sheet-idle-financial_control = No effect: collects nothing
sheet-idle-intervention = No effect: imposes no law
sheet-idle-minorities = No effect: laws ignore it
sheet-idle-troops_quota = No effect: moves no troops
sheet-idle-tariff = No effect: tariffs are off
sheet-idle-supply = No effect: contracts are off
sheet-idle-war = No effect: war is off
sheet-shut-union = No effect: the union zeroed it
sheet-shut-tariff = No effect: tariff is zero
sheet-shut-agreed = No effect: already in force
sheet-shut-open = Click to open the agreement.

sheet-at-sight = At sight: { $money }
sheet-at-sight-cash = At sight: { $money } · cash { $limit }
sheet-propose-anyway = Propose anyway
sheet-use-counter = Put on the table what { ART($country) } would accept
sheet-map = Change country on the map

sheet-account = Account of { ART($country) }
sheet-account-open = See account
sheet-account-close = Close account
sheet-balance = Balance of { ART($country) }
sheet-balance-is = Balance of { ART($country) }: { $money }
sheet-balance-own = Balance in the original proposal
sheet-balance-security = Security of the pact, already in the lines
sheet-own-clause = Already in the proposal: it does not change the answer.
sheet-balance-rest = Other items
sheet-balance-lines = The rest of the balance is in the lines of the sheets.
sheet-weightless = Does not weigh in the answer
sheet-idle-title = No effect in the treaty
sheet-round = round { $n } of 3
sheet-round-tip = Round of the negotiation; the third is the last.
sheet-rail-no = refuses
sheet-rail-yes = accepts
sheet-rail-tip = Each half of the scale stands for { $money }.

out-write = Draft the proposal
out-write-line = Click a clause or drag it to a side
out-weighing = Weighing…
out-cash-mine = Over your cash by { $money }
out-cash-theirs = { ART($country, caps: 1) } cannot pay { $money } at sight
out-cash-line = Cash: { $money }
out-no-loan = { ART($country, caps: 1) } will not lend
out-loan-excluded = You defaulted lately: nobody lends to you until { $year }. Only if the agreement lowers the service of the debts of today
out-loan-service = Your debt service takes { $share } of the revenue, above { $limit }. Only if the agreement lowers it
out-loan-interest = Your interest takes { $share } of the revenue, above { $limit }. Only if the agreement lowers the debt service
out-loan-tip = Renegotiate a debt with this same country in the ledger of debts and ask for the loan in the same agreement: it holds if, with the new payments, you pay less a year than today.
out-loan-history = With your history of defaults, it asks { $rate } a year
out-loan-rate = For its own rate and the risk, it asks { $rate } a year
out-loan-at-most = It would pay up to { $rate } a year: the market asks about as much of it
out-loan-past = . That is more than the table allows: offer something else in return
out-loan-never = No rate pays for the risk: ask for less, or offer something else in return
out-loan-no-need = Even without interest this loan does not suit it
out-loan-use = Use { $rate }
out-cannot = The proposal cannot be signed
out-again = The same proposal was refused
out-again-line = It may go again on { $back }. Changing any value, term or clause frees it now
out-no-land = { ART($country, caps: 1) } { V($country, "refuses", "refuse") }: { $land } not for sale
out-no-union = { ART($country, caps: 1) } { V($country, "refuses", "refuse") } to stop being a country
out-no-release = { ART($country, caps: 1) } { V($country, "refuses", "refuse") } to give land for a new country
out-no-border = { ART($country, caps: 1) } { V($country, "refuses", "refuse") }: it claims land across the border
out-fights-on = { ART($country, caps: 1) } will not sign { V($country, "its", "their") } own end while { V($country, "it", "they") } can still fight
out-fights-on-line = Money does not change that. Ask for part of the land only, or win the war first
out-veto-line = It has no price. Without it, { ART($country) } { V($country, "weighs", "weigh") } the rest
out-member = Another member of the side of { ART($country) } refuses its part
out-member-line = The peace is signed only if all accept
out-accepts = { ART($country, caps: 1) } { V($country, "accepts", "accept") }
out-victory-line = It is what it went to war for
out-own = It is the proposal of { ART($country) }: { V($country, "it accepts", "they accept") }
out-own-line = Change a clause to negotiate, or accept it as it is
out-own-balance = Balance of { ART($country) }: { $money }; in the original proposal, { $own }
out-pays-for-nothing = { ART($country, caps: 1) } { V($country, "pays", "pay") } and gets nothing
out-gives-for-nothing = { ART($country, caps: 1) } { V($country, "gives", "give") } and gets nothing
out-counters = { ART($country, caps: 1) } { V($country, "makes", "make") } a counterproposal
out-refuses = { ART($country, caps: 1) } { V($country, "refuses", "refuse") }
out-last-round = Last round: no counterproposal fits
out-even-line = Balance of zero: any gain is enough
out-even-peace-line = Balance of zero: the war ends at no cost
out-unpriced-line = Clauses without a price: { ART($country) } must gain something
out-if-dropped = If dropped here: { $title }
out-adjust = Adjust the payment
out-to-debt = Move the rest to a debt
out-see = See the clause
out-recognise = Swap for mutual recognition
out-weighs = weighs most: { $term }
out-gains-nothing = The agreement brings { ART($country) } no gain at all. Offer something
out-will-fights = Still wants the war: signs only if it gains something
out-will-holds = Signs a peace at no loss, but does not pay for one
out-will-land = { ART($country, caps: 1) } { V($country, "refuses", "refuse") } to give land while { V($country, "it wants", "they want") } the war
out-keeps-land = { ART($country, caps: 1) } { V($country, "refuses", "refuse") } to give { $land }
out-keeps-land-why = { $count ->
    [one] It is neither occupied nor claimed by you, and support for the war is still { $support }
   *[other] They are neither occupied nor claimed by you, and support for the war is still { $support }
}
out-keeps-land-counter = { $count ->
    [one] Keeps { $land }: neither occupied nor claimed by you, and support for the war is still { $support }
   *[other] Keeps { $land }: neither occupied nor claimed by you, and support for the war is still { $support }
}
out-keeps-land-tip = Land you occupy or claim goes without a price. The rest costs less the lower the support for the war (now { $support }) and the larger the share of the people occupied (now { $occupied }). A payment also covers the difference.
out-will-land-line = Remove the clause, or fight on until the government wants out
out-will-weighs = What weighs most against the agreement: { $term }.
out-will-declared = { ART($country, caps: 1) } started this war and will not sign a peace without a gain.
out-will-occupies = { ART($country, caps: 1) } { V($country, "holds", "hold") } land of the enemy and will not sign a peace without a gain.
out-will-demand = { V($country, "It also signs", "They also sign") } for what { V($country, "it", "they") } went to war for.
out-will-still = { $weeks ->
    [one] After { $weeks } week with no advance by either side, { V($country, "it accepts", "they accept") } a peace at no loss.
   *[other] After { $weeks } weeks with no advance by either side, { V($country, "it accepts", "they accept") } a peace at no loss.
}
out-will-support = { V($country, "It wants", "They want") } out with support for the war below { $floor } (now { $support }).
out-will-power = Or with combat power below { $floor } of the enemy's (now { $power }).
out-will-power-above = Or with combat power below { $floor } of the enemy's (now above it).
out-falls-support = The government falls with support for the war below { $floor } (now { $support }).
out-falls-land = Or with { $threshold } of the people under occupation (now { $share }).
out-falls-countdown = { $weeks ->
    [0] The government is already counting down: it falls this week.
    [1] The government is already counting down: it falls in 1 week.
   *[other] The government is already counting down: it falls in { $weeks } weeks.
}
out-falls-capital = With the capital taken, { $capital } of the people is enough.
out-falls-colony = While it holds a free colony, occupation does not bring the government down.
out-falls-ally = While an ally fights beside it, occupation does not bring the government down.
peace-ends-war = If { ART($country) } { V($country, "signs", "sign") }, the war ends and so does the occupation between the two sides. The answer comes next Monday.
peace-not-leaders = This agreement does not end the war. Only the leaders of the two sides do: { $ours } and { $theirs }.
peace-truce-term = Neither attacks the other for { $years }.
peace-truce-open = Neither attacks the other until one of them denounces the agreement.
peace-offer = Offer { $money } more
peace-drop = Take off { $clause }
out-remove = Remove the clause
out-nothing = { $clause }: changes nothing between the two
out-extend = Extend to { $year }
out-agreement = See the agreement
out-remove-land = { $count ->
    [one] Take the cession back
   *[other] Take back the cession of { $n } states
}
out-edit-land = Edit cession

## Supply contract on the table

supply-pick-good = Pick the good
supply-pick-good-tip = The goods the seller can promise today: up to half of what it makes in a year, and up to what the buyer asks for.
supply-good-line = up to { $most } a year · { $price } each
supply-sort-fits = Surplus and shortage
supply-sort-money = Highest value
supply-no-good = Today { ART($seller) } { V($seller, "has", "have") } nothing to promise { ART($buyer) }: one makes too little, the other asks for none, or the two do not trade.
supply-good-missing = Pick the good of the contract.
supply-price-world = World price
supply-price-agreed = Agreed price
supply-firm = Firm
supply-intention = Intention
supply-worth = Goods: { $quantity } × { $price } = { $money } a year.
supply-worth-term = Goods: { $quantity } × { $price } = { $money } a year, { $whole } in { $term }.
supply-over = More than can be promised: up to { $most } a year.
supply-lower = Lower to { $most }
supply-settled-none = Companies pay for the goods. The treasuries settle nothing: the price is the world's.
supply-settled = Companies pay for the goods. For the difference from the world price, the treasury of { ART($payer) } pays that of { ART($paid) } { $money } a year.
supply-intention-line = It is a goal: nothing has to be delivered and nothing is settled. In free trade, { ART($buyer) } { V($buyer, "prefers", "prefer") } to buy from { ART($seller) }.
supply-between = From { ART($seller) } to { ART($buyer) }: { $before } → { $after } a year.
supply-home = { $country }: price { $price } → { $new }; finds { $met } → { $found } of what it asks for.
supply-why = { $good }: { ART($country) } { V($country, "finds", "find") } only { $met } of what it asks for.
supply-force-world = { $good }: { $quantity } a year, at the world price.
supply-force-agreed = { $good }: { $quantity } a year, at { $price } each.
supply-force-under = { $good }: { $quantity } a year, { $share } under the world price.
supply-force-over = { $good }: { $quantity } a year, { $share } over the world price.
supply-force-intention = { $good }: a goal of { $quantity } a year. Nothing has to be delivered.
supply-force-starts = Deliveries start on Monday.
supply-year = In { $year }, { $sent } of { $owed } were delivered.
supply-late = This year's count includes { $late } missing from { $year }. If the two years together deliver less than 90% of what was owed, the promise is broken.
supply-year-settled = Difference from the world price in { $year }: the treasury of { ART($payer) } paid that of { ART($paid) } { $money }.
supply-unpaid = The last settlement between the treasuries was not paid.
supply-year-short = { $year }: { $sent } of { $owed }
supply-years = Earlier years: { $years }.
supply-outcome = { $good }: { $sent } of { $owed } were delivered during the contract.
