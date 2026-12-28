// SPDX-FileCopyrightText: 2026 Kevin Monaghan
// SPDX-License-Identifier: MIT-0

//! Validated chart requests and exact regular/tick packet types.
//!
//! Chart acknowledgement and packet metadata reviewed 2026-12-28 against
//! <https://partner.ninjatrader.com/connect/overview/core-concepts/web-sockets/market-data/market-data-request-reference#get-chart>
//! and <https://partner.ninjatrader.com/connect/overview/core-concepts/web-sockets/market-data/charting-best-practices>.
//! Compact ticks reviewed 2026-08-21 against
//! <https://partner.tradovate.com/overview/core-concepts/web-sockets/market-data/tick-charts>.

mod data;
pub(super) mod decode;
mod request;

use serde::Deserialize;

use super::{ProviderCode, RealtimeError, RealtimeSession};

pub use data::{
    Bar, BarPacket, BarStatus, ChartEvent, ChartPacket, ChartSubscriptionId, HistoricalChartId,
    RealtimeChartId, Tick, TickId, TickPacket,
};
pub use request::{
    ChartDescription, ChartElementUnit, ChartRequest, ChartRequestBuilder, ChartTimeRange,
    ChartUnderlyingType,
};

/// Feed timing reported by a chart acknowledgement.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum ChartMode {
    /// The provider reports real-time data.
    RealTime,
    /// The provider reports delayed data.
    Delayed,
    /// The provider omitted the mode or sent null.
    Unspecified,
    /// A bounded provider code with unknown timing.
    Unknown(ProviderCode),
}

/// The feed mode and generation-bound IDs for one chart request.
///
/// The IDs may carry the same integer. Use [`BarPacket::status`] to
/// distinguish the provider's bar batches.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ChartSubscription {
    mode: ChartMode,
    historical_id: HistoricalChartId,
    realtime_id: RealtimeChartId,
}

impl ChartSubscription {
    /// Returns the provider's feed mode, independent of either stream ID.
    #[must_use]
    pub const fn mode(&self) -> &ChartMode {
        &self.mode
    }

    /// Returns the historical stream ID.
    #[must_use]
    pub const fn historical_id(&self) -> HistoricalChartId {
        self.historical_id
    }

    /// Returns the realtime stream ID required for cancellation.
    #[must_use]
    pub const fn realtime_id(&self) -> RealtimeChartId {
        self.realtime_id
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct WireSubscription {
    mode: Option<String>,
    historical_id: i64,
    realtime_id: i64,
}

impl RealtimeSession {
    /// Requests historical plus realtime chart streams.
    ///
    /// The caller owns the returned IDs and must explicitly cancel the
    /// realtime ID. Chart packets preserve provider arrival order.
    ///
    /// # Errors
    ///
    /// Returns a socket-kind, encoding, capacity, provider, timeout, protocol,
    /// disconnect, or typed response failure.
    pub async fn get_chart(
        &self,
        request: &ChartRequest,
    ) -> Result<ChartSubscription, RealtimeError> {
        self.require_market_data_socket()?;
        let body = request::encode(request)?;
        let response = self.request_non_mutating("md/getChart", "", &body).await?;
        let data = response.data().ok_or(RealtimeError::InvalidTypedResponse {
            operation: "md/getChart",
        })?;
        let wire = serde_json::from_str::<WireSubscription>(data.get()).map_err(|_| {
            RealtimeError::InvalidTypedResponse {
                operation: "md/getChart",
            }
        })?;
        Ok(ChartSubscription {
            mode: match wire.mode {
                None => ChartMode::Unspecified,
                Some(value) if value == "RealTime" => ChartMode::RealTime,
                Some(value) if value == "Delayed" => ChartMode::Delayed,
                Some(value) => ChartMode::Unknown(ProviderCode::from_wire(value).ok_or(
                    RealtimeError::InvalidTypedResponse {
                        operation: "md/getChart",
                    },
                )?),
            },
            historical_id: HistoricalChartId::from_wire(wire.historical_id, self.connection_id())?,
            realtime_id: RealtimeChartId::from_wire(wire.realtime_id, self.connection_id())?,
        })
    }

    /// Cancels a realtime chart subscription.
    ///
    /// The provider accepts either ID. This method takes the typed realtime
    /// ID and checks it belongs to this socket generation.
    ///
    /// # Errors
    ///
    /// Returns a socket-kind, encoding, capacity, provider, timeout, protocol,
    /// or disconnect failure. Returns [`RealtimeError::StaleGeneration`] without
    /// enqueueing when the ID belongs to another socket or this session has ended.
    pub async fn cancel_chart(&self, id: RealtimeChartId) -> Result<(), RealtimeError> {
        self.require_market_data_socket()?;
        if id.connection_id() != self.connection_id() {
            return Err(RealtimeError::StaleGeneration {
                connection_id: id.connection_id(),
            });
        }
        let body = serde_json::to_string(&CancelChart {
            subscription_id: id.get(),
        })
        .map_err(|_| RealtimeError::Protocol)?;
        self.request_non_mutating("md/cancelChart", "", &body)
            .await?;
        Ok(())
    }
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct CancelChart {
    subscription_id: i64,
}

#[cfg(test)]
#[path = "chart/tests.rs"]
mod tests;
