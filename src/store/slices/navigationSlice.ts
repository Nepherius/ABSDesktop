import type { AppSliceCreator, NavigationSlice } from './types';

export const createNavigationSlice: AppSliceCreator<NavigationSlice> = (set, get) => ({
  activeTab: 'home',
  subView: { kind: 'none' },

  setActiveTab: (tab) => {
    set({ activeTab: tab, subView: { kind: 'none' } });
    const libId = get().activeLibraryId;
    if (!libId) return;
    if (tab === 'home') {
      void get().refreshHome();
    } else if (tab === 'library' && get().libraryItems.length === 0) {
      void get().refreshLibraryItems();
    } else if (tab === 'series' && get().seriesList.length === 0) {
      void get().refreshSeries();
    } else if (tab === 'authors' && get().authorsList.length === 0) {
      void get().refreshAuthors();
    }
  },

  openBookDetail: (itemId) => set({ subView: { kind: 'book', itemId } }),
  openSeriesDetail: (series) => set({ subView: { kind: 'series', series } }),
  openAuthorDetail: (authorId) => set({ subView: { kind: 'author', authorId } }),
  clearSubView: () => set({ subView: { kind: 'none' } }),
});
