Fixed
A plugin's `telemetry` hook now runs once a minute with an empty `events` list while the app is idle, so its own send interval and retries no longer stall, and on quit the core waits up to five seconds for the hook to finish so the last batch is sent then and not at the next start.
