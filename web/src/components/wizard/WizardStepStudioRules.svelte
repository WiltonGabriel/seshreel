<script lang="ts">
  import { SERIOUS_PALETTES } from '../../lib/defaults';
  import type { AppConfig, EditingPreset, ThumbnailStyle } from '../../lib/types';

  interface Props {
    draft: AppConfig;
  }

  let { draft = $bindable() }: Props = $props();

  let discardUnit = $state<'secs' | 'mins'>('secs');
  const discardDisplay = $derived(
    discardUnit === 'mins'
      ? Math.round((draft.rules.min_session_discard_secs / 60) * 10) / 10
      : draft.rules.min_session_discard_secs
  );
  function setDiscardDisplay(raw: number) {
    const val = Math.max(0, Number(raw) || 0);
    draft.rules.min_session_discard_secs = discardUnit === 'mins' ? Math.round(val * 60) : Math.round(val);
  }

  const editOpts: { id: EditingPreset; label: string; desc: string }[] = [
    { id: 'none', label: 'Nenhuma', desc: 'Original intacto' },
    { id: 'basic', label: 'Básica', desc: 'Bordas, AFK/loading + voz' },
    { id: 'polished', label: 'Polida', desc: 'Ruído, pausas e tarja' },
    { id: 'ai_directed', label: 'IA', desc: 'Cortes guiados por IA' }
  ];

  const thumbOpts: { id: ThumbnailStyle; label: string }[] = [
    { id: 'clean', label: 'Limpa' },
    { id: 'episode', label: 'Episódio #NN' },
    { id: 'editorial', label: 'Editorial' },
    { id: 'ai_generated', label: 'IA (Gemini)' }
  ];
</script>

