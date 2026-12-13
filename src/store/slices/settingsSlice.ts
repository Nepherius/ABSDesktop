import { getBackendGateway } from '../../services/backendGateway';
import type { AppSettings, ProgressDisplayMode } from '../../types/abs';
import { DEFAULT_SETTINGS } from './defaults';
import type { AppSliceCreator, SettingsSlice } from './types';

export const createSettingsSlice: AppSliceCreator<SettingsSlice> = (set, get) => ({
  settings: DEFAULT_SETTINGS,
  overlayVisible: false,

  setSettingsSnapshot: (settings) => set({ settings }),

  setOverlayVisibleFlag: (visible) => set({ overlayVisible: visible }),

  patchSettings: async (patch) => {
    const merged: AppSettings = { ...get().settings, ...patch };
    set({ settings: merged });
    const saved = await getBackendGateway().updateSettings(merged);
    set({ settings: saved });
  },

  setTheme: async (theme) => {
    await get().patchSettings({ theme });
  },

  toggleProgressMode: async () => {
    const next: ProgressDisplayMode =
      get().settings.progressMode === 'chapter' ? 'book' : 'chapter';
    await get().patchSettings({ progressMode: next });
  },

  resetOverlayPosition: async () => {
    const updated = await getBackendGateway().resetOverlayGeometry();
    set({ settings: updated });
  },
});
