// SPDX-FileCopyrightText: 2026 Kevin Monaghan
// SPDX-License-Identifier: MIT-0

use serde_json::value::RawValue;

use super::*;
use crate::api::current::users::Order;
use crate::realtime::{
    FrameCodec, RealtimeError, RealtimePayloadError, RequestId, ServerFrame, ServerMessage,
    UserSyncEntityType,
};

#[test]
fn bootstrap_reuses_typed_current_rest_entities() {
    let codec = FrameCodec::new(4_096, 4);
    let Ok(codec) = codec else {
        panic!("fixture codec must validate");
    };
    let frame =
        codec.decode(r#"a[{"i":2,"s":200,"d":{"users":[],"contractGroups":[],"orders":[]}}]"#);
    let Ok(ServerFrame::Messages(mut messages)) = frame else {
        panic!("fixture response must decode");
    };
    let Some(ServerMessage::Response(response)) = messages.pop() else {
        panic!("fixture must contain a response");
    };
    assert_eq!(response.request_id(), RequestId::new(2));
    let decoded = decode::bootstrap(&response);
    let Ok(UserStreamEvent::Bootstrap(bootstrap)) = decoded else {
        panic!("typed empty entity collections must decode");
    };
    assert_eq!(bootstrap.entities().len(), 3);
    assert!(bootstrap.entities().iter().all(UserEntityBatch::is_empty));
}

#[test]
fn bootstrap_decodes_every_pinned_sync_message_collection() {
    let codec = FrameCodec::new(16_384, 4);
    let Ok(codec) = codec else {
        panic!("fixture codec must validate");
    };
    let frame = codec.decode(
        r#"a[{"i":2,"s":200,"d":{"users":[],"userProperties":[],"properties":[],
        "accounts":[],"accountRiskStatuses":[],"marginSnapshots":[],
        "userAccountAutoLiqs":[],"cashBalances":[],"currencies":[],"positions":[],
        "fillPairs":[],"orders":[],"contracts":[],"contractMaturities":[],
        "products":[],"exchanges":[],"spreadDefinitions":[],"commands":[],
        "commandReports":[],"executionReports":[],"orderVersions":[],"fills":[],
        "fillFees":[],"orderStrategies":[],"orderStrategyLinks":[],"userPlugins":[],
        "annualReviews":[],"userReadStatuses":[],"userPromoCodes":[],
        "contractGroups":[],"orderStrategyTypes":[]}}]"#,
    );
    let Ok(ServerFrame::Messages(mut messages)) = frame else {
        panic!("complete current bootstrap must decode");
    };
    let Some(ServerMessage::Response(response)) = messages.pop() else {
        panic!("fixture must contain a response");
    };
    let decoded = decode::bootstrap(&response);
    let Ok(UserStreamEvent::Bootstrap(bootstrap)) = decoded else {
        panic!("all current entity collections must decode");
    };
    assert_eq!(bootstrap.entities().len(), 31);
    assert!(bootstrap.entities().iter().all(UserEntityBatch::is_empty));
    assert!(
        bootstrap
            .entities()
            .iter()
            .all(|batch| !matches!(batch, UserEntityBatch::Unsupported { .. }))
    );
    let actual = bootstrap
        .entities()
        .iter()
        .map(UserEntityBatch::entity_type)
        .collect::<std::collections::BTreeSet<_>>();
    let expected = UserSyncEntityType::ALL
        .iter()
        .copied()
        .map(UserSyncEntityType::as_str)
        .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(actual, expected);
}

