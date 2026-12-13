import { ArrowLeft, Layers, Loader2, Search } from 'lucide-react';
import { useEffect, useMemo, useState } from 'react';
import { useAppStore } from '../../store/useAppStore';
import type { SeriesSummary } from '../../types/abs';
import { formatDurationHuman, stripHtml } from '../../utils/formatters';
import { BookCard } from '../common/BookCard';
import { CoverImage } from '../common/CoverImage';

export function SeriesView() {
  const seriesList = useAppStore((s) => s.seriesList);
  const seriesLoading = useAppStore((s) => s.seriesLoading);
  const refreshSeries = useAppStore((s) => s.refreshSeries);
  const openSeriesDetail = useAppStore((s) => s.openSeriesDetail);
  const coverUrlFor = useAppStore((s) => s.coverUrlFor);

  const [search, setSearch] = useState('');

  useEffect(() => {
    if (seriesList.length === 0 && !seriesLoading) {
      void refreshSeries();
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const filtered = useMemo(() => {
    const q = search.trim().toLowerCase();
    if (!q) return seriesList;
    return seriesList.filter(
      (s) =>
        s.name.toLowerCase().includes(q) ||
        s.books.some(
          (b) => b.title.toLowerCase().includes(q) || b.authorName.toLowerCase().includes(q)
        )
    );
  }, [seriesList, search]);

  return (
    <div className="p-6 md:p-8 max-w-[1440px] mx-auto space-y-6">
      <div className="flex flex-col sm:flex-row sm:items-end justify-between gap-3">
        <div>
          <h1 className="text-xl font-bold tracking-tight text-primary">Series</h1>
          <p className="text-xs text-muted mt-0.5 tabular-nums">
            {seriesList.length} audiobook series
          </p>
        </div>

        <div className="relative w-64">
          <Search className="w-3.5 h-3.5 text-muted absolute left-3 top-1/2 -translate-y-1/2" />
          <input
            type="text"
            value={search}
            onChange={(e) => setSearch(e.target.value)}
            placeholder="Filter series…"
            className="w-full pl-8 pr-3 py-2 rounded-xl bg-card border border-border-subtle focus:border-accent text-xs text-primary placeholder:text-muted/70 outline-none"
          />
        </div>
      </div>

      {seriesLoading ? (
        <div className="py-20 flex items-center justify-center gap-2 text-muted text-sm">
          <Loader2 className="w-4 h-4 animate-spin text-accent" />
          <span>Loading series…</span>
        </div>
      ) : filtered.length === 0 ? (
        <div className="rounded-2xl bg-card border border-border-subtle p-12 text-center text-xs text-muted">
          No series found in this library.
        </div>
      ) : (
        <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4 gap-4">
          {filtered.map((series) => {
            const previewBooks = series.books.slice(0, 3);
            const finishedCount = series.books.filter((b) => b.isFinished).length;
            return (
              <button
                key={series.id}
                type="button"
                onClick={() => openSeriesDetail(series)}
                className="group flex items-center gap-3.5 p-3.5 rounded-2xl bg-card border border-border-subtle hover:border-border-strong text-left transition-all shadow-sm hover:shadow-md"
              >
                <div className="relative w-20 h-20 shrink-0">
                  {previewBooks.length > 0 ? (
                    previewBooks.map((b, idx) => (
                      <div
                        key={b.id}
                        className="absolute inset-y-0 rounded-lg overflow-hidden border border-border-subtle shadow"
                        style={{
                          width: '68px',
                          left: `${idx * 6}px`,
                          zIndex: 10 - idx,
                          transform: `scale(${1 - idx * 0.05})`,
                        }}
                      >
                        <CoverImage
                          src={coverUrlFor(b.id, b.hasCover, 240)}
                          title={b.title}
                          compact
                          className="w-full h-full"
                        />
                      </div>
                    ))
                  ) : (
                    <div className="w-20 h-20 rounded-xl bg-elevated flex items-center justify-center text-muted">
                      <Layers className="w-6 h-6" />
                    </div>
                  )}
                </div>

                <div className="min-w-0 flex-1">
                  <h3 className="text-sm font-semibold text-primary group-hover:text-accent truncate transition-colors">
                    {series.name}
                  </h3>
                  <p className="text-xs text-muted truncate mt-0.5">
                    {series.books[0]?.authorName ?? 'Audiobook Series'}
                  </p>
                  <div className="mt-2 flex items-center gap-2 text-[11px] text-secondary tabular-nums">
                    <span>
                      {series.books.length} {series.books.length === 1 ? 'book' : 'books'}
                    </span>
                    <span className="text-muted">·</span>
                    <span>{formatDurationHuman(series.totalDuration)}</span>
                  </div>
                  {finishedCount > 0 && (
                    <div className="mt-1 text-[11px] text-emerald-500 font-medium tabular-nums">
                      {finishedCount}/{series.books.length} finished
                    </div>
                  )}
                </div>
              </button>
            );
          })}
        </div>
      )}
    </div>
  );
}

export function SeriesDetailView({ series }: { series: SeriesSummary }) {
  const clearSubView = useAppStore((s) => s.clearSubView);
  const cleanDescription = stripHtml(series.description);

  return (
    <div className="p-6 md:p-8 max-w-[1440px] mx-auto space-y-6">
      <button
        type="button"
        onClick={clearSubView}
        className="inline-flex items-center gap-1.5 text-xs font-semibold text-muted hover:text-primary transition-colors"
      >
        <ArrowLeft className="w-3.5 h-3.5" />
        <span>Back</span>
      </button>

      <div className="rounded-2xl bg-card border border-border-subtle p-6 space-y-2">
        <div className="text-xs font-semibold uppercase tracking-wider text-accent">Series</div>
        <h1 className="text-2xl font-bold tracking-tight text-primary">{series.name}</h1>
        <div className="flex items-center gap-2 text-xs text-muted tabular-nums">
          <span>
            {series.books.length} {series.books.length === 1 ? 'Audiobook' : 'Audiobooks'}
          </span>
          <span>·</span>
          <span>Total length {formatDurationHuman(series.totalDuration)}</span>
        </div>
        {cleanDescription && (
          <p className="text-xs text-secondary leading-relaxed pt-2 max-w-3xl whitespace-pre-line">
            {cleanDescription}
          </p>
        )}
      </div>

      <div className="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 xl:grid-cols-6 gap-4">
        {series.books.map((book) => (
          <BookCard key={book.id} book={book} showSequence />
        ))}
      </div>
    </div>
  );
}
