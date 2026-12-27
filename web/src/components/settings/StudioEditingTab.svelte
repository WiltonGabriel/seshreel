<script lang="ts">
  import { FolderOpen, Smartphone } from 'lucide-svelte';
  import { api } from '../../lib/api';
  import {
    defaultEditPromptFor,
    defaultThumbnailPromptFor,
    SERIOUS_PALETTES
  } from '../../lib/defaults';
  import type { ResolvedLang } from '../../lib/i18n';
  import type { AppConfig, EditingPreset, ThumbnailStyle } from '../../lib/types';
  import ConfirmButton from '../common/ConfirmButton.svelte';
  import ToggleSwitch from '../common/ToggleSwitch.svelte';

  interface Props {
    draft: AppConfig;
    resolvedLang: ResolvedLang;
  }

  let { draft = $bindable(), resolvedLang }: Props = $props();

  const editPresets: { id: EditingPreset; label: string; desc: string }[] = [
    { id: 'none', label: 'Nenhuma', desc: 'Original sem re-encodar (mais rápido)' },
    { id: 'basic', label: 'Básica', desc: 'Corta silêncio nas bordas, tela parada/loading (AFK) e normaliza áudio' },
    { id: 'polished', label: 'Polida', desc: 'Básica + reduz ruído, pausas e tarja inferior' },
    { id: 'ai_directed', label: 'Assistida por IA', desc: 'A IA recebe frames/silêncios/AFK e define os cortes via JSON' }
  ];

  const thumbStyles: { id: ThumbnailStyle; label: string; desc: string }[] = [
    { id: 'clean', label: 'Limpa', desc: 'Frame nítido sem textos ou selos' },
    { id: 'episode', label: 'Episódio (#NN)', desc: 'Selo numérico sóbrio na cor escolhida' },
    { id: 'editorial', label: 'Editorial', desc: 'Faixa, gradiente e manchete profissional' },
    { id: 'ai_generated', label: 'IA (Gemini)', desc: 'Gera capa nova via API (fallback Editorial)' }
  ];

  async function pickAsset(field: 'intro_path' | 'outro_path' | 'watermark_path' | 'logo_path', exts: string[]) {
    const picked = await api.pickFile(exts);
    if (!picked) return;
    if (field === 'logo_path') {
      draft.thumbnail.logo_path = picked;
    } else {
      draft.editing[field] = picked;
    }
  }
</script>

