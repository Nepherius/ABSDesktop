import { useFocusProgressRefresh } from '../../hooks/useFocusProgressRefresh';
import { useAppStore } from '../../store/useAppStore';
import { PlayerBar } from '../player/PlayerBar';
import { AuthorDetailView, AuthorsView } from '../views/AuthorsView';
import { BookDetailView } from '../views/BookDetailView';
import { HomeView } from '../views/HomeView';
import { LibraryView } from '../views/LibraryView';
import { SeriesDetailView, SeriesView } from '../views/SeriesView';
import { SettingsView } from '../views/SettingsView';
import { Sidebar } from './Sidebar';

export function AppShell() {
  useFocusProgressRefresh();

  const activeTab = useAppStore((s) => s.activeTab);
  const subView = useAppStore((s) => s.subView);

  const renderContent = () => {
    if (subView.kind === 'book') {
      return <BookDetailView itemId={subView.itemId} />;
    }
    if (subView.kind === 'series') {
      return <SeriesDetailView series={subView.series} />;
    }
    if (subView.kind === 'author') {
      return <AuthorDetailView authorId={subView.authorId} />;
    }

    switch (activeTab) {
      case 'home':
        return <HomeView />;
      case 'library':
        return <LibraryView />;
      case 'series':
        return <SeriesView />;
      case 'authors':
        return <AuthorsView />;
      case 'settings':
        return <SettingsView />;
      default:
        return <HomeView />;
    }
  };

  return (
    <div className="h-screen w-full bg-base text-primary flex flex-col overflow-hidden">
      <div className="flex-1 min-h-0 flex overflow-hidden">
        <Sidebar />
        <main className="flex-1 min-w-0 overflow-y-auto bg-base">{renderContent()}</main>
      </div>
      <PlayerBar />
    </div>
  );
}
