<script lang="ts">
  import { BookOpen, CheckCircle2, KeyRound, LogOut, UploadCloud } from 'lucide-svelte';
  import { onMount } from 'svelte';
  import { api, ApiError } from '../../lib/api';
  import type { AppConfig, YoutubeAuthStatus } from '../../lib/types';
  import ToggleSwitch from '../common/ToggleSwitch.svelte';
  import YoutubeTutorialModal from './YoutubeTutorialModal.svelte';

  interface Props {
    draft: AppConfig;
    compact?: boolean;
  }

  let { draft = $bindable(), compact = false }: Props = $props();

  let status = $state<YoutubeAuthStatus>({
    configured: false,
    connected: false,
    channel_title: null,
    account_email: null,
    redirect_uri: null
  });
  let clientJson = $state('');
  let clientId = $state('');
  let clientSecret = $state('');
  let savingCreds = $state(false);
  let connecting = $state(false);
  let tutorialOpen = $state(false);
  let notice = $state<string | null>(null);
  let error = $state<string | null>(null);

  async function refreshStatus() {
    try {
      status = await api.youtubeStatus();
    } catch {
      // ignore if backend unavailable
    }
  }

  onMount(() => {
    void refreshStatus();
  });

  async function handleSaveCreds() {
    savingCreds = true;
    error = null;
    notice = null;
    try {
      status = await api.saveYoutubeCredentials({
        clientJson: clientJson.trim() || undefined,
        clientId: clientId.trim() || undefined,
        clientSecret: clientSecret.trim() || undefined
      });
      clientJson = '';
      clientSecret = '';
      notice = 'Credenciais salvas no cofre seguro.';
    } catch (e) {
      error = e instanceof ApiError && e.payload ? e.payload.root_cause : 'Falha ao salvar credenciais.';
    } finally {
      savingCreds = false;
    }
  }

  async function handleConnect() {
    connecting = true;
    error = null;
    notice = null;
    try {
      status = await api.startYoutubeAuth();
      notice = status.channel_title
        ? `Conectado ao canal ${status.channel_title}!`
        : 'Conta Google conectada com sucesso!';
    } catch (e) {
      error = e instanceof ApiError && e.payload
        ? `${e.payload.root_cause} — ${e.payload.suggested_action}`
        : 'Não foi possível concluir o login Google.';
    } finally {
      connecting = false;
    }
  }

  async function handleDisconnect() {
    error = null;
    notice = null;
    await api.disconnectYoutube();
    await refreshStatus();
    notice = 'Conta Google desconectada.';
  }
</script>

