import { gamesApi } from './api/games';
import { queueApi } from './api/queue';
import { settingsApi } from './api/settings';
import { systemApi } from './api/system';

export { ApiError, isTauri } from './api/transport';
export { subscribeLogs } from './api/system';
export { formatGb, formatTimer } from './format';

export const api = {
  ...systemApi,
  ...gamesApi,
  ...queueApi,
  ...settingsApi
};
