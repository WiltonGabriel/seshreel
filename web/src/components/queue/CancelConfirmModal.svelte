<script lang="ts">
  import { AlertTriangle, Trash2, X } from 'lucide-svelte';
  import type { TranslationDict } from '../../lib/i18n';

  interface Props {
    open: boolean;
    itemTitle: string;
    stageLabel: string;
    canDeleteFile: boolean;
    busy?: boolean;
    t: TranslationDict;
    onClose: () => void;
    onConfirm: (deleteFile: boolean) => void | Promise<void>;
  }

  let {
    open,
    itemTitle,
    stageLabel,
    canDeleteFile,
    busy = false,
    t,
    onClose,
    onConfirm
  }: Props = $props();

  let dialogEl = $state<HTMLDialogElement | null>(null);
  let deleteFile = $state(false);

  $effect(() => {
    if (!dialogEl) return;
    if (open && !dialogEl.open) {
      deleteFile = false;
      dialogEl.showModal();
    } else if (!open && dialogEl.open) {
      dialogEl.close();
    }
  });
</script>

<dialog
  bind:this={dialogEl}
  class="sr-dialog m-auto w-full max-w-md"
  onclose={onClose}
  onclick={(e) => {
    if (e.target === dialogEl && !busy) onClose();
  }}
>
  <div class="flex flex-col gap-5 p-6">
    <div class="flex items-start justify-between gap-3">
      <div class="flex items-start gap-3">
        <div
          class="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl"
          style="background: var(--sr-error-soft); color: var(--sr-error)"
        >
          <AlertTriangle size={19} />
        </div>
        <div class="flex flex-col gap-1">
          <h2 class="sr-font-display text-base font-bold leading-snug" style="color: var(--sr-text)">
            {t.queue.cancelTitle}
          </h2>
          <div class="flex flex-wrap items-center gap-2 text-xs" style="color: var(--sr-text-muted)">
            <span class="font-medium" style="color: var(--sr-text)">{itemTitle}</span>
            <span
              class="sr-font-display rounded-full px-2 py-0.5 text-[10px] font-semibold"
              style="background: var(--sr-surface-high); color: var(--sr-text-muted)"
            >
              {stageLabel}
            </span>
          </div>
        </div>
      </div>

      <button
        type="button"
        disabled={busy}
        onclick={onClose}
        aria-label={t.common.close}
        class="sr-spring flex h-8 w-8 shrink-0 cursor-pointer items-center justify-center rounded-full"
        style="background: var(--sr-surface-high); color: var(--sr-text-muted)"
      >
        <X size={15} />
      </button>
    </div>

    {#if canDeleteFile}
      <label
        class="flex cursor-pointer items-start gap-3 rounded-2xl p-3.5 text-xs transition-colors"
        style={deleteFile
          ? 'background: var(--sr-error-soft); border: 1px solid rgba(239, 68, 68, 0.45); color: var(--sr-text);'
          : 'background: var(--sr-surface-low); border: 1px solid var(--sr-border); color: var(--sr-text);'}
      >
        <input
          type="checkbox"
          bind:checked={deleteFile}
          disabled={busy}
          class="mt-0.5 h-4 w-4 shrink-0 cursor-pointer accent-red-500"
        />
        <span class="flex flex-col gap-0.5">
          <span class="sr-font-display text-xs font-semibold">
            {t.queue.cancelDeleteCheckbox}
          </span>
          <span class="text-[11px] leading-relaxed" style="color: var(--sr-text-muted)">
            {deleteFile ? t.queue.cancelDeleteHint : t.queue.cancelKeepFileHint}
          </span>
        </span>
      </label>
      <p class="text-[11px] leading-snug" style="color: var(--sr-text-muted)">
        {t.queue.cancelOrPauseHint}
      </p>
    {:else}
      <p class="text-xs leading-relaxed" style="color: var(--sr-text-muted)">
        {t.queue.cancelKeepFileHint}
      </p>
    {/if}

    <div class="flex flex-wrap items-center justify-end gap-2">
      <button
        type="button"
        disabled={busy}
        onclick={onClose}
        class="sr-spring sr-font-display cursor-pointer rounded-full px-4 py-2 text-xs font-semibold"
        style="background: var(--sr-surface-high); color: var(--sr-text)"
      >
        {t.queue.cancelBack}
      </button>
      <button
        type="button"
        disabled={busy}
        onclick={() => void onConfirm(canDeleteFile && deleteFile)}
        class="sr-spring sr-font-display flex cursor-pointer items-center gap-1.5 rounded-full px-4 py-2 text-xs font-semibold text-white disabled:opacity-60"
        style={canDeleteFile && deleteFile
          ? 'background: var(--sr-error);'
          : 'background: var(--sr-coral);'}
      >
        {#if canDeleteFile && deleteFile}
          <Trash2 size={13} />
          <span>{t.queue.cancelConfirmDelete}</span>
        {:else}
          <span>{t.queue.cancelConfirmOnly}</span>
        {/if}
      </button>
    </div>
  </div>
</dialog>
