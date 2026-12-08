# Prompt: Make the Chess Application Responsive Across Platforms

## Objective
Review and implement responsive layouts for web, desktop, and mobile Dioxus targets without duplicating the application's business logic.

## Requirements
1. Inspect current styling and platform-specific entry points before changing layout.
2. Use responsive constraints rather than fixed desktop-only dimensions.
3. Preserve a square chessboard at all viewport sizes.
4. Keep pieces, coordinates, controls, and hit targets legible and usable.
5. On narrow screens, prioritize the board and essential game information.
6. Adapt player panels, clocks, move history, chat, and controls to available space.
7. Avoid horizontal overflow and unintended page scrolling.
8. Ensure dialogs and promotion choices fit small screens and account for safe areas where supported.
9. Support portrait and landscape layouts.
10. Keep desktop layouts efficient without making mobile layouts feel like scaled-down desktop screens.

## Input and accessibility
- Support touch targets appropriate for mobile use.
- Do not rely on hover.
- Preserve keyboard operation on platforms where keyboards are available.
- Provide focus indicators and accessible labels.
- Ensure drag interactions do not prevent normal scrolling when no drag is active.

## Platform considerations
Use shared UI where practical, but allow small platform-specific adaptations when necessary. Do not introduce platform-specific dependencies into shared chess domain logic.

## Testing
Test representative narrow, medium, and wide viewports; portrait and landscape; board orientation; dialogs; and both click and drag interactions.

## Acceptance criteria
The application remains usable without horizontal overflow on supported screen sizes, and the chessboard retains correct proportions and interaction behavior.
