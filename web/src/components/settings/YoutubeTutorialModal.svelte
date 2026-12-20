<script lang="ts">
  import { BookOpen, ExternalLink, X } from 'lucide-svelte';

  interface Props {
    open: boolean;
    onClose: () => void;
  }

  let { open, onClose }: Props = $props();
  let dialogEl = $state<HTMLDialogElement | null>(null);

  $effect(() => {
    if (!dialogEl) return;
    if (open && !dialogEl.open) {
      dialogEl.showModal();
    } else if (!open && dialogEl.open) {
      dialogEl.close();
    }
  });
</script>

<dialog
  bind:this={dialogEl}
  class="sr-dialog m-auto max-w-2xl"
  onclose={onClose}
  onclick={(e) => {
    if (e.target === dialogEl) onClose();
  }}
>
  <div class="flex max-h-[82vh] flex-col gap-5 overflow-y-auto p-6 sm:p-7 sr-scroll">
    <div class="flex items-start justify-between gap-4">
      <div class="flex items-center gap-3">
        <div
          class="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl"
          style="background: var(--sr-accent-soft); color: var(--sr-accent)"
        >
          <BookOpen size={19} />
        </div>
        <div>
          <h2 class="sr-font-display text-lg font-bold">Tutorial completo — YouTube OAuth</h2>
          <p class="text-xs" style="color: var(--sr-text-muted)">
            Passo a passo no Google Cloud Console (Google Auth Platform). Você faz isso apenas 1 vez.
          </p>
        </div>
      </div>
      <button
        type="button"
        onclick={onClose}
        aria-label="Fechar tutorial"
        class="sr-spring flex h-8 w-8 shrink-0 cursor-pointer items-center justify-center rounded-full"
        style="background: var(--sr-surface); color: var(--sr-text-muted)"
      >
        <X size={16} />
      </button>
    </div>

    <div class="flex flex-col gap-4 text-xs leading-relaxed" style="color: var(--sr-text-muted)">
      <section class="rounded-2xl p-4" style="background: var(--sr-surface-low); border: 1px solid var(--sr-border)">
        <h3 class="sr-font-display text-sm font-bold" style="color: var(--sr-text)">1. Criar o projeto</h3>
        <ol class="mt-2 list-decimal space-y-1 pl-4">
          <li>
            Acesse <a href="https://console.cloud.google.com/" target="_blank" rel="noreferrer" class="underline inline-flex items-center gap-1" style="color: var(--sr-accent)">console.cloud.google.com <ExternalLink size={10} /></a> com sua conta Google.
          </li>
          <li>Clique no seletor de projetos no topo esquerdo → <strong>Novo projeto</strong> (<em>New Project</em>).</li>
          <li><strong>Nome do projeto:</strong> <code class="sr-font-mono">SeshReel</code> · <strong>Local:</strong> deixe <em>Sem organização</em>.</li>
          <li>Clique em <strong>Criar</strong> e depois em <strong>Selecionar projeto</strong>.</li>
        </ol>
      </section>

      <section class="rounded-2xl p-4" style="background: var(--sr-surface-low); border: 1px solid var(--sr-border)">
        <h3 class="sr-font-display text-sm font-bold" style="color: var(--sr-text)">2. Ativar a YouTube Data API v3</h3>
        <ol class="mt-2 list-decimal space-y-1 pl-4">
          <li>Abra o menu lateral (☰) → <strong>APIs e Serviços → Biblioteca</strong> (<em>APIs &amp; Services → Library</em>).</li>
          <li>Pesquise <code class="sr-font-mono">YouTube Data API v3</code>.</li>
          <li>Clique no resultado e aperte o botão azul <strong>Ativar</strong> (<em>Enable</em>).</li>
        </ol>
      </section>

      <section class="rounded-2xl p-4" style="background: var(--sr-surface-low); border: 1px solid var(--sr-border)">
        <h3 class="sr-font-display text-sm font-bold" style="color: var(--sr-text)">3. Configurar o Google Auth Platform</h3>
        <ol class="mt-2 list-decimal space-y-1 pl-4">
          <li>Pesquise <strong>Google Auth Platform</strong> na barra do topo e clique em <strong>Começar</strong> (<em>Get Started</em>).</li>
          <li><strong>Nome do app:</strong> <code class="sr-font-mono">SeshReel</code> · <strong>E-mail de suporte:</strong> <code class="sr-font-mono">seu-email@gmail.com</code>.</li>
          <li><strong>Público-alvo:</strong> escolha <strong>Externo</strong> (<em>External</em>).</li>
          <li><strong>Dados de contato:</strong> informe <code class="sr-font-mono">seu-email@gmail.com</code> → aceite os termos → <strong>Criar</strong>.</li>
        </ol>

        <div class="mt-3 grid gap-2.5 sm:grid-cols-2">
          <div class="rounded-xl p-3" style="background: var(--sr-surface-high)">
            <strong class="block text-[11px]" style="color: var(--sr-text)">Opção A — Modo Testando (rápido)</strong>
            <p class="mt-1 text-[11px]">
              Em <strong>Público-alvo → Usuários de teste → + Add users</strong>, adicione seu Gmail dono do canal. Não precisa de site, mas o login expira a cada <strong>7 dias</strong>.
            </p>
          </div>
          <div class="rounded-xl p-3" style="background: var(--sr-accent-soft); border: 1px solid rgba(109,93,252,0.3)">
            <strong class="block text-[11px]" style="color: var(--sr-text)">Opção B — Publicar app (não expira em 7 dias)</strong>
            <p class="mt-1 text-[11px]">
              Em <strong>Branding</strong>, preencha <strong>Página inicial</strong> e <strong>Política de Privacidade</strong> com seu site próprio ou um link público (ex.: <code class="sr-font-mono">https://github.com/SEU-USUARIO/seshreel</code> e <code class="sr-font-mono">PRIVACY.md</code>). Salve, volte em <strong>Público-alvo</strong> e clique em <strong>Publicar app</strong> (sem enviar para verificação).
            </p>
          </div>
        </div>
      </section>

      <section class="rounded-2xl p-4" style="background: var(--sr-surface-low); border: 1px solid var(--sr-border)">
        <h3 class="sr-font-display text-sm font-bold" style="color: var(--sr-text)">4. Baixar o client_secret.json e conectar</h3>
        <ol class="mt-2 list-decimal space-y-1 pl-4">
          <li>Em <strong>Google Auth Platform → Clientes → + Criar cliente</strong>.</li>
          <li><strong>Tipo de aplicativo:</strong> escolha <strong>App para computador</strong> (<em>Desktop app</em>).</li>
          <li><strong>Nome:</strong> <code class="sr-font-mono">SeshReel Desktop</code> → clique em <strong>Criar</strong>.</li>
          <li>Clique em <strong>Fazer download do JSON</strong>, abra o arquivo, copie todo o texto e cole no campo <strong>Credenciais OAuth</strong> no SeshReel.</li>
          <li>Clique em <strong>Salvar credenciais</strong> → <strong>Conectar conta Google</strong>.</li>
          <li>Se aparecer <em>"O Google não verificou este app"</em>, clique em <strong>Avançado → Acessar SeshReel (não seguro)</strong> → <strong>Permitir</strong>. (O app é o seu próprio projeto.)</li>
        </ol>
      </section>
    </div>

    <div class="flex justify-end">
      <button
        type="button"
        onclick={onClose}
        class="sr-spring sr-font-display cursor-pointer rounded-full px-6 py-2 text-xs font-semibold text-white"
        style="background: var(--sr-accent)"
      >
        Entendi
      </button>
    </div>
  </div>
</dialog>
