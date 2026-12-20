export type LanguagePreference = 'auto' | 'pt-BR' | 'en';
export type ResolvedLang = 'pt-BR' | 'en';

const STORAGE_KEY = 'seshreel-lang';

export function resolveLanguage(pref: LanguagePreference): ResolvedLang {
  if (pref === 'pt-BR' || pref === 'en') {
    return pref;
  }
  if (typeof navigator !== 'undefined') {
    const sys = (navigator.language || '').toLowerCase();
    if (sys.startsWith('pt')) {
      return 'pt-BR';
    }
  }
  return 'en';
}

export function loadInitialLanguage(): LanguagePreference {
  try {
    const saved = localStorage.getItem(STORAGE_KEY);
    if (saved === 'auto' || saved === 'pt-BR' || saved === 'en') {
      return saved;
    }
  } catch {
    // ignore storage errors
  }
  return 'auto';
}

export function saveLanguagePreference(pref: LanguagePreference): void {
  try {
    localStorage.setItem(STORAGE_KEY, pref);
  } catch {
    // ignore storage errors
  }
}

export interface TranslationDict {
  nav: {
    fila: string;
    jogos: string;
    cota: string;
    historico: string;
    logs: string;
    ajustes: string;
  };
  common: {
    save: string;
    saving: string;
    saved: string;
    cancel: string;
    close: string;
    copy: string;
    copied: string;
    test: string;
    testing: string;
    add: string;
    delete: string;
    local: string;
    youtube: string;
    retry: string;
    withoutAi: string;
    clear: string;
    resetDefault: string;
    choose: string;
  };
  queue: {
    recording: string;
    readyTitle: string;
    readyHint: string;
    recordNow: string;
    starting: string;
    stop: string;
    cutIn: string;
    obsActive: string;
    obsOffline: string;
    title: string;
    empty: string;
    processing: string;
    uploading: string;
    paused: string;
    failed: string;
    done: string;
    youtubePrivate: string;
  };
  games: {
    title: string;
    emptyTitle: string;
    emptyDesc: string;
    running: string;
    name: string;
    executable: string;
    destination: string;
    episode: string;
    prompt: string;
    promptPlaceholder: string;
    autoPlaylist: string;
    detectOpen: string;
    filterOpen: string;
    searching: string;
    noneOpen: string;
    openFolder: string;
    steamLabel: string;
    lastMemory: string;
  };
  quota: {
    title: string;
    adjustLimits: string;
    uploads: string;
    remaining: string;
    reset: string;
    storage: string;
    free: string;
    safe: string;
    critical: string;
    reserved: string;
    reservedHint: string;
    total: string;
    limits: string;
    autoSplit: string;
    tailMerge: string;
    minDiscard: string;
    aiFrames: string;
    memory: string;
    localCleanup: string;
    active: string;
    inactive: string;
  };
  history: {
    title: string;
    empty: string;
  };
  logs: {
    title: string;
    live: string;
    showing: string;
    of: string;
    exportDiag: string;
    all: string;
    info: string;
    warn: string;
    error: string;
    search: string;
    empty: string;
    loadMore: string;
    inspector: string;
    cause: string;
    action: string;
    noAction: string;
    module: string;
    level: string;
    pickEvent: string;
  };
  settings: {
    title: string;
    tabs: {
      general: string;
      obs: string;
      recording: string;
      ai: string;
      destination: string;
      alerts: string;
      system: string;
    };
    theme: string;
    light: string;
    dark: string;
    system: string;
    language: string;
    langAuto: string;
    minimizeToTray: string;
    startMinimized: string;
    initialSetup: string;
    setupDone: string;
    setupPending: string;
    redoSetup: string;
    savedInVault: string;
    systemPrompt: string;
    preview: string;
    configureScene: string;
    configuring: string;
    dedicatedScene: string;
    captureMode: string;
    autoSwitchScene: string;
    folder: string;
    nameTemplate: string;
    exportSanitized: string;
    detected: string;
    missing: string;
  };
  wizard: {
    steps: [string, string, string, string];
    skip: string;
    back: string;
    continue: string;
    finish: string;
  };
}

