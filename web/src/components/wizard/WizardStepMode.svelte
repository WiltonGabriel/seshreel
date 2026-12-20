<script lang="ts">
  import { Clapperboard, Layers, MonitorPlay } from 'lucide-svelte';
  import type { AppMode } from '../../lib/types';

  interface Props {
    mode: AppMode;
    onSelect: (mode: AppMode) => void;
  }

  let { mode, onSelect }: Props = $props();

  const options: { id: AppMode; title: string; subtitle: string; icon: typeof MonitorPlay; note: string }[] = [
    {
      id: 'obs',
      title: 'Gravar Apps (OBS)',
      subtitle: 'Detecta jogos ou programas abertos, grava via OBS Studio e organiza tudo automaticamente.',
      icon: MonitorPlay,
      note: 'Usa OBS WebSocket'
    },
    {
      id: 'creator',
      title: 'Publicar Vídeos (Criador)',
      subtitle: 'Você envia vídeos prontos (curtos ou longos) direto no app. Ele edita, cria capa e posta no YouTube.',
      icon: Clapperboard,
      note: 'Não precisa de OBS'
    },
    {
      id: 'both',
      title: 'Ambos (Completo)',
      subtitle: 'Grava automaticamente com OBS e também permite arrastar vídeos prontos na fila.',
      icon: Layers,
      note: 'OBS + Upload direto'
    }
  ];
</script>

<div class="flex flex-col gap-5">
  <div>
    <h2 class="sr-font-display text-2xl font-bold tracking-tight">Como você vai usar o SeshReel?</h2>
    <p class="mt-1 text-sm" style="color: var(--sr-text-muted)">
      Escolha um modo inicial para ajustarmos o tutorial, a interface e os padrões. Você pode mudar depois em Ajustes.
    </p>
  </div>

  <div class="grid gap-3 md:grid-cols-3">
    {#each options as opt}
      <button
        type="button"
        onclick={() => onSelect(opt.id)}
        class="sr-spring sr-card flex cursor-pointer flex-col items-start gap-3 rounded-2xl p-5 text-left"
        style={mode === opt.id
          ? 'border-color: var(--sr-accent); background: var(--sr-accent-soft);'
          : ''}
      >
        <div
          class="flex h-11 w-11 items-center justify-center rounded-xl"
          style={mode === opt.id
            ? 'background: var(--sr-accent); color: #fff;'
            : 'background: var(--sr-surface-high); color: var(--sr-text-muted);'}
        >
          <opt.icon size={20} />
        </div>
        <div>
          <span class="sr-font-display block text-base font-bold">{opt.title}</span>
          <p class="mt-1 text-xs leading-relaxed" style="color: var(--sr-text-muted)">{opt.subtitle}</p>
        </div>
        <span
          class="sr-font-display mt-auto rounded-full px-2.5 py-0.5 text-[10px] font-semibold"
          style="background: var(--sr-surface-high); color: var(--sr-text-muted)"
        >
          {opt.note}
        </span>
      </button>
    {/each}
  </div>

  <p class="rounded-2xl px-4 py-3 text-xs leading-relaxed" style="background: var(--sr-success-soft); color: var(--sr-success)">
    Suas conexões salvas (OBS, YouTube e chaves de IA) ficam guardadas no cofre do sistema e <strong>não são perdidas</strong> ao trocar de modo, refazer o setup ou atualizar o aplicativo.
  </p>
</div>
