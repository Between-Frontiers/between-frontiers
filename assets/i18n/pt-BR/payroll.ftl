# A folha do Estado, página do Orçamento.
payroll-title = Folha do Estado
payroll-back = ‹ Orçamento
payroll-open = Abrir a folha ›
payroll-open-line = Contratar, demitir ou mudar o salário
payroll-a-week = { $sum }/semana
payroll-summary = { $servants } servidores · decide: { $staff } · salário { $pay } do privado · decide: { $payer }
payroll-summary-tip = O que o Estado deve por semana a servidores, clero e soldados.

payroll-paid = Folha em dia · { $sum }/semana · { $share } da receita
payroll-late = Folha atrasada: paga { $share } · { $paid } de { $due } por semana
payroll-late-tip = A parte que não é paga se perde: o Estado não fica devendo e não paga depois.
payroll-cash = Caixa: { $weeks } semanas de receita. Abaixo de { $needed }, a folha atrasa, até pagar só 10 %, e a parte não paga se perde.
payroll-short = Para voltar a pagar tudo, faltam { $weeks } semanas de receita em caixa ({ $sum }).
payroll-bonds = O Tesouro já vende títulos toda semana até ter { $weeks } semanas em caixa. Se não chega lá, faltam compradores.
payroll-to-tax = Subir imposto ›
payroll-to-purchases = Cortar compras ›
payroll-to-reserve = Subir a reserva ›
payroll-to-bonds = Onde vender títulos ›

payroll-missing = Faltam { $n } servidores: { $sum } de imposto por semana deixam de ser cobrados.
payroll-missing-free = Faltam { $n } servidores para o número necessário.
payroll-coming = Já entram { $n } no próximo mês.
payroll-coming-enough = Não é preciso aumentar a meta.
payroll-enough = Há servidores suficientes para cobrar todo o imposto.
payroll-enough-free = O número de servidores é o necessário.
payroll-spare = Sobram { $n } servidores para cobrar o imposto.
payroll-spare-idle = Sobram { $n } servidores: a mais, só aumentam o custo.
payroll-leaving = Saem { $n } no próximo mês.
payroll-low = A meta de { $target } é baixa demais para cobrar todo o imposto.
payroll-low-from = A meta de { $target } é baixa demais: o Estado cobra menos imposto a partir de { $date }.
payroll-law = { $law }: servidores e salários, sozinhos, levam a lei a { $share } do ritmo
payroll-to-laws = Ver a lei ›

payroll-group = Quem recebe
payroll-people = Pessoas
payroll-cost = Por semana
payroll-share = Da receita
payroll-servants = Servidores
payroll-clergy = Clero
payroll-soldiers = Soldados
payroll-total = Total
payroll-paid-of = { $paid } de { $due }
payroll-servants-tip = Cobram o imposto. Para cobrar tudo são precisos { $needed }. O governo, quando decide, busca { $rule } por mil habitantes.
payroll-clergy-tip = O clero que o Tesouro paga. O governo, quando decide, busca { $rule } por mil habitantes.
payroll-soldiers-tip = Os soldados em serviço, da metrópole e das colônias.
payroll-bar-tip = A largura da barra é a parte do grupo na folha; o preenchimento, o que foi pago.
payroll-soldiers-line = O número de soldados se decide na Defesa
payroll-to-forces = Abrir a Defesa ›

payroll-staff = Servidores e clero
payroll-pay = Salário público
payroll-who = Quem decide
payroll-by-you = Você
payroll-by-government = Governo
payroll-per-mille = { $group } por mil habitantes
payroll-per-mille-tip = A meta. O pessoal chega a ela aos poucos.
payroll-equals = = { $n } pessoas
payroll-was = era { $n }
payroll-least = todo o imposto pede { $n } por mil
payroll-week = { $sum } por semana quando chegar à meta
payroll-week-late = { $sum } por semana no caixa quando chegar à meta, com a folha paga a { $share }
payroll-too-low = Baixa demais: cada servidor a menos poupa { $saves } e perde { $loses } de imposto por semana.
payroll-below = Cada servidor a menos poupa { $saves } e perde { $loses } de imposto por semana.
payroll-government = Hoje: { $servants } servidores e { $clergy } no clero. O governo contrata o que falta.
payroll-government-keeps = O governo não reduz. Para reduzir, fixe um número.
payroll-pay-of = Parte do salário privado
payroll-pay-tip = Quanto servidores, clero e soldados recebem do salário privado da mesma profissão.
payroll-pay-government = O governo paga { $share } do salário privado.
payroll-pay-effect = Vale para servidores, clero e soldados. Não muda quantos entram ou saem.

payroll-ahead = Previsão
payroll-m0 = Hoje
payroll-m1 = 1 mês
payroll-m3 = 3 meses
payroll-m12 = 12 meses
payroll-turn-lacks = { $date }: passa a faltar
payroll-turn-half = { $date }: metade do caminho
payroll-ahead-pay = Folha paga
payroll-ahead-taxes = Imposto
payroll-ahead-cash = Efeito no caixa
payroll-ahead-note = Por semana, em relação a hoje.
payroll-ahead-note-late = Por semana, em relação a hoje, com a folha paga só em parte.
payroll-as-is = Como está
payroll-as-asked = Com a proposta
payroll-difference = Diferença
payroll-in-a-year = Daqui a 12 meses. O caixa, por semana, em relação a hoje.
payroll-ahead-still = Sem mudança prevista em 12 meses.
payroll-arrives = Chega a { $n } servidores { $term }.
payroll-arrives-clergy = Chega a { $n } no clero { $term }.
payroll-months = { $n ->
    [1] em 1 mês
   *[other] em { $n } meses
}
payroll-years = em cerca de { $n } anos
payroll-long = em mais de 20 anos
payroll-pace-tip = Por mês, entra um décimo do que falta e sai um quadragésimo do que sobra.
payroll-turns = Falta gente a partir de { $date }; de { $loses } em diante, perde mais imposto do que poupa.
payroll-turns-lacks = Falta gente para cobrar o imposto a partir de { $date }.
payroll-basis = Supõe população, salário privado e caixa constantes.
payroll-basis-late = Supõe população, salário privado e caixa constantes: a folha continua paga só em parte.

payroll-nothing = Nada mudado. A folha segue como está.
payroll-pending = Mudança pendente: só vale depois de “Confirmar”
payroll-confirm = Confirmar
payroll-undo = Desfazer
