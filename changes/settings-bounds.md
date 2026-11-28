Changed
Every numeric setting has one set of bounds, shared by the core and all three apps. Agents at work go from 1 to 32 and memory and work history sizes from 500 to 20,000 characters; a value outside them in `config.yml` loads at the nearest bound instead of failing, and the apps no longer offer values the core refuses.
