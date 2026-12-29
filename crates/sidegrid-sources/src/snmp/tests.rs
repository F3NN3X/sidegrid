//! The reader against a device on this PC.
use super::agent::Agent;
use super::*;

const NAME: &str = "1.3.6.1.2.1.1.5.0";
const UP: &str = "1.3.6.1.2.1.1.3.0";
const STORAGE: &str = "1.3.6.1.2.1.25.2.3.1";

fn community(own: &str) -> Who {
    Who::Community(Secret::new(own))
}

fn user(sign: Sign, seal: Option<Seal>) -> Who {
    Who::User(User {
        name: "reader".into(),
        sign: (sign, Secret::new("a password to sign")),
        seal: seal.map(|seal| (seal, Secret::new("a password to seal"))),
    })
}

fn octets(text: &str) -> Value {
    Value::Octets(text.as_bytes().to_vec())
}

fn values() -> Vec<(&'static str, Value)> {
    vec![
        (UP, Value::Ticks(123_456)),
        (NAME, octets("nas")),
        ("1.3.6.1.2.1.25.2.3.1.3.1", octets("/")),
        ("1.3.6.1.2.1.25.2.3.1.3.4", octets("/Volume1")),
        ("1.3.6.1.2.1.25.2.3.1.3.10", octets("/Volume2")),
        ("1.3.6.1.2.1.25.2.3.1.5.1", Value::Integer(10)),
        // The one between has no size.
        ("1.3.6.1.2.1.25.2.3.1.5.10", Value::Integer(30)),
        ("1.3.6.1.2.1.25.2.3.1.7.1", Value::Integer(1)),
        ("1.3.6.1.2.1.31.1.1.1.6.1", Value::LargeCounter(u64::MAX)),
    ]
}

fn device(agent: &Agent, who: Who) -> Device {
    Device::new(Net::relaxed(), "127.0.0.1", agent.at.port(), who)
}

fn oid(dotted: &str) -> Oid {
    parsed(dotted).expect("a name")
}

async fn name(device: &Device) -> Result<Json, Fail> {
    let found = device.get(&[oid(NAME)], false).await?;
    Ok(found[0].told())
}

fn told(table: &Table) -> Vec<(String, Vec<Json>)> {
    let row = |(index, all): (&Oid, &Vec<Found>)| {
        (Table::index(index), all.iter().map(Found::told).collect())
    };
    table.rows.iter().map(row).collect()
}

#[tokio::test]
async fn values_and_tables_come_with_what_isnt_there_as_nothing() {
    let agent = Agent::start(community("a long word"), &values()).await;
    let nas = device(&agent, community("a long word"));
    let all = [oid(NAME), oid("1.3.6.1.2.1.1.6.0"), oid(UP)];
    let found = nas.get(&all, true).await.expect("an answer");
    let shown: Vec<_> = found.iter().map(Found::told).collect();
    assert_eq!(shown, [json!("nas"), Json::Null, json!(1234.56)]);
    assert_eq!(found[0].at, Some(123_456));

    let table = nas.table(&oid(STORAGE), &[3, 5, 9], 256, true).await;
    let table = table.expect("a table");
    let expected = [
        ("1".to_string(), vec![json!("/"), json!(10), Json::Null]),
        ("4".into(), vec![json!("/Volume1"), Json::Null, Json::Null]),
        ("10".into(), vec![json!("/Volume2"), json!(30), Json::Null]),
    ];
    assert_eq!((told(&table), table.cut), (expected.to_vec(), None));
    assert_eq!(table.rows[&vec![1]][0].at, Some(123_456));
    let two = nas.table(&oid(STORAGE), &[3, 5], 2, false).await;
    let two = two.expect("a table");
    assert_eq!((told(&two).len(), two.cut), (2, Some(Cut::Most)));

    // Only what the device has room for in an answer is asked for at once.
    agent.has().largest = 90;
    let again = nas.table(&oid(STORAGE), &[3, 5, 9], 256, true).await;
    assert_eq!(told(&again.expect("a table")), expected);
    let many = vec![oid(NAME); 40];
    let found = nas.get(&many, false).await.expect("an answer");
    assert!(found.iter().all(|found| found.told() == "nas"));

    let is_reading = |own: &ber::Pdu| matches!(own.kind, ber::Kind::Get | ber::Kind::GetBulk);
    assert!(agent.has().asked.iter().all(is_reading));
}

