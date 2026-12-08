# Prompt: Build the Reusable Chessboard UI

## Objective
Implement a reusable, accessible, responsive chessboard component using Dioxus 0.7 and the project's existing UI conventions.

## Before coding
Inspect the current UI package, styling approach, state management, chess domain types, and target platforms. Reuse existing components and dependencies where appropriate.

## Functional requirements
1. Render exactly 64 squares in an 8×8 grid.
2. Render the correct piece on each occupied square.
3. Support board orientation with White or Black at the bottom.
4. Show file/rank coordinates in a consistent orientation.
5. Provide visual states for:
   - selected square
   - legal destination
   - capture destination
   - last move
   - king in check
   - focused/keyboard-active square
6. Keep each square square-shaped at all supported sizes.
7. Expose callbacks or intents for selection and move requests; do not embed chess-rule implementation in the component.
8. Support both click-to-move and drag-and-drop through the same interaction model.
9. Render promotion selection through a reusable dialog/popover appropriate to each platform.
10. Provide loading, disabled, game-over, and connection-related states where relevant.

## Component design
Prefer focused components such as `Chessboard`, `BoardSquare`, `ChessPiece`, `MoveHighlights`, and `PromotionDialog`. Avoid one monolithic component.

The board should receive a position/view model and emit user intents. Legal destinations should come from the shared chess domain layer or an authoritative server response, not from duplicated UI rules.

## Visual and UX requirements
- Distinguish square colors and highlights with sufficient contrast.
- Do not rely on color alone to communicate state.
- Ensure pieces remain centered and correctly scaled.
- Avoid layout shifts when pieces move.
- Provide clear feedback for invalid or pending moves.
- Respect reduced-motion preferences where supported.
- Keep interactions usable without hover.

## Testing
Add component or interaction tests for rendering, orientation, selection, highlights, promotion, disabled state, and responsive sizing. Add tests proving both input methods emit the same move intent.

## Acceptance criteria
- The board renders correctly from a supplied position.
- Orientation changes do not change the underlying position.
- UI code does not implement chess legality.
- All 64 squares remain usable on desktop and mobile.
- Existing workspace formatting, tests, and linting pass.
