import { invoke } from '@tauri-apps/api/core';
import type { ErrorPayload } from '../types';

export function isTauri(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

export class ApiError extends Error {
  payload: ErrorPayload | null;
  constructor(message: string, payload: ErrorPayload | null = null) {
    super(message);
    this.payload = payload;
  }
}

export async function tauriCall<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(cmd, args);
  } catch (err) {
    if (err && typeof err === 'object' && 'root_cause' in err) {
      const payload = err as ErrorPayload;
      throw new ApiError(payload.root_cause, payload);
    }
    throw new ApiError(typeof err === 'string' ? err : 'Erro interno');
  }
}

export async function httpRequest<T>(url: string, init?: RequestInit): Promise<T> {
  const res = await fetch(url, {
    headers: { 'Content-Type': 'application/json', ...(init?.headers ?? {}) },
    ...init
  });
  if (!res.ok) {
    let payload: ErrorPayload | null = null;
    try {
      payload = (await res.json()) as ErrorPayload;
    } catch {
      // non-JSON error
    }
    throw new ApiError(payload?.root_cause ?? `HTTP ${res.status}`, payload);
  }
  if (res.status === 204) {
    return undefined as T;
  }
  return (await res.json()) as T;
}

export function encodeHeader(value: string): string {
  return encodeURIComponent(value);
}
