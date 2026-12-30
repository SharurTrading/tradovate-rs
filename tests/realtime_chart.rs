// SPDX-FileCopyrightText: 2026 Kevin Monaghan
// SPDX-License-Identifier: MIT-0

//! Chart acknowledgement and packet identity on a synthetic market-data socket.

#[path = "support/realtime.rs"]
mod support;

use support::*;
use tradovate_client::realtime::{
    BarStatus, ChartElementUnit, ChartMode, ChartPacket, ChartRequest, ChartUnderlyingType,
    RealtimeConfig, RealtimeEventPayload,
};

#[tokio::test]
async fn chart_mode_and_bar_status_remain_distinct_with_one_subscription_id() {
    let (client, listener) = fixture().await;
    let server = tokio::spawn(async move {
        let mut socket = accept(&listener).await;
        authorize(&mut socket).await;
        serve_charts(&mut socket).await;
        closed(&mut socket).await;
    });
    let mut connection = connect(&client, RealtimeConfig::default()).await;
    let request = ChartRequest::for_contract(
        contract(42),
        ChartUnderlyingType::MinuteBar,
        1,
        ChartElementUnit::UnderlyingUnits,
    )
    .as_much_as_elements(2)
    .build()
    .unwrap_or_else(|e| panic!("chart request: {e}"));
    let delayed = connection
        .get_chart(&request)
        .await
        .unwrap_or_else(|e| panic!("chart: {e}"));
    assert!(connection.cancel_chart(delayed.realtime_id()).await.is_ok());
    let realtime = connection
        .get_chart(&request)
        .await
        .unwrap_or_else(|e| panic!("chart: {e}"));
    assert_eq!(delayed.mode(), &ChartMode::Delayed);
    assert_eq!(realtime.mode(), &ChartMode::RealTime);
    let RealtimeEventPayload::Chart(chart) = event(&mut connection).await.into_payload() else {
        panic!("missing chart");
    };
    let [
        ChartPacket::Bars(stored),
        ChartPacket::Bars(forming),
        ChartPacket::EndOfHistory(end),
        ChartPacket::Bars(live),
    ] = chart.packets()
    else {
        panic!("missing chart packets");
    };
    assert_eq!(*end, realtime.historical_id().subscription_id());
    assert_eq!(*end, realtime.realtime_id().subscription_id());
    assert_eq!(stored.status(), &BarStatus::Stored);
    assert_eq!(forming.status(), &BarStatus::InProgress);
    assert_eq!(live.status(), &BarStatus::Live);
    for packet in [stored, forming, live] {
        assert_eq!(packet.subscription_id(), *end);
    }
    assert!(
        connection
            .cancel_chart(realtime.realtime_id())
            .await
            .is_ok()
    );
    let mut unclassified = Vec::new();
    for _ in 0..4 {
        let chart = connection
            .get_chart(&request)
            .await
            .unwrap_or_else(|e| panic!("chart: {e}"));
        assert!(connection.cancel_chart(chart.realtime_id()).await.is_ok());
        unclassified.push(chart);
    }
    assert_eq!(unclassified[0].mode(), &ChartMode::Unspecified);
    assert_eq!(unclassified[1].mode(), &ChartMode::Unspecified);
    assert!(
        matches!(unclassified[2].mode(), ChartMode::Unknown(code) if code.as_str() == "Realtime")
    );
    assert!(
        matches!(unclassified[3].mode(), ChartMode::Unknown(code) if code.as_str() == "NewMode")
    );
    assert!(connection.shutdown().await.is_ok());
    assert!(server.await.is_ok());
}

async fn serve_charts(socket: &mut Socket) {
    for (request, mode) in [
        (2, r#""mode":"Delayed","#),
        (4, r#""mode":"RealTime","#),
        (6, ""),
        (8, r#""mode":null,"#),
        (10, r#""mode":"Realtime","#),
        (12, r#""mode":"NewMode","#),
    ] {
        assert!(
            text(socket)
                .await
                .starts_with(&format!("md/getChart\n{request}\n"))
        );
        send(
            socket,
            &format!(
                r#"a[{{"i":{request},"s":200,"d":{{{mode}"historicalId":31,"realtimeId":31}}}}]"#
            ),
        )
        .await;
        if request == 4 {
            send(
                socket,
                r#"a[{"e":"chart","d":{"charts":[
                    {"id":31,"s":"db","td":20260821,"bars":[]},
                    {"id":31,"s":"s","td":20260821,"bars":[]},
                    {"id":31,"eoh":true},
                    {"id":31,"s":"","td":20260821,"bars":[]}
                ]}}]"#,
            )
            .await;
        }
        let cancel = request + 1;
        assert_eq!(
            text(socket).await,
            format!("md/cancelChart\n{cancel}\n\n{{\"subscriptionId\":31}}")
        );
        send(socket, &format!(r#"a[{{"i":{cancel},"s":200}}]"#)).await;
    }
}
