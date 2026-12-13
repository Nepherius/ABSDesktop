import { act, renderHook, waitFor } from '@testing-library/react';
import type { ReactNode } from 'react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { tauriApi } from '../../api/tauri';
import { registerBackendGateway } from '../../services/backendGateway';
import type { PendingAppUpdate, UpdaterGateway } from '../../services/updaterGateway';
import { DEFAULT_PLAYBACK, useAppStore } from '../../store/useAppStore';
import { UpdaterProvider, useUpdater } from './useAppUpdater';

function createFakeUpdate(overrides?: Partial<PendingAppUpdate>): {
  update: PendingAppUpdate;
  closeSpy: ReturnType<typeof vi.fn>;
} {
  const closeSpy = vi.fn(async () => {});
  const update: PendingAppUpdate = {
    currentVersion: '0.1.0',
    version: '0.2.0',
    body: '- Added new playback enhancements',
    async downloadAndInstall(onEvent) {
      onEvent({ kind: 'started', contentLength: 200 });
      onEvent({ kind: 'progress', chunkLength: 100 });
      onEvent({ kind: 'progress', chunkLength: 100 });
      onEvent({ kind: 'finished' });
    },
    close: closeSpy,
    ...overrides,
  };
  return { update, closeSpy };
}

describe('UpdaterProvider & useUpdater', () => {
  beforeEach(() => {
    registerBackendGateway(tauriApi);
    useAppStore.setState({
      bootstrapped: true,
      playback: { ...DEFAULT_PLAYBACK },
    });
  });

  afterEach(() => {
    registerBackendGateway(tauriApi);
  });

  it('detects a GitHub release update after startup and closes native handle on dismiss', async () => {
    const { update, closeSpy } = createFakeUpdate();
    const gateway: UpdaterGateway = {
      isSupported: () => true,
      getAppVersion: async () => '0.1.0',
      checkForUpdate: vi.fn(async () => update),
      relaunchApp: vi.fn(async () => {}),
    };

    const wrapper = ({ children }: { children: ReactNode }) => (
      <UpdaterProvider gateway={gateway} bootstrapped>
        {children}
      </UpdaterProvider>
    );

    const { result, unmount } = renderHook(() => useUpdater(), { wrapper });

    await waitFor(() => {
      expect(result.current.availableUpdate?.version).toBe('0.2.0');
    });
    expect(result.current.manualCheckStatus).toBe('available');

    act(() => {
      result.current.dismissUpdate();
    });

    expect(result.current.availableUpdate).toBeNull();
    expect(closeSpy).toHaveBeenCalledTimes(1);

    unmount();
  });

  it('tracks download progress, closes the playback session, and relaunches app', async () => {
    const { update } = createFakeUpdate();
    const relaunchSpy = vi.fn(async () => {});
    const prepareSpy = vi.fn(async () => {});

    registerBackendGateway({
      ...tauriApi,
      prepareForRelaunch: prepareSpy,
    });

    useAppStore.setState({
      playback: { ...DEFAULT_PLAYBACK, status: 'playing', libraryItemId: 'book-1' },
    });

    const gateway: UpdaterGateway = {
      isSupported: () => true,
      getAppVersion: async () => '0.1.0',
      checkForUpdate: vi.fn(async () => update),
      relaunchApp: relaunchSpy,
    };

    const wrapper = ({ children }: { children: ReactNode }) => (
      <UpdaterProvider gateway={gateway} bootstrapped>
        {children}
      </UpdaterProvider>
    );

    const { result } = renderHook(() => useUpdater(), { wrapper });

    await waitFor(() => {
      expect(result.current.availableUpdate?.version).toBe('0.2.0');
    });

    await act(async () => {
      await result.current.installUpdate();
    });

    expect(result.current.updateProgress).toBe(100);
    expect(prepareSpy).toHaveBeenCalledTimes(1);
    expect(prepareSpy.mock.invocationCallOrder[0]).toBeLessThan(
      relaunchSpy.mock.invocationCallOrder[0]
    );
    expect(relaunchSpy).toHaveBeenCalledTimes(1);
  });

  it('reports up-to-date on manual check when no newer release exists', async () => {
    const checkSpy = vi.fn(async () => null);
    const gateway: UpdaterGateway = {
      isSupported: () => true,
      getAppVersion: async () => '0.1.0',
      checkForUpdate: checkSpy,
      relaunchApp: vi.fn(async () => {}),
    };

    const wrapper = ({ children }: { children: ReactNode }) => (
      <UpdaterProvider gateway={gateway} bootstrapped={false}>
        {children}
      </UpdaterProvider>
    );

    const { result } = renderHook(() => useUpdater(), { wrapper });

    await act(async () => {
      await result.current.checkForUpdates();
    });

    expect(checkSpy).toHaveBeenCalledTimes(1);
    expect(result.current.manualCheckStatus).toBe('up-to-date');
    expect(result.current.availableUpdate).toBeNull();
  });

  it('releases active PendingAppUpdate handle when unmounted without dismissal', async () => {
    const { update, closeSpy } = createFakeUpdate();
    const gateway: UpdaterGateway = {
      isSupported: () => true,
      getAppVersion: async () => '0.1.0',
      checkForUpdate: vi.fn(async () => update),
      relaunchApp: vi.fn(async () => {}),
    };

    const wrapper = ({ children }: { children: ReactNode }) => (
      <UpdaterProvider gateway={gateway} bootstrapped>
        {children}
      </UpdaterProvider>
    );

    const { result, unmount } = renderHook(() => useUpdater(), { wrapper });

    await waitFor(() => {
      expect(result.current.availableUpdate).not.toBeNull();
    });

    unmount();
    expect(closeSpy).toHaveBeenCalledTimes(1);
  });
});
