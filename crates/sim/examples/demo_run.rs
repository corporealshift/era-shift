use era_sim::*;
fn main() {
    let mut w = World::new(4);
    demo_town(&mut w);
    let mut y0 = 0;
    while w.year() < 1926 && w.collapsed.is_none() {
        w.tick();
        if w.offer.is_some() { w.decline_offer(); }
        if w.year() % 4 == 0 && w.year() != y0 {
            y0 = w.year();
            let built = w.tiles.iter().filter(|t| t.building.is_some()).count();
            println!("{}: pop {} money {:.0} built {} income {:?}", w.year(), w.population(), w.money, built, w.ledger);
        }
    }
}