#[tokio::test]
async fn a_table_that_goes_in_circles_ends() {
    let agent = Agent::start(community("a long word"), &values()[2..5]).await;
    agent.has().is_round = true;
    let nas = device(&agent, community("a long word"));
    let table = nas.table(&oid(STORAGE), &[3], 256, false).await;
    let table = table.expect("a table");
    assert_eq!((table.rows.len(), table.cut), (3, Some(Cut::Circle)));
}

#[tokio::test]
async fn every_way_to_sign_and_encrypt_works() {
    for (sign, seal) in [
        (Sign::Md5, None),
        (Sign::Md5, Some(Seal::Des)),
        (Sign::Sha1, Some(Seal::Aes128)),
        (Sign::Sha224, Some(Seal::Aes192)),
        (Sign::Sha256, Some(Seal::Aes128)),
        (Sign::Sha384, Some(Seal::Aes256)),
        (Sign::Sha512, Some(Seal::Aes256)),
    ] {
        let agent = Agent::start(user(sign, seal), &values()).await;
        let nas = device(&agent, user(sign, seal));
        assert_eq!(name(&nas).await, Ok(json!("nas")), "{sign:?} {seal:?}");
        let table = nas.table(&oid(STORAGE), &[3], 256, true).await;
        assert_eq!(table.map(|table| table.rows.len()), Ok(3));
    }
}

#[tokio::test]
async fn it_goes_on_with_a_device_that_was_started_again() {
    let own = || user(Sign::Sha256, Some(Seal::Aes128));
    let agent = Agent::start(own(), &values()).await;
    let nas = device(&agent, own());
    assert_eq!(name(&nas).await, Ok(json!("nas")));
    agent.has().ahead += 900;
    assert_eq!(name(&nas).await, Ok(json!("nas")), "another time");
    agent.has().boots = 6;
    assert_eq!(name(&nas).await, Ok(json!("nas")), "started again");
    agent.has().engine = vec![0x80, 0, 0, 9, 9, 9];
    assert_eq!(name(&nas).await, Ok(json!("nas")), "another one");
}

#[tokio::test]
async fn a_wrong_password_a_changed_answer_and_an_open_one_are_refused() {
    let own = || user(Sign::Sha256, Some(Seal::Aes128));
    let agent = Agent::start(own(), &values()).await;
    let with = |change: fn(&mut User)| {
        let Who::User(mut user) = own() else {
            unreachable!()
        };
        change(&mut user);
        device(&agent, Who::User(user))
    };
    for (what, wrong) in [
        ("name", with(|user| user.name = "somebody".into())),
        (
            "password",
            with(|user| user.sign.1 = Secret::new("another one")),
        ),
        ("way", with(|user| user.sign.0 = Sign::Sha1)),
        ("not encrypted", with(|user| user.seal = None)),
        (
            "other key",
            with(|user| user.seal = Some((Seal::Aes128, Secret::new("another one")))),
        ),
    ] {
        assert_eq!(name(&wrong).await, Err(Fail::User), "{what}");
    }

    let nas = device(&agent, own());
    assert_eq!(name(&nas).await, Ok(json!("nas")));
    agent.has().is_open = true;
    assert_eq!(name(&nas).await, Err(Fail::Silent), "not encrypted");
    agent.has().is_open = false;
    let nas = device(&agent, own());
    assert_eq!(name(&nas).await, Ok(json!("nas")));
    agent.has().spoils = Some(|mut answer| {
        *answer.last_mut().expect("something") ^= 1;
        answer
    });
    assert_eq!(name(&nas).await, Err(Fail::Silent), "changed");

    // With a word instead of a user nobody says what is wrong.
    let agent = Agent::start(community("a long word"), &values()).await;
    let wrong = device(&agent, community("another"));
    assert_eq!(name(&wrong).await, Err(Fail::Silent));
}

#[tokio::test]
async fn an_answer_that_nobody_signed_is_none() {
    for seal in [None, Some(Seal::Aes128)] {
        let own = || user(Sign::Sha256, seal);
        let agent = Agent::start(own(), &values()).await;
        let nas = device(&agent, own());
        assert_eq!(name(&nas).await, Ok(json!("nas")));
        agent.has().is_unsigned = true;
        assert_eq!(name(&nas).await, Err(Fail::Silent), "{seal:?}");
    }
}

