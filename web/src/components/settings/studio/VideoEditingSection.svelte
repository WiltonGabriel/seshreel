<script lang="ts">
  import { FolderOpen } from 'lucide-svelte';
  import { defaultEditPromptFor } from '../../../lib/defaults';
  import type { ResolvedLang } from '../../../lib/i18n';
  import type { AppConfig, EditingPreset } from '../../../lib/types';
  import ConfirmButton from '../../common/ConfirmButton.svelte';
  import ToggleSwitch from '../../common/ToggleSwitch.svelte';

  interface Props {
    draft: AppConfig;
    resolvedLang: ResolvedLang;
    onPickAsset: (field: 'watermark_path', exts: string[]) => Promise<void>;
  }

  let { draft = $bindable(), resolvedLang, onPickAsset }: Props = $props();

  const editPresets: { id: EditingPreset; label: string; desc: string }[] = [
    { id: 'none', label: 'Nenhuma', desc: 'Original sem re-encodar (mais rápido)' },
    { id: 'basic', label: 'Básica', desc: 'Corta apenas trechos longos parados na mesma tela (AFK/loading)' },
    { id: 'polished', label: 'Polida', desc: 'Básica + reduz ruído, pausas e tarja inferior' },
    { id: 'ai_directed', label: 'Assistida por IA', desc: 'A IA recebe frames/silêncios/AFK e define os cortes via JSON' }
  ];
</script>

<div class="flex flex-col gap-3">
  <div class="flex flex-wrap items-center justify-between gap-2">
    <span class="sr-font-display text-xs font-semibold uppercase tracking-wider" style="color: var(--sr-text-muted)">
      Edição de vídeo automática (padrão / longos)
    </span>
    <div class="flex flex-wrap gap-1.5">
      <button
        type="button"
        onclick={() => {
          draft.editing.preset = 'basic';
          draft.editing.game_editing_preset = 'basic';
          draft.editing.trim_silence_edges = false;
          draft.editing.cut_middle_pauses = false;
          draft.editing.normalize_audio = false;
          draft.editing.denoise_audio = false;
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
      <option value="basic">Básica (corta apenas tela parada / AFK)</option>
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

    <div id="sec-afk-edit" class="flex flex-col gap-2.5 rounded-2xl p-4 scroll-mt-6" style="background: var(--sr-surface-low); border: 1px solid var(--sr-border)">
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
        <div class="flex items-center justify-between gap-2 rounded-xl px-3.5 py-2" style="background: var(--sr-surface-high)">
          <span class="text-xs">Mostrar resumo de cortes AFK na Fila (ex.: -18m30s)</span>
          <ToggleSwitch
            checked={draft.editing.show_afk_trim_summary ?? true}
            label="Mostrar resumo de cortes AFK na Fila"
            onChange={(v) => (draft.editing.show_afk_trim_summary = v)}
          />
        </div>
      {/if}
    </div>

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
        onclick={() => onPickAsset('watermark_path', ['png'])}
        class="sr-spring flex cursor-pointer items-center gap-1.5 rounded-full px-3.5 py-1.5 text-xs font-semibold"
        style="background: var(--sr-surface-high); color: var(--sr-text)"
      >
        <FolderOpen size={12} /> Escolher
      </button>
    </div>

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
