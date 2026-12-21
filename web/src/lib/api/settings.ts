import type {
  AiTestResult,
  AppConfig,
  AudioDeviceInfo,
  ObsConnectionInfo,
  ObsSceneSetupResult,
  SaveSettingsSecrets,
  TestRecordingResult,
  YoutubeAuthStatus
} from '../types';
import { httpRequest, isTauri, tauriCall } from './transport';

export const settingsApi = {
  getSettings: () =>
    isTauri()
      ? tauriCall<{ config: AppConfig; secrets_configured: string[] }>('get_settings')
      : httpRequest<{ config: AppConfig; secrets_configured: string[] }>('/api/settings'),

  saveSettings: (config: AppConfig, secrets?: SaveSettingsSecrets) => {
    const payload = {
      config,
      obs_password: secrets?.obsPassword || null,
      ai_api_key: secrets?.aiApiKey || null,
      webhook_url: secrets?.webhookUrl || null
    };
    return isTauri()
      ? tauriCall<{ config: AppConfig; secrets_configured: string[] }>('save_settings', payload)
      : httpRequest<{ config: AppConfig; secrets_configured: string[] }>('/api/settings', {
          method: 'PUT',
          body: JSON.stringify(payload)
        });
  },

  testObs: (host: string, port: number, password?: string, silent = false) =>
    isTauri()
      ? tauriCall<ObsConnectionInfo>('test_obs', {
          host,
          port,
          password: password || null,
          silent
        })
      : httpRequest<ObsConnectionInfo>('/api/settings/test-obs', {
          method: 'POST',
          body: JSON.stringify({ host, port, password: password || null, silent })
        }),

  testObsRecording: () =>
    isTauri()
      ? tauriCall<TestRecordingResult>('test_obs_recording')
      : httpRequest<TestRecordingResult>('/api/settings/test-obs-recording', {
          method: 'POST'
        }),

  testAi: (config: AppConfig['ai'], apiKey?: string) =>
    isTauri()
      ? tauriCall<AiTestResult>('test_ai', {
          config,
          api_key: apiKey || null
        })
      : httpRequest<AiTestResult>('/api/settings/test-ai', {
          method: 'POST',
          body: JSON.stringify({ config, api_key: apiKey || null })
        }),

  listAiModels: (config: AppConfig['ai'], apiKey?: string) =>
    isTauri()
      ? tauriCall<string[]>('list_ai_models', {
          config,
          api_key: apiKey || null
        })
      : httpRequest<{ models: string[] }>('/api/settings/ai-models', {
          method: 'POST',
          body: JSON.stringify({ config, api_key: apiKey || null })
        }).then((r) => r.models),

  setupObsScene: (config: AppConfig['obs']) =>
    isTauri()
      ? tauriCall<ObsSceneSetupResult>('setup_obs_scene', { config })
      : httpRequest<ObsSceneSetupResult>('/api/settings/setup-obs-scene', {
          method: 'POST',
          body: JSON.stringify(config)
        }),

  listAudioDevices: () =>
    isTauri()
      ? tauriCall<AudioDeviceInfo[]>('list_audio_devices')
      : httpRequest<AudioDeviceInfo[]>('/api/settings/audio-devices'),

  testNotification: (config: AppConfig['notifications'], webhookUrl?: string) =>
    isTauri()
      ? tauriCall<{ message: string }>('test_notification', {
          config,
          webhook_url: webhookUrl || null
        })
      : httpRequest<{ message: string }>('/api/settings/test-notification', {
          method: 'POST',
          body: JSON.stringify({ config, webhook_url: webhookUrl || null })
        }),

  youtubeStatus: () =>
    isTauri()
      ? tauriCall<YoutubeAuthStatus>('get_youtube_status')
      : httpRequest<YoutubeAuthStatus>('/api/youtube/status'),

  saveYoutubeCredentials: (params: {
    clientJson?: string;
    clientId?: string;
    clientSecret?: string;
  }) =>
    isTauri()
      ? tauriCall<YoutubeAuthStatus>('save_youtube_credentials', {
          client_json: params.clientJson ?? null,
          client_id: params.clientId ?? null,
          client_secret: params.clientSecret ?? null
        })
      : httpRequest<YoutubeAuthStatus>('/api/youtube/credentials', {
          method: 'POST',
          body: JSON.stringify({
            client_json: params.clientJson ?? null,
            client_id: params.clientId ?? null,
            client_secret: params.clientSecret ?? null
          })
        }),

  startYoutubeAuth: () =>
    isTauri()
      ? tauriCall<YoutubeAuthStatus>('start_youtube_auth')
      : httpRequest<YoutubeAuthStatus>('/api/youtube/auth/start', { method: 'POST' }),

  disconnectYoutube: () =>
    isTauri()
      ? tauriCall<{ disconnected: boolean }>('disconnect_youtube')
      : httpRequest<{ disconnected: boolean }>('/api/youtube/disconnect', { method: 'POST' })
};
