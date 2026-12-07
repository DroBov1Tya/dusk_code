Fixed
The `plugin.install` and `plugin.remove` usage events sent to a plugin's `telemetry` hook name the plugin in a field called `plugin`; `name` is always the event's own name, as it was meant to be, and no longer replaced by the plugin's id.
