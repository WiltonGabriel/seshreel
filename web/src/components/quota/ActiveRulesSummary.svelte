<script lang="ts">
  import { Layers, Scissors, ShieldCheck, Smartphone, Sparkles, Trash2 } from 'lucide-svelte';
  import type { AppConfig } from '../../lib/types';

  interface Props {
    config: AppConfig;
  }

  let { config }: Props = $props();
</script>

<div class="flex flex-col gap-3">
  <h2 class="sr-font-display px-1 text-sm font-semibold uppercase tracking-wider" style="color: var(--sr-text-muted)">
    Regras ativas
  </h2>

  <div class="grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
    <div class="sr-card flex items-start gap-3.5 rounded-2xl p-5">
      <div class="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl" style="background: var(--sr-accent-soft); color: var(--sr-accent)">
        <Scissors size={18} />
      </div>
      <div>
        <span class="block text-xs font-semibold" style="color: var(--sr-text)">Corte automático</span>
        <span class="sr-font-mono text-lg font-semibold">
          {config.rules.split_interval_mins > 0 ? `${config.rules.split_interval_mins} min` : 'Desativado'}
        </span>
        <span class="mt-0.5 block text-[11px]" style="color: var(--sr-text-muted)">
          Divide gravações longas em episódios separados.
        </span>
      </div>
    </div>

    <div class="sr-card flex items-start gap-3.5 rounded-2xl p-5">
      <div class="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl" style="background: var(--sr-info-soft); color: var(--sr-info)">
        <Layers size={18} />
      </div>
      <div>
        <span class="block text-xs font-semibold" style="color: var(--sr-text)">Junção de final curto</span>
        <span class="sr-font-mono text-lg font-semibold">&lt; {config.rules.short_tail_merge_mins} min</span>
        <span class="mt-0.5 block text-[11px]" style="color: var(--sr-text-muted)">
          Une sobras curtas ao episódio anterior sem re-encodar.
        </span>
      </div>
    </div>

    <div class="sr-card flex items-start gap-3.5 rounded-2xl p-5">
      <div class="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl" style="background: var(--sr-warning-soft); color: var(--sr-warning)">
        <Trash2 size={18} />
      </div>
      <div>
        <span class="block text-xs font-semibold" style="color: var(--sr-text)">Descarte mínimo</span>
        <span class="sr-font-mono text-lg font-semibold">&lt; {config.rules.min_session_discard_secs} s</span>
        <span class="mt-0.5 block text-[11px]" style="color: var(--sr-text-muted)">
          Gravações mais curtas que isso são apagadas sem salvar.
        </span>
      </div>
    </div>

    <div class="sr-card flex items-start gap-3.5 rounded-2xl p-5">
      <div class="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl" style="background: var(--sr-accent-soft); color: var(--sr-accent)">
        <Smartphone size={18} />
      </div>
      <div>
        <span class="block text-xs font-semibold" style="color: var(--sr-text)">Curto (Shorts / TikTok)</span>
        <span class="sr-font-mono text-lg font-semibold">≤ {config.editing?.short_max_duration_secs ?? 180} s</span>
        <span class="mt-0.5 block text-[11px]" style="color: var(--sr-text-muted)">
          Vídeos até esse tempo recebem preset e tag #Shorts.
        </span>
      </div>
    </div>

    <div class="sr-card flex items-start gap-3.5 rounded-2xl p-5">
      <div class="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl" style="background: var(--sr-info-soft); color: var(--sr-info)">
        <Sparkles size={18} />
      </div>
      <div>
        <span class="block text-xs font-semibold" style="color: var(--sr-text)">Frames / Áudio IA</span>
        <span class="sr-font-mono text-lg font-semibold">
          {config.ai.frame_count}{config.ai.analyze_audio ? ' + áudio' : ''}
        </span>
        <span class="mt-0.5 block text-[11px]" style="color: var(--sr-text-muted)">
          Imagens enviadas à IA para gerar título e capa.
        </span>
      </div>
    </div>

    <div class="sr-card flex items-start gap-3.5 rounded-2xl p-5">
      <div class="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl" style="background: var(--sr-success-soft); color: var(--sr-success)">
        <ShieldCheck size={18} />
      </div>
      <div>
        <span class="block text-xs font-semibold" style="color: var(--sr-text)">Limpeza pós-upload</span>
        <span class="sr-font-display text-lg font-semibold">
          {config.rules.delete_local_after_upload
            ? 'Imediata'
            : config.rules.retention_days_after_upload > 0
              ? `${config.rules.retention_days_after_upload} dias`
              : 'Manual'}
        </span>
        <span class="mt-0.5 block text-[11px]" style="color: var(--sr-text-muted)">
          Controla quando o .mp4 local é removido após YouTube.
        </span>
      </div>
    </div>
  </div>
</div>
