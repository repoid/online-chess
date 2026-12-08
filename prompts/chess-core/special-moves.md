# Prompt: Implement Chess Special Moves Correctly

## Objective
Implement and thoroughly test castling, en passant, and pawn promotion in `chess-core`.

## Castling
- Track kingside and queenside castling rights independently for both colors.
- Require the king and relevant rook to be on their required starting squares.
- Require all intervening squares to be empty.
- Reject castling while the king is in check.
- Reject castling through an attacked square or onto an attacked square.
- Update the king and rook positions atomically.
- Remove relevant castling rights when a king moves.
- Remove the corresponding right when a rook moves from its original square.
- Remove the corresponding right when a rook is captured on its original square.
- Never restore castling rights merely because a piece returns to its starting square.

## En passant
- Set the en passant target only after a valid two-square pawn advance.
- Permit capture only on the immediately following move and only by an eligible adjacent pawn.
- Remove the captured pawn from its actual square.
- Check king safety after the capture; en passant can expose a rook or queen attack.
- Clear the target when it expires or after another move.

## Promotion
- Require promotion when a pawn reaches its final rank.
- Support queen, rook, bishop, and knight.
- Reject king or pawn as promotion choices.
- Support promotion captures.
- Update the board and move representation consistently.
- Ensure notation and serialization preserve the promotion choice.

## API and invariants
Use typed move variants or equivalent explicit representation. Do not infer special-move semantics from UI behavior. Applying a failed move must not partially mutate the position.

## Tests
Add positive and negative tests for every rule, including:
- castling blocked by pieces
- castling while in check
- castling through check
- lost castling rights
- rook captured on its home square
- en passant expiry
- en passant exposing own king
- each promotion piece
- promotion capture
- missing or invalid promotion choice

## Acceptance criteria
Special moves are legal only under the correct conditions and update every related field consistently.
