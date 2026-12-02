ALTER TABLE emby_server ADD COLUMN server_type TEXT NOT NULL DEFAULT 'Emby';
ALTER TABLE emby_server ADD COLUMN auto_hide_playback_history BOOLEAN NOT NULL DEFAULT FALSE;
