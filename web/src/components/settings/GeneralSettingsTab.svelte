<script lang="ts">
  import { AlertTriangle, Copy, Globe, Monitor, Moon, RotateCcw, Sun } from 'lucide-svelte';
  import { defaultCreatorPromptFor, defaultSystemPromptFor } from '../../lib/defaults';
  import type { LanguagePreference, ResolvedLang, TranslationDict } from '../../lib/i18n';
  import type { AppConfig, SystemDiagnosticsInfo, ThemePreference } from '../../lib/types';
  import ConfirmButton from '../common/ConfirmButton.svelte';
  import ToggleSwitch from '../common/ToggleSwitch.svelte';

  interface Props {
    draft: AppConfig;
    theme: ThemePreference;
    langPref: LanguagePreference;
    resolvedLang: ResolvedLang;
    t: TranslationDict;
    sysInfo: SystemDiagnosticsInfo | null;
    installingFfmpeg: boolean;
    ffmpegNotice: string | null;
    ffmpegError: string | null;
    onThemeChange: (theme: ThemePreference) => void;
    onLanguageSelect: (lang: LanguagePreference) => void;
    onInstallFfmpeg: () => void;
    onOpenWizard: () => void;
    onAppliedModeDefaults: () => void;
  }

  let {
    draft = $bindable(),
    theme,
    langPref,
    resolvedLang,
    t,
    sysInfo,
    installingFfmpeg,
    ffmpegNotice,
    ffmpegError,
    onThemeChange,
    onLanguageSelect,
    onInstallFfmpeg,
    onOpenWizard,
    onAppliedModeDefaults
  }: Props = $props();

  let copiedSteam = $state(false);
  let steamVariant = $state<'standard' | 'gamemode'>('standard');
  const steamCmd = $derived(
    steamVariant === 'gamemode'
      ? 'seshreel run --game "Nome do Jogo" -- gamemoderun %command%'
      : 'seshreel run --game "Nome do Jogo" -- %command%'
  );

  const themes = $derived<{ id: ThemePreference; label: string; icon: typeof Sun }[]>([
    { id: 'light', label: t.settings.light, icon: Sun },
    { id: 'dark', label: t.settings.dark, icon: Moon },
    { id: 'system', label: t.settings.system, icon: Monitor }
  ]);

  const langOptions = $derived<{ id: LanguagePreference; label: string }[]>([
    { id: 'auto', label: t.settings.langAuto },
    { id: 'pt-BR', label: 'Português' },
    { id: 'en', label: 'English' }
  ]);

  function applyModeDefaults() {
    if (draft.mode === 'creator') {
      draft.ai.analyze_audio = true;
      draft.ai.system_prompt = defaultCreatorPromptFor(resolvedLang);
      draft.editing.preset = 'basic';
      draft.editing.short_max_duration_secs = 180;
      draft.editing.short_thumbnail_style = null;
      draft.thumbnail.style = 'editorial';
    } else {
      draft.ai.analyze_audio = false;
      draft.ai.system_prompt = defaultSystemPromptFor(resolvedLang);
      draft.editing.preset = 'basic';
      draft.editing.cut_afk_freeze = true;
      draft.editing.afk_min_secs = 60;
      draft.editing.trim_silence_edges = false;
      draft.editing.normalize_audio = false;
      draft.thumbnail.style = 'clean';
    }
    onAppliedModeDefaults();
  }

  async function copySteamCmd() {
    await navigator.clipboard?.writeText(steamCmd);
    copiedSteam = true;
    setTimeout(() => (copiedSteam = false), 1600);
  }
</script>

<div id="sec-mode" class="grid gap-3 scroll-mt-6">
  <span class="sr-font-display text-xs font-semibold uppercase tracking-wider" style="color: var(--sr-text-muted)">
    Modo de uso
  </span>
  <div class="grid grid-cols-1 gap-2.5 sm:grid-cols-3">
    {#each [
      { id: 'obs', label: 'Gravar Apps (OBS)', desc: 'Captura automática via OBS' },
      { id: 'creator', label: 'Criador (Upload)', desc: 'Arraste vídeos prontos (sem OBS)' },
      { id: 'both', label: 'Ambos', desc: 'OBS + upload direto' }
    ] as m}
      <button
        type="button"
        onclick={() => (draft.mode = m.id as AppConfig['mode'])}
        class="sr-spring sr-card flex cursor-pointer flex-col items-start gap-1 rounded-2xl p-4 text-left"
        style={draft.mode === m.id
          ? 'border-color: var(--sr-accent); background: var(--sr-accent-soft);'
          : ''}
      >
        <span class="sr-font-display text-sm font-semibold">{m.label}</span>
        <span class="text-[11px]" style="color: var(--sr-text-muted)">{m.desc}</span>
      </button>
    {/each}
  </div>
  <div class="flex flex-wrap items-center justify-between gap-2 pt-1">
    <span class="text-[11px]" style="color: var(--sr-text-muted)">
      Trocar o modo nunca apaga suas credenciais do OBS, YouTube ou IA.
    </span>
    <button
      type="button"
      onclick={applyModeDefaults}
      class="sr-spring sr-font-display cursor-pointer rounded-full px-3.5 py-1.5 text-[11px] font-semibold"
      style="background: var(--sr-surface-high); color: var(--sr-text)"
    >
      Aplicar padrões recomendados deste modo
    </button>
  </div>
