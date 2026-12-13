import { create } from 'zustand';
// Ensure default Tauri gateway is registered on store module load
import '../api/tauri';
import { createAuthSlice } from './slices/authSlice';
import { createCatalogSlice } from './slices/catalogSlice';
import { DEFAULT_LIBRARY_QUERY, DEFAULT_PLAYBACK, DEFAULT_SETTINGS } from './slices/defaults';
import { createNavigationSlice } from './slices/navigationSlice';
import { createPlaybackSlice } from './slices/playbackSlice';
import { createSettingsSlice } from './slices/settingsSlice';
import type { ActiveNavTab, AppState, SubRouteView } from './slices/types';

export { DEFAULT_LIBRARY_QUERY, DEFAULT_PLAYBACK, DEFAULT_SETTINGS };
export type { ActiveNavTab, AppState, SubRouteView };

export function createAppStore() {
  return create<AppState>()((...a) => ({
    ...createAuthSlice(...a),
    ...createNavigationSlice(...a),
    ...createCatalogSlice(...a),
    ...createPlaybackSlice(...a),
    ...createSettingsSlice(...a),
  }));
}

export const useAppStore = createAppStore();