#[test]
fn partial_bootstrap_missing_a_pinned_required_collection_is_rejected() {
    let codec = FrameCodec::new(4_096, 4);
    let Ok(codec) = codec else {
        panic!("fixture codec must validate");
    };
    let frame = codec.decode(r#"a[{"i":2,"s":200,"d":{"users":[]}}]"#);
    let Ok(ServerFrame::Messages(mut messages)) = frame else {
        panic!("fixture response must decode");
    };
    let Some(ServerMessage::Response(response)) = messages.pop() else {
        panic!("fixture must contain a response");
    };
    assert!(decode::bootstrap(&response).is_err());
}

#[test]
fn props_accepts_singleton_and_batch_wrappers_with_typed_entities() {
    let direct = serde_json::from_str::<Order>(
        r#"{"id":10,"accountId":20,"contractId":30,"timestamp":"2026-08-21T00:00:00Z",
        "action":"Buy","ordStatus":"Working","admin":false}"#,
    );
    assert!(
        direct.is_ok(),
        "generated current order must decode: {direct:?}"
    );
    let order_event = raw(r#"{"entityType":"order","eventType":"Updated","entity":{
        "id":10,"accountId":20,"contractId":30,"timestamp":"2026-08-21T00:00:00Z",
        "action":"Buy","ordStatus":"Working","admin":false}}"#);
    assert!(decode::properties(Some(&order_event)).is_ok());
    let future_event =
        raw(r#"{"entityType":"futureEntity","eventType":"FutureMutation","entity":[{},{}]}"#);
    assert!(decode::properties(Some(&future_event)).is_ok());
    let signature_event = raw(
        r#"{"entityType":"OtherEnvAdminAlertSignal","eventType":"Created","entity":{
        "adminAlertSignal":{"timestamp":"2026-08-21T00:00:00Z","adminAlertId":70,
        "text":"signature recorded","emailSent":false,"subjectId":12081}}}"#,
    );
    let signature = decode::properties(Some(&signature_event));
    assert!(matches!(
        signature,
        Ok(UserStreamEvent::Properties(events))
            if matches!(events[0].entities(),
                UserEntityBatch::OtherEnvironmentAdminAlertSignals(values) if values.len() == 1)
    ));
    let raw = raw(r#"[
          {"entityType":"order","eventType":"Updated","entity":{
            "id":10,"accountId":20,"contractId":30,"timestamp":"2026-08-21T00:00:00Z",
            "action":"Buy","ordStatus":"Working","admin":false}},
          {"entityType":"futureEntity","eventType":"FutureMutation","entity":[{},{}]}
        ]"#);
    let decoded = decode::properties(Some(&raw));
    let events = match decoded {
        Ok(UserStreamEvent::Properties(events)) => events,
        Ok(UserStreamEvent::Bootstrap(_)) => panic!("fixture must be a properties event"),
        Err(error) => panic!("current props batch must decode: {error:?}"),
    };
    assert_eq!(events.len(), 2);
    assert!(matches!(events[0].entities(), UserEntityBatch::Orders(values) if values.len() == 1));
    assert!(matches!(
        events[1].entities(),
        UserEntityBatch::Unsupported { entity_type, item_count: 2 }
            if entity_type.as_str() == "futureEntity"
    ));
    assert!(matches!(
        events[1].event_type(),
        PropertyEventType::Unknown(value) if value.as_str() == "FutureMutation"
    ));
}

#[test]
fn a_sign_in_statistics_delta_leaves_the_stream_continuous() {
    let delta = raw(
        r#"{"entityType":"userSessionStats","eventType":"Updated","entity":{
        "id":7,"lastSessionTime":"2026-08-21T00:00:00Z","failedPasswords":0}}"#,
    );

    let decoded = decode::properties(Some(&delta));

    assert!(matches!(
        &decoded,
        Ok(UserStreamEvent::Properties(events))
            if matches!(events[0].entities(),
                UserEntityBatch::UserSessionStats(values) if *values[0].failed_passwords() == 0)
    ));
    let payload = decoded.map(crate::realtime::RealtimeEventPayload::User);
    assert!(payload.is_ok_and(|payload| !payload.requires_resync()));
}

#[test]
fn only_an_unknown_operation_on_a_modelled_family_loses_continuity() {
    let requires_resync = |delta: &str| match decode::properties(Some(&raw(delta))) {
        Ok(event) => crate::realtime::RealtimeEventPayload::User(event).requires_resync(),
        Err(error) => panic!("the delta must decode: {error:?}"),
    };
    let order = r#""entity":{"id":10,"accountId":20,"contractId":30,
        "timestamp":"2026-08-21T00:00:00Z","action":"Buy","ordStatus":"Working","admin":false}"#;

    assert!(!requires_resync(
        r#"{"entityType":"cashBalanceLog","eventType":"Created","entity":{"id":1}}"#
    ));
    assert!(!requires_resync(&format!(
        r#"{{"entityType":"order","eventType":"Updated",{order}}}"#
    )));
    assert!(requires_resync(&format!(
        r#"{{"entityType":"order","eventType":"FutureMutation",{order}}}"#
    )));
}

