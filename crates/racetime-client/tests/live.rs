//! Contacts the real racetime.gg. Run by hand, sparingly:
//! `cargo test -p racetime-client --test live -- --ignored`

use racetime_client::{Client, Endpoint, LogEventKind, RaceDetail, RacePage, parse, parse_log};

#[tokio::test]
#[ignore = "contacts racetime.gg"]
async fn reads_a_recent_race() {
    let client = Client::new();
    let list = client
        .fetch(&Endpoint::CategoryRaces {
            category: "ootr".into(),
            page: 1,
        })
        .await
        .unwrap();
    let list: RacePage = parse("race list", &list).unwrap();
    let name = list.races[0].name.clone();

    let race = client.fetch(&Endpoint::Race(name.clone())).await.unwrap();
    let race: RaceDetail = parse("race", &race).unwrap();
    assert_eq!(race.name, name);

    let log = client.fetch(&Endpoint::RaceLog(name)).await.unwrap();
    let names: Vec<_> = race
        .entrants
        .iter()
        .filter_map(|e| Some(e.user.as_ref()?.full_name.as_str()))
        .collect();
    let events = parse_log(&log, &names);
    assert!(
        events
            .iter()
            .any(|e| matches!(e.kind, LogEventKind::Finished { .. }))
    );
}
