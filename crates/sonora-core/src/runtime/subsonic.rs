use super::*;

impl SonoraCore {
    pub async fn subsonic_connect(
        &self,
        address: &str,
        user: &str,
        password: &str,
    ) -> CoreResult<SubsonicStatus> {
        if address.trim().is_empty() || user.trim().is_empty() {
            return Err(CoreError::InvalidInput(
                "Subsonic server URL and username are required".into(),
            ));
        }
        let cfg = self.ytm.subsonic_connect(address, user, password).await?;
        let status = SubsonicStatus::from_config(&cfg);
        let db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
        db.save_subsonic_server(&cfg)?;
        Ok(status)
    }

    pub fn subsonic_disconnect(&self) -> CoreResult<SubsonicStatus> {
        let db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
        db.clear_subsonic_server()?;
        Ok(SubsonicStatus::disconnected())
    }

    pub fn subsonic_status(&self) -> CoreResult<SubsonicStatus> {
        Ok(match self.subsonic_config()? {
            Some(cfg) => SubsonicStatus::from_config(&cfg),
            None => SubsonicStatus::disconnected(),
        })
    }

    pub async fn subsonic_search(&self, query: &str) -> CoreResult<SubsonicSearchResults> {
        let cfg = self.subsonic_cfg()?;
        Ok(self.ytm.subsonic_search(&cfg, query.trim()).await?)
    }

    pub async fn subsonic_albums(
        &self,
        list_type: &str,
        size: usize,
    ) -> CoreResult<Vec<SubsonicAlbum>> {
        let cfg = self.subsonic_cfg()?;
        let kind = if list_type.trim().is_empty() {
            "newest"
        } else {
            list_type.trim()
        };
        Ok(self
            .ytm
            .subsonic_albums(&cfg, kind, size.clamp(1, 200))
            .await?)
    }

    pub async fn subsonic_album(&self, album_id: &str) -> CoreResult<SubsonicAlbumPage> {
        let cfg = self.subsonic_cfg()?;
        let (album, songs) = self.ytm.subsonic_album(&cfg, album_id.trim()).await?;
        Ok(SubsonicAlbumPage { album, songs })
    }

    pub async fn subsonic_artists(&self) -> CoreResult<Vec<SubsonicArtist>> {
        let cfg = self.subsonic_cfg()?;
        Ok(self.ytm.subsonic_artists(&cfg).await?)
    }

    pub async fn subsonic_artist(&self, id: &str) -> CoreResult<SubsonicArtistPage> {
        let cfg = self.subsonic_cfg()?;
        let (artist, albums) = self.ytm.subsonic_artist(&cfg, id.trim()).await?;
        Ok(SubsonicArtistPage { artist, albums })
    }

    pub async fn subsonic_playlist(&self, id: &str) -> CoreResult<SubsonicPlaylistPage> {
        let cfg = self.subsonic_cfg()?;
        let (playlist, songs) = self.ytm.subsonic_playlist(&cfg, id.trim()).await?;
        Ok(SubsonicPlaylistPage { playlist, songs })
    }

    pub async fn subsonic_random_songs(&self, size: usize) -> CoreResult<Vec<Track>> {
        let cfg = self.subsonic_cfg()?;
        Ok(self.ytm.subsonic_random_songs(&cfg, size.clamp(1, 500)).await?)
    }

    pub async fn subsonic_playlists(&self) -> CoreResult<Vec<SubsonicPlaylist>> {
        let cfg = self.subsonic_cfg()?;
        Ok(self.ytm.subsonic_playlists(&cfg).await?)
    }

    pub fn subsonic_stream_url(&self, song_id: &str) -> CoreResult<String> {
        let cfg = self.subsonic_cfg()?;
        Ok(subsonic_track_stream_url(&cfg, song_id.trim())?)
    }

    pub fn subsonic_resolve_cover_url(&self, cover_ref: &str, size: u32) -> CoreResult<String> {
        let cfg = self.subsonic_cfg()?;
        Ok(subsonic_cover_url(&cfg, cover_ref.trim(), size.clamp(64, 1600))?)
    }

    pub async fn subsonic_scrobble(
        &self,
        song_id: &str,
        time_ms: i64,
        submission: bool,
    ) -> CoreResult<()> {
        let cfg = self.subsonic_cfg()?;
        Ok(self
            .ytm
            .subsonic_scrobble(&cfg, song_id.trim(), time_ms, submission)
            .await?)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubsonicStatus {
    pub connected: bool,
    pub url: Option<String>,
    pub user: Option<String>,
    pub server_type: Option<String>,
}

impl SubsonicStatus {
    pub(super) fn from_config(cfg: &SubsonicServerConfig) -> Self {
        Self {
            connected: true,
            url: Some(cfg.url.clone()),
            user: Some(cfg.user.clone()),
            server_type: cfg.server_type.clone(),
        }
    }

    pub(super) fn disconnected() -> Self {
        Self {
            connected: false,
            url: None,
            user: None,
            server_type: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubsonicAlbumPage {
    pub album: SubsonicAlbum,
    pub songs: Vec<Track>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubsonicArtistPage {
    pub artist: SubsonicArtist,
    pub albums: Vec<SubsonicAlbum>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubsonicPlaylistPage {
    pub playlist: SubsonicPlaylist,
    pub songs: Vec<Track>,
}
