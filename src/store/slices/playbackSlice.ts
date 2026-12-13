import { DEFAULT_PLAYBACK } from './defaults';
import type { AppSliceCreator, PlaybackSlice } from './types';

export const createPlaybackSlice: AppSliceCreator<PlaybackSlice> = (set) => ({
  playback: DEFAULT_PLAYBACK,

  setPlaybackSnapshot: (snapshot) => set({ playback: snapshot }),

  applyPlaybackTick: (tick) =>
    set((state) => {
      const prev = state.playback;
      // Preserve reference identity if nothing actually moved
      if (
        prev.currentTime === tick.currentTime &&
        prev.currentChapterIndex === tick.currentChapterIndex &&
        prev.sleepTimerRemainingSec === tick.sleepTimerRemainingSec &&
        prev.sleepTimerMode === tick.sleepTimerMode
      ) {
        return state;
      }
      return {
        playback: {
          ...prev,
          currentTime: tick.currentTime,
          currentChapterIndex: tick.currentChapterIndex,
          currentChapterTitle: tick.currentChapterTitle,
          currentChapterStart: tick.currentChapterStart,
          currentChapterEnd: tick.currentChapterEnd,
          sleepTimerMode: tick.sleepTimerMode,
          sleepTimerRemainingSec: tick.sleepTimerRemainingSec,
        },
      };
    }),

  resetPlaybackState: () => set({ playback: DEFAULT_PLAYBACK }),
});