</div>

<div id="sec-appearance" class="grid gap-3 scroll-mt-6">
  <span class="sr-font-display text-xs font-semibold uppercase tracking-wider" style="color: var(--sr-text-muted)">
    {t.settings.theme}
  </span>
  <div class="grid grid-cols-3 gap-3">
    {#each themes as item}
      <button
        type="button"
        onclick={() => {
          onThemeChange(item.id);
          draft.ui.theme = item.id;
        }}
        class="sr-spring sr-card flex cursor-pointer flex-col items-center gap-2 rounded-2xl p-5"
        style={theme === item.id
          ? 'border-color: var(--sr-accent); background: var(--sr-accent-soft); color: var(--sr-text);'
          : 'color: var(--sr-text-muted);'}
      >
        <item.icon size={20} />
        <span class="sr-font-display text-sm font-semibold">{item.label}</span>
      </button>
    {/each}
  </div>
</div>

<div id="sec-language" class="grid gap-3 scroll-mt-6">
  <span class="sr-font-display text-xs font-semibold uppercase tracking-wider" style="color: var(--sr-text-muted)">
    {t.settings.language}
  </span>
  <div class="grid grid-cols-3 gap-3">
    {#each langOptions as opt}
      <button
        type="button"
        onclick={() => onLanguageSelect(opt.id)}
        class="sr-spring sr-card flex cursor-pointer flex-col items-center gap-2 rounded-2xl p-4"
        style={langPref === opt.id
          ? 'border-color: var(--sr-accent); background: var(--sr-accent-soft); color: var(--sr-text);'
          : 'color: var(--sr-text-muted);'}
      >
        <Globe size={18} />
        <span class="sr-font-display text-sm font-semibold">{opt.label}</span>
      </button>
    {/each}
  </div>
</div>

<div id="sec-lifecycle" class="grid gap-3 scroll-mt-6">
  <span class="sr-font-display text-xs font-semibold uppercase tracking-wider" style="color: var(--sr-text-muted)">
    Execução e ciclo de vida
  </span>
  <div class="grid gap-3 sm:grid-cols-2">
    <div class="flex items-center justify-between gap-2 rounded-2xl p-4" style="background: var(--sr-surface-low)">
      <div class="min-w-0">
        <span class="block text-sm">Iniciar com o sistema</span>
        <span class="block text-[11px]" style="color: var(--sr-text-muted)">
          Mantém o app pronto na bandeja ao ligar o PC
        </span>
      </div>
      <ToggleSwitch
        checked={draft.ui.launch_at_login ?? true}
        label="Iniciar com o sistema"
        onChange={(v) => (draft.ui.launch_at_login = v)}
      />
    </div>
    <div class="flex items-center justify-between gap-2 rounded-2xl p-4" style="background: var(--sr-surface-low)">
      <div class="min-w-0">
        <span class="block text-sm">Fechar automaticamente após o jogo</span>
        <span class="block text-[11px]" style="color: var(--sr-text-muted)">
          Encerra sozinho após finalizar a fila de edição/envio
        </span>
      </div>
      <ToggleSwitch
        checked={draft.ui.auto_exit_after_session ?? false}
        label="Fechar automaticamente após o jogo"
        onChange={(v) => (draft.ui.auto_exit_after_session = v)}
      />
    </div>
    <div class="flex items-center justify-between gap-2 rounded-2xl p-4" style="background: var(--sr-surface-low)">
      <span class="text-sm">Minimizar para bandeja</span>
      <ToggleSwitch
        checked={draft.ui.minimize_to_tray}
        label="Minimizar para bandeja"
        onChange={(v) => (draft.ui.minimize_to_tray = v)}
      />
    </div>
    <div class="flex items-center justify-between gap-2 rounded-2xl p-4" style="background: var(--sr-surface-low)">
      <span class="text-sm">Iniciar minimizado</span>
      <ToggleSwitch
        checked={draft.ui.start_minimized}
        label="Iniciar minimizado"
        onChange={(v) => (draft.ui.start_minimized = v)}
      />
    </div>
  </div>

  {#if draft.ui.auto_exit_after_session}
    <div
      class="flex flex-col gap-2 rounded-2xl p-4 text-xs"
      style="background: var(--sr-warning-soft); border: 1px solid rgba(245, 158, 11, 0.35); color: var(--sr-text)"
    >
      <div class="flex items-start gap-2">
        <AlertTriangle size={15} class="mt-0.5 shrink-0" style="color: var(--sr-warning)" />
        <div class="grid gap-1 leading-relaxed">
          <p>
            <strong>Modo sob demanda ativo:</strong> para o SeshReel abrir sozinho ao abrir o jogo ou aplicativo, configure o comando <code>seshreel run</code> nas <strong>Opções de inicialização</strong> (Steam, Lutris, Heroic ou atalho do app).
          </p>
          <p style="color: var(--sr-text-muted)">
            Ao fechar o jogo, o SeshReel aguarda terminar a edição e o envio na fila antes de fechar sozinho.
          </p>
        </div>
      </div>
      {#if draft.ui.launch_at_login ?? true}
        <div class="flex justify-end">
          <button
            type="button"
            onclick={() => (draft.ui.launch_at_login = false)}
            class="sr-spring sr-font-display cursor-pointer rounded-full px-3.5 py-1.5 text-[11px] font-semibold"
            style="background: var(--sr-surface-low); color: var(--sr-text); border: 1px solid var(--sr-border)"
          >
            Desativar início com o sistema
          </button>
        </div>
      {/if}
    </div>
  {/if}
</div>

{#if sysInfo && (!sysInfo.ffmpeg_available || !sysInfo.ffprobe_available)}
  <div class="flex flex-wrap items-center justify-between gap-4 rounded-2xl p-5" style="background: var(--sr-warning-soft); border: 1px solid var(--sr-warning)">
    <span class="text-sm" style="color: var(--sr-warning)">FFmpeg / FFprobe ausente</span>
    <button
      type="button"
      onclick={onInstallFfmpeg}
      disabled={installingFfmpeg}
      class="sr-spring sr-font-display cursor-pointer rounded-full px-5 py-2.5 text-xs font-semibold text-white"
      style="background: var(--sr-accent)"
    >
      {installingFfmpeg ? 'Baixando…' : 'Baixar FFmpeg portátil'}
    </button>
  </div>
{/if}
{#if ffmpegNotice}
  <div class="rounded-2xl p-4 text-xs" style="background: var(--sr-success-soft); color: var(--sr-success)">
    {ffmpegNotice}
  </div>
{/if}
{#if ffmpegError}
  <div class="rounded-2xl p-4 text-xs" style="background: var(--sr-error-soft); color: var(--sr-error)">
    {ffmpegError}
  </div>
{/if}

<div class="flex flex-wrap items-center justify-between gap-4 rounded-2xl p-5" style="background: var(--sr-surface-low); border: 1px solid var(--sr-border)">
  <div>
    <span class="sr-font-display block text-sm font-semibold">Setup inicial</span>
    <span class="text-xs" style="color: var(--sr-text-muted)">
      {draft.ui.wizard_completed ? 'Concluído' : 'Pendente'}
    </span>
  </div>
  <ConfirmButton
    label="Refazer Setup"
    confirmLabel="Abrir setup?"
    danger={false}
    onConfirm={onOpenWizard}
    class="sr-spring sr-font-display flex cursor-pointer items-center gap-2 rounded-full px-5 py-2.5 text-xs font-semibold"
  >
    {#snippet icon()}
      <RotateCcw size={13} />
    {/snippet}
  </ConfirmButton>
</div>

<div id="sec-steam" class="flex flex-col gap-2.5 rounded-2xl p-5 scroll-mt-6" style="background: var(--sr-surface-low); border: 1px solid var(--sr-border)">
  <div class="flex flex-wrap items-center justify-between gap-2">
    <span class="sr-font-display text-xs font-semibold uppercase tracking-wider" style="color: var(--sr-text-muted)">
      Steam (inicia o SeshReel e aplica obs-gamecapture automaticamente)
    </span>
    <div class="flex gap-1.5">
      <button
        type="button"
        onclick={() => (steamVariant = 'standard')}
        class="sr-spring sr-font-display cursor-pointer rounded-full px-3 py-1 text-[11px] font-semibold"
        style={steamVariant === 'standard'
          ? 'background: var(--sr-accent); color: #fff;'
          : 'background: var(--sr-surface-high); color: var(--sr-text-muted);'}
      >
        Padrão
      </button>
      <button
        type="button"
        onclick={() => (steamVariant = 'gamemode')}
        class="sr-spring sr-font-display cursor-pointer rounded-full px-3 py-1 text-[11px] font-semibold"
        style={steamVariant === 'gamemode'
          ? 'background: var(--sr-accent); color: #fff;'
          : 'background: var(--sr-surface-high); color: var(--sr-text-muted);'}
      >
        Com gamemoderun
      </button>
    </div>
  </div>
  <div class="flex flex-wrap items-center justify-between gap-3">
    <code class="sr-font-mono text-xs" style="color: var(--sr-text)">
      {steamCmd}
    </code>
    <button
      type="button"
      onclick={copySteamCmd}
      class="sr-spring sr-font-display flex cursor-pointer items-center gap-1.5 rounded-full px-3 py-1.5 text-xs font-semibold"
      style="background: var(--sr-surface-high); color: var(--sr-text)"
    >
      <Copy size={12} />
      {copiedSteam ? 'Copiado' : 'Copiar'}
    </button>
  </div>
  <span class="text-[11px]" style="color: var(--sr-text-muted)">
    {steamVariant === 'gamemode'
      ? 'Use esta opção somente se você já usa gamemoderun.'
      : 'Não precisa de gamemoderun se você não usa GameMode.'}
  </span>
</div>
