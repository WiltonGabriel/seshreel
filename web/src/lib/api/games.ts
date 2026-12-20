import type { Episode, Game, GameInput, RunningProcessCandidate } from '../types';
import { httpRequest, isTauri, tauriCall } from './transport';

export const gamesApi = {
  listGames: () =>
    isTauri() ? tauriCall<Game[]>('list_games') : httpRequest<Game[]>('/api/games'),

  createGame: (input: GameInput) =>
    isTauri()
      ? tauriCall<Game>('create_game', { input })
      : httpRequest<Game>('/api/games', { method: 'POST', body: JSON.stringify(input) }),

  updateGame: (id: number, input: GameInput) =>
    isTauri()
      ? tauriCall<Game>('update_game', { id, input })
      : httpRequest<Game>(`/api/games/${id}`, { method: 'PUT', body: JSON.stringify(input) }),

  deleteGame: (id: number) =>
    isTauri()
      ? tauriCall<void>('delete_game', { id })
      : httpRequest<void>(`/api/games/${id}`, { method: 'DELETE' }),

  runningProcesses: () =>
    isTauri()
      ? tauriCall<RunningProcessCandidate[]>('list_processes')
      : httpRequest<RunningProcessCandidate[]>('/api/games/processes'),

  gameMemory: (id: number) =>
    isTauri()
      ? tauriCall<Episode | null>('get_game_memory', { id })
      : httpRequest<Episode | null>(`/api/games/${id}/memory`),

  openGameFolder: (id: number) =>
    isTauri()
      ? tauriCall<{ opened: boolean; path: string }>('open_game_folder', { id })
      : httpRequest<{ opened: boolean; path: string }>(`/api/games/${id}/open-folder`, {
          method: 'POST'
        })
};
