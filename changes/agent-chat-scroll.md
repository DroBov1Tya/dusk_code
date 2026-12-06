Fixed
Desktop: a subagent's chat window scrolls up while the agent works. Read near its end,
it used to take the reader back to the newest line on every redraw. It follows the end
only while it is read at the end, and a round button goes back there, as in the chat.
The window now keeps one height instead of growing with the chat.
