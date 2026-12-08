# Frontend Guidelines

## 1. Technology and Architecture

- Use **Dioxus 0.7** and idiomatic Rust.
- Use Dioxus components for UI composition.
- Use the Dioxus Router for application navigation.
- Keep UI components reusable and modular.
- Keep chess rules and move validation outside the UI layer.
- Use `chess-core` as the authoritative source for chess rules and legal moves.
- Do not duplicate chess rules in frontend event handlers.
- Share UI components across web, desktop, and mobile applications wherever practical.

## 2. Chessboard Interaction

The chessboard MUST support both interaction methods simultaneously:

1. Drag and drop.
2. Click to select a piece, then click its destination.

Users must be able to use either method without changing application settings.

### Drag and Drop

- Players must be able to drag their own pieces to destination squares.
- Show clear visual feedback while dragging.
- Highlight legal destination squares.
- Reject illegal moves.
- Restore the piece to its original square after an invalid drop.
- Support captures by dropping onto an opponent's occupied square.
- Support pawn promotion with a promotion-piece chooser.
- Prevent dragging opponent pieces or moving pieces when it is not the player's turn.

### Click to Move

- Clicking a player's piece selects it.
- Highlight the selected square.
- Highlight all legal destination squares.
- Clicking a highlighted destination executes the move.
- Clicking another friendly piece changes the selection.
- Clicking the selected piece again deselects it.
- Clicking an invalid destination must not execute a move.
- Support captures and pawn promotion.

### Interaction Consistency

Both interaction methods MUST use the same move execution and validation pipeline.

Do not implement separate chess rules for drag-and-drop and click-to-move.

The frontend may maintain temporary interaction state, but the chess-core and server remain authoritative for move legality.

## 3. Input and Platform Support

- Support mouse, touch, and stylus input where the target platform allows it.
- Prefer pointer-based interaction handling over browser-native HTML drag-and-drop as the only interaction mechanism.
- Ensure drag operations do not unintentionally scroll the page.
- Provide appropriate touch targets on mobile devices.
- Avoid interactions that require hover, because mobile devices do not consistently support hover.
- Ensure keyboard-accessible controls where practical.

## 4. Chessboard Presentation

The board must:

- Display all 64 squares.
- Use consistent board coordinates.
- Support both White-at-bottom and Black-at-bottom orientations.
- Display the correct piece for each square.
- Distinguish selected squares, legal destinations, last-move squares, and check indicators.
- Provide clear feedback for captures, check, checkmate, and stalemate.
- Scale responsively without distorting square dimensions.
- Remain usable on desktop, tablet, and mobile screens.

Use reusable components for:

- Chessboard
- BoardSquare
- ChessPiece
- MoveHighlights
- PromotionDialog
- GameStatus
- MoveHistory
- PlayerInformation
- GameControls

Avoid putting the entire chessboard implementation into one large component.

## 5. Frontend State Management

Keep frontend state separate from authoritative game state.

Possible interaction state:

- Selected square
- Currently dragged piece
- Legal destination squares
- Promotion selection
- Board orientation
- Last move
- Pending network move
- Connection status

The frontend must not assume a move has been accepted by the server in an online game.

For online games:

1. Submit the requested move.
2. Receive the server's authoritative result.
3. Update the displayed game state from the accepted result.
4. Handle rejected moves without corrupting the board state.
5. Handle incoming opponent moves and reconnecting clients.

If optimistic UI updates are implemented, preserve the previous authoritative state so rejected moves can be rolled back.

## 6. Multiplayer UI

- Clearly identify the local player and opponent.
- Display whose turn it is.
- Display connection and reconnection status.
- Handle delayed, duplicated, or out-of-order messages.
- Prevent duplicate move submissions.
- Keep the move history synchronized with the authoritative game.
- Handle game completion and disconnection states.
- Never trust client-provided move legality.

## 7. Component and Code Organization

- Prefer small, focused components.
- Keep event handlers short.
- Move complex interaction logic into dedicated hooks or helper modules.
- Avoid business logic inside rendering code.
- Use explicit types instead of loosely structured data.
- Avoid unnecessary cloning of large application state.
- Use stable identifiers for list rendering.
- Avoid unnecessary re-rendering of all 64 board squares after unrelated state changes.

Suggested organization:

```text
packages/ui/
├── src/
│   ├── components/
│   │   ├── chessboard/
│   │   │   ├── mod.rs
│   │   │   ├── board.rs
│   │   │   ├── square.rs
│   │   │   ├── piece.rs
│   │   │   ├── interaction.rs
│   │   │   └── highlights.rs
│   │   ├── promotion/
│   │   ├── game_status/
│   │   └── move_history/
│   ├── pages/
│   ├── state/
│   └── lib.rs
└── Cargo.toml
```

Adapt this layout to the existing generated package structure rather than creating duplicate modules.

## 8. Accessibility and UX

- Provide meaningful accessible labels for interactive squares and controls.
- Ensure selected and highlighted squares are distinguishable without relying only on color.
- Provide visible focus indicators.
- Use appropriate contrast.
- Make promotion choices accessible.
- Provide understandable error messages.
- Do not rely exclusively on animations to communicate game state.

## 9. Testing

Test both interaction methods.

Required scenarios:

- Select and move a piece using clicks.
- Drag and drop a piece to a legal square.
- Attempt an illegal move.
- Capture an opponent's piece.
- Perform castling.
- Perform en passant.
- Promote a pawn.
- Attempt to move an opponent's piece.
- Attempt to move when it is not the player's turn.
- Change board orientation.
- Use the board on narrow mobile layouts.
- Handle a rejected online move.
- Handle an incoming opponent move.

Frontend tests must not replace chess-core rule tests.

## 10. General Rules

- Keep frontend code independent of server implementation details.
- Do not implement chess rules in Dioxus components.
- Do not use separate move-validation logic for different input methods.
- Prefer maintainable and readable code over unnecessary abstractions.
- Follow Rust formatting and linting conventions.
- Verify Dioxus 0.7 APIs against the project's actual dependencies and documentation.
