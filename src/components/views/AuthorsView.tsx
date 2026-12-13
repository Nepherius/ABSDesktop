import { ArrowLeft, Loader2, Search, User } from 'lucide-react';
import { useEffect, useMemo, useState } from 'react';
import { buildAuthorImageUrl } from '../../domain/mediaUrls';
import { useAuthorDetailController } from '../../hooks/controllers/useAuthorDetailController';
import { useAppStore } from '../../store/useAppStore';
import { stripHtml } from '../../utils/formatters';
import { BookCard } from '../common/BookCard';

export function AuthorsView() {
  const authorsList = useAppStore((s) => s.authorsList);
  const authorsLoading = useAppStore((s) => s.authorsLoading);
  const refreshAuthors = useAppStore((s) => s.refreshAuthors);
  const openAuthorDetail = useAppStore((s) => s.openAuthorDetail);
  const authorImageBaseUrl = useAppStore((s) => s.authorImageBaseUrl);

  const [search, setSearch] = useState('');

  useEffect(() => {
    if (authorsList.length === 0 && !authorsLoading) {
      void refreshAuthors();
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const filtered = useMemo(() => {
    const q = search.trim().toLowerCase();
    if (!q) return authorsList;
    return authorsList.filter((a) => a.name.toLowerCase().includes(q));
  }, [authorsList, search]);

  return (
    <div className="p-6 md:p-8 max-w-[1440px] mx-auto space-y-6">
      <div className="flex flex-col sm:flex-row sm:items-end justify-between gap-3">
        <div>
          <h1 className="text-xl font-bold tracking-tight text-primary">Authors</h1>
          <p className="text-xs text-muted mt-0.5 tabular-nums">{authorsList.length} authors</p>
        </div>

        <div className="relative w-64">
          <Search className="w-3.5 h-3.5 text-muted absolute left-3 top-1/2 -translate-y-1/2" />
          <input
            type="text"
            value={search}
            onChange={(e) => setSearch(e.target.value)}
            placeholder="Filter authors…"
            className="w-full pl-8 pr-3 py-2 rounded-xl bg-card border border-border-subtle focus:border-accent text-xs text-primary placeholder:text-muted/70 outline-none"
          />
        </div>
      </div>

      {authorsLoading ? (
        <div className="py-20 flex items-center justify-center gap-2 text-muted text-sm">
          <Loader2 className="w-4 h-4 animate-spin text-accent" />
          <span>Loading authors…</span>
        </div>
      ) : filtered.length === 0 ? (
        <div className="rounded-2xl bg-card border border-border-subtle p-12 text-center text-xs text-muted">
          No authors found.
        </div>
      ) : (
        <div className="grid grid-cols-1 sm:grid-cols-2 md:grid-cols-3 lg:grid-cols-4 xl:grid-cols-5 gap-3.5">
          {filtered.map((author) => {
            const imgSrc = buildAuthorImageUrl(authorImageBaseUrl, author.id, author.hasImage);
            return (
              <button
                key={author.id}
                type="button"
                onClick={() => openAuthorDetail(author.id)}
                className="group flex items-center gap-3 p-3 rounded-2xl bg-card border border-border-subtle hover:border-border-strong text-left transition-all"
              >
                {imgSrc ? (
                  <img
                    src={imgSrc}
                    alt={author.name}
                    loading="lazy"
                    decoding="async"
                    className="w-12 h-12 rounded-full object-cover shrink-0 bg-elevated"
                  />
                ) : (
                  <div className="w-12 h-12 rounded-full bg-accent-soft text-accent flex items-center justify-center shrink-0 font-semibold text-sm">
                    {author.name.slice(0, 1).toUpperCase() || <User className="w-4 h-4" />}
                  </div>
                )}

                <div className="min-w-0 flex-1">
                  <div className="text-sm font-semibold text-primary group-hover:text-accent truncate transition-colors">
                    {author.name}
                  </div>
                  <div className="text-xs text-muted tabular-nums mt-0.5">
                    {author.numBooks} {author.numBooks === 1 ? 'book' : 'books'}
                  </div>
                </div>
              </button>
            );
          })}
        </div>
      )}
    </div>
  );
}

export function AuthorDetailView({ authorId }: { authorId: string }) {
  const clearSubView = useAppStore((s) => s.clearSubView);
  const openSeriesDetail = useAppStore((s) => s.openSeriesDetail);
  const authorImageBaseUrl = useAppStore((s) => s.authorImageBaseUrl);

  const { detail, loading, error } = useAuthorDetailController(authorId);

  if (loading) {
    return (
      <div className="p-8 py-24 flex items-center justify-center gap-2 text-muted text-sm">
        <Loader2 className="w-4 h-4 animate-spin text-accent" />
        <span>Loading author…</span>
      </div>
    );
  }

  if (error || !detail) {
    return (
      <div className="p-8 space-y-4">
        <button
          type="button"
          onClick={clearSubView}
          className="inline-flex items-center gap-1.5 text-xs font-semibold text-muted hover:text-primary"
        >
          <ArrowLeft className="w-3.5 h-3.5" />
          <span>Back</span>
        </button>
        <div className="rounded-2xl bg-card border border-border-subtle p-8 text-xs text-red-400">
          {error ?? 'Author not found'}
        </div>
      </div>
    );
  }

  const imgSrc = buildAuthorImageUrl(authorImageBaseUrl, detail.id, detail.hasImage);
  const bio = stripHtml(detail.description);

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

      <div className="rounded-2xl bg-card border border-border-subtle p-6 flex flex-col sm:flex-row items-start gap-5">
        {imgSrc ? (
          <img
            src={imgSrc}
            alt={detail.name}
            className="w-20 h-20 rounded-full object-cover shrink-0 bg-elevated"
          />
        ) : (
          <div className="w-20 h-20 rounded-full bg-accent-soft text-accent flex items-center justify-center shrink-0 font-bold text-2xl">
            {detail.name.slice(0, 1).toUpperCase()}
          </div>
        )}

        <div className="min-w-0 space-y-1.5">
          <div className="text-xs font-semibold uppercase tracking-wider text-accent">Author</div>
          <h1 className="text-2xl font-bold tracking-tight text-primary">{detail.name}</h1>
          <div className="text-xs text-muted tabular-nums">
            {detail.books.length} {detail.books.length === 1 ? 'Audiobook' : 'Audiobooks'}
          </div>
          {bio && (
            <p className="text-xs text-secondary leading-relaxed pt-1 max-w-3xl whitespace-pre-line">
              {bio}
            </p>
          )}
        </div>
      </div>

      {detail.series.length > 0 && (
        <section className="space-y-3">
          <h2 className="text-sm font-semibold text-primary">Series by {detail.name}</h2>
          <div className="flex flex-wrap gap-2">
            {detail.series.map((s) => (
              <button
                key={s.id}
                type="button"
                onClick={() => openSeriesDetail(s)}
                className="px-3.5 py-2 rounded-xl bg-card border border-border-subtle hover:border-accent text-xs font-semibold text-primary transition-colors"
              >
                {s.name} ({s.books.length})
              </button>
            ))}
          </div>
        </section>
      )}

      <section className="space-y-3">
        <h2 className="text-sm font-semibold text-primary">Audiobooks</h2>
        <div className="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 xl:grid-cols-6 gap-4">
          {detail.books.map((book) => (
            <BookCard key={book.id} book={book} />
          ))}
        </div>
      </section>
    </div>
  );
}
