//! What the lists say, held against made-up sensors.
use super::*;
use serde_json::json;
use std::time::Duration;

fn sensor(key: &str, name: &str, unit: &str, number: f64) -> Sensor {
    Sensor {
        key: format!("libre.{key}"),
        name: name.into(),
        number: Some(number),
        text: None,
        unit: unit.into(),
    }
}

fn value(readings: &[Reading], name: &str) -> Value {
    readings
        .iter()
        .find(|r| r.name == name)
        .map_or(Value::Null, |r| r.value.clone())
}

fn read(sensors: &[Sensor], memory: &mut Memory, now: Instant, said: &Said) -> Vec<Reading> {
    readings(sensors, &Picks::default(), None, memory, now, said)
}

#[test]
fn an_adapter_is_found_by_its_name_in_the_list_and_one_that_is_gone_leaves_it_to_auto() {
    let card = |key: &str, name: &str, moved: f64| {
        [
            sensor(
                &format!("{key}_download_speed"),
                &format!("{name} Download Speed"),
                "B/s",
                moved,
            ),
            sensor(
                &format!("{key}_data_downloaded"),
                &format!("{name} Data Downloaded"),
                "B",
                moved,
            ),
        ]
    };
    let sensors = [
        card("nic_a", "Ethernet", 10.0),
        card("nic_b", "Ethernet", 20.0),
        card("nic_c", "Wi-Fi", 30.0),
    ]
    .concat();
    let shown = |pick: &str| {
        let picks = Picks {
            adapter: Some(pick.into()),
            ..Picks::default()
        };
        let (mut memory, said) = (Memory::default(), Said::default());
        let out = readings(&sensors, &picks, None, &mut memory, Instant::now(), &said);
        value(&out, "net.name")
    };
    assert_eq!(shown("Ethernet"), "Ethernet");
    assert_eq!(shown("ethernet (2)"), "Ethernet (2)");
    assert_eq!(shown("Gone"), "Wi-Fi");
}

#[test]
fn a_unit_of_another_kind_is_empty_and_said() {
    let sensors = [
        sensor("a_cpu_total", "A CPU Total", "%", 10.0),
        sensor("a_core__tctl_tdie", "A Core", "W", 55.0),
    ];
    let said = Said::default();
    let out = read(&sensors, &mut Memory::default(), Instant::now(), &said);
    assert_eq!(value(&out, "cpu.temp"), Value::Null);
    assert_eq!(said.list(), ["W"]);
}

#[test]
fn the_network_card_is_the_one_with_most_bytes_until_another_has_led_for_ten_seconds() {
    let card = |id: &str, gb: f64| {
        [
            sensor(
                &format!("{id}_download_speed"),
                &format!("{id} Download Speed"),
                "KB/s",
                1.0,
            ),
            sensor(&format!("{id}_data_downloaded"), "Data", "GB", gb),
        ]
    };
    let (start, said) = (Instant::now(), Said::default());
    let name = |cards: &[Sensor], at: u64, memory: &mut Memory| {
        value(
            &read(cards, memory, start + Duration::from_secs(at), &said),
            "net.name",
        )
    };
    let mut memory = Memory::default();
    assert_eq!(
        name(
            &[card("one", 5.0), card("two", 1.0)].concat(),
            0,
            &mut memory
        ),
        json!("one")
    );
    let later = [card("one", 5.0), card("two", 9.0)].concat();
    assert_eq!(name(&later, 1, &mut memory), json!("one"));
    assert_eq!(name(&later, 8, &mut memory), json!("one"));
    assert_eq!(name(&later, 12, &mut memory), json!("two"));
    // A virtual card is shown only when nothing else moves.
    let cards = [card("vpn_tunnel", 50.0), card("three", 1.0)].concat();
    assert_eq!(name(&cards, 0, &mut Memory::default()), json!("three"));
    assert_eq!(
        name(&cards[..2], 0, &mut Memory::default()),
        json!("vpn_tunnel")
    );
}

