<script lang="ts">
  import { AlertTriangle, Copy, Terminal } from 'lucide-svelte';
  import type { AppKind } from '../../lib/types';

  interface Props {
    name: string;
    appKind?: AppKind;
    autoExitEnabled?: boolean;
  }

  let { name, appKind = 'game', autoExitEnabled = false }: Props = $props();

  let variant = $state<'standard' | 'gamemode'>('standard');
  let copiedPrimary = $state(false);
  let copiedCapture = $state(false);

  const gameLabel = $derived(name.trim() || 'Nome do Jogo');
  const standardCmd = $derived(`seshreel run --game "${gameLabel}" -- %command%`);
  const gamemodeCmd = $derived(`seshreel run --game "${gameLabel}" -- gamemoderun %command%`);
  const appCmd = $derived(`seshreel run --game "${gameLabel}" -- <comando-do-app>`);
  const activeCmd = $derived(
    appKind === 'app' ? appCmd : variant === 'gamemode' ? gamemodeCmd : standardCmd
  );
  const captureCmd = 'obs-gamecapture %command%';

  async function copyText(text: string, which: 'capture' | 'primary') {
    await navigator.clipboard?.writeText(text);
    if (which === 'capture') {
      copiedCapture = true;
      setTimeout(() => (copiedCapture = false), 1500);
    } else {
      copiedPrimary = true;
      setTimeout(() => (copiedPrimary = false), 1500);
    }
  }
</script>

<div
  class="flex flex-col gap-2.5 rounded-2xl p-3.5 text-xs"
  style="background: var(--sr-warning-soft); border: 1px solid rgba(245, 158, 11, 0.35); color: var(--sr-text)"
>
  <div class="flex items-start gap-2">
    {#if appKind === 'app'}
      <Terminal size={15} class="mt-0.5 shrink-0" style="color: var(--sr-warning)" />
      <p class="leading-relaxed">
        <strong>Abrir sob demanda (aplicativo)?</strong> Execute o app com o wrapper abaixo (atalho ou terminal) para iniciar o SeshReel automaticamente{#if autoExitEnabled} e fechá-lo sozinho ao terminar{/if}:
      </p>
    {:else}
      <AlertTriangle size={15} class="mt-0.5 shrink-0" style="color: var(--sr-warning)" />
      <p class="leading-relaxed">
        <strong>Jogo da Steam no Linux (Wayland)?</strong> Cole o comando em
        <strong>Propriedades → Opções de inicialização</strong> na Steam. O <code>seshreel run</code>
        abre o SeshReel se estiver fechado e envolve <code>obs-gamecapture</code> automaticamente (sem tela preta){#if autoExitEnabled}. Com <strong>fechar após o jogo</strong> ativo, o app encerra sozinho depois da edição/envio{/if}.
      </p>
    {/if}
  </div>

  {#if appKind === 'game'}
    <div class="flex flex-wrap gap-1.5">
      <button
        type="button"
        onclick={() => (variant = 'standard')}
        class="sr-spring sr-font-display cursor-pointer rounded-full px-3 py-1 text-[11px] font-semibold"
        style={variant === 'standard'
          ? 'background: var(--sr-accent); color: #fff;'
          : 'background: var(--sr-surface-low); color: var(--sr-text-muted); border: 1px solid var(--sr-border);'}
      >
        Padrão
      </button>
      <button
        type="button"
        onclick={() => (variant = 'gamemode')}
        class="sr-spring sr-font-display cursor-pointer rounded-full px-3 py-1 text-[11px] font-semibold"
        style={variant === 'gamemode'
          ? 'background: var(--sr-accent); color: #fff;'
          : 'background: var(--sr-surface-low); color: var(--sr-text-muted); border: 1px solid var(--sr-border);'}
      >
        Com gamemoderun
      </button>
    </div>
  {/if}

  <div
    class="flex items-center justify-between gap-2 rounded-xl px-3 py-2"
    style="background: var(--sr-surface-low); border: 1px solid var(--sr-border)"
  >
    <div class="min-w-0">
      <span class="sr-font-display block text-[10px] font-semibold uppercase tracking-wider" style="color: var(--sr-text-muted)">
        {appKind === 'app'
          ? 'Comando sob demanda'
          : variant === 'gamemode'
            ? 'Para quem já usa GameMode'
            : 'Recomendado (inicia o SeshReel + captura)'}
      </span>
      <code class="sr-font-mono block truncate text-[11px]" style="color: var(--sr-text)">
        {activeCmd}
      </code>
      {#if appKind === 'game'}
        <span class="mt-0.5 block text-[10px]" style="color: var(--sr-text-muted)">
          {variant === 'gamemode'
            ? 'Use esta opção somente se você já utiliza gamemoderun.'
            : 'Não precisa de gamemoderun se você não usa GameMode.'}
        </span>
      {/if}
    </div>
    <button
      type="button"
      onclick={() => void copyText(activeCmd, 'primary')}
      class="sr-spring sr-font-display flex shrink-0 cursor-pointer items-center gap-1 rounded-full px-3 py-1 text-[11px] font-semibold"
      style="background: var(--sr-surface-high); color: var(--sr-text)"
    >
      <Copy size={11} />
      {copiedPrimary ? 'Copiado' : 'Copiar'}
    </button>
  </div>

  {#if appKind === 'game'}
    <div
      class="flex items-center justify-between gap-2 rounded-xl px-3 py-1.5"
      style="background: var(--sr-surface-low); border: 1px solid var(--sr-border)"
    >
      <div class="min-w-0">
        <span class="sr-font-display block text-[10px] font-semibold uppercase tracking-wider" style="color: var(--sr-text-muted)">
          Alternativa (apenas se o SeshReel ficar sempre aberto na bandeja)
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
  {/if}
</div>
