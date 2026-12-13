use crate::error::AppResult;
use crate::player::{PlaybackSnapshot, SleepTimerSpec};
use crate::AppContext;
use tauri::State;

#[tauri::command]
pub fn player_get_snapshot(ctx: State<'_, AppContext>) -> PlaybackSnapshot {
    ctx.player.snapshot()
}

#[tauri::command]
pub async fn player_play_item(
    item_id: String,
    start_time: Option<f64>,
    ctx: State<'_, AppContext>,
) -> AppResult<PlaybackSnapshot> {
    Ok(ctx.player.play_item(item_id, start_time).await?)
}

#[tauri::command]
pub fn player_toggle_play_pause(ctx: State<'_, AppContext>) {
    ctx.player.toggle_play_pause();
}

#[tauri::command]
pub fn player_play(ctx: State<'_, AppContext>) {
    ctx.player.play();
}

/// Flushes and closes the active ABS session and stops libmpv before the updater restarts
/// the app, so no listening progress is lost and the server session is not left open.
#[tauri::command]
pub async fn player_prepare_for_relaunch(ctx: State<'_, AppContext>) -> AppResult<()> {
    ctx.player.shutdown().await;
    Ok(())
}

#[tauri::command]
pub fn player_pause(ctx: State<'_, AppContext>) {
    ctx.player.pause();
}

#[tauri::command]
pub fn player_seek(position_sec: f64, ctx: State<'_, AppContext>) {
    ctx.player.seek_global(position_sec);
}

#[tauri::command]
pub fn player_skip(delta_sec: f64, ctx: State<'_, AppContext>) {
    ctx.player.skip_relative(delta_sec);
}

#[tauri::command]
pub fn player_skip_backward(ctx: State<'_, AppContext>) {
    ctx.player.skip_backward_configured();
}

#[tauri::command]
pub fn player_skip_forward(ctx: State<'_, AppContext>) {
    ctx.player.skip_forward_configured();
}

#[tauri::command]
pub fn player_next_chapter(ctx: State<'_, AppContext>) {
    ctx.player.next_chapter();
}

#[tauri::command]
pub fn player_prev_chapter(ctx: State<'_, AppContext>) {
    ctx.player.prev_chapter();
}

#[tauri::command]
pub fn player_jump_to_chapter(chapter_index: usize, ctx: State<'_, AppContext>) {
    ctx.player.jump_to_chapter(chapter_index);
}

#[tauri::command]
pub fn player_set_speed(speed: f64, ctx: State<'_, AppContext>) {
    ctx.player.set_speed(speed);
}

#[tauri::command]
pub fn player_set_volume(volume: f64, ctx: State<'_, AppContext>) {
    ctx.player.set_volume(volume);
}

#[tauri::command]
pub fn player_set_muted(muted: bool, ctx: State<'_, AppContext>) {
    ctx.player.set_muted(muted);
}

#[tauri::command]
pub fn player_set_sleep_timer(spec: SleepTimerSpec, ctx: State<'_, AppContext>) {
    ctx.player.set_sleep_timer(spec);
}
