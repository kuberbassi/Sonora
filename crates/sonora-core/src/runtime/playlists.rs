use super::*;

impl SonoraCore {
    pub fn list_playlists(&self) -> CoreResult<Vec<PlaylistSummary>> {
        let db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
        Ok(db.list_playlists()?)
    }

    pub fn list_liked(&self) -> CoreResult<Vec<Track>> {
        Ok(self.db.lock().map_err(|_| CoreError::LockPoisoned)?.list_liked()?)
    }

    pub fn playlist_tracks(&self, id: &str) -> CoreResult<Vec<Track>> {
        Ok(self.db.lock().map_err(|_| CoreError::LockPoisoned)?.list_playlist_tracks(id)?)
    }

    pub fn playlist_ids_for_track(&self, track_id: &str) -> CoreResult<Vec<String>> {
        Ok(self
            .db
            .lock()
            .map_err(|_| CoreError::LockPoisoned)?
            .list_playlist_ids_containing_track(track_id)?)
    }

    fn random_local_id(prefix: &str) -> CoreResult<String> {
        use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
        use ring::rand::{SecureRandom, SystemRandom};
        let mut random = [0u8; 16];
        SystemRandom::new()
            .fill(&mut random)
            .map_err(|_| CoreError::InvalidInput("ID generation failed".into()))?;
        Ok(format!("{prefix}-{}", URL_SAFE_NO_PAD.encode(random)))
    }

    pub fn create_local_playlist(&self, name: &str) -> CoreResult<Vec<PlaylistSummary>> {
        let id = Self::random_local_id("pl")?;
        let name = name.trim();
        let mut db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
        db.create_playlist(&id, if name.is_empty() { "New playlist" } else { name })?;
        Ok(db.list_playlists()?)
    }

    pub fn list_playlist_folders(&self) -> CoreResult<Vec<PlaylistFolder>> {
        Ok(self
            .db
            .lock()
            .map_err(|_| CoreError::LockPoisoned)?
            .list_playlist_folders()?)
    }

    pub fn create_playlist_folder(
        &self,
        name: &str,
        parent_id: Option<&str>,
    ) -> CoreResult<Vec<PlaylistFolder>> {
        let id = Self::random_local_id("fld")?;
        let clean = name.trim();
        let db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
        db.create_playlist_folder(
            &id,
            if clean.is_empty() { "New folder" } else { clean },
            parent_id.map(str::trim).filter(|s| !s.is_empty()),
            now_ms(),
        )?;
        Ok(db.list_playlist_folders()?)
    }

    pub fn rename_playlist_folder(&self, id: &str, name: &str) -> CoreResult<Vec<PlaylistFolder>> {
        let db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
        db.rename_playlist_folder(id.trim(), name)?;
        Ok(db.list_playlist_folders()?)
    }

    pub fn delete_playlist_folder(&self, id: &str) -> CoreResult<(Vec<PlaylistFolder>, Vec<PlaylistSummary>)> {
        let mut db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
        db.delete_playlist_folder(id.trim())?;
        Ok((db.list_playlist_folders()?, db.list_playlists()?))
    }

    pub fn reorder_playlist_folders(&self, folder_ids: &[String]) -> CoreResult<Vec<PlaylistFolder>> {
        let mut db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
        db.reorder_playlist_folders(folder_ids)?;
        Ok(db.list_playlist_folders()?)
    }

    pub fn move_playlist_to_folder(
        &self,
        playlist_id: &str,
        folder_id: Option<&str>,
    ) -> CoreResult<Vec<PlaylistSummary>> {
        let db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
        db.move_playlist_to_folder(playlist_id.trim(), folder_id, now_ms())?;
        Ok(db.list_playlists()?)
    }

    pub fn set_playlist_pinned(
        &self,
        playlist_id: &str,
        pinned: bool,
    ) -> CoreResult<Vec<PlaylistSummary>> {
        let db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
        db.set_playlist_pinned(playlist_id.trim(), pinned, now_ms())?;
        Ok(db.list_playlists()?)
    }

    pub fn reorder_playlists(&self, playlist_ids: &[String]) -> CoreResult<Vec<PlaylistSummary>> {
        let mut db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
        db.reorder_playlists(playlist_ids, now_ms())?;
        Ok(db.list_playlists()?)
    }