#[test]
fn the_card_that_does_the_work_is_shown_and_a_fan_that_stands_still_is_a_reading() {
    let sensors = [
        sensor("big_gpu_core_load", "Big GPU Core", "%", 5.0),
        sensor("big_gpu_memory_total", "Big Total", "MB", 8192.0),
        sensor("big_gpu_fan_1", "Fan", "RPM", 0.0),
        sensor("small_gpu_core_load", "Small GPU Core", "%", 80.0),
        sensor("small_gpu_memory_total", "Small Total", "MB", 4096.0),
    ];
    let said = Said::default();
    let out = read(&sensors, &mut Memory::default(), Instant::now(), &said);
    assert_eq!(value(&out, "gpu.name"), json!("Small"));
    let out = read(&sensors[..3], &mut Memory::default(), Instant::now(), &said);
    assert_eq!(value(&out, "gpu.fan"), json!(0));
}

/// Two cards of one name, as the API writes them: the second has a number. Their loads, and the power of the first.
fn two_cards(loads: [f64; 2], power: Option<f64>) -> Vec<Sensor> {
    let card = |id: &str, name: &str, load: f64| {
        [
            sensor(
                &format!("{id}_gpu_core_load"),
                &format!("{name} GPU Core"),
                "%",
                load,
            ),
            sensor(
                &format!("{id}_gpu_memory_total"),
                &format!("{name} GPU Memory Total"),
                "MB",
                8192.0,
            ),
            sensor(
                &format!("{id}_gpu_hot_spot"),
                &format!("{name} GPU Hot Spot"),
                "°C",
                70.0,
            ),
        ]
    };
    let mut all = [
        card("acme_x1", "Acme X1", loads[0]),
        card("acme_x1__2", "Acme X1 #2", loads[1]),
    ]
    .concat();
    all.extend(power.map(|w| sensor("acme_x1_gpu_package", "Acme X1 GPU Package", "W", w)));
    all
}

#[test]
fn two_cards_are_two_rows_and_auto_stays_on_one_when_their_loads_change_places() {
    let (start, said, mut memory) = (Instant::now(), Said::default(), Memory::default());
    let mut at = |seconds: u64, sensors: &[Sensor]| {
        let now = start + Duration::from_secs(seconds);
        read(sensors, &mut memory, now, &said)
    };
    let out = at(0, &two_cards([80.0, 5.0], Some(200.0)));
    let rows = value(&out, "gpus");
    let ids: Vec<&Value> = rows
        .as_array()
        .expect("rows")
        .iter()
        .map(|r| &r["id"])
        .collect();
    assert_eq!(ids.len(), 2);
    assert_ne!(ids[0], ids[1]);
    assert_eq!(value(&out, "gpu.id"), json!("acme-x1"));
    assert_eq!(
        (&rows[0]["power"], &rows[1]["power"]),
        (&json!(200), &Value::Null)
    );
    assert_eq!(value(&out, "gpu.power"), json!(200));
    // Both are in the list of what is warm or takes power, each by its own name.
    assert_eq!(value(&out, "power.parts")[0]["name"], json!("Acme X1"));

    for second in 1..240 {
        let turn = if second / 100 % 2 == 0 {
            [5.0, 80.0]
        } else {
            [80.0, 5.0]
        };
        let out = at(second, &two_cards(turn, None));
        assert_eq!(value(&out, "gpu.id"), json!("acme-x1"), "after {second} s");
        // Its power isn't told any more: empty, not 0.
        assert_eq!(value(&out, "gpu.power"), Value::Null);
    }
    // One answer without the card is no reason to show the other.
    let other = two_cards([5.0, 5.0], None)[3..].to_vec();
    let out = at(240, &other);
    assert_eq!(
        (value(&out, "gpu.id"), value(&out, "gpu.load")),
        (Value::Null, Value::Null)
    );
    assert_eq!(
        value(&at(241, &two_cards([5.0, 5.0], None)), "gpu.id"),
        json!("acme-x1")
    );
    // The other does all the work for longer than two cards take turns.
    let mut last = Value::Null;
    for second in 242..700 {
        last = value(&at(second, &two_cards([0.0, 90.0], None)), "gpu.id");
    }
    assert_eq!(last, *ids[1]);
}

