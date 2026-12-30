# The war window's "Frentes" tab and the map's "Frentes" lens (switch fronts).
war-tab-war = War
} you send to it. The line no front covers stands empty, and the enemy walks in if it attacks. Every change holds at once; the map's "Fronts" lens shows the line.
} · in reserve: { $army ->
    [contingents] { $reserve ->
        [one] 1 contingent
       *[other] { $reserve } contingents
    }
   *[other] { $reserve ->
        [one] 1 division
       *[other] { $reserve } divisions
    }
} ({ $reserve_men } men) · on the way: { $moving } · sent nowhere: { $idle }
fronts-estimated = Which theatre each contingent stands in is an estimate by population, until your first order to send one.
fronts-front-name = Front against { ART($enemy) }
} · { $km } km · { $density } men per km · { $army ->
    [contingents] { $divisions ->
        [one] 1 contingent
       *[other] { $divisions } contingents
    }
   *[other] { $divisions ->
        [one] 1 division
       *[other] { $divisions } divisions
    }
}
}
} attacking.
} attacking.
fronts-objective = Objective: { $state }
fronts-objective-none = none
fronts-objective-other = { $state } ({ $country })
fronts-objective-chosen = Objective chosen on the map: { $state }
fronts-objective-set = Set the objective
fronts-draw-list = Edit the states
}
fronts-more = More about the front
fronts-delete = Delete the front…
fronts-drawing = Drawing the front against { ART($enemy) }
fronts-drawing-help = Click the line's states on the map to put them in or take them out. { $states ->
    [one] 1 state
   *[other] { $states } states
}, { $km } km of line. Enter ends the choice, Escape cancels.
fronts-draw-save = Save the front
fronts-draw-cancel = Cancel
fronts-line-state = { $state } · { $km } km · against { ART($enemies) }
fronts-confirm-draw = The states that leave this front stand without a front: { $km } km of line uncovered, where the enemy walks in. Save it so?
fronts-confirm-delete = Deleting the front leaves { $km } km of line uncovered, and its { $army ->
    [contingents] contingents
   *[other] divisions
} are sent nowhere (they neither fight nor reinforce). Delete?
}: { $km } km of line uncovered. Send them so?
fronts-confirm-strand = Another front loses all its states: its { $men } men have no line to defend until you send them here. Save it so?
fronts-no-line = A front with no territory: the { $men } men on it defend no line.
fronts-no-line-send = Send them all to the one with the territory: { $order }
fronts-confirm-yes = Confirm
fronts-confirm-no = Keep as it is
}
fronts-place-reserve = Reserve
fronts-place-idle = Sent nowhere
fronts-place-gone = Deleted front
} · { $men } men. Click a line to put it in or take it out; Shift and click, or a drag over the lines, takes the range.
fronts-send-to = { $place } (up to { $weeks ->
    [one] 1 week
   *[other] { $weeks } weeks
} by rail)
fronts-send-sea = { $place } (at least { $weeks ->
    [one] 1 week
   *[other] { $weeks } weeks
}, part of it by sea)
fronts-send-undated = { $place } (no date: the way is closed)
fronts-send-none = { $place } (no way there)
fronts-send-part = { $order } · { $n } with no way there
}
}
fronts-division = No. { $id } · { $unit }, generation { $generation }
fronts-mixed = { $kind } and others
fronts-named = { $name } · { $kind }
}
lens-ties-fronts = Fronts: yours, and the line uncovered
legend-fronts-none = No fronts drawn: the rule is off or the country is not at war.
legend-fronts-front = Front against { ART($enemy) }
legend-fronts-objective = The front's objective (hatched)
legend-fronts-open = Line without a front: { $km } km
tip-fronts-front = Front against { ART($enemy) } · { $density } men per km · { $army ->
    [contingents] { $divisions ->
        [one] 1 contingent
       *[other] { $divisions } contingents
    }
   *[other] { $divisions ->
        [one] 1 division
       *[other] { $divisions } divisions
    }
}
tip-fronts-open = No front: { $km } km uncovered
tip-fronts-objective = Objective of the front against { ART($enemy) }
points-reason-front = Before leaving line without a front
fronts-map-coming = +{ $men } on the way
fronts-map-coming-in = +{ $men } in { $days ->
    [one] 1 day
   *[other] { $days } days
}
fronts-map-coming-within = +{ $men } within { $days ->
    [one] 1 day
   *[other] { $days } days
}
tip-fronts-line = Line without a front
tip-fronts-line-click = Nobody defends here: the enemy walks in where it attacks.
    Click to make a front.

## A front that took everything
fronts-no-line-home = Bring them all back to the reserve: { $order }
fronts-map-over = occupied territory
tip-fronts-over = No line is left to defend: click to send these men to another front or bring them back to the reserve.
