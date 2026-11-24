use battery_hub::protocols::scan_peripherals;

fn main() {
    println!("==================================================");
    println!("             LIVE PERIPHERAL SCAN                 ");
    println!("==================================================");

    let devs = scan_peripherals();
    for d in &devs {
        println!("Device:      {}", d.name);
        println!("Connected:   {}", d.is_connected);
        println!("Status:      {}", d.status_text);
        println!("Battery:     {:?}", d.percentage);
        println!("Connection:  {:?}", d.connection_type);
        println!("Charging:    {}", d.is_charging);
        println!("Last Update: {}", d.last_updated);
        println!("--------------------------------------------------");
    }
}
