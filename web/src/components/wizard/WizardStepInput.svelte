<script lang="ts">
  import { FolderOpen, UploadCloud } from 'lucide-svelte';
  import { onMount } from 'svelte';
  import { api, ApiError } from '../../lib/api';
  import type { AppConfig, ObsConnectionInfo } from '../../lib/types';

  interface Props {
    draft: AppConfig;
    obsPassword: string;
    secretsConfigured?: string[];
  }

  let { draft = $bindable(), obsPassword = $bindable(), secretsConfigured = [] }: Props = $props();

  let testing = $state(false);
  let obsResult = $state<ObsConnectionInfo | null>(null);
  let obsError = $state<string | null>(null);
  let obsAction = $state<string | null>(null);
  let obsOfflineHint = $state(false);

  const showObs = $derived(draft.mode === 'obs' || draft.mode === 'both');
  const showCreator = $derived(draft.mode === 'creator' || draft.mode === 'both');
  const hasSavedObsPwd = $derived(secretsConfigured.includes('obs_password'));

  onMount(() => {
    if (showObs && hasSavedObsPwd) {
      void testObs(true);
    }
  });

  async function testObs(silent = false) {
    testing = true;
    obsResult = null;
    obsOfflineHint = false;
    if (!silent) {
      obsError = null;
      obsAction = null;
    }
    try {
      obsResult = await api.testObs(
        draft.obs.host,
        Number(draft.obs.port),
        obsPassword || undefined,
        silent
      );
    } catch (e) {
      if (silent) {
        obsOfflineHint = true;
      } else if (e instanceof ApiError && e.payload) {
        obsError = e.payload.root_cause;
        obsAction = e.payload.suggested_action;
      } else {
        obsError = 'Não foi possível conectar ao OBS.';
      }
    } finally {
      testing = false;
    }
  }

  async function pickInbox() {
    const dir = await api.pickDirectory();
    if (dir) draft.rules.inbox_dir = dir;
  }
</script>

<div class="flex flex-col gap-5">
  <div>
    <h2 class="sr-font-display text-xl font-bold">
      {showObs && showCreator ? 'Entrada: OBS e Vídeos Prontos' : showObs ? 'Conectar ao OBS Studio' : 'Como enviar seus vídeos'}
    </h2>
    <p class="mt-1 text-xs" style="color: var(--sr-text-muted)">
      {showObs
        ? 'Não existe login de conta aqui: o SeshReel conversa diretamente com o OBS aberto no seu computador.'
        : 'Você não precisa de OBS. Basta arrastar vídeos na tela inicial ou definir uma pasta automática abaixo.'}
    </p>
  </div>

  {#if showObs}
    <div class="rounded-2xl p-4 text-xs leading-relaxed" style="background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text-muted)">
      <strong style="color: var(--sr-text)">Passo a passo no OBS Studio:</strong>
      <ol class="mt-1.5 pl-4 list-decimal space-y-1">
        <li>Abra o <strong>OBS Studio</strong> (versão 30.2 ou mais nova recomendada).</li>
        <li>No menu superior, clique em <strong>Ferramentas → Configurações do Servidor WebSocket</strong>.</li>
        <li>Marque <strong>Habilitar servidor WebSocket</strong>.</li>
        <li>Clique em <strong>Mostrar informações de conexão</strong>, copie a <strong>Senha</strong> e cole abaixo.</li>
      </ol>
    </div>

    <div class="grid gap-3 sm:grid-cols-3">
      <label class="grid gap-1.5 text-xs sm:col-span-2" style="color: var(--sr-text-muted)">
        <span class="sr-font-display font-semibold">Host</span>
        <input
          bind:value={draft.obs.host}
          class="sr-font-mono rounded-xl px-3.5 py-2.5 text-sm outline-none"
          style="background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text)"
        />
      </label>
      <label class="grid gap-1.5 text-xs" style="color: var(--sr-text-muted)">
        <span class="sr-font-display font-semibold">Porta</span>
        <input
          type="number"
          bind:value={draft.obs.port}
          class="sr-font-mono rounded-xl px-3.5 py-2.5 text-sm outline-none"
          style="background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text)"
        />
      </label>
    </div>

    <label class="grid gap-1.5 text-xs" style="color: var(--sr-text-muted)">
      <div class="flex items-center justify-between">
        <span class="sr-font-display font-semibold">Senha do WebSocket do OBS</span>
        {#if hasSavedObsPwd}
          <span class="text-[11px] font-semibold" style="color: var(--sr-success)">Salva no cofre</span>
        {/if}
      </div>
      <input
        type="password"
        bind:value={obsPassword}
        placeholder={hasSavedObsPwd ? '•••••••• (já salva — deixe vazio para manter)' : 'Cole a senha gerada no OBS'}
        class="sr-font-mono rounded-xl px-3.5 py-2.5 text-sm outline-none"
        style="background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text)"
      />
    </label>

    <div class="flex flex-wrap items-center gap-3">
      <button
        type="button"
        onclick={() => void testObs(false)}
        disabled={testing}
        class="sr-spring sr-font-display cursor-pointer rounded-full px-5 py-2 text-xs font-semibold"
        style="background: var(--sr-surface-high); color: var(--sr-text)"
      >
        {testing ? 'Testando…' : 'Testar conexão OBS'}
      </button>
      {#if obsResult}
        <span class="text-xs font-semibold" style="color: var(--sr-success)">
          OBS {obsResult.obs_version} conectado!
        </span>
      {/if}
    </div>

    {#if obsOfflineHint}
      <p class="text-xs" style="color: var(--sr-text-muted)">
        OBS está fechado no momento (normal — o SeshReel abre o OBS automaticamente ao iniciar um jogo). Abra o OBS se quiser testar agora.
      </p>
    {/if}

    {#if obsError}
      <div class="rounded-2xl p-3.5 text-xs" style="background: var(--sr-error-soft); color: var(--sr-error)">
        <p class="font-semibold">{obsError}</p>
        {#if obsAction}<p class="mt-1 opacity-90">{obsAction}</p>{/if}
      </div>
    {/if}
  {/if}

  {#if showCreator}
    <div class="flex flex-col gap-3 rounded-2xl p-4" style="background: var(--sr-surface-low); border: 1px solid var(--sr-border)">
      <div class="flex items-center gap-2.5">
        <UploadCloud size={18} style="color: var(--sr-accent)" />
        <span class="sr-font-display text-sm font-semibold">Pasta vigiada automática (opcional)</span>
      </div>
      <p class="text-xs leading-relaxed" style="color: var(--sr-text-muted)">
        Além de arrastar vídeos direto na tela <strong>Fila</strong>, você pode escolher uma pasta no PC. Tudo que for salvo nela entra automaticamente na fila de edição e upload.
      </p>
      <div class="flex gap-2">
        <input
          bind:value={draft.rules.inbox_dir}
          placeholder="Opcional — ex.: ~/Videos/ParaPublicar"
          class="sr-font-mono min-w-0 flex-1 rounded-xl px-3.5 py-2 text-xs outline-none"
          style="background: var(--sr-surface-high); border: 1px solid var(--sr-border); color: var(--sr-text)"
        />
        <button
          type="button"
          onclick={pickInbox}
          class="sr-spring flex shrink-0 cursor-pointer items-center gap-1.5 rounded-xl px-3.5 py-2 text-xs font-semibold"
          style="background: var(--sr-surface-high); color: var(--sr-text)"
        >
          <FolderOpen size={13} /> Escolher
        </button>
      </div>
    </div>
  {/if}
</div>
