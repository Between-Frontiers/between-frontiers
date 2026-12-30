## The navy's task forces (MF1 to MF6), the war window's "Navy" tab
war-tab-fleet = Navy
fleet-title = Task forces
fleet-basis = A task force takes ships of each type and carries out a mission. The ships left over follow the natural rule: stronger than the main enemy, they blockade the zone most of its routes pass; weaker, they stay in the zone of ours. Changing zone takes weeks, by the distance, and on the way the force does not fight.
fleet-peace = At peace: the missions act only in war; what is ordered now holds when it begins.
fleet-no-ships = The country has no ships.
fleet-ships = Ships: { $ships }.
fleet-ships-battleship = { $count ->
    [one] { $n } battleship
   *[other] { $n } battleships
}
fleet-ships-carrier = { $count ->
    [one] { $n } aircraft carrier
   *[other] { $n } aircraft carriers
}
fleet-ships-cruiser = { $count ->
    [one] { $n } cruiser
   *[other] { $n } cruisers
}
fleet-ships-destroyer = { $count ->
    [one] { $n } destroyer
   *[other] { $n } destroyers
}
fleet-ships-submarine = { $count ->
    [one] { $n } submarine
   *[other] { $n } submarines
}
fleet-ships-escort = { $count ->
    [one] { $n } escort
   *[other] { $n } escorts
}
fleet-ships-coastal = { $count ->
    [one] { $n } coastal defence ship
   *[other] { $n } coastal defence ships
}
fleet-ships-mine_warfare = { $count ->
    [one] { $n } mine warfare ship
   *[other] { $n } mine warfare ships
}
fleet-ships-transport = { $count ->
    [one] { $n } transport
   *[other] { $n } transports
}
fleet-none = No task force: the whole navy follows the natural rule.
fleet-force = Task force { $n }: { $ships }
fleet-force-empty = no ships
fleet-row = { $unit }: { $free } free of { $total }
fleet-row-tip = How many ships of this type the task force takes. Losses and new ships of the type are shared out in the proportion set here.
fleet-all = All
fleet-all-tip = Takes every ship that is free.
fleet-sailing = Sailing to { $zone }: { $count ->
    [one] { $weeks } week left.
   *[other] { $weeks } weeks left.
}
fleet-at = In { $zone }.
fleet-not-yet = Still in port: it sails next week.
fleet-in-port = In port.
fleet-waits-war = In port: it sails when the war begins.
fleet-returning = Sailing back to port: { $count ->
    [one] { $weeks } week left.
   *[other] { $weeks } weeks left.
}
fleet-out-of-reach = The enemy has no coast: the navy cannot reach it, only protect our trade.
fleet-change = Change
fleet-undo = Undo
fleet-new = New task force
fleet-draft = Task force { $n }
fleet-mission = Mission
fleet-enemy = Against whom
fleet-no-enemy = The country is at war with no one: this mission needs an enemy.
fleet-zone = Zone
fleet-zone-own = { $zone }: most of our routes
fleet-zone-own-tip = Most of the shortest routes between our ports and those of other countries pass this zone.
fleet-zone-enemy = { $zone }: most of { $enemy }'s routes
fleet-coast = Enemy coastal state
fleet-no-coast = No enemy state has a port in this zone.
fleet-draft-empty = Choose at least one ship.
fleet-draft-incomplete = Choose what the mission needs.
fleet-send = Give the order
fleet-drop = Discard
fleet-mission-natural = Natural rule
fleet-mission-control = Control a zone
fleet-mission-blockade = Blockade an enemy
fleet-mission-in_port = Stay in port
fleet-mission-escort = Escort
fleet-mission-bombard = Bombard the coast
fleet-mission-attack_trade = Attack trade
fleet-mission-natural-tip = Stronger than the main enemy, it blockades the zone most of its routes pass; weaker, it stays in the zone of ours.
fleet-mission-control-tip = It fights whoever is in the zone at war with the country; the stronger surface left controls the zone.
fleet-mission-blockade-tip = It stays in the zone most of the enemy's routes pass, stronger or not.
fleet-mission-in_port-tip = It does not fight, lose ships or control anything.
fleet-mission-escort-tip = While it has at least the surface of the enemy present, the zone does not close the country's trade.
fleet-mission-bombard-tip = While the country controls the zone, the force's guns join the land fire in the coastal state chosen.
fleet-mission-attack_trade-tip = Its submarines cut the enemy's trade through the zone, while any are left after its escort.
fleet-mission-natural-line = Mission: natural rule.
fleet-mission-control-line = Mission: control { $zone }.
fleet-mission-blockade-line = Mission: blockade { ART($enemy) }.
fleet-mission-in_port-line = Mission: stay in port.
fleet-mission-escort-line = Mission: escort in { $zone }.
fleet-mission-bombard-line = Mission: bombard { $state } from { $zone }.
fleet-mission-attack_trade-line = Mission: attack { ART($enemy) }'s trade in { $zone }.
