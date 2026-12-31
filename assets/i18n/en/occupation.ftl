# Occupied land: the map's tip, the state panel and the garrison marks.

occupation-title = Occupation
occupation-by = Occupied by { ART($by) } { $weeks ->
    [0] this week
    [1] for 1 week, since { $date }
   *[other] for { $weeks } weeks, since { $date }
}
occupation-badge = Garrison { $how }
occupation-how-coming = on the way
occupation-how-whole = complete
occupation-how-short = short
occupation-how-very-short = very short
occupation-need = { $need } men needed
occupation-kept = { $kept } of { $need } men needed
occupation-row = { $name }: { $value }
occupation-garrison = Garrison
occupation-garrison-tip = The military police that keeps order in occupied land. When men are missing, the resistance grows. Garrison formations serve first; what is missing comes from the field army, up to half of it, and those men do not fight at the front.
occupation-from = { $posts } from garrison formations, { $field } taken from the field army
occupation-posts = From garrison formations
occupation-field = Taken from the field army
occupation-resistance = { $level }, { $way ->
    [up] rising { $step } points a week
    [down] falling { $step } points a week
   *[flat] steady
}
occupation-resistance-name = Resistance
occupation-taken = Taken by the occupier each week
occupation-split = The men are counted for all the land the country occupies. This state's part is an estimate from what it demands.
occupation-war = See the war
occupation-peace = Propose peace
occupation-peace-offered = See the peace offered
occupation-led = The leader of our side, who negotiates the peace: { $leader }.
occupation-queue = See the garrison order: { $men } men on the way
occupation-order = Order a garrison: { $men } men
occupation-order-tip = { $men } men in garrison formations are missing for all the land we occupy, with the orders already given counted. The button opens the order filled in; nothing is asked before you confirm.
