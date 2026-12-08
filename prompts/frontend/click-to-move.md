# Prompt: Implement Click-to-Move Chess Interaction

## Objective
Implement the conventional select-then-destination interaction and make it work alongside drag-and-drop.

## Required behavior
1. Clicking an eligible friendly piece selects it.
2. Show a distinct selected-square indicator.
3. Highlight all legal destination squares supplied by the domain layer.
4. Clicking a legal destination emits a typed move intent.
5. Clicking another friendly piece changes the selection.
6. Clicking the selected piece again clears selection.
7. Clicking an invalid destination must not execute a move.
8. Clicking an opponent piece may execute a capture only when that square is a legal destination.
9. Clear or update selection after a move, position update, turn change, game completion, or loss of permission to move.
10. Support promotion selection when a pawn reaches the final rank.
11. Prevent interaction when the game is over, input is disabled, or it is not the local player's turn.

## Shared interaction model
Use the same move-intent handler and validation pipeline as drag-and-drop. Do not implement a second rules engine in the click handler.

Represent UI selection as transient state. Do not treat selection as a change to the game position.

## UX
- Make selected and legal squares visually distinct.
- Provide a clear way to cancel selection.
- Ensure the interaction works on touchscreens and does not depend on hover.
- Provide keyboard-accessible navigation and activation where practical.
- Communicate pending, rejected, and accepted move states.

## Tests
Cover selection, deselection, switching selection, legal movement, illegal destinations, captures, promotion, wrong turn, game-over state, and synchronization with incoming opponent moves.

## Acceptance criteria
Click-to-move works independently and simultaneously with drag-and-drop, and both produce equivalent move intents.