<div class="flex flex-col gap-7">
  <!-- Shorts / TikTok vs Long Videos -->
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

  <!-- Video Editing -->
  <div class="flex flex-col gap-3">
    <div class="flex flex-wrap items-center justify-between gap-2">
      <span class="sr-font-display text-xs font-semibold uppercase tracking-wider" style="color: var(--sr-text-muted)">
        Edição de vídeo automática (padrão / longos)
      </span>
      <div class="flex flex-wrap gap-1.5">
        <button
          type="button"
          onclick={() => {
            draft.editing.game_editing_preset = 'basic';
            draft.editing.cut_afk_freeze = true;
            draft.editing.afk_min_secs = 60;
            draft.editing.use_hw_accel = true;
            draft.editing.subtitles_enabled = false;
            draft.thumbnail.style = 'episode';
          }}
          class="sr-spring cursor-pointer rounded-full px-3 py-1 text-[10px] font-semibold"
          style="background: var(--sr-surface-high); color: var(--sr-text)"
        >
          Perfil Gamer (leve)
        </button>
        <button
          type="button"
          onclick={() => {
            draft.editing.preset = 'polished';
            draft.editing.trim_silence_edges = true;
            draft.editing.cut_middle_pauses = true;
            draft.editing.normalize_audio = true;
            draft.editing.lower_third_enabled = true;
            draft.thumbnail.style = 'editorial';
            draft.rules.review_before_publish = true;
          }}
          class="sr-spring cursor-pointer rounded-full px-3 py-1 text-[10px] font-semibold"
          style="background: var(--sr-surface-high); color: var(--sr-text)"
        >
          Perfil Criador / Político
        </button>
      </div>
    </div>

    <div class="grid gap-2.5 sm:grid-cols-2 lg:grid-cols-4">
      {#each editPresets as p}
        <button
          type="button"
          onclick={() => (draft.editing.preset = p.id)}
          class="sr-spring sr-card cursor-pointer rounded-2xl p-4 text-left"
          style={draft.editing.preset === p.id
            ? 'border-color: var(--sr-accent); background: var(--sr-accent-soft);'
            : ''}
        >
          <span class="sr-font-display block text-sm font-semibold">{p.label}</span>
          <span class="mt-1 block text-[11px] leading-snug" style="color: var(--sr-text-muted)">{p.desc}</span>
        </button>
      {/each}
    </div>

    <label class="grid gap-1.5 rounded-2xl p-3.5 text-xs" style="background: var(--sr-surface-low); color: var(--sr-text-muted)">
      <span class="sr-font-display font-semibold" style="color: var(--sr-text)">Edição padrão só para Jogos (OBS)</span>
      <select
        value={draft.editing.game_editing_preset ?? ''}
        onchange={(e) => {
          const val = (e.currentTarget as HTMLSelectElement).value;
          draft.editing.game_editing_preset = val ? (val as EditingPreset) : null;
        }}
        class="rounded-xl px-3 py-2 text-xs outline-none"
        style="background: var(--sr-surface-high); border: 1px solid var(--sr-border); color: var(--sr-text)"
      >
        <option value="">Usar mesmo padrão global</option>
        <option value="none">Nenhuma (mais rápido, mantém vídeo intacto)</option>
        <option value="basic">Básica (cópia direta só ajustando áudio + AFK opcional)</option>
        <option value="polished">Polida</option>
        <option value="ai_directed">Assistida por IA</option>
      </select>
    </label>

    {#if draft.editing.preset !== 'none' || (draft.editing.game_editing_preset && draft.editing.game_editing_preset !== 'none')}
      <div class="grid gap-3 sm:grid-cols-2">
        <div class="flex items-center justify-between rounded-2xl p-3.5" style="background: var(--sr-surface-low)">
          <span class="text-xs">Cortar silêncio no início e fim</span>
          <ToggleSwitch
            checked={draft.editing.trim_silence_edges}
            label="Cortar silêncio bordas"
            onChange={(v) => (draft.editing.trim_silence_edges = v)}
          />
        </div>
        <div class="flex items-center justify-between rounded-2xl p-3.5" style="background: var(--sr-surface-low)">
          <span class="text-xs">Normalizar volume (LUFS · usa cópia direta sem re-encodar vídeo)</span>
          <ToggleSwitch
            checked={draft.editing.normalize_audio}
            label="Normalizar áudio"
            onChange={(v) => (draft.editing.normalize_audio = v)}
          />
        </div>
        <div class="flex items-center justify-between rounded-2xl p-3.5" style="background: var(--sr-surface-low)">
          <span class="text-xs">Cortar pausas longas no meio</span>
          <ToggleSwitch
            checked={draft.editing.cut_middle_pauses}
            label="Cortar pausas no meio"
            onChange={(v) => (draft.editing.cut_middle_pauses = v)}
          />
        </div>
        <div class="flex items-center justify-between rounded-2xl p-3.5" style="background: var(--sr-surface-low)">
          <span class="text-xs">Reduzir ruído de fundo (rua/vento)</span>
          <ToggleSwitch
            checked={draft.editing.denoise_audio}
            label="Reduzir ruído"
            onChange={(v) => (draft.editing.denoise_audio = v)}
          />
        </div>
      </div>

      <!-- AFK / static screen cut -->
      <div class="flex flex-col gap-2.5 rounded-2xl p-4" style="background: var(--sr-surface-low); border: 1px solid var(--sr-border)">
        <div class="flex items-center justify-between gap-3">
          <div>
            <span class="sr-font-display block text-xs font-semibold">Cortar tela parada / AFK (freezedetect)</span>
            <span class="text-[11px]" style="color: var(--sr-text-muted)">
              Ideal para jogos: não corta gameplay normal, só remove trechos longos parado no menu ou pausa.
            </span>
          </div>
          <ToggleSwitch
            checked={draft.editing.cut_afk_freeze ?? false}
            label="Cortar tela parada / AFK"
            onChange={(v) => (draft.editing.cut_afk_freeze = v)}
          />
        </div>
        {#if draft.editing.cut_afk_freeze}
          <div class="flex flex-wrap items-center gap-2 text-xs" style="color: var(--sr-text-muted)">
            <span>Tempo mínimo parado (s):</span>
            <input
              type="number"
              min="15"
              max="3600"
              value={draft.editing.afk_min_secs ?? 120}
              oninput={(e) => {
                draft.editing.afk_min_secs = Math.max(15, Number((e.currentTarget as HTMLInputElement).value) || 120);
              }}
              class="sr-font-mono w-24 rounded-xl px-3 py-1.5 text-xs outline-none"
              style="background: var(--sr-surface-high); border: 1px solid var(--sr-border); color: var(--sr-text)"
            />
            {#each [60, 120, 300] as preset}
              <button
                type="button"
                onclick={() => (draft.editing.afk_min_secs = preset)}
                class="cursor-pointer rounded-full px-2.5 py-0.5 text-[10px] font-semibold"
                style={(draft.editing.afk_min_secs ?? 120) === preset
                  ? 'background: var(--sr-accent); color: #fff;'
                  : 'background: var(--sr-surface-high); color: var(--sr-text-muted);'}
              >
                {preset < 120 ? `${preset}s` : `${preset / 60} min`}
              </button>
            {/each}
          </div>
        {/if}
      </div>

      <!-- Performance -->
      <div class="grid gap-3 rounded-2xl p-4 sm:grid-cols-2" style="background: var(--sr-surface-low); border: 1px solid var(--sr-border)">
        <div class="flex items-center justify-between gap-2">
          <div>
            <span class="sr-font-display block text-xs font-semibold">Usar GPU na edição</span>
            <span class="text-[11px]" style="color: var(--sr-text-muted)">VAAPI / NVENC / AMF com fallback automático para CPU.</span>
          </div>
          <ToggleSwitch
            checked={draft.editing.use_hw_accel ?? true}
            label="Usar GPU na edição"
            onChange={(v) => (draft.editing.use_hw_accel = v)}
          />
        </div>
        <label class="grid gap-1 text-xs" style="color: var(--sr-text-muted)">
          <span class="sr-font-display font-semibold" style="color: var(--sr-text)">Limite de threads CPU (0 = suave / metade)</span>
          <input
            type="number"
            min="0"
            max="64"
            value={draft.editing.max_cpu_threads ?? 0}
            oninput={(e) => {
              draft.editing.max_cpu_threads = Math.max(0, Number((e.currentTarget as HTMLInputElement).value) || 0);
            }}
            class="sr-font-mono rounded-xl px-3 py-1.5 text-xs outline-none"
            style="background: var(--sr-surface-high); border: 1px solid var(--sr-border); color: var(--sr-text)"
          />
        </label>
      </div>

      <!-- Optional watermark -->
      <div class="flex flex-wrap items-center gap-2 rounded-2xl p-3.5" style="background: var(--sr-surface-low)">
        <span class="text-xs font-medium flex-1 truncate">
          Marca d'água no vídeo (PNG): <span class="sr-font-mono opacity-75">{draft.editing.watermark_path || 'Nenhuma'}</span>
        </span>
        {#if draft.editing.watermark_path}
          <ConfirmButton
            label="Limpar"
            confirmLabel="Remover?"
            onConfirm={() => {
              draft.editing.watermark_path = null;
            }}
            class="sr-spring cursor-pointer rounded-full px-3 py-1.5 text-xs font-semibold"
            style="background: var(--sr-error-soft); color: var(--sr-error)"
          />
        {/if}
        <button
          type="button"
          onclick={() => pickAsset('watermark_path', ['png'])}
          class="sr-spring flex cursor-pointer items-center gap-1.5 rounded-full px-3.5 py-1.5 text-xs font-semibold"
          style="background: var(--sr-surface-high); color: var(--sr-text)"
        >
          <FolderOpen size={12} /> Escolher
        </button>
      </div>

      <!-- Lower third -->
      <div class="flex flex-col gap-3 rounded-2xl p-4" style="background: var(--sr-surface-low); border: 1px solid var(--sr-border)">
        <div class="flex items-center justify-between">
          <div>
            <span class="sr-font-display text-xs font-semibold block">Tarja inferior (Lower Third)</span>
            <span class="text-[11px]" style="color: var(--sr-text-muted)">Exibe nome e cargo nos primeiros segundos do vídeo.</span>
          </div>
          <ToggleSwitch
            checked={draft.editing.lower_third_enabled}
            label="Ativar tarja inferior"
            onChange={(v) => (draft.editing.lower_third_enabled = v)}
          />
        </div>
        {#if draft.editing.lower_third_enabled}
          <div class="grid gap-3 sm:grid-cols-3">
            <input
              bind:value={draft.editing.lower_third_name}
              placeholder="Nome (ex.: Ver. João Silva)"
              class="rounded-xl px-3 py-2 text-xs outline-none"
              style="background: var(--sr-surface-high); border: 1px solid var(--sr-border); color: var(--sr-text)"
            />
            <input
              bind:value={draft.editing.lower_third_role}
              placeholder="Cargo (ex.: Câmara Municipal)"
              class="rounded-xl px-3 py-2 text-xs outline-none"
              style="background: var(--sr-surface-high); border: 1px solid var(--sr-border); color: var(--sr-text)"
            />
            <div class="flex items-center gap-2">
              <input
                type="color"
                bind:value={draft.editing.lower_third_accent_hex}
                class="h-9 w-12 cursor-pointer rounded-lg border-0 bg-transparent"
              />
              <input
                type="number"
                min="2"
                max="20"
                bind:value={draft.editing.lower_third_duration_secs}
                class="sr-font-mono w-full rounded-xl px-3 py-2 text-xs outline-none"
                style="background: var(--sr-surface-high); border: 1px solid var(--sr-border); color: var(--sr-text)"
                title="Duração em segundos"
              />
            </div>
          </div>
        {/if}
      </div>
    {/if}

    <!-- Automatic Subtitles (AI Transcription) -->
    <div class="flex flex-col gap-2.5 rounded-2xl p-4" style="background: var(--sr-surface-low); border: 1px solid var(--sr-border)">
      <div class="flex items-center justify-between gap-3">
        <div>
          <span class="sr-font-display text-xs font-semibold block">Legendas automáticas no vídeo (Transcrição por IA)</span>
          <span class="text-[11px]" style="color: var(--sr-text-muted)">
            Transcreve a fala com IA e grava as legendas sincronizadas direto no vídeo (adaptadas para 16:9 e Shorts).
          </span>
        </div>
        <ToggleSwitch
          checked={draft.editing.subtitles_enabled ?? false}
          label="Ativar legendas automáticas"
          onChange={(v) => (draft.editing.subtitles_enabled = v)}
        />
      </div>
      <div
        class="rounded-xl px-3 py-2 text-[11px] leading-snug"
        style={draft.editing.subtitles_enabled
          ? 'background: var(--sr-warning-soft); border: 1px solid rgba(245, 158, 11, 0.35); color: var(--sr-text);'
          : 'background: var(--sr-surface-high); color: var(--sr-text-muted);'}
      >
        <strong style={draft.editing.subtitles_enabled ? 'color: var(--sr-warning)' : ''}>Aviso de consumo:</strong>
        transcrever o áudio completo usa significativamente mais tokens/cota da sua API de IA (requer provedor via API como Gemini) e aumenta o tempo de renderização do vídeo.
      </div>
    </div>

    <!-- Editable Edit System Prompt -->
    <div class="grid gap-1.5 pt-1">
      <div class="flex items-center justify-between">
        <span class="sr-font-display text-xs font-semibold" style="color: var(--sr-text-muted)">
          System Prompt — Edição de Vídeo (IA)
        </span>
        <ConfirmButton
          label="Restaurar padrão"
          confirmLabel="Restaurar?"
          danger={false}
          onConfirm={() => {
            draft.editing.edit_system_prompt = defaultEditPromptFor(resolvedLang);
          }}
          class="sr-spring cursor-pointer rounded-full px-3 py-1 text-[11px] font-semibold"
        />
      </div>
      <textarea
        bind:value={draft.editing.edit_system_prompt}
        rows="4"
        class="sr-font-mono rounded-2xl px-3.5 py-2.5 text-xs leading-relaxed outline-none"
        style="background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text)"
      ></textarea>
    </div>
  </div>

  <!-- Thumbnail Studio -->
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

    <!-- Serious color swatches -->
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
            onclick={() => pickAsset('logo_path', ['png'])}
            class="sr-spring flex cursor-pointer items-center gap-1 rounded-full px-3 py-1 text-[11px] font-semibold"
            style="background: var(--sr-surface-high); color: var(--sr-text)"
          >
            <FolderOpen size={11} /> Escolher
          </button>
        </div>
      </div>

      <!-- Live 16:9 Thumbnail Preview -->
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

    <!-- Editable Thumbnail System Prompt -->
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
</div>