#[tokio::test]
async fn an_answer_that_was_signed_before_is_none_now() {
    for seal in [None, Some(Seal::Aes128)] {
        let own = || user(Sign::Sha256, seal);
        let agent = Agent::start(own(), &values()).await;
        let nas = device(&agent, own());
        assert_eq!(name(&nas).await, Ok(json!("nas")));
        let old = agent.has().said.clone();
        agent.has().again = Some(old);
        assert_eq!(name(&nas).await, Err(Fail::Silent), "{seal:?}");
    }
}

#[tokio::test]
async fn what_anybody_can_say_first_stops_nothing() {
    let own = || user(Sign::Sha256, Some(Seal::Aes128));
    let agent = Agent::start(own(), &values()).await;
    let nas = device(&agent, own());
    assert_eq!(name(&nas).await, Ok(json!("nas")));
    for before in [
        (|own, asked| own.refuses(asked, 3)) as agent::Before,
        |own, asked| own.refuses(asked, 5),
        |own, asked| own.refuses(asked, 4),
        |own, asked| own.refuses(asked, 2),
    ] {
        agent.has().before = Some(before);
        assert_eq!(name(&nas).await, Ok(json!("nas")));
    }
}

#[tokio::test]
async fn a_table_that_is_too_large_is_given_up() {
    let names: Vec<_> = (1..=200).map(|row| format!("{STORAGE}.3.{row}")).collect();
    let long = Value::Octets(vec![b'a'; 30_000]);
    let all: Vec<_> = names
        .iter()
        .map(|name| (name.as_str(), long.clone()))
        .collect();
    let agent = Agent::start(community("a long word"), &all).await;
    agent.has().largest = 60_000;
    let nas = device(&agent, community("a long word"));
    let some = nas.table(&oid(STORAGE), &[3], 100, false).await;
    assert_eq!(some.map(|table| table.rows.len()), Ok(100));
    let table = nas.table(&oid(STORAGE), &[3], 256, false).await;
    assert_eq!(table.map(|table| table.rows.len()), Err(Fail::Large));
}

#[tokio::test]
async fn an_answer_from_elsewhere_or_to_another_question_is_none() {
    let socket = tokio::net::UdpSocket::bind("127.0.0.1:0")
        .await
        .expect("a port");
    let other = tokio::net::UdpSocket::bind("127.0.0.1:0")
        .await
        .expect("a port");
    let port = socket.local_addr().expect("an address").port();
    tokio::spawn(async move {
        let mut buffer = [0; 2048];
        loop {
            let (length, from) = socket.recv_from(&mut buffer).await.expect("a question");
            let (word, asked) = ber::read_v2c(&buffer[..length]).expect("a question");
            let answer = |id: i32, text: &str| {
                let binds = vec![(oid(NAME), octets(text))];
                let kind = ber::Kind::Response;
                ber::v2c(
                    &word,
                    &ber::Pdu {
                        kind,
                        id,
                        binds,
                        ..asked.clone()
                    },
                )
            };
            let _ = other.send_to(&answer(asked.id, "elsewhere"), from).await;
            let _ = socket.send_to(&answer(asked.id ^ 1, "another"), from).await;
            let _ = socket.send_to(b"nothing of the kind", from).await;
            let _ = socket.send_to(&answer(asked.id, "nas"), from).await;
        }
    });
    let nas = Device::new(Net::relaxed(), "127.0.0.1", port, community("a long word"));
    assert_eq!(name(&nas).await, Ok(json!("nas")));
}

#[test]
fn a_value_is_told_as_what_it_is() {
    let told = |value| Found { value, at: None }.told();
    assert_eq!(told(Value::Integer(-3)), json!(-3));
    assert_eq!(
        told(Value::LargeCounter(1 << 53)),
        json!(9_007_199_254_740_992_u64)
    );
    assert_eq!(
        told(Value::LargeCounter(u64::MAX)),
        json!("18446744073709551615")
    );
    assert_eq!(told(Value::Address([10, 0, 0, 1])), json!("10.0.0.1"));
    assert_eq!(told(Value::Oid(vec![1, 3, 6])), json!("1.3.6"));
    assert_eq!(told(octets("å nas\0")), json!("å nas"));
    assert_eq!(told(octets("")), json!(""));
    for (bytes, hex) in [
        (&[0, 0x11, 0x32, 0xab][..], "001132ab"),
        (&[1, 2, 0x41], "010241"),
        (&[0, 0], "0000"),
    ] {
        assert_eq!(told(Value::Octets(bytes.to_vec())), json!({ "hex": hex }));
    }
}
