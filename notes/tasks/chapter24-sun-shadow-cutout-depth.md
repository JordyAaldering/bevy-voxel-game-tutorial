# Add cutout-aware sun depth

Chapter: 24
Status: done

## Plan

- Keep Bevy's existing `DepthPrepass` and `StandardMaterial` prepass path; masked and alpha-to-coverage materials already discard transparent pixels there.
- In chapter 24 only, set the shared voxel-atlas material to `AlphaMode::Mask(0.5)`. This activates both the visible chunk shader's existing `alpha_discard` and the base material's depth prepass.
- Reuse glTF alpha modes for mesh structures; do not duplicate materials or add a custom prepass shader.
- Update chapter and lighting notes. Record that the current Kenney tree textures are fully opaque, while future cutout leaf textures will automatically receive the same depth behavior.

## Verification

- `cargo fmt --all`
- `scripts/check-chapters.sh 24 --test`
- Focused diff and whitespace check.

All checks passed with 0 errors and 0 warnings.

## Notes

The existing glass texture contains alpha. Its black appearance came from the chunk material's opaque alpha mode disabling the shader discard path. Mask mode fixes the visible glass as well as its depth silhouette.
