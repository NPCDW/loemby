ALTER TABLE emby_server ADD COLUMN server_type TEXT CHECK (server_type IN ('Emby', 'Jellyfin', 'Jellyfin12'));
