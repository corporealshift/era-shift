use era_sim::*;
fn main() {
    let seed: u64 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(2);
    let mut w = World::generated(seed);
    let rail: Vec<usize> = (0..H).filter(|&y| w.tiles[idx(5, y)].kind == Kind::Rail).collect();
    println!("rail rows at x=5: {rail:?}");
    mapgen::bridge_showcase(&mut w);
    for i in 0..N {
        let t = &w.tiles[i];
        if let Some(d) = t.deck {
            println!("({},{}) {:?} bridge={} deck={d:.2} ground={:.2} style={}", i % W, i / W, t.kind, t.bridge, w.ground(i), t.deck_style);
        }
    }
    for y in 20..30 { let r: String = (15..28).map(|x| match w.tiles[idx(x,y)].kind { Kind::Water => '~', Kind::Rail => '#', Kind::Road => '=', Kind::Crossing => '+', Kind::Empty => '.', _ => '?' }).collect(); println!("{y:2} {r}"); }
}
