# A terra ocupada: a dica do mapa, a ficha do estado e as marcas da guarnição.

occupation-title = Ocupação
occupation-by = Ocupado { POR($by) } { $weeks ->
    [0] nesta semana
    [1] há 1 semana, desde { $date }
   *[other] há { $weeks } semanas, desde { $date }
}
occupation-badge = Guarnição { $how }
occupation-how-coming = a caminho
occupation-how-whole = completa
occupation-how-short = curta
occupation-how-very-short = muito curta
occupation-need = precisa de { $need } homens
occupation-kept = { $kept } de { $need } homens necessários
occupation-row = { $name }: { $value }
occupation-garrison = Guarnição
occupation-garrison-tip = A polícia militar que mantém a ordem na terra ocupada. Quando falta gente, a resistência cresce. Primeiro servem as formações de guarnição; o que faltar sai do exército de campo, até a metade dele, e quem sai não luta na frente.
occupation-from = { $posts } de formações de guarnição, { $field } tirados do exército de campo
occupation-posts = De formações de guarnição
occupation-field = Tirados do exército de campo
occupation-resistance = { $level }, { $way ->
    [up] subindo { $step } { $many ->
        [yes] pontos
       *[no] ponto
    } por semana
    [down] caindo { $step } { $many ->
        [yes] pontos
       *[no] ponto
    } por semana
   *[flat] estável
}
occupation-resistance-name = Resistência
occupation-taken = O ocupante leva por semana
occupation-split = Os homens são contados para toda a terra que o país ocupa. A parte deste estado é estimada pelo que ele exige.
occupation-war = Ver a guerra
occupation-peace = Propor a paz
occupation-peace-offered = Ver a paz proposta
occupation-led = Quem lidera o nosso lado e negocia a paz: { $leader }.
occupation-queue = Ver a encomenda de guarnição: { $men } homens a caminho
occupation-order = Encomendar guarnição: { $men } homens
occupation-order-tip = Faltam { $men } homens em formações de guarnição para toda a terra que ocupamos, já contada a encomenda feita. O botão abre a encomenda preenchida; nada é pedido antes de confirmar.
