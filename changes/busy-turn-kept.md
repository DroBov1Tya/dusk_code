Fixed
A turn whose end cannot be saved because the session database stays busy no longer ends the chat: the save is tried again, and if it still fails the chat says "Could not save the turn: the session database was busy. Your message is kept — press Send again.", stays open, and writes the kept answer before the next turn.