<div class="flex flex-col gap-5">
  <div>
    <h2 class="sr-font-display text-xl font-bold">Edição, Capa e Regras</h2>
    <p class="mt-1 text-xs" style="color: var(--sr-text-muted)">
      Ajuste como os vídeos serão editados e os limites de segurança de armazenamento.
    </p>
  </div>

  <!-- Editing & Thumbnail -->
  <div class="grid gap-3 md:grid-cols-2">
    <div class="flex flex-col gap-2 rounded-2xl p-4" style="background: var(--sr-surface-low); border: 1px solid var(--sr-border)">
      <span class="sr-font-display text-xs font-semibold">Nível de edição automática</span>
      <div class="grid grid-cols-2 gap-2">
        {#each editOpts as e}
          <button
            type="button"
            onclick={() => (draft.editing.preset = e.id)}
            class="sr-spring cursor-pointer rounded-xl p-2.5 text-left"
            style={draft.editing.preset === e.id
              ? 'background: var(--sr-accent-soft); border: 1px solid var(--sr-accent);'
              : 'background: var(--sr-surface-high); border: 1px solid transparent;'}
          >
            <span class="sr-font-display block text-xs font-semibold">{e.label}</span>
            <span class="text-[10px]" style="color: var(--sr-text-muted)">{e.desc}</span>
          </button>
        {/each}
      </div>
    </div>

    <div class="flex flex-col gap-2 rounded-2xl p-4" style="background: var(--sr-surface-low); border: 1px solid var(--sr-border)">
      <span class="sr-font-display text-xs font-semibold">Estilo de thumbnail</span>
      <div class="grid grid-cols-2 gap-2">
        {#each thumbOpts as s}
          <button
            type="button"
            onclick={() => (draft.thumbnail.style = s.id)}
            class="sr-spring cursor-pointer rounded-xl px-3 py-2 text-xs font-semibold"
            style={draft.thumbnail.style === s.id
              ? 'background: var(--sr-accent-soft); border: 1px solid var(--sr-accent);'
              : 'background: var(--sr-surface-high); border: 1px solid transparent;'}
          >
            {s.label}
          </button>
        {/each}
      </div>
      <div class="mt-1 flex flex-wrap gap-1.5">
        {#each SERIOUS_PALETTES as pal}
          <button
            type="button"
            onclick={() => {
              draft.thumbnail.accent_color = pal.accent;
              draft.thumbnail.bg_color = pal.bg;
              draft.thumbnail.text_color = pal.text;
              draft.editing.lower_third_accent_hex = pal.accent;
            }}
            class="flex h-6 w-6 cursor-pointer items-center justify-center rounded-full"
            style="background: {pal.accent}; outline: {draft.thumbnail.accent_color === pal.accent ? '2px solid var(--sr-text)' : 'none'}; outline-offset: 2px;"
            title={pal.name}
          ></button>
        {/each}
      </div>
    </div>
  </div>

  <!-- Short (Shorts/TikTok) threshold -->
  <div class="flex flex-wrap items-center justify-between gap-3 rounded-2xl p-4" style="background: var(--sr-surface-low); border: 1px solid var(--sr-border)">
    <div>
      <span class="sr-font-display block text-xs font-semibold">Limite para vídeo Curto (Shorts / TikTok)</span>
      <span class="text-[11px]" style="color: var(--sr-text-muted)">
        Vídeos verticais até esse tempo ganham tag #Shorts e usam sua thumbnail configurada; acima disso são tratados como Longos.
      </span>
    </div>
    <div class="flex items-center gap-1.5">
      {#each [{ s: 60, l: '60s' }, { s: 90, l: '90s' }, { s: 180, l: '3 min' }] as p}
        <button
          type="button"
          onclick={() => (draft.editing.short_max_duration_secs = p.s)}
          class="sr-spring cursor-pointer rounded-full px-3 py-1.5 text-xs font-semibold"
          style={draft.editing.short_max_duration_secs === p.s
            ? 'background: var(--sr-accent); color: #fff;'
            : 'background: var(--sr-surface-high); color: var(--sr-text-muted);'}
        >
          {p.l}
        </button>
      {/each}
    </div>
  </div>

  <!-- Clear Rules Grid -->
  <div class="grid gap-3 sm:grid-cols-2">
    {#if draft.mode !== 'creator'}
      <label class="grid gap-1 text-xs rounded-2xl p-4" style="background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text-muted)">
        <span class="sr-font-display font-semibold" style="color: var(--sr-text)">Corte automático (min)</span>
        <input
          type="number"
          min="0"
          bind:value={draft.rules.split_interval_mins}
          class="sr-font-mono rounded-xl px-3 py-2 text-sm outline-none"
          style="background: var(--sr-surface-high); border: 1px solid var(--sr-border); color: var(--sr-text)"
        />
        <span class="text-[11px]">Divide gravações longas em episódios a cada X minutos (0 = desativa).</span>
      </label>

      <div class="grid gap-1 text-xs rounded-2xl p-4" style="background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text-muted)">
        <div class="flex items-center justify-between gap-2">
          <span class="sr-font-display font-semibold" style="color: var(--sr-text)">Descarte se menor que</span>
          <div class="flex rounded-full p-0.5 text-[10px] font-semibold" style="background: var(--sr-surface-high)">
            <button
              type="button"
              onclick={() => (discardUnit = 'secs')}
              class="cursor-pointer rounded-full px-2 py-0.5"
              style={discardUnit === 'secs' ? 'background: var(--sr-accent); color: #fff;' : 'color: var(--sr-text-muted);'}
            >seg</button>
            <button
              type="button"
              onclick={() => (discardUnit = 'mins')}
              class="cursor-pointer rounded-full px-2 py-0.5"
              style={discardUnit === 'mins' ? 'background: var(--sr-accent); color: #fff;' : 'color: var(--sr-text-muted);'}
            >min</button>
          </div>
        </div>
        <input
          type="number"
          min="0"
          step={discardUnit === 'mins' ? '0.5' : '1'}
          value={discardDisplay}
          oninput={(e) => setDiscardDisplay(Number((e.currentTarget as HTMLInputElement).value))}
          class="sr-font-mono rounded-xl px-3 py-2 text-sm outline-none"
          style="background: var(--sr-surface-high); border: 1px solid var(--sr-border); color: var(--sr-text)"
        />
        <span class="text-[11px]">Apenas para gravações do OBS (Shorts enviados manualmente nunca são descartados).</span>
      </div>
    {/if}

    <label class="grid gap-1 text-xs rounded-2xl p-4" style="background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text-muted)">
      <span class="sr-font-display font-semibold" style="color: var(--sr-text)">Espaço livre mínimo no disco (GB)</span>
      <input
        type="number"
        min="1"
        bind:value={draft.rules.disk_guard_min_gb}
        class="sr-font-mono rounded-xl px-3 py-2 text-sm outline-none"
        style="background: var(--sr-surface-high); border: 1px solid var(--sr-border); color: var(--sr-text)"
      />
      <span class="text-[11px]">Interrompe gravações se o espaço livre do HD/SSD cair abaixo desse valor.</span>
    </label>

    <label class="grid gap-1 text-xs rounded-2xl p-4" style="background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text-muted)">
      <span class="sr-font-display font-semibold" style="color: var(--sr-text)">Máximo de armazenamento do app (GB)</span>
      <input
        type="number"
        min="0"
        bind:value={draft.rules.max_app_storage_gb}
        class="sr-font-mono rounded-xl px-3 py-2 text-sm outline-none"
        style="background: var(--sr-surface-high); border: 1px solid var(--sr-border); color: var(--sr-text)"
      />
      <span class="text-[11px]">0 = ilimitado. Ex.: 100 GB — alerta ao chegar em 80%.</span>
    </label>
  </div>
</div>
