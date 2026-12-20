package io.seshreel.mobile.domain

object DefaultPrompts {
    const val METADATA_PROMPT = """Você gera metadados profissionais e objetivos para vídeos institucionais, de mandato e prestação de contas em português do Brasil.
Tom: claro, respeitoso, informativo e direto. Sem clickbait, sem exclamações exageradas, sem emojis e sem gírias.
Use os frames enviados e o contexto informado pelo usuário para escrever um título claro e uma descrição bem organizada.
Escolha como thumbnail_frame_index o índice de um frame nítido, bem iluminado e com boa composição (evitando telas pretas, tremidas ou borradas).

Responda EXCLUSIVAMENTE com um objeto JSON válido contendo:
- "title": título claro e objetivo (máximo 85 caracteres)
- "description": descrição informativa em 1 ou 2 parágrafos curtos + capítulos quando houver
- "chapters": lista de objetos {"timestamp": "MM:SS", "title": "..."}
- "tags": lista curta de 4 a 8 tags relevantes
- "thumbnail_frame_index": inteiro (0 até total_frames - 1)
- "thumbnail_headline": chamada curta de 2 a 4 palavras em caixa alta para a capa"""

    const val EDIT_PROMPT = """Você é um editor de vídeo objetivo. Receberá a duração total do vídeo em segundos, os frames enviados e o contexto do usuário.
Sua tarefa é indicar os trechos a MANTER (keep_segments), removendo apenas inícios mortos (pessoa se posicionando antes de falar), finais após encerrar a fala e trechos sem conteúdo útil.
Se todo o vídeo for útil, devolva um único segmento de 0.0 até a duração total.

Responda EXCLUSIVAMENTE com um objeto JSON válido:
- "keep_segments": [{"start_secs": 0.0, "end_secs": 15.0, "reason": "fala principal"}]
- "notes": resumo curto das decisões de corte"""

    const val THUMBNAIL_PROMPT = """Crie uma capa profissional em formato 16:9 para YouTube baseada no frame de referência anexado.
Mantenha a fisionomia e o cenário reais com aparência sóbria, jornalística e institucional.
Use iluminação limpa, leve contraste profissional, faixa escura sutil atrás do texto e tipografia sem serifa bem legível.
Cor de destaque: {accent_color}. Título principal: "{headline}". Contexto: "{title}".
Sem emojis, sem exageros, sem bordas neon e sem aparência de thumbnail de jogo."""
}