#[test]
fn a_core_has_its_own_readings_as_amd_and_as_intel_names_them() {
    let core = |key: String, unit: &str, number: f64| sensor(&key, "Core", unit, number);
    // The threads are not told apart here: four loads of two cores.
    let mut amd = vec![sensor("amd_cpu_total", "Amd CPU Total", "%", 10.0)];
    for n in 1..=4 {
        amd.push(core(format!("amd_cpu_core__{n}"), "%", f64::from(n)));
    }
    for n in 1..=2 {
        amd.push(core(format!("amd_core__{n}"), "MHz", 5000.0));
        amd.push(core(
            format!("amd_core__{n}__effective"),
            "MHz",
            f64::from(n) * 1000.0,
        ));
        amd.push(core(format!("amd_core__{n}__smu"), "W", f64::from(n)));
        amd.push(core(format!("amd_core__{n}_vid"), "V", 1.25));
    }
    // Here they are, and the temperature has the short name.
    let mut intel = vec![sensor("intel_cpu_total", "Intel CPU Total", "%", 10.0)];
    for n in 1..=2 {
        intel.push(core(format!("intel_cpu_core__{n}"), "°C", 60.0));
        intel.push(core(
            format!("intel_cpu_core__{n}_distance_to_tjmax"),
            "°C",
            40.0,
        ));
        intel.push(core(
            format!("intel_cpu_core__{n}_clock"),
            "MHz",
            f64::from(n) * 1000.0,
        ));
        intel.push(core(format!("intel_cpu_core__{n}_voltage"), "V", 1.25));
        for thread in 1..=2 {
            intel.push(core(
                format!("intel_cpu_core__{n}_thread__{thread}"),
                "%",
                5.0,
            ));
        }
    }
    intel.push(sensor("intel_cpu_package", "Intel CPU Package", "°C", 62.0));
    let said = Said::default();
    let read = |sensors: &[Sensor]| read(sensors, &mut Memory::default(), Instant::now(), &said);
    let (amd_out, intel_out) = (read(&amd), read(&intel));
    for (out, power) in [(&amd_out, json!(2)), (&intel_out, Value::Null)] {
        let rows = value(out, "cpu.cores");
        assert_eq!(rows.as_array().map(Vec::len), Some(4));
        let clocks: Vec<&Value> = (0..4).map(|i| &rows[i]["clock"]).collect();
        assert_eq!(
            clocks,
            [
                1_000_000_000_i64,
                1_000_000_000,
                2_000_000_000,
                2_000_000_000
            ]
        );
        assert_eq!(
            (&rows[3]["power"], &rows[3]["voltage"]),
            (&power, &json!(1.25))
        );
        assert_eq!(value(out, "cpu.clock"), json!(1_500_000_000_i64));
    }
    assert_eq!(value(&intel_out, "temps")[0]["limit"], json!(100));
    assert_eq!(value(&amd_out, "cpus")[0]["temp"], Value::Null);
    // Three loads of two cores: nobody can say which is which.
    amd.retain(|s| s.key != "libre.amd_cpu_core__4");
    assert_eq!(value(&read(&amd), "cpu.cores")[0]["clock"], Value::Null);
    assert_eq!(said.list(), Vec::<String>::new());
}