#[test]
fn props_events_above_the_former_fixed_cap_decode_fully() {
    let events = (0..4_100)
        .map(|index| format!(r#"{{"entityType":"future{index}","eventType":"F","entity":{{}}}}"#))
        .collect::<Vec<_>>()
        .join(",");
    let raw = raw(&format!(r"[{events}]"));

    let decoded = decode::properties(Some(&raw));
    let Ok(UserStreamEvent::Properties(events)) = decoded else {
        panic!("4,100 props events exceed the former fixed cap and must decode");
    };
    assert_eq!(events.len(), 4_100);
}

#[test]
fn malformed_props_never_becomes_an_untyped_public_event() {
    let raw = raw(r#"{"entityType":"order","eventType":"Updated"}"#);
    assert!(decode::properties(Some(&raw)).is_err());
}

#[test]
fn bootstrap_collections_above_the_former_fixed_cap_decode_fully() {
    // The two pinned collections plus 128 future families: 130 collections
    // exceed the former fixed bootstrap cap and every collection still decodes.
    let optional = (0..128)
        .map(|index| format!(r#""future{index}":[]"#))
        .collect::<Vec<_>>()
        .join(",");
    let payload = format!(r#"{{"users":[],"contractGroups":[],{optional}}}"#);
    let frame_payload = format!(r#"a[{{"i":2,"s":200,"d":{payload}}}]"#);
    let codec = FrameCodec::new(frame_payload.len(), 4);
    let Ok(codec) = codec else {
        panic!("fixture codec must validate");
    };
    let frame = codec.decode(&frame_payload);
    let Ok(ServerFrame::Messages(mut messages)) = frame else {
        panic!("fixture response must decode");
    };
    let Some(ServerMessage::Response(response)) = messages.pop() else {
        panic!("fixture must contain a response");
    };

    let decoded = decode::bootstrap(&response);
    let Ok(UserStreamEvent::Bootstrap(bootstrap)) = decoded else {
        panic!("130 bootstrap collections must decode");
    };
    assert_eq!(bootstrap.entities().len(), 130);
}

#[test]
fn configured_bootstrap_collection_bound_is_a_typed_limit_failure() {
    let payload = r#"{"users":[],"contractGroups":[],"futureA":[],"futureB":[]}"#;
    let frame_payload = format!(r#"a[{{"i":2,"s":200,"d":{payload}}}]"#);
    let codec = FrameCodec::new(frame_payload.len(), 4);
    let Ok(codec) = codec else {
        panic!("fixture codec must validate");
    };
    let frame = codec.decode(&frame_payload);
    let Ok(ServerFrame::Messages(mut messages)) = frame else {
        panic!("fixture response must decode");
    };
    let Some(ServerMessage::Response(response)) = messages.pop() else {
        panic!("fixture must contain a response");
    };

    let decoded = crate::realtime::bounded::with_limit(3, || decode::bootstrap(&response));
    assert!(matches!(
        decoded,
        Err(RealtimeError::InvalidEvent {
            reason: RealtimePayloadError::LimitExceeded,
            ..
        })
    ));
}

fn raw(value: &str) -> Box<RawValue> {
    let result = serde_json::from_str(value);
    let Ok(raw) = result else {
        panic!("test JSON must be valid");
    };
    raw
}

#[test]
fn a_nested_non_code_preserves_the_lock_and_user_stream() {
    use crate::api::current::users::AccountRiskStatusAdminAction;

    let delta = raw(
        r#"{"entityType":"accountRiskStatus","eventType":"Updated","entity":{
          "id":42,"adminAction":"LockTradingImmediately",
          "adminActionReasonCode":[{"unrelated":[1e999, 7, 8]}]}}"#,
    );

    let decoded = crate::realtime::bounded::with_limit(1, || decode::properties(Some(&delta)));
    let Ok(UserStreamEvent::Properties(events)) = &decoded else {
        panic!("a malformed extra must not discard the status");
    };
    let UserEntityBatch::AccountRiskStatuses(rows) = events[0].entities() else {
        panic!("expected an account status");
    };
    assert_eq!(
        rows[0].admin_action(),
        Some(&AccountRiskStatusAdminAction::LockTradingImmediately)
    );
    assert_eq!(rows[0].observed_admin_action_reason_code(), None);
    let payload = decoded.map(crate::realtime::RealtimeEventPayload::User);
    assert!(payload.is_ok_and(|payload| !payload.requires_resync()));
}
