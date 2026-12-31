# The war window's "Frentes" tab and the map's "Frentes" lens (switch fronts).
war-tab-war = War
war-tab-fronts = Fronts
fronts-basis = Each front is a stretch of the line you draw on the map, with the { $army ->
    [contingents] contingents
   *[other] divisions
} you send to it. The line no front covers stands empty, and the enemy walks in if it attacks. Every change holds at once; the map's "Fronts" lens shows the line.
fronts-strip = { $fronts ->
    [one] 1 front
   *[other] { $fronts } fronts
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
fronts-strip-theatres = in the theatres: { $n } ({ $men } men)
fronts-estimated = Which theatre each contingent stands in is an estimate by population, until your first order to send one.
fronts-uncovered = Line without a front: { $km } km uncovered ({ $states }). The enemy walks in where it attacks.
fronts-reinforced = Last week the reserve reinforced { $front }.
fronts-heading = Fronts
fronts-none = No front: the whole line is uncovered.
fronts-front-name = Front against { ART($enemy) }
fronts-front-figures = { $states ->
    [one] 1 state
   *[other] { $states } states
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
fronts-front-incoming = { $n } on the way, the last arriving in { $weeks ->
    [one] 1 week
   *[other] { $weeks } weeks
}
fronts-front-incoming-undated = { $n } on the way, with no date of arrival
fronts-orders = Posture against each enemy
fronts-orders-note = Holds on every front against the enemy, those still to open included, until you treat one of them differently with its own buttons, below.
fronts-orders-waiting = No front open: the order holds when one opens.
fronts-orders-apart-attack = General order: attack. { $n } of { $m } { $count ->
    [one] front
   *[other] fronts
} attacking.
fronts-orders-apart-hold = General order: hold. { $n } of { $m } { $count ->
    [one] front
   *[other] fronts
} attacking.
fronts-exception = exception
fronts-objective = Objective: { $state }
fronts-objective-none = none
fronts-objective-other = { $state } ({ $country })
fronts-objective-chosen = Objective chosen on the map: { $state }
fronts-objective-set = Set the objective
fronts-draw-map = Draw on the map
fronts-draw-list = Edit the states
fronts-select-front = { $army ->
    [contingents] Select its contingents
   *[other] Select its divisions
}
fronts-more = More about the front
fronts-delete = Delete the front…
fronts-new = New front against { ART($enemy) }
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
fronts-confirm-send = Sending these { $army ->
    [contingents] contingents away leaves fronts with no contingent
   *[other] divisions away leaves fronts with no division
}: { $km } km of line uncovered. Send them so?
fronts-confirm-strand = Another front loses all its states: its { $men } men have no line, and go to the reserve when the week turns unless you send them here. Save it so?
fronts-no-line = A front with no territory: the { $men } men on it go to the reserve when the week turns.
fronts-no-line-send = Send them all to the one with the territory: { $order }
fronts-confirm-yes = Confirm
fronts-confirm-no = Keep as it is
fronts-divisions = { $army ->
    [contingents] Contingents
   *[other] Divisions
}
fronts-show-all = All
fronts-show-theatre = In the theatres
fronts-show-moving = On the way
fronts-place-reserve = Reserve
fronts-place-idle = Sent nowhere
fronts-place-theatre = In the { $theatre } theatre
fronts-place-in = { $place } · { $theatre }
fronts-place-gone = Deleted front
fronts-select-kind = Select by kind:
fronts-kind = { $unit }, generation { $generation }
fronts-select-clear = Clear the selection
fronts-selected = { $army ->
    [contingents] { $n ->
        [one] 1 contingent selected
       *[other] { $n } contingents selected
    }
   *[other] { $n ->
        [one] 1 division selected
       *[other] { $n } divisions selected
    }
} · { $men } men. Click a line to put it in or take it out; Shift and click, or a drag over the lines, takes the range.
fronts-send = Send to:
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
fronts-under-way = { $n ->
    [one] 1 has left already and takes orders only when it arrives.
   *[other] { $n } have left already and take orders only when they arrive.
}
fronts-divisions-none = { $army ->
    [contingents] No contingent here.
   *[other] No division here.
}
fronts-division = No. { $id } · { $unit }, generation { $generation }
fronts-mixed = { $kind } and others
fronts-named = { $name } · { $kind }
fronts-men = { $men } men
fronts-arrives = { $place }, arriving in { $weeks ->
    [one] 1 week
   *[other] { $weeks } weeks
}
fronts-arrives-undated = { $place }, no date of arrival
fronts-arrives-never = { $place }, no way there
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
fronts-see = See the front on the map
fronts-map-coming = +{ $men } on the way
fronts-map-coming-in = +{ $men } in { $days ->
    [one] 1 day
   *[other] { $days } days
}
fronts-map-coming-within = +{ $men } within { $days ->
    [one] 1 day
   *[other] { $days } days
}
tip-fronts-click = Click to open this front in the War window.
tip-fronts-line = Line without a front
tip-fronts-line-click = Nobody defends here: the enemy walks in where it attacks.
    Click to make a front.

## A front that took everything
fronts-no-line-home = Bring them all back to the reserve: { $order }
fronts-map-over = occupied territory
tip-fronts-over = No line is left to defend: click to send these men to another front or bring them back to the reserve.