#[test]
fn every_temperature_fan_and_power_is_found_and_an_engine_nobody_reads_has_no_load() {
    let sensors = [
        sensor("big_gpu_core_load", "Big GPU Core", "%", 5.0),
        sensor("big_d3d_3d", "Big D3D 3D", "%", 40.0),
        sensor("big_d3d_copy", "Big D3D Copy", "%", 2.0),
        sensor("big_d3d_copy_1", "Big D3D Copy 1", "%", 9.0),
        // It says KB/s and means bytes a second.
        sensor("big_gpu_pcie_rx", "Big GPU PCIe Rx", "KB/s", 250e6),
        sensor("big_gpu_pcie_tx", "Big GPU PCIe Tx", "KB/s", 0.0),
        sensor("big_gpu_core", "Big GPU Core", "°C", 61.0),
        sensor("cpu_core_1_distance_to_tjmax", "Distance", "°C", 40.0),
        sensor("board_1", "Socket", "°C", 0.0),
        sensor("pump", "Pump", "RPM", 0.0),
        sensor("big_gpu_package", "Big GPU Package", "W", 120.0),
    ];
    let said = Said::default();
    let out = read(&sensors, &mut Memory::default(), Instant::now(), &said);
    assert_eq!(value(&out, "gpu.engine.3d"), json!(40));
    assert_eq!(value(&out, "gpu.engine.copy"), json!(9));
    assert_eq!(value(&out, "gpu.engine.decode"), Value::Null);
    assert_eq!(value(&out, "gpu.bus.to"), json!(250_000_000));
    assert_eq!(value(&out, "gpus")[0]["bus-from"], json!(0));
    assert_eq!(value(&out, "gpus")[0].get("engine-decode"), None);
    assert_eq!(
        value(&out, "pc.sensors"),
        json!([
            { "id": "big-gpu-core", "name": "Big GPU Core", "kind": "temp", "part": "gpu", "temp": 61 },
            { "id": "pump", "name": "Pump", "kind": "fan", "fan": 0 },
            { "id": "big-gpu-package", "name": "Big GPU Package", "kind": "power", "part": "gpu", "power": 120 }
        ])
    );
}

#[test]
fn graphics_in_a_processor_take_no_power_beside_it_and_no_part_can_be_the_whole_pc() {
    let mut sensors = vec![
        sensor("acme_cpu_total", "Acme CPU Total", "%", 5.0),
        sensor("acme_package", "Acme Package", "W", 60.0),
        sensor(
            "own_gpu_core_load",
            "AMD Radeon(TM) Graphics GPU Core",
            "%",
            40.0,
        ),
        sensor(
            "own_gpu_core",
            "AMD Radeon(TM) Graphics GPU Core",
            "°C",
            50.0,
        ),
        sensor(
            "own_gpu_package",
            "AMD Radeon(TM) Graphics GPU Package",
            "W",
            15.0,
        ),
        sensor("supply_total", "Supply Total", "W", 140.0),
    ];
    let of = |sensors: &[Sensor]| {
        read(
            sensors,
            &mut Memory::default(),
            Instant::now(),
            &Said::default(),
        )
    };
    let kinds = |out: &[Reading]| -> Vec<Value> {
        let rows = value(out, "power.parts");
        rows.as_array()
            .into_iter()
            .flatten()
            .map(|row| row["kind"].clone())
            .collect()
    };
    // It is the only one, so it is the one that is shown, with its own power.
    let out = of(&sensors);
    assert_eq!(
        (value(&out, "gpu.power"), value(&out, "power.total")),
        (json!(15), json!(60))
    );
    assert_eq!(
        (kinds(&out), value(&out, "temps")[0]["kind"].clone()),
        (vec![json!("cpu")], json!("gpu"))
    );
    let rows = value(&out, "pc.sensors");
    let rows = rows.as_array().expect("rows").iter();
    let loose: Vec<_> = rows
        .filter(|row| row["kind"] == "power" && row["part"].is_null())
        .collect();
    assert_eq!((loose.len(), &loose[0]["id"]), (1, &json!("supply-total")));
    // Without the power of the processor nothing has it twice.
    sensors.remove(1);
    let out = of(&sensors);
    assert_eq!(
        (value(&out, "power.total"), kinds(&out)),
        (json!(15), vec![json!("gpu")])
    );
}