    pub fn update_playlist_details(
        &self,
        playlist_id: &str,
        name: Option<&str>,
        description: Option<&str>,
        cover_url: Option<&str>,
    ) -> CoreResult<Vec<PlaylistSummary>> {
        let db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
        db.update_playlist_details(playlist_id.trim(), name, description, cover_url, now_ms())?;
        Ok(db.list_playlists()?)
    }

    pub fn reorder_playlist_tracks(
        &self,
        playlist_id: &str,
        from_index: usize,
        to_index: usize,
    ) -> CoreResult<Vec<Track>> {
        let mut db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
        db.reorder_playlist_tracks(playlist_id.trim(), from_index, to_index, now_ms())?;
        Ok(db.list_playlist_tracks(playlist_id.trim())?)
    }

    pub fn add_tracks_to_playlist(
        &self,
        playlist_id: &str,
        tracks: &[Track],
        skip_duplicates: bool,
    ) -> CoreResult<(usize, Vec<PlaylistSummary>)> {
        let mut db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
        let added = db.add_tracks_to_playlist(playlist_id.trim(), tracks, skip_duplicates, now_ms())?;
        Ok((added, db.list_playlists()?))
    }

    pub fn remove_tracks_from_playlist(
        &self,
        playlist_id: &str,
        positions: &[usize],
    ) -> CoreResult<(usize, Vec<Track>)> {
        let mut db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
        let removed = db.remove_tracks_from_playlist(playlist_id.trim(), positions, now_ms())?;
        Ok((removed, db.list_playlist_tracks(playlist_id.trim())?))
    }

    pub fn duplicate_local_playlist(
        &self,
        source_id: &str,
        new_name: Option<&str>,
    ) -> CoreResult<Vec<PlaylistSummary>> {
        let new_id = Self::random_local_id("pl")?;
        let mut db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
        let fallback_name = db
            .list_playlists()?
            .into_iter()
            .find(|p| p.id == source_id.trim())
            .map(|p| format!("{} (Copy)", p.name))
            .unwrap_or_else(|| "Playlist Copy".to_string());
        let label = new_name
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(&fallback_name);
        db.duplicate_playlist(source_id.trim(), &new_id, label, now_ms())?;
        Ok(db.list_playlists()?)
    }

    pub fn rename_local_playlist(&self, id: &str, name: &str) -> CoreResult<Vec<PlaylistSummary>> {
        let name = name.trim();
        let db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
        if !name.is_empty() { db.rename_playlist(id, name)?; }
        Ok(db.list_playlists()?)
    }

    pub fn delete_local_playlist(&self, id: &str) -> CoreResult<Vec<PlaylistSummary>> {
        let mut db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
        db.delete_playlist(id)?;
        Ok(db.list_playlists()?)
    }

    pub fn add_playlist_track(&self, id: &str, track: &Track) -> CoreResult<Vec<PlaylistSummary>> {
        let mut db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
        db.add_to_playlist(id, track)?;
        Ok(db.list_playlists()?)
    }

    pub fn remove_playlist_track(&self, id: &str, position: usize) -> CoreResult<Vec<Track>> {
        let mut db = self.db.lock().map_err(|_| CoreError::LockPoisoned)?;
        db.remove_from_playlist(id, position)?;
        Ok(db.list_playlist_tracks(id)?)
    }

    pub fn project_android_library(&self, projection: &sonora_db::AndroidLibraryProjection) -> CoreResult<()> {
        use std::collections::HashSet;
        let mut ids = HashSet::new();
        let tracks = projection.playlists.iter().try_fold(0usize, |count, p| count.checked_add(p.tracks.len()));
        if projection.likes.len() > 100_000 || projection.playlists.len() > 10_000 || tracks.is_none_or(|n| n > 100_000)
            || projection.playlists.iter().any(|p| p.id.trim().is_empty() || p.name.trim().is_empty() || !ids.insert(&p.id) || p.tracks.iter().any(|t| t.id.trim().is_empty()))
            || projection.likes.iter().any(|l| l.track.id.trim().is_empty() || l.liked_at_ms < 0) {
            return Err(CoreError::InvalidInput("Invalid Android library projection".into()));
        }
        self.db.lock().map_err(|_| CoreError::LockPoisoned)?.project_android_library(projection)?;
        Ok(())
    }
}
