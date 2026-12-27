import type { AppMode } from './types';

export type SettingsTabId =
  | 'Geral'
  | 'OBS'
  | 'Gravação'
  | 'Estúdio'
  | 'IA'
  | 'Destino'
  | 'Alertas'
  | 'Sistema';

export interface SettingsTabMeta {
  id: SettingsTabId;
  group: 'capture' | 'studio' | 'system';
  subtitlePt: string;
  subtitleEn: string;
}

export interface SettingsGroupMeta {
  id: 'capture' | 'studio' | 'system';
  labelPt: string;
  labelEn: string;
}

export interface SettingsSearchItem {
  tabId: SettingsTabId;
  sectionId?: string;
  title: string;
  description: string;
  keywords: string[];
}

export const SETTINGS_GROUPS: SettingsGroupMeta[] = [
  { id: 'capture', labelPt: 'Captura e Fluxo', labelEn: 'Capture & Flow' },
  { id: 'studio', labelPt: 'Edição e Publicação', labelEn: 'Editing & Publishing' },
  { id: 'system', labelPt: 'Sistema', labelEn: 'System' }
];

export const SETTINGS_TABS_META: SettingsTabMeta[] = [
  {
    id: 'Geral',
    group: 'capture',
    subtitlePt: 'Modo de uso, tema, idioma e bandeja',
    subtitleEn: 'Mode, theme, language and tray'
  },
  {
    id: 'OBS',
    group: 'capture',
    subtitlePt: 'Conexão WebSocket, cena e áudio',
    subtitleEn: 'WebSocket, scene and audio'
  },
  {
    id: 'Gravação',
    group: 'capture',
    subtitlePt: 'AFK, lembretes, aprovações e disco',
    subtitleEn: 'AFK, reminders, approvals and disk'
  },
  {
    id: 'Estúdio',
    group: 'studio',
    subtitlePt: 'Cortes AFK, presets, legendas e capa',
    subtitleEn: 'AFK cuts, presets, subtitles and thumb'
  },
  {
    id: 'IA',
    group: 'studio',
    subtitlePt: 'Provedor, modelo, tokens e prompts',
    subtitleEn: 'Provider, model, tokens and prompts'
  },
  {
    id: 'Destino',
    group: 'studio',
    subtitlePt: 'Pasta local, organização e YouTube',
    subtitleEn: 'Local folder, layout and YouTube'
  },
  {
    id: 'Alertas',
    group: 'system',
    subtitlePt: 'Notificações desktop e webhook',
    subtitleEn: 'Desktop alerts and webhook'
  },
  {
    id: 'Sistema',
    group: 'system',
    subtitlePt: 'Versão, FFmpeg e diagnóstico',
    subtitleEn: 'Version, FFmpeg and diagnostics'
  }
];

