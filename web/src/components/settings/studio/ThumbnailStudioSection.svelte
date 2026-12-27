<script lang="ts">
  import { FolderOpen } from 'lucide-svelte';
  import { defaultThumbnailPromptFor, SERIOUS_PALETTES } from '../../../lib/defaults';
  import type { ResolvedLang } from '../../../lib/i18n';
  import type { AppConfig, ThumbnailStyle } from '../../../lib/types';
  import ConfirmButton from '../../common/ConfirmButton.svelte';

  interface Props {
    draft: AppConfig;
    resolvedLang: ResolvedLang;
    onPickAsset: (field: 'logo_path', exts: string[]) => Promise<void>;
  }

  let { draft = $bindable(), resolvedLang, onPickAsset }: Props = $props();

  const thumbStyles: { id: ThumbnailStyle; label: string; desc: string }[] = [
    { id: 'clean', label: 'Limpa', desc: 'Frame nítido sem textos ou selos' },
    { id: 'episode', label: 'Episódio (#NN)', desc: 'Selo numérico sóbrio na cor escolhida' },
    { id: 'editorial', label: 'Editorial', desc: 'Faixa, gradiente e manchete profissional' },
    { id: 'ai_generated', label: 'IA (Gemini)', desc: 'Gera capa nova via API (fallback Editorial)' }
  ];
</script>

