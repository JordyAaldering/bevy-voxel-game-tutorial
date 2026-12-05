const MAX_SOURCE_STRENGTH: usize = 17;
const SIDE: usize = 32 + 2 * (MAX_SOURCE_STRENGTH - 1); // 64; fits perfectly in an `i64`

/// Eén ronde: elke bereikte voxel breidt één stap uit naar zijn 6 buren.
/// Geeft de nieuw bereikte bits terug, zodat u kunt stoppen als er niets bijkomt.
///
/// Spreads the light of each voxel to its six immediate neighbours.
///
/// @param reached: the current state of the lightmap, each u64 represents a row in the chunk; y and z fixed, changeing x.
/// @param open: each bit represents whether that bit allows light through it.
/// @param next: the new state of the lightmap.
///
/// @returns whether there were any changes
fn grow_one_round(reached: &[u64], open: &[u64], next: &mut [u64]) -> u64 {
    let mut any_new = 0;

    // Excludes the bounds, 0 and N-1, anything that is not a source
    // there can never reach into our chunk anyway
    for z in 1..SIDE - 1 {
        for y in 1..SIDE - 1 {
            let row_idx = y + z * SIDE;

            let here = reached[row_idx];
            let grown = here
                | here << 1 // spread left
                | here >> 1 // spread right
                | reached[row_idx - 1] // spread back
                | reached[row_idx + 1] // spread forward
                | reached[row_idx - SIDE] // spread up
                | reached[row_idx + SIDE]; // spread down

            // Don't allow light through solid blocks
            let row = grown & open[row_idx];

            // Update output data
            next[row_idx] = row;

            // invert the previous state, which gets all blocks there were unlit
            // and-in it with the current state thus gets all blocks that were
            // previously off, but have now become lit
            //
            // can't this be an XoR?
            any_new |= row & !here;
        }
    }

    any_new
}
