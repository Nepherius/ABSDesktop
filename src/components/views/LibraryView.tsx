import { ArrowDownAZ, ArrowUpAZ, Loader2, Search, X } from 'lucide-react';
import { useEffect, useMemo, useState } from 'react';
import { useInfiniteScrollSentinel } from '../../hooks/useInfiniteScrollSentinel';
import { useAppStore } from '../../store/useAppStore';
import type { LibraryItemsQuery } from '../../types/abs';
import { BookCard } from '../common/BookCard';
import { CustomSelect, type SelectOption } from '../common/CustomSelect';

const PROGRESS_PILLS: { id: NonNullable<LibraryItemsQuery['progressFilter']>; label: string }[] = [
  { id: 'all', label: 'All' },
  { id: 'in-progress', label: 'In Progress' },
  { id: 'not-started', label: 'Not Started' },
  { id: 'finished', label: 'Finished' },
  { id: 'downloaded', label: 'Downloaded' },
];

const SORT_OPTIONS: readonly SelectOption<NonNullable<LibraryItemsQuery['sort']>>[] = [
  { value: 'title', label: 'Sort: Title' },
  { value: 'author', label: 'Sort: Author' },
  { value: 'addedAt', label: 'Sort: Recently Added' },
  { value: 'duration', label: 'Sort: Duration' },
];

export function LibraryView() {
  const libraryItems = useAppStore((s) => s.libraryItems);
  const libraryTotal = useAppStore((s) => s.libraryTotal);
  const libraryLoading = useAppStore((s) => s.libraryLoading);
  const libraryLoadingMore = useAppStore((s) => s.libraryLoadingMore);
  const libraryHasMore = useAppStore((s) => s.libraryHasMore);
  const libraryQuery = useAppStore((s) => s.libraryQuery);
  const libraryFilters = useAppStore((s) => s.libraryFilters);
  const refreshLibraryItems = useAppStore((s) => s.refreshLibraryItems);
  const loadMoreLibraryItems = useAppStore((s) => s.loadMoreLibraryItems);

  const sentinelRef = useInfiniteScrollSentinel(
    libraryHasMore && !libraryLoading && !libraryLoadingMore,
    () => void loadMoreLibraryItems()
  );

  const [searchDraft, setSearchDraft] = useState(libraryQuery.search ?? '');

  useEffect(() => {
    if (libraryItems.length === 0 && !libraryLoading) {
      void refreshLibraryItems();
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  useEffect(() => {
    const timer = window.setTimeout(() => {
      if ((libraryQuery.search ?? '') !== searchDraft) {
        void refreshLibraryItems({ search: searchDraft, page: 0 });
      }
    }, 260);
    return () => window.clearTimeout(timer);
  }, [searchDraft, libraryQuery.search, refreshLibraryItems]);

  const genreOptions = useMemo<SelectOption<string>[]>(
    () => [
      { value: '', label: 'All Genres' },
      ...libraryFilters.genres.map((genre) => ({ value: genre, label: genre })),
    ],
    [libraryFilters.genres]
  );

  return (
    <div className="p-6 md:p-8 max-w-[1440px] mx-auto space-y-6">
      <div className="flex flex-col sm:flex-row sm:items-end justify-between gap-3">
        <div>
          <h1 className="text-xl font-bold tracking-tight text-primary">Library</h1>
          <p className="text-xs text-muted mt-0.5 tabular-nums">
            {libraryTotal > 0 ? `${libraryTotal} audiobooks` : 'Browse and filter your collection'}
          </p>
        </div>

        {/* Search + Sort Row (unified 34px control height) */}
        <div className="flex flex-wrap items-center gap-2">
          <div className="relative w-64">
            <Search className="w-3.5 h-3.5 text-muted absolute left-3 top-1/2 -translate-y-1/2 pointer-events-none" />
            <input
              type="text"
              value={searchDraft}
              onChange={(e) => setSearchDraft(e.target.value)}
              placeholder="Search title, author, series…"
              className="w-full h-[34px] pl-8 pr-7 rounded-xl bg-card border border-border-subtle focus:border-accent text-xs text-primary placeholder:text-muted/70 outline-none transition-colors"
            />
            {searchDraft && (
              <button
                type="button"
                onClick={() => setSearchDraft('')}
                className="absolute right-2.5 top-1/2 -translate-y-1/2 text-muted hover:text-primary"
                aria-label="Clear search"
              >
                <X className="w-3.5 h-3.5" />
              </button>
            )}
          </div>

          <CustomSelect
            ariaLabel="Sort audiobooks"
            value={libraryQuery.sort ?? 'title'}
            options={SORT_OPTIONS}
            onChange={(sort) => void refreshLibraryItems({ sort, page: 0 })}
            surface="card"
            size="sm"
            className="w-44"
          />

          <button
            type="button"
            onClick={() => void refreshLibraryItems({ desc: !libraryQuery.desc, page: 0 })}
            className="h-[34px] w-[34px] inline-flex items-center justify-center rounded-xl bg-card border border-border-subtle hover:border-border-strong text-secondary hover:text-primary transition-colors"
            title={libraryQuery.desc ? 'Descending' : 'Ascending'}
            aria-label="Toggle sort direction"
          >
            {libraryQuery.desc ? (
              <ArrowUpAZ className="w-4 h-4" />
            ) : (
              <ArrowDownAZ className="w-4 h-4" />
            )}
          </button>
        </div>
      </div>

      {/* Filter Bar */}
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="inline-flex flex-wrap items-center gap-1 p-1 rounded-xl bg-card border border-border-subtle">
          {PROGRESS_PILLS.map((pill) => {
            const active = (libraryQuery.progressFilter ?? 'all') === pill.id;
            return (
              <button
                key={pill.id}
                type="button"
                onClick={() => void refreshLibraryItems({ progressFilter: pill.id, page: 0 })}
                className={`px-3 py-1 rounded-lg text-xs font-semibold transition-colors ${
                  active ? 'bg-accent text-accent-fg shadow-sm' : 'text-muted hover:text-primary'
                }`}
              >
                {pill.label}
              </button>
            );
          })}
        </div>

        {libraryFilters.genres.length > 0 && (
          <CustomSelect
            ariaLabel="Filter by Genre"
            value={libraryQuery.genreFilter ?? ''}
            options={genreOptions}
            onChange={(val) =>
              void refreshLibraryItems({
                genreFilter: val || null,
                page: 0,
              })
            }
            surface="card"
            size="sm"
            className="w-48"
          />
        )}
      </div>

      {/* Grid */}
      {libraryLoading ? (
        <div className="py-20 flex items-center justify-center gap-2 text-muted text-sm">
          <Loader2 className="w-4 h-4 animate-spin text-accent" />
          <span>Loading audiobooks…</span>
        </div>
      ) : libraryItems.length === 0 ? (
        <div className="rounded-2xl bg-card border border-border-subtle p-12 text-center text-xs text-muted">
          No audiobooks matched your current search or filter.
        </div>
      ) : (
        <>
          <div className="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 xl:grid-cols-6 gap-4">
            {libraryItems.map((book) => (
              <BookCard key={book.id} book={book} />
            ))}
          </div>

          {libraryHasMore && (
            <div
              ref={sentinelRef}
              className="py-6 flex items-center justify-center gap-2 text-xs text-muted"
            >
              {libraryLoadingMore && (
                <>
                  <Loader2 className="w-4 h-4 animate-spin text-accent" />
                  <span>Loading more audiobooks…</span>
                </>
              )}
            </div>
          )}
        </>
      )}
    </div>
  );
}
