<script lang="ts">
  import { Check, Copy, Download, Save } from 'lucide-svelte';
  import { api } from '../../lib/api';

  interface Props {
    label?: string;
  }

  let { label = 'Exportar Diagnóstico' }: Props = $props();

  let menuOpen = $state(false);
  let busy = $state(false);
  let feedback = $state<string | null>(null);
  let isError = $state(false);

  function showFeedback(msg: string, err = false) {
    feedback = msg;
    isError = err;
    setTimeout(() => {
      if (feedback === msg) feedback = null;
    }, 3500);
  }

  async function handleCopy() {
    menuOpen = false;
    busy = true;
    try {
      const text = await api.getDiagnosticsText();
      await navigator.clipboard.writeText(text);
      showFeedback('Diagnóstico copiado!');
    } catch (e) {
      showFeedback(e instanceof Error ? e.message : 'Falha ao copiar diagnóstico', true);
    } finally {
      busy = false;
    }
  }

  async function handleSaveZip() {
    menuOpen = false;
    busy = true;
    try {
      const saved = await api.exportDiagnostics();
      if (saved) {
        showFeedback(`Salvo em ${saved}`);
      }
    } catch (e) {
      showFeedback(e instanceof Error ? e.message : 'Falha ao salvar ZIP', true);
    } finally {
      busy = false;
    }
  }
</script>

<div class="relative inline-flex items-center gap-2">
  {#if feedback}
    <span
      class="sr-font-display flex max-w-[260px] items-center gap-1 truncate rounded-full px-3 py-1 text-[11px] font-semibold"
      style={isError
        ? 'background: var(--sr-error-soft); color: var(--sr-error);'
        : 'background: var(--sr-success-soft); color: var(--sr-success);'}
      title={feedback}
    >
      {#if !isError}<Check size={11} />{/if}
      <span class="truncate">{feedback}</span>
    </span>
  {/if}

  <button
    type="button"
    disabled={busy}
    onclick={() => (menuOpen = !menuOpen)}
    class="sr-spring sr-font-display flex cursor-pointer items-center gap-2 rounded-full px-5 py-2.5 text-xs font-semibold text-white hover:-translate-y-0.5"
    style="background: var(--sr-accent); box-shadow: 0 10px 24px -8px var(--sr-accent-glow);"
  >
    <Download size={14} />
    <span>{busy ? 'Exportando…' : label}</span>
  </button>

  {#if menuOpen}
    <button
      type="button"
      class="fixed inset-0 z-40 cursor-default bg-transparent"
      aria-label="Fechar menu"
      onclick={() => (menuOpen = false)}
    ></button>
    <div
      class="sr-glass absolute top-full right-0 z-50 mt-2 flex min-w-[230px] flex-col gap-1 rounded-2xl p-1.5 shadow-xl"
      style="border: 1px solid var(--sr-border-strong)"
    >
      <button
        type="button"
        onclick={handleCopy}
        class="sr-spring flex cursor-pointer items-center gap-2.5 rounded-xl px-3.5 py-2.5 text-left text-xs font-semibold hover:bg-white/5"
        style="color: var(--sr-text)"
      >
        <Copy size={14} style="color: var(--sr-accent)" />
        <span>Copiar diagnóstico (texto)</span>
      </button>
      <button
        type="button"
        onclick={handleSaveZip}
        class="sr-spring flex cursor-pointer items-center gap-2.5 rounded-xl px-3.5 py-2.5 text-left text-xs font-semibold hover:bg-white/5"
        style="color: var(--sr-text)"
      >
        <Save size={14} style="color: var(--sr-success)" />
        <span>Salvar arquivo (.zip)…</span>
      </button>
    </div>
  {/if}
</div>
