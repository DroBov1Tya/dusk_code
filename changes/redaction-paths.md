Fixed
Lines forwarded from team members lost file paths ("Created `<redacted>.txt`") when a folder in the path looked like a key. A path is now read one segment at a time: its separators and file name stay, a UUID, hash or lower-case id that names a folder is kept, and only a segment that is itself a key is replaced; a key next to a path is still removed.
