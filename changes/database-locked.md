Fixed
The terminal and the desktop app open at the same time no longer fail with "database is locked": the session database is in WAL mode, every write takes its turn and waits up to ten seconds for the other app instead of failing at once, and two apps started together no longer race to set the database up.
