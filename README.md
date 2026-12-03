# Crabby
- Iced remake of a fun childhood game with a bit more automation in gameplay

### Demo
![Demo](demo.png)

### Storytime
- Basically I was playing an old not-to-be-named bumping game on max difficulty and I was sure the AI was cheating with its dice rolls, like even when I was playing completely optimally with 3 humans against it, it would get BS rolls all the time
- Also just wanted to stop using compatability layers to be able to play the game

### Todo
- [x] Finish the roll logic (pinches, reverses, swaps, move splits)
- [x] Finish the board logic (slicks, turbos)
- [x] Add a basic AI that picks a random option
- [ ] Add an intermediate AI that calculates the total distance left for all of its pieces for each option and chooses the min distance for itself
- [ ] Add an expert AI that also factors in oponents positions/total distance remaining
- [x] New game
- [ ] Better won the game celebration
- [ ] Number of AI

### Moves
1) Move a car from your pit row to your start space, or move a car on the track one space forward
2) Move a car on the track two spaces forward
3) Move a car on the track three spaces forward and then take another move ticket
4) Move a car on the track four spaces forward
5) Move a car on the track five spaces forward
6) Move a car on the track six spaces forward or nine spaces backward
7) Move a car on the track seven spaces forward, or switch one of your cars with another player's car (if possible**)
8) Move a car on the track eight spaces forward or split the move between two cars
9) Move a car on the track nine spaces forward or six spaces backward
10) Move a car on the track ten spaces forward
11) Move a car on the track eleven spaces forward, or one space backward
12) Move a car from your pit row to your start space, or move a car on the track twelve spaces forward
13) [Pinch] Move a car from your pit row onto a space with another player's car, and send that car back to pit row!
'em!

### Board
- **Oil slicks** run from 4 tiles behind each start to 1 tile past it. Land on the first tile of another player's slick and you slide to the end, wiping out every car on it (yours included) back to pit row. Your own color's slick is safe.
- **Turbos** sit 3 tiles ahead of each start. A car bumped off a turbo is launched to the next turbo instead of pit row, launching any car already there. If it was that car's last turbo before its finale, it goes into the finale instead. Pinches still send it to pit row. You may land on your own car on a turbo to launch it.

### Windows Cross Compilation
```bash
cargo build --target x86_64-pc-windows-gnu --release
```