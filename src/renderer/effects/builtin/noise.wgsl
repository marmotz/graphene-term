// Pseudo random numbers shared by the lightning shaped effects.

fn hash(x: f32) -> f32 {
    return fract(sin(x * 127.1) * 43758.5453);
}

// Straight segments between random values from -1 to 1: the shape of a bolt.
fn jagged(x: f32, seed: f32) -> f32 {
    let cell = floor(x);
    return mix(hash(cell + seed), hash(cell + 1.0 + seed), x - cell) * 2.0 - 1.0;
}
