use crate::abs_client::{
    AuthorDetail, AuthorSummary, BookDetail, HomeShelvesResponse, LibraryFilterData,
    LibraryItemsQuery, LibraryItemsResponse, LibrarySummary, SeriesSummary,
};
use crate::auth::AbsBookmark;
use crate::error::AppResult;
use crate::AppContext;
use tauri::State;

#[tauri::command]
pub async fn abs_get_libraries(ctx: State<'_, AppContext>) -> AppResult<Vec<LibrarySummary>> {
    Ok(ctx.client.get_libraries().await?)
}

#[tauri::command]
pub async fn abs_get_home_shelves(
    library_id: String,
    ctx: State<'_, AppContext>,
) -> AppResult<HomeShelvesResponse> {
    Ok(ctx.client.get_home_shelves(&library_id).await?)
}

#[tauri::command]
pub async fn abs_get_library_items(
    library_id: String,
    query: LibraryItemsQuery,
    ctx: State<'_, AppContext>,
) -> AppResult<LibraryItemsResponse> {
    if query.progress_filter.as_deref() == Some("downloaded") {
        let downloads = ctx.downloads.list_downloads(Some(&library_id))?;
        let search_q = query
            .search
            .as_deref()
            .map(|s| s.trim().to_lowercase())
            .filter(|s| !s.is_empty());
        let genre_q = query
            .genre_filter
            .as_deref()
            .filter(|g| !g.is_empty() && *g != "all");

        let results: Vec<_> = downloads
            .into_iter()
            .map(|d| d.summary)
            .filter(|b| {
                if let Some(ref sq) = search_q {
                    if !b.title.to_lowercase().contains(sq)
                        && !b.author_name.to_lowercase().contains(sq)
                    {
                        return false;
                    }
                }
                if let Some(gq) = genre_q {
                    if !b.genres.iter().any(|g| g.eq_ignore_ascii_case(gq)) {
                        return false;
                    }
                }
                true
            })
            .collect();

        let total = results.len();
        return Ok(LibraryItemsResponse {
            results,
            total,
            page: 0,
            limit: query.limit,
        });
    }

    Ok(ctx.client.get_library_items(&library_id, &query).await?)
}

#[tauri::command]
pub async fn abs_get_library_filters(
    library_id: String,
    ctx: State<'_, AppContext>,
) -> AppResult<LibraryFilterData> {
    Ok(ctx.client.get_library_filters(&library_id).await?)
}

#[tauri::command]
pub async fn abs_get_series(
    library_id: String,
    ctx: State<'_, AppContext>,
) -> AppResult<Vec<SeriesSummary>> {
    Ok(ctx.client.get_series_list(&library_id).await?)
}

#[tauri::command]
pub async fn abs_get_authors(
    library_id: String,
    ctx: State<'_, AppContext>,
) -> AppResult<Vec<AuthorSummary>> {
    Ok(ctx.client.get_authors_list(&library_id).await?)
}

#[tauri::command]
pub async fn abs_get_author_detail(
    author_id: String,
    ctx: State<'_, AppContext>,
) -> AppResult<AuthorDetail> {
    Ok(ctx.client.get_author_detail(&author_id).await?)
}

#[tauri::command]
pub async fn abs_get_item_detail(
    item_id: String,
    ctx: State<'_, AppContext>,
) -> AppResult<BookDetail> {
    match ctx.client.get_item_detail(&item_id).await {
        Ok(detail) => Ok(detail),
        Err(err) => {
            if let Some(cached) = ctx.downloads.cached_detail(&item_id) {
                Ok(cached)
            } else {
                Err(err.into())
            }
        }
    }
}

#[tauri::command]
pub async fn abs_create_bookmark(
    item_id: String,
    time: f64,
    title: String,
    ctx: State<'_, AppContext>,
) -> AppResult<AbsBookmark> {
    Ok(ctx.client.create_bookmark(&item_id, time, &title).await?)
}

#[tauri::command]
pub async fn abs_update_bookmark(
    item_id: String,
    time: f64,
    title: String,
    ctx: State<'_, AppContext>,
) -> AppResult<AbsBookmark> {
    Ok(ctx.client.update_bookmark(&item_id, time, &title).await?)
}

#[tauri::command]
pub async fn abs_delete_bookmark(
    item_id: String,
    time: f64,
    ctx: State<'_, AppContext>,
) -> AppResult<()> {
    Ok(ctx.client.delete_bookmark(&item_id, time).await?)
}

#[tauri::command]
pub async fn abs_set_item_finished(
    item_id: String,
    is_finished: bool,
    current_time: f64,
    duration: f64,
    ctx: State<'_, AppContext>,
) -> AppResult<()> {
    Ok(ctx
        .client
        .update_media_progress(&item_id, is_finished, current_time, duration)
        .await?)
}
