---
name: dashboard
description: Conventions for the React/TypeScript dashboard in frontend/. Use before adding pages, components or live updates.
---
- Data: TanStack Query for REST (`services/api.ts` + `keys`); `/ws` pushes via `hooks/useLiveFeed.ts` into the query cache. A reconnect or `resync` refetches everything.
- Routing: tiny hash router (`hooks/useHashRoute.ts`). Add a route there, plus a nav entry in `components/Shell.tsx`.
- Style: dense dark terminal. Use the theme tokens in `index.css` (bg/panel/line/muted/up/down/warn/accent) and `.num` for numbers. Shared primitives are in `components/ui.tsx`.
- Honesty: "PAPER TRADING · ALL TRADES SIMULATED" stays in the header. Demo mode shows its banner. Unknown renders as "—"/"unknown"/"not fetched", never 0. Explorer links only for non-demo data.
- Never render remote metadata images/HTML (tracking, XSS). Links get `rel="noopener noreferrer"`.
- Done = `npm run typecheck && npm test && npm run build`.
