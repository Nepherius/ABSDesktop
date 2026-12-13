import { BookOpen, Clock, RefreshCw } from 'lucide-react';
import { useAppStore } from '../../store/useAppStore';
import { BookCard } from '../common/BookCard';

export function HomeView() {
  const homeShelves = useAppStore((s) => s.homeShelves);
  const homeLoading = useAppStore((s) => s.homeLoading);
  const refreshHome = useAppStore((s) => s.refreshHome);
  const setActiveTab = useAppStore((s) => s.setActiveTab);

  const { continueListening, recentlyAdded } = homeShelves;
  const isEmpty = !homeLoading && continueListening.length === 0 && recentlyAdded.length === 0;

  return (
    <div className="p-6 md:p-8 max-w-[1440px] mx-auto space-y-8">
      <div className="flex items-center justify-between">
        <div>
          <h1 className="text-xl font-bold tracking-tight text-primary">Home</h1>
          <p className="text-xs text-muted mt-0.5">
            Pick up right where you left off or explore newly added audiobooks
          </p>
        </div>

        <button
          type="button"
          onClick={() => void refreshHome()}
          disabled={homeLoading}
          className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-xl bg-card border border-border-subtle hover:border-border-strong text-xs font-medium text-secondary hover:text-primary transition-colors"
        >
          <RefreshCw className={`w-3.5 h-3.5 ${homeLoading ? 'animate-spin' : ''}`} />
          <span>Refresh</span>
        </button>
      </div>

      {isEmpty && (
        <div className="rounded-2xl bg-card border border-border-subtle p-10 text-center space-y-3">
          <BookOpen className="w-8 h-8 text-muted mx-auto" />
          <div className="text-sm font-semibold text-primary">
            No audiobooks on your shelves yet
          </div>
          <p className="text-xs text-muted max-w-md mx-auto">
            Browse your full library to start streaming your first audiobook.
          </p>
          <button
            type="button"
            onClick={() => setActiveTab('library')}
            className="mt-2 px-4 py-2 rounded-xl bg-accent hover:bg-accent-hover text-accent-fg text-xs font-semibold transition-colors"
          >
            Browse Library
          </button>
        </div>
      )}

      {continueListening.length > 0 && (
        <section className="space-y-3.5">
          <div className="flex items-center gap-2">
            <Clock className="w-4 h-4 text-accent" />
            <h2 className="text-sm font-semibold tracking-tight text-primary">
              Continue Listening
            </h2>
            <span className="text-xs text-muted tabular-nums">({continueListening.length})</span>
          </div>

          <div className="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 xl:grid-cols-6 gap-4">
            {continueListening.map((book) => (
              <BookCard key={book.id} book={book} />
            ))}
          </div>
        </section>
      )}

      {recentlyAdded.length > 0 && (
        <section className="space-y-3.5">
          <div className="flex items-center justify-between">
            <h2 className="text-sm font-semibold tracking-tight text-primary">Recently Added</h2>
            <button
              type="button"
              onClick={() => setActiveTab('library')}
              className="text-xs font-medium text-accent hover:text-accent-hover transition-colors"
            >
              View all →
            </button>
          </div>

          <div className="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 xl:grid-cols-6 gap-4">
            {recentlyAdded.map((book) => (
              <BookCard key={book.id} book={book} />
            ))}
          </div>
        </section>
      )}
    </div>
  );
}