<div class="flex flex-col gap-4">
  <!-- Connected status banner -->
  <div
    class="flex flex-wrap items-center justify-between gap-3 rounded-2xl p-4"
    style={status.connected
      ? 'background: var(--sr-success-soft); border: 1px solid var(--sr-success);'
      : 'background: var(--sr-surface-low); border: 1px solid var(--sr-border);'}
  >
    <div class="flex items-center gap-3">
      {#if status.connected}
        <CheckCircle2 size={20} style="color: var(--sr-success)" />
        <div>
          <span class="sr-font-display block text-sm font-semibold" style="color: var(--sr-success)">
            YouTube conectado{status.channel_title ? ` · ${status.channel_title}` : ''}
          </span>
          <span class="text-xs opacity-80">Upload automático ativo</span>
        </div>
      {:else}
        <UploadCloud size={20} style="color: var(--sr-text-muted)" />
        <div>
          <span class="sr-font-display block text-sm font-semibold">
            {status.configured ? 'Credenciais prontas — falta conectar sua conta' : 'YouTube ainda não conectado'}
          </span>
          <span class="text-xs" style="color: var(--sr-text-muted)">
            Seus tokens ficam salvos exclusivamente no cofre do sistema.
          </span>
        </div>
      {/if}
    </div>

    <div class="flex flex-wrap items-center gap-2">
      <button
        type="button"
        onclick={() => (tutorialOpen = true)}
        class="sr-spring sr-font-display flex cursor-pointer items-center gap-1.5 rounded-full px-4 py-2 text-xs font-semibold"
        style="background: var(--sr-surface-high); color: var(--sr-text)"
      >
        <BookOpen size={13} />
        Ver tutorial completo
      </button>

      {#if status.connected}
        <button
          type="button"
          onclick={handleDisconnect}
          class="sr-spring sr-font-display flex cursor-pointer items-center gap-1.5 rounded-full px-4 py-2 text-xs font-semibold"
          style="background: var(--sr-surface-high); color: var(--sr-text)"
        >
          <LogOut size={13} />
          Desconectar
        </button>
      {:else if status.configured}
        <button
          type="button"
          onclick={handleConnect}
          disabled={connecting}
          class="sr-spring sr-font-display cursor-pointer rounded-full px-5 py-2 text-xs font-semibold text-white"
          style="background: var(--sr-accent)"
        >
          {connecting ? 'Aguardando navegador…' : 'Conectar conta Google'}
        </button>
      {/if}
    </div>
  </div>

  <!-- Credentials input -->
  <div class="flex flex-col gap-3 rounded-2xl p-4" style="background: var(--sr-surface-low); border: 1px solid var(--sr-border)">
    <div class="flex items-center gap-2 text-xs font-semibold sr-font-display" style="color: var(--sr-text-muted)">
      <KeyRound size={14} />
      <span>Credenciais OAuth ({status.configured ? 'já salvas no cofre — cole apenas para substituir' : 'client_secret.json'})</span>
    </div>

    <textarea
      bind:value={clientJson}
      rows={compact ? 3 : 4}
      placeholder={'{"installed": {"client_id": "...", "client_secret": "..."}}'}
      class="sr-font-mono rounded-xl px-3.5 py-2.5 text-xs outline-none"
      style="background: var(--sr-surface-high); border: 1px solid var(--sr-border); color: var(--sr-text)"
    ></textarea>

    {#if !compact}
      <div class="grid gap-3 sm:grid-cols-2">
        <input
          bind:value={clientId}
          placeholder="Ou Client ID"
          class="sr-font-mono rounded-xl px-3.5 py-2 text-xs outline-none"
          style="background: var(--sr-surface-high); border: 1px solid var(--sr-border); color: var(--sr-text)"
        />
        <input
          type="password"
          bind:value={clientSecret}
          placeholder="Client Secret"
          class="sr-font-mono rounded-xl px-3.5 py-2 text-xs outline-none"
          style="background: var(--sr-surface-high); border: 1px solid var(--sr-border); color: var(--sr-text)"
        />
      </div>
    {/if}

    <div class="flex flex-wrap items-center gap-2.5">
      <button
        type="button"
        onclick={handleSaveCreds}
        disabled={savingCreds}
        class="sr-spring sr-font-display cursor-pointer rounded-full px-4 py-2 text-xs font-semibold text-white"
        style="background: var(--sr-accent)"
      >
        {savingCreds ? 'Salvando…' : 'Salvar credenciais'}
      </button>
    </div>
  </div>

  <!-- Privacy & Playlist defaults (no Public option for safety) -->
  <div class="grid gap-3 sm:grid-cols-3">
    <label class="grid gap-1.5 text-xs" style="color: var(--sr-text-muted)">
      <span class="sr-font-display font-semibold">Privacidade padrão</span>
      <select
        bind:value={draft.destination.youtube_privacy}
        class="rounded-xl px-3.5 py-2.5 text-sm outline-none"
        style="background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text)"
      >
        <option value="private">Privado (só você vê)</option>
        <option value="unlisted">Não listado (por link)</option>
      </select>
    </label>

    <label class="grid gap-1.5 text-xs" style="color: var(--sr-text-muted)">
      <span class="sr-font-display font-semibold">Limite de cota (unidades/dia)</span>
      <input
        type="number"
        min="1600"
        bind:value={draft.destination.youtube_daily_quota_limit}
        class="sr-font-mono rounded-xl px-3.5 py-2.5 text-sm outline-none"
        style="background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text)"
      />
      <span class="text-[10px]">Padrão Google: 10.000. Recomendado: 8.400 (folga de 1 upload).</span>
    </label>

    <div class="flex items-center justify-between rounded-2xl p-4" style="background: var(--sr-surface-low); border: 1px solid var(--sr-border)">
      <div>
        <span class="text-xs font-semibold block">Playlist automática</span>
        <span class="text-[10px]" style="color: var(--sr-text-muted)">1 playlist por projeto</span>
      </div>
      <ToggleSwitch
        checked={draft.destination.youtube_auto_playlist}
        label="Playlist automática"
        onChange={(v) => (draft.destination.youtube_auto_playlist = v)}
      />
    </div>
  </div>

  {#if notice}
    <p class="rounded-xl px-3.5 py-2 text-xs font-medium" style="background: var(--sr-success-soft); color: var(--sr-success)">
      {notice}
    </p>
  {/if}
  {#if error}
    <p class="rounded-xl px-3.5 py-2 text-xs" style="background: var(--sr-error-soft); color: var(--sr-error)">
      {error}
    </p>
  {/if}
</div>

<YoutubeTutorialModal open={tutorialOpen} onClose={() => (tutorialOpen = false)} />
