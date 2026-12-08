# Prompt: Implement Chess Piece Drag-and-Drop

## Objective
Add intuitive piece dragging to the chessboard while preserving click-to-move. Both methods must share one move-intent and validation pipeline.

## Interaction requirements
1. A player can begin dragging only their own piece and only when input is enabled for that player.
2. Show a clear drag preview that tracks the pointer.
3. Keep the original square visually understandable while dragging.
4. Highlight legal destination squares.
5. On release over a legal destination, emit the same move intent used by click-to-move.
6. On release over an illegal square, cancel the drag and restore the piece.
7. Support captures by dropping on an occupied opponent square when legal.
8. Handle promotion by requesting a promotion choice; do not silently assume a queen unless product requirements explicitly specify that behavior.
9. Handle pointer cancellation, lost capture, leaving the board, window focus changes, and touch interruption safely.
10. Prevent text selection and accidental page scrolling during an active drag without breaking normal page navigation.
11. Do not allow dragging opponent pieces or pieces while the game is locked, finished, or awaiting authoritative confirmation.

## Input implementation
Prefer a pointer-event abstraction that works across mouse, touch, and stylus. Do not rely solely on HTML native drag-and-drop because its behavior and touch support vary by platform.

Use pointer capture or the appropriate Dioxus/platform mechanism where supported. Verify the exact APIs against the project's Dioxus 0.7 dependencies.

## State model
Keep transient drag state separate from the authoritative board position. A drag session may contain:
- pointer/session identifier
- source square
- current pointer location or target square
- legal destination set
- drag status

Do not mutate the authoritative game position merely because a drag started or ended. For online games, display pending state until the server accepts the move, or implement explicit optimistic rollback.

## Shared move pipeline
On successful drop:
- construct a typed move intent
- pass it through the same handler used by click-to-move
- let the domain/server validate it
- apply the authoritative result only after acceptance

Never duplicate move legality logic in drag event handlers.

## Tests
Test legal drop, illegal drop, capture, promotion, wrong-turn drag, opponent-piece drag, cancellation, pointer leaving the board, touch input, and rejected server move.

## Acceptance criteria
Drag-and-drop works on supported web, desktop, and mobile targets; invalid interactions restore the board; and drag and click produce equivalent move intents.
