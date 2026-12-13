import { buildAuthorImageUrl, buildCoverUrl } from '../../domain/mediaUrls';
import { getBackendGateway } from '../../services/backendGateway';
import type { AuthStatus, LibrarySummary } from '../../types/abs';
import { DEFAULT_SETTINGS } from './defaults';
import type { AppSliceCreator, AuthSlice } from './types';

function resolvePreferredLibraryId(
  libs: readonly LibrarySummary[],
  savedLibraryId: string | null,
  defaultLibraryId: string | null
): string | null {
  return (
    libs.find((l) => l.id === savedLibraryId)?.id ??
    libs.find((l) => l.id === defaultLibraryId)?.id ??
    libs[0]?.id ??
    null
  );
}

export const createAuthSlice: AppSliceCreator<AuthSlice> = (set, get) => ({
  bootstrapped: false,
  bootstrapError: null,
  auth: null,
  coverBaseUrl: '',
  authorImageBaseUrl: '',

  bootstrap: async () => {
    const gateway = getBackendGateway();
    try {
      const payload = await gateway.bootstrapApp();
      set({
        bootstrapped: true,
        bootstrapError: null,
        settings: payload.settings,
        auth: payload.auth,
        playback: payload.playback,
        coverBaseUrl: payload.coverBaseUrl,
        authorImageBaseUrl: payload.authorImageBaseUrl,
        overlayVisible: payload.overlayVisible,
        downloadedIds: payload.downloadedIds ?? [],
        activeLibraryId: payload.settings.activeLibraryId,
      });

      if (payload.auth.authenticated) {
        const libs = await gateway.getLibraries();
        const chosen = resolvePreferredLibraryId(
          libs,
          payload.settings.activeLibraryId,
          payload.auth.defaultLibraryId
        );

        set({ libraries: libs, activeLibraryId: chosen });
        if (chosen) {
          if (chosen !== payload.settings.activeLibraryId) {
            await get().patchSettings({ activeLibraryId: chosen });
          }
          void get().refreshHome();
          gateway
            .getLibraryFilters(chosen)
            .then((f) => set({ libraryFilters: f }))
            .catch(() => {});
        }
      }
    } catch (err) {
      set({
        bootstrapped: true,
        bootstrapError: err instanceof Error ? err.message : String(err),
      });
    }
  },

  setAuthStatus: async (status: AuthStatus) => {
    const gateway = getBackendGateway();
    const freshSettings = await gateway.getSettings().catch(() => get().settings);
    set({
      auth: status,
      settings: freshSettings,
      activeTab: 'home',
      subView: { kind: 'none' },
    });

    if (status.authenticated) {
      const libs = await gateway.getLibraries();
      const chosen = resolvePreferredLibraryId(
        libs,
        freshSettings.activeLibraryId,
        status.defaultLibraryId
      );
      set({ libraries: libs, activeLibraryId: chosen });
      if (chosen) {
        await get().patchSettings({ activeLibraryId: chosen });
        await get().refreshHome();
        gateway
          .getLibraryFilters(chosen)
          .then((f) => set({ libraryFilters: f }))
          .catch(() => {});
      }
    }
  },

  logout: async () => {
    const gateway = getBackendGateway();
    await gateway.logout();
    const freshSettings = await gateway.getSettings().catch(() => DEFAULT_SETTINGS);
    get().resetCatalogState();
    get().resetPlaybackState();
    set({
      auth: {
        authenticated: false,
        serverUrl: freshSettings.serverUrl,
        authMode: 'none',
        storageBackend: 'keyring',
        user: null,
        defaultLibraryId: null,
        offlineWarning: null,
      },
      settings: freshSettings,
      subView: { kind: 'none' },
      activeTab: 'home',
    });
  },

  coverUrlFor: (itemId, hasCover = true, width = 400) =>
    buildCoverUrl(get().coverBaseUrl, itemId, hasCover, width),

  authorImageUrlFor: (authorId, hasImage = true) =>
    buildAuthorImageUrl(get().authorImageBaseUrl, authorId, hasImage),
});
