<script lang="ts">
  import type { AppConfig } from '../../../lib/types';
  import ToggleSwitch from '../../common/ToggleSwitch.svelte';

  interface Props {
    draft: AppConfig;
  }

  let { draft = $bindable() }: Props = $props();
</script>

<div class="flex flex-col gap-3.5 rounded-2xl p-5" style="background: var(--sr-surface-low); border: 1px solid var(--sr-border)">
  <div>
    <span class="sr-font-display block text-xs font-semibold uppercase tracking-wider" style="color: var(--sr-text)">
      Aprovação manual por etapa (na Fila)
    </span>
    <span class="text-[11px]" style="color: var(--sr-text-muted)">
      Controle separadamente se quer confirmar na Fila antes de iniciar a edição e antes de enviar para o YouTube.
    </span>
  </div>

  <div class="grid gap-3 sm:grid-cols-2">
    <div class="flex flex-col gap-2.5 rounded-xl p-3.5" style="background: var(--sr-surface-high)">
      <label class="grid gap-1 text-xs" style="color: var(--sr-text-muted)">
        <span class="sr-font-display font-semibold" style="color: var(--sr-text)">1. Antes de editar (após gravar)</span>
        <select
          value={draft.rules.post_record_edit_mode ?? 'auto_delay'}
          onchange={(e) => {
            draft.rules.post_record_edit_mode = (e.currentTarget as HTMLSelectElement).value as 'auto_delay' | 'wait_confirmation';
          }}
          class="rounded-xl px-3 py-2 text-xs outline-none"
          style="background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text)"
        >
          <option value="auto_delay">Aguardar tempo e editar automaticamente</option>
          <option value="wait_confirmation">Aguardar meu clique na Fila para editar</option>
        </select>
      </label>

      {#if (draft.rules.post_record_edit_mode ?? 'auto_delay') === 'auto_delay'}
        <label class="grid gap-1 text-xs" style="color: var(--sr-text-muted)">
          <span class="sr-font-display font-semibold" style="color: var(--sr-text)">Atraso antes de editar (s)</span>
          <input
            type="number"
            min="10"
            max="3600"
            value={draft.rules.edit_start_delay_secs ?? 15}
            oninput={(e) => {
              draft.rules.edit_start_delay_secs = Math.max(0, Number((e.currentTarget as HTMLInputElement).value) || 0);
            }}
            class="sr-font-mono rounded-xl px-3 py-1.5 text-xs outline-none"
            style="background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text)"
          />
        </label>
      {:else}
        <span class="text-[11px] leading-snug" style="color: var(--sr-text-muted)">
          O vídeo fica parado na Fila após gravar para você ver o bruto e clicar em Iniciar edição.
        </span>
      {/if}
    </div>

    <div class="flex flex-col justify-between gap-2.5 rounded-xl p-3.5" style="background: var(--sr-surface-high)">
      <div class="flex items-start justify-between gap-3">
        <div>
          <span class="sr-font-display block text-xs font-semibold" style="color: var(--sr-text)">
            2. Antes de enviar para o YouTube
          </span>
          <span class="mt-1 block text-[11px] leading-snug" style="color: var(--sr-text-muted)">
            Pausa na Fila após a edição para você assistir ao vídeo, ajustar título/descrição e clicar manualmente para enviar ao YouTube.
          </span>
        </div>
        <ToggleSwitch
          checked={draft.rules.review_before_publish}
          label="Confirmar manualmente antes de enviar para o YouTube"
          onChange={(v) => (draft.rules.review_before_publish = v)}
        />
      </div>
    </div>
  </div>

  <div class="grid gap-2.5 sm:grid-cols-3">
    <div class="flex items-center justify-between gap-2 rounded-xl px-3.5 py-2.5" style="background: var(--sr-surface-high)">
      <span class="text-xs">Avisar ao entrar em edição</span>
      <ToggleSwitch
        checked={draft.rules.notify_on_edit_start ?? true}
        label="Notificar início da edição"
        onChange={(v) => (draft.rules.notify_on_edit_start = v)}
      />
    </div>
    <div class="flex items-center justify-between gap-2 rounded-xl px-3.5 py-2.5" style="background: var(--sr-surface-high)">
      <span class="text-xs">Abrir app ao terminar</span>
      <ToggleSwitch
        checked={draft.rules.focus_window_on_record_end ?? false}
        label="Abrir janela ao terminar gravação"
        onChange={(v) => (draft.rules.focus_window_on_record_end = v)}
      />
    </div>
    <div class="flex items-center justify-between gap-2 rounded-xl px-3.5 py-2.5" style="background: var(--sr-surface-high)">
      <span class="text-xs">Checar tela preta/mudo antes de subir</span>
      <ToggleSwitch
        checked={draft.rules.pre_upload_health_check ?? true}
        label="Checagem rápida pré-upload"
        onChange={(v) => (draft.rules.pre_upload_health_check = v)}
      />
    </div>
  </div>
</div>
