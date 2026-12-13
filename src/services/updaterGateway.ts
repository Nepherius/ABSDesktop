import { getVersion } from '@tauri-apps/api/app';
import { isTauri } from '@tauri-apps/api/core';
import { relaunch } from '@tauri-apps/plugin-process';
import { check, type Update } from '@tauri-apps/plugin-updater';
import packageJson from '../../package.json';

export type UpdateDownloadEvent =
  | { kind: 'started'; contentLength?: number }
  | { kind: 'progress'; chunkLength: number }
  | { kind: 'finished' };

export interface PendingAppUpdate {
  readonly currentVersion: string;
  readonly version: string;
  readonly body?: string;
  downloadAndInstall(onEvent: (event: UpdateDownloadEvent) => void): Promise<void>;
  close(): Promise<void>;
}

export interface UpdaterGateway {
  isSupported(): boolean;
  getAppVersion(): Promise<string>;
  checkForUpdate(timeoutMs?: number): Promise<PendingAppUpdate | null>;
  relaunchApp(): Promise<void>;
}

function wrapTauriUpdate(update: Update): PendingAppUpdate {
  return {
    currentVersion: update.currentVersion,
    version: update.version,
    body: update.body,
    async downloadAndInstall(onEvent) {
      await update.downloadAndInstall((event) => {
        if (event.event === 'Started') {
          onEvent({ kind: 'started', contentLength: event.data.contentLength });
        } else if (event.event === 'Progress') {
          onEvent({ kind: 'progress', chunkLength: event.data.chunkLength });
        } else {
          onEvent({ kind: 'finished' });
        }
      });
    },
    async close() {
      await update.close();
    },
  };
}

export const defaultUpdaterGateway: UpdaterGateway = {
  isSupported(): boolean {
    return isTauri();
  },
  async getAppVersion(): Promise<string> {
    if (!isTauri()) {
      return packageJson.version;
    }
    try {
      return await getVersion();
    } catch {
      return packageJson.version;
    }
  },
  async checkForUpdate(timeoutMs = 15_000): Promise<PendingAppUpdate | null> {
    const update = await check({ timeout: timeoutMs });
    return update ? wrapTauriUpdate(update) : null;
  },
  async relaunchApp(): Promise<void> {
    await relaunch();
  },
};
