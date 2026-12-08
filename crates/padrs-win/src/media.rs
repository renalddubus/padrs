//! « Lecture en cours » via les sessions média système de Windows (WinRT).
use anyhow::{anyhow, Result};
use windows::Media::Control::{GlobalSystemMediaTransportControlsSessionManager, GlobalSystemMediaTransportControlsSessionPlaybackStatus};
use windows::Storage::Streams::DataReader;

#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct NowPlaying {
    pub title: String,
    pub artist: String,
    pub app: String,
    pub playing: bool,
    pub pos: f64,
    pub dur: f64,
}

/// Octets de la pochette courante (PNG/JPEG), s'il y en a une.
pub struct Cover(pub Vec<u8>);

fn friendly_app(id: &str) -> String {
    let l = id.to_lowercase();
    let name = if l.contains("spotify") {
        "Spotify"
    } else if l.contains("chrome") {
        "Chrome"
    } else if l.contains("msedge") {
        "Edge"
    } else if l.contains("firefox") {
        "Firefox"
    } else if l.contains("zunemusic") || l.contains("media.player") {
        "Lecteur multimédia"
    } else if l.contains("vlc") {
        "VLC"
    } else {
        return id.trim_end_matches(".exe").rsplit(['!', '\\', '.']).next().unwrap_or(id).to_string();
    };
    name.to_string()
}

const EPOCH_1601_TO_UNIX_TICKS: i64 = 116_444_736_000_000_000;

pub fn now_playing(with_cover: bool) -> Result<Option<(NowPlaying, Option<Cover>)>> {
    crate::com();
    let mgr = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()?.join()?;
    let session = match mgr.GetCurrentSession() {
        Ok(s) => s,
        Err(_) => return Ok(None),
    };
    let props = session.TryGetMediaPropertiesAsync()?.join()?;
    let timeline = session.GetTimelineProperties()?;
    let status = session.GetPlaybackInfo()?.PlaybackStatus()?;
    let playing = status == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing;
    let start = timeline.StartTime()?.duration as f64 / 1e7;
    let end = timeline.EndTime()?.duration as f64 / 1e7;
    let mut pos = timeline.Position()?.duration as f64 / 1e7 - start;
    if playing {
        // La position est datée : on avance de l'écart écoulé depuis la dernière mise à jour.
        let updated = timeline.LastUpdatedTime()?.universal_time;
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as i64 / 100).unwrap_or(0) + EPOCH_1601_TO_UNIX_TICKS;
        let elapsed = (now - updated) as f64 / 1e7;
        if (0.0..3600.0).contains(&elapsed) {
            pos += elapsed;
        }
    }
    let dur = (end - start).max(0.0);
    if dur > 0.0 && pos > dur {
        pos = dur;
    }
    let np = NowPlaying {
        title: props.Title()?.to_string_lossy(),
        artist: props.Artist()?.to_string_lossy(),
        app: friendly_app(&session.SourceAppUserModelId()?.to_string_lossy()),
        playing,
        pos: pos.max(0.0),
        dur,
    };
    let cover = if with_cover { read_cover(&props).ok().flatten() } else { None };
    Ok(Some((np, cover)))
}

fn read_cover(props: &windows::Media::Control::GlobalSystemMediaTransportControlsSessionMediaProperties) -> Result<Option<Cover>> {
    let thumb = match props.Thumbnail() {
        Ok(t) => t,
        Err(_) => return Ok(None),
    };
    let stream = thumb.OpenReadAsync()?.join()?;
    let size = stream.Size()? as u32;
    if size == 0 || size > 8_000_000 {
        return Err(anyhow!("pochette absente ou trop grande"));
    }
    let reader = DataReader::CreateDataReader(&stream)?;
    reader.LoadAsync(size)?.join()?;
    let mut buf = vec![0u8; size as usize];
    reader.ReadBytes(&mut buf)?;
    Ok(Some(Cover(buf)))
}

