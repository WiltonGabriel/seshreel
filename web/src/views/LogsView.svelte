<script lang="ts">
  import { Copy, Search, Trash2 } from 'lucide-svelte';
  import { api } from '../lib/api';
  import type { TranslationDict } from '../lib/i18n';
  import type { LogEvent, LogLevel } from '../lib/types';
  import ConfirmButton from '../components/common/ConfirmButton.svelte';
  import DiagnosticsExportMenu from '../components/common/DiagnosticsExportMenu.svelte';

  interface Props {
    logs: LogEvent[];
    t: TranslationDict;
    onCleared: () => void;
  }

  let { logs, t, onCleared }: Props = $props();

  async function handleClear() {
    await api.clearLogs();
    selectedLogId = null;
    onCleared();
  }

  const modules = ['all', 'obs', 'ffmpeg', 'ai', 'youtube', 'storage', 'watcher', 'system'];
  const levels = $derived<{ id: string; label: string }[]>([
    { id: 'all', label: t.logs.all },
    { id: 'info', label: t.logs.info },
    { id: 'warn', label: t.logs.warn },
    { id: 'error', label: t.logs.error }
  ]);

  let activeLevel = $state('all');
  let activeModule = $state('all');
  let search = $state('');
  let selectedLogId = $state<number | null>(null);
  let visibleCount = $state(60);
  let copied = $state(false);

  const filtered = $derived(
    logs.filter((l) => {
      if (activeLevel !== 'all' && l.level !== activeLevel) return false;
      if (activeModule !== 'all' && l.module !== activeModule) return false;
      const q = search.trim().toLowerCase();
      if (!q) return true;
      return (
        l.message.toLowerCase().includes(q) ||
        l.module.toLowerCase().includes(q) ||
        (l.error_code ?? '').toLowerCase().includes(q) ||
        (l.suggested_action ?? '').toLowerCase().includes(q)
      );
    })
  );

  const visibleLogs = $derived(filtered.slice(0, visibleCount));

  const selectedLog = $derived(
    filtered.find((l) => l.id === selectedLogId) ??
      filtered.find((l) => l.level === 'error') ??
      filtered[0] ??
      null
  );

  function moduleCount(m: string): number {
    if (m === 'all') return logs.length;
    return logs.filter((l) => l.module === m).length;
  }

  function levelColor(level: LogLevel): string {
    switch (level) {
      case 'error':
        return 'var(--sr-error)';
      case 'warn':
        return 'var(--sr-warning)';
      case 'info':
        return 'var(--sr-info)';
      default:
        return 'var(--sr-text-muted)';
    }
  }

  function formatTime(iso: string): string {
    try {
      return new Date(iso).toLocaleTimeString('pt-BR', { hour12: false });
    } catch {
      return iso.slice(11, 19);
    }
  }

  async function copySelected() {
    if (!selectedLog) return;
    const text = `[${selectedLog.level.toUpperCase()}][${selectedLog.module}] ${selectedLog.message}${
      selectedLog.suggested_action ? `\nAção: ${selectedLog.suggested_action}` : ''
    }`;
    await navigator.clipboard?.writeText(text);
    copied = true;
    setTimeout(() => (copied = false), 1600);
  }
</script>

