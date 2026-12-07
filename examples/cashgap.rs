//! Investigation: why a real player goes broke in the demo town while the
//! report's scripted mayors pile up money. `cargo run --release --example cashgap`
use era_shift::sim::*;

fn r(x0: usize, y0: usize, x1: usize, y1: usize) -> Vec<usize> {
    let mut v = Vec::new();
    for y in y0.min(y1)..=y0.max(y1) {
        for x in x0.min(x1)..=x0.max(x1) {
            v.push(idx(x, y));
        }
    }
    v
}

/// What an eager new mayor does in the first months: more streets and
/// homes, a tram line, paving, services, and a ring of farms.
fn eager(w: &mut World) {
    for y in [48, 51, 54] {
        w.apply(Tool::Road, &r(18, y, 46, y));
    }
    w.apply(Tool::Road, &r(30, 45, 30, 54));
    w.apply(Tool::Zone(Zone::Res), &r(18, 46, 46, 47));
    w.apply(Tool::Zone(Zone::Res), &r(18, 49, 46, 50));
    w.apply(Tool::Zone(Zone::Res), &r(18, 52, 46, 53));
    w.apply(Tool::Streetcar, &r(18, 20, 46, 20));
    w.apply(Tool::Road, &r(18, 38, 46, 38));
    w.apply(Tool::Service(SKind::Waterworks), &[idx(25, 40)]);
    w.apply(Tool::Service(SKind::Park), &[idx(35, 37)]);
    w.apply(Tool::Service(SKind::Police), &[idx(31, 21)]);
    w.apply(Tool::Road, &r(2, 26, 2, 45));
    w.apply(Tool::Zone(Zone::Farm), &r(3, 41, 15, 50));
    w.apply(Tool::Zone(Zone::Farm), &r(3, 20, 15, 27));
}

/// Eager, then keeps laying out new blocks of homes until the money's gone.
fn spend_it_all(w: &mut World) {
    eager(w);
    let mut y = 56;
    while w.money > 600.0 && y < 63 {
        w.apply(Tool::Road, &r(18, y, 46, y));
        w.apply(Tool::Zone(Zone::Res), &r(18, y - 1, 46, y - 1));
        y += 2;
    }
    w.apply(Tool::Zone(Zone::Farm), &r(3, 51, 15, 62));
}

fn run(name: &str, f: &dyn Fn(&mut World), respond: &dyn Fn(&mut World)) {
    let mut w = World::new(7);
    demo_town(&mut w);
    let m0 = w.money;
    f(&mut w);
    let spent = m0 - w.money;
    print!("{name:30} spent {spent:6.0} |");
    let mut low = w.money;
    let mut first_warn = None;
    while w.year() < 1906 && w.collapsed.is_none() {
        w.tick();
        if w.offer.is_some() {
            w.decline_offer();
        }
        if w.alarm() > finance::Alarm::Fine {
            first_warn.get_or_insert(w.month);
            respond(&mut w);
        }
        low = low.min(w.money);
        if w.month % 24 == 0 {
            print!(" {}:{:6.0}", w.year(), w.money);
        }
    }
    println!(
        " | low {low:6.0} pop {} debt {:5.0} warned {} {}",
        w.stats.pop,
        w.debt(),
        first_warn.map(|m| w.month_name(m)).unwrap_or("-".into()),
        w.collapsed.clone().unwrap_or_default()
    );
}

fn main() {
    let none = |_: &mut World| {};
    run("passive", &none, &none);
    run("eager, no response", &eager, &none);
    run("eager, tax +3 when warned", &eager, &|w| {
        if w.tax < BASE_TAX_PCT + 3.0 {
            w.adjust_tax(3.0)
        }
    });
    run("eager, bonds when warned", &eager, &|w| {
        if w.money < 2000.0 && w.bond_refused().is_none() {
            w.issue_bond();
        }
    });
    run("eager, cut services", &eager, &|w| {
        if w.service_budget > 0.5 {
            w.adjust_service_budget(-1)
        }
    });
    run("spend it all, no response", &spend_it_all, &none);
    run("spend it all, tax +3", &spend_it_all, &|w| {
        if w.tax < BASE_TAX_PCT + 3.0 {
            w.adjust_tax(3.0)
        }
    });
    run("spend it all, bonds", &spend_it_all, &|w| {
        if w.money < 500.0 && w.bond_refused().is_none() {
            w.issue_bond();
        }
    });
    run("spend it all, all three", &spend_it_all, &|w| {
        if w.tax < BASE_TAX_PCT + 2.0 {
            w.adjust_tax(2.0)
        }
        if w.service_budget > 0.75 {
            w.adjust_service_budget(-1)
        }
        if w.money < 500.0 && w.bond_refused().is_none() {
            w.issue_bond();
        }
    });
    run("eager, all three", &eager, &|w| {
        if w.tax < BASE_TAX_PCT + 2.0 {
            w.adjust_tax(2.0)
        }
        if w.service_budget > 0.75 {
            w.adjust_service_budget(-1)
        }
        if w.money < 2000.0 && w.bond_refused().is_none() {
            w.issue_bond();
        }
    });
}
