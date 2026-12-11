Fixed
Changing a setting while the model lists load, such as the context window on the Models page, no longer waits behind the providers: the core asks them beside its request loop, and the desktop shows the new choice at once.
