use crate::downloads::DownloadedBookInfo;
use crate::error::AppResult;
use crate::AppContext;
use tauri::{AppHandle, State};

#[tauri::command]
pub fn downloads_get_ids(ctx: State<'_, AppContext>) -> AppResult<Vec<String>> {
    ctx.downloads.list_downloaded_ids()
}

#[tauri::command]
pub fn downloads_list(
    library_id: Option<String>,
    ctx: State<'_, AppContext>,
) -> AppResult<Vec<DownloadedBookInfo>> {
    ctx.downloads.list_downloads(library_id.as_deref())
}

#[tauri::command]
pub async fn downloads_start(
    item_id: String,
    app_handle: AppHandle,
    ctx: State<'_, AppContext>,
) -> AppResult<DownloadedBookInfo> {
    ctx.downloads.download_book(app_handle, item_id).await
}

#[tauri::command]
pub async fn downloads_remove(item_id: String, ctx: State<'_, AppContext>) -> AppResult<()> {
    ctx.downloads.remove_download(&item_id).await
}
