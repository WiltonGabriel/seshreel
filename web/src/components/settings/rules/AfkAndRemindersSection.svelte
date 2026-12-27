<script lang="ts">
  import type { AfkRecordingAction, AppConfig } from '../../../lib/types';
  import ToggleSwitch from '../../common/ToggleSwitch.svelte';
  import SettingsCard from '../SettingsCard.svelte';

  interface Props {
    draft: AppConfig;
  }

  let { draft = $bindable() }: Props = $props();
</script>

<SettingsCard
  id="sec-afk-reminders"
  title="Proteção contra esquecer gravando (AFK e lembretes)"
  description="Avise ou encerre a gravação quando ficar muito tempo sem atividade e receba um lembrete suave em sessões longas."
  badge="Recomendado"
>
  <div class="grid gap-3 md:grid-cols-2">
    <!-- Live AFK guard -->
    <div class="flex flex-col gap-3 rounded-xl p-4" style="background: var(--sr-surface-high)">
      <div class="flex items-start justify-between gap-3">
        <div>
          <span class="sr-font-display block text-xs font-semibold" style="color: var(--sr-text)">
            Proteção contra inatividade (AFK ao vivo)
          </span>
          <span class="mt-0.5 block text-[11px]" style="color: var(--sr-text-muted)">
            Monitora ausência de teclado/mouse durante a gravação.
          </span>
        </div>
        <ToggleSwitch
          checked={draft.rules.afk_guard_enabled ?? true}
          label="Proteção contra inatividade ao vivo"
          onChange={(v) => (draft.rules.afk_guard_enabled = v)}
        />
      </div>

      {#if draft.rules.afk_guard_enabled ?? true}
        <div class="grid gap-2.5">
          <div class="flex flex-wrap items-center gap-2 text-xs" style="color: var(--sr-text-muted)">
            <span>Tempo parado (min):</span>
            <input
              type="number"
              min="1"
              max="240"
              value={draft.rules.afk_guard_mins ?? 15}
              oninput={(e) => {
                draft.rules.afk_guard_mins = Math.max(1, Number((e.currentTarget as HTMLInputElement).value) || 15);
              }}
              class="sr-font-mono w-20 rounded-xl px-2.5 py-1.5 text-xs outline-none"
              style="background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text)"
            />
            {#each [10, 15, 30] as preset}
              <button
                type="button"
                onclick={() => (draft.rules.afk_guard_mins = preset)}
                class="cursor-pointer rounded-full px-2.5 py-0.5 text-[10px] font-semibold"
                style={(draft.rules.afk_guard_mins ?? 15) === preset
                  ? 'background: var(--sr-accent); color: #fff;'
                  : 'background: var(--sr-surface-low); color: var(--sr-text-muted);'}
              >
                {preset}m
              </button>
            {/each}
          </div>

          <label class="grid gap-1 text-xs" style="color: var(--sr-text-muted)">
            <span class="sr-font-display font-semibold" style="color: var(--sr-text)">Ao detectar inatividade</span>
            <select
              value={draft.rules.afk_guard_action ?? 'notify'}
              onchange={(e) => {
                draft.rules.afk_guard_action = (e.currentTarget as HTMLSelectElement).value as AfkRecordingAction;
              }}
              class="rounded-xl px-3 py-2 text-xs outline-none"
              style="background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text)"
            >
              <option value="notify">Só avisar na área de trabalho</option>
              <option value="stop">Parar e salvar a gravação automaticamente</option>
            </select>
          </label>

          <span class="text-[10px] leading-snug" style="color: var(--sr-text-muted)">
            Dica: se você joga no controle sem mexer no mouse/teclado, prefira deixar em "Só avisar" ou desligar esta opção.
          </span>
        </div>
      {/if}
    </div>

    <!-- Long recording reminder -->
    <div class="flex flex-col gap-3 rounded-xl p-4" style="background: var(--sr-surface-high)">
      <div class="flex items-start justify-between gap-3">
        <div>
          <span class="sr-font-display block text-xs font-semibold" style="color: var(--sr-text)">
            Lembrete de gravação longa
          </span>
          <span class="mt-0.5 block text-[11px]" style="color: var(--sr-text-muted)">
            Envia uma notificação discreta cada vez que a sessão completa o intervalo abaixo.
          </span>
        </div>
        <ToggleSwitch
          checked={draft.rules.long_recording_reminder_enabled ?? true}
          label="Lembrete de gravação longa"
          onChange={(v) => (draft.rules.long_recording_reminder_enabled = v)}
        />
      </div>

      {#if draft.rules.long_recording_reminder_enabled ?? true}
        <div class="flex flex-wrap items-center gap-2 text-xs" style="color: var(--sr-text-muted)">
          <span>Avisar a cada (min):</span>
          <input
            type="number"
            min="15"
            max="600"
            value={draft.rules.long_recording_reminder_mins ?? 90}
            oninput={(e) => {
              draft.rules.long_recording_reminder_mins = Math.max(15, Number((e.currentTarget as HTMLInputElement).value) || 90);
            }}
            class="sr-font-mono w-20 rounded-xl px-2.5 py-1.5 text-xs outline-none"
            style="background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text)"
          />
          {#each [60, 90, 120] as preset}
            <button
              type="button"
              onclick={() => (draft.rules.long_recording_reminder_mins = preset)}
              class="cursor-pointer rounded-full px-2.5 py-0.5 text-[10px] font-semibold"
              style={(draft.rules.long_recording_reminder_mins ?? 90) === preset
                ? 'background: var(--sr-accent); color: #fff;'
                : 'background: var(--sr-surface-low); color: var(--sr-text-muted);'}
            >
              {preset}m
            </button>
          {/each}
        </div>
      {/if}
    </div>
  </div>
</SettingsCard>
