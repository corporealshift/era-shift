//! Print generated maps as text: `cargo run --release --example mapgen -- 1 2 3`
use era_shift::sim::*;

fn main() {
    let seeds: Vec<u64> = std::env::args().skip(1).filter_map(|s| s.parse().ok()).collect();
    for seed in if seeds.is_empty() { vec![1] } else { seeds } {
        let w = World::generated(seed);
        println!("seed {seed}: {}", w.log[0]);
        for y in 0..H {
            let row: String = (0..W)
                .map(|x| {
                    let t = &w.tiles[idx(x, y)];
                    match t.kind {
                        Kind::Water => '~',
                        Kind::Rail => '=',
                        Kind::Road => '#',
                        _ if t.forest > 0.5 => 'T',
                        _ if t.elev > 1.2 => '^',
                        _ if t.elev > 0.3 => 'n',
                        _ => '.',
                    }
                })
                .collect();
            println!("{row}");
        }
    }
}
