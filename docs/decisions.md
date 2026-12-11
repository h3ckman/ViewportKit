# Decisions

| # | Decision | Date |
|---|---|---|
| VK-1 | ViewportKit is its own MPL-2.0 package, standalone (common formats, a one-line viewer), the base of every Forge 3D view (forge D-52); renderers plug in | 2026-12-11 |
| VK-2 | Apple's pieces first (RealityKit camera controls and entity gestures, Model I/O, Quick Look); our own code only where they can't keep the interaction rules, with the reason recorded here | 2026-12-11 |
| VK-3 | Android shares a spec with test vectors, not code by default; shared Rust or Kotlin Multiplatform logic stays an option | 2026-12-11 |
