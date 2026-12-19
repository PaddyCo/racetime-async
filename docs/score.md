# How your score is estimated

racetime.gg rates racers with [TrueSkill](https://en.wikipedia.org/wiki/TrueSkill), separately for each goal. A rating has an average `mu` and an uncertainty `sigma`, and the score shown on the site is

```
max(0, round((mu - 2 * sigma) * 100))
```

New racers start at `mu = 25`, `sigma = 8.33`, which shows as 833. In a race, finishers are ranked by time, and everyone who forfeited or was disqualified shares the last rank.

This app does the same with you added to the field, going through your races from oldest to newest. Your starting point is that of a new racer, and opponents' scores never change. Races with a custom goal are not rated, as on racetime.gg.

## Where it differs

racetime.gg publishes scores but not `sigma`, so we have to assume how certain it is about your opponents. We use `sigma = 0.8` and get `mu` back from the score. Opponents without a score count as new.

That value comes from recorded races, where racetime.gg publishes how much each score changed. Recalculating those changes with different assumptions gave this average error, in points:

| Assumed `sigma` | ALttPR (87 races, 240 results) | Super Metroid Randomizer (44 races, 250 results) |
|---|---|---|
| 0.7 | 14.1 | 6.4 |
| **0.8** | **13.6** | **7.7** |
| 0.9 | 13.7 | 10.5 |
| 1.0 | 14.1 | 13.7 |
| 1.2 | 16.7 | 21.5 |
| 2.0 | 42.1 | 66.8 |

With 0.8, half of the results are within 4.2 and 3.1 points. Large errors come mostly from racers with few races, whose real `sigma` is much higher. Measured on 2026-12-19 on one page of 100 past races per category.

This measures the change per race for established racers. It does not measure how far your own score, built up over many races, would be from a real one.

Equal times count as a draw here. racetime.gg ranks them one after the other.
