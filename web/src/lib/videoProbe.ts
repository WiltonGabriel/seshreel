export const VIDEO_EXTENSIONS = ['mp4', 'mkv', 'mov', 'webm', 'm4v', 'avi', 'ts'];

export function isVideoPath(pathOrName: string): boolean {
  const clean = pathOrName.trim().toLowerCase();
  const dot = clean.lastIndexOf('.');
  if (dot < 0) return false;
  return VIDEO_EXTENSIONS.includes(clean.slice(dot + 1));
}

export interface DetectedVideoInfo {
  name: string;
  durationSecs: number;
  isShort: boolean;
  w: number;
  h: number;
}

export function probeBrowserVideo(
  file: File,
  shortMaxSecs: number,
  requireVert: boolean,
  onResult: (info: DetectedVideoInfo | null) => void
): void {
  const url = URL.createObjectURL(file);
  const v = document.createElement('video');
  v.preload = 'metadata';
  v.onloadedmetadata = () => {
    const dur = v.duration || 0;
    const w = v.videoWidth || 0;
    const h = v.videoHeight || 0;
    const isShort = dur > 0 && dur <= shortMaxSecs && (!requireVert || h >= w);
    onResult({ name: file.name, durationSecs: Math.round(dur), isShort, w, h });
    URL.revokeObjectURL(url);
  };
  v.onerror = () => {
    onResult(null);
    URL.revokeObjectURL(url);
  };
  v.src = url;
}