<div class="flex flex-col gap-4 border-t pt-6" style="border-color: var(--sr-border)">
  <span class="sr-font-display text-xs font-semibold uppercase tracking-wider" style="color: var(--sr-text-muted)">
    Thumbnail / Capa profissional
  </span>

  <div class="grid gap-2.5 sm:grid-cols-2 lg:grid-cols-4">
    {#each thumbStyles as s}
      <button
        type="button"
        onclick={() => (draft.thumbnail.style = s.id)}
        class="sr-spring sr-card cursor-pointer rounded-2xl p-4 text-left"
        style={draft.thumbnail.style === s.id
          ? 'border-color: var(--sr-accent); background: var(--sr-accent-soft);'
          : ''}
      >
        <span class="sr-font-display block text-sm font-semibold">{s.label}</span>
        <span class="mt-1 block text-[11px] leading-snug" style="color: var(--sr-text-muted)">{s.desc}</span>
      </button>
    {/each}
  </div>

  <div class="flex flex-wrap items-center gap-2">
    <span class="text-xs mr-1" style="color: var(--sr-text-muted)">Paleta sóbria:</span>
    {#each SERIOUS_PALETTES as pal}
      <button
        type="button"
        onclick={() => {
          draft.thumbnail.accent_color = pal.accent;
          draft.thumbnail.bg_color = pal.bg;
          draft.thumbnail.text_color = pal.text;
          draft.editing.lower_third_accent_hex = pal.accent;
        }}
        class="sr-spring flex cursor-pointer items-center gap-1.5 rounded-full px-3 py-1 text-[11px] font-semibold"
        style="background: var(--sr-surface-low); border: 1px solid {draft.thumbnail.accent_color === pal.accent ? pal.accent : 'var(--sr-border)'};"
      >
        <span class="h-3 w-3 rounded-full" style="background: {pal.accent}"></span>
        <span>{pal.name}</span>
      </button>
    {/each}
  </div>

  <div class="grid gap-4 lg:grid-cols-[1.2fr_1fr]">
    <div class="grid gap-3">
      <div class="grid grid-cols-3 gap-2.5">
        <label class="grid gap-1 text-[11px]" style="color: var(--sr-text-muted)">
          <span>Destaque</span>
          <input type="color" bind:value={draft.thumbnail.accent_color} class="h-9 w-full cursor-pointer rounded-lg border-0 bg-transparent" />
        </label>
        <label class="grid gap-1 text-[11px]" style="color: var(--sr-text-muted)">
          <span>Fundo</span>
          <input type="color" bind:value={draft.thumbnail.bg_color} class="h-9 w-full cursor-pointer rounded-lg border-0 bg-transparent" />
        </label>
        <label class="grid gap-1 text-[11px]" style="color: var(--sr-text-muted)">
          <span>Texto</span>
          <input type="color" bind:value={draft.thumbnail.text_color} class="h-9 w-full cursor-pointer rounded-lg border-0 bg-transparent" />
        </label>
      </div>

      <div class="grid gap-3 sm:grid-cols-2">
        <label class="grid gap-1 text-xs" style="color: var(--sr-text-muted)">
          <span class="sr-font-display font-semibold">Selo / Subtítulo editorial</span>
          <input
            bind:value={draft.thumbnail.editorial_sublabel}
            placeholder="Ex.: PRESTAÇÃO DE CONTAS"
            class="rounded-xl px-3 py-2 text-xs outline-none"
            style="background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text)"
          />
        </label>
        <label class="grid gap-1 text-xs" style="color: var(--sr-text-muted)">
          <span class="sr-font-display font-semibold">Posição do selo (#NN)</span>
          <select
            bind:value={draft.thumbnail.badge_position}
            class="rounded-xl px-3 py-2 text-xs outline-none"
            style="background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text)"
          >
            <option value="bottom_right">Inferior direito</option>
            <option value="bottom_left">Inferior esquerdo</option>
            <option value="top_right">Superior direito</option>
            <option value="top_left">Superior esquerdo</option>
          </select>
        </label>
      </div>

      {#if draft.thumbnail.style === 'ai_generated'}
        <label class="grid gap-1 text-xs" style="color: var(--sr-text-muted)">
          <span class="sr-font-display font-semibold">Modelo de imagem (Gemini)</span>
          <input
            bind:value={draft.thumbnail.ai_image_model}
            class="sr-font-mono rounded-xl px-3 py-2 text-xs outline-none"
            style="background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text)"
          />
        </label>
      {/if}

      <div class="flex flex-wrap items-center gap-2 rounded-xl p-3" style="background: var(--sr-surface-low)">
        <span class="text-xs flex-1 truncate">
          Logo na capa (PNG): <span class="sr-font-mono opacity-75">{draft.thumbnail.logo_path || 'Nenhum'}</span>
        </span>
        {#if draft.thumbnail.logo_path}
          <ConfirmButton
            label="Limpar"
            confirmLabel="Remover?"
            onConfirm={() => {
              draft.thumbnail.logo_path = null;
            }}
            class="sr-spring cursor-pointer rounded-full px-3 py-1 text-[11px] font-semibold"
            style="background: var(--sr-error-soft); color: var(--sr-error)"
          />
        {/if}
        <button
          type="button"
          onclick={() => onPickAsset('logo_path', ['png'])}
          class="sr-spring flex cursor-pointer items-center gap-1 rounded-full px-3 py-1 text-[11px] font-semibold"
          style="background: var(--sr-surface-high); color: var(--sr-text)"
        >
          <FolderOpen size={11} /> Escolher
        </button>
      </div>
    </div>

    <div class="flex flex-col gap-1.5">
      <span class="text-[11px] font-semibold uppercase tracking-wider sr-font-display" style="color: var(--sr-text-muted)">
        Preview
      </span>
      <div
        class="relative aspect-video w-full overflow-hidden rounded-2xl"
        style="background: linear-gradient(135deg, #334155 0%, #1e293b 55%, #0f172a 100%); border: 1px solid var(--sr-border-strong); filter: {draft.thumbnail.enhance ? 'contrast(1.08) saturate(1.05)' : 'none'};"
      >
        {#if draft.thumbnail.style === 'episode'}
          <span
            class="sr-font-mono absolute rounded-lg px-3 py-1 text-base font-bold"
            style="background: {draft.thumbnail.bg_color}e6; color: {draft.thumbnail.text_color}; border: 2px solid {draft.thumbnail.accent_color}; {draft.thumbnail.badge_position.includes('top') ? 'top: 12px;' : 'bottom: 12px;'} {draft.thumbnail.badge_position.includes('left') ? 'left: 12px;' : 'right: 12px;'}"
          >
            <span style="color: {draft.thumbnail.accent_color}">#</span>04
          </span>
        {:else if draft.thumbnail.style === 'editorial' || draft.thumbnail.style === 'ai_generated'}
          <div
            class="absolute inset-x-0 bottom-0 h-3/5"
            style="background: linear-gradient(to top, {draft.thumbnail.bg_color}f0 10%, transparent 100%);"
          ></div>
          <div
            class="absolute inset-x-0 bottom-0 h-1.5"
            style="background: {draft.thumbnail.accent_color};"
          ></div>
          <div class="absolute bottom-4 left-4 flex items-stretch gap-2.5">
            <div class="w-1.5 rounded-full" style="background: {draft.thumbnail.accent_color}"></div>
            <div class="flex flex-col gap-1">
              {#if draft.thumbnail.editorial_sublabel.trim()}
                <span
                  class="w-fit rounded px-1.5 py-0.5 text-[9px] font-bold uppercase tracking-wider"
                  style="background: {draft.thumbnail.accent_color}; color: {draft.thumbnail.text_color}"
                >
                  {draft.thumbnail.editorial_sublabel}
                </span>
              {/if}
              <span
                class="sr-font-display text-base font-bold leading-tight tracking-tight"
                style="color: {draft.thumbnail.text_color}"
              >
                {draft.thumbnail.style === 'ai_generated' ? 'CAPA GERADA POR IA' : 'MANCHETE DO VÍDEO'}
              </span>
            </div>
          </div>
        {/if}
      </div>
    </div>
  </div>

  <div class="grid gap-1.5 pt-1">
    <div class="flex items-center justify-between">
      <span class="sr-font-display text-xs font-semibold" style="color: var(--sr-text-muted)">
        System Prompt — Thumbnail por IA (use &#123;accent_color&#125;, &#123;headline&#125;, &#123;title&#125;)
      </span>
      <ConfirmButton
        label="Restaurar padrão"
        confirmLabel="Restaurar?"
        danger={false}
        onConfirm={() => {
          draft.thumbnail.thumbnail_system_prompt = defaultThumbnailPromptFor(resolvedLang);
        }}
        class="sr-spring cursor-pointer rounded-full px-3 py-1 text-[11px] font-semibold"
      />
    </div>
    <textarea
      bind:value={draft.thumbnail.thumbnail_system_prompt}
      rows="4"
      class="sr-font-mono rounded-2xl px-3.5 py-2.5 text-xs leading-relaxed outline-none"
      style="background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text)"
    ></textarea>
  </div>
</div>
