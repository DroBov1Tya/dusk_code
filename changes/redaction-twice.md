Fixed
Cleaning a stored text a second time no longer changes it: a key after a dot (`a/b.sk-…`) is no longer taken for a file's extension that keeps the run before it, and a word cut by a field's limit is dropped whole instead of leaving a part that reads as a key.
