Fixed
A model call that keeps thinking without answering no longer hangs a turn: reasoning that repeats itself, or that runs past three model timeouts (at least three minutes) or about 120k characters with no text or tool call, is cut and tried again once at a lower effort, and a subagent card's think count grows while it thinks.
