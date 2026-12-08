//! Load a save, run it on for some months and save it again (for looking
//! at what a change does to an existing town):
//! `cargo run --release --example grow IN.sav MONTHS OUT.sav`
use era_sim::*;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let mut w = World::decode(&std::fs::read(&a[1]).expect("read")).expect("decode");
    let months: u32 = a[2].parse().expect("months");
    for _ in 0..months {
        w.tick();
        if w.offer.is_some() {
            w.decline_offer();
        }
    }
    std::fs::write(&a[3], w.encode()).expect("write");
    println!("{} people in {}", w.population(), w.year());
}
