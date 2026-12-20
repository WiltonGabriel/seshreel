<script lang="ts">
  import { AlertTriangle, Copy } from 'lucide-svelte';

  interface Props {
    name: string;
  }

  let { name }: Props = $props();

  let copiedWrapper = $state(false);
  let copiedCapture = $state(false);

  const gameLabel = $derived(name.trim() || 'Nome do Jogo');
  const wrapperCmd = $derived(`seshreel run --game "${gameLabel}" -- %command%`);
  const gamemodeCmd = $derived(`seshreel run --game "${gameLabel}" -- gamemoderun %command%`);
  const captureCmd = 'obs-gamecapture %command%';

  async function copyText(text: string, which: 'capture' | 'wrapper') {
    await navigator.clipboard?.writeText(text);
    if (which === 'capture') {
      copiedCapture = true;
      setTimeout(() => (copiedCapture = false), 1500);
    } else {
      copiedWrapper = true;
      setTimeout(() => (copiedWrapper = false), 1500);
    }
  }
</script>

<div
  class="flex flex-col gap-2.5 rounded-2xl p-3.5 text-xs"
  style="background: var(--sr-warning-soft); border: 1px solid rgba(245, 158, 11, 0.35); color: var(--sr-text)"
>
  <div class="flex items-start gap-2">
    <AlertTriangle size={15} class="mt-0.5 shrink-0" style="color: var(--sr-warning)" />
    <p class="leading-relaxed">
      <strong>Jogo da Steam no Linux (Wayland)?</strong> Cole o comando recomendado em
      <strong>Propriedades → Opções de inicialização</strong> na Steam. Ele inicia o SeshReel na bandeja e aplica
      <code>obs-gamecapture</code> automaticamente (sem tela preta):
    </p>
  </div>

  <div
    class="flex items-center justify-between gap-2 rounded-xl px-3 py-2"
    style="background: var(--sr-surface-low); border: 1px solid var(--sr-border)"
  >
    <div class="min-w-0">
      <span class="sr-font-display block text-[10px] font-semibold uppercase tracking-wider" style="color: var(--sr-text-muted)">
        Recomendado (inicia o SeshReel + captura sem tela preta)
      </span>
      <code class="sr-font-mono block truncate text-[11px]" style="color: var(--sr-text)">
        {wrapperCmd}
      </code>
      <span class="mt-0.5 block text-[10px]" style="color: var(--sr-text-muted)">
        Já usa <code>gamemoderun</code>? Use: <code class="sr-font-mono">{gamemodeCmd}</code>
      </span>
    </div>
    <button
      type="button"
      onclick={() => void copyText(wrapperCmd, 'wrapper')}
      class="sr-spring sr-font-display flex shrink-0 cursor-pointer items-center gap-1 rounded-full px-3 py-1 text-[11px] font-semibold"
      style="background: var(--sr-surface-high); color: var(--sr-text)"
    >
      <Copy size={11} />
      {copiedWrapper ? 'Copiado' : 'Copiar'}
    </button>
  </div>

  <div
    class="flex items-center justify-between gap-2 rounded-xl px-3 py-2"
    style="background: var(--sr-surface-low); border: 1px solid var(--sr-border)"
  >
    <div class="min-w-0">
      <span class="sr-font-display block text-[10px] font-semibold uppercase tracking-wider" style="color: var(--sr-text-muted)">
        Alternativa (se o SeshReel já estiver aberto na bandeja)
      </span>
      <code class="sr-font-mono block truncate text-[11px]" style="color: var(--sr-text)">
        {captureCmd}
      </code>
    </div>
    <button
      type="button"
      onclick={() => void copyText(captureCmd, 'capture')}
      class="sr-spring sr-font-display flex shrink-0 cursor-pointer items-center gap-1 rounded-full px-3 py-1 text-[11px] font-semibold"
      style="background: var(--sr-surface-high); color: var(--sr-text)"
    >
      <Copy size={11} />
      {copiedCapture ? 'Copiado' : 'Copiar'}
    </button>
  </div>
</div>
