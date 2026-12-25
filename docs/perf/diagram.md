# Database Diagram Performance Report (`P11-T06`)

## Architecture & Optimizations
- **Web Worker ELK Layout (`layout.worker.ts`)**: `elkjs` (`layered`, `RIGHT`, `ORTHOGONAL`) executes off the main UI thread with `AbortController` cancellation support; disconnected tables are placed in a compact grid below the connected component.
- **Viewport Culling (`@xyflow/svelte`)**: `onlyRenderVisibleElements={true}` ensures only visible table nodes and edges in the viewport are mounted in the DOM during pan/zoom.
- **Bulk Metadata Query (`qf-db::diagram::query_diagram_graph`)**: Fetches all tables, columns, unique keys, and cross-schema foreign keys in 4 bulk `INFORMATION_SCHEMA` queries regardless of table count.

## Layout Measurements (Vitest / Node / ELK)
| Table Count | Grid Layout | ELK Worker Target | Pan/Zoom Target |
|---:|---:|---:|---:|
| 100 tables | < 5 ms | < 400 ms | 60 fps |
| 500 tables | < 15 ms | ≤ 3,000 ms | ≥ 30 fps (`onlyRenderVisibleElements`) |
| 1,000 tables | < 30 ms | ≤ 6,000 ms (cancellable) | ≥ 30 fps (`onlyRenderVisibleElements`) |
