use crate::abs_client::{AudioTrack, Chapter};

/// Maps a global audiobook position (in seconds) to `(track_index, track_local_offset_sec)`.
pub fn map_global_to_track(tracks: &[AudioTrack], global_sec: f64) -> (usize, f64) {
    if tracks.is_empty() {
        return (0, global_sec.max(0.0));
    }

    let clamped = global_sec.max(0.0);
    for (idx, track) in tracks.iter().enumerate() {
        let track_start = track.start_offset;
        let track_end = track_start + track.duration;
        // Include positions strictly before track_end (with tiny epsilon tolerance)
        if clamped < track_end - 0.001 || idx + 1 == tracks.len() {
            let local_offset = (clamped - track_start).clamp(0.0, track.duration.max(0.0));
            return (idx, local_offset);
        }
    }

    let last_idx = tracks.len() - 1;
    let last = &tracks[last_idx];
    (last_idx, last.duration.max(0.0))
}

/// Maps a `(track_index, track_local_offset_sec)` pair back to global audiobook seconds.
pub fn map_track_to_global(tracks: &[AudioTrack], track_index: usize, track_pos: f64) -> f64 {
    let Some(track) = tracks.get(track_index) else {
        return track_pos.max(0.0);
    };
    (track.start_offset + track_pos.max(0.0)).max(0.0)
}

/// Finds the active chapter at `global_sec`, returning `(chapter_index, &Chapter)`.
pub fn find_current_chapter(chapters: &[Chapter], global_sec: f64) -> Option<(usize, &Chapter)> {
    if chapters.is_empty() {
        return None;
    }
    let pos = global_sec.max(0.0);
    for (idx, ch) in chapters.iter().enumerate() {
        if pos >= ch.start && (pos < ch.end || idx + 1 == chapters.len()) {
            return Some((idx, ch));
        }
    }
    chapters.first().map(|c| (0, c))
}

/// Standard audiobook Prev Chapter behavior:
/// - If more than 5 seconds into the current chapter, jumps to the start of the current chapter.
/// - Otherwise jumps to the start of the previous chapter (or 0.0).
pub fn resolve_prev_chapter_target(chapters: &[Chapter], global_sec: f64) -> f64 {
    let Some((idx, current)) = find_current_chapter(chapters, global_sec) else {
        return 0.0;
    };
    if global_sec - current.start > 5.0 {
        current.start.max(0.0)
    } else if idx > 0 {
        chapters[idx - 1].start.max(0.0)
    } else {
        0.0
    }
}

/// Returns the start timestamp of the next chapter, if one exists after the current chapter.
pub fn resolve_next_chapter_target(chapters: &[Chapter], global_sec: f64) -> Option<f64> {
    let (idx, _) = find_current_chapter(chapters, global_sec)?;
    chapters.get(idx + 1).map(|ch| ch.start.max(0.0))
}

/// Calculates smart-rewind seconds based on how long playback was paused.
/// - `configured_sec == 0` -> disabled (`0.0`)
/// - paused < 30s -> `0.0` (no rewind on quick pause/unpause)
/// - paused 30s..5m -> ~60% of configured rewind (min 2s)
/// - paused >= 5m -> full configured rewind (`3s`, `5s`, `10s`, etc.)
pub fn compute_smart_rewind(paused_duration_secs: u64, configured_sec: u32) -> f64 {
    if configured_sec == 0 || paused_duration_secs < 30 {
        return 0.0;
    }
    if paused_duration_secs < 300 {
        ((configured_sec as f64) * 0.6)
            .round()
            .clamp(2.0, configured_sec as f64)
    } else {
        configured_sec as f64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_tracks() -> Vec<AudioTrack> {
        vec![
            AudioTrack {
                index: 0,
                start_offset: 0.0,
                duration: 1000.0,
                title: "Part 1".to_string(),
                content_url: "/s/1.mp3".to_string(),
                mime_type: "audio/mpeg".to_string(),
            },
            AudioTrack {
                index: 1,
                start_offset: 1000.0,
                duration: 1500.0,
                title: "Part 2".to_string(),
                content_url: "/s/2.mp3".to_string(),
                mime_type: "audio/mpeg".to_string(),
            },
            AudioTrack {
                index: 2,
                start_offset: 2500.0,
                duration: 800.0,
                title: "Part 3".to_string(),
                content_url: "/s/3.mp3".to_string(),
                mime_type: "audio/mpeg".to_string(),
            },
        ]
    }

    fn sample_chapters() -> Vec<Chapter> {
        vec![
            Chapter {
                id: 0,
                start: 0.0,
                end: 600.0,
                title: "Prologue".to_string(),
            },
            Chapter {
                id: 1,
                start: 600.0,
                end: 1800.0,
                title: "Chapter 1".to_string(),
            },
            Chapter {
                id: 2,
                start: 1800.0,
                end: 3300.0,
                title: "Chapter 2".to_string(),
            },
        ]
    }

    #[test]
    fn maps_global_to_track_and_back_across_boundaries() {
        let tracks = sample_tracks();

        assert_eq!(map_global_to_track(&tracks, 0.0), (0, 0.0));
        assert_eq!(map_global_to_track(&tracks, 450.5), (0, 450.5));
        assert_eq!(map_global_to_track(&tracks, 1000.0), (1, 0.0));
        assert_eq!(map_global_to_track(&tracks, 2499.0), (1, 1499.0));
        assert_eq!(map_global_to_track(&tracks, 2500.0), (2, 0.0));
        assert_eq!(map_global_to_track(&tracks, 9999.0), (2, 800.0));

        assert!((map_track_to_global(&tracks, 1, 320.25) - 1320.25).abs() < 1e-6);
        assert!((map_track_to_global(&tracks, 2, 100.0) - 2600.0).abs() < 1e-6);
    }

    #[test]
    fn chapter_lookup_and_prev_next_threshold_work() {
        let chapters = sample_chapters();

        let (idx, ch) = find_current_chapter(&chapters, 602.0).unwrap();
        assert_eq!(idx, 1);
        assert_eq!(ch.title, "Chapter 1");

        // Within first 5s of Chapter 1 -> jumps back to Prologue (0.0)
        assert!((resolve_prev_chapter_target(&chapters, 603.0) - 0.0).abs() < 1e-6);

        // More than 5s into Chapter 1 -> restarts Chapter 1 (600.0)
        assert!((resolve_prev_chapter_target(&chapters, 612.0) - 600.0).abs() < 1e-6);

        // Next chapter from Chapter 1 -> Chapter 2 (1800.0)
        assert_eq!(resolve_next_chapter_target(&chapters, 612.0), Some(1800.0));
        assert_eq!(resolve_next_chapter_target(&chapters, 2000.0), None);
    }

    #[test]
    fn smart_rewind_scales_with_pause_duration() {
        assert_eq!(compute_smart_rewind(120, 0), 0.0);
        assert_eq!(compute_smart_rewind(10, 10), 0.0);
        assert_eq!(compute_smart_rewind(60, 10), 6.0);
        assert_eq!(compute_smart_rewind(600, 10), 10.0);
    }
}
