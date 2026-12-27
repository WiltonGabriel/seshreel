<script lang="ts">
  import { api } from '../../lib/api';
  import type { ResolvedLang } from '../../lib/i18n';
  import type { AppConfig } from '../../lib/types';
  import ShortsSettingsSection from './studio/ShortsSettingsSection.svelte';
  import ThumbnailStudioSection from './studio/ThumbnailStudioSection.svelte';
  import VideoEditingSection from './studio/VideoEditingSection.svelte';

  interface Props {
    draft: AppConfig;
    resolvedLang: ResolvedLang;
  }

  let { draft = $bindable(), resolvedLang }: Props = $props();

  async function pickAsset(field: 'watermark_path' | 'logo_path', exts: string[]) {
    const picked = await api.pickFile(exts);
    if (!picked) return;
    if (field === 'logo_path') {
      draft.thumbnail.logo_path = picked;
    } else {
      draft.editing[field] = picked;
    }
  }
</script>

<div class="flex flex-col gap-7">
  <ShortsSettingsSection bind:draft />
  <VideoEditingSection bind:draft {resolvedLang} onPickAsset={pickAsset} />
  <ThumbnailStudioSection bind:draft {resolvedLang} onPickAsset={pickAsset} />
</div>