export const DICT: Record<ResolvedLang, TranslationDict> = {
  'pt-BR': {
    nav: {
      fila: 'Fila',
      jogos: 'Apps',
      cota: 'Cota',
      historico: 'Histórico',
      logs: 'Logs',
      ajustes: 'Ajustes'
    },
    common: {
      save: 'Salvar',
      saving: 'Salvando…',
      saved: 'Salvo',
      cancel: 'Cancelar',
      close: 'Fechar',
      copy: 'Copiar',
      copied: 'Copiado',
      test: 'Testar',
      testing: 'Testando…',
      add: 'Adicionar',
      delete: 'Remover',
      local: 'Local',
      youtube: 'YouTube',
      retry: 'Retentar',
      withoutAi: 'Sem IA',
      clear: 'Limpar',
      resetDefault: 'Restaurar padrão',
      choose: 'Escolher'
    },
    queue: {
      recording: 'Gravando',
      readyTitle: 'Pronto para gravar',
      readyHint: 'Abra um jogo monitorado ou use',
      recordNow: 'Gravar agora',
      starting: 'Iniciando…',
      stop: 'Parar',
      cutIn: 'Corte em',
      obsActive: 'OBS ativo',
      obsOffline: 'OBS offline',
      title: 'Fila',
      empty: 'Nenhum episódio aguardando na fila.',
      processing: 'Processando',
      uploading: 'Enviando',
      paused: 'Pausado',
      failed: 'Falhou',
      done: 'Concluído',
      youtubePrivate: 'YouTube Privado'
    },
    games: {
      title: 'Apps',
      emptyTitle: 'Nenhum app ou projeto cadastrado',
      emptyDesc: 'Adicione um app, jogo ou quadro para organizar seus vídeos.',
      running: 'Em execução',
      name: 'Nome',
      executable: 'Executável',
      destination: 'Destino',
      episode: 'Episódio',
      prompt: 'Prompt',
      promptPlaceholder: 'Instruções extras para a IA',
      autoPlaylist: 'Criar playlist automática',
      detectOpen: 'Detectar aberto',
      filterOpen: 'Filtrar apps abertos',
      searching: 'Buscando…',
      noneOpen: 'Nenhum app detectado agora.',
      openFolder: 'Abrir pasta',
      steamLabel: 'Steam / CLI',
      lastMemory: 'Última memória'
    },
    quota: {
      title: 'Cota',
      adjustLimits: 'Ajustar limites',
      uploads: 'Uploads',
      remaining: 'Restantes',
      reset: 'Reset',
      storage: 'Armazenamento',
      free: 'livres',
      safe: 'Seguro',
      critical: 'Crítico',
      reserved: 'Espaço reservado',
      reservedHint: 'Para a gravação abaixo deste valor',
      total: 'Total',
      limits: 'Limites',
      autoSplit: 'Corte automático',
      tailMerge: 'Junção final',
      minDiscard: 'Descarte mínimo',
      aiFrames: 'Frames IA',
      memory: 'Memória',
      localCleanup: 'Limpeza local',
      active: 'Ativa',
      inactive: 'Inativa'
    },
    history: {
      title: 'Histórico',
      empty: 'Nenhum episódio concluído ainda.'
    },
    logs: {
      title: 'Logs',
      live: 'Ao vivo',
      showing: 'Exibindo',
      of: 'de',
      exportDiag: 'Exportar Diagnóstico',
      all: 'Todos',
      info: 'Info',
      warn: 'Aviso',
      error: 'Erro',
      search: 'Buscar',
      empty: 'Nenhum evento encontrado.',
      loadMore: 'Carregar mais',
      inspector: 'Inspetor',
      cause: 'Causa',
      action: 'Ação',
      noAction: 'Nenhuma ação necessária.',
      module: 'Módulo',
      level: 'Nível',
      pickEvent: 'Selecione um evento na timeline.'
    },
    settings: {
      title: 'Ajustes',
      tabs: {
        general: 'Geral',
        obs: 'OBS',
        recording: 'Gravação',
        ai: 'IA',
        destination: 'Destino',
        alerts: 'Alertas',
        system: 'Sistema'
      },
      theme: 'Tema',
      light: 'Claro',
      dark: 'Escuro',
      system: 'Sistema',
      language: 'Idioma',
      langAuto: 'Sistema',
      minimizeToTray: 'Minimizar para bandeja',
      startMinimized: 'Iniciar minimizado',
      initialSetup: 'Setup inicial',
      setupDone: 'Concluído',
      setupPending: 'Pendente',
      redoSetup: 'Refazer Setup',
      savedInVault: 'Salva no cofre',
      systemPrompt: 'Prompt do sistema',
      preview: 'Preview',
      configureScene: 'Configurar cena',
      configuring: 'Configurando…',
      dedicatedScene: 'Cena dedicada',
      captureMode: 'Modo de captura',
      autoSwitchScene: 'Trocar cena automaticamente ao gravar',
      folder: 'Pasta',
      nameTemplate: 'Modelo de nome',
      exportSanitized: 'Pacote sanitizado sem tokens ou senhas',
      detected: 'Detectado',
      missing: 'Ausente'
    },
    wizard: {
      steps: ['OBS', 'Destino', 'IA', 'Regras'],
      skip: 'Pular',
      back: 'Voltar',
      continue: 'Continuar',
      finish: 'Concluir'
    }
  },
  en: {
    nav: {
      fila: 'Queue',
      jogos: 'Apps',
      cota: 'Quota',
      historico: 'History',
      logs: 'Logs',
      ajustes: 'Settings'
    },
    common: {
      save: 'Save',
      saving: 'Saving…',
      saved: 'Saved',
      cancel: 'Cancel',
      close: 'Close',
      copy: 'Copy',
      copied: 'Copied',
      test: 'Test',
      testing: 'Testing…',
      add: 'Add',
      delete: 'Delete',
      local: 'Local',
      youtube: 'YouTube',
      retry: 'Retry',
      withoutAi: 'No AI',
      clear: 'Clear',
      resetDefault: 'Reset default',
      choose: 'Browse'
    },
    queue: {
      recording: 'Recording',
      readyTitle: 'Ready to record',
      readyHint: 'Launch a tracked game or use',
      recordNow: 'Record now',
      starting: 'Starting…',
      stop: 'Stop',
      cutIn: 'Split in',
      obsActive: 'OBS active',
      obsOffline: 'OBS offline',
      title: 'Queue',
      empty: 'No episodes waiting in the queue.',
      processing: 'Processing',
      uploading: 'Uploading',
      paused: 'Paused',
      failed: 'Failed',
      done: 'Done',
      youtubePrivate: 'YouTube Private'
    },
    games: {
      title: 'Apps',
      emptyTitle: 'No apps or projects added',
      emptyDesc: 'Add an app, game, or series to organize your videos.',
      running: 'Running',
      name: 'Name',
      executable: 'Executable',
      destination: 'Output',
      episode: 'Episode',
      prompt: 'Prompt',
      promptPlaceholder: 'Extra instructions for AI',
      autoPlaylist: 'Auto playlist',
      detectOpen: 'Detect open',
      filterOpen: 'Filter open apps',
      searching: 'Scanning…',
      noneOpen: 'No apps detected right now.',
      openFolder: 'Open folder',
      steamLabel: 'Steam / CLI',
      lastMemory: 'Last memory'
    },
    quota: {
      title: 'Quota',
      adjustLimits: 'Adjust limits',
      uploads: 'Uploads',
      remaining: 'Remaining',
      reset: 'Reset',
      storage: 'Storage',
      free: 'free',
      safe: 'Safe',
      critical: 'Low',
      reserved: 'Reserved space',
      reservedHint: 'Stops recording below this limit',
      total: 'Total',
      limits: 'Limits',
      autoSplit: 'Auto split',
      tailMerge: 'Tail merge',
      minDiscard: 'Min discard',
      aiFrames: 'AI frames',
      memory: 'Memory',
      localCleanup: 'Local cleanup',
      active: 'Active',
      inactive: 'Off'
    },
    history: {
      title: 'History',
      empty: 'No completed episodes yet.'
    },
    logs: {
      title: 'Logs',
      live: 'Live',
      showing: 'Showing',
      of: 'of',
      exportDiag: 'Export Diagnostics',
      all: 'All',
      info: 'Info',
      warn: 'Warn',
      error: 'Error',
      search: 'Search',
      empty: 'No events found.',
      loadMore: 'Load more',
      inspector: 'Inspector',
      cause: 'Cause',
      action: 'Action',
      noAction: 'No action needed.',
      module: 'Module',
      level: 'Level',
      pickEvent: 'Select an event in the timeline.'
    },
    settings: {
      title: 'Settings',
      tabs: {
        general: 'General',
        obs: 'OBS',
        recording: 'Recording',
        ai: 'AI',
        destination: 'Output',
        alerts: 'Alerts',
        system: 'System'
      },
      theme: 'Theme',
      light: 'Light',
      dark: 'Dark',
      system: 'System',
      language: 'Language',
      langAuto: 'System',
      minimizeToTray: 'Minimize to tray',
      startMinimized: 'Start minimized',
      initialSetup: 'Initial setup',
      setupDone: 'Completed',
      setupPending: 'Pending',
      redoSetup: 'Redo Setup',
      savedInVault: 'Saved in vault',
      systemPrompt: 'System prompt',
      preview: 'Preview',
      configureScene: 'Setup scene',
      configuring: 'Setting up…',
      dedicatedScene: 'Dedicated scene',
      captureMode: 'Capture mode',
      autoSwitchScene: 'Auto switch scene when recording',
      folder: 'Folder',
      nameTemplate: 'Filename template',
      exportSanitized: 'Sanitized bundle without tokens or passwords',
      detected: 'Detected',
      missing: 'Missing'
    },
    wizard: {
      steps: ['OBS', 'Output', 'AI', 'Rules'],
      skip: 'Skip',
      back: 'Back',
      continue: 'Continue',
      finish: 'Finish'
    }
  }
};
