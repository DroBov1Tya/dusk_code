Fixed
Desktop: scrolling up a long chat no longer stalls on each long answer it reaches. The rows above the reader are parsed, highlighted and laid out once in idle frames before they scroll in, so the worst frame drops from about 33 ms to about 13 ms.
