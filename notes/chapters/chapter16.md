# Chapter 16: trees (coding log)

Brief record of what was built and why, in order. Input for writing mode; not the chapter text.

- `WorldGenPlugin` (`world_gen.rs`) loads `Structures`, and `WorldConfig` from ch17, instead of `insert_resource` calls
  in every chapter file (retroactive, task `chapter-glue-plugins`). It is the last plugin, so the load order is
  unchanged.
- `PlacedStructure` is an alias of `WorldCoord` until ch21, so the result type and `generate_structures` keep one
  signature (retroactive, task `fewer-cfg-gates`).
