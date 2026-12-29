fn main() {
    for i in netdev::get_interfaces() {
        println!("{} {:?} {:?} up={} physical={} tun={} default={} gw={} {:?}", i.name, i.friendly_name, i.if_type, i.is_up(), i.is_physical(), i.is_tun(), i.default, i.gateway.is_some(), i.ipv4);
    }
    println!("{:?}", kraplia_core::addresses());
}
