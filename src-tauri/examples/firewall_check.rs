//! Prints what the program thinks of the Windows Firewall; with "allow" it adds
//! the rule first (that needs an administrator).

#[path = "../src/firewall.rs"]
#[allow(dead_code)]
mod firewall;

fn main() {
    if std::env::args().nth(1).as_deref() == Some("allow") {
        println!("netsh: {}", firewall::allow_here());
    }
    println!("{:?}", firewall::check());
}