<section class="anim-float-in flex flex-col gap-5">
  <!-- Header & Telemetry bar -->
  <div class="flex flex-wrap items-center justify-between gap-4">
    <div class="flex items-center gap-3.5">
      <h1 class="sr-font-display text-3xl font-bold tracking-tight">{t.logs.title}</h1>
      <span
        class="sr-font-display flex items-center gap-2 rounded-full px-3 py-1 text-xs font-semibold"
        style="background: var(--sr-success-soft); color: var(--sr-success)"
      >
        <span class="anim-live-dot h-2 w-2 rounded-full" style="background: var(--sr-success)"></span>
        {t.logs.live}
      </span>
      <span class="sr-font-mono text-xs" style="color: var(--sr-text-muted)">
        {t.logs.showing} {visibleLogs.length} {t.logs.of} {filtered.length}
      </span>
    </div>

    <div class="flex items-center gap-2.5">
      <ConfirmButton
        label={t.common.clear}
        confirmLabel="Limpar logs?"
        onConfirm={handleClear}
        class="sr-spring sr-font-display flex cursor-pointer items-center gap-2 rounded-full px-4 py-2.5 text-xs font-semibold"
      >
        {#snippet icon()}
          <Trash2 size={14} />
        {/snippet}
      </ConfirmButton>
      <DiagnosticsExportMenu label={t.logs.exportDiag} />
    </div>
  </div>

  <!-- Filter toolbar -->
  <div class="sr-glass flex flex-col gap-3 rounded-3xl p-4">
    <div class="flex flex-wrap items-center justify-between gap-3">
      <div class="flex flex-wrap items-center gap-1.5">
        {#each levels as lvl}
          <button
            type="button"
            onclick={() => {
              activeLevel = lvl.id;
              visibleCount = 60;
            }}
            class="sr-spring sr-font-display cursor-pointer rounded-full px-3.5 py-1.5 text-xs font-semibold"
            style={activeLevel === lvl.id
              ? 'background: var(--sr-accent); color: #fff;'
              : 'background: var(--sr-surface); color: var(--sr-text-muted);'}
          >
            {lvl.label}
          </button>
        {/each}
      </div>

      <div
        class="flex min-w-[220px] items-center gap-2 rounded-full px-3.5 py-1.5"
        style="background: var(--sr-surface); border: 1px solid var(--sr-border)"
      >
        <Search size={14} style="color: var(--sr-text-muted)" />
        <input
          bind:value={search}
          placeholder={t.logs.search}
          class="w-full bg-transparent text-xs outline-none"
          style="color: var(--sr-text)"
        />
      </div>
    </div>

    <div class="flex flex-wrap items-center gap-1.5">
      {#each modules as mod}
        <button
          type="button"
          onclick={() => {
            activeModule = mod;
            visibleCount = 60;
          }}
          class="sr-spring sr-font-mono flex cursor-pointer items-center gap-1.5 rounded-full px-3 py-1 text-[11px] font-medium"
          style={activeModule === mod
            ? 'background: var(--sr-accent-soft); border: 1px solid var(--sr-accent); color: var(--sr-text);'
            : 'background: var(--sr-surface); border: 1px solid transparent; color: var(--sr-text-muted);'}
        >
          <span>{mod === 'all' ? 'todos' : mod}</span>
          <span class="opacity-70">{moduleCount(mod)}</span>
        </button>
      {/each}
    </div>
  </div>

  <!-- Scrollable Timeline + Diagnostic Inspector -->
  <div class="grid gap-5 lg:grid-cols-[1.45fr_1fr]">
    <div
      data-testid="logs-scroll-container"
      class="sr-scroll max-h-[calc(100vh-20rem)] min-h-[320px] overflow-y-auto pr-2"
    >
      <div class="relative flex flex-col gap-2.5 pl-6 pb-2">
        <!-- Vertical glowing timeline spine -->
        <div
          class="absolute top-3 bottom-3 left-2 w-px"
          style="background: linear-gradient(180deg, var(--sr-accent), var(--sr-border) 65%, transparent);"
          aria-hidden="true"
        ></div>

        {#if filtered.length === 0}
          <div class="sr-card rounded-2xl p-8 text-center text-sm" style="color: var(--sr-text-muted)">
            {t.logs.empty}
          </div>
        {:else}
          {#each visibleLogs as log, idx (log.id + '-' + log.timestamp)}
            <button
              type="button"
              onclick={() => (selectedLogId = log.id)}
              class="sr-card relative w-full cursor-pointer rounded-2xl p-4 text-left hover:-translate-y-0.5"
              style={selectedLog?.id === log.id && selectedLog?.timestamp === log.timestamp
                ? `border-color: ${levelColor(log.level)};`
                : ''}
            >
              <span
                class="absolute top-5 -left-[22px] h-3 w-3 rounded-full {idx === 0 ? 'anim-live-dot' : ''}"
                style="background: {levelColor(log.level)}; border: 2px solid var(--sr-bg);"
              ></span>

              <div class="flex flex-wrap items-center gap-2">
                <span class="sr-font-mono text-[11px]" style="color: var(--sr-text-muted)">
                  {formatTime(log.timestamp)}
                </span>
                <span
                  class="sr-font-mono rounded-full px-2 py-0.5 text-[10px] font-semibold uppercase"
                  style="background: var(--sr-surface-high); color: {levelColor(log.level)}"
                >
                  {log.module}
                </span>
                {#if log.error_code}
                  <span class="sr-font-mono text-[10px]" style="color: var(--sr-text-muted)">
                    {log.error_code}
                  </span>
                {/if}
              </div>
              <p class="mt-1.5 text-sm leading-snug">{log.message}</p>
            </button>
          {/each}

          {#if filtered.length > visibleCount}
            <button
              type="button"
              onclick={() => (visibleCount += 60)}
              class="sr-spring sr-font-display mt-1 cursor-pointer self-center rounded-full px-5 py-2 text-xs font-semibold"
              style="background: var(--sr-surface-high); color: var(--sr-text)"
            >
              Carregar mais ({filtered.length - visibleCount})
            </button>
          {/if}
        {/if}
      </div>
    </div>

    <!-- Diagnostic detail card -->
    <aside class="sr-glass h-fit rounded-3xl p-6">
      <div class="flex items-center justify-between">
              <span class="sr-font-display text-sm font-semibold uppercase tracking-wider" style="color: var(--sr-text-muted)">
          {t.logs.inspector}
        </span>
        {#if selectedLog}
          <button
            type="button"
            onclick={copySelected}
            class="sr-spring sr-font-display flex cursor-pointer items-center gap-1.5 rounded-full px-3 py-1 text-[11px] font-semibold"
            style="background: var(--sr-surface); color: var(--sr-text)"
          >
            <Copy size={12} />
            {copied ? 'Copiado' : 'Copiar'}
          </button>
        {/if}
      </div>

      {#if selectedLog}
        <div class="mt-4 flex flex-col gap-4">
          <div class="rounded-2xl p-4" style="background: var(--sr-surface-low); border: 1px solid var(--sr-border)">
            <div class="sr-font-display text-[11px] font-semibold uppercase tracking-wider" style="color: var(--sr-text-muted)">
              {t.logs.cause}
            </div>
            <p class="mt-1.5 text-sm leading-relaxed">{selectedLog.message}</p>
          </div>

          <div
            class="rounded-2xl p-4"
            style="background: {selectedLog.suggested_action
              ? 'var(--sr-accent-soft)'
              : 'var(--sr-surface-low)'}; border: 1px solid var(--sr-border)"
          >
            <div class="sr-font-display text-[11px] font-semibold uppercase tracking-wider" style="color: var(--sr-accent)">
              {t.logs.action}
            </div>
            <p class="mt-1.5 text-sm leading-relaxed">
              {selectedLog.suggested_action ?? t.logs.noAction}
            </p>
          </div>

          <div class="grid grid-cols-2 gap-2.5 text-xs">
            <div class="rounded-xl p-3" style="background: var(--sr-surface-low)">
              <span class="block text-[10px] uppercase" style="color: var(--sr-text-muted)">Módulo</span>
              <span class="sr-font-mono font-semibold">{selectedLog.module}</span>
            </div>
            <div class="rounded-xl p-3" style="background: var(--sr-surface-low)">
              <span class="block text-[10px] uppercase" style="color: var(--sr-text-muted)">Nível</span>
              <span class="sr-font-mono font-semibold" style="color: {levelColor(selectedLog.level)}">
                {selectedLog.level}
              </span>
            </div>
          </div>
        </div>
      {:else}
        <p class="mt-4 text-sm" style="color: var(--sr-text-muted)">
          Selecione um evento na timeline.
        </p>
      {/if}
    </aside>
  </div>
</section>
