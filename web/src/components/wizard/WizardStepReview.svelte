<script lang="ts">
  import { CheckCircle2, Pencil } from 'lucide-svelte';
  import type { AppConfig } from '../../lib/types';

  interface Props {
    draft: AppConfig;
    hasObsPassword: boolean;
    hasAiKey: boolean;
    onJump: (stepIdx: number) => void;
  }

  let { draft, hasObsPassword, hasAiKey, onJump }: Props = $props();

  const modeLabel = $derived(
    draft.mode === 'creator'
      ? 'Publicar Vídeos (Criador)'
      : draft.mode === 'both'
        ? 'Ambos (OBS + Upload direto)'
        : 'Gravar Apps (OBS)'
  );

  const editLabel = $derived(
    draft.editing.preset === 'ai_directed'
      ? 'Assistida por IA'
      : draft.editing.preset === 'polished'
        ? 'Polida'
        : draft.editing.preset === 'basic'
          ? 'Básica'
          : 'Nenhuma'
  );

  const thumbLabel = $derived(
    draft.thumbnail.style === 'ai_generated'
      ? 'IA (Gemini)'
      : draft.thumbnail.style === 'editorial'
        ? 'Editorial'
        : draft.thumbnail.style === 'episode'
          ? 'Episódio #NN'
          : 'Limpa'
  );
</script>

<div class="flex flex-col gap-5">
  <div class="flex items-center gap-3">
    <div
      class="flex h-11 w-11 items-center justify-center rounded-2xl"
      style="background: var(--sr-success-soft); color: var(--sr-success)"
    >
      <CheckCircle2 size={22} />
    </div>
    <div>
      <h2 class="sr-font-display text-xl font-bold">Revisão final — tudo pronto!</h2>
      <p class="text-xs" style="color: var(--sr-text-muted)">
        Confira o resumo abaixo antes de salvar. Clique em <strong>Alterar</strong> se quiser ajustar qualquer etapa.
      </p>
    </div>
  </div>

  <div class="grid gap-3 sm:grid-cols-2">
    <div class="rounded-2xl p-4" style="background: var(--sr-surface-low); border: 1px solid var(--sr-border)">
      <div class="flex items-center justify-between">
        <span class="sr-font-display text-xs font-semibold uppercase tracking-wider" style="color: var(--sr-text-muted)">Modo</span>
        <button type="button" onclick={() => onJump(0)} class="flex cursor-pointer items-center gap-1 text-[11px] font-semibold" style="color: var(--sr-accent)">
          <Pencil size={10} /> Alterar
        </button>
      </div>
      <p class="mt-1.5 text-sm font-semibold">{modeLabel}</p>
    </div>

    <div class="rounded-2xl p-4" style="background: var(--sr-surface-low); border: 1px solid var(--sr-border)">
      <div class="flex items-center justify-between">
        <span class="sr-font-display text-xs font-semibold uppercase tracking-wider" style="color: var(--sr-text-muted)">Entrada</span>
        <button type="button" onclick={() => onJump(1)} class="flex cursor-pointer items-center gap-1 text-[11px] font-semibold" style="color: var(--sr-accent)">
          <Pencil size={10} /> Alterar
        </button>
      </div>
      <p class="mt-1.5 text-sm font-semibold">
        {#if draft.mode === 'creator'}
          Upload direto {draft.rules.inbox_dir ? '+ pasta vigiada' : ''}
        {:else}
          OBS {draft.obs.host}:{draft.obs.port} ({hasObsPassword ? 'senha informada' : 'sem senha'})
        {/if}
      </p>
    </div>

    <div class="rounded-2xl p-4" style="background: var(--sr-surface-low); border: 1px solid var(--sr-border)">
      <div class="flex items-center justify-between">
        <span class="sr-font-display text-xs font-semibold uppercase tracking-wider" style="color: var(--sr-text-muted)">Destino</span>
        <button type="button" onclick={() => onJump(2)} class="flex cursor-pointer items-center gap-1 text-[11px] font-semibold" style="color: var(--sr-accent)">
          <Pencil size={10} /> Alterar
        </button>
      </div>
      <p class="mt-1.5 text-sm font-semibold">
        {draft.destination.mode === 'youtube'
          ? `YouTube (${draft.destination.youtube_privacy})`
          : `Local (${draft.destination.local_output_dir || 'pasta padrão'})`}
      </p>
    </div>

    <div class="rounded-2xl p-4" style="background: var(--sr-surface-low); border: 1px solid var(--sr-border)">
      <div class="flex items-center justify-between">
        <span class="sr-font-display text-xs font-semibold uppercase tracking-wider" style="color: var(--sr-text-muted)">IA</span>
        <button type="button" onclick={() => onJump(3)} class="flex cursor-pointer items-center gap-1 text-[11px] font-semibold" style="color: var(--sr-accent)">
          <Pencil size={10} /> Alterar
        </button>
      </div>
      <p class="mt-1.5 text-sm font-semibold">
        {draft.ai.provider === 'api'
          ? `${draft.ai.api_provider_preset} · ${draft.ai.api_model} (${hasAiKey ? 'chave pronta' : 'sem chave'})`
          : `CLI · ${draft.ai.cli_command}`}
      </p>
      <p class="text-[11px]" style="color: var(--sr-text-muted)">
        Áudio: {draft.ai.analyze_audio ? 'Ativo' : 'Desativado'}
      </p>
    </div>

    <div class="rounded-2xl p-4 sm:col-span-2" style="background: var(--sr-surface-low); border: 1px solid var(--sr-border)">
      <div class="flex items-center justify-between">
        <span class="sr-font-display text-xs font-semibold uppercase tracking-wider" style="color: var(--sr-text-muted)">Edição, Capa e Regras</span>
        <button type="button" onclick={() => onJump(4)} class="flex cursor-pointer items-center gap-1 text-[11px] font-semibold" style="color: var(--sr-accent)">
          <Pencil size={10} /> Alterar
        </button>
      </div>
      <div class="mt-2 flex flex-wrap gap-2 text-xs">
        <span class="rounded-full px-3 py-1" style="background: var(--sr-surface-high)">Edição: <strong>{editLabel}</strong></span>
        <span class="rounded-full px-3 py-1" style="background: var(--sr-surface-high)">Capa: <strong>{thumbLabel}</strong></span>
        <span class="rounded-full px-3 py-1" style="background: var(--sr-surface-high)">Curto até: <strong>{draft.editing.short_max_duration_secs}s</strong></span>
        <span class="rounded-full px-3 py-1" style="background: var(--sr-surface-high)">Disco mín.: <strong>{draft.rules.disk_guard_min_gb} GB</strong></span>
        <span class="rounded-full px-3 py-1" style="background: var(--sr-surface-high)">Teto app: <strong>{draft.rules.max_app_storage_gb > 0 ? `${draft.rules.max_app_storage_gb} GB` : 'Ilimitado'}</strong></span>
        {#if draft.mode !== 'creator'}
          <span class="rounded-full px-3 py-1" style="background: var(--sr-surface-high)">Corte: <strong>{draft.rules.split_interval_mins} min</strong></span>
          <span class="rounded-full px-3 py-1" style="background: var(--sr-surface-high)">Descarte &lt; <strong>{draft.rules.min_session_discard_secs}s</strong></span>
        {/if}
      </div>
    </div>
  </div>
</div>