export const SETTINGS_SEARCH_INDEX: SettingsSearchItem[] = [
  {
    tabId: 'Geral',
    sectionId: 'sec-mode',
    title: 'Modo de uso',
    description: 'Gravar Apps (OBS), Criador ou Ambos',
    keywords: ['modo', 'obs', 'criador', 'upload', 'ambos', 'padrao']
  },
  {
    tabId: 'Geral',
    sectionId: 'sec-appearance',
    title: 'Tema e idioma',
    description: 'Claro, escuro, sistema, português ou inglês',
    keywords: ['tema', 'escuro', 'claro', 'dark', 'light', 'idioma', 'language']
  },
  {
    tabId: 'Geral',
    sectionId: 'sec-lifecycle',
    title: 'Execução e bandeja',
    description: 'Iniciar com o sistema, fechar após o jogo, minimizar',
    keywords: ['sistema', 'bandeja', 'tray', 'minimizado', 'fechar', 'boot', 'login']
  },
  {
    tabId: 'Geral',
    sectionId: 'sec-steam',
    title: 'Comando Steam / wrapper',
    description: 'seshreel run para iniciar automaticamente',
    keywords: ['steam', 'wrapper', 'gamemode', 'gamemoderun', 'opcoes']
  },
  {
    tabId: 'OBS',
    title: 'Conexão, cena e áudio do OBS',
    description: 'Host, porta, senha, VKCapture, PipeWire, microfone e teste 5s',
    keywords: ['obs', 'websocket', 'porta', 'senha', 'cena', 'pipewire', 'audio', 'microfone', 'mic', 'teste']
  },
  {
    tabId: 'Gravação',
    sectionId: 'sec-recording-timers',
    title: 'Corte, junção e atraso de gravação',
    description: 'Corte automático, final curto, descarte mínimo e atraso inicial',
    keywords: ['corte', 'split', 'juncao', 'merge', 'final curto', 'descarte', 'atraso', 'delay']
  },
  {
    tabId: 'Gravação',
    sectionId: 'sec-afk-reminders',
    title: 'Proteção AFK e lembrete de gravação longa',
    description: 'Avisar ou parar gravação por inatividade e lembrete periódico',
    keywords: ['afk', 'parado', 'inatividade', 'lembrete', 'longa', 'minimizado', 'parar', 'notificacao']
  },
  {
    tabId: 'Gravação',
    sectionId: 'sec-approval-gates',
    title: 'Aprovação manual por etapa na Fila',
    description: 'Confirmar antes de editar e antes de enviar para o YouTube',
    keywords: ['manual', 'aprovar', 'confirmar', 'fila', 'revisao', 'youtube', 'saude', 'pre-upload']
  },
  {
    tabId: 'Gravação',
    sectionId: 'sec-storage-limits',
    title: 'Disco, teto do app e pasta vigiada',
    description: 'Espaço livre mínimo, retenção, apagar após upload e inbox',
    keywords: ['disco', 'espaco', 'limite', 'teto', 'armazenamento', 'retencao', 'apagar', 'inbox', 'pasta']
  },
  {
    tabId: 'Gravação',
    sectionId: 'sec-smart-pause',
    title: 'Pausa inteligente e avançado',
    description: 'Pausar com jogo aberto, tela cheia, CPU, intervalo do detector e banda',
    keywords: ['pausa', 'inteligente', 'cpu', 'tela cheia', 'detector', 'watcher', 'banda', 'avancado']
  },
  {
    tabId: 'Estúdio',
    sectionId: 'sec-afk-edit',
    title: 'Cortar tela parada / AFK e resumo na Fila',
    description: 'freezedetect, tempo mínimo parado e badge de tempo removido',
    keywords: ['afk', 'freeze', 'tela parada', 'resumo', 'badge', 'cortar', 'basica', 'edicao', 'gamer']
  },
  {
    tabId: 'Estúdio',
    title: 'Shorts, edição, legendas e capa',
    description: 'Presets, GPU, threads CPU, marca d’água, lower third e thumbnail',
    keywords: ['short', 'tiktok', 'preset', 'gpu', 'vaapi', 'nvenc', 'legenda', 'thumbnail', 'capa', 'prompt']
  },
  {
    tabId: 'IA',
    title: 'Provedor de IA, tokens e prompt',
    description: 'CLI (agy/claude/codex), API (Gemini/OpenAI/Ollama), limites e prompt',
    keywords: ['ia', 'ai', 'gemini', 'claude', 'codex', 'agy', 'ollama', 'api', 'token', 'chave', 'prompt']
  },
  {
    tabId: 'Destino',
    title: 'Destino e YouTube',
    description: 'Pasta de saída, organização por jogo/mês, OAuth e privacidade',
    keywords: ['destino', 'youtube', 'local', 'pasta', 'oauth', 'privacidade', 'playlist', 'template']
  },
  {
    tabId: 'Alertas',
    title: 'Notificações e Webhook',
    description: 'Alertas desktop, Discord e ntfy',
    keywords: ['alerta', 'notificacao', 'webhook', 'discord', 'ntfy']
  },
  {
    tabId: 'Sistema',
    title: 'Sistema, FFmpeg e diagnóstico',
    description: 'Versão, plataforma, instalar FFmpeg portátil e exportar logs',
    keywords: ['sistema', 'ffmpeg', 'ffprobe', 'diagnostico', 'logs', 'versao']
  }
];

export function filterSettingsSearch(query: string, mode: AppMode): SettingsSearchItem[] {
  const q = query.trim().toLowerCase();
  if (!q) return [];
  return SETTINGS_SEARCH_INDEX.filter((item) => {
    if (mode === 'creator' && item.tabId === 'OBS') return false;
    const hay = `${item.tabId} ${item.title} ${item.description} ${item.keywords.join(' ')}`.toLowerCase();
    return hay.includes(q);
  }).slice(0, 7);
}
