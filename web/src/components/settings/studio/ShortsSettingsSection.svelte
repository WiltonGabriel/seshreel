<script lang="ts">
  import { Smartphone } from 'lucide-svelte';
  import type { AppConfig, EditingPreset, ThumbnailStyle } from '../../../lib/types';
  import ToggleSwitch from '../../common/ToggleSwitch.svelte';

  interface Props {
    draft: AppConfig;
  }

  let { draft = $bindable() }: Props = $props();
</script>

<div class="flex flex-col gap-3 rounded-2xl p-5" style="background: var(--sr-surface-low); border: 1px solid var(--sr-border)">
  <div class="flex items-center justify-between gap-3">
    <div class="flex items-center gap-2.5">
      <Smartphone size={18} style="color: var(--sr-accent)" />
      <div>
        <span class="sr-font-display block text-sm font-semibold">Vídeos Curtos (Shorts / TikTok) vs. Longos</span>
        <span class="text-[11px]" style="color: var(--sr-text-muted)">
          Classifica automaticamente no upload (você também pode escolher manualmente antes de enviar).
        </span>
      </div>
    </div>
    <ToggleSwitch
      checked={draft.editing.auto_detect_shorts}
      label="Detectar Shorts automaticamente"
      onChange={(v) => (draft.editing.auto_detect_shorts = v)}
    />
  </div>

  <div class="grid gap-3 pt-1 sm:grid-cols-2 lg:grid-cols-3">
    <div class="grid gap-1.5 text-xs" style="color: var(--sr-text-muted)">
      <span class="sr-font-display font-semibold" style="color: var(--sr-text)">Limite máximo para Curto (s)</span>
      <input
        type="number"
        min="15"
        max="600"
        bind:value={draft.editing.short_max_duration_secs}
        class="sr-font-mono rounded-xl px-3.5 py-2 text-sm outline-none"
        style="background: var(--sr-surface-high); border: 1px solid var(--sr-border); color: var(--sr-text)"
      />
      <div class="flex flex-wrap gap-1">
        {#each [{ s: 60, l: '60s' }, { s: 90, l: '90s' }, { s: 180, l: '3 min (padrão)' }] as p}
          <button
            type="button"
            onclick={() => (draft.editing.short_max_duration_secs = p.s)}
            class="cursor-pointer rounded-full px-2.5 py-0.5 text-[10px] font-semibold"
            style={draft.editing.short_max_duration_secs === p.s
              ? 'background: var(--sr-accent); color: #fff;'
              : 'background: var(--sr-surface); color: var(--sr-text-muted);'}
          >
            {p.l}
          </button>
        {/each}
      </div>
    </div>

    <label class="grid gap-1.5 text-xs" style="color: var(--sr-text-muted)">
      <span class="sr-font-display font-semibold" style="color: var(--sr-text)">Edição para Curtos</span>
      <select
        value={draft.editing.short_editing_preset ?? ''}
        onchange={(e) => {
          const val = (e.currentTarget as HTMLSelectElement).value;
          draft.editing.short_editing_preset = val ? (val as EditingPreset) : null;
        }}
        class="rounded-xl px-3 py-2 text-xs outline-none"
        style="background: var(--sr-surface-high); border: 1px solid var(--sr-border); color: var(--sr-text)"
      >
        <option value="">Usar padrão global</option>
        <option value="none">Nenhuma</option>
        <option value="basic">Básica (limpeza rápida)</option>
        <option value="polished">Polida</option>
        <option value="ai_directed">Assistida por IA</option>
      </select>
    </label>

    <label class="grid gap-1.5 text-xs" style="color: var(--sr-text-muted)">
      <span class="sr-font-display font-semibold" style="color: var(--sr-text)">Capa para Curtos</span>
      <select
        value={draft.editing.short_thumbnail_style ?? ''}
        onchange={(e) => {
          const val = (e.currentTarget as HTMLSelectElement).value;
          draft.editing.short_thumbnail_style = val ? (val as ThumbnailStyle) : null;
        }}
        class="rounded-xl px-3 py-2 text-xs outline-none"
        style="background: var(--sr-surface-high); border: 1px solid var(--sr-border); color: var(--sr-text)"
      >
        <option value="">Usar mesmo estilo global (com thumbnail)</option>
        <option value="editorial">Editorial</option>
        <option value="episode">Episódio (#NN)</option>
        <option value="ai_generated">IA (Gemini)</option>
        <option value="clean">Limpa (sem texto)</option>
      </select>
    </label>
  </div>

  <div class="grid gap-3 sm:grid-cols-2">
    <div class="flex items-center justify-between rounded-xl px-3.5 py-2.5" style="background: var(--sr-surface-high)">
      <span class="text-xs">Exigir vertical/quadrado (9:16 ou 1:1)</span>
      <ToggleSwitch
        checked={draft.editing.short_require_vertical}
        label="Exigir formato vertical"
        onChange={(v) => (draft.editing.short_require_vertical = v)}
      />
    </div>
    <div class="flex items-center justify-between rounded-xl px-3.5 py-2.5" style="background: var(--sr-surface-high)">
      <span class="text-xs">Adicionar tag #Shorts automaticamente</span>
      <ToggleSwitch
        checked={draft.editing.short_auto_hashtag}
        label="Tag #Shorts automática"
        onChange={(v) => (draft.editing.short_auto_hashtag = v)}
      />
    </div>
  </div>
</div>
