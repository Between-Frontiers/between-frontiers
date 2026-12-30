# Population panel of the HUD.

cmd-window-population = Population
    .short = Population
cmd-hud-toggle-population = HUD: show or hide the population panel
    .short = HUD people
hud-panel-population = Population
bar-population-panel = Population

population-title = Population
population-close = Close
population-waiting = Advance one day to see the pyramid and the rates.
population-subtitle = { $country }, as of { $month }
population-month = { $month } { $year }
population-pyramid = Age pyramid
population-whole-country = Whole country
population-whole-empire = Whole country, colonies included
population-no-sexes = Each age group covers men and women.
population-rates = Rates
population-people = People
population-life = Life expectancy
population-years = { $n } years
population-tfr = Children/woman
population-births = Births
population-deaths = Deaths
population-migration = Net migration
population-vacancy = Pull of the jobs on people from abroad
population-vacancy-note = Empty jobs for farm labourers and labourers: { $empty } of { $places } ({ $share }). The larger the empty share, the more people come from other countries; × 1 is no empty job. Income, distance and the immigration law count too.
population-rates-when = Last month as a yearly rate, per thousand.
population-why = Why so many or so few are born
population-why-lead = What holds births down in the country: index { $score } (higher, fewer children)
population-no-data = No figures before the first month.
population-weight = Weight
population-term-child-survival = Child survival
population-term-schooling = Mothers' schooling
population-term-off-farm = Work off the farm
population-term-comfort = Comfort
population-term-contraception = Contraception
population-term-land = Land hunger
population-term-religion = Religion
population-hidden = not shown
population-by-class = Children per woman, by class
population-by-class-wait = Missing from the save. Returns on the next 15th.
population-by-class-note = Each class has its own children: the mothers' schooling, child survival and contraception are the state's; comfort and work off the farm are the class's own; land hunger weighs on all.
population-communities = Communities
population-communities-rest = Other communities
population-communities-wait = Available on the 15th after the monthly update.
population-communities-note = Culture and religion of the people here. Newcomers join the community of their culture; once a year some of the minorities take the country's main culture and the majority's religion, more slowly where they are many in the state and where the law discriminates against them.
population-term-diffusion = Diffusion by language
population-cause-diffusion = Diffusion by language { $value }: the share of the peoples of the same language family, outside this state, who live where families already have fewer children. The larger it is, the sooner fertility tends to fall here.
population-term-custom = Custom of small families
population-cause-custom = Custom of small families { $value }: it starts at the schooling mothers had when the game began and climbs, over a generation, towards how far the peoples of the same language families have already gone from large to small families. It does not fall back.
population-no-net-measure = no net measurement
population-households = How households live
population-households-note =
    Last week's figures. Income: in money, per person, after tax, at a year's pace; the food peasants grow for themselves is left out. Saved: the part of the income the household does not spend; it rises with fear, when household confidence falls.
    Basic: food, fuel, plain clothing and shelter. Daily: meat, fruit, furniture, clothes and medicine. Comfort: transport, communication, appliances and services.
population-households-saved = Saved
population-households-daily = Daily
population-households-comfort = Comfort
population-households-tip = { $name }, with dependants: { $people }. Money at hand: { $weeks } weeks of income. Luxury met: { $luxury }.
population-households-spend-all = What they do not set aside they spend. What they set aside goes to the investment fund, which builds factories and private works.
population-households-spend-capped = What they set aside goes to the investment fund, which builds factories and private works. Once their needs are met, what is still left goes there too.
population-communities-short = In January, some of the minorities assimilate.
population-cause-child-survival = Child survival { $value }: fewer children die before five, fewer are born to replace them.
population-cause-schooling = Mothers' schooling { $value }: the literacy of a generation ago.
population-cause-off-farm = Work off the farm { $value }: in town a child costs instead of helping.
population-cause-comfort = Comfort { $value }: the share of comfort needs the families meet.
population-cause-contraception = Contraception { $value }: what the country uses, as far as the mothers went to school.
population-why-note = Land hunger also slows births where farms are crowded, but the simulation does not show its share; the values above are averages over the classes, each with its own children (table by class); culture enters as diffusion along language; religion stays out until an effect net of schooling and income is measured.
population-roads = Where they came from and went
population-immigrants = Communities of foreign origin, with descendants
population-emigrants = Communities abroad, with descendants
population-none = None.
population-waves = Open waves
population-no-waves = No wave open.
population-waves-ended = Waves that ended, by road
population-push-land = land hunger
population-push-hunger = hunger
population-push-poverty = poverty
population-push-frontier = land to clear abroad
population-push-chain = relatives already there
population-wave = { $from } → { $to }, since { $since }: { $people }, for { $cause }.
population-wave-ended = { $from } → { $to }, { $since }–{ $until }: { $people } in { $count ->
    [one] one wave
   *[other] { $count } waves
    }; opened by { $cause }, last closed because { $end }.
population-end-eased = the pressure eased
population-end-closed = the door closed
population-end-full = the destination filled up
population-end-no-pull = nothing drew them any more
population-end-border = the border changed
population-immigrants-note = People here by country of origin. Community: the communities of 1925, everyone who came since and their children. "Since 1925" counts only those who arrived, without children.
population-emigrants-note = People of this country abroad, counted the same way. "Since 1925" counts only those who left, without children.
population-arrived = Since 1925: { $n }, without their children.
population-level-none = no school, cannot read
population-level-reads = reads without school
population-level-primary = primary
population-level-secondary = secondary
population-level-tertiary = tertiary
population-schooling = Schooling: { $literate } can read
population-schooling-note = Schooling by cohort: each year's enrolment becomes schooling when the cohort passes 15 (primary), 20 (secondary) and 25 (tertiary). Building schools raises enrolment within the year, the schooling of the young in a few years and adult literacy slowly. The adult literacy campaign is in the Agendas.
population-schooling-start = The schooling of the start, read from the data of 1925: the schools begin to count on { $day }.
population-pupils-primary = Primary (5–14)
population-pupils-secondary = Secondary (15–19)
population-pupils-tertiary = Higher (20–24)
population-mean-years = Years of schooling (25–64)
population-missing-graduates = Jobs waiting for graduates
population-schooling-short = Highest level of those aged 15 and over
population-pick-state = Pick a state
population-other-states = { $n ->
    [one] one other state
   *[other] { $n } other states
    }
population-growth = Growth a year
population-growth-tip = Births { $births }, deaths { $deaths }, net migration { $migration }: last month as a yearly rate.
population-ages-young = Aged 0 to 14
population-ages-working = Aged 15 to 64
population-ages-old = 65 and over
population-outline-country = Outline: the country, at the size of this state.
population-classes = Classes
population-other-classes = { $n ->
    [one] one other class
   *[other] { $n } other classes
    }
population-numbers = See the numbers
population-households-lead = Basic needs met; beside them, yearly income per person.
population-households-money = ${ $n }
population-pupils = Enrolment, of the ages of each level
population-metropole = Metropole
population-colonies = Colonies
population-all-classes = All classes
population-mean = mean
population-term-sum = Value { $value } × weight { $weight }.
